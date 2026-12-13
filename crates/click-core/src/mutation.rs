use super::{
    ClickError, ValidatedGraph, hex_sha256, rustix_error, rustix_path_error, store_object_at,
    sync_directory_os, sync_file_os, validate_object_id, verify_object_at,
};
use rustix::fs::{self as rfs, AtFlags, FileType, FlockOperation, Mode, OFlags};
use rustix::io::Errno;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const ROOT_DOMAIN: &str = "clickstack.root-ref";
const INTENT_DOMAIN: &str = "clickstack.mutation.intent";
const RECEIPT_DOMAIN: &str = "clickstack.mutation.receipt";
const CHECKER_VERSION: &str = "clickstruct-v1";
const PROOF_LEVEL: &str = "STRUCTURAL_ONLY";
const MAX_STATE_BYTES: usize = 16 * 1024;
#[cfg(feature = "module-authoring-qualification")]
mod project;
#[cfg(feature = "module-authoring-qualification")]
pub(crate) use project::{
    commit_project, open_project_repository, read_project_receipt, read_project_repository,
};

#[derive(Debug)]
enum RootProfile {
    Legacy,
    #[cfg(feature = "module-authoring-qualification")]
    Project(String),
}
impl RootProfile {
    fn receipt_limit(&self) -> usize {
        match self {
            Self::Legacy => MAX_STATE_BYTES,
            #[cfg(feature = "module-authoring-qualification")]
            Self::Project(_) => 294_912,
        }
    }
    fn encode_root(&self, root: &RootRef) -> Result<Vec<u8>, ClickError> {
        let value = match self {
            Self::Legacy => serde_json::to_value(RootFile { domain: ROOT_DOMAIN.into(), root: root.clone(), schema_version: 1 }),
            #[cfg(feature = "module-authoring-qualification")]
            Self::Project(id) => Ok(serde_json::json!({"domain":"clickstack.project-root-ref", "schema_version":2, "project_id":id,"root":root})),
        }.map_err(|e| ClickError::new("CANONICAL_ENCODING_FAILED", e.to_string()))?;
        let mut bytes = serde_json::to_vec(&value)
            .map_err(|e| ClickError::new("CANONICAL_ENCODING_FAILED", e.to_string()))?;
        bytes.push(b'\n');
        Ok(bytes)
    }
    fn validate_receipt(&self, body: &ReceiptBody) -> Result<(), ClickError> {
        match self {
            Self::Legacy => validate_receipt_shape(body),
            #[cfg(feature = "module-authoring-qualification")]
            Self::Project(id) => project::validate_receipt(body, id),
        }
    }
}
static MUTATION_TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum RootRef {
    #[serde(rename = "ABSENT")]
    Absent,
    #[serde(rename = "HASH")]
    Hash { value: String },
}

impl RootRef {
    pub fn parse(value: &str) -> Result<Self, ClickError> {
        if value == "ABSENT" {
            return Ok(Self::Absent);
        }
        validate_object_id(value).map_err(|_| {
            ClickError::new(
                "INVALID_EXPECTED_ROOT",
                "expected root must be ABSENT or 64 lowercase hexadecimal characters",
            )
        })?;
        Ok(Self::Hash {
            value: value.to_owned(),
        })
    }

