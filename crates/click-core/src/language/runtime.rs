use super::diagnostic::{Diagnostic, Result, mismatch, resource, unknown, wire};
use super::model::{ProjectionDef, VerifiedProgram, validate_value};
use crate::hex_sha256;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const MAX_EXPRESSION_STEPS: usize = 4_096;
const MAX_DEADLINES: usize = 8;
const MAX_EMITTED_PER_CALL: usize = 16;
const MAX_DEADLINE_ATTEMPTS_PER_ADVANCE: usize = 64;
const MAX_PROJECTION_BYTES: usize = 262_144;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CommandInput {
    pub command_id: String,
    pub event_id: String,
    pub expected_state_version: u64,
    pub input: Value,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EmittedEvent {
    pub payload: Value,
    #[serde(rename = "type")]
    pub event_type: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub emitted: Vec<EmittedEvent>,
    pub event_id: String,
    pub input_hash: String,
    pub program_root: String,
    pub sequence: u64,
    pub session_id: String,
    pub state_version: u64,
}

#[derive(Clone, Debug)]
struct StoredEvent {
    payload: Value,
    event_type: String,
    visibility: String,
}

#[derive(Clone, Debug)]
struct Deadline {
    deadline_id: String,
    due_at_ms: u64,
    event_id: String,
    input: Value,
}

#[derive(Clone, Debug)]
pub struct Session {
    program: VerifiedProgram,
    program_root: String,
    session_id: String,
    state: Value,
    state_version: u64,
    sequence: u64,
    events: Vec<StoredEvent>,
    receipts: BTreeMap<String, Receipt>,
    deadlines: BTreeMap<String, Deadline>,
    now_ms: u64,
}

impl Session {
    pub fn start(
        program: VerifiedProgram,
        session_id: impl Into<String>,
        initial_state: Option<Value>,
    ) -> Result<Self> {
        let program_root = program.source_id().to_string();
        Self::start_with_root(program, program_root, session_id, initial_state)
    }

    pub fn start_with_root(
        program: VerifiedProgram,
        program_root: impl Into<String>,
        session_id: impl Into<String>,
        initial_state: Option<Value>,
    ) -> Result<Self> {
        let session_id = session_id.into();
        if session_id.is_empty() {
            return Err(wire("session_id"));
        }
        let state = initial_state.unwrap_or_else(|| program.initial_state().clone());
        program.validate_state(&state)?;
        validate_projection_bounds(&program, &state)?;
        Ok(Self {
            program,
            program_root: program_root.into(),
            session_id,
            state,
            state_version: 0,
            sequence: 0,
            events: Vec::new(),
            receipts: BTreeMap::new(),
            deadlines: BTreeMap::new(),
            now_ms: 0,
        })
    }

    pub fn state(&self) -> &Value {
        &self.state
    }

    pub fn state_version(&self) -> u64 {
        self.state_version
    }

    pub fn authoritative_now_ms(&self) -> u64 {
        self.now_ms
    }

    pub fn program_root(&self) -> &str {
        &self.program_root
    }

    pub fn apply_command(&mut self, command: CommandInput) -> Result<Receipt> {
        if self
            .deadlines
            .values()
            .any(|deadline| deadline.due_at_ms <= self.now_ms)
        {
            return Err(Diagnostic::new(
                "CL_VALUE_OUT_OF_RANGE",
                "advance_time_required",
            ));
        }
        let command_def = self
            .program
            .commands
            .get(&command.command_id)
            .cloned()
            .ok_or_else(|| unknown(&command.command_id))?;
        let transaction = self
            .program
            .transactions
            .get(&command_def.transaction)
            .cloned()
            .ok_or_else(|| unknown(&command_def.transaction))?;
        if transaction.trigger.command.as_deref() != Some(&command_def.id) {
            return Err(mismatch("command trigger binding"));
        }
        self.execute(
            &transaction.id,
            &command.event_id,
            command.expected_state_version,
            command.input,
            json!({"id":command_def.id,"kind":"COMMAND"}),
            None,
        )
    }

    pub fn advance_time(&mut self, authoritative_now_ms: u64) -> Result<Vec<Receipt>> {
        if authoritative_now_ms < self.now_ms {
            return Err(Diagnostic::new(
                "CL_VALUE_OUT_OF_RANGE",
                "authoritative_now_ms",
            ));
        }
        self.now_ms = authoritative_now_ms;
        let mut receipts = Vec::new();
        loop {
            let due = self
                .deadlines
                .values()
                .filter(|value| value.due_at_ms <= authoritative_now_ms)
                .min_by(|left, right| {
                    left.due_at_ms
                        .cmp(&right.due_at_ms)
                        .then_with(|| left.event_id.cmp(&right.event_id))
                })
                .cloned();
            let Some(due) = due else { break };
            if receipts.len() >= MAX_DEADLINE_ATTEMPTS_PER_ADVANCE {
                return Err(resource("deadline_attempts_per_advance"));
            }
            let deadline_def = self
                .program
                .deadlines
                .get(&due.deadline_id)
                .cloned()
                .ok_or_else(|| unknown(&due.deadline_id))?;
            let transaction = self
                .program
                .transactions
                .get(&deadline_def.event_type)
                .cloned()
                .ok_or_else(|| unknown(&deadline_def.event_type))?;
            if transaction.trigger.deadline.as_deref() != Some(&deadline_def.id) {
                return Err(mismatch("deadline trigger binding"));
            }
            receipts.push(self.execute(
                &transaction.id,
                &due.event_id,
                self.state_version,
                due.input,
                json!({"id":deadline_def.id,"kind":"DEADLINE"}),
                Some(&due.deadline_id),
            )?);
        }
        Ok(receipts)
    }

    pub fn project(&self, projection_id: &str) -> Result<Value> {
        let projection = self
            .program
            .program
            .projections
            .iter()
            .find(|value| value.id == projection_id)
            .ok_or_else(|| unknown(projection_id))?;
        evaluate_projection(&self.state, projection)
    }

    pub fn default_projection(&self) -> Result<Value> {
        let projection = self
            .program
            .program
            .projections
            .first()
            .ok_or_else(|| unknown("default projection"))?;
        self.project(&projection.id)
    }

    fn terminal(&self) -> Result<bool> {
        lookup(
            &self.state,
            self.program
                .program
                .roles
                .terminal_path
                .strip_prefix("state.")
                .unwrap_or(""),
        )?
        .as_bool()
        .ok_or_else(|| mismatch("terminal_path"))
    }

    fn execute(
        &mut self,
        transaction_id: &str,
        event_id: &str,
        expected_state_version: u64,
        input: Value,
        binding: Value,
        consume_deadline: Option<&str>,
    ) -> Result<Receipt> {
        if event_id.is_empty() {
            return Err(wire("event_id"));
        }
        let input_hash = canonical_hash(&json!({"binding":binding,"input":input}))?;
        if let Some(prior) = self.receipts.get(event_id) {
            return if prior.input_hash == input_hash {
                Ok(prior.clone())
            } else {
                Err(Diagnostic::new("IDEMPOTENCY_CONFLICT", event_id))
            };
        }
        if self.terminal()? {
            return Err(Diagnostic::new("TERMINAL_IMMUTABLE", event_id));
        }
        if expected_state_version != self.state_version {
            return Err(Diagnostic::new(
                "STALE_STATE",
                expected_state_version.to_string(),
            ));
        }
        let transaction = self
            .program
            .transactions
            .get(transaction_id)
            .cloned()
            .ok_or_else(|| unknown(transaction_id))?;
        let input_type = self
            .program
            .types
            .get(&transaction.input)
            .ok_or_else(|| unknown(&transaction.input))?;
        if input_type.kind != "record" {
            return Err(mismatch(&transaction.input));
        }
        validate_value(&transaction.input, &input, &self.program.types)?;

        let before = self.state.clone();
        let mut candidate = self.state.clone();
        let mut emitted = Vec::new();
        let mut deadlines = self.deadlines.clone();
        if let Some(id) = consume_deadline {
            deadlines.remove(id);
        }
        let mut budget = 0;
        for step_value in &transaction.steps {
            let step = step_value.as_object().ok_or_else(|| wire("step"))?;
            let context = EvalContext {
                state: &candidate,
                before: &before,
                input: &input,
                items: BTreeMap::new(),
            };
            if let Some(when) = step.get("when")
                && !boolean(eval(when, &context, &mut budget)?)?
            {
                continue;
            }
            match string(step, "kind")? {
                "require" => {
                    let passed = eval(required(step, "condition")?, &context, &mut budget)?
                        .as_bool()
                        .ok_or_else(|| mismatch("require"))?;
                    if !passed {
                        let code = string(step, "code")?;
                        if let Some(declaration) = self.program.diagnostics.get(code) {
                            let details = if let Some(expression) = step.get("details") {
                                eval_record(expression, &context, &mut budget)?
                            } else {
                                json!({"detail":declaration.default_detail.as_deref().ok_or_else(|| mismatch(format!("{code}.details")))?})
                            };
                            validate_value(
                                &declaration.details_type,
                                &details,
                                &self.program.types,
                            )?;
                            return Err(Diagnostic::with_details(code, details));
                        }
                        return Err(Diagnostic::new(code, "require"));
                    }
                }
                "set" => {
                    let value = eval(required(step, "value")?, &context, &mut budget)?;
                    set_state(&mut candidate, string(step, "target")?, value)?;
                }
                "increment_checked" => {
                    let amount = eval(required(step, "by")?, &context, &mut budget)?
                        .as_u64()
                        .ok_or_else(|| mismatch("increment_checked"))?;
                    let field = state_field(string(step, "target")?)?;
                    let current = lookup(&candidate, field)?
                        .as_u64()
                        .ok_or_else(|| mismatch(field))?;
                    let next = current
                        .checked_add(amount)
                        .ok_or_else(|| Diagnostic::new("CL_VALUE_OUT_OF_RANGE", field))?;
                    set_state(&mut candidate, &format!("state.{field}"), json!(next))?;
                }
                "append_bounded" => {
                    let value = eval(required(step, "value")?, &context, &mut budget)?;
                    let field = state_field(string(step, "target")?)?;
                    candidate
                        .as_object_mut()
                        .and_then(|object| object.get_mut(field))
                        .and_then(Value::as_array_mut)
                        .ok_or_else(|| mismatch(field))?
                        .push(value);
                }
                "emit" => {
                    let event_type = string(step, "event_type")?;
                    let event = self
                        .program
                        .events
                        .get(event_type)
                        .ok_or_else(|| unknown(event_type))?;
                    let payload = eval_record(required(step, "payload")?, &context, &mut budget)?;
                    validate_value(&event.payload, &payload, &self.program.types)?;
                    emitted.push(StoredEvent {
                        payload,
                        event_type: event_type.into(),
                        visibility: event.visibility.clone(),
                    });
                }
                "schedule_deadline" => {
                    let deadline_id = string(step, "deadline_id")?.to_string();
                    let deadline = self
                        .program
                        .deadlines
                        .get(&deadline_id)
                        .ok_or_else(|| unknown(&deadline_id))?;
                    let due_at_value = eval(required(step, "due_at_ms")?, &context, &mut budget)?;
                    validate_value(
                        &self.program.program.roles.time_type,
                        &due_at_value,
                        &self.program.types,
                    )?;
                    let due_at_ms = due_at_value.as_u64().ok_or_else(|| mismatch("due_at_ms"))?;
                    let event_id_value = eval(required(step, "event_id")?, &context, &mut budget)?;
                    validate_value(
                        &self.program.program.roles.event_id_type,
                        &event_id_value,
                        &self.program.types,
                    )?;
                    let scheduled_event_id = event_id_value
                        .as_str()
                        .ok_or_else(|| mismatch("event_id"))?
                        .to_string();
                    let scheduled_input =
                        eval_record(required(step, "input")?, &context, &mut budget)?;
                    validate_value(&deadline.payload, &scheduled_input, &self.program.types)?;
                    deadlines.insert(
                        deadline_id.clone(),
                        Deadline {
                            deadline_id,
                            due_at_ms,
                            event_id: scheduled_event_id,
                            input: scheduled_input,
                        },
                    );
                }
                "cancel_deadline" => {
                    deadlines.remove(string(step, "deadline_id")?);
                }
                other => return Err(Diagnostic::new("CL_UNKNOWN_KIND", other)),
            }
        }
        if deadlines.len() > MAX_DEADLINES {
            return Err(resource("deadlines_per_transaction"));
        }
        if emitted.len() > MAX_EMITTED_PER_CALL
            || self.events.len() + emitted.len() > self.program.program.limits.max_events as usize
        {
            return Err(resource("emitted_events"));
        }
        self.program.validate_state(&candidate)?;
        validate_projection_bounds(&self.program, &candidate)?;

        self.sequence += 1;
        self.state_version += 1;
        self.state = candidate;
        self.deadlines = deadlines;
        self.events.extend(emitted.clone());
        let public = emitted
            .into_iter()
            .filter(|event| event.visibility == "PUBLIC")
            .map(|event| EmittedEvent {
                payload: event.payload,
                event_type: event.event_type,
            })
            .collect();
        let receipt = Receipt {
            emitted: public,
            event_id: event_id.into(),
            input_hash,
            program_root: self.program_root.clone(),
            sequence: self.sequence,
            session_id: self.session_id.clone(),
            state_version: self.state_version,
        };
        self.receipts.insert(event_id.into(), receipt.clone());
        Ok(receipt)
    }

    #[cfg(test)]
    pub(crate) fn apply_deadline_for_test(
        &mut self,
        deadline_id: &str,
        event_id: &str,
        expected_state_version: u64,
        input: Value,
    ) -> Result<Receipt> {
        let deadline = self
            .program
            .deadlines
            .get(deadline_id)
            .cloned()
            .ok_or_else(|| unknown(deadline_id))?;
        self.execute(
            &deadline.event_type,
            event_id,
            expected_state_version,
            input,
            json!({"id":deadline.id,"kind":"DEADLINE"}),
            None,
        )
    }

    #[cfg(test)]
    pub(crate) fn test_event_types(&self) -> Vec<String> {
        self.events
            .iter()
            .map(|event| event.event_type.clone())
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn test_receipt_count(&self) -> usize {
        self.receipts.len()
    }

    #[cfg(test)]
    pub(crate) fn test_deadline_ids(&self) -> Vec<String> {
        self.deadlines.keys().cloned().collect()
    }

    #[cfg(test)]
    pub(crate) fn test_has_receipt(&self, event_id: &str) -> bool {
        self.receipts.contains_key(event_id)
    }
}

fn evaluate_projection(state: &Value, projection: &ProjectionDef) -> Result<Value> {
    let mut budget = 0;
    let context = EvalContext {
        state,
        before: state,
        input: &Value::Null,
        items: BTreeMap::new(),
    };
    let mut output = Map::new();
    let mut encoded_size = 2_usize;
    for (field, expression) in &projection.fields {
        let value = eval(expression, &context, &mut budget)?;
        let field_size = serde_json::to_vec(field)
            .map_err(|error| wire(error.to_string()))?
            .len();
        let value_size = serde_json::to_vec(&value)
            .map_err(|error| wire(error.to_string()))?
            .len();
        encoded_size = encoded_size
            .checked_add(usize::from(!output.is_empty()))
            .and_then(|size| size.checked_add(field_size))
            .and_then(|size| size.checked_add(1))
            .and_then(|size| size.checked_add(value_size))
            .ok_or_else(|| resource("projection_bytes"))?;
        if encoded_size > MAX_PROJECTION_BYTES {
            return Err(resource("projection_bytes"));
        }
        output.insert(field.clone(), value);
    }
    Ok(Value::Object(output))
}

fn validate_projection_bounds(program: &VerifiedProgram, state: &Value) -> Result<()> {
    for projection in &program.program.projections {
        evaluate_projection(state, projection)?;
    }
    Ok(())
}

struct EvalContext<'a> {
    state: &'a Value,
    before: &'a Value,
    input: &'a Value,
    items: BTreeMap<String, Value>,
}

fn eval(expression: &Value, context: &EvalContext<'_>, steps: &mut usize) -> Result<Value> {
    *steps += 1;
    if *steps > MAX_EXPRESSION_STEPS {
        return Err(resource("expression_steps"));
    }
    let object = expression.as_object().ok_or_else(|| wire("expression"))?;
    match string(object, "kind")? {
        "const" => Ok(required(object, "value")?.clone()),
        "ref" => resolve_ref(string(object, "path")?, context),
        "field" => {
            let record = eval(required(object, "record")?, context, steps)?;
            Ok(lookup(&record, string(object, "name")?)?.clone())
        }
        "not" => Ok(json!(!boolean(eval(
            required(object, "value")?,
            context,
            steps
        )?)?)),
        "eq" => Ok(json!(
            eval(required(object, "left")?, context, steps)?
                == eval(required(object, "right")?, context, steps)?
        )),
        "lt" | "lte" => {
            let left = number(eval(required(object, "left")?, context, steps)?)?;
            let right = number(eval(required(object, "right")?, context, steps)?)?;
            Ok(json!(if string(object, "kind")? == "lt" {
                left < right
            } else {
                left <= right
            }))
        }
        "and" | "or" => {
            let is_and = string(object, "kind")? == "and";
            let items = required(object, "items")?
                .as_array()
                .ok_or_else(|| wire("items"))?;
            let mut answer = is_and;
            for item in items {
                let value = boolean(eval(item, context, steps)?)?;
                if (is_and && !value) || (!is_and && value) {
                    answer = value;
                    break;
                }
            }
            Ok(json!(answer))
        }
        "add_checked" | "sub_checked" => {
            let left = number(eval(required(object, "left")?, context, steps)?)?;
            let right = number(eval(required(object, "right")?, context, steps)?)?;
            let value = if string(object, "kind")? == "add_checked" {
                left.checked_add(right)
            } else {
                left.checked_sub(right)
            }
            .ok_or_else(|| Diagnostic::new("CL_VALUE_OUT_OF_RANGE", "arithmetic"))?;
            Ok(json!(value))
        }
        "bit_test" | "bit_set" => {
            let value = number(eval(required(object, "value")?, context, steps)?)?;
            let bit = number(eval(required(object, "bit")?, context, steps)?)?;
            if bit >= 64 {
                return Err(Diagnostic::new("BIT_INDEX_OUT_OF_RANGE", bit.to_string()));
            }
            if string(object, "kind")? == "bit_test" {
                Ok(json!(value & (1_u64 << bit) != 0))
            } else {
                Ok(json!(value | (1_u64 << bit)))
            }
        }
        "bool_to_u64" => Ok(json!(u64::from(boolean(eval(
            required(object, "value")?,
            context,
            steps,
        )?)?))),
        "if" => {
            let branch = if boolean(eval(required(object, "condition")?, context, steps)?)? {
                "then"
            } else {
                "else"
            };
            eval(required(object, branch)?, context, steps)
        }
        "count" => Ok(json!(
            eval(required(object, "collection")?, context, steps)?
                .as_array()
                .ok_or_else(|| mismatch("count"))?
                .len()
        )),
        "contains" => {
            let collection = eval(required(object, "collection")?, context, steps)?;
            let wanted = eval(required(object, "value")?, context, steps)?;
            Ok(json!(
                collection
                    .as_array()
                    .ok_or_else(|| mismatch("contains"))?
                    .iter()
                    .any(|value| value == &wanted)
            ))
        }
        "any" => {
            let collection = eval(required(object, "collection")?, context, steps)?;
            let item_name = string(object, "item")?;
            for item in collection.as_array().ok_or_else(|| mismatch("any"))? {
                let mut items = context.items.clone();
                items.insert(item_name.into(), item.clone());
                let nested = EvalContext { items, ..*context };
                if boolean(eval(required(object, "predicate")?, &nested, steps)?)? {
                    return Ok(json!(true));
                }
            }
            Ok(json!(false))
        }
        other => Err(Diagnostic::new("CL_CAPABILITY_GAP", other)),
    }
}

fn resolve_ref(path: &str, context: &EvalContext<'_>) -> Result<Value> {
    let mut parts = path.split('.');
    let scope = parts.next().unwrap_or("");
    let field = parts.next();
    if parts.next().is_some() {
        return Err(unknown(path));
    }
    match (scope, field) {
        ("state", Some(field)) => Ok(lookup(context.state, field)?.clone()),
        ("before", Some(field)) => Ok(lookup(context.before, field)?.clone()),
        ("input", Some(field)) => Ok(lookup(context.input, field)?.clone()),
        (item, None) => context
            .items
            .get(item)
            .cloned()
            .ok_or_else(|| unknown(path)),
        _ => Err(unknown(path)),
    }
}

fn eval_record(expression: &Value, context: &EvalContext<'_>, budget: &mut usize) -> Result<Value> {
    let object = expression.as_object().ok_or_else(|| mismatch("record"))?;
    let mut output = Map::new();
    for (field, expression) in object {
        output.insert(field.clone(), eval(expression, context, budget)?);
    }
    Ok(Value::Object(output))
}

fn canonical_hash(value: &Value) -> Result<String> {
    let bytes = serde_json::to_vec(value).map_err(|error| wire(error.to_string()))?;
    Ok(hex_sha256(&bytes))
}

fn state_field(path: &str) -> Result<&str> {
    path.strip_prefix("state.")
        .filter(|field| !field.is_empty() && !field.contains('.'))
        .ok_or_else(|| unknown(path))
}

fn set_state(state: &mut Value, path: &str, value: Value) -> Result<()> {
    let field = state_field(path)?;
    state
        .as_object_mut()
        .ok_or_else(|| mismatch("state"))?
        .insert(field.into(), value);
    Ok(())
}

fn lookup<'a>(value: &'a Value, field: &str) -> Result<&'a Value> {
    value
        .as_object()
        .and_then(|object| object.get(field))
        .ok_or_else(|| unknown(field))
}

