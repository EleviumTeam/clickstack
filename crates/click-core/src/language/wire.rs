use super::{QualificationManifest, QualificationReceipt};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoadVerifiedProgramInput {
    pub admissibility_receipt: QualificationReceipt,
    pub application_path: String,
    pub authority: String,
    pub program_bytes_base64: String,
    pub protocol_version: u32,
    pub qualification_manifest: QualificationManifest,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartSessionInput {
    pub initial_state: Value,
    pub program_handle: u32,
    pub session_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplyCommandInput {
    pub command_id: String,
    pub event_id: String,
    pub expected_state_version: u64,
    pub input: Value,
    pub session_handle: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdvanceTimeInput {
    pub authoritative_now_ms: u64,
    pub session_handle: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectInput {
    pub projection_id: String,
    pub session_handle: u32,
}
