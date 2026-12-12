//! Revision-bound static source views. A graph is not a verification receipt.
mod build;
#[cfg(test)]
mod tests;

use crate::module_authoring::ModuleBundle;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const ANALYZER_VERSION: &str = "clickstack.graph/1";
const SEMANTICS: &str = "CONSERVATIVE_STATIC_NOT_BEHAVIORAL_PROOF";
const MAX_NODES: usize = 100_000;
const MAX_EDGES: usize = 1_000_000;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct GraphError {
    pub code: &'static str,
    pub detail: String,
}
type Result<T> = std::result::Result<T, GraphError>;
fn error(code: &'static str, detail: impl Into<String>) -> GraphError {
    GraphError {
        code,
        detail: detail.into(),
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
struct Node {
    id: String,
    kind: &'static str,
    owner: String,
    name: String,
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord)]
struct Edge {
    from: String,
    to: String,
    kind: &'static str,
}

/// Constructed only from verified source; serialized output grants no authority.
/// ```compile_fail
/// use click_core::project_graph::ProjectGraph;
/// let _: ProjectGraph = serde_json::from_str("{}").unwrap();
/// ```
#[derive(Debug, Clone)]
pub struct ProjectGraph {
    value: Value,
    nodes: BTreeMap<String, Node>,
    edges: BTreeSet<Edge>,
    incoming: BTreeMap<String, BTreeSet<String>>,
}

impl ProjectGraph {
    pub fn from_bundle(bundle: &ModuleBundle) -> Result<Self> {
        build::build(bundle)
    }
    pub fn id(&self) -> &str {
        self.value["graph_id"]
            .as_str()
            .expect("constructed graph identity")
    }
    pub fn audit(&self) -> Value {
        self.value.clone()
    }
    pub fn source_root(&self) -> &str {
        self.value["source_root"]
            .as_str()
            .expect("constructed source identity")
    }
    pub fn contains_node(&self, id: &str) -> bool {
        self.nodes.contains_key(id)
    }
    pub fn inspect(&self, id: &str) -> Result<Value> {
        let node = self
            .nodes
            .get(id)
            .ok_or_else(|| error("PG_UNKNOWN_TARGET", id))?;
        let dependencies: Vec<_> = self.edges.iter().filter(|e| e.from == id).collect();
        let consumers: Vec<_> = self.edges.iter().filter(|e| e.to == id).collect();
        Ok(
            json!({"domain":"clickstack.project-inspection","schema_version":1,
            "graph_id":self.id(),"source_root":self.value["source_root"],
            "node":node,"dependencies":dependencies,"consumers":consumers,
            "impact_semantics":SEMANTICS}),
        )
    }
    pub fn impact(&self, targets: &[String]) -> Result<Value> {
        if targets.is_empty() {
            return Err(error("PG_UNKNOWN_TARGET", "empty target set"));
        }
        let targets: BTreeSet<_> = targets.iter().cloned().collect();
        for id in &targets {
            if !self.nodes.contains_key(id) {
                return Err(error("PG_UNKNOWN_TARGET", id));
            }
        }
        let mut affected = targets.clone();
        let mut pending: Vec<_> = targets.iter().cloned().collect();
        while let Some(id) = pending.pop() {
            for consumer in self.incoming.get(&id).into_iter().flatten() {
                if affected.insert(consumer.clone()) {
                    pending.push(consumer.clone());
                }
            }
        }
        Ok(
            json!({"domain":"clickstack.project-impact","schema_version":1,
            "graph_id":self.id(),"source_root":self.value["source_root"],
            "targets":targets,"affected_nodes":affected,"impact_semantics":SEMANTICS}),
        )
    }
}

fn pointer(value: &str) -> String {
    value.replace('~', "~0").replace('/', "~1")
}
fn declaration(section: &str, id: &str) -> String {
    format!("decl/{section}/{}", pointer(id))
}
fn state(field: &str) -> String {
    format!("state/{}", pointer(field))
}
fn policy(name: &str) -> String {
    format!("policy/{name}")
}

/// Same canonical JSON representation used by the existing source protocol.
fn canonical(value: &Value) -> Vec<u8> {
    // serde_json::Map is sorted in this toolchain, including all nested objects.
    serde_json::to_vec(value).expect("constructed JSON value")
}
