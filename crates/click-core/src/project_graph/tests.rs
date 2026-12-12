use super::*;
use std::{fs, path::Path};

fn counter() -> ModuleBundle {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/clickstack-modules/v1/counter-v2");
    let manifest: Value =
        serde_json::from_slice(&fs::read(root.join("modules.project.json")).unwrap()).unwrap();
    let mut modules = serde_json::Map::new();
    for row in manifest["modules"].as_array().unwrap() {
        modules.insert(
            row["name"].as_str().unwrap().into(),
            serde_json::from_slice::<Value>(
                &fs::read(root.join(row["path"].as_str().unwrap())).unwrap(),
            )
            .unwrap(),
        );
    }
    ModuleBundle::from_source(manifest, Value::Object(modules)).unwrap()
}
fn changed(mut source: Value, mutate: impl FnOnce(&mut Value)) -> ModuleBundle {
    mutate(&mut source);
    let modules = source["modules"].clone();
    for row in source["manifest"]["modules"].as_array_mut().unwrap() {
        let bytes = [
            canonical(&modules[row["name"].as_str().unwrap()]),
            b"\n".to_vec(),
        ]
        .concat();
        row["sha256"] = json!(crate::hex_sha256(&bytes));
    }
    ModuleBundle::from_source(source["manifest"].clone(), source["modules"].clone()).unwrap()
}
fn has(graph: &ProjectGraph, from: &str, to: &str, kind: &str) -> bool {
    graph
        .edges
        .iter()
        .any(|e| e.from == from && e.to == to && e.kind == kind)
}
fn impacted(graph: &ProjectGraph, target: &str) -> BTreeSet<String> {
    serde_json::from_value(graph.impact(&[target.into()]).unwrap()["affected_nodes"].clone())
        .unwrap()
}

#[test]
fn project_graph_identity_is_canonical_revision_and_profile_bound() {
    let source = counter();
    let graph = ProjectGraph::from_bundle(&source).unwrap();
    assert_eq!(
        graph.audit(),
        ProjectGraph::from_bundle(&source).unwrap().audit()
    );
    let mut body = graph.audit();
    let hash = body.as_object_mut().unwrap().remove("graph_id").unwrap();
    assert_eq!(hash, json!(crate::hex_sha256(&canonical(&body))));
    assert_eq!(body["source_root"], source.source_root());
    assert_eq!(
        body["language_schema_sha256"],
        crate::language::language_profile(2)
            .unwrap()
            .language_schema_sha256
    );
    let revised = changed(source.audit(), |v| {
        v["modules"]["types"]["body"]["types"][1]["max"] = json!(101)
    });
    assert_ne!(
        graph.id(),
        ProjectGraph::from_bundle(&revised).unwrap().id()
    );
    body["analyzer_version"] = json!("different-analyzer");
    assert_ne!(hash, json!(crate::hex_sha256(&canonical(&body))));
}

#[test]
fn project_graph_finds_shared_field_consumers_without_import_closure() {
    let graph = ProjectGraph::from_bundle(&counter()).unwrap();
    let affected = impacted(&graph, "decl/transactions/counter.advance");
    assert!(affected.contains("state/value"));
    assert!(affected.contains("decl/transactions/counter.next"));
    assert!(affected.contains("decl/commands/counter.advance"));
    assert!(!affected.contains("decl/transactions/counter.close"));
    assert!(
        graph
            .nodes
            .values()
            .filter(|n| n.id.starts_with("decl/projections/"))
            .any(|n| affected.contains(&n.id))
    );
    assert!(has(
        &graph,
        "decl/transactions/counter.advance",
        "state/value",
        "read"
    ));
    assert!(has(
        &graph,
        "decl/transactions/counter.advance",
        "state/value",
        "write"
    ));
    assert!(has(
        &graph,
        "state/value",
        "decl/transactions/counter.advance",
        "interference"
    ));
    assert_eq!(graph.impact(&[]).unwrap_err().code, "PG_UNKNOWN_TARGET");
    assert_eq!(
        graph.inspect("decl/transactions/missing").unwrap_err().code,
        "PG_UNKNOWN_TARGET"
    );
    assert_eq!(
        graph.impact(&["state/missing".into()]).unwrap_err().code,
        "PG_UNKNOWN_TARGET"
    );
    assert_eq!(
        graph
            .impact(&["state/value".into(), "state/value".into()])
            .unwrap(),
        graph.impact(&["state/value".into()]).unwrap()
    );
}

