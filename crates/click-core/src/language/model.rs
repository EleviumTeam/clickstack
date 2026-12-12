use super::diagnostic::{Diagnostic, Result, mismatch, resource, unknown, wire};
use crate::{StrictValue, check_json_depth, hex_sha256, map_json_error};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const PROGRAM_MAX_BYTES: usize = 1_048_576;
const MAX_EXPRESSION_DEPTH: usize = 32;
const MAX_EXPRESSION_STEPS: usize = 4_096;
const MAX_COLLECTION_ITEMS: u64 = 128;
const MAX_EVENTS: u64 = 1_024;
const MAX_STATE_BYTES: u64 = 1_048_576;
const MAX_DIAGNOSTIC_DECLARATIONS: usize = 64;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    pub commands: Vec<CommandDef>,
    pub deadlines: Vec<DeadlineDef>,
    pub diagnostics: Vec<SourceDiagnosticDef>,
    pub domain: String,
    pub events: Vec<EventDef>,
    pub language_version: u32,
    pub limits: Limits,
    pub privacy: Privacy,
    pub projections: Vec<ProjectionDef>,
    pub roles: Roles,
    pub schema_version: u32,
    pub state: StateDef,
    pub transactions: Vec<TransactionDef>,
    pub types: Vec<TypeDef>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceDiagnosticDef {
    pub code: String,
    pub default_detail: Option<String>,
    pub details_type: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CommandDef {
    pub id: String,
    pub input: String,
    pub transaction: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DeadlineDef {
    pub event_type: String,
    pub id: String,
    pub payload: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EventDef {
    pub id: String,
    pub payload: String,
    pub visibility: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub max_events: u64,
    pub max_state_bytes: u64,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Privacy {
    pub default: String,
    pub fields: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectionDef {
    pub fields: BTreeMap<String, Value>,
    pub id: String,
    pub visibility: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Roles {
    pub boolean_type: String,
    pub count_type: String,
    pub event_id_type: String,
    pub terminal_path: String,
    pub time_type: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StateDef {
    pub fields: BTreeMap<String, String>,
    pub initial: Value,
    #[serde(rename = "type")]
    pub type_id: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TransactionDef {
    pub effects: Vec<String>,
    pub id: String,
    pub input: String,
    pub steps: Vec<Value>,
    pub trigger: Trigger,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Trigger {
    pub command: Option<String>,
    pub deadline: Option<String>,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypeDef {
    pub id: String,
    pub kind: String,
    pub min: Option<u64>,
    pub max: Option<u64>,
    pub brand: Option<String>,
    pub fields: Option<BTreeMap<String, String>>,
    pub item_type: Option<String>,
    pub max_items: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct VerifiedProgram {
    pub(crate) profile: super::profile::LanguageProfile,
    pub(crate) program: Program,
    pub(crate) canonical_bytes: Vec<u8>,
    pub(crate) source_id: String,
    pub(crate) types: BTreeMap<String, TypeDef>,
    pub(crate) commands: BTreeMap<String, CommandDef>,
    pub(crate) transactions: BTreeMap<String, TransactionDef>,
    pub(crate) events: BTreeMap<String, EventDef>,
    pub(crate) deadlines: BTreeMap<String, DeadlineDef>,
    pub(crate) diagnostics: BTreeMap<String, SourceDiagnosticDef>,
}

impl VerifiedProgram {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > PROGRAM_MAX_BYTES {
            return Err(resource("program_bytes"));
        }
        check_json_depth(bytes).map_err(|error| wire(error.to_string()))?;
        let strict: StrictValue = serde_json::from_slice(bytes)
            .map_err(|error| wire(map_json_error(error).to_string()))?;
        let value = strict.to_json();
        let canonical_bytes =
            serde_json::to_vec(&value).map_err(|error| wire(error.to_string()))?;
        let program: Program =
            serde_json::from_value(value).map_err(|error| wire(error.to_string()))?;
        Self::verify(program, canonical_bytes)
    }

    fn verify(program: Program, canonical_bytes: Vec<u8>) -> Result<Self> {
        let profile = super::profile::language_profile(program.language_version)
            .ok_or_else(|| Diagnostic::new("CL_UNKNOWN_SCHEMA", "program"))?;
        if program.schema_version != 1 || program.domain != "clickstack.program" {
            return Err(Diagnostic::new("CL_UNKNOWN_SCHEMA", "program"));
        }
        unique_ids(program.types.iter().map(|v| &v.id))?;
        unique_ids(program.transactions.iter().map(|v| &v.id))?;
        unique_ids(program.commands.iter().map(|v| &v.id))?;
        unique_ids(program.deadlines.iter().map(|v| &v.id))?;
        unique_ids(program.events.iter().map(|v| &v.id))?;
        unique_ids(program.projections.iter().map(|v| &v.id))?;
        unique_ids(program.diagnostics.iter().map(|v| &v.code))?;
        if program.diagnostics.len() > MAX_DIAGNOSTIC_DECLARATIONS {
            return Err(resource("diagnostic_declarations"));
        }
        let types: BTreeMap<_, _> = program
            .types
            .iter()
            .cloned()
            .map(|v| (v.id.clone(), v))
            .collect();
        for value in types.values() {
            validate_type(value, &types, profile.record_fields)?;
        }
        let diagnostics: BTreeMap<_, _> = program
            .diagnostics
            .iter()
            .cloned()
            .map(|value| (value.code.clone(), value))
            .collect();
        for declaration in diagnostics.values() {
            if is_kernel_diagnostic(&declaration.code) {
                return Err(Diagnostic::new("CL_DUPLICATE_ID", &declaration.code));
            }
            let details = types
                .get(&declaration.details_type)
                .filter(|value| value.kind == "record")
                .ok_or_else(|| mismatch(&declaration.details_type))?;
            if let Some(default) = &declaration.default_detail {
                let fields = details
                    .fields
                    .as_ref()
                    .ok_or_else(|| mismatch("default_detail"))?;
                if fields.len() != 1 || !fields.contains_key("detail") {
                    return Err(mismatch(format!("{}.default_detail", declaration.code)));
                }
                let detail_type = types
                    .get(&fields["detail"])
                    .filter(|value| value.kind == "branded_id")
                    .ok_or_else(|| mismatch(format!("{}.default_detail", declaration.code)))?;
                validate_value(&detail_type.id, &Value::String(default.clone()), &types)?;
            }
        }
        validate_role(&types, &program.roles.boolean_type, "bool")?;
        validate_role(&types, &program.roles.count_type, "bounded_u64")?;
        validate_role(&types, &program.roles.event_id_type, "branded_id")?;
        validate_role(&types, &program.roles.time_type, "bounded_u64")?;
        if lookup_path_type(
            &program.roles.terminal_path,
            &TypeEnv {
                scopes: BTreeMap::from([("state".into(), program.state.fields.clone())]),
            },
        )? != program.roles.boolean_type
        {
            return Err(mismatch("terminal_path"));
        }
        let state_type = types
            .get(&program.state.type_id)
            .ok_or_else(|| unknown(&program.state.type_id))?;
        if state_type.kind != "record" || state_type.fields.as_ref() != Some(&program.state.fields)
        {
            return Err(mismatch("state.fields"));
        }
        validate_value(&program.state.type_id, &program.state.initial, &types)?;
        if canonical_len(&program.state.initial)? > program.limits.max_state_bytes as usize {
            return Err(resource("initial max_state_bytes"));
        }
        if program.limits.max_events == 0 || program.limits.max_events > MAX_EVENTS {
            return Err(resource("max_events"));
        }
        if program.limits.max_state_bytes == 0 || program.limits.max_state_bytes > MAX_STATE_BYTES {
            return Err(resource("max_state_bytes"));
        }
        if program.privacy.default != "PRIVATE" {
            return Err(Diagnostic::new("CL_EFFECT_VIOLATION", "privacy default"));
        }
        let expected: BTreeSet<_> = program
            .state
            .fields
            .keys()
            .map(|f| format!("state.{f}"))
            .collect();
        if program
            .privacy
            .fields
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>()
            != expected
        {
            return Err(wire("privacy fields"));
        }
        if program
            .privacy
            .fields
            .values()
            .any(|v| v != "PUBLIC" && v != "PRIVATE")
        {
            return Err(Diagnostic::new("CL_UNKNOWN_KIND", "privacy classification"));
        }
        let transactions: BTreeMap<_, _> = program
            .transactions
            .iter()
            .cloned()
            .map(|v| (v.id.clone(), v))
            .collect();
        let commands: BTreeMap<_, _> = program
            .commands
            .iter()
            .cloned()
            .map(|v| (v.id.clone(), v))
            .collect();
        let events: BTreeMap<_, _> = program
            .events
            .iter()
            .cloned()
            .map(|v| (v.id.clone(), v))
            .collect();
        let deadlines: BTreeMap<_, _> = program
            .deadlines
            .iter()
            .cloned()
            .map(|v| (v.id.clone(), v))
            .collect();
        for command in commands.values() {
            if !types.contains_key(&command.input) {
                return Err(unknown(&command.input));
            }
            let tx = transactions
                .get(&command.transaction)
                .ok_or_else(|| unknown(&command.transaction))?;
            if tx.trigger.command.as_deref() != Some(&command.id) || tx.input != command.input {
                return Err(mismatch(&command.id));
            }
        }
        for deadline in deadlines.values() {
            if !types.contains_key(&deadline.payload) {
                return Err(unknown(&deadline.payload));
            }
            let tx = transactions
                .values()
                .find(|tx| tx.trigger.deadline.as_deref() == Some(&deadline.id));
            if tx.is_none_or(|tx| tx.id != deadline.event_type || tx.input != deadline.payload) {
                return Err(mismatch(&deadline.id));
            }
        }
        for event in events.values() {
            if !types.contains_key(&event.payload) {
                return Err(unknown(&event.payload));
            }
            if event.visibility != "PUBLIC" && event.visibility != "INTERNAL" {
                return Err(Diagnostic::new("CL_UNKNOWN_KIND", "event visibility"));
            }
        }
        let verified = Self {
            profile,
            source_id: hex_sha256(&canonical_bytes),
            canonical_bytes,
            program,
            types,
            commands,
            transactions,
            events,
            deadlines,
            diagnostics,
        };
        verified.validate_semantics()?;
        Ok(verified)
    }

    pub fn language_version(&self) -> u32 {
        self.profile.language_version
    }

    pub fn source_id(&self) -> &str {
        &self.source_id
    }
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.canonical_bytes
    }
    pub fn initial_state(&self) -> &Value {
        &self.program.state.initial
    }
    pub fn projection_ids(&self) -> impl Iterator<Item = &str> {
        self.program.projections.iter().map(|v| v.id.as_str())
    }
    pub(crate) fn validate_state(&self, value: &Value) -> Result<()> {
        validate_value(&self.program.state.type_id, value, &self.types)?;
        if canonical_len(value)? > self.program.limits.max_state_bytes as usize {
            return Err(resource("max_state_bytes"));
        }
        Ok(())
    }

    fn validate_semantics(&self) -> Result<()> {
        let deadline_taint = self.deadline_input_taint()?;
        for tx in self.transactions.values() {
            if tx.trigger.command.is_some() == tx.trigger.deadline.is_some() {
                return Err(wire("trigger"));
            }
            let input_fields = self
                .types
                .get(&tx.input)
                .and_then(|v| v.fields.clone())
                .ok_or_else(|| mismatch(&tx.input))?;
            if tx.steps.len() > self.profile.transaction_steps {
                return Err(resource("transaction_steps"));
            }
            let env = TypeEnv::new(&self.program.state.fields, &input_fields);
            let input_taint: BTreeMap<_, _> = input_fields
                .keys()
                .map(|field| {
                    let class = if tx.trigger.command.is_some() {
                        "PUBLIC"
                    } else {
                        deadline_taint
                            .get(&tx.id)
                            .and_then(|v| v.get(field))
                            .map(String::as_str)
                            .unwrap_or("PRIVATE")
                    };
                    (format!("input.{field}"), class.into())
                })
                .collect();
            let mut taint = state_taint(&self.program.privacy);
            taint.extend(input_taint);
            self.validate_transaction(tx, &env, &taint)?;
        }
        for projection in &self.program.projections {
            if projection.visibility != "PUBLIC" {
                return Err(Diagnostic::new(
                    "CL_EFFECT_VIOLATION",
                    "projection visibility",
                ));
            }
            if projection.fields.len() > self.profile.record_fields {
                return Err(resource("projection_fields"));
            }
            let env = TypeEnv {
                scopes: BTreeMap::from([("state".into(), self.program.state.fields.clone())]),
            };
            let taint = state_taint(&self.program.privacy);
            for expression in projection.fields.values() {
                self.infer(expression, &env, &mut 0)?;
                if expression_taint(expression, &taint) == "PRIVATE" {
                    return Err(Diagnostic::new("CL_EFFECT_VIOLATION", "projection taint"));
                }
            }
        }
        Ok(())
    }

    fn validate_transaction(
        &self,
        tx: &TransactionDef,
        env: &TypeEnv,
        taint: &BTreeMap<String, String>,
    ) -> Result<()> {
        let effects: BTreeSet<_> = tx.effects.iter().map(String::as_str).collect();
        for effect in &effects {
            if !matches!(
                *effect,
                "STATE_READ"
                    | "STATE_WRITE"
                    | "EVENT_EMIT"
                    | "DEADLINE_SCHEDULE"
                    | "DEADLINE_CANCEL"
            ) {
                return Err(Diagnostic::new(
                    if matches!(*effect, "NETWORK" | "HOST_CALL" | "SECRET_READ") {
                        "CL_CAPABILITY_GAP"
                    } else {
                        "CL_UNKNOWN_KIND"
                    },
                    *effect,
                ));
            }
        }
        for raw in &tx.steps {
            let step = raw.as_object().ok_or_else(|| wire("step"))?;
            let kind = string_field(step, "kind")?;
            let required = match kind {
                "set" | "increment_checked" | "append_bounded" => Some("STATE_WRITE"),
                "emit" => Some("EVENT_EMIT"),
                "schedule_deadline" => Some("DEADLINE_SCHEDULE"),
                "cancel_deadline" => Some("DEADLINE_CANCEL"),
                "require" => None,
                "host_call" | "network_call" => {
                    return Err(Diagnostic::new("CL_CAPABILITY_GAP", kind));
                }
                _ => return Err(Diagnostic::new("CL_UNKNOWN_KIND", kind)),
            };
            if required.is_some_and(|e| !effects.contains(e)) {
                return Err(Diagnostic::new("CL_EFFECT_VIOLATION", kind));
            }
            self.validate_step(kind, step, env, taint)?;
        }
        let reads = tx
            .steps
            .iter()
            .any(|s| s.to_string().contains("state.") || s.to_string().contains("before."));
        if reads && !effects.contains("STATE_READ") {
            return Err(Diagnostic::new("CL_EFFECT_VIOLATION", "STATE_READ"));
        }
        Ok(())
    }

    fn validate_step(
        &self,
        kind: &str,
        step: &Map<String, Value>,
        env: &TypeEnv,
        taint: &BTreeMap<String, String>,
    ) -> Result<()> {
        let allowed: &[&str] = match kind {
            "require" => &["code", "condition", "details", "kind"],
            "set" => &["kind", "target", "value", "when"],
            "increment_checked" => &["by", "kind", "target", "when"],
            "append_bounded" => &["kind", "target", "value", "when"],
            "emit" => &["event_type", "kind", "payload", "when"],
            "schedule_deadline" => &[
                "deadline_id",
                "due_at_ms",
                "event_id",
                "input",
                "kind",
                "transaction",
                "when",
            ],
            "cancel_deadline" => &["deadline_id", "kind", "when"],
            _ => &[],
        };
        exact_keys(step, allowed)?;
        if let Some(when) = step.get("when")
            && self.infer(when, env, &mut 0)? != self.program.roles.boolean_type
        {
            return Err(mismatch("when"));
        }
        match kind {
            "require" => {
                if self.infer(required_value(step, "condition")?, env, &mut 0)?
                    != self.program.roles.boolean_type
                {
                    return Err(mismatch("require"));
                }
                let code = string_field(step, "code")?;
                let declaration = self.diagnostics.get(code);
                if !is_kernel_diagnostic(code) && declaration.is_none() {
                    return Err(unknown(code));
                }
                if let Some(details) = step.get("details") {
                    let declaration =
                        declaration.ok_or_else(|| mismatch(format!("{code}.details")))?;
                    self.validate_record_expressions(details, &declaration.details_type, env)?;
                    if expression_taint(details, taint) == "PRIVATE" {
                        return Err(Diagnostic::new(
                            "CL_EFFECT_VIOLATION",
                            format!("{code} diagnostic taint"),
                        ));
                    }
                } else if declaration.is_some_and(|value| value.default_detail.is_none()) {
                    return Err(mismatch(format!("{code}.details")));
                }
            }
            "set" | "increment_checked" => {
                let target = string_field(step, "target")?;
                let expression = required_value(step, if kind == "set" { "value" } else { "by" })?;
                if lookup_path_type(target, env)? != self.infer(expression, env, &mut 0)? {
                    return Err(mismatch(target));
                }
                if self
                    .program
                    .privacy
                    .fields
                    .get(target)
                    .is_some_and(|v| v == "PUBLIC")
                    && expression_taint(expression, taint) == "PRIVATE"
                {
                    return Err(Diagnostic::new(
                        "CL_EFFECT_VIOLATION",
                        format!("{target} taint"),
                    ));
                }
            }
            "append_bounded" => {
                let target = string_field(step, "target")?;
                let type_id = lookup_path_type(target, env)?;
                let list = self.types.get(type_id).ok_or_else(|| unknown(type_id))?;
                let value = required_value(step, "value")?;
                if list.kind != "bounded_list"
                    || self.infer(value, env, &mut 0)? != list.item_type.as_deref().unwrap_or("")
                {
                    return Err(mismatch(target));
                }
                if self
                    .program
                    .privacy
                    .fields
                    .get(target)
                    .is_some_and(|v| v == "PUBLIC")
                    && expression_taint(value, taint) == "PRIVATE"
                {
                    return Err(Diagnostic::new(
                        "CL_EFFECT_VIOLATION",
                        format!("{target} taint"),
                    ));
                }
            }
            "emit" => {
                let event_id = string_field(step, "event_type")?;
                let event = self.events.get(event_id).ok_or_else(|| unknown(event_id))?;
                let payload = required_value(step, "payload")?;
                self.validate_record_expressions(payload, &event.payload, env)?;
                if event.visibility == "PUBLIC" && expression_taint(payload, taint) == "PRIVATE" {
                    return Err(Diagnostic::new(
                        "CL_EFFECT_VIOLATION",
                        format!("{event_id} taint"),
                    ));
                }
            }
            "schedule_deadline" => {
                let deadline_id = string_field(step, "deadline_id")?;
                let transaction = string_field(step, "transaction")?;
                let deadline = self
                    .deadlines
                    .get(deadline_id)
                    .ok_or_else(|| unknown(deadline_id))?;
                let target = self
                    .transactions
                    .get(transaction)
                    .ok_or_else(|| unknown(transaction))?;
                if deadline.event_type != target.id
                    || target.trigger.deadline.as_deref() != Some(&deadline.id)
                {
                    return Err(mismatch("schedule_deadline trigger"));
                }
                if self.infer(required_value(step, "due_at_ms")?, env, &mut 0)?
                    != self.program.roles.time_type
                    || self.infer(required_value(step, "event_id")?, env, &mut 0)?
                        != self.program.roles.event_id_type
                {
                    return Err(mismatch("schedule_deadline"));
                }
                self.validate_record_expressions(
                    required_value(step, "input")?,
                    &target.input,
                    env,
                )?;
            }
            "cancel_deadline" => {
                let id = string_field(step, "deadline_id")?;
                if !self.deadlines.contains_key(id) {
                    return Err(unknown(id));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn validate_record_expressions(
        &self,
        value: &Value,
        type_id: &str,
        env: &TypeEnv,
    ) -> Result<()> {
        let object = value.as_object().ok_or_else(|| mismatch(type_id))?;
        let fields = self
            .types
            .get(type_id)
            .and_then(|v| v.fields.as_ref())
            .ok_or_else(|| mismatch(type_id))?;
        if object.keys().collect::<BTreeSet<_>>() != fields.keys().collect::<BTreeSet<_>>() {
            return Err(mismatch(type_id));
        }
        for (field, expected) in fields {
            if self.infer(&object[field], env, &mut 0)? != *expected {
                return Err(mismatch(field));
            }
        }
        Ok(())
    }
    pub(crate) fn infer(
        &self,
        expression: &Value,
        env: &TypeEnv,
        steps: &mut usize,
    ) -> Result<String> {
        *steps += 1;
        if *steps > MAX_EXPRESSION_STEPS {
            return Err(resource("expression_steps"));
        }
        infer_expression(expression, env, &self.types, &self.program.roles, 0, steps)
    }

    fn deadline_input_taint(&self) -> Result<BTreeMap<String, BTreeMap<String, String>>> {
        let producers: Vec<_> = self
            .transactions
            .values()
            .flat_map(|scheduler| {
                scheduler.steps.iter().filter_map(move |step| {
                    (step.get("kind").and_then(Value::as_str) == Some("schedule_deadline"))
                        .then_some((scheduler, step))
                })
            })
            .collect();
        let mut result: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        for tx in self
            .transactions
            .values()
            .filter(|tx| tx.trigger.deadline.is_some())
        {
            let fields = self
                .types
                .get(&tx.input)
                .and_then(|v| v.fields.as_ref())
                .ok_or_else(|| mismatch(&tx.input))?;
            let has = producers
                .iter()
                .any(|(_, step)| step.get("transaction").and_then(Value::as_str) == Some(&tx.id));
            result.insert(
                tx.id.clone(),
                fields
                    .keys()
                    .map(|field| {
                        (
                            field.clone(),
                            (if has { "PUBLIC" } else { "PRIVATE" }).into(),
                        )
                    })
                    .collect(),
            );
        }
        loop {
            let mut changed = false;
            for (scheduler, step) in &producers {
                let Some(target_id) = step.get("transaction").and_then(Value::as_str) else {
                    continue;
                };
                let input_fields = self
                    .types
                    .get(&scheduler.input)
                    .and_then(|v| v.fields.as_ref())
                    .ok_or_else(|| mismatch(&scheduler.input))?;
                let mut env = state_taint(&self.program.privacy);
                for field in input_fields.keys() {
                    let class = if scheduler.trigger.command.is_some() {
                        "PUBLIC"
                    } else {
                        result
                            .get(&scheduler.id)
                            .and_then(|v| v.get(field))
                            .map(String::as_str)
                            .unwrap_or("PRIVATE")
                    };
                    env.insert(format!("input.{field}"), class.into());
                }
                let inputs = step
                    .get("input")
                    .and_then(Value::as_object)
                    .ok_or_else(|| wire("schedule input"))?;
                let Some(target) = result.get_mut(target_id) else {
                    continue;
                };
                for (field, expr) in inputs {
                    if expression_taint(expr, &env) == "PRIVATE"
                        && target.get(field).is_some_and(|v| v != "PRIVATE")
                    {
                        target.insert(field.clone(), "PRIVATE".into());
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        Ok(result)
    }
}

/// Parse the canonical JSON wire representation shared by the native and Wasm ABI.
pub fn parse_canonical_wire<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    check_json_depth(bytes).map_err(|error| wire(error.to_string()))?;
    let strict: StrictValue =
        serde_json::from_slice(bytes).map_err(|error| wire(map_json_error(error).to_string()))?;
    let value = strict.to_json();
    let canonical = serde_json::to_vec(&value).map_err(|error| wire(error.to_string()))?;
    if canonical != bytes {
        return Err(wire("non-canonical JSON"));
    }
    serde_json::from_value(value).map_err(|error| wire(error.to_string()))
}

#[derive(Clone, Debug)]
pub(crate) struct TypeEnv {
    scopes: BTreeMap<String, BTreeMap<String, String>>,
}
impl TypeEnv {
    fn new(state: &BTreeMap<String, String>, input: &BTreeMap<String, String>) -> Self {
        Self {
            scopes: BTreeMap::from([
                ("state".into(), state.clone()),
                ("before".into(), state.clone()),
                ("input".into(), input.clone()),
            ]),
        }
    }
}

fn validate_type(
    value: &TypeDef,
    types: &BTreeMap<String, TypeDef>,
    max_record_fields: usize,
) -> Result<()> {
    match value.kind.as_str() {
        "bool" => ensure_fields(value, false, false, false, false)?,
        "bounded_u64" => {
            ensure_fields(value, true, false, false, false)?;
            if value.min.unwrap() > value.max.unwrap() {
                return Err(mismatch(&value.id));
            }
        }
        "branded_id" => ensure_fields(value, false, true, false, false)?,
        "record" => {
            ensure_fields(value, false, false, true, false)?;
            let fields = value.fields.as_ref().unwrap();
            if fields.len() > max_record_fields {
                return Err(resource("record_fields"));
            }
            for reference in fields.values() {
                if !types.contains_key(reference) {
                    return Err(unknown(reference));
                }
            }
        }
        "bounded_list" => {
            ensure_fields(value, false, false, false, true)?;
            if value.max_items.unwrap() > MAX_COLLECTION_ITEMS {
                return Err(resource("collection_items"));
            }
            if !types.contains_key(value.item_type.as_deref().unwrap()) {
                return Err(unknown(value.item_type.as_deref().unwrap()));
            }
        }
        "float" => return Err(Diagnostic::new("CL_UNKNOWN_KIND", "float")),
        "u64" | "dynamic" => return Err(Diagnostic::new("CL_CAPABILITY_GAP", &value.kind)),
        _ => return Err(Diagnostic::new("CL_UNKNOWN_KIND", &value.kind)),
    }
    Ok(())
}
fn ensure_fields(
    value: &TypeDef,
    bounds: bool,
    brand: bool,
    fields: bool,
    list: bool,
) -> Result<()> {
    if bounds != (value.min.is_some() && value.max.is_some())
        || brand != value.brand.is_some()
        || fields != value.fields.is_some()
        || list != (value.item_type.is_some() && value.max_items.is_some())
    {
        return Err(wire(format!("type {}", value.id)));
    }
    Ok(())
}
fn validate_role(types: &BTreeMap<String, TypeDef>, id: &str, kind: &str) -> Result<()> {
    if types.get(id).is_none_or(|v| v.kind != kind) {
        Err(mismatch(id))
    } else {
        Ok(())
    }
}
fn unique_ids<'a>(ids: impl Iterator<Item = &'a String>) -> Result<()> {
    let mut seen = BTreeSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(Diagnostic::new("CL_DUPLICATE_ID", id));
        }
    }
    Ok(())
}

pub(crate) fn validate_value(
    type_id: &str,
    value: &Value,
    types: &BTreeMap<String, TypeDef>,
) -> Result<()> {
    let definition = types.get(type_id).ok_or_else(|| unknown(type_id))?;
    match definition.kind.as_str() {
        "bool" if !value.is_boolean() => Err(mismatch(type_id)),
        "bounded_u64" => {
            let number = value.as_u64().ok_or_else(|| mismatch(type_id))?;
            if number < definition.min.unwrap() || number > definition.max.unwrap() {
                Err(Diagnostic::new("CL_VALUE_OUT_OF_RANGE", type_id))
            } else {
                Ok(())
            }
        }
        "branded_id" if value.as_str().is_none_or(str::is_empty) => Err(mismatch(type_id)),
        "record" => {
            let object = value.as_object().ok_or_else(|| mismatch(type_id))?;
            let fields = definition.fields.as_ref().unwrap();
            if object.keys().collect::<BTreeSet<_>>() != fields.keys().collect::<BTreeSet<_>>() {
                return Err(mismatch(type_id));
            }
            for (field, kind) in fields {
                validate_value(kind, &object[field], types)?;
            }
            Ok(())
        }
        "bounded_list" => {
            let values = value.as_array().ok_or_else(|| mismatch(type_id))?;
            if values.len() as u64 > definition.max_items.unwrap() {
                return Err(Diagnostic::new("CL_VALUE_OUT_OF_RANGE", type_id));
            }
            for value in values {
                validate_value(definition.item_type.as_deref().unwrap(), value, types)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn infer_expression(
    expression: &Value,
    env: &TypeEnv,
    types: &BTreeMap<String, TypeDef>,
    roles: &Roles,
    depth: usize,
    steps: &mut usize,
) -> Result<String> {
    if depth > MAX_EXPRESSION_DEPTH {
        return Err(resource("expression_depth"));
    }
    let object = expression.as_object().ok_or_else(|| wire("expression"))?;
    let kind = string_field(object, "kind")?;
    if matches!(kind, "random" | "host_call" | "network") {
        return Err(Diagnostic::new("CL_CAPABILITY_GAP", kind));
    }
    let allowed: &[&str] = match kind {
        "const" => &["kind", "type", "value"],
        "ref" => &["kind", "path"],
        "field" => &["kind", "name", "record"],
        "not" => &["kind", "value"],
        "and" | "or" => &["items", "kind"],
        "eq" | "lt" | "lte" | "add_checked" | "sub_checked" => &["kind", "left", "right"],
        "bit_test" | "bit_set" => &["bit", "kind", "value"],
        "bool_to_u64" => &["kind", "type", "value"],
        "if" => &["condition", "else", "kind", "then"],
        "count" => &["collection", "kind"],
        "contains" => &["collection", "kind", "value"],
        "any" => &["collection", "item", "kind", "predicate"],
        _ => return Err(Diagnostic::new("CL_UNKNOWN_KIND", kind)),
    };
    exact_keys(object, allowed)?;
    let child = |value: &Value, steps: &mut usize| {
        *steps += 1;
        if *steps > MAX_EXPRESSION_STEPS {
            Err(resource("expression_steps"))
        } else {
            infer_expression(value, env, types, roles, depth + 1, steps)
        }
    };
    match kind {
        "const" => {
            let id = string_field(object, "type")?;
            validate_value(id, required_value(object, "value")?, types)?;
            Ok(id.into())
        }
        "ref" => Ok(lookup_path_type(string_field(object, "path")?, env)?.into()),
        "not" => {
            if child(required_value(object, "value")?, steps)? != roles.boolean_type {
                return Err(mismatch(kind));
            }
            Ok(roles.boolean_type.clone())
        }
        "and" | "or" => {
            for value in required_value(object, "items")?
                .as_array()
                .ok_or_else(|| wire("items"))?
            {
                if child(value, steps)? != roles.boolean_type {
                    return Err(mismatch(kind));
                }
            }
            Ok(roles.boolean_type.clone())
        }
        "eq" | "lt" | "lte" => {
            let left = child(required_value(object, "left")?, steps)?;
            let right = child(required_value(object, "right")?, steps)?;
            if left != right {
                return Err(mismatch(kind));
            }
            Ok(roles.boolean_type.clone())
        }
        "add_checked" | "sub_checked" => {
            let left = child(required_value(object, "left")?, steps)?;
            let right = child(required_value(object, "right")?, steps)?;
            if left != right || types.get(&left).is_none_or(|v| v.kind != "bounded_u64") {
                return Err(mismatch(kind));
            }
            Ok(left)
        }
        "bit_test" | "bit_set" => {
            let value = child(required_value(object, "value")?, steps)?;
            let bit = child(required_value(object, "bit")?, steps)?;
            if types.get(&value).is_none_or(|v| v.kind != "bounded_u64")
                || types.get(&bit).is_none_or(|v| v.kind != "bounded_u64")
            {
                return Err(mismatch(kind));
            }
            Ok(if kind == "bit_test" {
                roles.boolean_type.clone()
            } else {
                value
            })
        }
        "bool_to_u64" => {
            let target = string_field(object, "type")?;
            let d = types.get(target).ok_or_else(|| unknown(target))?;
            if child(required_value(object, "value")?, steps)? != roles.boolean_type
                || d.kind != "bounded_u64"
                || d.min.unwrap() > 0
                || d.max.unwrap() < 1
            {
                return Err(mismatch(kind));
            }
            Ok(target.into())
        }
        "if" => {
            if child(required_value(object, "condition")?, steps)? != roles.boolean_type {
                return Err(mismatch(kind));
            }
            let yes = child(required_value(object, "then")?, steps)?;
            let no = child(required_value(object, "else")?, steps)?;
            if yes != no {
                return Err(mismatch(kind));
            }
            Ok(yes)
        }
        "field" => {
            let record = child(required_value(object, "record")?, steps)?;
            let field = string_field(object, "name")?;
            types
                .get(&record)
                .and_then(|v| v.fields.as_ref())
                .and_then(|v| v.get(field))
                .cloned()
                .ok_or_else(|| unknown(field))
        }
        "count" => {
            let list = child(required_value(object, "collection")?, steps)?;
            if types.get(&list).is_none_or(|v| v.kind != "bounded_list") {
                return Err(mismatch(kind));
            }
            Ok(roles.count_type.clone())
        }
        "contains" => {
            let list = child(required_value(object, "collection")?, steps)?;
            let value = child(required_value(object, "value")?, steps)?;
            if types.get(&list).and_then(|v| v.item_type.as_ref()) != Some(&value) {
                return Err(mismatch(kind));
            }
            Ok(roles.boolean_type.clone())
        }
        "any" => {
            let list = child(required_value(object, "collection")?, steps)?;
            let item_type = types
                .get(&list)
                .and_then(|v| v.item_type.clone())
                .ok_or_else(|| mismatch(kind))?;
            let item = string_field(object, "item")?;
            let mut nested = env.clone();
            nested
                .scopes
                .insert(item.into(), BTreeMap::from([("$".into(), item_type)]));
            if infer_expression(
                required_value(object, "predicate")?,
                &nested,
                types,
                roles,
                depth + 1,
                steps,
            )? != roles.boolean_type
            {
                return Err(mismatch(kind));
            }
            Ok(roles.boolean_type.clone())
        }
        _ => Err(Diagnostic::new("CL_UNKNOWN_KIND", kind)),
    }
}

pub(crate) fn lookup_path_type<'a>(path: &str, env: &'a TypeEnv) -> Result<&'a str> {
    let mut parts = path.split('.');
    let scope = parts.next().unwrap_or("");
    let field = parts.next().unwrap_or("");
    if parts.next().is_some() {
        return Err(unknown(path));
    }
    if let Some(value) = env.scopes.get(scope).and_then(|v| v.get(field)) {
        return Ok(value);
    }
    if field.is_empty()
        && let Some(value) = env.scopes.get(scope).and_then(|v| v.get("$"))
    {
        return Ok(value);
    }
    Err(unknown(path))
}
pub(crate) fn expression_taint(value: &Value, env: &BTreeMap<String, String>) -> String {
    match value {
        Value::String(_) | Value::Number(_) | Value::Bool(_) | Value::Null => "PUBLIC".into(),
        Value::Array(values) => {
            if values.iter().any(|v| expression_taint(v, env) == "PRIVATE") {
                "PRIVATE".into()
            } else {
                "PUBLIC".into()
            }
        }
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("const") {
                return "PUBLIC".into();
            }
            if object.get("kind").and_then(Value::as_str) == Some("ref") {
                return object
                    .get("path")
                    .and_then(Value::as_str)
                    .and_then(|p| env.get(p))
                    .cloned()
                    .unwrap_or_else(|| "PRIVATE".into());
            }
            if object.get("kind").and_then(Value::as_str) == Some("any") {
                let collection = object
                    .get("collection")
                    .map(|value| expression_taint(value, env))
                    .unwrap_or_else(|| "PRIVATE".into());
                let mut nested = env.clone();
                if let Some(item) = object.get("item").and_then(Value::as_str) {
                    nested.insert(item.into(), collection.clone());
                }
                let predicate = object
                    .get("predicate")
                    .map(|value| expression_taint(value, &nested))
                    .unwrap_or_else(|| "PRIVATE".into());
                return if collection == "PRIVATE" || predicate == "PRIVATE" {
                    "PRIVATE".into()
                } else {
                    "PUBLIC".into()
                };
            }
            if object
                .values()
                .any(|v| expression_taint(v, env) == "PRIVATE")
            {
                "PRIVATE".into()
            } else {
                "PUBLIC".into()
            }
        }
    }
}
fn state_taint(privacy: &Privacy) -> BTreeMap<String, String> {
    privacy
        .fields
        .iter()
        .flat_map(|(path, value)| {
            let field = path.split('.').nth(1).unwrap_or("");
            [
                (path.clone(), value.clone()),
                (format!("before.{field}"), value.clone()),
            ]
        })
        .collect()
}
fn canonical_len(value: &Value) -> Result<usize> {
    serde_json::to_vec(value)
        .map(|v| v.len())
        .map_err(|e| wire(e.to_string()))
}

pub(crate) fn is_kernel_diagnostic(code: &str) -> bool {
    matches!(
        code,
        "CL_WIRE_INVALID"
            | "CL_UNKNOWN_SCHEMA"
            | "CL_RESOURCE_LIMIT"
            | "CL_UNKNOWN_KIND"
            | "CL_DUPLICATE_ID"
            | "CL_UNKNOWN_REFERENCE"
            | "CL_TYPE_MISMATCH"
            | "CL_EFFECT_VIOLATION"
            | "CL_CAPABILITY_GAP"
            | "CL_QUALIFICATION_REQUIRED"
            | "CL_VALUE_OUT_OF_RANGE"
            | "BIT_INDEX_OUT_OF_RANGE"
            | "IDEMPOTENCY_CONFLICT"
            | "STALE_STATE"
            | "TERMINAL_IMMUTABLE"
            | "UNKNOWN"
    )
}
fn string_field<'a>(object: &'a Map<String, Value>, name: &str) -> Result<&'a str> {
    object
        .get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| wire(name))
}
fn required_value<'a>(object: &'a Map<String, Value>, name: &str) -> Result<&'a Value> {
    object.get(name).ok_or_else(|| wire(name))
}
fn exact_keys(object: &Map<String, Value>, allowed: &[&str]) -> Result<()> {
    if let Some(extra) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(wire(format!("unknown field {extra}")));
    }
    Ok(())
}

#[cfg(test)]
mod contract_tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    use std::path::Path;

    fn root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn set_patch(target: &mut Value, dotted: &str, value: Value) {
        let parts: Vec<_> = dotted.split('.').collect();
        let mut cursor = target;
        for part in &parts[..parts.len() - 1] {
            cursor = if let Ok(index) = part.parse::<usize>() {
                &mut cursor.as_array_mut().unwrap()[index]
            } else {
                cursor.as_object_mut().unwrap().get_mut(*part).unwrap()
            };
        }
        let final_part = parts.last().unwrap();
        if let Ok(index) = final_part.parse::<usize>() {
            let values = cursor.as_array_mut().unwrap();
            if index == values.len() {
                values.push(value);
            } else {
                values[index] = value;
            }
        } else {
            cursor
                .as_object_mut()
                .unwrap()
                .insert((*final_part).into(), value);
        }
    }

    fn mutation(source: &mut Value, name: &str) {
        match name {
            "duplicate_first_type" => {
                let first = source["types"][0].clone();
                source["types"].as_array_mut().unwrap().push(first);
            }
            "duplicate_first_transaction" => {
                let first = source["transactions"][0].clone();
                source["transactions"].as_array_mut().unwrap().push(first);
            }
            "remove_state_write_effect" | "remove_event_emit_effect" => {
                let removed = if name == "remove_state_write_effect" {
                    "STATE_WRITE"
                } else {
                    "EVENT_EMIT"
                };
                source["transactions"][0]["effects"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|value| value != removed);
            }
            "steps_65" => {
                let step = source["transactions"][0]["steps"][0].clone();
                while source["transactions"][0]["steps"].as_array().unwrap().len() < 65 {
                    source["transactions"][0]["steps"]
                        .as_array_mut()
                        .unwrap()
                        .push(step.clone());
                }
            }
            "expression_depth_33" => {
                let mut expression = json!({"kind":"ref","path":source["roles"]["terminal_path"]});
                for _ in 0..33 {
                    expression = json!({"kind":"not","value":expression});
                }
                source["transactions"][0]["steps"][0]["condition"] = expression;
            }
            "record_fields_65" => {
                let boolean = source["roles"]["boolean_type"].clone();
                let fields = source["types"].as_array_mut().unwrap().last_mut().unwrap()["fields"]
                    .as_object_mut()
                    .unwrap();
                for index in 0..65 {
                    fields.insert(format!("x{index}"), boolean.clone());
                }
            }
            "projection_fields_65" => {
                let boolean = source["roles"]["boolean_type"].clone();
                let fields = source["projections"][0]["fields"].as_object_mut().unwrap();
                for index in 0..65 {
                    fields.insert(
                        format!("x{index}"),
                        json!({"kind":"const","type":boolean,"value":false}),
                    );
                }
            }
            "unbounded_list" => {
                let boolean = source["roles"]["boolean_type"].clone();
                source["types"].as_array_mut().unwrap().push(json!({"id":"BadList","kind":"bounded_list","item_type":boolean,"max_items":129}));
            }
            "add_network_effect" => source["transactions"][0]["steps"]
                .as_array_mut()
                .unwrap()
                .push(json!({"kind":"network_call"})),
            "add_host_call" => source["transactions"][0]["steps"]
                .as_array_mut()
                .unwrap()
                .push(json!({"kind":"host_call"})),
            "diagnostic_kernel_override" => source["diagnostics"]
                .as_array_mut()
                .unwrap()
                .push(json!({"code":"TERMINAL_IMMUTABLE","default_detail":"require","details_type":"WrongRoundDetails"})),
            "unknown_require_code" => {
                source["transactions"][0]["steps"][0]["code"] = json!("UNKNOWN_APP_CODE");
            }
            "wrong_diagnostic_details_type" => {
                source["transactions"][0]["steps"][0]["details"] =
                    json!({"detail":{"kind":"ref","path":"input.round"}});
            }
            "private_diagnostic_deadline_input" => {
                source["diagnostics"][0]
                    .as_object_mut()
                    .unwrap()
                    .remove("default_detail");
                let details = source["types"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|value| value["id"] == "WrongRoundDetails")
                    .unwrap();
                details["fields"]["detail"] = json!("Shield");
                source["transactions"][0]["steps"][0]["details"] =
                    json!({"detail":{"kind":"ref","path":"input.marker"}});
                source["transactions"][2]["steps"][0]["input"]["marker"] =
                    json!({"kind":"ref","path":"state.internal_marker"});
            }
            "delete_transactions" => {
                source.as_object_mut().unwrap().remove("transactions");
            }
            other => panic!("unsupported test mutation {other}"),
        }
    }

    #[test]
    fn additive_capacity_profiles_preserve_all_frozen_boundaries() {
        let fixtures = root().join("fixtures/clickstack-language/table-capacity-contract");
        let cases: Value = serde_json::from_slice(
            &fs::read(fixtures.join("bounds-cases.canonical.json")).unwrap(),
        )
        .unwrap();
        for case in cases["cases"].as_array().unwrap() {
            let mut source: Value = serde_json::from_slice(
                &fs::read(fixtures.join(case["program"].as_str().unwrap())).unwrap(),
            )
            .unwrap();
            source["language_version"] = case["language_version"].clone();
            let result = VerifiedProgram::parse(&serde_json::to_vec(&source).unwrap());
            assert_eq!(
                result.is_ok(),
                case["expect"]["ok"].as_bool().unwrap(),
                "{}",
                case["id"]
            );
            if let Err(error) = result {
                assert_eq!(
                    error.code,
                    case["expect"]["code"].as_str().unwrap(),
                    "{}",
                    case["id"]
                );
                assert!(
                    error.details["detail"] == case["expect"]["detail"],
                    "{}",
                    case["id"]
                );
            }
        }
        let mut source: Value = serde_json::from_slice(
            &fs::read(fixtures.join("programs/state-64.click.json")).unwrap(),
        )
        .unwrap();
        for (language, schema) in [(0, 1), (3, 1), (2, 2)] {
            source["language_version"] = json!(language);
            source["schema_version"] = json!(schema);
            assert_eq!(
                VerifiedProgram::parse(&serde_json::to_vec(&source).unwrap())
                    .unwrap_err()
                    .code,
                "CL_UNKNOWN_SCHEMA"
            );
        }
    }

    #[test]
    fn all_accepted_hostile_programs_fail_with_exact_first_code() {
        let fixture_root = root().join("fixtures/clickstack-language/v1");
        let hostile: Value = serde_json::from_slice(
            &fs::read(fixture_root.join("hostile-cases.canonical.json")).unwrap(),
        )
        .unwrap();
        let base: Value = serde_json::from_slice(
            &fs::read(fixture_root.join(hostile["program"].as_str().unwrap())).unwrap(),
        )
        .unwrap();
        for test in hostile["cases"].as_array().unwrap() {
            let expected = test["code"].as_str().unwrap();
            let result = if let Some(raw) = test.get("source").and_then(Value::as_str) {
                VerifiedProgram::parse(raw.as_bytes())
            } else {
                let mut candidate = base.clone();
                if let Some(name) = test.get("mutation").and_then(Value::as_str) {
                    mutation(&mut candidate, name);
                }
                if let Some(patches) = test.get("patch").and_then(Value::as_object) {
                    for (path, value) in patches {
                        set_patch(&mut candidate, path, value.clone());
                    }
                }
                VerifiedProgram::parse(&serde_json::to_vec(&candidate).unwrap())
            };
            let error = result.expect_err(test["id"].as_str().unwrap());
            assert_eq!(error.code, expected, "{}", test["id"]);
        }
    }
}
