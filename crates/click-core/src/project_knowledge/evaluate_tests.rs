use super::*;

fn source() -> ModuleBundle {
    let value: Value = serde_json::from_slice(include_bytes!(
        "../../../../docs/v2/project-source.fixture.json"
    ))
    .unwrap();
    let mut manifest = value["manifest"].clone();
    manifest.as_object_mut().unwrap().remove("project_id");
    manifest.as_object_mut().unwrap().remove("knowledge");
    manifest["schema_version"] = json!(1);
    ModuleBundle::from_source(manifest, value["modules"].clone()).unwrap()
}
fn knowledge() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../../docs/v2/knowledge-contract.fixture.json"
    ))
    .unwrap()
}
fn targets() -> Vec<String> {
    vec!["decl/transactions/counter.advance".into()]
}
fn initial(source: &ModuleBundle) -> Value {
    source.audit()["program"]["state"]["initial"].clone()
}
fn parse(value: &Value, source: &ModuleBundle) -> Result<ProjectKnowledge> {
    ProjectKnowledge::parse(&canonical(value), "counter", source)
}
fn repin(mut value: Value) -> ModuleBundle {
    let modules = value["modules"].clone();
    for row in value["manifest"]["modules"].as_array_mut().unwrap() {
        row["sha256"] = json!(crate::hex_sha256(
            &[
                canonical(&modules[row["name"].as_str().unwrap()]),
                b"\n".to_vec()
            ]
            .concat()
        ));
    }
    ModuleBundle::from_source(value["manifest"].clone(), modules).unwrap()
}

#[test]
fn state_rule_evaluation_matches_the_independent_golden_and_all_truth_cases() {
    let source = source();
    let knowledge_value = knowledge();
    let checked = parse(&knowledge_value, &source).unwrap();
    let output = checked
        .evaluate_state(&source, &targets(), &canonical(&initial(&source)))
        .unwrap();
    let expected: Value = serde_json::from_slice(include_bytes!(
        "../../../../docs/v2/state-rule-evaluation.fixture.json"
    ))
    .unwrap();
    assert_eq!(output, expected);
    let cases: Value = serde_json::from_slice(include_bytes!(
        "../../../../docs/v2/state-rule-evaluation.cases.json"
    ))
    .unwrap();
    for case in cases.as_array().unwrap() {
        let mut value = knowledge_value.clone();
        value["rules"][0]["predicate"] = case["predicate"].clone();
        let result = parse(&value, &source)
            .and_then(|k| k.evaluate_state(&source, &targets(), &canonical(&case["state"])));
        if case["expected"] == "ERROR" {
            assert!(result.is_err(), "{}", case["id"]);
        } else {
            let result = result.unwrap();
            assert_eq!(
                result["checks"][0]["holds"], case["expected"],
                "{}",
                case["id"]
            );
            assert_eq!(result["all_hold"], case["expected"]);
        }
    }
}

#[test]
fn state_rule_false_and_empty_results_remain_data_without_execution_authority() {
    let source = source();
    let mut state = initial(&source);
    state["value"] = json!(5);
    let raw = canonical(&state);
    let output = parse(&knowledge(), &source)
        .unwrap()
        .evaluate_state(&source, &targets(), &raw)
        .unwrap();
    assert_eq!(
        output["checks"],
        json!([{"rule_id":"rule.value-limit","holds":false}])
    );
    assert_eq!(output["all_hold"], false);
    assert_eq!(output["complete"], true);
    assert_eq!(output["state_sha256"], crate::hex_sha256(&raw));
    assert_eq!(
        output["proof_level"],
        "TYPED_STATE_RULE_EVALUATION_NOT_EXECUTION"
    );
    assert_eq!(output.as_object().unwrap().len(), 9);
    for status in [None, Some("proposed")] {
        let mut value = knowledge();
        if let Some(status) = status {
            value["rules"][0]["status"] = json!(status);
        } else {
            value["rules"] = json!([]);
        }
        let output = parse(&value, &source)
            .unwrap()
            .evaluate_state(&source, &targets(), &raw)
            .unwrap();
        assert_eq!(output["checks"], json!([]));
        assert_eq!(output["all_hold"], true);
    }
}

