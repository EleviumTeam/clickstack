//! Bounded source-derived display data; never qualification or cache authority.
use super::{ProjectSource, Result, canonical, error, exact, nested};
use crate::project_graph::{ANALYZER_VERSION, ProjectGraph};
use serde_json::{Value, json};

pub const VIEWER_VERSION: &str = "clickstack.views/1";
pub const MAX_VIEW_BYTES: usize = 262_144;
const KINDS: [&str; 5] = ["interface", "body", "consumers", "effects", "knowledge"];

pub(super) fn node_body(bundle: &Value, node: &Value, node_id: &str) -> Result<Value> {
    let name = node["name"].as_str().expect("constructed graph name");
    let program = &bundle["program"];
    match node["kind"].as_str() {
        Some("declaration") => {
            let section = node_id
                .split('/')
                .nth(1)
                .expect("graph declaration section");
            let key = if section == "diagnostics" {
                "code"
            } else {
                "id"
            };
            bundle["modules"][node["owner"].as_str().expect("graph owner")]["body"][section]
                .as_array()
                .and_then(|items| items.iter().find(|item| item[key] == name))
                .cloned()
                .ok_or_else(|| error("PV_SOURCE_NODE", "verified declaration owner"))
        }
        Some("state") => {
            let privacy_key = format!("state.{name}");
            let privacy = program["privacy"]["fields"]
                .get(&privacy_key)
                .unwrap_or(&program["privacy"]["default"]);
            Ok(
                json!({"type":program["state"]["fields"][name],"initial":program["state"]["initial"][name],"privacy":privacy}),
            )
        }
        Some("policy") => match name {
            "program" => Ok(
                json!({"domain":program["domain"],"schema_version":program["schema_version"],"language_version":program["language_version"]}),
            ),
            "state-layout" => Ok(program["state"].clone()),
            "roles" | "privacy" | "limits" => Ok(program[name].clone()),
            _ => Err(error("PV_SOURCE_NODE", "unsupported policy")),
        },
        _ => Err(error("PV_SOURCE_NODE", "unsupported graph node")),
    }
}

pub(super) fn node_interface(bundle: &Value, node: &Value, id: &str) -> Result<Value> {
    let mut value = node_body(bundle, node, id)?;
    if id.starts_with("decl/transactions/") {
        value
            .as_object_mut()
            .expect("verified transaction")
            .remove("steps");
    }
    Ok(value)
}

impl ProjectSource {
    /// Immutable data only. Preparation and actual verification remain separate.
    pub fn view(&self, node_id: &str, view_kind: &str) -> Result<Value> {
        if !KINDS.contains(&view_kind) {
            return Err(error(
                "PV_UNKNOWN_VIEW",
                "interface/body/consumers/effects/knowledge",
            ));
        }
        let graph = ProjectGraph::from_bundle(self.module_bundle())
            .map_err(|e| nested("PV_SOURCE_GRAPH", e.code))?;
        let inspection = graph
            .inspect(node_id)
            .map_err(|e| nested("PV_UNKNOWN_TARGET", e.code))?;
        let node = &inspection["node"];
        let mut omitted_fields = Vec::<&str>::new();
        let data = match view_kind {
            "body" | "interface" => {
                let bundle = self.module_bundle().audit();
                let value = if view_kind == "interface" {
                    node_interface(&bundle, node, node_id)?
                } else {
                    node_body(&bundle, node, node_id)?
                };
                if view_kind == "interface" && node_id.starts_with("decl/transactions/") {
                    omitted_fields.push("steps");
                }
                value
            }
            "consumers" => {
                json!({"direct_consumers":inspection["consumers"],"impact":graph.impact(&[node_id.into()]).map_err(|e| nested("PV_SOURCE_GRAPH",e.code))?})
            }
            "effects" => {
                let dispatch: Vec<_> = if node_id.starts_with("decl/commands/")
                    || node_id.starts_with("decl/deadlines/")
                {
                    inspection["dependencies"]
                        .as_array()
                        .expect("graph dependencies")
                        .iter()
                        .filter(|edge| {
                            edge["to"]
                                .as_str()
                                .is_some_and(|s| s.starts_with("decl/transactions/"))
                                && edge["kind"]
                                    == if node_id.starts_with("decl/commands/") {
                                        "reference"
                                    } else {
                                        "deadline"
                                    }
                        })
                        .cloned()
                        .collect()
                } else {
                    Vec::new()
                };
                json!({"scope":"DIRECT_STATIC_RELATIONSHIPS","direct_edges":inspection["dependencies"],"transaction_dispatch":dispatch,"runtime_effects_claimed":false})
            }
            "knowledge" => self
                .knowledge()
                .context(self.module_bundle(), &[node_id.into()])
                .map_err(|e| nested("PV_KNOWLEDGE", e.code))?,
            _ => unreachable!(),
        };
        let mut value = json!({"domain":"clickstack.project-view","schema_version":1,
            "project_id":self.project_id(),"project_root":self.root(),"knowledge_revision":self.knowledge().revision(),
            "graph_id":graph.id(),"analyzer_version":ANALYZER_VERSION,"viewer_version":VIEWER_VERSION,
            "view_kind":view_kind,"node":node,"data":data,"omitted_fields":omitted_fields,
            "complete_for_view":true,"truncated":false,"cache_policy":"RECOMPUTE","edit_preparation_required":true,
            "mandatory_obligations_included":view_kind=="knowledge","obligation_scope":"BASE_SOURCE_TARGET_ONLY",
            "impact_semantics":inspection["impact_semantics"],"authority":"DATA_VIEW_ONLY","release_authorized":false});
        value["view_id"] = json!(crate::hex_sha256(&canonical(&value)));
        if canonical(&value).len() > MAX_VIEW_BYTES {
            return Err(error(
                "PV_RESOURCE_LIMIT",
                "complete view cannot be truncated",
            ));
        }
        Ok(value)
    }
}

pub fn inspect_project_view_test(bytes: &[u8], admitted_sha256: &str) -> Result<Value> {
    if bytes.len() > super::PROJECT_ADMISSION_MAX_BYTES {
        return Err(error("PV_RESOURCE_LIMIT", "view request bytes"));
    }
    if crate::hex_sha256(bytes) != admitted_sha256 {
        return Err(error("PV_REQUEST_PIN", "raw view request digest"));
    }
    // Finite outer parser; source still enforces its original depth64 contract.
    let strict: crate::StrictValue = serde_json::from_slice(bytes)
        .map_err(|_| error("PV_WIRE_INVALID", "strict view request JSON"))?;
    let value = strict.to_json();
    if canonical(&value) != bytes {
        return Err(error("PV_WIRE_INVALID", "canonical view request"));
    }
    exact(
        &value,
        &[
            "domain",
            "schema_version",
            "project_id",
            "project_root",
            "source",
            "node_id",
            "view_kind",
        ],
    )?;
    if value["domain"] != "clickstack.project-view-request" || value["schema_version"] != 1 {
        return Err(error("PV_WIRE_INVALID", "view request version"));
    }
    let text = |key| {
        value[key]
            .as_str()
            .ok_or_else(|| error("PV_WIRE_INVALID", "view request scalar"))
    };
    let source = ProjectSource::parse(&canonical(&value["source"]), text("project_id")?)?;
    if source.root() != text("project_root")? {
        return Err(error("PV_STALE_SOURCE", "expected source root"));
    }
    source.view(text("node_id")?, text("view_kind")?)
}
