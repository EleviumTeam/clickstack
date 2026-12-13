use super::{Result, canonical, error, exact, nested};
use crate::{module_authoring::ModuleBundle, project_knowledge::ProjectKnowledge};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub const MAX_PROJECT_SOURCE_BYTES: usize = 4 * 1024 * 1024;
const MAX_MANIFEST_FILE: usize = 262_144;

/// A checked data snapshot, not an accepted edit or an owner approval.
/// ```compile_fail
/// use click_core::project_authoring::ProjectSource;
/// let _: ProjectSource = serde_json::from_str("{}").unwrap();
/// ```
#[derive(Debug, Clone)]
pub struct ProjectSource {
    value: Value,
    bytes: Vec<u8>,
    root: String,
    bundle: ModuleBundle,
    knowledge: ProjectKnowledge,
}
impl ProjectSource {
    pub fn project_id(&self) -> &str {
        self.value["manifest"]["project_id"]
            .as_str()
            .expect("checked project ID")
    }
    // Data validation only. The repository separately checks its pinned project.
    pub(crate) fn parse_stored(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_PROJECT_SOURCE_BYTES {
            return Err(error("PA_RESOURCE_LIMIT", "source bytes"));
        }
        crate::check_json_depth(bytes).map_err(|_| error("PA_RESOURCE_LIMIT", "JSON depth"))?;
        let strict: crate::StrictValue = serde_json::from_slice(bytes)
            .map_err(|_| error("PA_WIRE_INVALID", "strict stored JSON"))?;
        let value = strict.to_json();
        let id = value["manifest"]["project_id"]
            .as_str()
            .ok_or_else(|| error("PA_PROJECT_MISMATCH", "stored project ID"))?;
        Self::parse(bytes, id)
    }

    pub fn parse(bytes: &[u8], expected_project_id: &str) -> Result<Self> {
        if bytes.len() > MAX_PROJECT_SOURCE_BYTES {
            return Err(error("PA_RESOURCE_LIMIT", "source bytes"));
        }
        crate::check_json_depth(bytes).map_err(|_| error("PA_RESOURCE_LIMIT", "JSON depth"))?;
        let strict: crate::StrictValue =
            serde_json::from_slice(bytes).map_err(|_| error("PA_WIRE_INVALID", "strict JSON"))?;
        let value = strict.to_json();
        if canonical(&value) != bytes {
            return Err(error("PA_WIRE_INVALID", "canonical source required"));
        }
        exact(
            &value,
            &[
                "domain",
                "schema_version",
                "manifest",
                "modules",
                "knowledge",
            ],
        )?;
        if value["domain"] != "clickstack.project-source" || value["schema_version"] != 2 {
            return Err(error("PA_UNKNOWN_SCHEMA", "project source version"));
        }
        let manifest = &value["manifest"];
        exact(
            manifest,
            &[
                "domain",
                "schema_version",
                "language_version",
                "entry",
                "modules",
                "link_order",
                "project_id",
                "knowledge",
            ],
        )?;
        if canonical(manifest).len() + 1 > MAX_MANIFEST_FILE {
            return Err(error("PA_RESOURCE_LIMIT", "original manifest file bytes"));
        }
        if manifest["domain"] != "clickstack.module-project" || manifest["schema_version"] != 2 {
            return Err(error("PA_UNKNOWN_SCHEMA", "project manifest version"));
        }
        if manifest["project_id"].as_str() != Some(expected_project_id) {
            return Err(error("PA_PROJECT_MISMATCH", "expected project"));
        }
        exact(&manifest["knowledge"], &["path", "sha256"])?;
        let mut paths = BTreeSet::from(["modules.project.json".to_owned()]);
        add_path(&mut paths, &manifest["knowledge"]["path"])?;
        let pins = manifest["modules"]
            .as_array()
            .ok_or_else(|| error("PA_WIRE_INVALID", "module pins"))?;
        for pin in pins {
            add_path(&mut paths, &pin["path"])?;
        }
        // Check all prefixes, not just adjacent sorted paths ('.' sorts before '/').
        for path in &paths {
            for (index, _) in path.match_indices('/') {
                if paths.contains(&path[..index]) {
                    return Err(error("PA_PATH_COLLISION", "file/directory path collision"));
                }
            }
        }
        let knowledge_bytes = canonical(&value["knowledge"]);
        if manifest["knowledge"]["sha256"] != crate::hex_sha256(&knowledge_bytes) {
            return Err(error("PA_KNOWLEDGE_PIN", "canonical knowledge digest"));
        }
        let mut normalized = manifest.clone();
        let fields = normalized.as_object_mut().expect("closed manifest");
        fields.remove("project_id");
        fields.remove("knowledge");
        fields.insert("schema_version".into(), json!(1));
        let bundle = ModuleBundle::from_source(normalized, value["modules"].clone())
            .map_err(|e| nested("PA_MODULE_INVALID", &e.code))?;
        let knowledge = ProjectKnowledge::parse(&knowledge_bytes, expected_project_id, &bundle)
            .map_err(|e| nested("PA_KNOWLEDGE_INVALID", e.code))?;
        Ok(Self {
            value,
            bytes: bytes.to_vec(),
            root: crate::hex_sha256(bytes),
            bundle,
            knowledge,
        })
    }
    pub fn from_components(
        manifest: Value,
        modules: Value,
        knowledge: Value,
        expected_project_id: &str,
    ) -> Result<Self> {
        let value = json!({"domain":"clickstack.project-source", "schema_version":2, "manifest":manifest,"modules":modules,"knowledge":knowledge});
        Self::parse(&canonical(&value), expected_project_id)
    }
    pub fn root(&self) -> &str {
        &self.root
    }
    pub fn module_bundle(&self) -> &ModuleBundle {
        &self.bundle
    }
    pub fn knowledge(&self) -> &ProjectKnowledge {
        &self.knowledge
    }
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn audit(&self) -> Value {
        self.value.clone()
    }
}
fn add_path(paths: &mut BTreeSet<String>, value: &Value) -> Result<()> {
    let path = value
        .as_str()
        .ok_or_else(|| error("PA_PATH_INVALID", "source path string"))?;
    if path.is_empty()
        || !path.split('/').all(|c| {
            !c.is_empty()
                && c != "."
                && c != ".."
                && ![".git", ".clickstack"].contains(&c.to_ascii_lowercase().as_str())
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
    {
        return Err(error(
            "PA_PATH_INVALID",
            "safe relative ASCII source path required",
        ));
    }
    if !paths.insert(path.to_ascii_lowercase()) {
        return Err(error(
            "PA_PATH_COLLISION",
            "case-insensitive source path collision",
        ));
    }
    Ok(())
}
