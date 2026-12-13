//! Typed knowledge snapshots are data, not owner approval or verification receipts.
mod evaluate;
mod guards;
pub(crate) fn guards_compiler_version() -> &'static str { guards::COMPILER }
#[cfg(test)]
mod evaluate_tests;
mod lifecycle;
mod model;
#[cfg(test)]
mod tests;
mod validate;

use crate::{module_authoring::ModuleBundle, project_graph::ProjectGraph};
use model::*;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const MAX_BYTES: usize = 1_048_576;
const MAX_CONTEXT: usize = 262_144;
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct KnowledgeError {
    pub code: &'static str,
    pub detail: String,
}
type Result<T> = std::result::Result<T, KnowledgeError>;
fn error(code: &'static str, detail: impl Into<String>) -> KnowledgeError {
    KnowledgeError {
        code,
        detail: detail.into(),
    }
}
fn canonical(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).expect("constructed knowledge JSON")
}
fn state_id(field: &str) -> String {
    format!("state/{}", field.replace('~', "~0").replace('/', "~1"))
}

/// A checked snapshot, not an authoring capability. Parent validation is separate.
/// ```compile_fail
/// use click_core::project_knowledge::ProjectKnowledge;
/// let _: ProjectKnowledge = serde_json::from_str("{}").unwrap();
/// ```
#[derive(Debug, Clone)]
pub struct ProjectKnowledge {
    document: Document,
    revision: String,
    source_root: String,
    state_refs: BTreeMap<String, BTreeSet<String>>,
}
impl ProjectKnowledge {
    pub fn parse(bytes: &[u8], expected_project_id: &str, source: &ModuleBundle) -> Result<Self> {
        if bytes.len() > MAX_BYTES {
            return Err(error("PK_RESOURCE_LIMIT", "knowledge bytes"));
        }
        crate::check_json_depth(bytes).map_err(|_| error("PK_RESOURCE_LIMIT", "JSON depth"))?;
        let strict: crate::StrictValue =
            serde_json::from_slice(bytes).map_err(|_| error("PK_WIRE_INVALID", "strict JSON"))?;
        let value = strict.to_json();
        if canonical(&value) != bytes {
            return Err(error("PK_NONCANONICAL", "canonical bytes required"));
        }
        let document: Document = serde_json::from_value(value.clone())
            .map_err(|_| error("PK_WIRE_INVALID", "knowledge shape"))?;
        if canonical(&serde_json::to_value(&document).expect("knowledge serialization")) != bytes {
            return Err(error(
                "PK_WIRE_INVALID",
                "all fields, including nullable fields, are explicit",
            ));
        }
        if document.domain != "clickstack.project-knowledge" || document.schema_version != 1 {
            return Err(error("PK_UNKNOWN_SCHEMA", "knowledge version"));
        }
        if document.project_id != expected_project_id {
            return Err(error("PK_PROJECT_MISMATCH", "expected project"));
        }
        let graph =
            ProjectGraph::from_bundle(source).map_err(|e| error("PK_SOURCE_GRAPH", e.code))?;
        let state_refs = validate::document(&document, source, &graph)?;
        lifecycle::snapshot(&document)?;
        Ok(Self {
            document,
            revision: crate::hex_sha256(bytes),
            source_root: source.source_root().into(),
            state_refs,
        })
    }
    pub fn revision(&self) -> &str {
        &self.revision
    }
    pub fn audit(&self) -> Value {
        serde_json::to_value(&self.document).expect("checked knowledge")
    }
    pub fn validate_successor(&self, next: &Self) -> Result<Value> {
        if self.document.project_id != next.document.project_id
            || next.document.parent.as_deref() != Some(self.revision())
        {
            return Err(error(
                "PK_PARENT_MISMATCH",
                "same project and exact parent revision required",
            ));
        }
        lifecycle::successor(&self.document, &next.document)?;
        Ok(
            json!({"domain":"clickstack.knowledge-parent-check","schema_version":1,
            "project_id":self.document.project_id,"parent":self.revision(),"revision":next.revision(),
            "status":"VALIDATED_PARENT_TRANSITION","authority":"NONE"}),
        )
    }
    pub fn context(&self, source: &ModuleBundle, targets: &[String]) -> Result<Value> {
        if source.source_root() != self.source_root {
            return Err(error(
                "PK_STALE_SOURCE",
                "reparse knowledge against the current source",
            ));
        }
        let graph =
            ProjectGraph::from_bundle(source).map_err(|e| error("PK_SOURCE_GRAPH", e.code))?;
        let impact = graph
            .impact(targets)
            .map_err(|e| error("PK_TARGET_INVALID", e.code))?;
        let affected: BTreeSet<String> =
            serde_json::from_value(impact["affected_nodes"].clone()).expect("constructed impact");
        let applies = |scope: &Scope| match scope {
            Scope::Project => true,
            Scope::Nodes { nodes } => nodes.iter().any(|id| affected.contains(id)),
        };
        let rules: Vec<_> = self
            .document
            .rules
            .iter()
            .filter(|r| {
                r.status == Status::Accepted
                    && (applies(&r.scope)
                        || self.state_refs[&r.id]
                            .iter()
                            .any(|id| affected.contains(id)))
            })
            .collect();
        let decision_ids: BTreeSet<_> = rules.iter().flat_map(|r| r.decision_ids.iter()).collect();
        let decisions: Vec<_> = self
            .document
            .decisions
            .iter()
            .filter(|d| {
                d.status == Status::Accepted && (applies(&d.scope) || decision_ids.contains(&d.id))
            })
            .collect();
        let value = json!({"domain":"clickstack.knowledge-context","schema_version":1,
            "project_id":self.document.project_id,"knowledge_revision":self.revision(),
            "source_root":self.source_root,"graph_id":graph.id(),"mandatory_rules":rules,
            "decisions":decisions,"complete":true,"proof_level":"KNOWLEDGE_CONTEXT_NOT_VERIFICATION",
            "parent_transition":"NOT_ESTABLISHED_BY_CONTEXT"});
        if canonical(&value).len() > MAX_CONTEXT {
            return Err(error(
                "PK_CONTEXT_RESOURCE_LIMIT",
                "mandatory knowledge cannot be truncated",
            ));
        }
        Ok(value)
    }
}