    fn validate(&self) -> Result<(), ClickError> {
        if let Self::Hash { value } = self {
            validate_object_id(value)?;
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
struct MutationIntent<'a> {
    candidate_root: RootRef,
    domain: &'static str,
    expected_root: &'a RootRef,
    schema_version: u64,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct RootFile {
    domain: String,
    root: RootRef,
    schema_version: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ProofCheck {
    id: String,
    result: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ReceiptBody {
    candidate_root: RootRef,
    checker_version: String,
    checks: Vec<ProofCheck>,
    domain: String,
    expected_root: RootRef,
    mutation_id: String,
    proof_level: String,
    schema_version: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verification: Option<Value>,
}

/// Pins the complete authority namespace before qualification or mutation.
#[derive(Debug)]
pub(crate) struct MutationRepositoryHandle {
    #[cfg(feature = "module-authoring-qualification")]
    objects: OwnedFd,
    receipts: OwnedFd,
    state: OwnedFd,
    lock: OwnedFd,
    local_lock: std::sync::Mutex<()>,
    profile: RootProfile,
    #[cfg(feature = "module-authoring-qualification")]
    display: std::path::PathBuf,
}

#[cfg(feature = "module-authoring-qualification")]
pub(crate) fn open_mutation_repository(
    path: &Path,
) -> Result<MutationRepositoryHandle, ClickError> {
    let fd = open_directory(path)?;
    let objects = open_directory_at(&fd, "objects")?;
    open_repository_in(&fd, objects, path)
}

fn open_repository_in(
    fd: &OwnedFd,
    objects: OwnedFd,
    _path: &Path,
) -> Result<MutationRepositoryHandle, ClickError> {
    let receipts = open_directory_at(fd, "receipts")?;
    let state = open_directory_at(fd, "state")?;
    let lock = open_regular_at(&state, "lock", true)?;
    #[cfg(not(feature = "module-authoring-qualification"))]
    drop(objects);
    Ok(MutationRepositoryHandle {
        #[cfg(feature = "module-authoring-qualification")]
        objects,
        receipts,
        state,
        lock,
        local_lock: std::sync::Mutex::new(()),
        profile: RootProfile::Legacy,
        #[cfg(feature = "module-authoring-qualification")]
        display: _path.to_path_buf(),
    })
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct CommitReceipt {
    pub mutation_id: String,
    pub previous_root: RootRef,
    pub resulting_root: RootRef,
    pub receipt_id: String,
    pub replayed: bool,
    pub proof_level: &'static str,
}

enum StoredReceipt {
    Missing,
    Exact,
    Conflicting,
    Corrupt,
}

trait RootCommitIo: Send + Sync {
    fn rename_root(&self, state: &OwnedFd, temporary_name: &str) -> Result<(), ClickError>;
    fn sync_state_after_rename(&self, state: &OwnedFd) -> Result<(), ClickError>;
    fn sync_state_during_reconcile(&self, state: &OwnedFd) -> Result<(), ClickError>;
}

struct OsRootCommitIo;

impl RootCommitIo for OsRootCommitIo {
    fn rename_root(&self, state: &OwnedFd, temporary_name: &str) -> Result<(), ClickError> {
        rfs::renameat(state, temporary_name, state, "root").map_err(rustix_error)
    }

    fn sync_state_after_rename(&self, state: &OwnedFd) -> Result<(), ClickError> {
        sync_directory_os(state)
    }

    fn sync_state_during_reconcile(&self, state: &OwnedFd) -> Result<(), ClickError> {
        sync_directory_os(state)
    }
}

static OS_ROOT_COMMIT_IO: OsRootCommitIo = OsRootCommitIo;

#[derive(Clone, Copy)]
enum ReceiptSyncPoint {
    Shard,
    Root,
}

trait ReceiptDurability: Send + Sync {
    fn sync_file(&self, file: &File) -> Result<(), ClickError>;
    fn sync_directory(
        &self,
        directory: &OwnedFd,
        point: ReceiptSyncPoint,
    ) -> Result<(), ClickError>;
}

struct OsReceiptDurability;

impl ReceiptDurability for OsReceiptDurability {
    fn sync_file(&self, file: &File) -> Result<(), ClickError> {
        sync_file_os(file)
    }

    fn sync_directory(
        &self,
        directory: &OwnedFd,
        _point: ReceiptSyncPoint,
    ) -> Result<(), ClickError> {
        sync_directory_os(directory)
    }
}

static OS_RECEIPT_DURABILITY: OsReceiptDurability = OsReceiptDurability;

struct ReceiptContext<'a> {
    root: &'a OwnedFd,
    shard: &'a OwnedFd,
    name: &'a str,
    bytes: &'a [u8],
    durability: &'a dyn ReceiptDurability,
    profile: &'a RootProfile,
}

pub fn mutation_id(expected_root: &RootRef, candidate_root: &str) -> Result<String, ClickError> {
    validate_object_id(candidate_root)?;
    expected_root.validate()?;
    let intent = MutationIntent {
        candidate_root: RootRef::Hash {
            value: candidate_root.to_owned(),
        },
        domain: INTENT_DOMAIN,
        expected_root,
        schema_version: 1,
    };
    let bytes = serde_json::to_vec(&intent)
        .map_err(|error| ClickError::new("CANONICAL_ENCODING_FAILED", error.to_string()))?;
    Ok(hex_sha256(&bytes))
}

pub fn commit_graph(
    graph: &ValidatedGraph,
    repository: &Path,
    expected_root: RootRef,
    supplied_mutation_id: &str,
) -> Result<CommitReceipt, ClickError> {
    commit_graph_with_io(
        graph,
        repository,
        expected_root,
        supplied_mutation_id,
        &OS_ROOT_COMMIT_IO,
        &OS_RECEIPT_DURABILITY,
    )
}

fn commit_graph_with_io(
    graph: &ValidatedGraph,
    repository: &Path,
    expected_root: RootRef,
    supplied_mutation_id: &str,
    root_io: &dyn RootCommitIo,
    receipt_durability: &dyn ReceiptDurability,
) -> Result<CommitReceipt, ClickError> {
    expected_root.validate()?;
    validate_object_id(supplied_mutation_id).map_err(|_| {
        ClickError::new(
            "INVALID_MUTATION_ID",
            "mutation id must be 64 lowercase hexadecimal characters",
        )
    })?;
    let candidate_root = RootRef::Hash {
        value: graph.object_id.clone(),
    };
    if expected_root == candidate_root {
        return Err(ClickError::new(
            "NO_OP_MUTATION",
            "expected and candidate roots must differ",
        ));
    }
    let actual_mutation_id = mutation_id(&expected_root, &graph.object_id)?;
    if actual_mutation_id != supplied_mutation_id {
        return Err(ClickError::new(
            "INVALID_MUTATION_ID",
            "mutation id does not match canonical intent",
        )
        .detail("expected", actual_mutation_id)
        .detail("actual", supplied_mutation_id.to_owned()));
    }

    // Retain legacy preflight and object-before-receipts/state error ordering.
    let repository_fd = open_directory(repository)?;
    let objects = open_directory_at(&repository_fd, "objects")?;
    let objects_display = repository.join("objects");
    store_object_at(graph, &objects, &objects_display)?;
    verify_object_at(&graph.object_id, &objects, &objects_display)?;
    let repository = open_repository_in(&repository_fd, objects, repository)?;
    let body = expected_receipt(&expected_root, &graph.object_id, supplied_mutation_id);
    commit_prepared(&repository, body, PROOF_LEVEL, root_io, receipt_durability)
}

// Every object kind shares this receipt-before-root CAS and reconciliation path.
fn commit_prepared(
    repository: &MutationRepositoryHandle,
    body: ReceiptBody,
    proof_level: &'static str,
    root_io: &dyn RootCommitIo,
    receipt_durability: &dyn ReceiptDurability,
) -> Result<CommitReceipt, ClickError> {
    let expected_root = body.expected_root.clone();
    let candidate_root = body.candidate_root.clone();
    let supplied_mutation_id = body.mutation_id.as_str();
    let receipts_fd = &repository.receipts;
    let state_fd = &repository.state;
    let _local_lock = repository
        .local_lock
        .lock()
        .map_err(|_| ClickError::new("IO_ERROR", "repository lock poisoned"))?;
    rfs::flock(&repository.lock, FlockOperation::LockExclusive).map_err(rustix_error)?;
    // Drop guard releases even when validation, publication, or reconciliation fails.
    struct Unlock<'a>(&'a OwnedFd);
    impl Drop for Unlock<'_> {
        fn drop(&mut self) {
            let _ = rfs::flock(self.0, FlockOperation::Unlock);
        }
    }
    let _unlock = Unlock(&repository.lock);
    let receipt_bytes = serde_json::to_vec(&body)
        .map_err(|error| ClickError::new("CANONICAL_ENCODING_FAILED", error.to_string()))?;
    let receipt_id = hex_sha256(&receipt_bytes);
    let (receipt_shard, receipt_name) = receipt_location(receipts_fd, supplied_mutation_id)?;
    let stored_receipt = classify_receipt(
        &receipt_shard,
        &receipt_name,
        &receipt_bytes,
        &repository.profile,
    )?;
    let current_root = read_root_profile(state_fd, &repository.profile)?;

    if matches!(
        stored_receipt,
        StoredReceipt::Conflicting | StoredReceipt::Corrupt
    ) {
        return Err(receipt_integrity_error(stored_receipt));
    }

    if current_root == expected_root {
        if matches!(stored_receipt, StoredReceipt::Missing) {
            persist_receipt(
                receipts_fd,
                &receipt_shard,
                &receipt_name,
                &receipt_bytes,
                receipt_durability,
                &repository.profile,
            )?;
        } else {
            observe_exact_receipt(
                receipts_fd,
                &receipt_shard,
                &receipt_name,
                &receipt_bytes,
                receipt_durability,
                &repository.profile,
            )?;
        }
        let receipt_context = ReceiptContext {
            root: receipts_fd,
            shard: &receipt_shard,
            name: &receipt_name,
            bytes: &receipt_bytes,
            durability: receipt_durability,
            profile: &repository.profile,
        };
        replace_root(state_fd, &candidate_root, &receipt_context, root_io)?;
        return Ok(CommitReceipt {
            mutation_id: supplied_mutation_id.to_owned(),
            previous_root: expected_root,
            resulting_root: candidate_root,
            receipt_id,
            replayed: false,
            proof_level,
        });
    }

    if current_root == candidate_root {
        if matches!(stored_receipt, StoredReceipt::Missing) {
            return Err(ClickError::new(
                "ROOT_RECEIPT_MISMATCH",
                "candidate root is current but its exact receipt is missing",
            ));
        }
        observe_exact_receipt(
            receipts_fd,
            &receipt_shard,
            &receipt_name,
            &receipt_bytes,
            receipt_durability,
            &repository.profile,
        )?;
        sync_directory_os(state_fd)?;
        return Ok(CommitReceipt {
            mutation_id: supplied_mutation_id.to_owned(),
            previous_root: expected_root,
            resulting_root: candidate_root,
            receipt_id,
            replayed: true,
            proof_level,
        });
    }

    Err(ClickError::new(
        "STALE_ROOT",
        "current root differs from expected root",
    ))
}

fn expected_receipt(expected: &RootRef, candidate: &str, mutation_id: &str) -> ReceiptBody {
    ReceiptBody {
        candidate_root: RootRef::Hash {
            value: candidate.to_owned(),
        },
        checker_version: CHECKER_VERSION.to_owned(),
        checks: [
            "clickgraph.parse",
            "clickgraph.schema",
            "clickgraph.canonical",
            "object.persisted",
        ]
        .into_iter()
        .map(|id| ProofCheck {
            id: id.to_owned(),
            result: "PASS".to_owned(),
        })
        .collect(),
        domain: RECEIPT_DOMAIN.to_owned(),
        expected_root: expected.clone(),
        mutation_id: mutation_id.to_owned(),
        proof_level: PROOF_LEVEL.to_owned(),
        schema_version: 1,
        verification: None,
    }
}

#[cfg(feature = "module-authoring-qualification")]
fn module_receipt(
    expected: &RootRef,
    candidate: &str,
    verification: &Value,
    initial: bool,
) -> ReceiptBody {
    ReceiptBody {
        candidate_root: RootRef::Hash {
            value: candidate.to_owned(),
        },
        checker_version: "clickmodule-authoring-v1".to_owned(),
        checks: [
            "module.bundle",
            "module.assembly",
            "module.program",
            "module.evidence",
            "object.persisted",
        ]
        .into_iter()
        .map(|id| ProofCheck {
            id: id.to_owned(),
            result: "PASS".to_owned(),
        })
        .collect(),
        domain: "clickstack.module-mutation.receipt".to_owned(),
        expected_root: expected.clone(),
        mutation_id: crate::module_authoring::module_mutation_id(expected, candidate, verification),
        proof_level: if initial {
            "INITIAL_PROGRAM_ADMISSIBLE"
        } else {
            "MODULE_VERIFIED_CANDIDATE_COMMIT"
        }
        .to_owned(),
        schema_version: 1,
        verification: Some(verification.clone()),
    }
}

#[cfg(feature = "module-authoring-qualification")]
pub(crate) fn commit_module(
    bundle: &crate::module_authoring::ModuleBundle,
    repository: &MutationRepositoryHandle,
    expected: RootRef,
    verification: &Value,
    initial: bool,
) -> Result<CommitReceipt, ClickError> {
    expected.validate()?;
    if expected
        == (RootRef::Hash {
            value: bundle.root().to_owned(),
        })
    {
        return Err(ClickError::new(
            "NO_OP_MUTATION",
            "module candidate unchanged",
        ));
    }
    if initial != matches!(expected, RootRef::Absent) {
        return Err(ClickError::new(
            "MA_RECEIPT_INVALID",
            "initial admission requires ABSENT",
        ));
    }
    let body = module_receipt(&expected, bundle.root(), verification, initial);
    if serde_json::to_vec(&body)
        .map_err(|e| ClickError::new("CANONICAL_ENCODING_FAILED", e.to_string()))?
        .len()
        > MAX_STATE_BYTES
    {
        return Err(ClickError::new(
            "RESOURCE_LIMIT_EXCEEDED",
            "module receipt bytes",
        ));
    }
    super::store_verified_at_with_sync(
        super::VerifiedObject::ModuleBundle(bundle),
        &repository.objects,
        &repository.display.join("objects"),
        &super::OS_DURABILITY_SYNC,
    )?;
    commit_prepared(
        repository,
        body,
        if initial {
            "INITIAL_PROGRAM_ADMISSIBLE"
        } else {
            "MODULE_VERIFIED_CANDIDATE_COMMIT"
        },
        &OS_ROOT_COMMIT_IO,
        &OS_RECEIPT_DURABILITY,
    )
}

#[cfg(feature = "module-authoring-qualification")]
pub(crate) fn read_module_repository(
    repository: &MutationRepositoryHandle,
) -> Result<crate::module_authoring::ModuleBundle, ClickError> {
    let RootRef::Hash { value: root } = read_root(&repository.state)? else {
        return Err(ClickError::new("MA_ROOT_ABSENT", "no admitted module root"));
    };
    let shard = super::open_store_shard_at(&repository.objects, &root[..2], false)?;
    super::verify_relative(
        &shard,
        &repository.display.join("objects"),
        &root,
        None,
        true,
        super::ObjectKind::ModuleBundle,
    )?;
    let fd = open_regular_at(&shard, &root[2..], false)?;
    let bytes = read_bounded(
        File::from(fd),
        crate::module_authoring::MAX_MODULE_BUNDLE_BYTES,
    )?;
    if hex_sha256(&bytes) != root {
        return Err(ClickError::new(
            "HASH_MISMATCH",
            "module root changed while reading",
        ));
    }
    crate::module_authoring::ModuleBundle::parse(&bytes)
}

fn open_directory(path: &Path) -> Result<OwnedFd, ClickError> {
    rfs::open(
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(repository_path_error)
}

fn open_directory_at(parent: &OwnedFd, name: &str) -> Result<OwnedFd, ClickError> {
    rfs::openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(repository_path_error)
}

fn open_regular_at(parent: &OwnedFd, name: &str, writable: bool) -> Result<OwnedFd, ClickError> {
    let access = if writable {
        OFlags::RDWR
    } else {
        OFlags::RDONLY
    };
    let fd = rfs::openat(
        parent,
        name,
        access | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(repository_path_error)?;
    let stat = rfs::fstat(&fd).map_err(rustix_error)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err(ClickError::new(
            "UNSAFE_REPOSITORY_PATH",
            "repository authority files must be regular files",
        ));
    }
    Ok(fd)
}

fn receipt_location(
    receipts: &OwnedFd,
    mutation_id: &str,
) -> Result<(OwnedFd, String), ClickError> {
    let shard_name = &mutation_id[..2];
    match rfs::mkdirat(receipts, shard_name, Mode::from_raw_mode(0o700)) {
        Ok(()) => sync_directory_os(receipts)?,
        Err(Errno::EXIST) => {}
        Err(error) => return Err(repository_path_error(error)),
    }
    let shard = open_directory_at(receipts, shard_name)?;
    Ok((shard, mutation_id[2..].to_owned()))
}

fn classify_receipt(
    shard: &OwnedFd,
    name: &str,
    expected: &[u8],
    profile: &RootProfile,
) -> Result<StoredReceipt, ClickError> {
    let fd = match rfs::openat(
        shard,
        name,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Ok(StoredReceipt::Missing),
        Err(error) => return Err(repository_path_error(error)),
    };
    let stat = rfs::fstat(&fd).map_err(rustix_error)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Ok(StoredReceipt::Corrupt);
    }
    let bytes = match read_bounded(File::from(fd), profile.receipt_limit()) {
        Ok(bytes) => bytes,
        Err(error) if error.code == "RESOURCE_LIMIT_EXCEEDED" => {
            return Ok(StoredReceipt::Corrupt);
        }
        Err(error) => return Err(error),
    };
    if bytes == expected {
        return Ok(StoredReceipt::Exact);
    }
    let value: Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(_) => return Ok(StoredReceipt::Corrupt),
    };
    if serde_json::to_vec(&value).ok().as_deref() != Some(bytes.as_slice()) {
        return Ok(StoredReceipt::Corrupt);
    }
    let body: ReceiptBody = match serde_json::from_value(value) {
        Ok(body) => body,
        Err(_) => return Ok(StoredReceipt::Corrupt),
    };
    if serde_json::to_vec(&body).ok().as_deref() != Some(bytes.as_slice()) {
        return Ok(StoredReceipt::Corrupt);
    }
    if profile.validate_receipt(&body).is_err() {
        Ok(StoredReceipt::Corrupt)
    } else {
        Ok(StoredReceipt::Conflicting)
    }
}

fn validate_receipt_shape(body: &ReceiptBody) -> Result<(), ClickError> {
    body.candidate_root.validate()?;
    body.expected_root.validate()?;
    validate_object_id(&body.mutation_id)?;
    #[cfg(feature = "module-authoring-qualification")]
    if body.domain == "clickstack.module-mutation.receipt" {
        let RootRef::Hash { value } = &body.candidate_root else {
            return Err(ClickError::new("RECEIPT_CORRUPT", "absent candidate"));
        };
        let verification = body
            .verification
            .as_ref()
            .ok_or_else(|| ClickError::new("RECEIPT_CORRUPT", "missing module evidence"))?;
        let initial = body.proof_level == "INITIAL_PROGRAM_ADMISSIBLE";
        if *body != module_receipt(&body.expected_root, value, verification, initial)
            || initial != matches!(body.expected_root, RootRef::Absent)
        {
            return Err(ClickError::new("RECEIPT_CORRUPT", "module receipt binding"));
        }
        return Ok(());
    }
    if body.domain != RECEIPT_DOMAIN
        || body.verification.is_some()
        || body.schema_version != 1
        || body.checker_version != CHECKER_VERSION
        || body.proof_level != PROOF_LEVEL
        || body.checks
            != expected_receipt(
                &body.expected_root,
                match &body.candidate_root {
                    RootRef::Hash { value } => value,
                    RootRef::Absent => "",
                },
                &body.mutation_id,
            )
            .checks
    {
        return Err(ClickError::new(
            "RECEIPT_CORRUPT",
            "receipt schema is invalid",
        ));
    }
    if matches!(body.candidate_root, RootRef::Absent) {
        return Err(ClickError::new(
            "RECEIPT_CORRUPT",
            "candidate root cannot be absent",
        ));
    }
    Ok(())
}

fn persist_receipt(
    receipts: &OwnedFd,
    shard: &OwnedFd,
    name: &str,
    bytes: &[u8],
    durability: &dyn ReceiptDurability,
    profile: &RootProfile,
) -> Result<(), ClickError> {
    let (temporary_name, temporary_fd) = create_temp(shard, name)?;
    let result = (|| {
        let mut file = File::from(temporary_fd);
        file.write_all(bytes).map_err(super::io_error)?;
        sync_file_os(&file)?;
        drop(file);
        match rfs::linkat(shard, &temporary_name, shard, name, AtFlags::empty()) {
            Ok(()) => {}
            Err(Errno::EXIST) => {
                rfs::unlinkat(shard, &temporary_name, AtFlags::empty()).map_err(rustix_error)?;
                return observe_exact_receipt(receipts, shard, name, bytes, durability, profile);
            }
            Err(error) => return Err(rustix_error(error)),
        }
        rfs::unlinkat(shard, &temporary_name, AtFlags::empty()).map_err(rustix_error)?;
        observe_exact_receipt(receipts, shard, name, bytes, durability, profile)
    })();
    if result.is_err() {
        let _ = rfs::unlinkat(shard, &temporary_name, AtFlags::empty());
    }
    result
}

fn observe_exact_receipt(
    receipts: &OwnedFd,
    shard: &OwnedFd,
    name: &str,
    expected: &[u8],
    durability: &dyn ReceiptDurability,
    profile: &RootProfile,
) -> Result<(), ClickError> {
    let fd = rfs::openat(
        shard,
        name,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(repository_path_error)?;
    let stat = rfs::fstat(&fd).map_err(rustix_error)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err(ClickError::new(
            "RECEIPT_CORRUPT",
            "stored receipt must be a regular file",
        ));
    }
    let file = File::from(fd);
    let bytes = read_bounded(
        file.try_clone().map_err(super::io_error)?,
        profile.receipt_limit(),
    )
    .map_err(|error| {
        if error.code == "RESOURCE_LIMIT_EXCEEDED" {
            ClickError::new("RECEIPT_CORRUPT", "stored receipt exceeds its byte budget")
        } else {
            error
        }
    })?;
    if bytes != expected {
        return Err(receipt_integrity_error(classify_receipt(
            shard, name, expected, profile,
        )?));
    }
    durability.sync_file(&file)?;
    durability.sync_directory(shard, ReceiptSyncPoint::Shard)?;
    durability.sync_directory(receipts, ReceiptSyncPoint::Root)
}

fn replace_root(
    state: &OwnedFd,
    candidate: &RootRef,
    receipt: &ReceiptContext<'_>,
    root_io: &dyn RootCommitIo,
) -> Result<(), ClickError> {
    let bytes = receipt.profile.encode_root(candidate)?;
    let (temporary_name, temporary_fd) = create_temp(state, "root")?;
    let mut file = File::from(temporary_fd);
    file.write_all(&bytes).map_err(super::io_error)?;
    sync_file_os(&file)?;
    drop(file);
    if let Err(error) = root_io.rename_root(state, &temporary_name) {
        let _ = rfs::unlinkat(state, &temporary_name, AtFlags::empty());
        if reconcile_candidate(state, candidate, receipt, root_io).is_ok() {
            return Ok(());
        }
        return Err(ClickError::new(
            "COMMIT_OUTCOME_UNKNOWN",
            format!("root replacement outcome is unknown: {error}"),
        ));
    }
    if root_io.sync_state_after_rename(state).is_err() {
        if reconcile_candidate(state, candidate, receipt, root_io).is_ok() {
            return Ok(());
        }
        return Err(ClickError::new(
            "COMMIT_OUTCOME_UNKNOWN",
            "root replacement was visible but state directory durability is unknown",
        ));
    }
    Ok(())
}

fn reconcile_candidate(
    state: &OwnedFd,
    candidate: &RootRef,
    receipt: &ReceiptContext<'_>,
    root_io: &dyn RootCommitIo,
) -> Result<(), ClickError> {
    if read_root_profile(state, receipt.profile)? != *candidate
        || !matches!(
            classify_receipt(receipt.shard, receipt.name, receipt.bytes, receipt.profile)?,
            StoredReceipt::Exact
        )
    {
        return Err(ClickError::new(
            "COMMIT_OUTCOME_UNKNOWN",
            "bounded readback was inconclusive",
        ));
    }
    observe_exact_receipt(
        receipt.root,
        receipt.shard,
        receipt.name,
        receipt.bytes,
        receipt.durability,
        receipt.profile,
    )?;
    root_io.sync_state_during_reconcile(state)
}

fn read_root(state: &OwnedFd) -> Result<RootRef, ClickError> {
    read_root_profile(state, &RootProfile::Legacy)
}
fn read_root_profile(state: &OwnedFd, profile: &RootProfile) -> Result<RootRef, ClickError> {
    let fd = open_regular_at(state, "root", false)?;
    let bytes = read_bounded(File::from(fd), MAX_STATE_BYTES).map_err(|error| {
        if error.code == "RESOURCE_LIMIT_EXCEEDED" {
            ClickError::new(
                "UNSAFE_REPOSITORY_PATH",
                "root file exceeds its byte budget",
            )
        } else {
            error
        }
    })?;
    if bytes.last() != Some(&b'\n') || bytes[..bytes.len().saturating_sub(1)].last() == Some(&b'\n')
    {
        return Err(ClickError::new(
            "UNSAFE_REPOSITORY_PATH",
            "root file is not canonical",
        ));
    }
    let body = &bytes[..bytes.len() - 1];
    let value: Value = serde_json::from_slice(body)
        .map_err(|_| ClickError::new("UNSAFE_REPOSITORY_PATH", "root file is invalid JSON"))?;
    if serde_json::to_vec(&value).ok().as_deref() != Some(body) {
        return Err(ClickError::new(
            "UNSAFE_REPOSITORY_PATH",
            "root file is not canonical",
        ));
    }
    #[cfg(feature = "module-authoring-qualification")]
    if let RootProfile::Project(id) = profile {
        return project::decode_root(value, id);
    }
    let _ = profile;
    let root: RootFile = serde_json::from_value(value)
        .map_err(|_| ClickError::new("UNSAFE_REPOSITORY_PATH", "root schema is invalid"))?;
    if root.domain != ROOT_DOMAIN || root.schema_version != 1 {
        return Err(ClickError::new(
            "UNSAFE_REPOSITORY_PATH",
            "root schema is invalid",
        ));
    }
    root.root.validate().map_err(|_| {
        ClickError::new(
            "UNSAFE_REPOSITORY_PATH",
            "root reference is not a valid canonical root",
        )
    })?;
    Ok(root.root)
}

fn create_temp(directory: &OwnedFd, identity: &str) -> Result<(String, OwnedFd), ClickError> {
    let epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| ClickError::new("IO_ERROR", error.to_string()))?
        .as_nanos();
    for _ in 0..32 {
        let sequence = MUTATION_TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let name = format!(
            ".{identity}.{}.{}.{}.tmp",
            std::process::id(),
            epoch,
            sequence
        );
        match rfs::openat(
            directory,
            name.as_str(),
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_raw_mode(0o600),
        ) {
            Ok(fd) => return Ok((name, fd)),
            Err(Errno::EXIST) => continue,
            Err(error) => return Err(repository_path_error(error)),
        }
    }
    Err(ClickError::new(
        "IO_ERROR",
        "could not allocate a unique mutation temporary file",
    ))
}

fn read_bounded(file: File, limit: usize) -> Result<Vec<u8>, ClickError> {
    let mut bytes = Vec::new();
    file.take((limit + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(super::io_error)?;
    if bytes.len() > limit {
        return Err(ClickError::new(
            "RESOURCE_LIMIT_EXCEEDED",
            "state byte budget exceeded",
        ));
    }
    Ok(bytes)
}

fn receipt_integrity_error(state: StoredReceipt) -> ClickError {
    match state {
        StoredReceipt::Conflicting => ClickError::new(
            "RECEIPT_CONFLICT",
            "stored receipt conflicts with exact mutation intent",
        ),
        StoredReceipt::Corrupt => ClickError::new(
            "RECEIPT_CORRUPT",
            "stored receipt is corrupt or non-canonical",
        ),
        StoredReceipt::Missing => ClickError::new(
            "RECEIPT_CORRUPT",
            "receipt disappeared during immutable publication",
        ),
        StoredReceipt::Exact => ClickError::new(
            "RECEIPT_CONFLICT",
            "unexpected exact receipt integrity state",
        ),
    }
}

fn repository_path_error(error: Errno) -> ClickError {
    if matches!(error, Errno::LOOP | Errno::NOTDIR) {
        ClickError::new(
            "UNSAFE_REPOSITORY_PATH",
            "symbolic links and non-directory repository components are forbidden",
        )
    } else {
        rustix_path_error(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_validate_canonical;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};
    use std::sync::{Arc, Barrier};
    use tempfile::{TempDir, tempdir};

    const MINIMAL: &[u8] = br#"{"edges":[{"from":"module.core","role":"contains","to":"command.accept_click"},{"from":"command.accept_click","role":"error_type","to":"error.invalid"}],"graph_id":"clickstack.bootstrap","nodes":[{"kind":"module","logical_id":"module.core","name":"Core"},{"kind":"command_type","logical_id":"command.accept_click","name":"AcceptClick"},{"kind":"error_type","logical_id":"error.invalid","name":"InvalidCommand"}],"schema_version":1}"#;
    const SECOND: &[u8] = br#"{"schema_version":1,"graph_id":"clickstack.second","nodes":[{"logical_id":"module.main","kind":"module","name":"Main"}],"edges":[]}"#;

    fn repository(root: RootRef) -> TempDir {
        let directory = tempdir().unwrap();
        fs::create_dir(directory.path().join("objects")).unwrap();
        fs::create_dir(directory.path().join("receipts")).unwrap();
        fs::create_dir(directory.path().join("state")).unwrap();
        let root_file = RootFile {
            domain: ROOT_DOMAIN.to_owned(),
            root,
            schema_version: 1,
        };
        let mut bytes = serde_json::to_vec(&root_file).unwrap();
        bytes.push(b'\n');
        fs::write(directory.path().join("state/root"), bytes).unwrap();
        fs::write(directory.path().join("state/lock"), b"").unwrap();
        directory
    }

    struct FailStateSync {
        fail_reconcile: bool,
    }

    #[derive(Default)]
    struct CountingReceiptDurability {
        files: AtomicUsize,
        shards: AtomicUsize,
        roots: AtomicUsize,
    }

    impl ReceiptDurability for CountingReceiptDurability {
        fn sync_file(&self, file: &File) -> Result<(), ClickError> {
            self.files.fetch_add(1, AtomicOrdering::SeqCst);
            sync_file_os(file)
        }

        fn sync_directory(
            &self,
            directory: &OwnedFd,
            point: ReceiptSyncPoint,
        ) -> Result<(), ClickError> {
            match point {
                ReceiptSyncPoint::Shard => &self.shards,
                ReceiptSyncPoint::Root => &self.roots,
            }
            .fetch_add(1, AtomicOrdering::SeqCst);
            sync_directory_os(directory)
        }
    }

    impl RootCommitIo for FailStateSync {
        fn rename_root(&self, state: &OwnedFd, temporary_name: &str) -> Result<(), ClickError> {
            OS_ROOT_COMMIT_IO.rename_root(state, temporary_name)
        }

        fn sync_state_after_rename(&self, _state: &OwnedFd) -> Result<(), ClickError> {
            Err(ClickError::new("IO_ERROR", "injected state sync failure"))
        }

        fn sync_state_during_reconcile(&self, state: &OwnedFd) -> Result<(), ClickError> {
            if self.fail_reconcile {
                Err(ClickError::new(
                    "IO_ERROR",
                    "injected reconcile sync failure",
                ))
            } else {
                sync_directory_os(state)
            }
        }
    }

    #[test]
    fn canonical_wire_matches_pinned_fixture_hashes() {
        let graph = parse_validate_canonical(MINIMAL).unwrap();
        assert_eq!(
            graph.object_id,
            "600389778d2d69ddb3c4ab7817f65a2700e30d2f0610f306d2aabba9905b2ce6"
        );
        let mutation = mutation_id(&RootRef::Absent, &graph.object_id).unwrap();
        assert_eq!(
            mutation,
            "67a641e3b4517ecff5d59f163a274ce9315d6a4404ba3f898461f9ba2e926697"
        );
        let body = expected_receipt(&RootRef::Absent, &graph.object_id, &mutation);
        assert_eq!(
            hex_sha256(&serde_json::to_vec(&body).unwrap()),
            "55a76897a48c2c2adad3118636168a6af66ca137df65ed3e1327b39e2cbedb98"
        );
        // Adding a null module field must retain legacy CORRUPT classification.
        let directory = repository(RootRef::Absent);
        let fd = open_directory(directory.path()).unwrap();
        let receipts = open_directory_at(&fd, "receipts").unwrap();
        let (shard, name) = receipt_location(&receipts, &mutation).unwrap();
        let mut forged = serde_json::to_value(body).unwrap();
        forged["verification"] = Value::Null;
        fs::write(
            directory
                .path()
                .join("receipts")
                .join(&mutation[..2])
                .join(&mutation[2..]),
            serde_json::to_vec(&forged).unwrap(),
        )
        .unwrap();
        assert!(matches!(
            classify_receipt(&shard, &name, b"different", &RootProfile::Legacy).unwrap(),
            StoredReceipt::Corrupt
        ));
    }

    #[test]
    fn object_store_remains_inside_pinned_repository_after_rename() {
        let repository = repository(RootRef::Absent);
        let original = repository.path().to_owned();
        let moved = original.with_extension("moved");
        let repository_fd = open_directory(&original).unwrap();
        fs::rename(&original, &moved).unwrap();
        fs::create_dir(&original).unwrap();
        fs::create_dir(original.join("objects")).unwrap();

        let graph = parse_validate_canonical(MINIMAL).unwrap();
        let objects_fd = open_directory_at(&repository_fd, "objects").unwrap();
        store_object_at(&graph, &objects_fd, &original.join("objects")).unwrap();

        assert!(
            moved
                .join("objects")
                .join(&graph.object_id[..2])
                .join(&graph.object_id[2..])
                .is_file()
        );
        assert!(
            fs::read_dir(original.join("objects"))
                .unwrap()
                .next()
                .is_none()
        );
        fs::remove_dir_all(&moved).unwrap();
    }

    #[test]
    fn one_of_two_candidates_wins_same_expected_root() {
        let repository = repository(RootRef::Absent);
        let first = parse_validate_canonical(MINIMAL).unwrap();
        let second = parse_validate_canonical(SECOND).unwrap();
        let first_id = mutation_id(&RootRef::Absent, &first.object_id).unwrap();
        let second_id = mutation_id(&RootRef::Absent, &second.object_id).unwrap();
        let barrier = Arc::new(Barrier::new(3));
        let path = repository.path().to_owned();
        let spawn = |graph: ValidatedGraph, id: String, barrier: Arc<Barrier>| {
            let path = path.clone();
            std::thread::spawn(move || {
                barrier.wait();
                commit_graph(&graph, &path, RootRef::Absent, &id)
            })
        };
        let left = spawn(first, first_id, Arc::clone(&barrier));
        let right = spawn(second, second_id, Arc::clone(&barrier));
        barrier.wait();
        let results = [left.join().unwrap(), right.join().unwrap()];
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter_map(|result| result.as_ref().err())
                .map(|error| error.code)
                .collect::<Vec<_>>(),
            vec!["STALE_ROOT"]
        );
    }

    #[test]
    fn same_intent_parallel_is_one_commit_and_one_replay() {
        let repository = repository(RootRef::Absent);
        let graph = parse_validate_canonical(MINIMAL).unwrap();
        let mutation = mutation_id(&RootRef::Absent, &graph.object_id).unwrap();
        let barrier = Arc::new(Barrier::new(3));
        let mut handles = Vec::new();
        for _ in 0..2 {
            let path = repository.path().to_owned();
            let graph = graph.clone();
            let mutation = mutation.clone();
            let barrier = Arc::clone(&barrier);
            handles.push(std::thread::spawn(move || {
                barrier.wait();
                commit_graph(&graph, &path, RootRef::Absent, &mutation).unwrap()
            }));
        }
        barrier.wait();
        let receipts: Vec<_> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        assert_eq!(
            receipts.iter().filter(|receipt| receipt.replayed).count(),
            1
        );
        assert_eq!(receipts[0].receipt_id, receipts[1].receipt_id);
    }

    #[test]
    fn retry_rejects_missing_receipt_for_current_candidate() {
        let repository = repository(RootRef::Absent);
        let graph = parse_validate_canonical(MINIMAL).unwrap();
        let mutation = mutation_id(&RootRef::Absent, &graph.object_id).unwrap();
        commit_graph(&graph, repository.path(), RootRef::Absent, &mutation).unwrap();
        fs::remove_file(
            repository
                .path()
                .join("receipts")
                .join(&mutation[..2])
                .join(&mutation[2..]),
        )
        .unwrap();
        assert_eq!(
            commit_graph(&graph, repository.path(), RootRef::Absent, &mutation)
                .unwrap_err()
                .code,
            "ROOT_RECEIPT_MISMATCH"
        );
    }

    #[test]
    fn exact_orphan_receipt_completes_single_cas() {
        let repository = repository(RootRef::Absent);
        let graph = parse_validate_canonical(MINIMAL).unwrap();
        let mutation = mutation_id(&RootRef::Absent, &graph.object_id).unwrap();
        let shard = repository.path().join("receipts").join(&mutation[..2]);
        fs::create_dir(&shard).unwrap();
        let body = expected_receipt(&RootRef::Absent, &graph.object_id, &mutation);
        fs::write(
            shard.join(&mutation[2..]),
            serde_json::to_vec(&body).unwrap(),
        )
        .unwrap();

        let receipt = commit_graph(&graph, repository.path(), RootRef::Absent, &mutation).unwrap();
        assert!(!receipt.replayed);
        assert_eq!(
            read_root(
                &open_directory_at(&open_directory(repository.path()).unwrap(), "state").unwrap()
            )
            .unwrap(),
            RootRef::Hash {
                value: graph.object_id
            }
        );
    }

    #[test]
    fn observed_or_existing_receipt_self_syncs_file_and_directories() {
        let repository = repository(RootRef::Absent);
        let graph = parse_validate_canonical(MINIMAL).unwrap();
        let mutation = mutation_id(&RootRef::Absent, &graph.object_id).unwrap();
        let repository_fd = open_directory(repository.path()).unwrap();
        let receipts = open_directory_at(&repository_fd, "receipts").unwrap();
        let (shard, name) = receipt_location(&receipts, &mutation).unwrap();
        let body = expected_receipt(&RootRef::Absent, &graph.object_id, &mutation);
        let bytes = serde_json::to_vec(&body).unwrap();
        fs::write(
            repository
                .path()
                .join("receipts")
                .join(&mutation[..2])
                .join(&mutation[2..]),
            &bytes,
        )
        .unwrap();
        let durability = CountingReceiptDurability::default();

        persist_receipt(
            &receipts,
            &shard,
            &name,
            &bytes,
            &durability,
            &RootProfile::Legacy,
        )
        .unwrap();

        assert_eq!(durability.files.load(AtomicOrdering::SeqCst), 1);
        assert_eq!(durability.shards.load(AtomicOrdering::SeqCst), 1);
        assert_eq!(durability.roots.load(AtomicOrdering::SeqCst), 1);
    }

    #[test]
    fn locked_reconciliation_covers_all_twelve_rows() {
        #[derive(Clone, Copy)]
        enum Current {
            Expected,
            Candidate,
            Other,
        }
        #[derive(Clone, Copy)]
        enum Receipt {
            Missing,
            Exact,
            Conflicting,
            Corrupt,
        }
        let graph = parse_validate_canonical(MINIMAL).unwrap();
        let mutation = mutation_id(&RootRef::Absent, &graph.object_id).unwrap();
        let cases = [
            (Current::Expected, Receipt::Missing, "OK_COMMITTED"),
            (Current::Expected, Receipt::Exact, "OK_COMMITTED"),
            (Current::Expected, Receipt::Conflicting, "RECEIPT_CONFLICT"),
            (Current::Expected, Receipt::Corrupt, "RECEIPT_CORRUPT"),
            (
                Current::Candidate,
                Receipt::Missing,
                "ROOT_RECEIPT_MISMATCH",
            ),
            (Current::Candidate, Receipt::Exact, "OK_REPLAYED"),
            (Current::Candidate, Receipt::Conflicting, "RECEIPT_CONFLICT"),
            (Current::Candidate, Receipt::Corrupt, "RECEIPT_CORRUPT"),
            (Current::Other, Receipt::Missing, "STALE_ROOT"),
            (Current::Other, Receipt::Exact, "STALE_ROOT"),
            (Current::Other, Receipt::Conflicting, "RECEIPT_CONFLICT"),
            (Current::Other, Receipt::Corrupt, "RECEIPT_CORRUPT"),
        ];
        for (index, (current, receipt, expected)) in cases.into_iter().enumerate() {
            let current_root = match current {
                Current::Expected => RootRef::Absent,
                Current::Candidate => RootRef::Hash {
                    value: graph.object_id.clone(),
                },
                Current::Other => RootRef::Hash {
                    value: "0".repeat(64),
                },
            };
            let repository = repository(current_root);
            if !matches!(receipt, Receipt::Missing) {
                let shard = repository.path().join("receipts").join(&mutation[..2]);
                fs::create_dir(&shard).unwrap();
                let bytes = match receipt {
                    Receipt::Exact => serde_json::to_vec(&expected_receipt(
                        &RootRef::Absent,
                        &graph.object_id,
                        &mutation,
                    ))
                    .unwrap(),
                    Receipt::Conflicting => {
                        let mut body =
                            expected_receipt(&RootRef::Absent, &graph.object_id, &mutation);
                        body.candidate_root = RootRef::Hash {
                            value: "1".repeat(64),
                        };
                        serde_json::to_vec(&body).unwrap()
                    }
                    Receipt::Corrupt => b"not-json".to_vec(),
                    Receipt::Missing => unreachable!(),
                };
                fs::write(shard.join(&mutation[2..]), bytes).unwrap();
            }
            let result = commit_graph(&graph, repository.path(), RootRef::Absent, &mutation);
            let actual = match result {
                Ok(receipt) if receipt.replayed => "OK_REPLAYED",
                Ok(_) => "OK_COMMITTED",
                Err(error) => error.code,
            };
            assert_eq!(actual, expected, "matrix row {index}");
        }
    }

    #[test]
    fn oversized_receipt_and_invalid_stored_root_fail_closed() {
        let graph = parse_validate_canonical(MINIMAL).unwrap();
        let mutation = mutation_id(&RootRef::Absent, &graph.object_id).unwrap();
        let oversized = repository(RootRef::Absent);
        let shard = oversized.path().join("receipts").join(&mutation[..2]);
        fs::create_dir(&shard).unwrap();
        fs::write(shard.join(&mutation[2..]), vec![b'x'; MAX_STATE_BYTES + 1]).unwrap();
        assert_eq!(
            commit_graph(&graph, oversized.path(), RootRef::Absent, &mutation)
                .unwrap_err()
                .code,
            "RECEIPT_CORRUPT"
        );

        let invalid_root = repository(RootRef::Absent);
        fs::write(
            invalid_root.path().join("state/root"),
            b"{\"domain\":\"clickstack.root-ref\",\"root\":{\"kind\":\"HASH\",\"value\":\"bad\"},\"schema_version\":1}\n",
        )
        .unwrap();
        assert_eq!(
            commit_graph(&graph, invalid_root.path(), RootRef::Absent, &mutation)
                .unwrap_err()
                .code,
            "UNSAFE_REPOSITORY_PATH"
        );
    }

    #[cfg(unix)]
    #[test]
    fn fifo_lock_and_fifo_or_directory_receipt_fail_without_blocking() {
        use std::process::Command;

        let graph = parse_validate_canonical(MINIMAL).unwrap();
        let mutation = mutation_id(&RootRef::Absent, &graph.object_id).unwrap();

        let fifo_lock = repository(RootRef::Absent);
        fs::remove_file(fifo_lock.path().join("state/lock")).unwrap();
        assert!(
            Command::new("mkfifo")
                .arg(fifo_lock.path().join("state/lock"))
                .status()
                .unwrap()
                .success()
        );
        assert_eq!(
            commit_graph(&graph, fifo_lock.path(), RootRef::Absent, &mutation)
                .unwrap_err()
                .code,
            "UNSAFE_REPOSITORY_PATH"
        );

        for is_fifo in [true, false] {
            let repository = repository(RootRef::Absent);
            let shard = repository.path().join("receipts").join(&mutation[..2]);
            fs::create_dir(&shard).unwrap();
            let target = shard.join(&mutation[2..]);
            if is_fifo {
                assert!(
                    Command::new("mkfifo")
                        .arg(&target)
                        .status()
                        .unwrap()
                        .success()
                );
            } else {
                fs::create_dir(&target).unwrap();
            }
            assert_eq!(
                commit_graph(&graph, repository.path(), RootRef::Absent, &mutation)
                    .unwrap_err()
                    .code,
                "RECEIPT_CORRUPT"
            );
        }
    }

    #[test]
    fn corrupt_receipt_precedes_stale_root() {
        let repository = repository(RootRef::Hash {
            value: "0".repeat(64),
        });
        let graph = parse_validate_canonical(MINIMAL).unwrap();
        let mutation = mutation_id(&RootRef::Absent, &graph.object_id).unwrap();
        let shard = repository.path().join("receipts").join(&mutation[..2]);
        fs::create_dir(&shard).unwrap();
        fs::write(shard.join(&mutation[2..]), b"not-json").unwrap();
        assert_eq!(
            commit_graph(&graph, repository.path(), RootRef::Absent, &mutation)
                .unwrap_err()
                .code,
            "RECEIPT_CORRUPT"
        );
    }

    #[test]
    fn post_rename_sync_failure_is_proven_or_retried_from_unknown() {
        let proven_repository = repository(RootRef::Absent);
        let graph = parse_validate_canonical(MINIMAL).unwrap();
        let mutation = mutation_id(&RootRef::Absent, &graph.object_id).unwrap();
        let proven = commit_graph_with_io(
            &graph,
            proven_repository.path(),
            RootRef::Absent,
            &mutation,
            &FailStateSync {
                fail_reconcile: false,
            },
            &OS_RECEIPT_DURABILITY,
        )
        .unwrap();
        assert!(!proven.replayed);

        let unknown_repository = repository(RootRef::Absent);
        let error = commit_graph_with_io(
            &graph,
            unknown_repository.path(),
            RootRef::Absent,
            &mutation,
            &FailStateSync {
                fail_reconcile: true,
            },
            &OS_RECEIPT_DURABILITY,
        )
        .unwrap_err();
        assert_eq!(error.code, "COMMIT_OUTCOME_UNKNOWN");
        let retry = commit_graph(
            &graph,
            unknown_repository.path(),
            RootRef::Absent,
            &mutation,
        )
        .unwrap();
        assert!(retry.replayed);
        assert_eq!(retry.receipt_id, proven.receipt_id);
    }

    #[test]
    fn forged_id_and_no_op_are_rejected_before_root_change() {
        let graph = parse_validate_canonical(MINIMAL).unwrap();
        let absent = repository(RootRef::Absent);
        assert_eq!(
            commit_graph(&graph, absent.path(), RootRef::Absent, &"0".repeat(64))
                .unwrap_err()
                .code,
            "INVALID_MUTATION_ID"
        );
        let present = repository(RootRef::Hash {
            value: graph.object_id.clone(),
        });
        let expected = RootRef::Hash {
            value: graph.object_id.clone(),
        };
        let id = mutation_id(&expected, &graph.object_id).unwrap();
        assert_eq!(
            commit_graph(&graph, present.path(), expected, &id)
                .unwrap_err()
                .code,
            "NO_OP_MUTATION"
        );
    }

    #[cfg(unix)]
    #[test]
    fn root_symlink_is_rejected() {
        use std::os::unix::fs::symlink;

        let repository = repository(RootRef::Absent);
        fs::remove_file(repository.path().join("state/root")).unwrap();
        symlink("lock", repository.path().join("state/root")).unwrap();
        let graph = parse_validate_canonical(MINIMAL).unwrap();
        let mutation = mutation_id(&RootRef::Absent, &graph.object_id).unwrap();
        assert_eq!(
            commit_graph(&graph, repository.path(), RootRef::Absent, &mutation)
                .unwrap_err()
                .code,
            "UNSAFE_REPOSITORY_PATH"
        );
    }

    #[cfg(feature = "module-authoring-qualification")]
    #[test]
    fn module_unknown_outcome_uses_exact_receipt_and_shared_cas() {
        let directory = repository(RootRef::Absent);
        let handle = open_mutation_repository(directory.path()).unwrap();
        let base = crate::module_authoring::tests::counter();
        commit_module(
            &base,
            &handle,
            RootRef::Absent,
            &serde_json::json!({"initial":true}),
            true,
        )
        .unwrap();
        let mut source = base.audit();
        source["modules"]["operation.000"]["body"]["transactions"][0]["steps"][1]["by"]["value"] =
            serde_json::json!(2);
        let modules = source["modules"].clone();
        for pin in source["manifest"]["modules"].as_array_mut().unwrap() {
            let mut bytes = serde_json::to_vec(&modules[pin["name"].as_str().unwrap()]).unwrap();
            bytes.push(b'\n');
            pin["sha256"] = serde_json::json!(hex_sha256(&bytes));
        }
        let candidate = crate::module_authoring::ModuleBundle::from_source(
            source["manifest"].clone(),
            source["modules"].clone(),
        )
        .unwrap();
        super::super::store_verified_at_with_sync(
            super::super::VerifiedObject::ModuleBundle(&candidate),
            &handle.objects,
            &directory.path().join("objects"),
            &super::super::OS_DURABILITY_SYNC,
        )
        .unwrap();
        let expected = RootRef::Hash {
            value: base.root().to_owned(),
        };
        // Isolated durability fault; executable qualification is exercised through
        // the public API in the separate Native/Wasm E2E corpus.
        let evidence = serde_json::json!({"fault_test":"same evidence must reconcile"});
        let body = module_receipt(&expected, candidate.root(), &evidence, false);
        let bytes = serde_json::to_vec(&body).unwrap();
        assert_eq!(
            commit_prepared(
                &handle,
                body,
                "MODULE_VERIFIED_CANDIDATE_COMMIT",
                &FailStateSync {
                    fail_reconcile: true
                },
                &OS_RECEIPT_DURABILITY
            )
            .unwrap_err()
            .code,
            "COMMIT_OUTCOME_UNKNOWN"
        );
        let retry = commit_module(&candidate, &handle, expected.clone(), &evidence, false).unwrap();
        assert!(retry.replayed);
        assert_eq!(retry.receipt_id, hex_sha256(&bytes));
        assert_eq!(
            read_module_repository(&handle).unwrap().root(),
            candidate.root()
        );
        assert!(
            super::super::verify_object(candidate.root(), &directory.path().join("objects"))
                .is_err()
        );
        let changed = commit_module(
            &candidate,
            &handle,
            expected,
            &serde_json::json!({"fault_test":"different evidence"}),
            false,
        )
        .unwrap_err();
        assert_eq!(changed.code, "ROOT_RECEIPT_MISMATCH");
    }
}
