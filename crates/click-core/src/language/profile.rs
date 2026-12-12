/// Immutable, generic language resource/identity profiles. No application IDs or
/// domain rules select these bounds; only verified language metadata does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanguageProfile {
    pub language_version: u32,
    pub record_fields: usize,
    pub transaction_steps: usize,
    pub language_schema_sha256: &'static str,
    pub semantics_sha256: &'static str,
    pub qualification_profile: &'static str,
}
pub const LANGUAGE_SCHEMA_SHA256_V2: &str =
    "8c8ac060edea1f2b339a0286f11079d80920961962166162b9a87c4514b5069a";
pub const SEMANTICS_SHA256_V2: &str =
    "cf3c1b1969f1ba55a047c53fe16f7d04be541076d100cb83688be50ee4b96d78";
pub fn language_profile(version: u32) -> Option<LanguageProfile> {
    let (record_fields, transaction_steps, schema, semantics, qualification_profile) = match version
    {
        1 => (
            64,
            64,
            super::qualification::LANGUAGE_SCHEMA_SHA256,
            super::qualification::SEMANTICS_SHA256,
            "experimental-language-qualification-v1",
        ),
        2 => (
            128,
            128,
            LANGUAGE_SCHEMA_SHA256_V2,
            SEMANTICS_SHA256_V2,
            "experimental-language-qualification-v2",
        ),
        _ => return None,
    };
    Some(LanguageProfile {
        language_version: version,
        record_fields,
        transaction_steps,
        language_schema_sha256: schema,
        semantics_sha256: semantics,
        qualification_profile,
    })
}
