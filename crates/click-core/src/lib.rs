use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
#[cfg(not(target_arch = "wasm32"))]
use std::fs::File;
#[cfg(not(target_arch = "wasm32"))]
use std::io::{Read, Write};
#[cfg(not(target_arch = "wasm32"))]
use std::os::fd::OwnedFd;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(not(target_arch = "wasm32"))]
use rustix::fs::{self as rfs, AtFlags, FileType, Mode, OFlags};
#[cfg(not(target_arch = "wasm32"))]
use rustix::io::Errno;


pub mod language;
#[cfg(all(not(target_arch = "wasm32"), feature = "module-authoring-qualification"))]
pub mod module_authoring;
#[cfg(all(not(target_arch = "wasm32"), feature = "module-authoring-qualification"))]
pub mod project_graph;
#[cfg(all(not(target_arch = "wasm32"), feature = "module-authoring-qualification"))]
pub mod project_knowledge;
#[cfg(all(not(target_arch = "wasm32"), feature = "module-authoring-qualification"))]
pub mod project_authoring;
#[cfg(not(target_arch = "wasm32"))]
mod mutation;
#[cfg(not(target_arch = "wasm32"))]
pub use mutation::{CommitReceipt, RootRef, commit_graph, mutation_id};
mod type_effect;
pub use type_effect::{TYPE_PROGRAM_MAX_BYTES, TypeProofCheck, TypeProofReceipt,
    ValidatedTypeProgram, parse_validate_type_program, type_program_success_json};

const NODE_KINDS: &[&str] = &[
    "module",
    "record_type",
    "command_type",
    "error_type",
    "invariant",
];
const EDGE_ROLES: &[&str] = &[
    "contains",
    "input_type",
    "output_type",
    "error_type",
    "requires",
];
pub const MAX_GRAPH_BYTES: usize = 1_048_576;
pub const MAX_JSON_DEPTH: usize = 64;
pub const MAX_STRING_BYTES: usize = 1_024;
pub const MAX_NODES: usize = 1_024;
pub const MAX_EDGES: usize = 4_096;
#[cfg(not(target_arch = "wasm32"))]
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DirectorySyncPoint {
    Root,
    Shard,
}

#[cfg(not(target_arch = "wasm32"))]
trait DurabilitySync: Send + Sync {
    fn sync_file(&self, file: &File) -> Result<(), ClickError>;
    fn sync_directory(
        &self,
        directory: &OwnedFd,
        point: DirectorySyncPoint,
    ) -> Result<(), ClickError>;
}

#[cfg(not(target_arch = "wasm32"))]
struct OsDurabilitySync;

#[cfg(not(target_arch = "wasm32"))]
impl DurabilitySync for OsDurabilitySync {
    fn sync_file(&self, file: &File) -> Result<(), ClickError> {
        sync_file_os(file)
    }

    fn sync_directory(
        &self,
        directory: &OwnedFd,
        _point: DirectorySyncPoint,
    ) -> Result<(), ClickError> {
        sync_directory_os(directory)
    }
}

#[cfg(not(target_arch = "wasm32"))]
static OS_DURABILITY_SYNC: OsDurabilitySync = OsDurabilitySync;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ClickError {
    pub code: &'static str,
    pub message: String,
    pub details: BTreeMap<String, Value>,
}

impl ClickError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: BTreeMap::new(),
        }
    }

    fn detail(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.details.insert(key.into(), value.into());
        self
    }
}

impl fmt::Display for ClickError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for ClickError {}

#[derive(Debug, Clone, PartialEq)]
enum StrictValue {
    Null,
    Bool(bool),
    I64(i64),
    U64(u64),
    String(String),
    Array(Vec<StrictValue>),
    Object(BTreeMap<String, StrictValue>),
}

struct StrictValueVisitor;

impl<'de> Visitor<'de> for StrictValueVisitor {
    type Value = StrictValue;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("strict JSON without duplicate keys or floating-point numbers")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
        Ok(StrictValue::Bool(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
        Ok(StrictValue::I64(value))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
        Ok(StrictValue::U64(value))
    }

    fn visit_f64<E: de::Error>(self, _value: f64) -> Result<Self::Value, E> {
        Err(E::custom("NON_INTEGER_NUMBER"))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
        Ok(StrictValue::String(value.to_owned()))
    }

    fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
        Ok(StrictValue::String(value))
    }

    fn visit_none<E>(self) -> Result<Self::Value, E> {
        Ok(StrictValue::Null)
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(StrictValue::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Self::Value, A::Error> {
        let mut values = Vec::new();
        while let Some(value) = sequence.next_element()? {
            values.push(value);
        }
        Ok(StrictValue::Array(values))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut values = BTreeMap::new();
        while let Some(key) = map.next_key::<String>()? {
            if values.contains_key(&key) {
                return Err(de::Error::custom(format!("DUPLICATE_JSON_KEY:{key}")));
            }
            let value = map.next_value::<StrictValue>()?;
            values.insert(key, value);
        }
        Ok(StrictValue::Object(values))
    }
}

impl<'de> Deserialize<'de> for StrictValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(StrictValueVisitor)
    }
}

