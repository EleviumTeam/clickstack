use super::*;
use crate::language::{CommandInput, Session, VerifiedProgram};
use serde_json::json;
fn fixture() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../../docs/v2/state-evolution.fixture.json"
    ))
    .unwrap()
}
fn source(v: &Value) -> ProjectSource {
    ProjectSource::parse(&canonical(v), "counter").unwrap()
}
fn repin(v: &mut Value) {
    v["manifest"]["knowledge"]["sha256"] = json!(crate::hex_sha256(&canonical(&v["knowledge"])));
    let m = v["modules"].clone();
    for row in v["manifest"]["modules"].as_array_mut().unwrap() {
        row["sha256"] = json!(crate::hex_sha256(
            &[canonical(&m[row["name"].as_str().unwrap()]), b"\n".to_vec()].concat()
        ));
    }
}
fn plan(a: &ProjectSource, b: &ProjectSource, op: Value) -> Value {
    let r = analyze_project_evolution(a, b).unwrap();
    json!({"domain":"clickstack.logical-state-evolution-plan","schema_version":1,"project_id":a.project_id(),"base_project_root":a.root(),"candidate_project_root":b.root(),"base_state_schema_sha256":r["base_state_schema_sha256"],"candidate_state_schema_sha256":r["candidate_state_schema_sha256"],"interface_delta_sha256":r["interface_delta_sha256"],"operation":op})
}
fn id(v: &Value, key: &str) {
    let mut b = v.clone();
    let h = b.as_object_mut().unwrap().remove(key).unwrap();
    assert_eq!(h, json!(crate::hex_sha256(&canonical(&b))));
}
#[test]
fn evolution_actual_state_from_command_matches_independent_reference_and_preserves_every_old_value()
{
    let f = fixture();
    let base = source(&f["base"]);
    let mut session = Session::start(
        VerifiedProgram::parse(&base.module_bundle().program_bytes()).unwrap(),
        "actual-old-state",
        None,
    )
    .unwrap();
    session
        .apply_command(CommandInput {
            command_id: "counter.advance".into(),
            event_id: "old-command".into(),
            expected_state_version: 0,
            input: json!({}),
        })
        .unwrap();
    let old = snapshot_project_state(&base, &canonical(session.state())).unwrap();
    assert_eq!(old, f["old_snapshot"]);
    id(&old, "snapshot_id");
    for (name, pk, sk) in [
        ("same_interface", "same_plan", "same_snapshot"),
        ("add_field", "add_plan", "add_snapshot"),
    ] {
        let candidate = source(&f[name]);
        let analysis = analyze_project_evolution(&base, &candidate).unwrap();
        id(&analysis, "analysis_id");
        assert_eq!(
            analysis["interface_delta_sha256"],
            f[pk]["interface_delta_sha256"]
        );
        if name == "add_field" {
            assert_eq!(analysis["interface_delta"], f["add_interface_delta"]);
        }
        let prepared =
            ProjectEvolution::prepare(base.clone(), candidate, &canonical(&f[pk])).unwrap();
        let r = prepared.migrate_state(&canonical(&old)).unwrap();
        id(&r, "migration_id");
        assert_eq!(r["snapshot"], f[sk]);
        assert_eq!(
            r["rule_checks"],
            json!([{"rule_id":"rule.value-limit","before_holds":true,"after_holds":true}])
        );
        assert_eq!(r["source_applied"], false);
        assert_eq!(r["runtime_checkpoint_restored"], false);
        for n in 0..=4 {
            let mut state = old["state"].clone();
            state["value"] = json!(n);
            let old = snapshot_project_state(&base, &canonical(&state)).unwrap();
            let r = prepared.migrate_state(&canonical(&old)).unwrap();
            for (k, v) in state.as_object().unwrap() {
                assert_eq!(r["snapshot"]["state"][k], *v);
            }
        }
    }
    assert_eq!(session.state(), &old["state"]);
}
#[test]
fn evolution_rejects_bad_old_state_rules_snapshots_plans_and_partial_wire() {
    let f = fixture();
    let base = source(&f["base"]);
    let candidate = source(&f["add_field"]);
    let p = ProjectEvolution::prepare(base.clone(), candidate.clone(), &canonical(&f["add_plan"]))
        .unwrap();
    for mutate in [
        |v: &mut Value| v["state"]["value"] = json!(5),
        |v: &mut Value| v["state"]["value"] = json!(true),
        |v: &mut Value| {
            v["state"].as_object_mut().unwrap().remove("epoch");
        },
        |v: &mut Value| v["state"]["extra"] = json!(0),
        |v: &mut Value| v["project_root"] = json!(candidate_placeholder()),
        |v: &mut Value| v["project_id"] = json!("other"),
        |v: &mut Value| v["state_schema_sha256"] = json!("0".repeat(64)),
        |v: &mut Value| v["extra"] = json!(true),
    ] {
        let mut old = f["old_snapshot"].clone();
        mutate(&mut old);
        let mut body = old.clone();
        body.as_object_mut().unwrap().remove("snapshot_id");
        old["snapshot_id"] = json!(crate::hex_sha256(&canonical(&body)));
        assert!(p.migrate_state(&canonical(&old)).is_err());
    }
    let mut old = f["old_snapshot"].clone();
    old["snapshot_id"] = json!("0".repeat(64));
    assert!(p.migrate_state(&canonical(&old)).is_err());
    let raw = canonical(&f["old_snapshot"]);
    for cut in [1, raw.len() / 2, raw.len() - 1] {
        assert!(p.migrate_state(&raw[..cut]).is_err());
    }
    for mutate in [
        |v: &mut Value| v["base_project_root"] = json!("0".repeat(64)),
        |v: &mut Value| v["candidate_state_schema_sha256"] = json!("0".repeat(64)),
        |v: &mut Value| v["interface_delta_sha256"] = json!("0".repeat(64)),
        |v: &mut Value| v["operation"]["kind"] = json!("script"),
        |v: &mut Value| v["operation"]["default"] = json!(1),
        |v: &mut Value| v["operation"]["visibility"] = json!("PUBLIC"),
        |v: &mut Value| v["operation"]["field"] = json!("value"),
        |v: &mut Value| v["operation"]["field"] = json!("bad.field"),
        |v: &mut Value| v["extra"] = json!(0),
    ] {
        let mut plan = f["add_plan"].clone();
        mutate(&mut plan);
        assert!(
            ProjectEvolution::prepare(base.clone(), candidate.clone(), &canonical(&plan)).is_err()
        );
    }
    let mut state = f["old_snapshot"]["state"].clone();
    state["value"] = json!(5);
    assert!(snapshot_project_state(&base, &canonical(&state)).is_err());
}
fn candidate_placeholder() -> String {
    "f".repeat(64)
}
#[test]
fn evolution_refuses_unrelated_changes_narrowing_knowledge_and_shared_type_escape() {
    let f = fixture();
    let base = source(&f["base"]);
    for mutate in [
        |v: &mut Value| {
            v["modules"]["operation.000"]["body"]["transactions"][0]["steps"][1]["by"]["value"] =
                json!(2)
        },
        |v: &mut Value| v["modules"]["types"]["body"]["types"][1]["max"] = json!(99),
        |v: &mut Value| {
            v["modules"]["entry"]["body"]["privacy"]["fields"]["state.paused"] = json!("PUBLIC")
        },
        |v: &mut Value| v["knowledge"]["decisions"][0]["reason"] = json!("changed reason"),
    ] {
        let mut c = f["add_field"].clone();
        mutate(&mut c);
        repin(&mut c);
        let candidate = source(&c);
        let plan = plan(&base, &candidate, f["add_plan"]["operation"].clone());
        assert!(ProjectEvolution::prepare(base.clone(), candidate, &canonical(&plan)).is_err());
    }
    let mut a = f["base"].clone();
    let mut b = f["add_field"].clone();
    for v in [&mut a, &mut b] {
        v["modules"]["types"]["body"]["types"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"StateEnvelope","kind":"record","fields":{"state":"State"}}));
        v["manifest"]["link_order"]["types"]
            .as_array_mut()
            .unwrap()
            .push(json!("StateEnvelope"));
        repin(v);
    }
    let a = source(&a);
    let b = source(&b);
    let shared_plan = plan(&a, &b, f["add_plan"]["operation"].clone());
    assert!(
        ProjectEvolution::prepare(a, b, &canonical(&shared_plan))
            .unwrap_err()
            .detail
            .contains("shared state record")
    );
    let candidate = source(&f["add_field"]);
    let same = plan(&base, &candidate, json!({"kind":"same_declared_interface"}));
    assert!(ProjectEvolution::prepare(base, candidate, &canonical(&same)).is_err());
}
#[test]
fn evolution_scalar_uint_default_and_schema_bounds_are_checked() {
    let f = fixture();
    let base = source(&f["base"]);
    let mut c = f["add_field"].clone();
    c["modules"]["state"]["body"]["state"]["fields"]["paused"] = json!("Count");
    c["modules"]["state"]["body"]["state"]["initial"]["paused"] = json!(7);
    c["modules"]["types"]["body"]["types"][6]["fields"]["paused"] = json!("Count");
    repin(&mut c);
    let candidate = source(&c);
    let op = json!({"kind":"add_private_scalar_field","field":"paused","type":"Count","default":7,"visibility":"PRIVATE"});
    let p = plan(&base, &candidate, op);
    let stage = ProjectEvolution::prepare(base.clone(), candidate, &canonical(&p)).unwrap();
    assert_eq!(
        stage.migrate_state(&canonical(&f["old_snapshot"])).unwrap()["snapshot"]["state"]["paused"],
        7
    );
    let mut narrowed = f["same_interface"].clone();
    narrowed["modules"]["types"]["body"]["types"][1]["max"] = json!(99);
    repin(&mut narrowed);
    let narrowed = source(&narrowed);
    let p = plan(&base, &narrowed, json!({"kind":"same_declared_interface"}));
    assert_ne!(
        p["base_state_schema_sha256"],
        p["candidate_state_schema_sha256"]
    );
    assert!(ProjectEvolution::prepare(base, narrowed, &canonical(&p)).is_err());
}
#[test]
fn evolution_transport_pin_closed_wire_and_budgets_are_read_only() {
    let f = fixture();
    let a = source(&f["base"]);
    let b = source(&f["add_field"]);
    let req = json!({"domain":"clickstack.state-migrate-request","schema_version":1,"project_id":"counter","base_project_root":a.root(),"candidate_project_root":b.root(),"base_source":f["base"],"candidate_source":f["add_field"],"plan":f["add_plan"],"snapshot":f["old_snapshot"]});
    let run = |v: &Value| {
        let bytes = canonical(v);
        run_project_evolution_test("state-migrate", &bytes, &crate::hex_sha256(&bytes))
    };
    assert!(run(&req).is_ok());
    let raw = canonical(&req);
    assert!(run_project_evolution_test("state-migrate", &raw, &"0".repeat(64)).is_err());
    let mut r = req.clone();
    r["base_project_root"] = json!(b.root());
    assert!(run(&r).is_err());
    let mut r = req.clone();
    r["store"] = json!("no-effect");
    assert!(run(&r).is_err());
    assert!(ProjectEvolution::prepare(a.clone(), b, &vec![b' '; 16385]).is_err());
    assert!(snapshot_project_state(&a, &vec![b' '; 1048577]).is_err());
    assert!(run_project_evolution_test("commit", &raw, &crate::hex_sha256(&raw)).is_err());
}