fn extended_source() -> ModuleBundle {
    let mut value = source().audit();
    for (field, id, definition, initial) in [
        (
            "aux_count",
            "SecondaryCount",
            json!({"id":"SecondaryCount","kind":"bounded_u64","min":2,"max":7}),
            json!(2),
        ),
        (
            "aux_flag",
            "SecondaryBool",
            json!({"id":"SecondaryBool","kind":"bool"}),
            json!(false),
        ),
    ] {
        let types = value["modules"]["types"]["body"]["types"]
            .as_array_mut()
            .unwrap();
        types.iter_mut().find(|t| t["id"] == "State").unwrap()["fields"][field] = json!(id);
        types.push(definition);
        value["modules"]["state"]["body"]["state"]["fields"][field] = json!(id);
        value["modules"]["state"]["body"]["state"]["initial"][field] = initial;
        value["modules"]["entry"]["body"]["privacy"]["fields"][format!("state.{field}")] =
            json!("PRIVATE");
        value["manifest"]["link_order"]["types"]
            .as_array_mut()
            .unwrap()
            .push(json!(id));
    }
    repin(value)
}
#[test]
fn state_rule_evaluation_compares_primitive_values_across_brands_and_respects_both_bounds() {
    let source = extended_source();
    for predicate in [
        json!({"kind":"eq","left":{"kind":"state","field":"finished"},"right":{"kind":"state","field":"aux_flag"}}),
        json!({"kind":"lt","left":{"kind":"state","field":"value"},"right":{"kind":"state","field":"aux_count"}}),
        json!({"kind":"lte","left":{"kind":"u64","value":2},"right":{"kind":"state","field":"aux_count"}}),
    ] {
        let mut value = knowledge();
        value["rules"][0]["predicate"] = predicate;
        let output = parse(&value, &source)
            .unwrap()
            .evaluate_state(&source, &targets(), &canonical(&initial(&source)))
            .unwrap();
        assert_eq!(output["all_hold"], true);
    }
    let checked = parse(&knowledge(), &source).unwrap();
    for out_of_bounds in [1, 8] {
        let mut state = initial(&source);
        state["aux_count"] = json!(out_of_bounds);
        let e = checked
            .evaluate_state(&source, &targets(), &canonical(&state))
            .unwrap_err();
        assert_eq!(e.code, "PK_STATE_INVALID");
        assert_eq!(e.detail, "language_code=CL_VALUE_OUT_OF_RANGE");
    }
}

#[test]
fn state_rule_evaluation_refuses_noncanonical_duplicate_deep_and_oversized_states() {
    let source = source();
    let checked = parse(&knowledge(), &source).unwrap();
    let mut newline = canonical(&initial(&source));
    newline.push(b'\n');
    for bytes in [
        newline,
        b"{\"x\":1,\"x\":2}".to_vec(),
        b"{\"value\":1.0}".to_vec(),
        vec![255],
        b"".to_vec(),
    ] {
        assert_eq!(
            checked
                .evaluate_state(&source, &targets(), &bytes)
                .unwrap_err()
                .code,
            "PK_STATE_WIRE"
        );
    }
    let deep = format!("{}0{}", "[".repeat(65), "]".repeat(65));
    assert_eq!(
        checked
            .evaluate_state(&source, &targets(), deep.as_bytes())
            .unwrap_err()
            .code,
        "PK_STATE_RESOURCE_LIMIT"
    );
    assert_eq!(
        checked
            .evaluate_state(&source, &targets(), &vec![b' '; 1048577])
            .unwrap_err()
            .code,
        "PK_STATE_RESOURCE_LIMIT"
    );
}

#[test]
fn state_rule_evaluation_retains_same_source_and_complete_mandatory_selection() {
    let source = source();
    let checked = parse(&knowledge(), &source).unwrap();
    let raw = canonical(&initial(&source));
    assert_eq!(
        checked
            .evaluate_state(&source, &["state/missing".into()], &raw)
            .unwrap_err()
            .code,
        "PK_TARGET_INVALID"
    );
    let mut value = source.audit();
    value["modules"]["types"]["body"]["types"][1]["max"] = json!(101);
    let next = repin(value);
    assert_eq!(
        checked
            .evaluate_state(&next, &targets(), &raw)
            .unwrap_err()
            .code,
        "PK_STALE_SOURCE"
    );
    let mut value = knowledge();
    value["rules"][0]["scope"]["nodes"] = json!(["decl/transactions/counter.close"]);
    // Its predicate reads shared value; explicit scope alone cannot hide it.
    let output = parse(&value, &source)
        .unwrap()
        .evaluate_state(&source, &targets(), &raw)
        .unwrap();
    assert_eq!(output["checks"].as_array().unwrap().len(), 1);
}
