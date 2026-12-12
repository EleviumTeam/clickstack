use super::*;
use std::{fs, path::Path};

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn source() -> ModuleBundle {
    let dir = root().join("fixtures/clickstack-modules/v1/counter-v2");
    let manifest: Value =
        serde_json::from_slice(&fs::read(dir.join("modules.project.json")).unwrap()).unwrap();
    let mut modules = serde_json::Map::new();
    for row in manifest["modules"].as_array().unwrap() {
        modules.insert(
            row["name"].as_str().unwrap().into(),
            serde_json::from_slice::<Value>(
                &fs::read(dir.join(row["path"].as_str().unwrap())).unwrap(),
            )
            .unwrap(),
        );
    }
    ModuleBundle::from_source(manifest, Value::Object(modules)).unwrap()
}
fn fixture() -> Value {
    serde_json::from_slice(
        &fs::read(root().join("docs/v2/knowledge-contract.fixture.json")).unwrap(),
    )
    .unwrap()
}
fn parse(value: &Value, source: &ModuleBundle) -> Result<ProjectKnowledge> {
    ProjectKnowledge::parse(&canonical(value), "counter", source)
}
fn targets() -> Vec<String> {
    vec!["decl/transactions/counter.advance".into()]
}
fn changed_source(mut value: Value, mutate: impl FnOnce(&mut Value)) -> ModuleBundle {
    mutate(&mut value);
    let modules = value["modules"].clone();
    for pin in value["manifest"]["modules"].as_array_mut().unwrap() {
        let bytes = [
            canonical(&modules[pin["name"].as_str().unwrap()]),
            b"\n".to_vec(),
        ]
        .concat();
        pin["sha256"] = json!(crate::hex_sha256(&bytes));
    }
    ModuleBundle::from_source(value["manifest"].clone(), value["modules"].clone()).unwrap()
}

#[test]
fn project_knowledge_has_canonical_project_revision_without_serialized_authority() {
    let source = source();
    let raw = canonical(&fixture());
    let knowledge = ProjectKnowledge::parse(&raw, "counter", &source).unwrap();
    assert_eq!(knowledge.revision(), crate::hex_sha256(&raw));
    assert_eq!(knowledge.audit(), fixture());
    let context = knowledge.context(&source, &targets()).unwrap();
    assert_eq!(context["mandatory_rules"][0]["id"], "rule.value-limit");
    assert_eq!(context["decisions"][0]["id"], "decision.value-limit");
    assert_eq!(context["proof_level"], "KNOWLEDGE_CONTEXT_NOT_VERIFICATION");
    assert_eq!(context["parent_transition"], "NOT_ESTABLISHED_BY_CONTEXT");
    assert_eq!(
        ProjectKnowledge::parse(&raw, "other", &source)
            .unwrap_err()
            .code,
        "PK_PROJECT_MISMATCH"
    );
    assert_eq!(
        ProjectKnowledge::parse(&[raw.clone(), b"\n".to_vec()].concat(), "counter", &source)
            .unwrap_err()
            .code,
        "PK_NONCANONICAL"
    );
    assert!(ProjectKnowledge::parse(b"{\"domain\":1,\"domain\":2}", "counter", &source).is_err());
    assert_eq!(
        ProjectKnowledge::parse(&vec![b' '; MAX_BYTES + 1], "counter", &source)
            .unwrap_err()
            .code,
        "PK_RESOURCE_LIMIT"
    );
}

#[test]
fn project_knowledge_closes_shapes_and_nullable_fields() {
    let source = source();
    for mutate in [
        |v: &mut Value| {
            v["rules"][0]["model_approved"] = json!(true);
        },
        |v: &mut Value| {
            v["rules"][0].as_object_mut().unwrap().remove("replaces");
        },
        |v: &mut Value| {
            v["rules"][0]["predicate"]["left"]["kind"] = json!("before");
        },
        |v: &mut Value| {
            v["parent"] = json!("main");
        },
        |v: &mut Value| {
            v["schema_version"] = json!(2);
        },
    ] {
        let mut value = fixture();
        mutate(&mut value);
        assert!(parse(&value, &source).is_err());
    }
}

