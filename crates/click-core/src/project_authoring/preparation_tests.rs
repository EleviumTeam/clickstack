use super::*;
use crate::module_authoring::{DeclarationTarget, ToolPin, Toolchain, VerifierProfile};
use serde_json::json;
use std::{fs, path::Path};
use tempfile::TempDir;

fn source_value() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../../docs/v2/project-source.fixture.json"
    ))
    .unwrap()
}
fn source() -> ProjectSource {
    ProjectSource::parse(&canonical(&source_value()), "counter").unwrap()
}
fn task() -> Value {
    serde_json::from_slice(include_bytes!("../../../../examples/increment-by-two.json")).unwrap()
}
fn profile() -> VerifierProfile {
    serde_json::from_value(task()["profile"].clone()).unwrap()
}
fn targets() -> Vec<DeclarationTarget> {
    serde_json::from_value(task()["targets"].clone()).unwrap()
}
fn tools() -> (TempDir, Toolchain) {
    // Preparation hashes actual files but does not execute them. Execution proof
    // uses the separate explicitly source-built integration profile below.
    let dir = TempDir::new().unwrap();
    let pin = |name: &str, bytes: &[u8]| {
        let path = dir.path().join(name);
        fs::write(&path, bytes).unwrap();
        ToolPin {
            path: path.to_str().unwrap().into(),
            sha256: crate::hex_sha256(bytes),
        }
    };
    let toolchain = Toolchain {
        native: pin("native", b"preparation-only native bytes"),
        node: pin("node", b"preparation-only node bytes"),
        wasm: pin("wasm", b"preparation-only wasm bytes"),
        wasm_identity: pin("identity", b"{}"),
        runner: pin(
            "run-clickstack-language.mjs",
            include_bytes!("../../../../tools/wasm/run-clickstack-language.mjs"),
        ),
        runner_helper: pin(
            "language-build-profile.mjs",
            include_bytes!("../../../../tools/wasm/language-build-profile.mjs"),
        ),
    };
    (dir, toolchain)
}
fn prepare(source: ProjectSource, tools: Toolchain) -> Result<ProjectPreparation> {
    ProjectPreparation::prepare_test(
        source,
        task()["task"].as_str().unwrap(),
        vec!["operation.000".into()],
        profile(),
        tools,
        targets(),
    )
}
fn repin_knowledge(value: &mut Value) {
    value["manifest"]["knowledge"]["sha256"] =
        json!(crate::hex_sha256(&canonical(&value["knowledge"])));
}

#[test]
fn project_preparation_binds_complete_derived_context_and_exact_untrusted_template() {
    let (_dir, tools) = tools();
    let prepared = prepare(source(), tools.clone()).unwrap();
    let context = prepared.context();
    let template = prepared.proposal_template().unwrap();
    assert_eq!(context["domain"], "clickstack.project-context");
    assert_eq!(context["proof_level"], "PREPARATION_NOT_VERIFICATION");
    assert_eq!(prepared.id(), crate::hex_sha256(&canonical(&context)));
    assert_eq!(context["project_root"], prepared.source().root());
    assert_eq!(
        context["knowledge_revision"],
        prepared.source().knowledge().revision()
    );
    assert_eq!(
        context["module_context"]["source_root"],
        context["knowledge_context"]["source_root"]
    );
    assert_eq!(
        context["profile_sha256"],
        context["module_context"]["profile_sha256"]
    );
    assert_eq!(context["knowledge_context"]["complete"], true);
    assert_eq!(
        context["knowledge_context"]["mandatory_rules"][0]["id"],
        "rule.value-limit"
    );
    assert_eq!(
        context["knowledge_context"]["decisions"][0]["id"],
        "decision.value-limit"
    );
    assert_eq!(template["domain"], "clickstack.project-proposal");
    assert_eq!(template["preparation_id"], prepared.id());
    assert_eq!(template["project_root"], context["project_root"]);
    assert_eq!(
        template["knowledge_revision"],
        context["knowledge_revision"]
    );
    assert_eq!(
        template["intent"]["targets"],
        context["module_context"]["targets"]
    );
    assert_eq!(
        template["plan"]["context_id"],
        crate::hex_sha256(&canonical(&context["module_context"]))
    );
    assert_eq!(
        template["plan"]["base_root"],
        context["module_context"]["base_root"]
    );
    let again = prepare(source(), tools).unwrap();
    assert_eq!(again.id(), prepared.id());
    assert_eq!(again.proposal_template().unwrap(), template);
    let mut audit = prepared.context();
    audit["knowledge_context"]["mandatory_rules"] = json!([]);
    assert_ne!(audit, prepared.context()); // A caller can edit a copy, never the checked preparation.
}

