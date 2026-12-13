use super::*;
use std::fs;
use tempfile::{TempDir, tempdir};

fn fixture() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../../docs/v2/project-store.fixture.json"
    ))
    .unwrap()
}
fn repository(root: RootRef) -> TempDir {
    let dir = tempdir().unwrap();
    for name in ["objects", "receipts", "state"] {
        fs::create_dir(dir.path().join(name)).unwrap();
    }
    fs::write(dir.path().join("state/lock"), b"").unwrap();
    fs::write(
        dir.path().join("state/root"),
        RootProfile::Project("counter".into())
            .encode_root(&root)
            .unwrap(),
    )
    .unwrap();
    dir
}
fn receipt_path(repo: &Path, id: &str) -> std::path::PathBuf {
    repo.join("receipts").join(&id[..2]).join(&id[2..])
}

#[test]
fn golden_project_receipts_and_namespace_are_versioned() {
    let value = fixture();
    let ids: Value = serde_json::from_slice(include_bytes!(
        "../../../../docs/v2/project-store.identities.json"
    ))
    .unwrap();
    for name in ["initial_receipt", "verified_receipt"] {
        let body: ReceiptBody = serde_json::from_value(value[name].clone()).unwrap();
        validate_receipt(&body, "counter").unwrap();
        assert_eq!(body.mutation_id, ids[name]["mutation_id"]);
        assert_eq!(
            hex_sha256(&serde_json::to_vec(&body).unwrap()),
            ids[name]["receipt_id"]
        );
        assert!(validate_receipt_shape(&body).is_err());
        for (field, wrong) in [
            ("schema_version", json!(1)),
            ("proof_level", json!("MODULE_VERIFIED_CANDIDATE_COMMIT")),
            ("mutation_id", json!("a".repeat(64))),
        ] {
            let mut bad = value[name].clone();
            bad[field] = wrong;
            assert!(validate_receipt(&serde_json::from_value(bad).unwrap(), "counter").is_err());
        }
        let mut bad = value[name].clone();
        bad["verification"]["release_authorized"] = json!(true);
        let evidence = &bad["verification"];
        let RootRef::Hash { value: root } = &body.candidate_root else {
            panic!()
        };
        assert!(
            validate_receipt(
                &receipt(
                    &body.expected_root,
                    root,
                    evidence,
                    name == "initial_receipt"
                ),
                "counter"
            )
            .is_err()
        );
    }
    let dir = repository(RootRef::Absent);
    let fd = open_directory_at(&open_directory(dir.path()).unwrap(), "state").unwrap();
    assert!(read_root(&fd).is_err());
    assert!(open_project_repository(dir.path(), "other").is_err());
    assert!(
        decode_root(
            json!({"domain":"clickstack.root-ref","schema_version":1,"root":{"kind":"ABSENT"}}),
            "counter"
        )
        .is_err()
    );
}
#[test]
fn actual_shared_cas_covers_all_twelve_project_reconciliation_rows() {
    // Synthetic audit fixture exercises storage transitions, not qualification.
    let body: ReceiptBody = serde_json::from_value(fixture()["verified_receipt"].clone()).unwrap();
    let receipt_bytes = serde_json::to_vec(&body).unwrap();
    for current in ["expected", "candidate", "other"] {
        for stored in ["missing", "exact", "conflicting", "corrupt"] {
            let root = match current {
                "expected" => body.expected_root.clone(),
                "candidate" => body.candidate_root.clone(),
                _ => RootRef::Hash {
                    value: "f".repeat(64),
                },
            };
            let dir = repository(root);
            let repo = open_project_repository(dir.path(), "counter").unwrap();
            let path = receipt_path(dir.path(), &body.mutation_id);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            match stored {
                "exact" => fs::write(&path, &receipt_bytes).unwrap(),
                "corrupt" => fs::write(&path, b"not-json").unwrap(),
                "conflicting" => {
                    let mut altered = body.verification.clone().unwrap();
                    altered["preparation_id"] = json!("a".repeat(64));
                    let RootRef::Hash { value: root } = &body.candidate_root else {
                        panic!()
                    };
                    fs::write(
                        &path,
                        serde_json::to_vec(&receipt(&body.expected_root, root, &altered, false))
                            .unwrap(),
                    )
                    .unwrap();
                }
                _ => {}
            }
            let result = commit_prepared(
                &repo,
                body.clone(),
                "PROJECT_VERIFIED_CANDIDATE_COMMIT",
                &OS_ROOT_COMMIT_IO,
                &OS_RECEIPT_DURABILITY,
            );
            let expected = match (current, stored) {
                (_, "corrupt") => "RECEIPT_CORRUPT",
                (_, "conflicting") => "RECEIPT_CONFLICT",
                ("expected", _) => "COMMIT",
                ("candidate", "exact") => "REPLAY",
                ("candidate", _) => "ROOT_RECEIPT_MISMATCH",
                _ => "STALE_ROOT",
            };
            match expected {
                "COMMIT" | "REPLAY" => {
                    let r = result.unwrap();
                    assert_eq!(r.replayed, expected == "REPLAY");
                    assert_eq!(
                        read_root_profile(&repo.state, &repo.profile).unwrap(),
                        body.candidate_root
                    );
                }
                error => assert_eq!(result.unwrap_err().code, error, "{current}/{stored}"),
            }
        }
    }
}
struct StateSyncFailure(bool);
impl RootCommitIo for StateSyncFailure {
    fn rename_root(&self, state: &OwnedFd, name: &str) -> Result<(), ClickError> {
        OS_ROOT_COMMIT_IO.rename_root(state, name)
    }
    fn sync_state_after_rename(&self, _: &OwnedFd) -> Result<(), ClickError> {
        Err(ClickError::new("IO_ERROR", "injected"))
    }
    fn sync_state_during_reconcile(&self, state: &OwnedFd) -> Result<(), ClickError> {
        if self.0 {
            Err(ClickError::new("IO_ERROR", "injected"))
        } else {
            sync_directory_os(state)
        }
    }
}
struct ReceiptSyncFailure;
impl ReceiptDurability for ReceiptSyncFailure {
    fn sync_file(&self, _: &File) -> Result<(), ClickError> {
        Err(ClickError::new("IO_ERROR", "injected"))
    }
    fn sync_directory(&self, _: &OwnedFd, _: ReceiptSyncPoint) -> Result<(), ClickError> {
        Err(ClickError::new("IO_ERROR", "injected"))
    }
}
#[test]
fn project_faults_reconcile_exact_receipts_and_preserve_unknown() {
    let body: ReceiptBody = serde_json::from_value(fixture()["verified_receipt"].clone()).unwrap();
    for fail_reconcile in [false, true] {
        let dir = repository(body.expected_root.clone());
        let repo = open_project_repository(dir.path(), "counter").unwrap();
        let result = commit_prepared(
            &repo,
            body.clone(),
            "PROJECT_VERIFIED_CANDIDATE_COMMIT",
            &StateSyncFailure(fail_reconcile),
            &OS_RECEIPT_DURABILITY,
        );
        if fail_reconcile {
            assert_eq!(result.unwrap_err().code, "COMMIT_OUTCOME_UNKNOWN");
        } else {
            assert!(!result.unwrap().replayed);
        }
        assert_eq!(
            read_root_profile(&repo.state, &repo.profile).unwrap(),
            body.candidate_root
        );
        assert!(
            commit_prepared(
                &repo,
                body.clone(),
                "PROJECT_VERIFIED_CANDIDATE_COMMIT",
                &OS_ROOT_COMMIT_IO,
                &OS_RECEIPT_DURABILITY
            )
            .unwrap()
            .replayed
        );
    }
    let dir = repository(body.expected_root.clone());
    let repo = open_project_repository(dir.path(), "counter").unwrap();
    assert_eq!(
        commit_prepared(
            &repo,
            body.clone(),
            "PROJECT_VERIFIED_CANDIDATE_COMMIT",
            &OS_ROOT_COMMIT_IO,
            &ReceiptSyncFailure
        )
        .unwrap_err()
        .code,
        "IO_ERROR"
    );
    assert_eq!(
        read_root_profile(&repo.state, &repo.profile).unwrap(),
        body.expected_root
    );
    assert!(
        !commit_prepared(
            &repo,
            body,
            "PROJECT_VERIFIED_CANDIDATE_COMMIT",
            &OS_ROOT_COMMIT_IO,
            &OS_RECEIPT_DURABILITY
        )
        .unwrap()
        .replayed
    );
}
#[test]
fn project_receipts_have_their_own_budget_and_closed_evidence() {
    let body: ReceiptBody = serde_json::from_value(fixture()["verified_receipt"].clone()).unwrap();
    let RootRef::Hash { value: root } = &body.candidate_root else {
        panic!()
    };
    let mut evidence = body.verification.clone().unwrap();
    // Supported wire IDs alone can exceed the old 16 KiB receipt cap.
    evidence["rule_check"]["decision_ids"] = json!(
        (0..256)
            .map(|i| format!("d{i:03}{}", "s".repeat(90)))
            .collect::<Vec<_>>()
    );
    let good = receipt(&body.expected_root, root, &evidence, false);
    validate_receipt(&good, "counter").unwrap();
    let encoded = serde_json::to_vec(&good).unwrap();
    assert!(encoded.len() > MAX_STATE_BYTES && encoded.len() < 294_912);
    let dir = repository(body.expected_root.clone());
    let repo = open_project_repository(dir.path(), "counter").unwrap();
    let (shard, name) = receipt_location(&repo.receipts, &good.mutation_id).unwrap();
    let path = receipt_path(dir.path(), &good.mutation_id);
    fs::write(&path, &encoded).unwrap();
    assert!(matches!(
        classify_receipt(&shard, &name, &encoded, &repo.profile).unwrap(),
        StoredReceipt::Exact
    ));
    assert!(matches!(
        classify_receipt(&shard, &name, &encoded, &RootProfile::Legacy).unwrap(),
        StoredReceipt::Corrupt
    ));
    observe_exact_receipt(
        &repo.receipts,
        &shard,
        &name,
        &encoded,
        &OS_RECEIPT_DURABILITY,
        &repo.profile,
    )
    .unwrap();
    fs::write(&path, vec![b'x'; 294_913]).unwrap();
    assert!(matches!(
        classify_receipt(&shard, &name, &encoded, &repo.profile).unwrap(),
        StoredReceipt::Corrupt
    ));
    let mut bad = evidence.clone();
    bad["rule_check"]["execution"]["extra"] = json!(true);
    assert!(validate_receipt(&receipt(&body.expected_root, root, &bad, false), "counter").is_err());
    bad = evidence;
    bad["rule_check"]["execution"]["semantic_trace_sha256"] = json!("b".repeat(64));
    assert!(validate_receipt(&receipt(&body.expected_root, root, &bad, false), "counter").is_err());
}

#[test]
fn unreadable_project_audit_depth_is_rejected_before_publication() {
    let body: ReceiptBody = serde_json::from_value(fixture()["verified_receipt"].clone()).unwrap();
    let RootRef::Hash { value: root } = &body.candidate_root else {
        panic!()
    };
    let mut evidence = body.verification.clone().unwrap();
    let mut nested = json!(0);
    for _ in 0..130 {
        nested = json!({"a":nested});
    }
    evidence["module_verification"]["profile"]["scenarios"][0]["operations"][0]["input"] = nested;
    assert!(
        validate_receipt(
            &receipt(&body.expected_root, root, &evidence, false),
            "counter"
        )
        .is_err()
    );
}
