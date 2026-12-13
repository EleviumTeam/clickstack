use super::*;
use crate::language::{Session, VerifiedProgram};

const MAX_STATE: usize = 1_048_576;
const MAX_OUTPUT: usize = 262_144;

impl ProjectKnowledge {
    /// Evaluate selected frozen rules on caller-supplied typed state data.
    /// This does not execute a task, approve a candidate or grant commit authority.
    pub fn evaluate_state(
        &self,
        source: &ModuleBundle,
        targets: &[String],
        bytes: &[u8],
    ) -> Result<Value> {
        if bytes.len() > MAX_STATE {
            return Err(error("PK_STATE_RESOURCE_LIMIT", "state bytes"));
        }
        crate::check_json_depth(bytes)
            .map_err(|_| error("PK_STATE_RESOURCE_LIMIT", "state depth"))?;
        let strict: crate::StrictValue = serde_json::from_slice(bytes)
            .map_err(|_| error("PK_STATE_WIRE", "strict state JSON"))?;
        let state = strict.to_json();
        if canonical(&state) != bytes {
            return Err(error("PK_STATE_WIRE", "canonical state bytes required"));
        }
        let context = self.context(source, targets)?;
        let program = VerifiedProgram::parse(&source.program_bytes())
            .map_err(|d| error("PK_STATE_INVALID", format!("language_code={}", d.code)))?;
        let session = Session::start(program, "clickstack-state-rule-evaluation", Some(state))
            .map_err(|d| error("PK_STATE_INVALID", format!("language_code={}", d.code)))?;
        let selected: BTreeSet<&str> = context["mandatory_rules"]
            .as_array()
            .expect("constructed rules")
            .iter()
            .map(|r| r["id"].as_str().expect("checked rule ID"))
            .collect();
        let checks: Vec<Value> = self
            .document
            .rules
            .iter()
            .filter(|r| selected.contains(r.id.as_str()))
            .map(|rule| {
                Ok(json!({"rule_id":rule.id,"holds":predicate(&rule.predicate,session.state())?}))
            })
            .collect::<Result<_>>()?;
        let all_hold = checks.iter().all(|c| c["holds"] == true);
        let output = json!({"domain":"clickstack.state-rule-evaluation","schema_version":1,
            "source_root":source.source_root(),"knowledge_revision":self.revision(),
            "state_sha256":crate::hex_sha256(bytes),"checks":checks,"all_hold":all_hold,
            "complete":true,"proof_level":"TYPED_STATE_RULE_EVALUATION_NOT_EXECUTION"});
        if canonical(&output).len() > MAX_OUTPUT {
            return Err(error(
                "PK_EVALUATION_RESOURCE_LIMIT",
                "complete evaluation bytes",
            ));
        }
        Ok(output)
    }
}

#[derive(PartialEq)]
enum Scalar {
    Bool(bool),
    U64(u64),
}
fn operand(value: &Operand, state: &Value) -> Result<Scalar> {
    match value {
        Operand::Bool { value } => Ok(Scalar::Bool(*value)),
        Operand::U64 { value } => Ok(Scalar::U64(*value)),
        Operand::State { field } => {
            let value = &state[field];
            if let Some(b) = value.as_bool() {
                Ok(Scalar::Bool(b))
            } else if let Some(n) = value.as_u64() {
                Ok(Scalar::U64(n))
            } else {
                Err(error("PK_STATE_INVALID", "language_code=CL_TYPE_MISMATCH"))
            }
        }
    }
}
pub(super) fn predicate(value: &Predicate, state: &Value) -> Result<bool> {
    match value {
        Predicate::Bool { value } => Ok(*value),
        Predicate::Not { value } => Ok(!predicate(value, state)?),
        Predicate::All { values } => {
            let mut result = true;
            for value in values {
                result &= predicate(value, state)?;
            }
            Ok(result)
        }
        Predicate::Any { values } => {
            let mut result = false;
            for value in values {
                result |= predicate(value, state)?;
            }
            Ok(result)
        }
        Predicate::Eq { left, right } => match (operand(left, state)?, operand(right, state)?) {
            (Scalar::Bool(a), Scalar::Bool(b)) => Ok(a == b),
            (Scalar::U64(a), Scalar::U64(b)) => Ok(a == b),
            _ => Err(error(
                "PK_TYPE_MISMATCH",
                "equal primitive families required",
            )),
        },
        Predicate::Lt { left, right } | Predicate::Lte { left, right } => {
            match (operand(left, state)?, operand(right, state)?) {
                (Scalar::U64(a), Scalar::U64(b)) => Ok(if matches!(value, Predicate::Lt { .. }) {
                    a < b
                } else {
                    a <= b
                }),
                _ => Err(error("PK_TYPE_MISMATCH", "unsigned ordering required")),
            }
        }
        Predicate::IsTrue { value } => match operand(value, state)? {
            Scalar::Bool(b) => Ok(b),
            _ => Err(error("PK_TYPE_MISMATCH", "boolean operand required")),
        },
    }
}