#[test]
fn project_preparation_rebinds_every_operator_owned_input() {
    let (_dir, mut tools) = tools();
    let before = prepare(source(), tools.clone()).unwrap();
    let task_value = task();
    let original_task = task_value["task"].as_str().unwrap();
    let changed = ProjectPreparation::prepare_test(
        source(),
        "A different frozen task",
        vec!["operation.000".into()],
        profile(),
        tools.clone(),
        targets(),
    )
    .unwrap();
    assert_ne!(before.id(), changed.id());
    let mut p = profile();
    p.id += "-new";
    let changed = ProjectPreparation::prepare_test(
        source(),
        original_task,
        vec!["operation.000".into()],
        p,
        tools.clone(),
        targets(),
    )
    .unwrap();
    assert_ne!(before.id(), changed.id());
    let changed = ProjectPreparation::prepare_test(
        source(),
        original_task,
        vec!["operation.000".into(), "view".into()],
        profile(),
        tools.clone(),
        targets(),
    )
    .unwrap();
    assert_ne!(before.id(), changed.id());
    let changed = ProjectPreparation::prepare_test(
        source(),
        original_task,
        vec!["operation.000".into()],
        profile(),
        tools.clone(),
        vec![DeclarationTarget {
            section: "commands".into(),
            id: "counter.advance".into(),
        }],
    )
    .unwrap();
    assert_ne!(before.id(), changed.id());
    let mut value = source_value();
    value["knowledge"]["decisions"][0]["reason"] = json!("A changed accepted reason.");
    repin_knowledge(&mut value);
    let changed = prepare(
        ProjectSource::parse(&canonical(&value), "counter").unwrap(),
        tools.clone(),
    )
    .unwrap();
    assert_ne!(before.id(), changed.id());
    assert_eq!(
        before.context()["module_context"],
        changed.context()["module_context"]
    );
    fs::write(&tools.native.path, b"changed native bytes").unwrap();
    let error = prepare(source(), tools.clone()).unwrap_err();
    assert_eq!(error.code, "PA_MODULE_PREPARATION");
    assert_eq!(error.cause_code.as_deref(), Some("MA_TOOLCHAIN_INVALID"));
    tools.native.sha256 = crate::hex_sha256(b"changed native bytes");
    assert_ne!(before.id(), prepare(source(), tools).unwrap().id());
}

#[test]
fn project_preparation_refuses_unknown_duplicate_outside_scope_empty_and_v1_targets() {
    let (_dir, tools) = tools();
    for (targets, scope, expected) in [
        (vec![], vec!["operation.000".into()], "PA_TARGET_INVALID"),
        (
            vec![DeclarationTarget {
                section: "transactions".into(),
                id: "missing".into(),
            }],
            vec!["operation.000".into()],
            "PA_TARGET_INVALID",
        ),
        (
            vec![targets()[0].clone(), targets()[0].clone()],
            vec!["operation.000".into()],
            "PA_MODULE_PREPARATION",
        ),
        (targets(), vec!["view".into()], "PA_MODULE_PREPARATION"),
    ] {
        assert_eq!(
            ProjectPreparation::prepare_test(
                source(),
                "task",
                scope,
                profile(),
                tools.clone(),
                targets
            )
            .unwrap_err()
            .code,
            expected
        );
    }
    let mut value = source_value();
    value["manifest"]["language_version"] = json!(1);
    value["modules"]["entry"]["body"]["language_version"] = json!(1);
    let bytes = [canonical(&value["modules"]["entry"]), b"\n".to_vec()].concat();
    value["manifest"]["modules"][0]["sha256"] = json!(crate::hex_sha256(&bytes));
    let error = prepare(
        ProjectSource::parse(&canonical(&value), "counter").unwrap(),
        tools,
    )
    .unwrap_err();
    assert_eq!(error.cause_code.as_deref(), Some("MA_PROFILE_INVALID"));
}

#[test]
fn project_preparation_never_removes_mandatory_context_to_fit_the_budget() {
    let (_dir, tools) = tools();
    let mut value = source_value();
    value["knowledge"]["rules"] = json!([]);
    value["knowledge"]["decisions"] = json!([]);
    for index in 0..70 {
        value["knowledge"]["decisions"].as_array_mut().unwrap().push(json!({"id":format!("decision.{index:03}"),"status":"accepted","scope":{"kind":"project"},"source_task":"context-limit","replaces":null,"reason":"x".repeat(4096)}));
    }
    repin_knowledge(&mut value);
    let error = prepare(
        ProjectSource::parse(&canonical(&value), "counter").unwrap(),
        tools,
    )
    .unwrap_err();
    assert_eq!(error.code, "PA_KNOWLEDGE_CONTEXT");
    assert_eq!(
        error.cause_code.as_deref(),
        Some("PK_CONTEXT_RESOURCE_LIMIT")
    );
}

#[test]
fn project_preparation_canonicalizes_equivalent_scope_and_target_order() {
    let (_dir, tools) = tools();
    let mut scope = vec!["operation.000".into(), "view".into()];
    let mut selected = targets();
    selected.push(DeclarationTarget {
        section: "commands".into(),
        id: "counter.advance".into(),
    });
    let before = ProjectPreparation::prepare_test(
        source(),
        "task",
        scope.clone(),
        profile(),
        tools.clone(),
        selected.clone(),
    )
    .unwrap();
    scope.reverse();
    selected.reverse();
    let after =
        ProjectPreparation::prepare_test(source(), "task", scope, profile(), tools, selected)
            .unwrap();
    assert_eq!(before.id(), after.id());
    assert_eq!(
        before.proposal_template().unwrap(),
        after.proposal_template().unwrap()
    );
}

#[test]
#[ignore = "explicit source-built admission profile; requires CLICKSTACK_REAL_TOOLCHAIN"]
fn project_preparation_admits_the_actual_source_built_toolchain() {
    let file =
        std::env::var("CLICKSTACK_REAL_TOOLCHAIN").expect("explicit source-built toolchain config");
    assert!(Path::new(&file).is_absolute());
    let value: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
    let tools: Toolchain = serde_json::from_value(value["toolchain"].clone()).unwrap();
    let prepared = prepare(source(), tools).unwrap();
    assert_eq!(
        prepared.context()["knowledge_context"]["mandatory_rules"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