impl StrictValue {
    pub(crate) fn to_json(&self) -> Value {
        match self {
            Self::Null => Value::Null,
            Self::Bool(value) => Value::Bool(*value),
            Self::I64(value) => Value::Number((*value).into()),
            Self::U64(value) => Value::Number((*value).into()),
            Self::String(value) => Value::String(value.clone()),
            Self::Array(values) => Value::Array(values.iter().map(Self::to_json).collect()),
            Self::Object(values) => Value::Object(
                values
                    .iter()
                    .map(|(key, value)| (key.clone(), value.to_json()))
                    .collect(),
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GraphNode {
    pub logical_id: String,
    pub kind: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GraphEdge {
    pub from: String,
    pub role: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphDocument {
    pub schema_version: u64,
    pub graph_id: String,
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedGraph {
    pub document: GraphDocument,
    pub canonical_bytes: Vec<u8>,
    pub object_id: String,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ObjectReceipt {
    pub schema_version: u64,
    pub object_id: String,
    pub canonical_size: usize,
    pub path: PathBuf,
    pub existed: bool,
}

pub fn parse_validate_canonical(input: &[u8]) -> Result<ValidatedGraph, ClickError> {
    if input.len() > MAX_GRAPH_BYTES {
        return Err(resource_limit("graph_bytes", MAX_GRAPH_BYTES, input.len()));
    }
    check_json_depth(input)?;
    let strict: StrictValue = serde_json::from_slice(input).map_err(map_json_error)?;
    let document = validate_document(&strict)?;
    let canonical_bytes = serde_json::to_vec(&strict.to_json())
        .map_err(|error| ClickError::new("CANONICAL_ENCODING_FAILED", error.to_string()))?;
    let object_id = hex_sha256(&canonical_bytes);
    Ok(ValidatedGraph {
        document,
        canonical_bytes,
        object_id,
    })
}

fn map_json_error(error: serde_json::Error) -> ClickError {
    let message = error.to_string();
    let code = if message.contains("DUPLICATE_JSON_KEY") {
        "DUPLICATE_JSON_KEY"
    } else if message.contains("NON_INTEGER_NUMBER") {
        "NON_INTEGER_NUMBER"
    } else {
        "INVALID_JSON"
    };
    ClickError::new(code, message)
}

fn check_json_depth(input: &[u8]) -> Result<(), ClickError> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for byte in input {
        if in_string {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match *byte {
            b'"' => in_string = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > MAX_JSON_DEPTH {
                    return Err(resource_limit("json_depth", MAX_JSON_DEPTH, depth));
                }
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Ok(())
}

fn validate_document(value: &StrictValue) -> Result<GraphDocument, ClickError> {
    let object = as_object(value, "$")?;
    reject_unknown_fields(
        object,
        &["schema_version", "graph_id", "nodes", "edges"],
        "$",
    )?;
    let schema_version = as_u64(required(object, "schema_version", "$")?, "$.schema_version")?;
    if schema_version != 1 {
        return Err(
            ClickError::new("UNKNOWN_SCHEMA", "only schema_version 1 is supported")
                .detail("actual", schema_version),
        );
    }
    let graph_id = non_empty_string(required(object, "graph_id", "$")?, "$.graph_id")?;
    let node_values = as_array(required(object, "nodes", "$")?, "$.nodes")?;
    let edge_values = as_array(required(object, "edges", "$")?, "$.edges")?;
    if node_values.len() > MAX_NODES {
        return Err(resource_limit("nodes", MAX_NODES, node_values.len()));
    }
    if edge_values.len() > MAX_EDGES {
        return Err(resource_limit("edges", MAX_EDGES, edge_values.len()));
    }

    let mut ids = BTreeSet::new();
    let mut nodes = Vec::with_capacity(node_values.len());
    for (index, node_value) in node_values.iter().enumerate() {
        let path = format!("$.nodes[{index}]");
        let node_object = as_object(node_value, &path)?;
        reject_unknown_fields(node_object, &["logical_id", "kind", "name"], &path)?;
        let logical_id = non_empty_string(
            required(node_object, "logical_id", &path)?,
            &format!("{path}.logical_id"),
        )?;
        if !ids.insert(logical_id.clone()) {
            return Err(
                ClickError::new("DUPLICATE_LOGICAL_ID", "logical_id must be unique")
                    .detail("logical_id", logical_id),
            );
        }
        let kind = non_empty_string(
            required(node_object, "kind", &path)?,
            &format!("{path}.kind"),
        )?;
        if !NODE_KINDS.contains(&kind.as_str()) {
            return Err(
                ClickError::new("UNKNOWN_NODE_KIND", "node kind is not allowed")
                    .detail("kind", kind),
            );
        }
        let name = non_empty_string(
            required(node_object, "name", &path)?,
            &format!("{path}.name"),
        )?;
        nodes.push(GraphNode {
            logical_id,
            kind,
            name,
        });
    }

    let mut edges = Vec::with_capacity(edge_values.len());
    let mut edge_identities = BTreeSet::new();
    for (index, edge_value) in edge_values.iter().enumerate() {
        let path = format!("$.edges[{index}]");
        let edge_object = as_object(edge_value, &path)?;
        reject_unknown_fields(edge_object, &["from", "role", "to"], &path)?;
        let from = non_empty_string(
            required(edge_object, "from", &path)?,
            &format!("{path}.from"),
        )?;
        let role = non_empty_string(
            required(edge_object, "role", &path)?,
            &format!("{path}.role"),
        )?;
        let to = non_empty_string(required(edge_object, "to", &path)?, &format!("{path}.to"))?;
        if !EDGE_ROLES.contains(&role.as_str()) {
            return Err(
                ClickError::new("UNKNOWN_EDGE_ROLE", "edge role is not allowed")
                    .detail("role", role),
            );
        }
        if !ids.contains(&from) || !ids.contains(&to) {
            return Err(
                ClickError::new("DANGLING_EDGE", "every edge endpoint must resolve")
                    .detail("from", from.clone())
                    .detail("to", to.clone()),
            );
        }
        if !edge_identities.insert((from.clone(), role.clone(), to.clone())) {
            return Err(
                ClickError::new("DUPLICATE_EDGE", "edge identity must be unique")
                    .detail("from", from)
                    .detail("role", role)
                    .detail("to", to),
            );
        }
        edges.push(GraphEdge { from, role, to });
    }

    Ok(GraphDocument {
        schema_version,
        graph_id,
        nodes,
        edges,
    })
}

fn required<'a>(
    object: &'a BTreeMap<String, StrictValue>,
    key: &str,
    path: &str,
) -> Result<&'a StrictValue, ClickError> {
    object.get(key).ok_or_else(|| {
        ClickError::new("MISSING_FIELD", "required field is missing")
            .detail("path", format!("{path}.{key}"))
    })
}

fn reject_unknown_fields(
    object: &BTreeMap<String, StrictValue>,
    allowed: &[&str],
    path: &str,
) -> Result<(), ClickError> {
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(
                ClickError::new("UNKNOWN_FIELD", "unknown field is forbidden")
                    .detail("path", format!("{path}.{key}")),
            );
        }
    }
    Ok(())
}

fn as_object<'a>(
    value: &'a StrictValue,
    path: &str,
) -> Result<&'a BTreeMap<String, StrictValue>, ClickError> {
    match value {
        StrictValue::Object(object) => Ok(object),
        _ => Err(type_error(path, "object")),
    }
}

fn as_array<'a>(value: &'a StrictValue, path: &str) -> Result<&'a [StrictValue], ClickError> {
    match value {
        StrictValue::Array(values) => Ok(values),
        _ => Err(type_error(path, "array")),
    }
}

fn as_u64(value: &StrictValue, path: &str) -> Result<u64, ClickError> {
    match value {
        StrictValue::U64(value) => Ok(*value),
        StrictValue::I64(value) if *value >= 0 => Ok(*value as u64),
        _ => Err(type_error(path, "unsigned integer")),
    }
}

fn non_empty_string(value: &StrictValue, path: &str) -> Result<String, ClickError> {
    match value {
        StrictValue::String(value) if !value.is_empty() && value.len() <= MAX_STRING_BYTES => {
            Ok(value.clone())
        }
        StrictValue::String(value) if value.len() > MAX_STRING_BYTES => {
            Err(resource_limit(path, MAX_STRING_BYTES, value.len()))
        }
        _ => Err(type_error(path, "non-empty string")),
    }
}

fn resource_limit(resource: &str, limit: usize, actual: usize) -> ClickError {
    ClickError::new("RESOURCE_LIMIT_EXCEEDED", "resource budget exceeded")
        .detail("resource", resource.to_owned())
        .detail("limit", limit as u64)
        .detail("actual", actual as u64)
}

fn type_error(path: &str, expected: &str) -> ClickError {
    ClickError::new("INVALID_TYPE", "value has an invalid type")
        .detail("path", path.to_owned())
        .detail("expected", expected.to_owned())
}

fn hex_sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn validate_object_id(object_id: &str) -> Result<(), ClickError> {
    if object_id.len() != 64
        || !object_id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(ClickError::new(
            "INVALID_OBJECT_ID",
            "object id must be 64 lowercase hexadecimal characters",
        ));
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn store_object(graph: &ValidatedGraph, objects: &Path) -> Result<ObjectReceipt, ClickError> {
    store_object_with_sync(graph, objects, &OS_DURABILITY_SYNC)
}

#[cfg(not(target_arch = "wasm32"))]
fn store_object_with_sync(
    graph: &ValidatedGraph,
    objects: &Path,
    durability: &dyn DurabilitySync,
) -> Result<ObjectReceipt, ClickError> {
    let root = open_store_root(objects)?;
    store_object_at_with_sync(graph, &root, objects, durability)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn store_object_at(
    graph: &ValidatedGraph,
    objects_root: &OwnedFd,
    display_path: &Path,
) -> Result<ObjectReceipt, ClickError> {
    store_object_at_with_sync(graph, objects_root, display_path, &OS_DURABILITY_SYNC)
}

#[cfg(not(target_arch = "wasm32"))]
fn store_object_at_with_sync(
    graph: &ValidatedGraph,
    root: &OwnedFd,
    objects: &Path,
    durability: &dyn DurabilitySync,
) -> Result<ObjectReceipt, ClickError> {
    store_verified_at_with_sync(VerifiedObject::Graph(graph), root, objects, durability)
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy)]
enum ObjectKind {
    Graph,
    #[cfg(feature = "module-authoring-qualification")]
    ModuleBundle,
    #[cfg(feature = "module-authoring-qualification")]
    ProjectSource,
}

#[cfg(not(target_arch = "wasm32"))]
enum VerifiedObject<'a> {
    Graph(&'a ValidatedGraph),
    #[cfg(feature = "module-authoring-qualification")]
    ModuleBundle(&'a module_authoring::ModuleBundle),
    #[cfg(feature = "module-authoring-qualification")]
    ProjectSource(&'a project_authoring::ProjectSource),
}

#[cfg(not(target_arch = "wasm32"))]
fn store_verified_at_with_sync(
    object: VerifiedObject<'_>,
    root: &OwnedFd,
    objects: &Path,
    durability: &dyn DurabilitySync,
) -> Result<ObjectReceipt, ClickError> {
    let (object_id, bytes, kind) = match object {
        VerifiedObject::Graph(graph) => (
            graph.object_id.as_str(),
            graph.canonical_bytes.as_slice(),
            ObjectKind::Graph,
        ),
        #[cfg(feature = "module-authoring-qualification")]
        VerifiedObject::ModuleBundle(bundle) => (
            bundle.root(),
            bundle.canonical_bytes(),
            ObjectKind::ModuleBundle,
        ),
        #[cfg(feature = "module-authoring-qualification")]
        VerifiedObject::ProjectSource(source) => (source.root(), source.canonical_bytes(), ObjectKind::ProjectSource),
    };
    validate_object_id(object_id)?;
    let shard = open_store_shard_at(root, &object_id[..2], true)?;
    durability.sync_directory(root, DirectorySyncPoint::Root)?;

    if let Ok(receipt) = verify_relative(&shard, objects, object_id, Some(bytes), true, kind) {
        durability.sync_directory(&shard, DirectorySyncPoint::Shard)?;
        return Ok(receipt);
    }

    let (temporary_name, temporary_fd) = create_unique_temp(&shard, object_id)?;
    let write_result = (|| -> Result<bool, ClickError> {
        let mut file: File = temporary_fd.into();
        file.write_all(bytes).map_err(io_error)?;
        durability.sync_file(&file)?;
        drop(file);
        let existed = match rfs::linkat(
            &shard,
            temporary_name.as_str(),
            &shard,
            &object_id[2..],
            AtFlags::empty(),
        ) {
            Ok(()) => false,
            Err(Errno::EXIST) => true,
            Err(error) => return Err(rustix_error(error)),
        };
        rfs::unlinkat(&shard, temporary_name.as_str(), AtFlags::empty()).map_err(rustix_error)?;
        durability.sync_directory(&shard, DirectorySyncPoint::Shard)?;
        Ok(existed)
    })();
    if write_result.is_err() {
        let _ = rfs::unlinkat(&shard, temporary_name.as_str(), AtFlags::empty());
    }
    let existed = write_result?;
    verify_relative(&shard, objects, object_id, Some(bytes), existed, kind)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn verify_object(object_id: &str, objects: &Path) -> Result<ObjectReceipt, ClickError> {
    validate_object_id(object_id)?;
    let root = open_store_root(objects)?;
    verify_object_at(object_id, &root, objects)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn verify_object_at(
    object_id: &str,
    objects_root: &OwnedFd,
    display_path: &Path,
) -> Result<ObjectReceipt, ClickError> {
    validate_object_id(object_id)?;
    let shard = open_store_shard_at(objects_root, &object_id[..2], false)?;
    verify_relative(
        &shard,
        display_path,
        object_id,
        None,
        true,
        ObjectKind::Graph,
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn verify_relative(
    shard: &OwnedFd,
    objects: &Path,
    object_id: &str,
    expected_bytes: Option<&[u8]>,
    existed: bool,
    kind: ObjectKind,
) -> Result<ObjectReceipt, ClickError> {
    let fd = rfs::openat(
        shard,
        &object_id[2..],
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(rustix_path_error)?;
    let stat = rfs::fstat(&fd).map_err(rustix_error)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err(ClickError::new(
            "UNSAFE_OBJECT_PATH",
            "stored object must be a regular file",
        ));
    }
    let limit = match kind {
        ObjectKind::Graph => MAX_GRAPH_BYTES,
        #[cfg(feature = "module-authoring-qualification")]
        ObjectKind::ModuleBundle => module_authoring::MAX_MODULE_BUNDLE_BYTES,
        #[cfg(feature = "module-authoring-qualification")]
        ObjectKind::ProjectSource => project_authoring::MAX_PROJECT_SOURCE_BYTES,
    };
    let bytes = read_limited(File::from(fd), limit)?;
    let actual = hex_sha256(&bytes);
    if actual != object_id {
        return Err(ClickError::new(
            "HASH_MISMATCH",
            "stored object digest does not match object id",
        )
        .detail("expected", object_id.to_owned())
        .detail("actual", actual));
    }
    if let Some(expected) = expected_bytes
        && bytes != expected
    {
        return Err(ClickError::new(
            "HASH_MISMATCH",
            "existing object differs from canonical bytes",
        ));
    }
    let schema_version = match kind {
        ObjectKind::Graph => {
            let graph = parse_validate_canonical(&bytes)?;
            if graph.canonical_bytes != bytes {
                return Err(ClickError::new(
                    "NON_CANONICAL_OBJECT",
                    "stored bytes are not canonical ClickGraph encoding",
                ));
            }
            graph.document.schema_version
        }
        #[cfg(feature = "module-authoring-qualification")]
        ObjectKind::ModuleBundle => {
            module_authoring::ModuleBundle::parse(&bytes)?;
            1
        }
        #[cfg(feature = "module-authoring-qualification")]
        ObjectKind::ProjectSource => {
            project_authoring::ProjectSource::parse_stored(&bytes).map_err(|e| ClickError::new(e.code, e.detail))?;
            2
        }
    };
    Ok(ObjectReceipt {
        schema_version,
        object_id: object_id.to_owned(),
        canonical_size: bytes.len(),
        path: objects.join(&object_id[..2]).join(&object_id[2..]),
        existed,
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn open_store_root(objects: &Path) -> Result<OwnedFd, ClickError> {
    rfs::open(
        objects,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(rustix_path_error)
}

#[cfg(not(target_arch = "wasm32"))]
fn open_store_shard_at(
    root: &OwnedFd,
    shard_name: &str,
    create: bool,
) -> Result<OwnedFd, ClickError> {
    if create {
        match rfs::mkdirat(root, shard_name, Mode::from_raw_mode(0o700)) {
            Ok(()) | Err(Errno::EXIST) => {}
            Err(error) => return Err(rustix_path_error(error)),
        }
    }
    let shard = rfs::openat(
        root,
        shard_name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(rustix_path_error)?;
    Ok(shard)
}

#[cfg(not(target_arch = "wasm32"))]
fn create_unique_temp(shard: &OwnedFd, object_id: &str) -> Result<(String, OwnedFd), ClickError> {
    let epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| ClickError::new("IO_ERROR", error.to_string()))?
        .as_nanos();
    for _ in 0..32 {
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let name = format!(
            ".{object_id}.{}.{}.{}.tmp",
            std::process::id(),
            epoch,
            sequence
        );
        match rfs::openat(
            shard,
            name.as_str(),
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        ) {
            Ok(fd) => return Ok((name, fd)),
            Err(Errno::EXIST) => continue,
            Err(error) => return Err(rustix_path_error(error)),
        }
    }
    Err(ClickError::new(
        "IO_ERROR",
        "could not allocate a unique temporary object",
    ))
}

#[cfg(not(target_arch = "wasm32"))]
fn read_limited(file: File, limit: usize) -> Result<Vec<u8>, ClickError> {
    let mut bytes = Vec::new();
    file.take((limit + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.len() > limit {
        return Err(resource_limit("stored_object_bytes", limit, bytes.len()));
    }
    Ok(bytes)
}

#[cfg(not(target_arch = "wasm32"))]
fn sync_file_os(file: &File) -> Result<(), ClickError> {
    #[cfg(target_vendor = "apple")]
    {
        rfs::fcntl_fullfsync(file).map_err(rustix_error)
    }
    #[cfg(not(target_vendor = "apple"))]
    {
        rfs::fsync(file).map_err(rustix_error)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn sync_directory_os(directory: &OwnedFd) -> Result<(), ClickError> {
    rfs::fsync(directory).map_err(rustix_error)
}

#[cfg(not(target_arch = "wasm32"))]
fn rustix_path_error(error: Errno) -> ClickError {
    if matches!(error, Errno::LOOP | Errno::NOTDIR) {
        ClickError::new(
            "UNSAFE_OBJECT_PATH",
            "symbolic links and non-directory path components are forbidden",
        )
    } else {
        rustix_error(error)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn rustix_error(error: Errno) -> ClickError {
    ClickError::new("IO_ERROR", error.to_string()).detail("errno", error.raw_os_error() as i64)
}

#[cfg(not(target_arch = "wasm32"))]
fn io_error(error: std::io::Error) -> ClickError {
    ClickError::new("IO_ERROR", error.to_string()).detail("kind", format!("{:?}", error.kind()))
}

pub fn success_json(graph: &ValidatedGraph) -> Value {
    json!({
        "ok": true,
        "schema_version": graph.document.schema_version,
        "object_id": graph.object_id,
        "canonical_size": graph.canonical_bytes.len()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::Duration;
    use tempfile::tempdir;

    const MINIMAL: &str = r#"{"schema_version":1,"graph_id":"g","nodes":[{"logical_id":"m","kind":"module","name":"M"}],"edges":[]}"#;

    fn error_code(input: &str) -> &'static str {
        parse_validate_canonical(input.as_bytes()).unwrap_err().code
    }

    #[test]
    fn object_key_order_is_canonical() {
        let first = parse_validate_canonical(MINIMAL.as_bytes()).unwrap();
        let second = parse_validate_canonical(br#"{"nodes":[{"name":"M","kind":"module","logical_id":"m"}],"edges":[],"graph_id":"g","schema_version":1}"#).unwrap();
        assert_eq!(first.canonical_bytes, second.canonical_bytes);
        assert_eq!(first.object_id, second.object_id);
    }

    #[test]
    fn rejects_duplicate_json_key() {
        assert_eq!(
            error_code(
                r#"{"schema_version":1,"schema_version":1,"graph_id":"g","nodes":[],"edges":[]}"#
            ),
            "DUPLICATE_JSON_KEY"
        );
    }

    #[test]
    fn rejects_non_integer_number() {
        assert_eq!(
            error_code(r#"{"schema_version":1.0,"graph_id":"g","nodes":[],"edges":[]}"#),
            "NON_INTEGER_NUMBER"
        );
    }

    #[test]
    fn rejects_unknown_field_kind_role_duplicate_and_dangling() {
        assert_eq!(
            error_code(r#"{"schema_version":1,"graph_id":"g","extra":true,"nodes":[],"edges":[]}"#),
            "UNKNOWN_FIELD"
        );
        assert_eq!(
            error_code(r#"{"schema_version":2,"graph_id":"g","nodes":[],"edges":[]}"#),
            "UNKNOWN_SCHEMA"
        );
        assert_eq!(
            error_code(
                r#"{"schema_version":1,"graph_id":"g","nodes":[{"logical_id":"x","kind":"bad","name":"X"}],"edges":[]}"#
            ),
            "UNKNOWN_NODE_KIND"
        );
        assert_eq!(
            error_code(
                r#"{"schema_version":1,"graph_id":"g","nodes":[{"logical_id":"x","kind":"module","name":"X"}],"edges":[{"from":"x","role":"bad","to":"x"}]}"#
            ),
            "UNKNOWN_EDGE_ROLE"
        );
        assert_eq!(
            error_code(
                r#"{"schema_version":1,"graph_id":"g","nodes":[{"logical_id":"x","kind":"module","name":"X"},{"logical_id":"x","kind":"module","name":"Y"}],"edges":[]}"#
            ),
            "DUPLICATE_LOGICAL_ID"
        );
        assert_eq!(
            error_code(
                r#"{"schema_version":1,"graph_id":"g","nodes":[{"logical_id":"x","kind":"module","name":"X"}],"edges":[{"from":"x","role":"contains","to":"y"}]}"#
            ),
            "DANGLING_EDGE"
        );
        assert_eq!(
            error_code(
                r#"{"schema_version":1,"graph_id":"g","nodes":[{"logical_id":"a","kind":"module","name":"A"},{"logical_id":"b","kind":"module","name":"B"}],"edges":[{"from":"a","role":"contains","to":"b"},{"from":"a","role":"contains","to":"b"}]}"#
            ),
            "DUPLICATE_EDGE"
        );
    }

    fn graph_with_counts(node_count: usize, edge_count: usize) -> Vec<u8> {
        let nodes: Vec<Value> = (0..node_count)
            .map(|index| json!({"logical_id": format!("n{index}"), "kind": "module", "name": "N"}))
            .collect();
        let roles = [
            "contains",
            "input_type",
            "output_type",
            "error_type",
            "requires",
        ];
        let edges: Vec<Value> = (0..edge_count)
            .map(|index| {
                json!({
                    "from": format!("n{}", index / roles.len() + 1),
                    "role": roles[index % roles.len()],
                    "to": "n0"
                })
            })
            .collect();
        serde_json::to_vec(
            &json!({"schema_version": 1, "graph_id": "g", "nodes": nodes, "edges": edges}),
        )
        .unwrap()
    }

    #[test]
    fn resource_limits_accept_boundary_and_reject_excess() {
        let mut exact_bytes = MINIMAL.as_bytes().to_vec();
        exact_bytes.resize(MAX_GRAPH_BYTES, b' ');
        parse_validate_canonical(&exact_bytes).unwrap();
        exact_bytes.push(b' ');
        assert_eq!(
            parse_validate_canonical(&exact_bytes).unwrap_err().code,
            "RESOURCE_LIMIT_EXCEEDED"
        );

        let exact_string = "x".repeat(MAX_STRING_BYTES);
        let exact_string_graph =
            format!(r#"{{"schema_version":1,"graph_id":"{exact_string}","nodes":[],"edges":[]}}"#);
        parse_validate_canonical(exact_string_graph.as_bytes()).unwrap();
        let excess_string = "x".repeat(MAX_STRING_BYTES + 1);
        let excess_string_graph =
            format!(r#"{{"schema_version":1,"graph_id":"{excess_string}","nodes":[],"edges":[]}}"#);
        assert_eq!(
            parse_validate_canonical(excess_string_graph.as_bytes())
                .unwrap_err()
                .code,
            "RESOURCE_LIMIT_EXCEEDED"
        );

        parse_validate_canonical(&graph_with_counts(MAX_NODES, 0)).unwrap();
        assert_eq!(
            parse_validate_canonical(&graph_with_counts(MAX_NODES + 1, 0))
                .unwrap_err()
                .code,
            "RESOURCE_LIMIT_EXCEEDED"
        );
        parse_validate_canonical(&graph_with_counts(MAX_NODES, MAX_EDGES)).unwrap();
        assert_eq!(
            parse_validate_canonical(&graph_with_counts(MAX_NODES, MAX_EDGES + 1))
                .unwrap_err()
                .code,
            "RESOURCE_LIMIT_EXCEEDED"
        );

        let exact_depth = format!(
            "{}0{}",
            "[".repeat(MAX_JSON_DEPTH),
            "]".repeat(MAX_JSON_DEPTH)
        );
        check_json_depth(exact_depth.as_bytes()).unwrap();
        let excess_depth = format!(
            "{}0{}",
            "[".repeat(MAX_JSON_DEPTH + 1),
            "]".repeat(MAX_JSON_DEPTH + 1)
        );
        assert_eq!(
            check_json_depth(excess_depth.as_bytes()).unwrap_err().code,
            "RESOURCE_LIMIT_EXCEEDED"
        );
        assert_eq!(
            parse_validate_canonical(excess_depth.as_bytes())
                .unwrap_err()
                .code,
            "RESOURCE_LIMIT_EXCEEDED"
        );
    }

    #[test]
    fn store_is_immutable_and_verify_detects_corruption() {
        let directory = tempdir().unwrap();
        let graph = parse_validate_canonical(MINIMAL.as_bytes()).unwrap();
        let first = store_object(&graph, directory.path()).unwrap();
        assert!(!first.existed);
        let second = store_object(&graph, directory.path()).unwrap();
        assert!(second.existed);
        verify_object(&graph.object_id, directory.path()).unwrap();
        fs::write(&first.path, b"corrupt").unwrap();
        assert_eq!(
            verify_object(&graph.object_id, directory.path())
                .unwrap_err()
                .code,
            "HASH_MISMATCH"
        );
        assert_eq!(
            store_object(&graph, directory.path()).unwrap_err().code,
            "HASH_MISMATCH"
        );
    }

    #[test]
    fn object_id_rejects_path_traversal() {
        let directory = tempdir().unwrap();
        assert_eq!(
            verify_object("../../etc/passwd", directory.path())
                .unwrap_err()
                .code,
            "INVALID_OBJECT_ID"
        );
    }

    #[test]
    fn verify_missing_store_is_read_only() {
        let directory = tempdir().unwrap();
        let objects = directory.path().join("absent");
        let object_id = "0".repeat(64);
        assert_eq!(
            verify_object(&object_id, &objects).unwrap_err().code,
            "IO_ERROR"
        );
        assert!(!objects.exists());
    }

    #[test]
    fn store_requires_preexisting_root() {
        let graph = parse_validate_canonical(MINIMAL.as_bytes()).unwrap();
        let directory = tempdir().unwrap();
        let objects = directory.path().join("not-provisioned");
        assert_eq!(store_object(&graph, &objects).unwrap_err().code, "IO_ERROR");
        assert!(!objects.exists());
    }

    #[cfg(unix)]
    #[test]
    fn store_rejects_symlink_shard_and_final_object() {
        use std::os::unix::fs::symlink;

        let graph = parse_validate_canonical(MINIMAL.as_bytes()).unwrap();
        let directory = tempdir().unwrap();
        let objects = directory.path().join("objects");
        let outside = directory.path().join("outside");
        fs::create_dir_all(&objects).unwrap();
        fs::create_dir_all(&outside).unwrap();
        let root_symlink = directory.path().join("root-symlink");
        symlink(&outside, &root_symlink).unwrap();
        assert_eq!(
            store_object(&graph, &root_symlink).unwrap_err().code,
            "UNSAFE_OBJECT_PATH"
        );
        symlink(&outside, objects.join(&graph.object_id[..2])).unwrap();
        assert_eq!(
            store_object(&graph, &objects).unwrap_err().code,
            "UNSAFE_OBJECT_PATH"
        );
        assert!(!outside.join(&graph.object_id[2..]).exists());

        fs::remove_file(objects.join(&graph.object_id[..2])).unwrap();
        let shard = objects.join(&graph.object_id[..2]);
        fs::create_dir(&shard).unwrap();
        let outside_file = outside.join("object");
        fs::write(&outside_file, &graph.canonical_bytes).unwrap();
        symlink(&outside_file, shard.join(&graph.object_id[2..])).unwrap();
        assert_eq!(
            store_object(&graph, &objects).unwrap_err().code,
            "UNSAFE_OBJECT_PATH"
        );
        assert_eq!(
            verify_object(&graph.object_id, &objects).unwrap_err().code,
            "UNSAFE_OBJECT_PATH"
        );
    }

    #[cfg(unix)]
    #[test]
    fn verify_rejects_fifo_and_directory_without_blocking() {
        use std::process::Command;
        use std::sync::mpsc;
        use std::time::Duration;

        let graph = parse_validate_canonical(MINIMAL.as_bytes()).unwrap();
        let directory = tempdir().unwrap();
        let shard = directory.path().join(&graph.object_id[..2]);
        fs::create_dir(&shard).unwrap();
        let final_path = shard.join(&graph.object_id[2..]);
        assert!(
            Command::new("mkfifo")
                .arg(&final_path)
                .status()
                .unwrap()
                .success()
        );

        let (sender, receiver) = mpsc::channel();
        let object_id = graph.object_id.clone();
        let objects = directory.path().to_owned();
        std::thread::spawn(move || {
            let _ = sender.send(verify_object(&object_id, &objects));
        });
        let result = receiver
            .recv_timeout(Duration::from_secs(1))
            .expect("FIFO verification must not block");
        assert_eq!(result.unwrap_err().code, "UNSAFE_OBJECT_PATH");

        fs::remove_file(&final_path).unwrap();
        fs::create_dir(&final_path).unwrap();
        assert_eq!(
            verify_object(&graph.object_id, directory.path())
                .unwrap_err()
                .code,
            "UNSAFE_OBJECT_PATH"
        );
    }

    #[test]
    fn stale_temp_file_does_not_block_publish() {
        let graph = parse_validate_canonical(MINIMAL.as_bytes()).unwrap();
        let directory = tempdir().unwrap();
        let shard = directory.path().join(&graph.object_id[..2]);
        fs::create_dir_all(&shard).unwrap();
        fs::write(
            shard.join(format!(
                ".{}.{}.0.0.tmp",
                graph.object_id,
                std::process::id()
            )),
            b"stale",
        )
        .unwrap();
        store_object(&graph, directory.path()).unwrap();
        verify_object(&graph.object_id, directory.path()).unwrap();
    }

    #[test]
    fn concurrent_publish_is_idempotent() {
        let graph = Arc::new(parse_validate_canonical(MINIMAL.as_bytes()).unwrap());
        let directory = tempdir().unwrap();
        let objects = Arc::new(directory.path().to_owned());
        let workers: Vec<_> = (0..8)
            .map(|_| {
                let graph = Arc::clone(&graph);
                let objects = Arc::clone(&objects);
                std::thread::spawn(move || store_object(&graph, &objects).unwrap())
            })
            .collect();
        let receipts: Vec<_> = workers
            .into_iter()
            .map(|worker| worker.join().unwrap())
            .collect();
        assert_eq!(
            receipts.iter().filter(|receipt| !receipt.existed).count(),
            1
        );
        verify_object(&graph.object_id, &objects).unwrap();
    }

    struct BlockingFirstSync {
        point: DirectorySyncPoint,
        blocked: std::sync::atomic::AtomicBool,
        entered: Mutex<mpsc::Sender<()>>,
        release: Mutex<mpsc::Receiver<()>>,
    }

    impl DurabilitySync for BlockingFirstSync {
        fn sync_file(&self, file: &File) -> Result<(), ClickError> {
            sync_file_os(file)
        }

        fn sync_directory(
            &self,
            directory: &OwnedFd,
            point: DirectorySyncPoint,
        ) -> Result<(), ClickError> {
            if point == self.point && !self.blocked.swap(true, Ordering::SeqCst) {
                self.entered.lock().unwrap().send(()).unwrap();
                self.release.lock().unwrap().recv().unwrap();
            }
            sync_directory_os(directory)
        }
    }

    fn assert_second_writer_self_syncs(blocked_point: DirectorySyncPoint) {
        let graph = Arc::new(parse_validate_canonical(MINIMAL.as_bytes()).unwrap());
        let directory = tempdir().unwrap();
        let objects = Arc::new(directory.path().to_owned());
        let (entered_sender, entered_receiver) = mpsc::channel();
        let (release_sender, release_receiver) = mpsc::channel();
        let sync = Arc::new(BlockingFirstSync {
            point: blocked_point,
            blocked: std::sync::atomic::AtomicBool::new(false),
            entered: Mutex::new(entered_sender),
            release: Mutex::new(release_receiver),
        });

        let first = {
            let graph = Arc::clone(&graph);
            let objects = Arc::clone(&objects);
            let sync = Arc::clone(&sync);
            std::thread::spawn(move || store_object_with_sync(&graph, &objects, sync.as_ref()))
        };
        entered_receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("first writer must reach blocked sync point");

        let (second_sender, second_receiver) = mpsc::channel();
        let second = {
            let graph = Arc::clone(&graph);
            let objects = Arc::clone(&objects);
            let sync = Arc::clone(&sync);
            std::thread::spawn(move || {
                let result = store_object_with_sync(&graph, &objects, sync.as_ref());
                second_sender.send(result).unwrap();
            })
        };
        let second_result = second_receiver
            .recv_timeout(Duration::from_secs(2))
            .expect("second writer must complete its own durability sync");
        release_sender.send(()).unwrap();
        second_result.unwrap();
        second.join().unwrap();
        first.join().unwrap().unwrap();
    }

    #[test]
    fn every_writer_self_syncs_root_and_observed_object() {
        assert_second_writer_self_syncs(DirectorySyncPoint::Root);
        assert_second_writer_self_syncs(DirectorySyncPoint::Shard);
    }
}
