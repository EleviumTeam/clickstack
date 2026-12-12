use super::{Result, canonical, err, need, parse, sha};
use crate::language::VerifiedProgram;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const SECTIONS: [&str; 7] = [
    "types",
    "commands",
    "transactions",
    "deadlines",
    "events",
    "diagnostics",
    "projections",
];
const SINGLETONS: [&str; 7] = [
    "domain",
    "schema_version",
    "language_version",
    "limits",
    "privacy",
    "roles",
    "state",
];
const BUILTINS: [&str; 16] = [
    "CL_WIRE_INVALID",
    "CL_UNKNOWN_SCHEMA",
    "CL_RESOURCE_LIMIT",
    "CL_UNKNOWN_KIND",
    "CL_DUPLICATE_ID",
    "CL_UNKNOWN_REFERENCE",
    "CL_TYPE_MISMATCH",
    "CL_EFFECT_VIOLATION",
    "CL_CAPABILITY_GAP",
    "CL_QUALIFICATION_REQUIRED",
    "CL_VALUE_OUT_OF_RANGE",
    "BIT_INDEX_OUT_OF_RANGE",
    "IDEMPOTENCY_CONFLICT",
    "STALE_STATE",
    "TERMINAL_IMMUTABLE",
    "UNKNOWN",
];

