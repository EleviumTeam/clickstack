use super::{ProjectPreparation, ProjectSource, ProjectVerification, Result, error, nested};
use crate::{CommitReceipt, RootRef, mutation};
use serde_json::{Value, json};
use std::path::Path;

/// Descriptor-pinned local project namespace. An ID is not a filesystem access credential.
/// ```compile_fail
/// use click_core::project_authoring::ProjectRepository;
/// let _: ProjectRepository = serde_json::from_str("{}").unwrap();
/// ```
#[derive(Debug)]
pub struct ProjectRepository {
    handle: mutation::MutationRepositoryHandle,
    project_id: String,
}
impl ProjectRepository {
    pub fn open_test(path: &Path, expected_project_id: &str) -> Result<Self> {
        let handle = mutation::open_project_repository(path, expected_project_id)
            .map_err(|e| nested("PA_STORE_INVALID", &e.code))?;
        Ok(Self {
            handle,
            project_id: expected_project_id.into(),
        })
    }
    /// A data snapshot, not fresh execution evidence or a latest-root guarantee.
    pub fn read(&self) -> Result<ProjectSource> {
        mutation::read_project_repository(&self.handle)
            .map_err(|e| nested("PA_STORE_INVALID", &e.code))
    }
    /// Recorded audit data cannot reconstruct a qualification token.
    pub fn read_receipt(&self, mutation_id: &str) -> Result<Value> {
        mutation::read_project_receipt(&self.handle, mutation_id)
            .map_err(|e| nested("PA_STORE_INVALID", &e.code))
    }
}
pub fn initialize_project_test_repository(
    source: &ProjectSource,
    repository: &ProjectRepository,
) -> Result<CommitReceipt> {
    let checked = ProjectSource::parse(source.canonical_bytes(), &repository.project_id)?;
    let evidence = json!({"domain":"clickstack.project-initial-admission","schema_version":2,
        "project_id":checked.project_id(),"candidate_project_root":checked.root(),"knowledge_revision":checked.knowledge().revision(),
        "authority":"TEST_ONLY_ADMITTED_ROOT","release_authorized":false});
    mutation::commit_project(
        &checked,
        &repository.handle,
        RootRef::Absent,
        &evidence,
        true,
    )
    .map_err(|e| nested("PA_STORE_COMMIT", &e.code))
}
impl ProjectPreparation {
    pub fn commit_verified(
        &self,
        repository: &ProjectRepository,
        verification: &ProjectVerification,
    ) -> Result<CommitReceipt> {
        if repository.project_id != self.source.project_id() {
            return Err(error("PA_PROJECT_MISMATCH", "bound preparation required"));
        }
        verification.check_commit_binding(self)?;
        mutation::commit_project(
            verification.candidate(),
            &repository.handle,
            RootRef::Hash {
                value: self.source.root().into(),
            },
            &verification.audit(),
            false,
        )
        .map_err(|e| nested("PA_STORE_COMMIT", &e.code))
    }
}
