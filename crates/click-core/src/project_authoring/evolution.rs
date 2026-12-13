//! Explicit logical-state data conversion. Never source acceptance or runtime restore.
use super::{ProjectSource, Result, canonical, error, exact, nested, views};
use crate::project_graph::{ANALYZER_VERSION, ProjectGraph};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const PROJECT_EVOLUTION_MAX_BYTES: usize = 11 * 1024 * 1024;
const VERSION: &str = "clickstack.evolution/1";
const MAX_SNAPSHOT: usize = 2 * 1024 * 1024;
fn hash(value: &Value) -> String {
    crate::hex_sha256(&canonical(value))
}
fn need(ok: bool, detail: &str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(error("PE_INVALID", detail))
    }
}
fn bounded(value: Value, id: &str, max: usize) -> Result<Value> {
    let mut value = value;
    value[id] = json!(hash(&value));
    if canonical(&value).len() > max {
        return Err(error(
            "PE_RESOURCE_LIMIT",
            "complete output cannot be truncated",
        ));
    }
    Ok(value)
}
fn strict(bytes: &[u8], max: usize, depth: usize) -> Result<Value> {
    if bytes.len() > max {
        return Err(error("PE_RESOURCE_LIMIT", "input bytes"));
    }
    // The parser has its own finite recursion bound. The closed input then gets
    // the tighter profile-specific bound, including wrapper levels.
    let wire: crate::StrictValue =
        serde_json::from_slice(bytes).map_err(|_| error("PE_WIRE_INVALID", "strict JSON"))?;
    let value = wire.to_json();
    fn within(v: &Value, remaining: usize) -> bool {
        match v {
            Value::Object(o) => remaining > 0 && o.values().all(|v| within(v, remaining - 1)),
            Value::Array(a) => remaining > 0 && a.iter().all(|v| within(v, remaining - 1)),
            _ => true,
        }
    }
    need(within(&value, depth), "JSON depth")?;
    need(canonical(&value) == bytes, "canonical JSON required")?;
    Ok(value)
}
fn graph(source: &ProjectSource) -> Result<ProjectGraph> {
    ProjectGraph::from_bundle(source.module_bundle()).map_err(|e| nested("PE_GRAPH", e.code))
}
fn pointer(s: &str) -> String {
    s.replace('~', "~0").replace('/', "~1")
}
fn type_node(s: &str) -> String {
    format!("decl/types/{}", pointer(s))
}

