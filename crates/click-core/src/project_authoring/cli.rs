use super::{ProjectPreparation, ProjectSource, Result, canonical, error, exact};
use serde_json::{Value, json};

pub const PROJECT_ADMISSION_MAX_BYTES: usize = 5 * 1024 * 1024;

/// Reconstruct checked preparation from the operator-pinned actual source.
/// The returned values are audit data, never approval or edit authority.
pub fn prepare_admission_test(bytes: &[u8], admitted_sha256: &str) -> Result<Value> {
    let prepared = admit(bytes, admitted_sha256)?;
    Ok(
        json!({"preparation_id":prepared.id(),"context":prepared.context(),"proposal_template":prepared.proposal_template()?}),
    )
}
pub fn qualify_admission_test(
    bytes: &[u8],
    admitted_sha256: &str,
    proposal: &[u8],
) -> Result<Value> {
    let prepared = admit(bytes, admitted_sha256)?;
    let checked = prepared.verify_test(proposal)?;
    Ok(json!({"verification":checked.audit(),"candidate":checked.candidate().audit()}))
}
fn admit(bytes: &[u8], admitted_sha256: &str) -> Result<ProjectPreparation> {
    if bytes.len() > PROJECT_ADMISSION_MAX_BYTES {
        return Err(error("PA_RESOURCE_LIMIT", "admission bytes"));
    }
    if crate::hex_sha256(bytes) != admitted_sha256 {
        return Err(error("PA_ADMISSION_PIN", "operator admission digest"));
    }
    crate::check_json_depth(bytes).map_err(|_| error("PA_RESOURCE_LIMIT", "admission depth"))?;
    let strict: crate::StrictValue = serde_json::from_slice(bytes)
        .map_err(|_| error("PA_WIRE_INVALID", "strict admission JSON"))?;
    let value = strict.to_json();
    if canonical(&value) != bytes {
        return Err(error(
            "PA_WIRE_INVALID",
            "canonical admission bytes required",
        ));
    }
    exact(
        &value,
        &[
            "domain",
            "schema_version",
            "authority",
            "release_authorized",
            "project_id",
            "source",
            "task",
            "scope",
            "targets",
            "profile",
            "toolchain",
        ],
    )?;
    if value["domain"] != "clickstack.project-admission"
        || value["schema_version"] != 2
        || value["authority"] != "TEST_ONLY_ADMITTED_ROOT"
        || value["release_authorized"] != false
    {
        return Err(error(
            "PA_ADMISSION_INVALID",
            "test-only project admission identity",
        ));
    }
    let project_id = value["project_id"]
        .as_str()
        .ok_or_else(|| error("PA_WIRE_INVALID", "project ID"))?;
    let source = ProjectSource::parse(&canonical(&value["source"]), project_id)?;
    let task = value["task"]
        .as_str()
        .ok_or_else(|| error("PA_WIRE_INVALID", "task"))?;
    let scope = serde_json::from_value(value["scope"].clone())
        .map_err(|_| error("PA_WIRE_INVALID", "scope"))?;
    let profile = serde_json::from_value(value["profile"].clone())
        .map_err(|_| error("PA_WIRE_INVALID", "profile"))?;
    let tools = serde_json::from_value(value["toolchain"].clone())
        .map_err(|_| error("PA_WIRE_INVALID", "toolchain"))?;
    let targets = serde_json::from_value(value["targets"].clone())
        .map_err(|_| error("PA_WIRE_INVALID", "targets"))?;
    ProjectPreparation::prepare_test(source, task, scope, profile, tools, targets)
}

/// The store wrapper is a distinct wire. It adds one level to the unchanged
/// depth64 preparation; serialization never recreates a qualification token.
pub fn run_project_store_test(
    action: &str,
    bytes: &[u8],
    admitted_sha256: &str,
    proposal: &[u8],
) -> Result<Value> {
    if !["init", "read", "commit"].contains(&action) {
        return Err(error("PA_WIRE_INVALID", "store action"));
    }
    if bytes.len() > PROJECT_ADMISSION_MAX_BYTES {
        return Err(error("PA_RESOURCE_LIMIT", "store admission bytes"));
    }
    if crate::hex_sha256(bytes) != admitted_sha256 {
        return Err(error("PA_ADMISSION_PIN", "store admission digest"));
    }
    // serde's finite parser bounds the outer wire. The closed wrapper has only
    // two scalars plus preparation, whose existing parser enforces depth64.
    let strict: crate::StrictValue = serde_json::from_slice(bytes)
        .map_err(|_| error("PA_WIRE_INVALID", "strict store admission"))?;
    let value = strict.to_json();
    if canonical(&value) != bytes {
        return Err(error(
            "PA_WIRE_INVALID",
            "canonical store admission required",
        ));
    }
    exact(
        &value,
        &["domain", "schema_version", "preparation", "repository"],
    )?;
    if value["domain"] != "clickstack.project-store-admission" || value["schema_version"] != 1 {
        return Err(error(
            "PA_ADMISSION_INVALID",
            "project store wrapper version",
        ));
    }
    let id = value["preparation"]["project_id"]
        .as_str()
        .ok_or_else(|| error("PA_WIRE_INVALID", "project ID"))?;
    let path = value["repository"]
        .as_str()
        .ok_or_else(|| error("PA_WIRE_INVALID", "repository path"))?;
    // Pin the authority namespace before reconstructing or qualifying a task.
    let repository = super::ProjectRepository::open_test(std::path::Path::new(path), id)?;
    let inner = canonical(&value["preparation"]);
    let prepared = admit(&inner, &crate::hex_sha256(&inner))?;
    if action == "init" {
        let receipt = super::initialize_project_test_repository(prepared.source(), &repository)?;
        return Ok(
            json!({"receipt":receipt,"project_root":prepared.source().root(),"knowledge_revision":prepared.source().knowledge().revision()}),
        );
    }
    if action == "read" {
        return Ok(repository.read()?.audit());
    }
    let verified = prepared.verify_test(proposal)?;
    let receipt = prepared.commit_verified(&repository, &verified)?;
    let readback = (|| {
        let candidate = repository.read()?;
        let recorded = repository.read_receipt(&receipt.mutation_id)?;
        if candidate.canonical_bytes() != verified.candidate().canonical_bytes()
            || recorded["receipt_id"] != receipt.receipt_id
            || recorded["receipt"]["verification"] != verified.audit()
        {
            return Err(error(
                "PA_STORE_INVALID",
                "committed project readback binding",
            ));
        }
        Ok(candidate)
    })()
    .map_err(|e: super::ProjectError| super::nested("PA_LOCAL_COMMIT_READBACK_UNKNOWN", e.code))?;
    Ok(json!({"receipt":receipt,"verification":verified.audit(),"candidate":readback.audit()}))
}
