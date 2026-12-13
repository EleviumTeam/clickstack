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