fn state_descriptor(source: &ProjectSource) -> Result<Value> {
    let bundle = source.module_bundle().audit();
    let program = &bundle["program"];
    let graph = graph(source)?;
    let mut pending = vec![type_node(
        program["state"]["type"]
            .as_str()
            .expect("verified state type"),
    )];
    pending.extend(
        program["state"]["fields"]
            .as_object()
            .expect("state fields")
            .values()
            .map(|t| type_node(t.as_str().expect("field type"))),
    );
    let mut types = BTreeMap::new();
    while let Some(id) = pending.pop() {
        if types.contains_key(&id) {
            continue;
        }
        let inspection = graph.inspect(&id).map_err(|e| nested("PE_GRAPH", e.code))?;
        types.insert(
            id.clone(),
            views::node_body(&bundle, &inspection["node"], &id)?,
        );
        for edge in inspection["dependencies"].as_array().expect("graph edges") {
            if edge["kind"] == "type" {
                pending.push(edge["to"].as_str().expect("type edge").to_owned());
            }
        }
    }
    // Graph IDs escape JSON-pointer characters. Descriptor order is the raw
    // declaration ID order used by the independent canonical reference.
    let mut types: Vec<_> = types.into_values().collect();
    types.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    Ok(
        json!({"domain":"clickstack.logical-state-schema","schema_version":1,"project_id":source.project_id(),"state_type":program["state"]["type"],"fields":program["state"]["fields"],"types":types}),
    )
}
fn interfaces(source: &ProjectSource) -> Result<BTreeMap<String, Value>> {
    let bundle = source.module_bundle().audit();
    let mut result = BTreeMap::new();
    for node in graph(source)?.audit()["nodes"]
        .as_array()
        .expect("graph nodes")
    {
        let id = node["id"].as_str().expect("graph id");
        let data = views::node_interface(&bundle, node, id)?;
        result.insert(
            id.to_owned(),
            json!({"node":node,"sha256":hash(&json!({"node":node,"data":data}))}),
        );
    }
    Ok(result)
}
pub fn analyze_project_evolution(base: &ProjectSource, candidate: &ProjectSource) -> Result<Value> {
    need(
        base.project_id() == candidate.project_id(),
        "project mismatch",
    )?;
    let before = interfaces(base)?;
    let after = interfaces(candidate)?;
    let ids: BTreeSet<_> = before.keys().chain(after.keys()).collect();
    let delta: Vec<_> = ids.into_iter().filter_map(|id| {
        let a = before.get(id); let b = after.get(id);
        if a == b { return None; }
        Some(json!({"node_id":id,"change":if a.is_none(){"ADDED"}else if b.is_none(){"REMOVED"}else{"CHANGED"},"before_node":a.map(|v|&v["node"]),"after_node":b.map(|v|&v["node"]),"before_sha256":a.map(|v|&v["sha256"]),"after_sha256":b.map(|v|&v["sha256"])}))
    }).collect();
    let bp = base.module_bundle().audit();
    let cp = candidate.module_bundle().audit();
    bounded(
        json!({"domain":"clickstack.project-evolution-analysis","schema_version":1,"project_id":base.project_id(),"base_project_root":base.root(),"candidate_project_root":candidate.root(),"base_knowledge_revision":base.knowledge().revision(),"candidate_knowledge_revision":candidate.knowledge().revision(),"base_language_version":bp["program"]["language_version"],"candidate_language_version":cp["program"]["language_version"],"analyzer_version":ANALYZER_VERSION,"evolution_version":VERSION,"base_state_schema_sha256":hash(&state_descriptor(base)?),"candidate_state_schema_sha256":hash(&state_descriptor(candidate)?),"interface_delta_sha256":hash(&json!(delta)),"interface_delta":delta,"comparison_scope":"DECLARED_INTERFACE_COMPARISON_ONLY","behavioral_compatibility":"NOT_PROVEN","complete":true,"truncated":false,"authority":"EVOLUTION_DATA_ONLY","release_authorized":false}),
        "analysis_id",
        262_144,
    )
}
fn evaluate(source: &ProjectSource, state: &Value) -> Result<Value> {
    let evaluation = source
        .knowledge()
        .evaluate_state(
            source.module_bundle(),
            &["policy/program".into()],
            &canonical(state),
        )
        .map_err(|e| nested("PE_STATE_INVALID", e.code))?;
    need(
        evaluation["complete"] == true && evaluation["all_hold"] == true,
        "all accepted state rules must hold",
    )?;
    Ok(evaluation)
}
pub fn snapshot_project_state(source: &ProjectSource, state_bytes: &[u8]) -> Result<Value> {
    let state = strict(state_bytes, 1_048_576, 64)?;
    evaluate(source, &state)?;
    bounded(
        json!({"domain":"clickstack.logical-state-snapshot","schema_version":1,"project_id":source.project_id(),"project_root":source.root(),"state_schema_sha256":hash(&state_descriptor(source)?),"state":state}),
        "snapshot_id",
        MAX_SNAPSHOT,
    )
}
fn snapshot(source: &ProjectSource, bytes: &[u8]) -> Result<Value> {
    let v = strict(bytes, MAX_SNAPSHOT, 65)?;
    exact(
        &v,
        &[
            "domain",
            "schema_version",
            "project_id",
            "project_root",
            "state_schema_sha256",
            "state",
            "snapshot_id",
        ],
    )?;
    let expected = snapshot_project_state(source, &canonical(&v["state"]))?;
    need(v == expected, "snapshot identity/source/schema")?;
    Ok(v)
}

