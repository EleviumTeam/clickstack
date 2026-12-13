//! Project storage is data-only. Only the opaque authoring stage can authorize
//! a qualified commit; all object kinds share the parent's one durable CAS.
use super::*;
use crate::project_authoring::{MAX_PROJECT_SOURCE_BYTES, ProjectSource};
use serde_json::json;

fn invalid(detail: &str) -> ClickError {
    ClickError::new("RECEIPT_CORRUPT", detail)
}
fn need(ok: bool, detail: &str) -> Result<(), ClickError> {
    if ok { Ok(()) } else { Err(invalid(detail)) }
}
fn closed(v: &Value, fields: &[&str]) -> Result<(), ClickError> {
    need(
        v.as_object()
            .is_some_and(|o| o.len() == fields.len() && fields.iter().all(|k| o.contains_key(*k))),
        "closed project evidence",
    )
}
fn identifier(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 96
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
fn hash(v: &Value) -> Result<(), ClickError> {
    need(
        v.as_str().is_some_and(|s| validate_object_id(s).is_ok()),
        "project digest",
    )
}
fn bytes(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).expect("JSON value")
}
fn project_id(repository: &MutationRepositoryHandle) -> Result<&str, ClickError> {
    match &repository.profile {
        RootProfile::Project(id) => Ok(id),
        _ => Err(ClickError::new(
            "PA_PROJECT_MISMATCH",
            "project namespace required",
        )),
    }
}

pub(super) fn decode_root(value: Value, id: &str) -> Result<RootRef, ClickError> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ProjectRoot {
        domain: String,
        project_id: String,
        root: RootRef,
        schema_version: u64,
    }
    let root: ProjectRoot = serde_json::from_value(value)
        .map_err(|_| ClickError::new("UNSAFE_REPOSITORY_PATH", "project root schema"))?;
    if root.domain != "clickstack.project-root-ref"
        || root.schema_version != 2
        || root.project_id != id
    {
        return Err(ClickError::new(
            "PA_PROJECT_MISMATCH",
            "bound project root profile required",
        ));
    }
    root.root.validate()?;
    Ok(root.root)
}
pub(crate) fn open_project_repository(
    path: &Path,
    id: &str,
) -> Result<MutationRepositoryHandle, ClickError> {
    if !path.is_absolute() || !identifier(id) {
        return Err(ClickError::new(
            "PA_PROJECT_MISMATCH",
            "absolute repository and project ID required",
        ));
    }
    let mut repository = open_mutation_repository(path)?;
    repository.profile = RootProfile::Project(id.into());
    read_root_profile(&repository.state, &repository.profile)?;
    Ok(repository)
}

fn receipt(expected: &RootRef, candidate: &str, evidence: &Value, initial: bool) -> ReceiptBody {
    let candidate_root = RootRef::Hash {
        value: candidate.into(),
    };
    let intent = json!({"domain":"clickstack.project-mutation.intent","schema_version":2,
        "expected_root":expected,"candidate_root":candidate_root,"verification_sha256":hex_sha256(&bytes(evidence))});
    let mut checks = vec!["project.source", "project.knowledge", "project.evidence"];
    if !initial {
        checks.extend(["project.scenarios", "project.rules"]);
    }
    checks.push("object.persisted");
    ReceiptBody {
        candidate_root,
        checker_version: "clickproject-authoring-v2".into(),
        checks: checks
            .into_iter()
            .map(|id| ProofCheck {
                id: id.into(),
                result: "PASS".into(),
            })
            .collect(),
        domain: "clickstack.project-mutation.receipt".into(),
        expected_root: expected.clone(),
        mutation_id: hex_sha256(&bytes(&intent)),
        proof_level: if initial {
            "INITIAL_PROJECT_ADMISSIBLE"
        } else {
            "PROJECT_VERIFIED_CANDIDATE_COMMIT"
        }
        .into(),
        schema_version: 2,
        verification: Some(evidence.clone()),
    }
}