#[test]
fn project_knowledge_checks_predicate_types_fields_and_accepted_provenance() {
    let source = source();
    let cases: [(fn(&mut Value), &str); 7] = [
        (
            |v: &mut Value| {
                v["rules"][0]["predicate"]["left"]["field"] = json!("missing");
            },
            "PK_UNKNOWN_FIELD",
        ),
        (
            |v: &mut Value| {
                v["rules"][0]["predicate"]["right"] = json!({"kind":"bool","value":true});
            },
            "PK_TYPE_MISMATCH",
        ),
        (
            |v: &mut Value| {
                v["rules"][0]["predicate"] =
                    json!({"kind":"is_true","value":{"kind":"state","field":"value"}});
            },
            "PK_TYPE_MISMATCH",
        ),
        (
            |v: &mut Value| {
                v["rules"][0]["predicate"]["right"]["value"] = json!(9_007_199_254_740_992u64);
            },
            "PK_WIRE_INVALID",
        ),
        (
            |v: &mut Value| {
                v["rules"][0]["decision_ids"] = json!(["decision.missing"]);
            },
            "PK_MISSING_DECISION",
        ),
        (
            |v: &mut Value| {
                v["decisions"][0]["status"] = json!("proposed");
            },
            "PK_DECISION_NOT_ACCEPTED",
        ),
        (
            |v: &mut Value| {
                v["rules"][0]["scope"]["nodes"] = json!(["state/missing"]);
            },
            "PK_UNKNOWN_SCOPE",
        ),
    ];
    for (mutate, code) in cases {
        let mut value = fixture();
        mutate(&mut value);
        assert_eq!(parse(&value, &source).unwrap_err().code, code);
    }
    let mut bool_rule = fixture();
    bool_rule["rules"][0]["predicate"] = json!({"kind":"not","value":{"kind":"is_true","value":{"kind":"state","field":"finished"}}});
    assert!(parse(&bool_rule, &source).is_ok());
    let mut hidden_bad_branch = fixture();
    hidden_bad_branch["rules"][0]["predicate"] = json!({"kind":"any","values":[
        {"kind":"bool","value":true},
        {"kind":"is_true","value":{"kind":"state","field":"missing"}}
    ]});
    assert_eq!(
        parse(&hidden_bad_branch, &source).unwrap_err().code,
        "PK_UNKNOWN_FIELD"
    );
}

#[test]
fn project_knowledge_rejects_unsupported_aggregate_state_terms() {
    let source = changed_source(source().audit(), |v| {
        v["modules"]["state"]["body"]["state"]["fields"]["payload"] = json!("Empty");
        v["modules"]["state"]["body"]["state"]["initial"]["payload"] = json!({});
        v["modules"]["types"]["body"]["types"][6]["fields"]["payload"] = json!("Empty");
        v["modules"]["entry"]["body"]["privacy"]["fields"]["state.payload"] = json!("PRIVATE");
    });
    let mut value = fixture();
    value["rules"][0]["predicate"]["left"]["field"] = json!("payload");
    assert_eq!(
        parse(&value, &source).unwrap_err().code,
        "PK_UNSUPPORTED_TYPE"
    );
}

#[test]
fn project_knowledge_refuses_duplicate_unordered_and_oversized_inputs() {
    let source = source();
    let mut duplicate = fixture();
    let row = duplicate["rules"][0].clone();
    duplicate["rules"].as_array_mut().unwrap().push(row);
    assert_eq!(
        parse(&duplicate, &source).unwrap_err().code,
        "PK_ORDER_OR_DUPLICATE"
    );
    let mut scope = fixture();
    scope["rules"][0]["scope"]["nodes"] = json!(["state/value", "state/finished"]);
    assert_eq!(
        parse(&scope, &source).unwrap_err().code,
        "PK_ORDER_OR_DUPLICATE"
    );
    let mut depth = fixture();
    let mut predicate = json!({"kind":"bool","value":true});
    for _ in 0..17 {
        predicate = json!({"kind":"not","value":predicate});
    }
    depth["rules"][0]["predicate"] = predicate;
    assert_eq!(
        parse(&depth, &source).unwrap_err().code,
        "PK_RESOURCE_LIMIT"
    );
    let mut nodes = fixture();
    let leaf = json!({"kind":"all","values":vec![json!({"kind":"bool","value":true});16]});
    nodes["rules"][0]["predicate"] = json!({"kind":"all","values":vec![leaf;16]});
    assert_eq!(
        parse(&nodes, &source).unwrap_err().code,
        "PK_RESOURCE_LIMIT"
    );
}