fn string<'a>(object: &'a Map<String, Value>, name: &str) -> Result<&'a str> {
    object
        .get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| wire(name))
}

fn required<'a>(object: &'a Map<String, Value>, name: &str) -> Result<&'a Value> {
    object.get(name).ok_or_else(|| wire(name))
}

fn number(value: Value) -> Result<u64> {
    value.as_u64().ok_or_else(|| mismatch("bounded_u64"))
}

fn boolean(value: Value) -> Result<bool> {
    value.as_bool().ok_or_else(|| mismatch("bool"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    use std::path::Path;

    fn assert_subset(actual: &Value, expected: &Value, label: &str) {
        if let Some(expected) = expected.as_object() {
            let actual = actual
                .as_object()
                .unwrap_or_else(|| panic!("{label}: object"));
            for (key, value) in expected {
                assert_subset(
                    actual.get(key).unwrap_or(&Value::Null),
                    value,
                    &format!("{label}.{key}"),
                );
            }
        } else {
            assert_eq!(actual, expected, "{label}");
        }
    }

    fn patch_value(target: &mut Value, dotted: &str, value: Value) {
        let parts: Vec<_> = dotted.split('.').collect();
        let mut cursor = target;
        for part in &parts[..parts.len() - 1] {
            cursor = if let Ok(index) = part.parse::<usize>() {
                &mut cursor.as_array_mut().unwrap()[index]
            } else {
                cursor.as_object_mut().unwrap().get_mut(*part).unwrap()
            };
        }
        cursor
            .as_object_mut()
            .unwrap()
            .insert(parts.last().unwrap().to_string(), value);
    }

    fn apply_mutation(source: &mut Value, mutation: &str) {
        match mutation {
            "duplicate_first_event" => {
                let first = source["events"][0].clone();
                source["events"].as_array_mut().unwrap().push(first);
            }
            "remove_state_read_effect" | "remove_state_write_effect" => {
                let removed = if mutation == "remove_state_read_effect" {
                    "STATE_READ"
                } else {
                    "STATE_WRITE"
                };
                source["transactions"][0]["effects"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|value| value != removed);
            }
            "remove_shield_projection" => {
                source["projections"][0]["fields"]
                    .as_object_mut()
                    .unwrap()
                    .remove("shield_remaining");
            }
            "remove_deadline_transaction" => {
                source["transactions"].as_array_mut().unwrap().remove(0);
            }
            "" => {}
            other => panic!("unknown mutation {other}"),
        }
    }

    fn shield_fingerprint(program: VerifiedProgram) -> Value {
        let mut deadlines = Session::start(program.clone(), "mutation-deadline", None).unwrap();
        let first = deadlines
            .apply_deadline_for_test(
                "round.deadline",
                "d1",
                0,
                json!({"due_at_ms":1,"marker":1,"round":1}),
            )
            .unwrap();
        let second = deadlines
            .apply_deadline_for_test(
                "round.deadline",
                "d2",
                1,
                json!({"due_at_ms":2,"marker":1,"round":2}),
            )
            .unwrap();
        let mut terminal = Session::start(program, "mutation-terminal", None).unwrap();
        terminal
            .apply_command(CommandInput {
                command_id: "shield.finish".into(),
                event_id: "finish".into(),
                expected_state_version: 0,
                input: json!({}),
            })
            .unwrap();
        json!({
            "first":first,
            "projection":deadlines.default_projection().unwrap(),
            "second":second,
            "state":deadlines.state(),
            "terminal":terminal.state(),
        })
    }

    fn deadline_drain_program() -> VerifiedProgram {
        let reference = |path: &str| json!({"kind":"ref","path":path});
        let constant =
            |type_id: &str, value: Value| json!({"kind":"const","type":type_id,"value":value});
        let schedule = |deadline_id: &str,
                        transaction: &str,
                        event_id: Value,
                        remaining: Value,
                        when: Option<Value>| {
            let mut value = json!({
                "deadline_id":deadline_id,
                "due_at_ms":reference("input.due_at_ms"),
                "event_id":event_id.clone(),
                "input":{"due_at_ms":reference("input.due_at_ms"),"event_id":event_id,"remaining":remaining},
                "kind":"schedule_deadline",
                "transaction":transaction,
            });
            if let Some(when) = when {
                value["when"] = when;
            }
            value
        };
        let chain_steps: Vec<_> = (1..=64).map(|remaining| schedule(
            "chain.deadline", "chain.deadline", constant("EventId", json!(format!("chain-{}", remaining - 1))),
            json!({"kind":"sub_checked","left":reference("input.remaining"),"right":constant("Count",json!(1))}),
            Some(json!({"kind":"eq","left":reference("input.remaining"),"right":constant("Count",json!(remaining))})),
        )).collect();
        let source = json!({
            "commands":[
                {"id":"schedule.same","input":"ScheduleInput","transaction":"schedule.same"},
                {"id":"schedule.chain","input":"ScheduleInput","transaction":"schedule.chain"},
                {"id":"noop","input":"Empty","transaction":"noop"}],
            "deadlines":[
                {"event_type":"same.deadline","id":"same.deadline","payload":"ScheduleInput"},
                {"event_type":"chain.deadline","id":"chain.deadline","payload":"ScheduleInput"}],
            "diagnostics":[],"domain":"clickstack.program","events":[],"language_version":1,
            "limits":{"max_events":1,"max_state_bytes":256},
            "privacy":{"default":"PRIVATE","fields":{"state.terminal":"PUBLIC"}},
            "projections":[{"fields":{"terminal":reference("state.terminal")},"id":"public","visibility":"PUBLIC"}],
            "roles":{"boolean_type":"Bool","count_type":"Count","event_id_type":"EventId","terminal_path":"state.terminal","time_type":"TimeMs"},
            "schema_version":1,"state":{"fields":{"terminal":"Bool"},"initial":{"terminal":false},"type":"State"},
            "transactions":[
                {"effects":["DEADLINE_SCHEDULE"],"id":"schedule.same","input":"ScheduleInput","steps":[schedule("same.deadline","same.deadline",reference("input.event_id"),reference("input.remaining"),None)],"trigger":{"command":"schedule.same"}},
                {"effects":["DEADLINE_SCHEDULE"],"id":"schedule.chain","input":"ScheduleInput","steps":[schedule("chain.deadline","chain.deadline",reference("input.event_id"),reference("input.remaining"),None)],"trigger":{"command":"schedule.chain"}},
                {"effects":[],"id":"noop","input":"Empty","steps":[],"trigger":{"command":"noop"}},
                {"effects":["DEADLINE_SCHEDULE"],"id":"same.deadline","input":"ScheduleInput","steps":[schedule("same.deadline","same.deadline",reference("input.event_id"),reference("input.remaining"),None)],"trigger":{"deadline":"same.deadline"}},
                {"effects":["DEADLINE_SCHEDULE"],"id":"chain.deadline","input":"ScheduleInput","steps":chain_steps,"trigger":{"deadline":"chain.deadline"}}],
            "types":[
                {"id":"Bool","kind":"bool"},{"id":"Count","kind":"bounded_u64","max":64,"min":0},
                {"id":"TimeMs","kind":"bounded_u64","max":9007199254740991_u64,"min":0},{"brand":"event","id":"EventId","kind":"branded_id"},
                {"fields":{},"id":"Empty","kind":"record"},{"fields":{"due_at_ms":"TimeMs","event_id":"EventId","remaining":"Count"},"id":"ScheduleInput","kind":"record"},
                {"fields":{"terminal":"Bool"},"id":"State","kind":"record"}]
        });
        VerifiedProgram::parse(&serde_json::to_vec(&source).unwrap()).unwrap()
    }

    #[test]
    fn computed_event_and_deadline_payloads_are_type_checked_before_commit() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let bytes = fs::read(
            root.join("fixtures/clickstack-language/v1/application/generic-counter.click.json"),
        )
        .unwrap();
        let mut source: Value = serde_json::from_slice(&bytes).unwrap();
        let overflow = json!({
            "kind":"add_checked",
            "left":{"kind":"ref","path":"input.amount"},
            "right":{"kind":"const","type":"Counter","value":1}
        });

        source["commands"].as_array_mut().unwrap().push(json!({
            "id":"overflow.emit","input":"IncrementInput","transaction":"overflow.emit"
        }));
        source["transactions"].as_array_mut().unwrap().push(json!({
            "effects":["EVENT_EMIT"],"id":"overflow.emit","input":"IncrementInput",
            "steps":[{"event_type":"generic.incremented","kind":"emit","payload":{"value":overflow.clone()}}],
            "trigger":{"command":"overflow.emit"}
        }));
        let program = VerifiedProgram::parse(&serde_json::to_vec(&source).unwrap()).unwrap();
        let mut session = Session::start(program, "emit-bounds", None).unwrap();
        let before = session.state().clone();
        let error = session
            .apply_command(CommandInput {
                command_id: "overflow.emit".into(),
                event_id: "emit-1".into(),
                expected_state_version: 0,
                input: json!({"amount":9}),
            })
            .unwrap_err();
        assert_eq!(error.code, "CL_VALUE_OUT_OF_RANGE");
        assert_eq!(session.state(), &before);
        assert_eq!(session.state_version(), 0);

        source["commands"].as_array_mut().unwrap().push(json!({
            "id":"overflow.schedule","input":"IncrementInput","transaction":"overflow.schedule"
        }));
        source["commands"]
            .as_array_mut()
            .unwrap()
            .retain(|command| command["id"] != "generic.schedule");
        source["transactions"]
            .as_array_mut()
            .unwrap()
            .retain(|transaction| transaction["id"] != "generic.schedule");
        source["deadlines"][0]["payload"] = json!("IncrementInput");
        let timeout = source["transactions"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|transaction| transaction["id"] == "generic.timeout")
            .unwrap();
        timeout["input"] = json!("IncrementInput");
        source["transactions"].as_array_mut().unwrap().push(json!({
            "effects":["DEADLINE_SCHEDULE"],"id":"overflow.schedule","input":"IncrementInput",
            "steps":[{
                "deadline_id":"generic.timeout",
                "due_at_ms":{"kind":"const","type":"TimeMs","value":0},
                "event_id":{"kind":"const","type":"EventId","value":"overflow-deadline"},
                "input":{"amount":overflow},
                "kind":"schedule_deadline","transaction":"generic.timeout"
            }],
            "trigger":{"command":"overflow.schedule"}
        }));
        let program = VerifiedProgram::parse(&serde_json::to_vec(&source).unwrap()).unwrap();
        let mut session = Session::start(program, "deadline-bounds", None).unwrap();
        let before = session.state().clone();
        let error = session
            .apply_command(CommandInput {
                command_id: "overflow.schedule".into(),
                event_id: "schedule-1".into(),
                expected_state_version: 0,
                input: json!({"amount":9}),
            })
            .unwrap_err();
        assert_eq!(error.code, "CL_VALUE_OUT_OF_RANGE");
        assert_eq!(session.state(), &before);
        assert_eq!(session.state_version(), 0);
        assert!(session.advance_time(0).unwrap().is_empty());

        let mut source: Value = serde_json::from_slice(&bytes).unwrap();
        let schedule = source["transactions"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|transaction| transaction["id"] == "generic.schedule")
            .unwrap();
        schedule["steps"][0]["due_at_ms"] = json!({
            "kind":"add_checked",
            "left":{"kind":"ref","path":"input.due_at_ms"},
            "right":{"kind":"const","type":"TimeMs","value":9007199254740991_u64}
        });
        let program = VerifiedProgram::parse(&serde_json::to_vec(&source).unwrap()).unwrap();
        let mut session = Session::start(program, "deadline-time-bounds", None).unwrap();
        let before = session.state().clone();
        let error = session
            .apply_command(CommandInput {
                command_id: "generic.schedule".into(),
                event_id: "schedule-time-1".into(),
                expected_state_version: 0,
                input: json!({"due_at_ms":1,"event_id":"time-overflow"}),
            })
            .unwrap_err();
        assert_eq!(error.code, "CL_VALUE_OUT_OF_RANGE");
        assert_eq!(session.state(), &before);
        assert_eq!(session.state_version(), 0);
        assert!(session.advance_time(9007199254740991).unwrap().is_empty());
    }

    #[test]
    fn computed_source_diagnostic_details_are_bounded_and_failure_atomic() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let bytes = fs::read(
            root.join("fixtures/clickstack-language/v1/application/generic-counter.click.json"),
        )
        .unwrap();
        let mut source: Value = serde_json::from_slice(&bytes).unwrap();
        source["types"].as_array_mut().unwrap().push(json!({
            "fields":{"instruction":"Counter"},"id":"ComputedDetails","kind":"record"
        }));
        source["diagnostics"].as_array_mut().unwrap().push(json!({
            "code":"COMPUTED_FAILURE","details_type":"ComputedDetails"
        }));
        source["transactions"][0]["steps"][0] = json!({
            "code":"COMPUTED_FAILURE",
            "condition":{"kind":"const","type":"Bool","value":false},
            "details":{"instruction":{
                "kind":"add_checked",
                "left":{"kind":"ref","path":"input.amount"},
                "right":{"kind":"const","type":"Counter","value":1}
            }},
            "kind":"require"
        });
        let program = VerifiedProgram::parse(&serde_json::to_vec(&source).unwrap()).unwrap();
        let mut session = Session::start(program, "diagnostic-bounds", None).unwrap();
        let before = session.state().clone();
        let error = session
            .apply_command(CommandInput {
                command_id: "generic.increment".into(),
                event_id: "computed-details".into(),
                expected_state_version: 0,
                input: json!({"amount":9}),
            })
            .unwrap_err();
        assert_eq!(error.code, "CL_VALUE_OUT_OF_RANGE");
        assert_eq!(session.state(), &before);
        assert_eq!(session.state_version(), 0);
        assert_eq!(session.test_receipt_count(), 0);
        assert!(session.test_event_types().is_empty());
        assert!(session.test_deadline_ids().is_empty());
    }

    #[test]
    fn rescheduled_due_replay_is_bounded_without_rolling_back_committed_transition() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let bytes = fs::read(
            root.join("fixtures/clickstack-language/v1/application/generic-counter.click.json"),
        )
        .unwrap();
        let mut source: Value = serde_json::from_slice(&bytes).unwrap();
        source["deadlines"][0]["payload"] = json!("ScheduleInput");
        let timeout = source["transactions"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|transaction| transaction["id"] == "generic.timeout")
            .unwrap();
        timeout["effects"] = json!(["DEADLINE_SCHEDULE"]);
        timeout["input"] = json!("ScheduleInput");
        timeout["steps"] = json!([{
            "deadline_id":"generic.timeout",
            "due_at_ms":{"kind":"ref","path":"input.due_at_ms"},
            "event_id":{"kind":"ref","path":"input.event_id"},
            "input":{
                "due_at_ms":{"kind":"ref","path":"input.due_at_ms"},
                "event_id":{"kind":"ref","path":"input.event_id"}
            },
            "kind":"schedule_deadline",
            "transaction":"generic.timeout"
        }]);
        let scheduler = source["transactions"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|transaction| transaction["id"] == "generic.schedule")
            .unwrap();
        scheduler["steps"][0]["input"] = json!({
            "due_at_ms":{"kind":"ref","path":"input.due_at_ms"},
            "event_id":{"kind":"ref","path":"input.event_id"}
        });
        let program = VerifiedProgram::parse(&serde_json::to_vec(&source).unwrap()).unwrap();
        let mut session = Session::start(program, "loop-session", None).unwrap();
        session
            .apply_command(CommandInput {
                command_id: "generic.schedule".into(),
                event_id: "schedule".into(),
                expected_state_version: 0,
                input: json!({"due_at_ms":1,"event_id":"loop"}),
            })
            .unwrap();
        let error = session.advance_time(1).unwrap_err();
        assert_eq!(error.code, "CL_RESOURCE_LIMIT");
        assert_eq!(
            error.details,
            json!({"detail":"deadline_attempts_per_advance"})
        );
        assert_eq!(
            session.state_version(),
            2,
            "first deadline commit remains authoritative"
        );
    }

    #[test]
    fn raw_command_fails_closed_until_due_deadlines_are_advanced() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let program = VerifiedProgram::parse(
            &fs::read(
                root.join("fixtures/clickstack-language/v1/application/deadline-shield.click.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let mut session = Session::start(program, "deadline-admission", None).unwrap();
        session
            .apply_command(CommandInput {
                command_id: "shield.schedule".into(),
                event_id: "schedule".into(),
                expected_state_version: 0,
                input: json!({"due_at_ms":0,"event_id":"deadline","marker":1,"round":1}),
            })
            .unwrap();
        let error = session
            .apply_command(CommandInput {
                command_id: "shield.finish".into(),
                event_id: "finish".into(),
                expected_state_version: 1,
                input: json!({}),
            })
            .unwrap_err();
        assert_eq!(error.code, "CL_VALUE_OUT_OF_RANGE");
        assert_eq!(error.details, json!({"detail":"advance_time_required"}));
        assert_eq!(session.state_version(), 1);
        assert_eq!(session.advance_time(0).unwrap().len(), 1);
    }

    #[test]
    fn oversized_candidate_projection_is_rejected_before_commit() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut source: Value = serde_json::from_slice(
            &fs::read(
                root.join("fixtures/clickstack-language/v1/application/generic-counter.click.json"),
            )
            .unwrap(),
        )
        .unwrap();
        source["limits"]["max_state_bytes"] = json!(1_048_576);
        source["types"].as_array_mut().unwrap().extend([
            json!({"brand":"projection-boundary","id":"LongId","kind":"branded_id"}),
            json!({"fields":{"value":"LongId"},"id":"SetLongInput","kind":"record"}),
        ]);
        source["state"]["fields"]["long"] = json!("LongId");
        source["state"]["initial"]["long"] = json!("x");
        source["types"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|value| value["id"] == "GenericState")
            .unwrap()["fields"]["long"] = json!("LongId");
        source["privacy"]["fields"]["state.long"] = json!("PUBLIC");
        let fields = (0..64)
            .map(|index| {
                (
                    format!("copy_{index:02}"),
                    json!({"kind":"ref","path":"state.long"}),
                )
            })
            .collect::<Map<_, _>>();
        source["projections"] = json!([{
            "fields":fields,
            "id":"generic.public",
            "visibility":"PUBLIC"
        }]);
        source["commands"].as_array_mut().unwrap().push(json!({
            "id":"generic.set_long",
            "input":"SetLongInput",
            "transaction":"generic.set_long"
        }));
        source["transactions"].as_array_mut().unwrap().push(json!({
            "effects":["STATE_READ","STATE_WRITE"],
            "id":"generic.set_long",
            "input":"SetLongInput",
            "steps":[{"kind":"set","target":"state.long","value":{"kind":"ref","path":"input.value"}}],
            "trigger":{"command":"generic.set_long"}
        }));
        let program = VerifiedProgram::parse(&serde_json::to_vec(&source).unwrap()).unwrap();
        let mut session = Session::start(program, "projection-boundary", None).unwrap();
        let before = session.state().clone();
        let error = session
            .apply_command(CommandInput {
                command_id: "generic.set_long".into(),
                event_id: "large-projection".into(),
                expected_state_version: 0,
                input: json!({"value":"x".repeat(196_000)}),
            })
            .unwrap_err();
        assert_eq!(error.code, "CL_RESOURCE_LIMIT");
        assert_eq!(error.details, json!({"detail":"projection_bytes"}));
        assert_eq!(session.state(), &before);
        assert_eq!(session.state_version(), 0);
        assert_eq!(session.test_receipt_count(), 0);
    }

    #[test]
    fn accepted_runtime_oracle_vectors_execute_on_rust_kernel() {
        let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("fixtures/clickstack-language/v1");
        let oracle: Value =
            serde_json::from_slice(&fs::read(fixture_root.join("oracle.canonical.json")).unwrap())
                .unwrap();
        for case in oracle["cases"].as_array().unwrap() {
            let program_bytes =
                fs::read(fixture_root.join(case["program"].as_str().unwrap())).unwrap();
            let program = VerifiedProgram::parse(&program_bytes).unwrap();
            let initial = case.get("initial").cloned();
            let session_ids: Vec<String> = case
                .get("sessions")
                .and_then(Value::as_array)
                .map(|values| {
                    values
                        .iter()
                        .map(|value| value.as_str().unwrap().to_string())
                        .collect()
                })
                .unwrap_or_else(|| {
                    let mut values: Vec<_> = case["operations"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter_map(|operation| {
                            operation["session_id"].as_str().map(str::to_string)
                        })
                        .collect();
                    values.sort();
                    values.dedup();
                    values
                });
            let mut sessions: BTreeMap<String, Session> = session_ids
                .iter()
                .map(|id| {
                    (
                        id.clone(),
                        Session::start(program.clone(), id.clone(), initial.clone()).unwrap(),
                    )
                })
                .collect();
            let mut last_error: Option<Diagnostic> = None;
            let mut last_receipt = None;
            let mut responses = 0_u64;
            let mut outcomes = Vec::new();
            let mut unknown = BTreeMap::<(String, String), ()>::new();
            let mut unknown_resolved = false;
            for operation in case["operations"].as_array().unwrap() {
                let session_id = operation["session_id"].as_str().unwrap();
                let session = sessions.get_mut(session_id).unwrap();
                let operation_event_id = operation["event_id"].as_str().unwrap();
                let had_receipt = session.test_has_receipt(operation_event_id);
                let result = (|| -> Result<Receipt> {
                    if let Some(now) = operation.get("now_ms").and_then(Value::as_u64) {
                        session.advance_time(now)?;
                    }
                    if let Some(deadline) = operation
                        .get("harness_internal_deadline_id")
                        .and_then(Value::as_str)
                    {
                        let allowed = [
                            "drop_response_after_commit",
                            "event_id",
                            "expected_state_version",
                            "harness_internal_deadline_id",
                            "input",
                            "now_ms",
                            "session_id",
                        ];
                        if operation
                            .as_object()
                            .unwrap()
                            .keys()
                            .any(|key| !allowed.contains(&key.as_str()))
                        {
                            return Err(wire("deadline envelope"));
                        }
                        session.apply_deadline_for_test(
                            deadline,
                            operation["event_id"].as_str().unwrap(),
                            operation["expected_state_version"].as_u64().unwrap(),
                            operation["input"].clone(),
                        )
                    } else {
                        let allowed = [
                            "command_id",
                            "drop_response_after_commit",
                            "event_id",
                            "expected_state_version",
                            "input",
                            "now_ms",
                            "session_id",
                        ];
                        if operation
                            .as_object()
                            .unwrap()
                            .keys()
                            .any(|key| !allowed.contains(&key.as_str()))
                        {
                            return Err(wire("command envelope"));
                        }
                        session.apply_command(CommandInput {
                            command_id: operation["command_id"].as_str().unwrap_or("").into(),
                            event_id: operation["event_id"].as_str().unwrap().into(),
                            expected_state_version: operation["expected_state_version"]
                                .as_u64()
                                .unwrap(),
                            input: operation["input"].clone(),
                        })
                    }
                })();
                match result {
                    Ok(receipt) => {
                        let was_replay = had_receipt;
                        responses += 1;
                        let key = (session_id.to_string(), receipt.event_id.clone());
                        if operation
                            .get("drop_response_after_commit")
                            .and_then(Value::as_bool)
                            == Some(true)
                        {
                            unknown.insert(key, ());
                            outcomes.push("UNKNOWN".to_string());
                        } else if was_replay {
                            if unknown.remove(&key).is_some() {
                                unknown_resolved = true;
                            }
                            outcomes.push("REPLAY".to_string());
                        } else {
                            outcomes.push("COMMITTED".to_string());
                        }
                        last_receipt = Some(receipt);
                    }
                    Err(error) => {
                        outcomes.push(error.code.clone());
                        last_error = Some(error);
                    }
                }
            }
            let primary = sessions.values().next().unwrap();
            let mut actual = json!({
                "deadlines":primary.test_deadline_ids(),
                "events":primary.test_event_types(),
                "outcomes":outcomes,
                "projection":primary.default_projection().unwrap(),
                "receipt_events":last_receipt.as_ref().map(|receipt| receipt.emitted.iter().map(|event| event.event_type.clone()).collect::<Vec<_>>()).unwrap_or_default(),
                "receipts":primary.test_receipt_count(),
                "responses":responses,
                "state":primary.state(),
                "state_version":primary.state_version(),
            });
            if let Some(error) = last_error {
                actual["error"] = json!(error.code);
                actual["error_details"] = error.details;
            }
            if unknown_resolved {
                actual["unknown_resolved"] = json!(true);
            }
            if case["expected"].get("sessions").is_some() {
                actual["sessions"] = Value::Object(
                    sessions
                        .iter()
                        .map(|(id, session)| (id.clone(), session.state().clone()))
                        .collect(),
                );
            }
            assert_subset(&actual, &case["expected"], case["id"].as_str().unwrap());
        }
    }

    #[test]
    fn accepted_mutations_are_rejected_or_change_real_execution() {
        let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("fixtures/clickstack-language/v1");
        let mutations: Value = serde_json::from_slice(
            &fs::read(fixture_root.join("mutation-cases.canonical.json")).unwrap(),
        )
        .unwrap();
        let base: Value = serde_json::from_slice(
            &fs::read(fixture_root.join(mutations["program"].as_str().unwrap())).unwrap(),
        )
        .unwrap();
        let baseline = shield_fingerprint(
            VerifiedProgram::parse(&serde_json::to_vec(&base).unwrap()).unwrap(),
        );
        for test in mutations["cases"].as_array().unwrap() {
            let mut candidate = base.clone();
            apply_mutation(
                &mut candidate,
                test.get("mutation").and_then(Value::as_str).unwrap_or(""),
            );
            if let Some(patches) = test.get("patch").and_then(Value::as_object) {
                for (path, value) in patches {
                    patch_value(&mut candidate, path, value.clone());
                }
            }
            let parsed = VerifiedProgram::parse(&serde_json::to_vec(&candidate).unwrap());
            match test["expect"].as_str().unwrap() {
                "REJECTED" => assert!(parsed.is_err(), "{} survived", test["id"]),
                "BEHAVIOR_CHANGED" => {
                    let actual = shield_fingerprint(parsed.unwrap());
                    assert_ne!(actual, baseline, "{} did not change execution", test["id"]);
                }
                other => panic!("unknown expectation {other}"),
            }
        }
    }

    #[test]
    fn accepted_deadline_drain_boundaries_execute_exactly() {
        let fixture_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("fixtures/clickstack-language/v1");
        let fixture: Value = serde_json::from_slice(
            &fs::read(fixture_root.join("deadline-drain-hostile.canonical.json")).unwrap(),
        )
        .unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            let first = &case["operations"][0];
            let second = &case["operations"][1];
            let mut session = Session::start(
                deadline_drain_program(),
                first["session_id"].as_str().unwrap(),
                None,
            )
            .unwrap();
            session
                .apply_command(CommandInput {
                    command_id: first["command_id"].as_str().unwrap().into(),
                    event_id: first["event_id"].as_str().unwrap().into(),
                    expected_state_version: first["expected_state_version"].as_u64().unwrap(),
                    input: first["input"].clone(),
                })
                .unwrap();
            let advance = session.advance_time(second["now_ms"].as_u64().unwrap());
            let mut last_error = None;
            if let Err(error) = advance {
                last_error = Some(error.code);
            }
            let mut outcomes = vec!["COMMITTED".to_string()];
            if last_error.is_none() {
                let result = session.apply_command(CommandInput {
                    command_id: second["command_id"].as_str().unwrap().into(),
                    event_id: second["event_id"].as_str().unwrap().into(),
                    expected_state_version: second["expected_state_version"].as_u64().unwrap(),
                    input: second["input"].clone(),
                });
                match result {
                    Ok(_) => outcomes.push("COMMITTED".into()),
                    Err(error) => {
                        outcomes.push(error.code.clone());
                        last_error = Some(error.code);
                    }
                }
            } else {
                outcomes.push(last_error.clone().unwrap());
            }
            let mut actual = json!({
                "deadlines":session.test_deadline_ids(),"events":session.test_event_types(),"outcomes":outcomes,
                "receipts":session.test_receipt_count(),"responses":if last_error.is_some(){1}else{2},
                "state":session.state(),"state_version":session.state_version(),
            });
            if let Some(error) = last_error {
                actual["error"] = json!(error);
            }
            assert_subset(&actual, &case["expected"], case["id"].as_str().unwrap());
        }
    }
}