pub(super) fn validate_receipt(body: &ReceiptBody, id: &str) -> Result<(), ClickError> {
    body.expected_root.validate()?;
    body.candidate_root.validate()?;
    let RootRef::Hash { value: candidate } = &body.candidate_root else {
        return Err(invalid("absent project candidate"));
    };
    let evidence = body
        .verification
        .as_ref()
        .ok_or_else(|| invalid("missing project evidence"))?;
    need(
        bytes(evidence).len() <= 262_144
            && serde_json::to_vec(body)
                .map_err(|_| invalid("receipt encoding"))?
                .len()
                <= 294_912,
        "project evidence byte budget",
    )?;
    // Receipts add wrapper levels to an already admitted profile. Validate
    // against the same finite serde parser used for classification/readback,
    // before object/receipt/root persistence; do not reapply source depth64.
    let encoded = serde_json::to_vec(body).map_err(|_| invalid("receipt encoding"))?;
    let roundtrip: Value =
        serde_json::from_slice(&encoded).map_err(|_| invalid("receipt parser budget"))?;
    need(
        bytes(&roundtrip) == encoded,
        "canonical readable project receipt",
    )?;
    let initial = body.proof_level == "INITIAL_PROJECT_ADMISSIBLE";
    need(
        body.expected_root != body.candidate_root
            && initial == matches!(body.expected_root, RootRef::Absent),
        "project expected root",
    )?;
    need(
        *body == receipt(&body.expected_root, candidate, evidence, initial),
        "project receipt identity",
    )?;
    need(
        evidence["authority"] == "TEST_ONLY_ADMITTED_ROOT"
            && evidence["release_authorized"] == false
            && evidence["candidate_project_root"] == *candidate,
        "project authority/data identity",
    )?;
    hash(&evidence["knowledge_revision"])?;
    if initial {
        closed(
            evidence,
            &[
                "domain",
                "schema_version",
                "project_id",
                "candidate_project_root",
                "knowledge_revision",
                "authority",
                "release_authorized",
            ],
        )?;
        need(
            evidence["domain"] == "clickstack.project-initial-admission"
                && evidence["schema_version"] == 2
                && evidence["project_id"] == id,
            "initial project binding",
        )?;
    } else {
        validate_verification(evidence)?;
        need(
            body.expected_root
                == (RootRef::Hash {
                    value: evidence["base_project_root"]
                        .as_str()
                        .ok_or_else(|| invalid("base root"))?
                        .into(),
                }),
            "expected project binding",
        )?;
    }
    Ok(())
}

