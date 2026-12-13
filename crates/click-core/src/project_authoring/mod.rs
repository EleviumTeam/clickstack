//! Versioned project data. Audit values never carry editing or approval authority.
mod cli;
mod evolution;
pub use evolution::{
    PROJECT_EVOLUTION_MAX_BYTES, ProjectEvolution, analyze_project_evolution,
    run_project_evolution_test, snapshot_project_state,
};
#[cfg(test)]
mod evolution_tests;
mod inspection;
pub use inspection::inspect_project_source_test;
mod preparation;
#[cfg(test)]
mod preparation_tests;
mod repository;
#[cfg(test)]
mod repository_tests;
mod source;
pub use repository::{ProjectRepository, initialize_project_test_repository};
mod verification;
mod views;
pub use views::inspect_project_view_test;
#[cfg(test)]
mod views_tests;
pub use verification::ProjectVerification;
#[cfg(test)]
mod tests;

pub use cli::{
    PROJECT_ADMISSION_MAX_BYTES, prepare_admission_test, qualify_admission_test,
    run_project_store_test,
};
pub use preparation::ProjectPreparation;
use serde::Serialize;
use serde_json::Value;
pub use source::{MAX_PROJECT_SOURCE_BYTES, ProjectSource};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ProjectError {
    pub code: &'static str,
    pub detail: String,
    pub cause_code: Option<String>,
}
pub type Result<T> = std::result::Result<T, ProjectError>;
fn error(code: &'static str, detail: impl Into<String>) -> ProjectError {
    ProjectError {
        code,
        detail: detail.into(),
        cause_code: None,
    }
}
fn nested(code: &'static str, cause: &str) -> ProjectError {
    ProjectError {
        code,
        detail: "component validation failed".into(),
        cause_code: Some(cause.into()),
    }
}
fn canonical(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).expect("JSON value")
}
fn exact(value: &Value, fields: &[&str]) -> Result<()> {
    if value
        .as_object()
        .is_some_and(|o| o.len() == fields.len() && fields.iter().all(|k| o.contains_key(*k)))
    {
        Ok(())
    } else {
        Err(error("PA_WIRE_INVALID", "closed object"))
    }
}