#[test]
fn project_graph_tracks_before_reads_and_does_not_invent_plain_set_reads() {
    let source = changed(counter().audit(), |v| {
        v["modules"]["operation.000"]["body"]["transactions"][0]["steps"][0]["condition"] = json!({"kind":"eq","left":{"kind":"ref","path":"before.epoch"},"right":{"kind":"ref","path":"state.epoch"}});
    });
    let graph = ProjectGraph::from_bundle(&source).unwrap();
    assert!(has(
        &graph,
        "decl/transactions/counter.advance",
        "state/epoch",
        "read"
    ));
    assert!(has(
        &graph,
        "decl/transactions/counter.finish",
        "state/finished",
        "write"
    ));
    assert!(!has(
        &graph,
        "decl/transactions/counter.finish",
        "state/finished",
        "read"
    ));
    assert!(has(
        &graph,
        "decl/transactions/counter.finish",
        "state/table_closed",
        "read"
    ));
}

#[test]
fn project_graph_keeps_source_looking_constant_payloads_as_data() {
    let source = changed(counter().audit(), |v| {
        v["modules"]["types"]["body"]["types"].as_array_mut().unwrap().push(json!({"id":"LiteralPayload","kind":"record","fields":{"kind":"Text","type":"Text"}}));
        v["manifest"]["link_order"]["types"]
            .as_array_mut()
            .unwrap()
            .push(json!("LiteralPayload"));
        v["modules"]["view"]["body"]["projections"][0]["fields"]["literal"] = json!({"kind":"const","type":"LiteralPayload","value":{"kind":"bool_to_u64","type":"NotAType"}});
    });
    let graph = ProjectGraph::from_bundle(&source).unwrap();
    let projection = graph
        .nodes
        .keys()
        .find(|id| id.starts_with("decl/projections/"))
        .unwrap();
    assert!(has(&graph, projection, "decl/types/LiteralPayload", "type"));
    // Interpreting the literal payload as source would incorrectly resolve
    // NotAType and reject this otherwise valid program.
    let original = ProjectGraph::from_bundle(&counter()).unwrap();
    let reads = |g: &ProjectGraph| {
        g.edges
            .iter()
            .filter(|e| e.from == *projection && e.kind == "read")
            .map(|e| e.to.clone())
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(reads(&graph), reads(&original));
}

#[test]
fn project_graph_global_rules_and_types_have_explicit_consumers() {
    let graph = ProjectGraph::from_bundle(&counter()).unwrap();
    let policies = impacted(&graph, "policy/roles");
    for id in graph
        .nodes
        .keys()
        .filter(|id| id.starts_with("decl/transactions/"))
    {
        assert!(policies.contains(id));
    }
    assert!(has(&graph, "state/value", "decl/types/Count", "type"));
    assert!(has(
        &graph,
        "policy/state-layout",
        "decl/types/State",
        "type"
    ));
    assert!(has(&graph, "policy/roles", "state/table_closed", "policy"));
    assert_eq!(impacted(&graph, "policy/program").len(), graph.nodes.len());
    let inspection = graph.inspect("decl/commands/counter.advance").unwrap();
    assert_eq!(inspection["node"]["owner"], "operation.000");
    assert_eq!(inspection["impact_semantics"], SEMANTICS);
}

#[test]
fn project_graph_events_and_deadlines_reach_producers_and_handlers() {
    let source = changed(counter().audit(), |v| {
        let body = &mut v["modules"]["operation.000"]["body"];
        body["events"] = json!([{"id":"counter.changed","payload":"Empty","visibility":"PUBLIC"}]);
        body["deadlines"] =
            json!([{"id":"counter.timeout","payload":"Empty","event_type":"counter.timer"}]);
        body["transactions"].as_array_mut().unwrap().push(json!({"id":"counter.timer","input":"Empty","trigger":{"deadline":"counter.timeout"},"effects":["STATE_READ","STATE_WRITE"],"steps":[{"kind":"set","target":"state.finished","value":{"kind":"const","type":"Bool","value":false}}]}));
        let tx = &mut body["transactions"][0];
        tx["effects"] = json!([
            "STATE_READ",
            "STATE_WRITE",
            "EVENT_EMIT",
            "DEADLINE_SCHEDULE",
            "DEADLINE_CANCEL"
        ]);
        tx["steps"].as_array_mut().unwrap().extend([
            json!({"kind":"emit","event_type":"counter.changed","payload":{}}),
            json!({"kind":"schedule_deadline","deadline_id":"counter.timeout","transaction":"counter.timer","due_at_ms":{"kind":"const","type":"Count","value":1},"event_id":{"kind":"const","type":"EventId","value":"tick"},"input":{}}),
            json!({"kind":"cancel_deadline","deadline_id":"counter.timeout"})
        ]);
        for (section, id) in [
            ("events", "counter.changed"),
            ("deadlines", "counter.timeout"),
            ("transactions", "counter.timer"),
        ] {
            v["manifest"]["link_order"][section]
                .as_array_mut()
                .unwrap()
                .push(json!(id));
        }
    });
    let graph = ProjectGraph::from_bundle(&source).unwrap();
    assert!(has(
        &graph,
        "decl/transactions/counter.advance",
        "decl/events/counter.changed",
        "emit"
    ));
    assert!(has(
        &graph,
        "decl/deadlines/counter.timeout",
        "decl/transactions/counter.timer",
        "deadline"
    ));
    assert!(has(
        &graph,
        "decl/transactions/counter.timer",
        "decl/deadlines/counter.timeout",
        "trigger"
    ));
    assert!(
        impacted(&graph, "decl/transactions/counter.advance")
            .contains("decl/transactions/counter.timer")
    );
}

#[test]
fn project_graph_uses_pointer_ids_and_never_admits_corrupt_source() {
    assert_eq!(declaration("types", "a/b~c"), "decl/types/a~1b~0c");
    let source = counter();
    let mut value = source.audit();
    value["modules"]["operation.000"]["body"]["transactions"][0]["input"] = json!("MissingType");
    assert!(
        ModuleBundle::from_source(value["manifest"].clone(), value["modules"].clone()).is_err()
    );
    let mut output = ProjectGraph::from_bundle(&source).unwrap().audit();
    output["source_root"] = json!("0".repeat(64));
    assert!(ModuleBundle::parse(&canonical(&output)).is_err());
}

#[test]
fn project_graph_enforces_output_bounds_without_rejecting_unicode_characters_as_bytes() {
    let add_type = |name: String| {
        changed(counter().audit(), |v| {
            v["modules"]["types"]["body"]["types"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":name,"kind":"bool"}));
            v["manifest"]["link_order"]["types"]
                .as_array_mut()
                .unwrap()
                .push(json!(name));
        })
    };
    let unicode = "😀".repeat(120);
    let graph = ProjectGraph::from_bundle(&add_type(unicode.clone())).unwrap();
    assert!(graph.inspect(&declaration("types", &unicode)).is_ok());
    assert_eq!(
        ProjectGraph::from_bundle(&add_type("x".repeat(256)))
            .unwrap_err()
            .code,
        "PG_RESOURCE_LIMIT"
    );
}
