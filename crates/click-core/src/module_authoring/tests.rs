use super::*;
use std::fs;

pub(crate) fn counter() -> ModuleBundle {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/clickstack-modules/v1/counter-v2");
    let manifest: Value =
        serde_json::from_slice(&fs::read(root.join("modules.project.json")).unwrap()).unwrap();
    let mut modules = serde_json::Map::new();
    for row in manifest["modules"].as_array().unwrap() {
        modules.insert(
            row["name"].as_str().unwrap().to_owned(),
            serde_json::from_slice::<Value>(
                &fs::read(root.join(row["path"].as_str().unwrap())).unwrap(),
            )
            .unwrap(),
        );
    }
    ModuleBundle::from_source(manifest, Value::Object(modules)).unwrap()
}
fn repin(v: &mut Value) {
    let modules = v["modules"].clone();
    for pin in v["manifest"]["modules"].as_array_mut().unwrap() {
        let hash = crate::hex_sha256(&bundle::file_bytes(&modules[pin["name"].as_str().unwrap()]));
        pin["sha256"] = json!(hash);
    }
}
fn inert_session(task: &str) -> ModuleSession {
    // Stage-unit tests need no executable. Actual admission/execution uses public
    // CLI and pinned Native/Wasm artifacts in e2e.test.mjs.
    let pin = ToolPin {
        path: "/not-an-executable".into(),
        sha256: "0".repeat(64),
    };
    ModuleSession {
        source: counter(),
        task_hash: crate::hex_sha256(task.as_bytes()),
        scope: ["operation.000".to_owned()].into(),
        profile: VerifierProfile {
            id: "stage-unit".into(),
            scenarios: vec![],
        },
        toolchain: Toolchain {
            native: pin.clone(),
            node: pin.clone(),
            wasm: pin.clone(),
            wasm_identity: pin.clone(),
            runner: pin.clone(),
            runner_helper: pin,
        },
        session_id: crate::hex_sha256(task.as_bytes()),
    }
}
fn proposal(s: &ModuleSession, i: &ModuleIntent, c: &ModuleContext) -> Value {
    let old = s.source.declarations()[&("transactions".into(), "counter.advance".into())]
        .1
        .clone();
    let mut new = old.clone();
    new["steps"][1]["by"]["value"] = json!(2);
    json!({"base_root":s.source.root(),"context_id":c.id(),"operations":[{"kind":"REPLACE_DECLARATION","section":"transactions","id":"counter.advance","expected_declaration_sha256":sha(&old),"replacement":new}],"unused_intent_id_for_test":i.id()})
}
#[test]
fn bundle_read_rederives_program_and_refuses_corrupt_source() {
    let b = counter();
    assert_eq!(
        ModuleBundle::parse(b.canonical_bytes()).unwrap().root(),
        b.root()
    );
    let mut altered = b.audit();
    altered["program"]["state"]["initial"]["value"] = json!(7);
    assert_eq!(
        ModuleBundle::parse(&canonical(&altered)).unwrap_err().code,
        "MA_BUNDLE_INVALID"
    );
    let mut altered = b.audit();
    altered["modules"]["view"]["body"]["projections"][0]["visibility"] = json!("PRIVATE");
    assert_eq!(
        ModuleBundle::parse(&canonical(&altered)).unwrap_err().code,
        "MA_BUNDLE_INVALID"
    );
    assert!(ModuleBundle::parse(b"{\"domain\":1,\"domain\":2}").is_err());
    let mut bytes = b.canonical_bytes().to_vec();
    bytes.push(b'\n');
    assert_eq!(
        ModuleBundle::parse(&bytes).unwrap_err().code,
        "MA_BUNDLE_INVALID"
    );
}
#[test]
fn resolver_checks_closed_import_and_reference_families() {
    let original = counter().audit();
    for mutate in [
        |v: &mut Value| v["modules"]["operation.000"]["imports"] = json!(["shared", "types"]),
        |v: &mut Value| {
            v["modules"]["operation.000"]["body"]["transactions"][0]["input"] = json!("Missing")
        },
        |v: &mut Value| {
            v["modules"]["operation.000"]["body"]["transactions"][0]["steps"][0]["code"] =
                json!("MISSING_CUSTOM")
        },
        |v: &mut Value| v["modules"]["operation.000"]["body"]["transactions"][0]["steps"][1]["by"] = json!({"kind":"bool_to_u64","type":"Missing","value":{"kind":"const","type":"Bool","value":true}}),
        |v: &mut Value| v["modules"]["types"]["imports"] = json!(["entry"]),
        |v: &mut Value| v["manifest"]["link_order"]["commands"] = json!([]),
        |v: &mut Value| v["modules"]["operation.000"]["body"]["extra"] = json!(true),
        |v: &mut Value| {
            v["modules"]["operation.000"]["body"]["transactions"][0]["steps"][1]["by"] =
                json!({"kind":"const"})
        },
        |v: &mut Value| {
            v["modules"]["view"]["body"]["projections"][0]["fields"]["value"] =
                json!({"kind":"const","type":"Count","value":9_007_199_254_740_992u64})
        },
    ] {
        let mut v = original.clone();
        mutate(&mut v);
        repin(&mut v);
        assert!(bundle::assemble(&v["manifest"], &v["modules"]).is_err());
    }
}
#[test]
fn stages_bind_task_context_plan_and_rollback_without_editing_source() {
    let s = inert_session("one");
    let i = s
        .resolve(br#"{"targets":[{"section":"transactions","id":"counter.advance"}]}"#)
        .unwrap();
    let c = s.context(&i).unwrap();
    assert!(c.value["impact_modules"].as_array().unwrap().len() > 1);
    let language = &c.value["language_contract"];
    assert_eq!(
        language["schema_sha256"],
        crate::language::language_profile(2)
            .unwrap()
            .language_schema_sha256
    );
    assert!(language["schema"]["expression_kinds"]["lte"].is_object());
    assert!(language["schema"]["expression_kinds"].get("ge").is_none());
    assert_eq!(
        language["schema"]["expression_kinds"]["lte"]["required"],
        json!(["kind", "left", "right"])
    );
    assert!(language["semantics"]["atomic_commit"].is_object());
    let mut template = s.proposal_template(&i, &c).unwrap();
    assert_eq!(
        s.resolve(&canonical(&template["intent"])).unwrap().id(),
        i.id()
    );
    assert_eq!(
        s.plan(&i, &c, &canonical(&template["plan"]))
            .unwrap_err()
            .code,
        "MA_NO_OP"
    );
    template["plan"]["operations"][0]["replacement"]["steps"][1]["by"]["value"] = json!(2);
    assert!(s.plan(&i, &c, &canonical(&template["plan"])).is_ok());
    let audit_error = s.resolve(&canonical(&i.audit())).unwrap_err();
    assert_eq!(audit_error.code, "MA_WIRE_INVALID");
    assert_eq!(audit_error.details["expected_keys"], json!(["targets"]));
    assert!(
        audit_error.details["unknown_keys"]
            .as_array()
            .unwrap()
            .contains(&json!("status"))
    );
    let mut v = proposal(&s, &i, &c);
    v.as_object_mut()
        .unwrap()
        .remove("unused_intent_id_for_test");
    let p = s.plan(&i, &c, &canonical(&v)).unwrap();
    let candidate = s.materialize(&i, &c, &p).unwrap();
    assert_ne!(candidate.bundle.root(), s.source.root());
    assert_eq!(
        p.value["rollback"][0]["replacement"]["steps"][1]["by"]["value"],
        1
    );
    let other = inert_session("two");
    assert_eq!(other.context(&i).unwrap_err().code, "MA_INTENT_REQUIRED");
    let mut forged = c;
    forged.value["modules"]["view"] = json!({});
    assert_eq!(
        s.plan(&i, &forged, &canonical(&v)).unwrap_err().code,
        "MA_CONTEXT_INVALID"
    );
    let mut forged = p;
    forged.value["rollback"] = json!([]);
    assert_eq!(
        s.materialize(&i, &forged_context(&s, &i), &forged)
            .unwrap_err()
            .code,
        "MA_PLAN_INVALID"
    );
    assert_eq!(
        s.source.audit()["program"]["transactions"][0]["steps"][1]["by"]["value"],
        1
    );
}
fn forged_context(s: &ModuleSession, i: &ModuleIntent) -> ModuleContext {
    s.context(i).unwrap()
}
#[test]
fn empty_intent_unknown_and_no_op_cannot_become_candidate() {
    let s = inert_session("one");
    let i = s.resolve(br#"{"targets":[]}"#).unwrap();
    assert_eq!(i.value["status"], "UNKNOWN");
    assert_eq!(s.context(&i).unwrap_err().code, "MA_INTENT_REQUIRED");
    let i = s
        .resolve(br#"{"targets":[{"section":"transactions","id":"counter.advance"}]}"#)
        .unwrap();
    let c = s.context(&i).unwrap();
    let mut v = proposal(&s, &i, &c);
    v.as_object_mut()
        .unwrap()
        .remove("unused_intent_id_for_test");
    v["operations"][0]["replacement"] = s.source.declarations()
        [&("transactions".into(), "counter.advance".into())]
        .1
        .clone();
    assert_eq!(s.plan(&i, &c, &canonical(&v)).unwrap_err().code, "MA_NO_OP");
}
#[test]
fn evidence_changes_identity_and_golden_wire_is_pinned() {
    let vector: Value = serde_json::from_str(include_str!(
        "../../../../docs/module-authoring/mutation-vector.json"
    ))
    .unwrap();
    assert_eq!(sha(&vector["intent"]), vector["mutation_id"]);
    let expected = RootRef::Hash {
        value: "1".repeat(64),
    };
    assert_ne!(
        module_mutation_id(&expected, &"2".repeat(64), &json!({"profile":"a"})),
        module_mutation_id(&expected, &"2".repeat(64), &json!({"profile":"b"}))
    );
}

#[test]
fn pinned_repository_namespace_cannot_be_substituted_after_open() {
    let outer = tempfile::tempdir().unwrap();
    let original = outer.path().join("original");
    let moved = outer.path().join("moved");
    fn layout(p: &Path) {
        fs::create_dir(p).unwrap();
        for name in ["objects", "receipts", "state"] {
            fs::create_dir(p.join(name)).unwrap();
        }
        fs::write(p.join("state/lock"), b"").unwrap();
        fs::write(p.join("state/root"),b"{\"domain\":\"clickstack.root-ref\",\"root\":{\"kind\":\"ABSENT\"},\"schema_version\":1}\n").unwrap();
    }
    layout(&original);
    let pinned = ModuleRepository::open_test(&original).unwrap();
    fs::rename(&original, &moved).unwrap();
    layout(&original);
    let bundle = counter();
    initialize_test_repository(&bundle, &pinned).unwrap();
    assert_eq!(pinned.read().unwrap().root(), bundle.root());
    assert_eq!(
        ModuleRepository::open_test(&original)
            .unwrap()
            .read()
            .unwrap_err()
            .code,
        "MA_ROOT_ABSENT"
    );
    assert_eq!(fs::read_dir(original.join("objects")).unwrap().count(), 0);
}