/// A checked pure transformation. Serialized PASS data cannot construct it.
/// ```compile_fail
/// use click_core::project_authoring::ProjectEvolution;
/// let _: ProjectEvolution = serde_json::from_str("{}").unwrap();
/// ```
#[derive(Debug)]
pub struct ProjectEvolution {
    base: ProjectSource,
    candidate: ProjectSource,
    plan: Value,
    plan_id: String,
}
impl ProjectEvolution {
    pub fn prepare(base: ProjectSource, candidate: ProjectSource, bytes: &[u8]) -> Result<Self> {
        let plan = strict(bytes, 16_384, 16)?;
        exact(
            &plan,
            &[
                "domain",
                "schema_version",
                "project_id",
                "base_project_root",
                "candidate_project_root",
                "base_state_schema_sha256",
                "candidate_state_schema_sha256",
                "interface_delta_sha256",
                "operation",
            ],
        )?;
        need(
            plan["domain"] == "clickstack.logical-state-evolution-plan"
                && plan["schema_version"] == 1,
            "plan version",
        )?;
        let analysis = analyze_project_evolution(&base, &candidate)?;
        need(plan["project_id"] == base.project_id(), "plan project")?;
        for key in [
            "base_project_root",
            "candidate_project_root",
            "base_state_schema_sha256",
            "candidate_state_schema_sha256",
            "interface_delta_sha256",
        ] {
            need(plan[key] == analysis[key], "stale plan identity")?;
        }
        need(base.root() != candidate.root(), "unchanged source root")?;
        need(
            base.knowledge().audit() == candidate.knowledge().audit(),
            "frozen knowledge changed",
        )?;
        need(
            analysis["base_language_version"] == analysis["candidate_language_version"],
            "language changed",
        )?;
        match plan["operation"]["kind"].as_str() {
            Some("same_declared_interface") => {
                exact(&plan["operation"], &["kind"])?;
                need(
                    analysis["base_state_schema_sha256"]
                        == analysis["candidate_state_schema_sha256"]
                        && analysis["interface_delta"] == json!([]),
                    "declared interface changed",
                )?;
            }
            Some("add_private_scalar_field") => {
                private_addition(&base, &candidate, &plan["operation"])?;
            }
            _ => {
                return Err(error(
                    "PE_UNSUPPORTED",
                    "explicit supported evolution operation required",
                ));
            }
        }
        Ok(Self {
            base,
            candidate,
            plan_id: hash(&plan),
            plan,
        })
    }
    pub fn migrate_state(&self, bytes: &[u8]) -> Result<Value> {
        let old = snapshot(&self.base, bytes)?;
        let before = evaluate(&self.base, &old["state"])?;
        let mut state = old["state"].clone();
        if self.plan["operation"]["kind"] == "add_private_scalar_field" {
            let field = self.plan["operation"]["field"]
                .as_str()
                .expect("checked field");
            state
                .as_object_mut()
                .expect("typed state")
                .insert(field.into(), self.plan["operation"]["default"].clone());
        }
        let new = snapshot_project_state(&self.candidate, &canonical(&state))?;
        let after = evaluate(&self.candidate, &state)?;
        need(
            before["checks"] == after["checks"],
            "rule identities changed",
        )?;
        let checks: Vec<_> = before["checks"]
            .as_array()
            .expect("checked evaluations")
            .iter()
            .map(|c| json!({"rule_id":c["rule_id"],"before_holds":true,"after_holds":true}))
            .collect();
        bounded(
            json!({"domain":"clickstack.logical-state-migration-result","schema_version":1,"project_id":self.base.project_id(),"base_project_root":self.base.root(),"candidate_project_root":self.candidate.root(),"plan_id":self.plan_id,"old_snapshot_id":old["snapshot_id"],"snapshot":new,"before_state_sha256":hash(&old["state"]),"after_state_sha256":hash(&state),"rule_checks":checks,"complete_rule_check":true,"rule_check_scope":"ALL_ACCEPTED_PROJECT_RULES","compatibility_scope":"TYPED_LOGICAL_STATE_ONLY","runtime_checkpoint_restored":false,"source_applied":false,"proof_level":"TYPED_LOGICAL_STATE_CONVERSION_ONLY","authority":"STATE_DATA_MIGRATION_ONLY","release_authorized":false}),
            "migration_id",
            3 * 1024 * 1024,
        )
    }
}

