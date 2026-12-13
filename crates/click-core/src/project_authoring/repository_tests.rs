use super::*;
use crate::{
    RootRef,
    module_authoring::{DeclarationTarget, Toolchain, VerifierProfile},
};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::{TempDir, tempdir};
fn canonical_source() -> ProjectSource {
    ProjectSource::parse(
        include_bytes!("../../../../docs/v2/project-source.fixture.json"),
        "counter",
    )
    .unwrap()
}
fn repository(id: &str) -> TempDir {
    let dir = tempdir().unwrap();
    for name in ["objects", "receipts", "state"] {
        fs::create_dir(dir.path().join(name)).unwrap();
    }
    fs::write(dir.path().join("state/lock"), b"").unwrap();
    fs::write(dir.path().join("state/root"),[canonical(&json!({"domain":"clickstack.project-root-ref","schema_version":2,"project_id":id,"root":{"kind":"ABSENT"}})),vec![b'\n']].concat()).unwrap();
    dir
}
fn receipt_file(dir: &Path, id: &str) -> PathBuf {
    dir.join("receipts").join(&id[..2]).join(&id[2..])
}
fn object_file(dir: &Path, id: &str) -> PathBuf {
    dir.join("objects").join(&id[..2]).join(&id[2..])
}
#[test]
fn initial_project_save_read_retry_is_data_only_and_integrity_checked() {
    let source = canonical_source();
    let dir = repository("counter");
    let repo = ProjectRepository::open_test(dir.path(), "counter").unwrap();
    assert_eq!(
        repo.read().unwrap_err().cause_code.as_deref(),
        Some("PA_ROOT_ABSENT")
    );
    let first = initialize_project_test_repository(&source, &repo).unwrap();
    assert_eq!(first.proof_level, "INITIAL_PROJECT_ADMISSIBLE");
    assert!(!first.replayed);
    assert_eq!(
        repo.read().unwrap().canonical_bytes(),
        source.canonical_bytes()
    );
    let second = initialize_project_test_repository(&source, &repo).unwrap();
    assert!(second.replayed);
    assert_eq!(first.receipt_id, second.receipt_id);
    assert_eq!(first.mutation_id, second.mutation_id);
    let audit = repo.read_receipt(&first.mutation_id).unwrap();
    assert_eq!(audit["authority"], "RECORDED_AUDIT_ONLY");
    assert_eq!(audit["receipt_id"], first.receipt_id);
    assert_eq!(
        crate::hex_sha256(&fs::read(object_file(dir.path(), source.root())).unwrap()),
        source.root()
    );
    assert_eq!(
        crate::hex_sha256(&fs::read(receipt_file(dir.path(), &first.mutation_id)).unwrap()),
        first.receipt_id
    );
    fs::write(object_file(dir.path(), source.root()), b"corrupted").unwrap();
    assert_eq!(
        repo.read().unwrap_err().cause_code.as_deref(),
        Some("HASH_MISMATCH")
    );
    assert!(repo.read_receipt(&first.mutation_id).is_err());
    assert!(initialize_project_test_repository(&source, &repo).is_err());
}
#[test]
fn initial_false_rule_is_data_and_legacy_commit_cannot_downgrade_project_root() {
    let source = canonical_source();
    let mut value = source.audit();
    value["modules"]["state"]["body"]["state"]["initial"]["value"] = json!(5);
    let changed = [canonical(&value["modules"]["state"]), vec![b'\n']].concat();
    value["manifest"]["modules"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|p| p["name"] == "state")
        .unwrap()["sha256"] = json!(crate::hex_sha256(&changed));
    let source = ProjectSource::parse(&canonical(&value), "counter").unwrap();
    let dir = repository("counter");
    let repo = ProjectRepository::open_test(dir.path(), "counter").unwrap();
    let saved = initialize_project_test_repository(&source, &repo).unwrap();
    assert_eq!(saved.proof_level, "INITIAL_PROJECT_ADMISSIBLE");
    let root_before = fs::read(dir.path().join("state/root")).unwrap();
    let graph=crate::parse_validate_canonical(br#"{"schema_version":1,"graph_id":"legacy.attempt","nodes":[{"logical_id":"module.root","kind":"module","name":"Root"}],"edges":[]}"#).unwrap();
    let expected = RootRef::Hash {
        value: source.root().into(),
    };
    let mutation = crate::mutation_id(&expected, &graph.object_id).unwrap();
    assert!(crate::commit_graph(&graph, dir.path(), expected, &mutation).is_err());
    let legacy = crate::module_authoring::ModuleRepository::open_test(dir.path()).unwrap();
    assert!(
        crate::module_authoring::initialize_test_repository(source.module_bundle(), &legacy)
            .is_err()
    );
    assert_eq!(
        fs::read(dir.path().join("state/root")).unwrap(),
        root_before
    );
    assert_eq!(repo.read().unwrap().root(), source.root());
}

#[test]
fn project_store_refuses_wrong_project_legacy_and_unsafe_namespaces() {
    use std::os::unix::fs::symlink;
    let source = canonical_source();
    let dir = repository("other");
    assert!(ProjectRepository::open_test(dir.path(), "counter").is_err());
    let repo = ProjectRepository::open_test(dir.path(), "other").unwrap();
    assert!(initialize_project_test_repository(&source, &repo).is_err());
    let dir = repository("counter");
    fs::write(dir.path().join("state/root"),b"{\"domain\":\"clickstack.root-ref\",\"root\":{\"kind\":\"ABSENT\"},\"schema_version\":1}\n").unwrap();
    assert!(ProjectRepository::open_test(dir.path(), "counter").is_err());
    for member in ["objects", "receipts", "state"] {
        let dir = repository("counter");
        fs::rename(dir.path().join(member), dir.path().join("original")).unwrap();
        symlink("original", dir.path().join(member)).unwrap();
        assert!(ProjectRepository::open_test(dir.path(), "counter").is_err());
    }
    for member in ["lock", "root"] {
        let dir = repository("counter");
        let file = dir.path().join("state").join(member);
        fs::remove_file(&file).unwrap();
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&file)
                .status()
                .unwrap()
                .success()
        );
        assert!(ProjectRepository::open_test(dir.path(), "counter").is_err());
    }
}
#[test]
fn pinned_project_handles_survive_parent_namespace_rename_and_reject_foreign_objects() {
    let source = canonical_source();
    let parent = tempdir().unwrap();
    let original = parent.path().join("original");
    let moved = parent.path().join("moved");
    let dir = repository("counter");
    fs::rename(dir.path(), &original).unwrap();
    let repo = ProjectRepository::open_test(&original, "counter").unwrap();
    fs::rename(&original, &moved).unwrap();
    fs::create_dir(&original).unwrap();
    fs::write(original.join("sentinel"), b"untouched").unwrap();
    initialize_project_test_repository(&source, &repo).unwrap();
    assert_eq!(repo.read().unwrap().root(), source.root());
    assert!(!original.join("objects").exists());
    let mut foreign = source.audit();
    foreign["manifest"]["project_id"] = json!("other");
    foreign["knowledge"]["project_id"] = json!("other");
    foreign["manifest"]["knowledge"]["sha256"] =
        json!(crate::hex_sha256(&canonical(&foreign["knowledge"])));
    let other = ProjectSource::parse(&canonical(&foreign), "other").unwrap();
    let root = other.root();
    fs::create_dir_all(moved.join("objects").join(&root[..2])).unwrap();
    fs::write(object_file(&moved, root), other.canonical_bytes()).unwrap();
    fs::write(moved.join("state/root"),[canonical(&json!({"domain":"clickstack.project-root-ref","schema_version":2,"project_id":"counter","root":{"kind":"HASH","value":root}})),vec![b'\n']].concat()).unwrap();
    assert_eq!(
        repo.read().unwrap_err().cause_code.as_deref(),
        Some("PA_PROJECT_MISMATCH")
    );
}
#[test]
#[ignore = "requires explicit source-built CLICKSTACK_REAL_TOOLCHAIN"]
fn actual_qualified_private_state_project_save_read_and_exact_retry() {
    let config: Value = serde_json::from_slice(
        &fs::read(std::env::var("CLICKSTACK_REAL_TOOLCHAIN").unwrap()).unwrap(),
    )
    .unwrap();
    let mut tools: Toolchain = serde_json::from_value(config["toolchain"].clone()).unwrap();
    // Copy only the tiny runner pair; never alter configured toolchain files.
    let private_tools = tempdir().unwrap();
    for (pin, name) in [
        (&mut tools.runner, "run-clickstack-language.mjs"),
        (&mut tools.runner_helper, "language-build-profile.mjs"),
    ] {
        let destination = private_tools.path().join(name);
        fs::copy(&pin.path, &destination).unwrap();
        pin.path = destination.to_str().unwrap().into();
    }
    let mut value = canonical_source().audit();
    value["modules"]["entry"]["body"]["privacy"]["fields"]["state.value"] = json!("PRIVATE");
    value["modules"]["view"]["body"]["projections"][0]["fields"]["value"] =
        json!({"kind":"const","type":"Count","value":0});
    for pin in value["manifest"]["modules"].clone().as_array().unwrap() {
        let name = pin["name"].as_str().unwrap();
        let bytes = [canonical(&value["modules"][name]), vec![b'\n']].concat();
        let pins = value["manifest"]["modules"].as_array_mut().unwrap();
        let p = pins.iter_mut().find(|p| p["name"] == name).unwrap();
        p["sha256"] = json!(crate::hex_sha256(&bytes));
    }
    let source = ProjectSource::parse(&canonical(&value), "counter").unwrap();
    let profile:VerifierProfile=serde_json::from_value(json!({"id":"private-state-rule-store","scenarios":[{"id":"advance","operations":[{"kind":"command","command_id":"counter.advance","event_id":"a","expected_state_version":0,"input":{}}],"expected":{"ok":true,"projection":{"value":0,"finished":false,"epoch":0,"table_closed":false}}}]})).unwrap();
    let targets: Vec<DeclarationTarget> =
        serde_json::from_value(json!([{"section":"transactions","id":"counter.advance"}])).unwrap();
    // Actual admitted depth64 becomes evidence65 and receipt66. Both the
    // successful scenario and the typed-input rejection execute on Native/Wasm.
    let mut profile = profile;
    let mut nested = json!(0);
    for _ in 0..57 {
        nested = json!({"a":nested});
    }
    profile.scenarios.push(serde_json::from_value(json!({"id":"bad-deep-input","operations":[{"kind":"command","command_id":"counter.advance","event_id":"deep","expected_state_version":0,"input":{"unexpected":nested}}],"expected":{"ok":false,"error_code":"CL_TYPE_MISMATCH"}})).unwrap());
    let admitted = json!({"domain":"clickstack.project-admission","schema_version":2,"authority":"TEST_ONLY_ADMITTED_ROOT","release_authorized":false,"project_id":"counter","source":source.audit(),"task":"Change private increment safely","scope":["operation.000"],"targets":targets,"profile":profile,"toolchain":tools});
    let admitted_bytes = canonical(&admitted);
    crate::check_json_depth(&admitted_bytes).unwrap();
    super::prepare_admission_test(&admitted_bytes, &crate::hex_sha256(&admitted_bytes)).unwrap();
    let prepare = || {
        ProjectPreparation::prepare_test(
            source.clone(),
            "Change private increment safely",
            vec!["operation.000".into()],
            profile.clone(),
            tools.clone(),
            targets.clone(),
        )
        .unwrap()
    };
    let dir = repository("counter");
    let repo = ProjectRepository::open_test(dir.path(), "counter").unwrap();
    initialize_project_test_repository(&source, &repo).unwrap();
    let prepared = prepare();
    let mut proposal = prepared.proposal_template().unwrap();
    proposal["plan"]["operations"][0]["replacement"]["steps"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|s| s["kind"] == "increment_checked")
        .unwrap()["by"]["value"] = json!(2);
    let verified = prepared.verify_test(&canonical(&proposal)).unwrap();
    assert_eq!(
        verified.audit()["rule_check"]["proof_level"],
        "SCENARIO_TRANSITION_RULE_CHECKS"
    );
    let first = prepared.commit_verified(&repo, &verified).unwrap();
    assert_eq!(first.proof_level, "PROJECT_VERIFIED_CANDIDATE_COMMIT");
    assert!(!first.replayed);
    let stored = repo.read().unwrap();
    assert_eq!(
        stored.canonical_bytes(),
        verified.candidate().canonical_bytes()
    );
    assert_eq!(stored.knowledge().audit(), source.knowledge().audit());
    let saved = repo.read_receipt(&first.mutation_id).unwrap();
    assert_eq!(saved["receipt"]["verification"], verified.audit());
    assert_eq!(saved["receipt_id"], first.receipt_id);
    let repeat = prepare().commit_verified(&repo, &verified).unwrap();
    assert!(repeat.replayed);
    assert_eq!(repeat.mutation_id, first.mutation_id);
    assert_eq!(repeat.receipt_id, first.receipt_id);
    let other = ProjectPreparation::prepare_test(
        source.clone(),
        "A different task",
        vec!["operation.000".into()],
        profile.clone(),
        tools.clone(),
        targets.clone(),
    )
    .unwrap();
    assert_eq!(
        other.commit_verified(&repo, &verified).unwrap_err().code,
        "PA_VERIFICATION_BINDING"
    );
    // Actual independently qualified candidates race against the same base.
    let mut second_proposal = proposal.clone();
    second_proposal["plan"]["operations"][0]["replacement"]["steps"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|s| s["kind"] == "increment_checked")
        .unwrap()["by"]["value"] = json!(3);
    let second_prepared = prepare();
    let second_verified = second_prepared
        .verify_test(&canonical(&second_proposal))
        .unwrap();
    let race_dir = repository("counter");
    let race_repo = ProjectRepository::open_test(race_dir.path(), "counter").unwrap();
    initialize_project_test_repository(&source, &race_repo).unwrap();
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            barrier.wait();
            prepared.commit_verified(&race_repo, &verified)
        });
        let b = scope.spawn(|| {
            barrier.wait();
            second_prepared.commit_verified(&race_repo, &second_verified)
        });
        let results = [a.join().unwrap(), b.join().unwrap()];
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        let winner = results.iter().find_map(|r| r.as_ref().ok()).unwrap();
        let rejected = results.iter().find_map(|r| r.as_ref().err()).unwrap();
        assert_eq!(rejected.cause_code.as_deref(), Some("STALE_ROOT"));
        assert_eq!(
            race_repo.read_receipt(&winner.mutation_id).unwrap()["receipt_id"],
            winner.receipt_id
        );
    });
    let exact_dir = repository("counter");
    let exact_repo = ProjectRepository::open_test(exact_dir.path(), "counter").unwrap();
    initialize_project_test_repository(&source, &exact_repo).unwrap();
    std::thread::scope(|scope| {
        let a = scope.spawn(|| prepared.commit_verified(&exact_repo, &verified));
        let b = scope.spawn(|| prepared.commit_verified(&exact_repo, &verified));
        let a = a.join().unwrap().unwrap();
        let b = b.join().unwrap().unwrap();
        assert_ne!(a.replayed, b.replayed);
        assert_eq!(a.receipt_id, b.receipt_id);
        assert_eq!(a.mutation_id, b.mutation_id);
    });
    fs::remove_file(receipt_file(dir.path(), &first.mutation_id)).unwrap();
    assert_eq!(
        prepared
            .commit_verified(&repo, &verified)
            .unwrap_err()
            .cause_code
            .as_deref(),
        Some("ROOT_RECEIPT_MISMATCH")
    );
    fs::write(
        &tools.runner.path,
        b"changed test-owned runner after qualification",
    )
    .unwrap();
    assert_eq!(
        prepared
            .commit_verified(&race_repo, &verified)
            .unwrap_err()
            .code,
        "PA_TOOLCHAIN_INVALID"
    );
    assert_eq!(
        first.previous_root,
        RootRef::Hash {
            value: source.root().into()
        }
    );
}
