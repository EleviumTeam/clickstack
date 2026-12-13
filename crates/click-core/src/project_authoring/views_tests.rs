use super::*;
use crate::project_graph::ProjectGraph;
use serde_json::json;

fn fixture() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../../docs/v2/project-source.fixture.json"
    ))
    .unwrap()
}
fn source(value: &Value) -> ProjectSource {
    ProjectSource::parse(&canonical(value), "counter").unwrap()
}
fn repin(v: &mut Value) {
    v["manifest"]["knowledge"]["sha256"] = json!(crate::hex_sha256(&canonical(&v["knowledge"])));
    let modules = v["modules"].clone();
    for row in v["manifest"]["modules"].as_array_mut().unwrap() {
        let bytes = [
            canonical(&modules[row["name"].as_str().unwrap()]),
            b"\n".to_vec(),
        ]
        .concat();
        row["sha256"] = json!(crate::hex_sha256(&bytes));
    }
}
fn identity(value: &Value) {
    let mut body = value.clone();
    let id = body.as_object_mut().unwrap().remove("view_id").unwrap();
    assert_eq!(id, json!(crate::hex_sha256(&canonical(&body))));
    assert!(canonical(value).len() <= 262144);
}
#[test]
fn project_view_exact_bodies_interfaces_and_all_supported_node_kinds() {
    let v = fixture();
    let s = source(&v);
    let graph = ProjectGraph::from_bundle(s.module_bundle()).unwrap();
    for node in graph.audit()["nodes"].as_array().unwrap() {
        for kind in ["body", "interface", "consumers", "effects", "knowledge"] {
            let view = s.view(node["id"].as_str().unwrap(), kind).unwrap();
            identity(&view);
            assert_eq!(view["node"], *node);
            assert_eq!(view["project_root"], s.root());
            assert_eq!(view["knowledge_revision"], s.knowledge().revision());
            assert_eq!(view["authority"], "DATA_VIEW_ONLY");
            assert_eq!(view["edit_preparation_required"], true);
            assert_eq!(view["mandatory_obligations_included"], kind == "knowledge");
        }
    }
    let body = s.view("decl/transactions/counter.advance", "body").unwrap();
    assert_eq!(
        body["data"],
        v["modules"]["operation.000"]["body"]["transactions"][0]
    );
    let interface = s
        .view("decl/transactions/counter.advance", "interface")
        .unwrap();
    let mut expected = body["data"].clone();
    expected.as_object_mut().unwrap().remove("steps");
    assert_eq!(interface["data"], expected);
    assert_eq!(interface["omitted_fields"], json!(["steps"]));
    assert_eq!(body["omitted_fields"], json!([]));
    assert_eq!(
        s.view("state/value", "body").unwrap()["data"],
        json!({"type":"Count","initial":0,"privacy":"PUBLIC"})
    );
    assert_eq!(
        s.view("policy/privacy", "body").unwrap()["data"],
        v["modules"]["entry"]["body"]["privacy"]
    );
}
#[test]
fn project_view_full_root_invalidates_body_type_import_policy_and_knowledge_changes() {
    let original = source(&fixture())
        .view("decl/transactions/counter.advance", "interface")
        .unwrap();
    let mutations: [fn(&mut Value); 5] = [
        |v| {
            v["modules"]["operation.000"]["body"]["transactions"][0]["steps"][1]["by"]["value"] =
                json!(2)
        },
        |v| v["modules"]["types"]["body"]["types"][1]["max"] = json!(99),
        |v| v["modules"]["view"]["imports"] = json!(["shared", "state", "types"]),
        |v| v["modules"]["entry"]["body"]["limits"]["max_events"] = json!(65),
        |v| v["knowledge"]["decisions"][0]["reason"] = json!("A revised accepted reason."),
    ];
    for mutate in mutations {
        let mut v = fixture();
        mutate(&mut v);
        repin(&mut v);
        let view = source(&v)
            .view("decl/transactions/counter.advance", "interface")
            .unwrap();
        identity(&view);
        assert_eq!(view["data"], original["data"]);
        assert_ne!(view["project_root"], original["project_root"]);
        assert_ne!(view["view_id"], original["view_id"]);
    }
    let s = source(&fixture());
    assert_eq!(
        s.view("decl/transactions/counter.advance", "interface")
            .unwrap(),
        original
    );
}
#[test]
fn project_view_knowledge_keeps_project_predicate_and_linked_reason_obligations() {
    let mut v = fixture();
    let mut project = v["knowledge"]["rules"][0].clone();
    project["id"] = json!("rule.global");
    project["scope"] = json!({"kind":"project"});
    let mut predicate = v["knowledge"]["rules"][0].clone();
    predicate["id"] = json!("rule.predicate");
    predicate["scope"] = json!({"kind":"nodes","nodes":["decl/types/EventId"]});
    let rules = v["knowledge"]["rules"].as_array_mut().unwrap();
    rules.push(project);
    rules.push(predicate);
    rules.sort_by_key(|r| r["id"].as_str().unwrap().to_owned());
    repin(&mut v);
    let s = source(&v);
    let view = s
        .view("decl/transactions/counter.advance", "knowledge")
        .unwrap();
    assert_eq!(view["data"]["complete"], true);
    let ids: Vec<_> = view["data"]["mandatory_rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        vec!["rule.global", "rule.predicate", "rule.value-limit"]
    );
    assert_eq!(
        view["data"]["decisions"][0]["reason"],
        v["knowledge"]["decisions"][0]["reason"]
    );
    assert_eq!(view["omitted_fields"], json!([]));
}
#[test]
fn project_view_consumers_terminate_shared_state_cycles_and_effects_are_direct_static() {
    let s = source(&fixture());
    let view = s
        .view("decl/transactions/counter.advance", "consumers")
        .unwrap();
    let nodes = view["data"]["impact"]["affected_nodes"].as_array().unwrap();
    for id in [
        "state/value",
        "decl/commands/counter.advance",
        "decl/projections/counter.public",
    ] {
        assert!(nodes.contains(&json!(id)), "{id}");
    }
    assert!(nodes.len() < 100);
    let effects = s
        .view("decl/transactions/counter.advance", "effects")
        .unwrap();
    let edges = effects["data"]["direct_edges"].as_array().unwrap();
    assert!(
        edges
            .iter()
            .any(|e| e["to"] == "state/value" && e["kind"] == "write")
    );
    assert!(
        edges
            .iter()
            .any(|e| e["to"] == "state/table_closed" && e["kind"] == "read")
    );
    assert_eq!(effects["data"]["runtime_effects_claimed"], false);
    let dispatch = s.view("decl/commands/counter.advance", "effects").unwrap();
    assert_eq!(
        dispatch["data"]["transaction_dispatch"][0]["to"],
        "decl/transactions/counter.advance"
    );
}
#[test]
fn project_view_budget_refuses_large_complete_consumers_and_mandatory_knowledge() {
    let mut v = fixture();
    for i in 0..2000 {
        let name = format!("Extra{i:04}{}", "x".repeat(74));
        v["modules"]["types"]["body"]["types"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":name,"kind":"bounded_u64","min":0,"max":100}));
        v["manifest"]["link_order"]["types"]
            .as_array_mut()
            .unwrap()
            .push(json!(name));
    }
    repin(&mut v);
    let s = source(&v);
    assert!(s.view("decl/transactions/counter.advance", "body").is_ok());
    assert_eq!(
        s.view("policy/program", "consumers").unwrap_err().code,
        "PV_RESOURCE_LIMIT"
    );
    let mut v = fixture();
    for i in 0..150 {
        v["knowledge"]["decisions"].as_array_mut().unwrap().push(json!({"id":format!("decision.extra{i:03}"),"reason":"x".repeat(2000),"replaces":null,"scope":{"kind":"project"},"source_task":"view-budget","status":"accepted"}));
    }
    v["knowledge"]["decisions"]
        .as_array_mut()
        .unwrap()
        .sort_by_key(|r| r["id"].as_str().unwrap().to_owned());
    repin(&mut v);
    let err = source(&v)
        .view("decl/transactions/counter.advance", "knowledge")
        .unwrap_err();
    assert_eq!(err.code, "PV_KNOWLEDGE");
    assert_eq!(err.cause_code, Some("PK_CONTEXT_RESOURCE_LIMIT".into()));
}
#[test]
fn project_view_request_refuses_wrong_root_project_pin_noncanonical_or_unknown_inputs() {
    let v = fixture();
    let s = source(&v);
    let request = json!({"domain":"clickstack.project-view-request","schema_version":1,"project_id":"counter","project_root":s.root(),"source":v,"node_id":"decl/transactions/counter.advance","view_kind":"body"});
    let run = |value: &Value| {
        let bytes = canonical(value);
        inspect_project_view_test(&bytes, &crate::hex_sha256(&bytes))
    };
    assert_eq!(
        run(&request).unwrap(),
        s.view("decl/transactions/counter.advance", "body").unwrap()
    );
    let mut changed = request.clone();
    changed["project_root"] = json!("0".repeat(64));
    assert_eq!(run(&changed).unwrap_err().code, "PV_STALE_SOURCE");
    let mut changed = request.clone();
    changed["node_id"] = json!("decl/transactions/missing");
    assert_eq!(run(&changed).unwrap_err().code, "PV_UNKNOWN_TARGET");
    let mut changed = request.clone();
    changed["view_kind"] = json!("execute");
    assert_eq!(run(&changed).unwrap_err().code, "PV_UNKNOWN_VIEW");
    let mut changed = request.clone();
    changed["project_id"] = json!("other");
    assert!(run(&changed).is_err());
    let bytes = canonical(&request);
    assert_eq!(
        inspect_project_view_test(&bytes, &"0".repeat(64))
            .unwrap_err()
            .code,
        "PV_REQUEST_PIN"
    );
    let spaced = [bytes, b" ".to_vec()].concat();
    assert_eq!(
        inspect_project_view_test(&spaced, &crate::hex_sha256(&spaced))
            .unwrap_err()
            .code,
        "PV_WIRE_INVALID"
    );
    let mut deep = request.clone();
    let mut input = json!(0);
    for _ in 0..70 {
        input = json!({"nested":input});
    }
    deep["source"]["modules"]["entry"]["body"]["extra"] = input;
    assert!(run(&deep).is_err());
}

#[test]
fn project_view_events_deadlines_and_source_looking_literals_keep_graph_semantics() {
    let mut v = fixture();
    v["modules"]["operation.000"]["body"]["deadlines"] =
        json!([{"id":"counter.timeout","payload":"Empty","event_type":"counter.timer"}]);
    v["modules"]["operation.000"]["body"]["transactions"].as_array_mut().unwrap().push(json!({"id":"counter.timer","input":"Empty","trigger":{"deadline":"counter.timeout"},"effects":["STATE_READ","STATE_WRITE"],"steps":[{"kind":"set","target":"state.finished","value":{"kind":"const","type":"Bool","value":false}}]}));
    v["modules"]["shared"]["body"]["events"] =
        json!([{"id":"counter.signal","payload":"Empty","visibility":"PUBLIC"}]);
    v["modules"]["operation.000"]["body"]["transactions"][0]["effects"] = json!([
        "STATE_READ",
        "STATE_WRITE",
        "EVENT_EMIT",
        "DEADLINE_SCHEDULE",
        "DEADLINE_CANCEL"
    ]);
    v["modules"]["operation.000"]["body"]["transactions"][0]["steps"].as_array_mut().unwrap().extend([
        json!({"kind":"emit","event_type":"counter.signal","payload":{}}),
        json!({"kind":"schedule_deadline","deadline_id":"counter.timeout","transaction":"counter.timer","due_at_ms":{"kind":"const","type":"Count","value":1},"event_id":{"kind":"const","type":"EventId","value":"tick"},"input":{}}),
        json!({"kind":"cancel_deadline","deadline_id":"counter.timeout"})]);
    for (section, id) in [
        ("deadlines", "counter.timeout"),
        ("transactions", "counter.timer"),
        ("events", "counter.signal"),
    ] {
        v["manifest"]["link_order"][section]
            .as_array_mut()
            .unwrap()
            .push(json!(id));
    }
    v["modules"]["types"]["body"]["types"]
        .as_array_mut()
        .unwrap()
        .push(
            json!({"id":"LiteralPayload","kind":"record","fields":{"kind":"Text","type":"Text"}}),
        );
    v["manifest"]["link_order"]["types"]
        .as_array_mut()
        .unwrap()
        .push(json!("LiteralPayload"));
    v["modules"]["view"]["body"]["projections"][0]["fields"]["literal"] = json!({"kind":"const","type":"LiteralPayload","value":{"kind":"bool_to_u64","type":"NotAType"}});
    repin(&mut v);
    let s = source(&v);
    let effects = s
        .view("decl/transactions/counter.advance", "effects")
        .unwrap();
    let edges = effects["data"]["direct_edges"].as_array().unwrap();
    assert!(
        edges
            .iter()
            .any(|e| e["to"] == "decl/events/counter.signal" && e["kind"] == "emit")
    );
    assert!(
        edges
            .iter()
            .any(|e| e["to"] == "decl/deadlines/counter.timeout" && e["kind"] == "deadline")
    );
    let deadline = s.view("decl/deadlines/counter.timeout", "effects").unwrap();
    assert_eq!(
        deadline["data"]["transaction_dispatch"][0]["to"],
        "decl/transactions/counter.timer"
    );
    let consumers = s.view("decl/events/counter.signal", "consumers").unwrap();
    assert!(
        consumers["data"]["impact"]["affected_nodes"]
            .as_array()
            .unwrap()
            .contains(&json!("decl/transactions/counter.advance"))
    );
    let literal = s
        .view("decl/projections/counter.public", "effects")
        .unwrap();
    assert!(
        literal["data"]["direct_edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["to"] == "decl/types/LiteralPayload")
    );
}
