use super::{Diagnostic, Result, VerifiedProgram, parse_canonical_wire};
use crate::hex_sha256;
use serde::{Deserialize, Serialize};

pub const LANGUAGE_SCHEMA_SHA256: &str =
    "8786876a3a429ae2bca99a49b4dbd78fdfcadc2f0afef7cfec63545c92cd11f4";
pub const SEMANTICS_SHA256: &str =
    "0bfb546faa634a2612226cc3c5434059b64f23734d19bca61e191cba8c4b2af7";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoaderPolicy {
    ContractQualification,
    Production,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct QualificationReceipt {
    pub authority: String,
    pub checker: String,
    pub domain: String,
    pub language_schema_sha256: String,
    pub language_version: u32,
    pub program_root: String,
    pub release_authorized: bool,
    pub schema_version: u32,
    pub semantics_sha256: String,
    pub verdict: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct QualificationApplication {
    pub path: String,
    pub sha256: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct QualificationManifest {
    pub applications: Vec<QualificationApplication>,
    pub authority: String,
    pub domain: String,
    pub language_schema_sha256: String,
    pub language_version: u32,
    pub production_loader_policy: String,
    pub profile: String,
    pub program_root: String,
    pub receipt_sha256: String,
    pub release_authorized: bool,
    pub schema_version: u32,
    pub semantics_sha256: String,
    pub status: String,
}

#[derive(Clone, Debug)]
pub struct VerifiedArtifact {
    pub program: VerifiedProgram,
    pub program_root: String,
    pub authority: String,
}

impl VerifiedArtifact {
    pub fn load(
        program_bytes: &[u8],
        receipt_bytes: &[u8],
        manifest_bytes: &[u8],
        application_path: &str,
        requested_authority: &str,
        policy: LoaderPolicy,
    ) -> Result<Self> {
        let receipt: QualificationReceipt = parse_canonical_wire(receipt_bytes)?;
        let profile = super::profile::language_profile(receipt.language_version)
            .ok_or_else(|| Diagnostic::new("CL_QUALIFICATION_REQUIRED", "receipt identity"))?;
        if receipt.schema_version != 1
            || receipt.domain != "clickstack.language-admissibility-receipt"
            || receipt.language_schema_sha256 != profile.language_schema_sha256
            || receipt.semantics_sha256 != profile.semantics_sha256
            || receipt.authority != requested_authority
            || !is_sha256(&receipt.program_root)
        {
            return Err(Diagnostic::new(
                "CL_QUALIFICATION_REQUIRED",
                "receipt identity",
            ));
        }
        let manifest: QualificationManifest = parse_canonical_wire(manifest_bytes)?;
        let mut applications = manifest.applications.clone();
        applications.sort_by(|left, right| left.path.cmp(&right.path));
        if applications.is_empty()
            || applications != manifest.applications
            || applications
                .windows(2)
                .any(|pair| pair[0].path == pair[1].path)
            || applications
                .iter()
                .any(|application| application.path.is_empty() || !is_sha256(&application.sha256))
        {
            return Err(Diagnostic::new(
                "CL_QUALIFICATION_REQUIRED",
                "canonical applications",
            ));
        }
        let selected = applications
            .iter()
            .find(|application| application.path == application_path)
            .ok_or_else(|| Diagnostic::new("CL_QUALIFICATION_REQUIRED", "application_path"))?;
        let derived_root = hex_sha256(
            &serde_json::to_vec(&serde_json::json!({
                "applications":applications,
                "language_version":manifest.language_version,
            }))
            .map_err(|error| Diagnostic::new("CL_WIRE_INVALID", error.to_string()))?,
        );
        if manifest.schema_version != 1
            || manifest.language_version != profile.language_version
            || manifest.domain != "clickstack.source-qualification-manifest"
            || manifest.language_schema_sha256 != profile.language_schema_sha256
            || manifest.semantics_sha256 != profile.semantics_sha256
            || manifest.authority != requested_authority
            || manifest.authority != receipt.authority
            || manifest.release_authorized != receipt.release_authorized
            || manifest.program_root != receipt.program_root
            || manifest.program_root != derived_root
            || manifest.receipt_sha256 != hex_sha256(receipt_bytes)
            || selected.sha256 != hex_sha256(program_bytes)
            || manifest.release_authorized
            || manifest.production_loader_policy != "REJECT_CONTRACT_TEST_ONLY"
            || manifest.profile != profile.qualification_profile
            || manifest.status != "VALID_CONTRACT_TEST_ONLY"
        {
            return Err(Diagnostic::new(
                "CL_QUALIFICATION_REQUIRED",
                "manifest membership",
            ));
        }
        match policy {
            LoaderPolicy::ContractQualification => {
                if receipt.authority != "CONTRACT_TEST_ONLY"
                    || receipt.release_authorized
                    || receipt.verdict != "VALID_CONTRACT_TEST_ONLY"
                {
                    return Err(Diagnostic::new(
                        "CL_QUALIFICATION_REQUIRED",
                        "contract qualification",
                    ));
                }
            }
            LoaderPolicy::Production => {
                return Err(Diagnostic::new(
                    "CL_QUALIFICATION_REQUIRED",
                    "release qualification is outside LanguageV1 Stage A",
                ));
            }
        }
        let program = VerifiedProgram::parse(program_bytes)?;
        if program.language_version() != profile.language_version {
            return Err(Diagnostic::new(
                "CL_QUALIFICATION_REQUIRED",
                "program language identity",
            ));
        }
        Ok(Self {
            program,
            program_root: receipt.program_root,
            authority: receipt.authority,
        })
    }
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    #[test]
    fn accepted_membership_hostile_cases_are_enforced_by_loader() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("fixtures/clickstack-language/v1");
        let cases: serde_json::Value = serde_json::from_slice(
            &fs::read(root.join("load-program-membership-hostile.canonical.json")).unwrap(),
        )
        .unwrap();
        let base_manifest: QualificationManifest = serde_json::from_slice(
            &fs::read(root.join("qualification-manifest.canonical.json")).unwrap(),
        )
        .unwrap();
        let base_receipt: QualificationReceipt = serde_json::from_slice(
            &fs::read(root.join("qualification-receipt.canonical.json")).unwrap(),
        )
        .unwrap();
        let selected = "application/generic-counter.click.json";
        let selected_bytes = fs::read(root.join(selected)).unwrap();
        let other_bytes = fs::read(root.join("application/deadline-shield.click.json")).unwrap();
        for case in cases["cases"].as_array().unwrap() {
            let mutation = case["mutation"].as_str().unwrap();
            let mut manifest = base_manifest.clone();
            let mut receipt = base_receipt.clone();
            let mut authority = manifest.authority.clone();
            let mut application_path = selected.to_string();
            let mut program = selected_bytes.clone();
            match mutation {
                "none" => {}
                "substitute_other_valid_program" => program = other_bytes.clone(),
                "unknown_application_path" => {
                    application_path = "application/not-qualified.click.json".into()
                }
                "receipt_hash_mismatch" => manifest.receipt_sha256 = "0".repeat(64),
                "receipt_root_mismatch" => {
                    receipt.program_root = "0".repeat(64);
                    manifest.receipt_sha256 = hex_sha256(&serde_json::to_vec(&receipt).unwrap());
                }
                "manifest_application_hash_mismatch" => {
                    manifest.applications[0].sha256 = "0".repeat(64)
                }
                "semantics_hash_mismatch" => receipt.semantics_sha256 = "0".repeat(64),
                "authority_mismatch" => authority = "RELEASE_QUALIFIED".into(),
                "coherent_unknown_authority" => {
                    authority = "UNTRUSTED".into();
                    manifest.authority = authority.clone();
                    receipt.authority = authority.clone();
                    manifest.receipt_sha256 = hex_sha256(&serde_json::to_vec(&receipt).unwrap());
                }
                "coherent_rejected_receipt_verdict" => {
                    receipt.verdict = "REJECTED".into();
                    manifest.receipt_sha256 = hex_sha256(&serde_json::to_vec(&receipt).unwrap());
                }
                "coherent_rejected_manifest_status" => manifest.status = "REJECTED".into(),
                "coherent_release_qualified" => {
                    authority = "RELEASE_QUALIFIED".into();
                    manifest.authority = authority.clone();
                    receipt.authority = authority.clone();
                    manifest.release_authorized = true;
                    receipt.release_authorized = true;
                    manifest.status = "VALID_RELEASE_QUALIFIED".into();
                    receipt.verdict = "VALID_RELEASE_QUALIFIED".into();
                    manifest.production_loader_policy = "ALLOW_RELEASE_QUALIFIED".into();
                    manifest.receipt_sha256 = hex_sha256(&serde_json::to_vec(&receipt).unwrap());
                }
                other => panic!("unknown mutation {other}"),
            }
            let result = VerifiedArtifact::load(
                &program,
                &serde_json::to_vec(&receipt).unwrap(),
                &serde_json::to_vec(&manifest).unwrap(),
                &application_path,
                &authority,
                LoaderPolicy::ContractQualification,
            );
            if case["code"] == "ACCEPTED" {
                assert!(result.is_ok(), "{}: {result:?}", case["id"]);
            } else {
                assert_eq!(result.unwrap_err().code, case["code"], "{}", case["id"]);
            }
        }
    }

    #[test]
    fn qualification_receipt_and_manifest_require_canonical_bytes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("fixtures/clickstack-language/v1");
        let program = fs::read(root.join("application/generic-counter.click.json")).unwrap();
        let receipt_file = fs::read(root.join("qualification-receipt.canonical.json")).unwrap();
        let manifest_file = fs::read(root.join("qualification-manifest.canonical.json")).unwrap();
        let receipt = receipt_file.strip_suffix(b"\n").unwrap().to_vec();
        let manifest = manifest_file.strip_suffix(b"\n").unwrap().to_vec();
        assert!(
            VerifiedArtifact::load(
                &program,
                &receipt,
                &manifest,
                "application/generic-counter.click.json",
                "CONTRACT_TEST_ONLY",
                LoaderPolicy::ContractQualification,
            )
            .is_ok()
        );
        let receipt_value: serde_json::Value = serde_json::from_slice(&receipt).unwrap();
        let receipt_object = receipt_value.as_object().unwrap();
        let reordered_receipt = format!(
            "{{{}}}",
            receipt_object
                .iter()
                .rev()
                .map(|(key, value)| format!(
                    "{}:{}",
                    serde_json::to_string(key).unwrap(),
                    serde_json::to_string(value).unwrap()
                ))
                .collect::<Vec<_>>()
                .join(",")
        )
        .into_bytes();
        let manifest_value: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
        let manifest_object = manifest_value.as_object().unwrap();
        let reordered_manifest = format!(
            "{{{}}}",
            manifest_object
                .iter()
                .rev()
                .map(|(key, value)| format!(
                    "{}:{}",
                    serde_json::to_string(key).unwrap(),
                    serde_json::to_string(value).unwrap()
                ))
                .collect::<Vec<_>>()
                .join(",")
        )
        .into_bytes();
        for (receipt_bytes, manifest_bytes) in [
            (
                [b" ".as_slice(), receipt.as_slice()].concat(),
                manifest.clone(),
            ),
            (reordered_receipt, manifest.clone()),
            (
                receipt.clone(),
                [b" ".as_slice(), manifest.as_slice()].concat(),
            ),
            (receipt.clone(), reordered_manifest),
        ] {
            let error = VerifiedArtifact::load(
                &program,
                &receipt_bytes,
                &manifest_bytes,
                "application/generic-counter.click.json",
                "CONTRACT_TEST_ONLY",
                LoaderPolicy::ContractQualification,
            )
            .unwrap_err();
            assert_eq!(error.code, "CL_WIRE_INVALID");
        }
    }
}