// Closed structural audit validation is deliberately separate from qualification.
// A forged but well-formed record still cannot construct ProjectVerification.
fn validate_verification(v: &Value) -> Result<(), ClickError> {
    closed(
        v,
        &[
            "domain",
            "schema_version",
            "authority",
            "release_authorized",
            "status",
            "preparation_id",
            "base_project_root",
            "candidate_project_root",
            "knowledge_revision",
            "module_verification",
            "rule_check",
        ],
    )?;
    need(
        v["domain"] == "clickstack.project-verification"
            && v["schema_version"] == 1
            && v["status"] == "PASS",
        "project qualification wire",
    )?;
    for key in [
        "preparation_id",
        "base_project_root",
        "candidate_project_root",
        "knowledge_revision",
    ] {
        hash(&v[key])?;
    }
    let m = &v["module_verification"];
    closed(
        m,
        &[
            "domain",
            "schema_version",
            "authority",
            "release_authorized",
            "chain",
            "task_sha256",
            "base_root",
            "candidate_root",
            "source_root",
            "flat_sha256",
            "profile",
            "toolchain",
            "execution",
            "status",
        ],
    )?;
    need(
        m["domain"] == "clickstack.module-verification"
            && m["schema_version"] == 1
            && m["authority"] == "TEST_ONLY_ADMITTED_ROOT"
            && m["release_authorized"] == false
            && m["status"] == "PASS",
        "module qualification wire",
    )?;
    for key in [
        "task_sha256",
        "base_root",
        "candidate_root",
        "source_root",
        "flat_sha256",
    ] {
        hash(&m[key])?;
    }
    closed(
        &m["chain"],
        &[
            "candidate_root",
            "context_id",
            "intent_id",
            "plan_id",
            "session",
        ],
    )?;
    for value in m["chain"].as_object().unwrap().values() {
        hash(value)?;
    }
    let _: crate::module_authoring::VerifierProfile = serde_json::from_value(m["profile"].clone())
        .map_err(|_| invalid("recorded verifier profile"))?;
    let tools: crate::module_authoring::Toolchain = serde_json::from_value(m["toolchain"].clone())
        .map_err(|_| invalid("recorded tool pins"))?;
    for pin in [
        &tools.native,
        &tools.node,
        &tools.wasm,
        &tools.wasm_identity,
        &tools.runner,
        &tools.runner_helper,
    ] {
        need(
            Path::new(&pin.path).is_absolute(),
            "recorded absolute tool path",
        )?;
        validate_object_id(&pin.sha256)?;
    }
    execution(&m["execution"], false)?;
    let r = &v["rule_check"];
    closed(
        r,
        &[
            "compiler_version",
            "selection_sha256",
            "rule_ids",
            "decision_ids",
            "base_graph_id",
            "candidate_graph_id",
            "initial",
            "guarded_program_sha256",
            "execution",
            "proof_level",
        ],
    )?;
    need(
        r["compiler_version"] == "clickstack.rule-guards/1",
        "recorded guard compiler",
    )?;
    for key in ["selection_sha256", "base_graph_id", "candidate_graph_id"] {
        hash(&r[key])?;
    }
    for key in ["rule_ids", "decision_ids"] {
        let ids = r[key]
            .as_array()
            .ok_or_else(|| invalid("recorded selected IDs"))?;
        need(ids.len() <= 256, "selected IDs budget")?;
        let mut previous: Option<&str> = None;
        for value in ids {
            let id = value
                .as_str()
                .filter(|s| identifier(s))
                .ok_or_else(|| invalid("selected ID"))?;
            need(
                previous.is_none_or(|p| p.as_bytes() < id.as_bytes()),
                "ordered unique IDs",
            )?;
            previous = Some(id);
        }
    }
    let empty = r["rule_ids"].as_array().unwrap().is_empty();
    if empty {
        need(
            r["proof_level"] == "NO_SELECTED_RULES"
                && r["initial"].is_null()
                && r["guarded_program_sha256"].is_null()
                && r["execution"].is_null(),
            "empty rule proof scope",
        )?;
    } else {
        need(
            r["proof_level"] == "SCENARIO_TRANSITION_RULE_CHECKS",
            "transition proof scope",
        )?;
        closed(&r["initial"], &["mode", "all_hold", "state_sha256"])?;
        need(
            r["initial"]["mode"] == "INITIAL_TYPED_RULE_EVALUATION"
                && r["initial"]["all_hold"] == true,
            "initial typed evaluation",
        )?;
        hash(&r["initial"]["state_sha256"])?;
        hash(&r["guarded_program_sha256"])?;
        execution(&r["execution"], true)?;
    }
    Ok(())
}
fn execution(e: &Value, guarded: bool) -> Result<(), ClickError> {
    let mut fields = vec![
        "backend_program_root",
        "native_trace_sha256",
        "wasm_trace_sha256",
        "prefixes",
        "scenarios",
        "checks",
    ];
    if guarded {
        fields.extend([
            "semantic_trace_schema",
            "original_semantic_trace_sha256",
            "semantic_trace_sha256",
            "successful_receipts_observed",
        ]);
    }
    closed(e, &fields)?;
    for key in [
        "backend_program_root",
        "native_trace_sha256",
        "wasm_trace_sha256",
    ] {
        hash(&e[key])?;
    }
    let mut checks = vec![
        "ASSEMBLY",
        "TYPE_EFFECT",
        "NATIVE_EXECUTION",
        "WASM_DIFFERENTIAL",
        "PRODUCT_ORACLE",
    ];
    if guarded {
        checks.push("STATE_RULE_GUARDS");
    }
    need(e["checks"] == json!(checks), "recorded execution checks")?;
    let scenarios = e["scenarios"]
        .as_array()
        .filter(|s| !s.is_empty() && s.len() <= 16)
        .ok_or_else(|| invalid("recorded scenarios"))?;
    let mut prefixes = 0u64;
    let mut ids = std::collections::BTreeSet::new();
    for s in scenarios {
        closed(s, &["id", "result", "prefixes"])?;
        need(
            s["id"]
                .as_str()
                .is_some_and(|s| !s.is_empty() && ids.insert(s))
                && s["result"] == "PASS",
            "recorded scenario result",
        )?;
        // Every operation executes a fresh prefix; project-only operations are valid.
        prefixes = prefixes
            .checked_add(
                s["prefixes"]
                    .as_u64()
                    .filter(|n| *n > 0 && *n <= 32)
                    .ok_or_else(|| invalid("recorded prefix count"))?,
            )
            .ok_or_else(|| invalid("prefix sum"))?;
    }
    need(e["prefixes"] == prefixes, "recorded prefix total")?;
    if guarded {
        for key in ["original_semantic_trace_sha256", "semantic_trace_sha256"] {
            hash(&e[key])?;
        }
        need(
            e["semantic_trace_schema"] == "clickstack.module-prefix-semantics/1"
                && e["original_semantic_trace_sha256"] == e["semantic_trace_sha256"]
                && e["successful_receipts_observed"]
                    .as_u64()
                    .is_some_and(|n| n > 0),
            "recorded guard coverage",
        )?;
    }
    Ok(())
}