fn private_addition(base: &ProjectSource, candidate: &ProjectSource, op: &Value) -> Result<()> {
    exact(op, &["kind", "field", "type", "default", "visibility"])?;
    let field = op["field"]
        .as_str()
        .ok_or_else(|| error("PE_INVALID", "field string"))?;
    need(
        !field.is_empty()
            && field.len() <= 64
            && field.bytes().enumerate().all(|(i, b)| {
                b == b'_' || b.is_ascii_alphabetic() || (i > 0 && b.is_ascii_digit())
            }),
        "ASCII field name",
    )?;
    need(op["visibility"] == "PRIVATE", "private field only")?;
    let typ = op["type"]
        .as_str()
        .ok_or_else(|| error("PE_INVALID", "type string"))?;
    let bundle = base.module_bundle().audit();
    let p = &bundle["program"];
    need(
        p["state"]["fields"].get(field).is_none()
            && !p["types"]
                .as_array()
                .expect("types")
                .iter()
                .any(|t| t["id"] == field),
        "fresh field required",
    )?;
    let graph = graph(base)?;
    let type_info = graph
        .inspect(&type_node(typ))
        .map_err(|e| nested("PE_TYPE", e.code))?;
    let definition = views::node_body(&bundle, &type_info["node"], &type_node(typ))?;
    need(
        match definition["kind"].as_str() {
            Some("bool") => op["default"].is_boolean(),
            Some("bounded_u64") => op["default"].as_u64().is_some_and(|n| {
                n <= 9_007_199_254_740_991
                    && n >= definition["min"].as_u64().expect("bound")
                    && n <= definition["max"].as_u64().expect("bound")
            }),
            _ => false,
        },
        "typed scalar default",
    )?;
    let state_type = p["state"]["type"].as_str().expect("state type");
    let record = graph
        .inspect(&type_node(state_type))
        .map_err(|e| nested("PE_GRAPH", e.code))?;
    need(
        !record["consumers"]
            .as_array()
            .expect("consumers")
            .iter()
            .any(|e| e["from"].as_str().is_some_and(|s| s.starts_with("decl/"))),
        "shared state record type cannot be extended",
    )?;
    let layout = graph
        .inspect("policy/state-layout")
        .map_err(|e| nested("PE_GRAPH", e.code))?;
    let privacy = graph
        .inspect("policy/privacy")
        .map_err(|e| nested("PE_GRAPH", e.code))?;
    let owner = |v: &Value| v["node"]["owner"].as_str().expect("graph owner").to_owned();
    let state_owner = owner(&layout);
    let record_owner = owner(&record);
    let privacy_owner = owner(&privacy);
    let provider = owner(&type_info);
    let mut expected = base.audit();
    expected["modules"][&state_owner]["body"]["state"]["fields"][field] = json!(typ);
    expected["modules"][&state_owner]["body"]["state"]["initial"][field] = op["default"].clone();
    let declaration = expected["modules"][&record_owner]["body"]["types"]
        .as_array_mut()
        .expect("type declarations")
        .iter_mut()
        .find(|t| t["id"] == state_type)
        .expect("state record declaration");
    need(
        declaration["kind"] == "record",
        "state record type required",
    )?;
    declaration["fields"][field] = json!(typ);
    expected["modules"][&privacy_owner]["body"]["privacy"]["fields"][format!("state.{field}")] =
        json!("PRIVATE");
    for owner in BTreeSet::from([state_owner, record_owner]) {
        if owner != provider {
            let imports = expected["modules"][&owner]["imports"]
                .as_array_mut()
                .expect("imports");
            if !imports.contains(&json!(provider)) {
                imports.push(json!(provider));
                imports.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
            }
        }
    }
    let modules = expected["modules"].clone();
    for pin in expected["manifest"]["modules"]
        .as_array_mut()
        .expect("pins")
    {
        let bytes = [
            canonical(&modules[pin["name"].as_str().expect("module name")]),
            b"\n".to_vec(),
        ]
        .concat();
        pin["sha256"] = json!(crate::hex_sha256(&bytes));
    }
    need(
        expected == candidate.audit(),
        "candidate must equal the exact private field patch",
    )
}

/// Closed read-only transport. No repository, proposal or runtime command input.
pub fn run_project_evolution_test(
    action: &str,
    bytes: &[u8],
    admitted_sha256: &str,
) -> Result<Value> {
    need(
        crate::hex_sha256(bytes) == admitted_sha256,
        "raw request pin",
    )?;
    let v = strict(bytes, PROJECT_EVOLUTION_MAX_BYTES, 68)?;
    let fields = match action {
        "evolution-analyze" => vec![
            "domain",
            "schema_version",
            "project_id",
            "base_project_root",
            "candidate_project_root",
            "base_source",
            "candidate_source",
        ],
        "state-snapshot" => vec![
            "domain",
            "schema_version",
            "project_id",
            "base_project_root",
            "base_source",
            "state",
        ],
        "state-migrate" => vec![
            "domain",
            "schema_version",
            "project_id",
            "base_project_root",
            "candidate_project_root",
            "base_source",
            "candidate_source",
            "plan",
            "snapshot",
        ],
        _ => return Err(error("PE_UNSUPPORTED", "read-only evolution action")),
    };
    exact(&v, &fields)?;
    need(
        v["domain"] == format!("clickstack.{action}-request") && v["schema_version"] == 1,
        "request version",
    )?;
    let id = v["project_id"]
        .as_str()
        .ok_or_else(|| error("PE_INVALID", "project ID"))?;
    let base = ProjectSource::parse(&canonical(&v["base_source"]), id)?;
    need(v["base_project_root"] == base.root(), "base root")?;
    if action == "state-snapshot" {
        return snapshot_project_state(&base, &canonical(&v["state"]));
    }
    let candidate = ProjectSource::parse(&canonical(&v["candidate_source"]), id)?;
    need(
        v["candidate_project_root"] == candidate.root(),
        "candidate root",
    )?;
    if action == "evolution-analyze" {
        return analyze_project_evolution(&base, &candidate);
    }
    ProjectEvolution::prepare(base, candidate, &canonical(&v["plan"]))?
        .migrate_state(&canonical(&v["snapshot"]))
}