/// Admissible source data. This type carries no mutation or qualification authority.
/// ```compile_fail
/// use click_core::module_authoring::ModuleBundle;
/// let _: ModuleBundle = serde_json::from_str("{}").unwrap();
/// ```
#[derive(Debug, Clone)]
pub struct ModuleBundle {
    pub(super) value: Value,
    bytes: Vec<u8>,
    root: String,
    source_root: String,
}
impl ModuleBundle {
    pub fn from_source(manifest: Value, modules: Value) -> Result<Self> {
        let program = assemble(&manifest, &modules)?;
        Self::from_value(
            json!({"domain":"clickstack.module-bundle","schema_version":1,"manifest":manifest,"modules":modules,"program":program}),
        )
    }
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let value = parse(bytes, super::MAX_MODULE_BUNDLE_BYTES)?;
        need(
            canonical(&value) == bytes,
            "MA_BUNDLE_INVALID",
            "noncanonical bundle",
        )?;
        Self::from_value(value)
    }
    fn from_value(value: Value) -> Result<Self> {
        exact(
            &value,
            &["domain", "schema_version", "manifest", "modules", "program"],
        )?;
        need(
            value["domain"] == "clickstack.module-bundle" && value["schema_version"] == 1,
            "MA_BUNDLE_INVALID",
            "bundle schema",
        )?;
        need(
            assemble(&value["manifest"], &value["modules"])? == value["program"],
            "MA_BUNDLE_INVALID",
            "assembled program differs",
        )?;
        VerifiedProgram::parse(&canonical(&value["program"]))
            .map_err(|d| err("MA_PROGRAM_INVALID", &d.code))?;
        let bytes = canonical(&value);
        need(
            bytes.len() <= super::MAX_MODULE_BUNDLE_BYTES,
            "MA_RESOURCE_LIMIT",
            "bundle bytes",
        )?;
        let source_root = source_root(&value["manifest"]);
        Ok(Self {
            root: crate::hex_sha256(&bytes),
            bytes,
            source_root,
            value,
        })
    }
    pub fn root(&self) -> &str {
        &self.root
    }
    pub fn source_root(&self) -> &str {
        &self.source_root
    }
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn program_bytes(&self) -> Vec<u8> {
        file_bytes(&self.value["program"])
    }
    pub fn audit(&self) -> Value {
        self.value.clone()
    }
    pub(super) fn declarations(&self) -> BTreeMap<(String, String), (String, Value)> {
        let mut out = BTreeMap::new();
        for (name, module) in self.value["modules"].as_object().expect("verified modules") {
            for section in SECTIONS {
                for item in module["body"][section].as_array().into_iter().flatten() {
                    let id = item[identity(section)]
                        .as_str()
                        .expect("verified declaration");
                    out.insert(
                        (section.to_owned(), id.to_owned()),
                        (name.clone(), item.clone()),
                    );
                }
            }
        }
        out
    }
    pub(super) fn replace(&self, replacements: &[(String, String, Value)]) -> Result<Self> {
        let mut manifest = self.value["manifest"].clone();
        let mut modules = self.value["modules"].clone();
        let declarations = self.declarations();
        for (section, id, replacement) in replacements {
            let (module, _) = declarations
                .get(&(section.clone(), id.clone()))
                .ok_or_else(|| err("MA_TARGET_DENIED", "declaration"))?;
            let items = modules[module]["body"][section]
                .as_array_mut()
                .expect("verified section");
            let item = items
                .iter_mut()
                .find(|item| item[identity(section)] == *id)
                .expect("verified target");
            *item = replacement.clone();
        }
        for pin in manifest["modules"]
            .as_array_mut()
            .expect("verified manifest")
        {
            let hash = crate::hex_sha256(&file_bytes(&modules[pin["name"].as_str().unwrap()]));
            pin["sha256"] = json!(hash);
        }
        Self::from_source(manifest, modules)
    }
}
pub(super) fn identity(section: &str) -> &'static str {
    if section == "diagnostics" {
        "code"
    } else {
        "id"
    }
}
pub(super) fn file_bytes(value: &Value) -> Vec<u8> {
    let mut b = canonical(value);
    b.push(b'\n');
    b
}
fn source_root(manifest: &Value) -> String {
    sha(
        &json!({"domain":"clickstack.module-root","schema_version":1,"manifest_sha256":crate::hex_sha256(&file_bytes(manifest)),"modules":manifest["modules"]}),
    )
}
pub(super) fn exact(value: &Value, fields: &[&str]) -> Result<()> {
    if value
        .as_object()
        .is_some_and(|o| o.len() == fields.len() && fields.iter().all(|k| o.contains_key(*k)))
    {
        return Ok(());
    }
    let missing: Vec<_> = fields.iter().filter(|k| value.get(**k).is_none()).collect();
    let unknown: Vec<_> = value
        .as_object()
        .into_iter()
        .flat_map(|o| o.keys())
        .filter(|k| !fields.contains(&k.as_str()))
        .take(32)
        .collect();
    Err(err("MA_WIRE_INVALID", "closed object")
        .detail("expected_keys", json!(fields))
        .detail("missing_keys", json!(missing))
        .detail("unknown_keys", json!(unknown))
        .detail(
            "actual_key_count",
            json!(value.as_object().map(|o| o.len())),
        ))
}
fn text(value: &Value) -> Result<&str> {
    value
        .as_str()
        .ok_or_else(|| err("MA_BUNDLE_INVALID", "string required"))
}
fn array(value: &Value) -> Result<&Vec<Value>> {
    value
        .as_array()
        .ok_or_else(|| err("MA_BUNDLE_INVALID", "array required"))
}
fn name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 96
        && value.as_bytes()[0].is_ascii_lowercase()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
}
fn relative(value: &str) -> bool {
    !value.is_empty()
        && value.split('/').all(|c| {
            !c.is_empty()
                && c != "."
                && c != ".."
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
}
// Match the existing Node linker's optional-reference truthiness. Program
// validation still rejects values that are not legal language fields/types.
fn optional_reference(value: Option<&Value>) -> Option<&Value> {
    value.filter(|v| match v {
        Value::Null => false,
        Value::Bool(v) => *v,
        Value::Number(v) => v.as_f64() != Some(0.0),
        Value::String(v) => !v.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    })
}
fn safe_numbers(value: &Value) -> Result<()> {
    match value {
        Value::Number(n) => need(
            n.as_i64()
                .is_some_and(|n| n.unsigned_abs() <= 9_007_199_254_740_991),
            "MA_BUNDLE_INVALID",
            "safe source integer",
        ),
        Value::Array(a) => {
            for v in a {
                safe_numbers(v)?;
            }
            Ok(())
        }
        Value::Object(o) => {
            for v in o.values() {
                safe_numbers(v)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
pub(super) fn assemble(manifest: &Value, modules: &Value) -> Result<Value> {
    exact(
        manifest,
        &[
            "domain",
            "schema_version",
            "language_version",
            "entry",
            "modules",
            "link_order",
        ],
    )?;
    need(
        manifest["domain"] == "clickstack.module-project"
            && manifest["schema_version"] == 1
            && [json!(1), json!(2)].contains(&manifest["language_version"]),
        "MA_BUNDLE_INVALID",
        "manifest version",
    )?;
    safe_numbers(manifest)?;
    safe_numbers(modules)?;
    need(
        file_bytes(manifest).len() <= 262_144,
        "MA_RESOURCE_LIMIT",
        "manifest bytes",
    )?;
    let pins = array(&manifest["modules"])?;
    need(
        !pins.is_empty() && pins.len() <= 64,
        "MA_RESOURCE_LIMIT",
        "module count",
    )?;
    let modules = modules
        .as_object()
        .ok_or_else(|| err("MA_BUNDLE_INVALID", "module map"))?;
    need(
        pins.len() == modules.len(),
        "MA_BUNDLE_INVALID",
        "module membership",
    )?;
    let entry = text(&manifest["entry"])?;
    let mut previous = "";
    let mut paths = BTreeSet::new();
    let mut total = 0;
    for pin in pins {
        exact(pin, &["name", "path", "sha256"])?;
        let n = text(&pin["name"])?;
        let p = text(&pin["path"])?;
        need(
            name(n) && n > previous && relative(p) && paths.insert(p),
            "MA_BUNDLE_INVALID",
            "module names/order/paths",
        )?;
        previous = n;
        let module = modules
            .get(n)
            .ok_or_else(|| err("MA_BUNDLE_INVALID", "missing module"))?;
        exact(
            module,
            &["domain", "schema_version", "name", "imports", "body"],
        )?;
        need(
            module["domain"] == "clickstack.source-module"
                && module["schema_version"] == 1
                && module["name"] == n,
            "MA_BUNDLE_INVALID",
            "module identity",
        )?;
        let b = file_bytes(module);
        total += b.len();
        need(
            b.len() <= 524_288 && total <= 2_097_152,
            "MA_RESOURCE_LIMIT",
            "module bytes",
        )?;
        need(
            pin["sha256"] == crate::hex_sha256(&b),
            "MA_BUNDLE_INVALID",
            "module hash",
        )?;
        let imports = array(&module["imports"])?;
        let mut prev = "";
        need(imports.len() <= 64, "MA_RESOURCE_LIMIT", "imports")?;
        for import in imports {
            let import = text(import)?;
            need(
                import > prev && modules.contains_key(import),
                "MA_BUNDLE_INVALID",
                "import identity/order",
            )?;
            prev = import;
        }
        need(
            module["body"].as_object().is_some_and(|b| {
                b.keys()
                    .all(|k| SECTIONS.contains(&k.as_str()) || SINGLETONS.contains(&k.as_str()))
            }),
            "MA_BUNDLE_INVALID",
            "body fields",
        )?;
    }
    fn visit(
        n: &str,
        modules: &serde_json::Map<String, Value>,
        seen: &mut BTreeSet<String>,
        active: &mut BTreeSet<String>,
    ) -> Result<()> {
        need(!active.contains(n), "MA_BUNDLE_INVALID", "import cycle")?;
        if seen.contains(n) {
            return Ok(());
        }
        active.insert(n.to_owned());
        let module = modules
            .get(n)
            .ok_or_else(|| err("MA_BUNDLE_INVALID", "entry"))?;
        for import in array(&module["imports"])? {
            visit(text(import)?, modules, seen, active)?;
        }
        active.remove(n);
        seen.insert(n.to_owned());
        Ok(())
    }
    let mut seen = BTreeSet::new();
    visit(entry, modules, &mut seen, &mut BTreeSet::new())?;
    need(
        seen.len() == modules.len(),
        "MA_BUNDLE_INVALID",
        "unreachable module",
    )?;
    let mut program = serde_json::Map::new();
    let mut owners = BTreeMap::new();
    let mut symbols = BTreeMap::<(String, String), String>::new();
    let mut values = BTreeMap::<(String, String), Value>::new();
    for (n, module) in modules {
        for (section, value) in module["body"].as_object().unwrap() {
            if SINGLETONS.contains(&section.as_str()) {
                need(
                    (section == "state" || n == entry) && !program.contains_key(section),
                    "MA_BUNDLE_INVALID",
                    "singleton owner",
                )?;
                program.insert(section.clone(), value.clone());
                owners.insert(section.clone(), n.clone());
            } else {
                for declaration in array(value)? {
                    let id = text(&declaration[identity(section)])?;
                    let key = (section.clone(), id.to_owned());
                    need(
                        symbols.insert(key.clone(), n.clone()).is_none(),
                        "MA_BUNDLE_INVALID",
                        "duplicate declaration",
                    )?;
                    values.insert(key, declaration.clone());
                }
            }
        }
    }
    need(
        SINGLETONS.iter().all(|k| program.contains_key(*k)),
        "MA_BUNDLE_INVALID",
        "missing singleton",
    )?;
    exact(&manifest["link_order"], &SECTIONS)?;
    for section in SECTIONS {
        let order = array(&manifest["link_order"][section])?;
        let mut used = BTreeSet::new();
        let mut items = Vec::new();
        for id in order {
            let id = text(id)?;
            let key = (section.to_owned(), id.to_owned());
            need(used.insert(id), "MA_BUNDLE_INVALID", "duplicate link order")?;
            items.push(
                values
                    .get(&key)
                    .ok_or_else(|| err("MA_BUNDLE_INVALID", "link order reference"))?
                    .clone(),
            );
        }
        need(
            items.len() == values.keys().filter(|(s, _)| s == section).count(),
            "MA_BUNDLE_INVALID",
            "incomplete link order",
        )?;
        program.insert(section.to_owned(), json!(items));
    }
    need(
        program["language_version"] == manifest["language_version"],
        "MA_BUNDLE_INVALID",
        "backend version",
    )?;
    let mut resolver = Resolver {
        modules,
        symbols: &symbols,
        owners: &owners,
        program: &program,
    };
    resolver.check()?;
    let result = Value::Object(program);
    need(
        file_bytes(&result).len() <= 1_048_576,
        "MA_RESOURCE_LIMIT",
        "flat bytes",
    )?;
    Ok(result)
}
struct Resolver<'a> {
    modules: &'a serde_json::Map<String, Value>,
    symbols: &'a BTreeMap<(String, String), String>,
    owners: &'a BTreeMap<String, String>,
    program: &'a serde_json::Map<String, Value>,
}
impl Resolver<'_> {
    fn reference(&self, module: &str, section: &str, id: &Value) -> Result<()> {
        let provider = self
            .symbols
            .get(&(section.to_owned(), text(id)?.to_owned()))
            .ok_or_else(|| err("MA_BUNDLE_INVALID", "unknown reference"))?;
        need(
            provider == module
                || array(&self.modules[module]["imports"])?.contains(&json!(provider)),
            "MA_BUNDLE_INVALID",
            "missing direct import",
        )
    }
    fn walk(&self, module: &str, v: &Value) -> Result<()> {
        if let Some(o) = v.as_object() {
            if o.get("kind") == Some(&json!("const")) {
                return self.reference(module, "types", &v["type"]);
            }
            if o.get("kind") == Some(&json!("bool_to_u64")) {
                self.reference(module, "types", &v["type"])?;
            }
            for key in ["target", "path"] {
                if let Some(p) = o.get(key).and_then(Value::as_str).filter(|p| {
                    p.starts_with("state.") || key == "path" && p.starts_with("before.")
                }) {
                    let pieces: Vec<_> = p.split('.').collect();
                    need(
                        pieces.len() == 2
                            && self.program["state"]["fields"].get(pieces[1]).is_some(),
                        "MA_BUNDLE_INVALID",
                        "state path",
                    )?;
                    let provider = &self.owners["state"];
                    need(
                        provider == module
                            || array(&self.modules[module]["imports"])?.contains(&json!(provider)),
                        "MA_BUNDLE_INVALID",
                        "state import",
                    )?;
                }
            }
            for child in o.values() {
                self.walk(module, child)?;
            }
        } else if let Some(a) = v.as_array() {
            for child in a {
                self.walk(module, child)?;
            }
        }
        Ok(())
    }
    fn check(&mut self) -> Result<()> {
        for (name, module) in self.modules {
            for section in SECTIONS {
                for item in module["body"][section].as_array().into_iter().flatten() {
                    match section {
                        "types" => {
                            for t in item["fields"]
                                .as_object()
                                .into_iter()
                                .flat_map(|o| o.values())
                            {
                                self.reference(name, "types", t)?;
                            }
                            if let Some(t) = optional_reference(item.get("item_type")) {
                                self.reference(name, "types", t)?;
                            }
                        }
                        "commands" => {
                            self.reference(name, "types", &item["input"])?;
                            self.reference(name, "transactions", &item["transaction"])?;
                        }
                        "transactions" => {
                            self.reference(name, "types", &item["input"])?;
                            for (f, s) in [("command", "commands"), ("deadline", "deadlines")] {
                                if let Some(t) = optional_reference(item["trigger"].get(f)) {
                                    self.reference(name, s, t)?;
                                }
                            }
                            for step in array(&item["steps"])? {
                                for (f, s) in [
                                    ("code", "diagnostics"),
                                    ("event_type", "events"),
                                    ("deadline_id", "deadlines"),
                                ] {
                                    if let Some(t) = optional_reference(step.get(f))
                                        && (f != "code" || !BUILTINS.contains(&text(t)?))
                                    {
                                        self.reference(name, s, t)?;
                                    }
                                }
                            }
                            self.walk(name, item)?;
                        }
                        "events" => self.reference(name, "types", &item["payload"])?,
                        "deadlines" => {
                            self.reference(name, "types", &item["payload"])?;
                            self.reference(name, "transactions", &item["event_type"])?;
                        }
                        "diagnostics" => self.reference(name, "types", &item["details_type"])?,
                        "projections" => self.walk(name, item)?,
                        _ => unreachable!(),
                    }
                }
            }
        }
        let state_owner = &self.owners["state"];
        self.reference(state_owner, "types", &self.program["state"]["type"])?;
        for t in self.program["state"]["fields"]
            .as_object()
            .ok_or_else(|| err("MA_BUNDLE_INVALID", "state fields"))?
            .values()
        {
            self.reference(state_owner, "types", t)?;
        }
        for (key, t) in self.program["roles"]
            .as_object()
            .ok_or_else(|| err("MA_BUNDLE_INVALID", "roles"))?
        {
            if key != "terminal_path" {
                self.reference(&self.owners["roles"], "types", t)?;
            }
        }
        self.walk(
            &self.owners["roles"],
            &json!({"path":self.program["roles"]["terminal_path"]}),
        )?;
        for field in self.program["privacy"]["fields"]
            .as_object()
            .ok_or_else(|| err("MA_BUNDLE_INVALID", "privacy"))?
            .keys()
        {
            need(
                field.starts_with("state."),
                "MA_BUNDLE_INVALID",
                "privacy path",
            )?;
            self.walk(&self.owners["privacy"], &json!({"path":field}))?;
        }
        Ok(())
    }
}