#[test]
fn project_knowledge_mandatory_rules_follow_state_interference_without_retrieval() {
    let source = source();
    let mut value = fixture();
    value["rules"][0]["scope"]["nodes"] = json!(["decl/transactions/counter.close"]);
    let knowledge = parse(&value, &source).unwrap();
    let context = knowledge.context(&source, &targets()).unwrap();
    assert_eq!(context["mandatory_rules"].as_array().unwrap().len(), 1);
    assert_eq!(context["complete"], true);
    let mut proposed = value.clone();
    proposed["rules"][0]["status"] = json!("proposed");
    assert!(
        parse(&proposed, &source)
            .unwrap()
            .context(&source, &targets())
            .unwrap()["mandatory_rules"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    value["rules"][0]["scope"] = json!({"kind":"project"});
    value["rules"][0]["predicate"] = json!({"kind":"bool","value":true});
    let graph = ProjectGraph::from_bundle(&source).unwrap();
    let projection = graph.audit()["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"].as_str().unwrap().starts_with("decl/projections/"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        parse(&value, &source)
            .unwrap()
            .context(&source, &[projection])
            .unwrap()["mandatory_rules"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn project_knowledge_rebinds_unchanged_rules_to_a_fresh_source_revision() {
    let source = source();
    let value = fixture();
    let knowledge = parse(&value, &source).unwrap();
    let next = changed_source(source.audit(), |v| {
        v["modules"]["types"]["body"]["types"][1]["max"] = json!(101)
    });
    assert_eq!(
        knowledge.context(&next, &targets()).unwrap_err().code,
        "PK_STALE_SOURCE"
    );
    let rebound = parse(&value, &next).unwrap();
    assert_eq!(knowledge.revision(), rebound.revision());
    assert_ne!(
        knowledge.context(&source, &targets()).unwrap()["graph_id"],
        rebound.context(&next, &targets()).unwrap()["graph_id"]
    );
    assert_eq!(
        knowledge
            .context(&source, &["unknown".into()])
            .unwrap_err()
            .code,
        "PK_TARGET_INVALID"
    );
    let mut changed = value;
    changed["decisions"][0]["reason"] = json!("A different accepted reason.");
    assert_ne!(
        knowledge.revision(),
        parse(&changed, &source).unwrap().revision()
    );
}

#[test]
fn project_knowledge_matches_all_independent_lifecycle_golden_cases() {
    let source = source();
    let cases: Value = serde_json::from_slice(
        &fs::read(root().join("docs/v2/knowledge-lifecycle.cases.json")).unwrap(),
    )
    .unwrap();
    for case in cases.as_array().unwrap() {
        let result = match parse(&case["after"], &source) {
            Err(error) => Err(error),
            Ok(_next) if case["before"].is_null() => Ok(json!({})),
            Ok(next) => {
                parse(&case["before"], &source).and_then(|old| old.validate_successor(&next))
            }
        };
        assert_eq!(
            result.is_ok(),
            case["expected"] == "ACCEPT",
            "{}: {result:?}",
            case["id"]
        );
    }
}

#[test]
fn project_knowledge_never_truncates_mandatory_decision_context() {
    let source = source();
    let mut value = fixture();
    value["rules"] = json!([]);
    value["decisions"] = json!([]);
    for i in 0..70 {
        value["decisions"].as_array_mut().unwrap().push(json!({"id":format!("decision.{i:03}"),"status":"accepted","scope":{"kind":"project"},"source_task":"context-limit","replaces":null,"reason":"x".repeat(4096)}));
    }
    let knowledge = parse(&value, &source).unwrap();
    assert_eq!(
        knowledge.context(&source, &targets()).unwrap_err().code,
        "PK_CONTEXT_RESOURCE_LIMIT"
    );
}