#[test]
fn evolution_resolves_nonlocal_type_provider_and_adds_only_required_imports() {
    let f = fixture();
    let mut a = f["base"].clone();
    let mut b = f["add_field"].clone();
    for v in [&mut a, &mut b] {
        v["modules"]["flags"] = json!({"domain":"clickstack.source-module","schema_version":1,"name":"flags","imports":[],"body":{"types":[{"id":"Flag","kind":"bool"}]}});
        v["manifest"]["modules"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name":"flags","path":"modules/flags.module.json","sha256":""}));
        v["manifest"]["modules"]
            .as_array_mut()
            .unwrap()
            .sort_by_key(|r| r["name"].as_str().unwrap().to_owned());
        v["manifest"]["link_order"]["types"]
            .as_array_mut()
            .unwrap()
            .push(json!("Flag"));
        let imports = v["modules"]["entry"]["imports"].as_array_mut().unwrap();
        imports.push(json!("flags"));
        imports.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
    }
    b["modules"]["state"]["body"]["state"]["fields"]["paused"] = json!("Flag");
    b["modules"]["types"]["body"]["types"][6]["fields"]["paused"] = json!("Flag");
    b["modules"]["state"]["imports"] = json!(["flags", "types"]);
    b["modules"]["types"]["imports"] = json!(["flags"]);
    repin(&mut a);
    repin(&mut b);
    let a = source(&a);
    let b = source(&b);
    let p = plan(
        &a,
        &b,
        json!({"kind":"add_private_scalar_field","field":"paused","type":"Flag","default":false,"visibility":"PRIVATE"}),
    );
    let old = snapshot_project_state(&a, &canonical(&f["old_snapshot"]["state"])).unwrap();
    let prepared = ProjectEvolution::prepare(a, b, &canonical(&p)).unwrap();
    assert_eq!(
        prepared.migrate_state(&canonical(&old)).unwrap()["snapshot"]["state"]["paused"],
        false
    );
}

#[test]
fn evolution_complete_interface_delta_overflow_is_an_error_not_partial_success() {
    let f = fixture();
    let a = source(&f["base"]);
    let mut b = f["base"].clone();
    for i in 0..1800 {
        let name = format!("Extra{i:04}{}", "x".repeat(74));
        b["modules"]["types"]["body"]["types"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":name,"kind":"bool"}));
        b["manifest"]["link_order"]["types"]
            .as_array_mut()
            .unwrap()
            .push(json!(name));
    }
    repin(&mut b);
    let b = source(&b);
    assert_eq!(
        analyze_project_evolution(&a, &b).unwrap_err().code,
        "PE_RESOURCE_LIMIT"
    );
}

#[test]
fn evolution_state_schema_uses_raw_type_order_matching_independent_python_reference() {
    let f = fixture();
    let mut v = f["base"].clone();
    for (name, field, initial) in [("X/Z", "slash", false), ("X0", "zero", true)] {
        v["modules"]["types"]["body"]["types"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":name,"kind":"bool"}));
        v["manifest"]["link_order"]["types"]
            .as_array_mut()
            .unwrap()
            .push(json!(name));
        v["modules"]["types"]["body"]["types"][6]["fields"][field] = json!(name);
        v["modules"]["state"]["body"]["state"]["fields"][field] = json!(name);
        v["modules"]["state"]["body"]["state"]["initial"][field] = json!(initial);
        v["modules"]["entry"]["body"]["privacy"]["fields"][format!("state.{field}")] =
            json!("PRIVATE");
    }
    repin(&mut v);
    let s = source(&v);
    let snapshot = snapshot_project_state(
        &s,
        &canonical(&v["modules"]["state"]["body"]["state"]["initial"]),
    )
    .unwrap();
    // Computed by the separately pinned state-evolution-contract.py descriptor,
    // whose raw order is Bool, Count, State, X/Z, X0 (not escaped node ID order).
    assert_eq!(
        snapshot["state_schema_sha256"],
        "c224d92d005e644b428e3baee9985a05150b7b63c184781b63eb07813a0343bb"
    );
}

#[test]
#[ignore = "finite Native/Wasm continuations; explicit CLICKSTACK_REAL_TOOLCHAIN"]
fn evolution_real_native_wasm_continuations_from_migrated_state() {
    use crate::module_authoring::{Toolchain, VerifierProfile, execute_checked_program};
    let config: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CLICKSTACK_REAL_TOOLCHAIN").unwrap()).unwrap(),
    )
    .unwrap();
    let tools: Toolchain = serde_json::from_value(config["toolchain"].clone()).unwrap();
    let f = fixture();
    let base = source(&f["base"]);
    for (name, pk, expected) in [
        ("same_interface", "same_plan", 3),
        ("add_field", "add_plan", 2),
    ] {
        let candidate = source(&f[name]);
        let stage =
            ProjectEvolution::prepare(base.clone(), candidate.clone(), &canonical(&f[pk])).unwrap();
        let migrated = stage.migrate_state(&canonical(&f["old_snapshot"])).unwrap();
        // A test copy initialized with the checked logical values. This is not
        // restoration of a runtime session, project acceptance or a new root.
        let mut program = candidate.module_bundle().audit()["program"].clone();
        program["state"]["initial"] = migrated["snapshot"]["state"].clone();
        let checked = VerifiedProgram::parse(&canonical(&program)).unwrap();
        let profile:VerifierProfile=serde_json::from_value(json!({"id":"finite-state-continuation","scenarios":[{"id":"advance","operations":[{"kind":"command","command_id":"counter.advance","event_id":"continued","expected_state_version":0,"input":{}}],"expected":{"ok":true,"projection":{"value":expected,"finished":false,"epoch":0,"table_closed":false}}}]})).unwrap();
        execute_checked_program(&checked, &profile, &tools, None).unwrap();
    }
}
