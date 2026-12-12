use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Document {
    pub domain: String,
    pub schema_version: u32,
    pub project_id: String,
    pub parent: Option<String>,
    pub rules: Vec<Rule>,
    pub decisions: Vec<Decision>,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Status {
    Proposed,
    Accepted,
    Rejected,
    Superseded,
    Revoked,
}
impl Status {
    pub fn active(self) -> bool {
        matches!(self, Self::Proposed | Self::Accepted)
    }
    pub fn admitted(self) -> bool {
        matches!(self, Self::Accepted | Self::Superseded | Self::Revoked)
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Scope {
    Project,
    Nodes { nodes: Vec<String> },
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Rule {
    pub id: String,
    pub status: Status,
    pub scope: Scope,
    pub source_task: String,
    pub replaces: Option<String>,
    pub kind: String,
    pub predicate: Predicate,
    pub decision_ids: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Decision {
    pub id: String,
    pub status: Status,
    pub scope: Scope,
    pub source_task: String,
    pub replaces: Option<String>,
    pub reason: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Predicate {
    Bool { value: bool },
    Not { value: Box<Predicate> },
    All { values: Vec<Predicate> },
    Any { values: Vec<Predicate> },
    Eq { left: Operand, right: Operand },
    Lt { left: Operand, right: Operand },
    Lte { left: Operand, right: Operand },
    IsTrue { value: Operand },
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Operand {
    State { field: String },
    U64 { value: u64 },
    Bool { value: bool },
}