pub(crate) fn commit_project(
    source: &ProjectSource,
    repository: &MutationRepositoryHandle,
    expected: RootRef,
    evidence: &Value,
    initial: bool,
) -> Result<CommitReceipt, ClickError> {
    let id = project_id(repository)?;
    if source.project_id() != id {
        return Err(ClickError::new(
            "PA_PROJECT_MISMATCH",
            "bound project source required",
        ));
    }
    let body = receipt(&expected, source.root(), evidence, initial);
    validate_receipt(&body, id)?;
    validate_source_evidence(source, evidence, initial)?;
    super::super::store_verified_at_with_sync(
        super::super::VerifiedObject::ProjectSource(source),
        &repository.objects,
        &repository.display.join("objects"),
        &super::super::OS_DURABILITY_SYNC,
    )?;
    commit_prepared(
        repository,
        body,
        if initial {
            "INITIAL_PROJECT_ADMISSIBLE"
        } else {
            "PROJECT_VERIFIED_CANDIDATE_COMMIT"
        },
        &OS_ROOT_COMMIT_IO,
        &OS_RECEIPT_DURABILITY,
    )
}
fn validate_source_evidence(
    source: &ProjectSource,
    evidence: &Value,
    initial: bool,
) -> Result<(), ClickError> {
    need(
        evidence["knowledge_revision"] == source.knowledge().revision()
            && evidence["candidate_project_root"] == source.root(),
        "stored source/evidence binding",
    )?;
    if !initial {
        let module = &evidence["module_verification"];
        need(
            module["candidate_root"] == source.module_bundle().root()
                && module["source_root"] == source.module_bundle().source_root()
                && module["flat_sha256"] == hex_sha256(&source.module_bundle().program_bytes()),
            "stored normalized module binding",
        )?;
    }
    Ok(())
}
fn read_object(
    repository: &MutationRepositoryHandle,
    root: &str,
) -> Result<ProjectSource, ClickError> {
    validate_object_id(root)?;
    let shard = super::super::open_store_shard_at(&repository.objects, &root[..2], false)?;
    super::super::verify_relative(
        &shard,
        &repository.display.join("objects"),
        root,
        None,
        true,
        super::super::ObjectKind::ProjectSource,
    )?;
    let data = read_bounded(
        File::from(open_regular_at(&shard, &root[2..], false)?),
        MAX_PROJECT_SOURCE_BYTES,
    )?;
    if hex_sha256(&data) != root {
        return Err(ClickError::new(
            "HASH_MISMATCH",
            "project object changed while reading",
        ));
    }
    ProjectSource::parse(&data, project_id(repository)?)
        .map_err(|e| ClickError::new(e.code, e.detail))
}
pub(crate) fn read_project_repository(
    repository: &MutationRepositoryHandle,
) -> Result<ProjectSource, ClickError> {
    let RootRef::Hash { value } = read_root_profile(&repository.state, &repository.profile)? else {
        return Err(ClickError::new(
            "PA_ROOT_ABSENT",
            "no admitted project root",
        ));
    };
    read_object(repository, &value)
}
pub(crate) fn read_project_receipt(
    repository: &MutationRepositoryHandle,
    mutation_id: &str,
) -> Result<Value, ClickError> {
    validate_object_id(mutation_id)?;
    // Do not create a missing receipt directory during a read.
    let shard = open_directory_at(&repository.receipts, &mutation_id[..2])?;
    let data = read_bounded(
        File::from(open_regular_at(&shard, &mutation_id[2..], false)?),
        repository.profile.receipt_limit(),
    )?;
    let value: Value = serde_json::from_slice(&data).map_err(|_| invalid("receipt JSON"))?;
    need(bytes(&value) == data, "canonical project receipt")?;
    let body: ReceiptBody =
        serde_json::from_value(value.clone()).map_err(|_| invalid("project receipt schema"))?;
    need(
        serde_json::to_vec(&body).map_err(|_| invalid("receipt encoding"))? == data
            && body.mutation_id == mutation_id,
        "requested receipt identity",
    )?;
    let id = project_id(repository)?;
    validate_receipt(&body, id)?;
    let RootRef::Hash { value: root } = &body.candidate_root else {
        return Err(invalid("absent candidate"));
    };
    let source = read_object(repository, root)?;
    validate_source_evidence(
        &source,
        body.verification.as_ref().unwrap(),
        body.proof_level == "INITIAL_PROJECT_ADMISSIBLE",
    )?;
    Ok(
        json!({"domain":"clickstack.recorded-project-receipt","schema_version":1,"project_id":id,"receipt_id":hex_sha256(&data),"receipt":value,"authority":"RECORDED_AUDIT_ONLY","release_authorized":false}),
    )
}

#[cfg(test)]
#[path = "project_tests.rs"]
mod tests;
