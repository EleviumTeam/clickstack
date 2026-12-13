use super::{ProjectSource, Result, canonical, error, exact};
use serde_json::{Value, json};

/// Checked source data only; never execution, mutation or database authority.
pub fn inspect_project_source_test(bytes: &[u8], admitted_sha256: &str) -> Result<Value> {
    if bytes.len() > super::PROJECT_ADMISSION_MAX_BYTES {
        return Err(error("PA_RESOURCE_LIMIT", "source inspection request"));
    }
    if crate::hex_sha256(bytes) != admitted_sha256 {
        return Err(error("PA_ADMISSION_PIN", "inspection digest"));
    }
    // The closed wrapper adds exactly one level to the unchanged source depth64.
    let strict: crate::StrictValue = serde_json::from_slice(bytes)
        .map_err(|_| error("PA_WIRE_INVALID", "strict inspection JSON"))?;
    let value = strict.to_json();
    if canonical(&value) != bytes {
        return Err(error("PA_WIRE_INVALID", "canonical inspection request"));
    }
    exact(
        &value,
        &["domain", "schema_version", "project_id", "source"],
    )?;
    if value["domain"] != "clickstack.project-source-inspection" || value["schema_version"] != 1 {
        return Err(error("PA_UNKNOWN_SCHEMA", "inspection version"));
    }
    let project_id = value["project_id"]
        .as_str()
        .ok_or_else(|| error("PA_WIRE_INVALID", "project ID"))?;
    let source = ProjectSource::parse(&canonical(&value["source"]), project_id)?;
    Ok(
        json!({"domain":"clickstack.project-source-summary","schema_version":1,"project_id":source.project_id(),"project_root":source.root(),"module_root":source.module_bundle().root(),"module_source_root":source.module_bundle().source_root(),"knowledge_revision":source.knowledge().revision(),"authority":"DATA_SNAPSHOT_ONLY","release_authorized":false}),
    )
}
