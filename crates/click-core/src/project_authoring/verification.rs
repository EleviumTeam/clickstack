use super::{ProjectPreparation, ProjectSource, Result, canonical, error, exact, nested};
use crate::module_authoring::{ModuleVerification, SEMANTIC_TRACE_SCHEMA, execute_checked_program};
use serde_json::{Value, json};

/// Real finite-scenario qualification, not a local commit or release capability.
/// ```compile_fail
/// use click_core::project_authoring::ProjectVerification;
/// let _: ProjectVerification = serde_json::from_str("{}").unwrap();
/// ```
#[derive(Debug)]
pub struct ProjectVerification {
    candidate: ProjectSource,
    value: Value,
    // Keep the actual token, never reconstruct it from serialized audit data.
    module: ModuleVerification,
}
impl ProjectVerification {
    pub(super) fn check_commit_binding(&self, preparation: &ProjectPreparation) -> Result<()> {
        let context = preparation.context();
        let module = self.module.audit();
        let valid = self.value["preparation_id"] == preparation.id()
            && self.value["base_project_root"] == preparation.source.root()
            && self.value["candidate_project_root"] == self.candidate.root()
            && self.value["knowledge_revision"] == preparation.source.knowledge().revision()
            && self.candidate.knowledge().audit() == preparation.source.knowledge().audit()
            && self.candidate.project_id() == preparation.source.project_id()
            && self.value["module_verification"] == module
            && module["base_root"] == preparation.source.module_bundle().root()
            && module["candidate_root"] == self.candidate.module_bundle().root()
            && module["source_root"] == self.candidate.module_bundle().source_root()
            && module["flat_sha256"]
                == crate::hex_sha256(&self.candidate.module_bundle().program_bytes())
            && module["chain"]["candidate_root"] == self.candidate.module_bundle().root()
            && module["chain"]["intent_id"] == preparation.intent.id()
            && module["chain"]["context_id"] == preparation.module_context.id()
            && module["task_sha256"] == context["task_sha256"]
            && crate::hex_sha256(&canonical(&module["profile"])) == context["profile_sha256"]
            && module["toolchain"]
                == serde_json::to_value(preparation.session.project_tools()).expect("tools")
            && self.value["status"] == "PASS"
            && module["status"] == "PASS";
        if !valid {
            return Err(error(
                "PA_VERIFICATION_BINDING",
                "qualification belongs to another preparation or candidate",
            ));
        }
        preparation
            .session
            .project_tools()
            .verify()
            .map_err(|e| nested("PA_TOOLCHAIN_INVALID", &e.code))
    }
    pub fn candidate(&self) -> &ProjectSource {
        &self.candidate
    }
    pub fn audit(&self) -> Value {
        debug_assert_eq!(self.value["module_verification"], self.module.audit());
        self.value.clone()
    }
}
impl ProjectPreparation {
    pub fn verify_test(&self, bytes: &[u8]) -> Result<ProjectVerification> {
        if bytes.len() > 294_912 {
            return Err(error("PA_PROPOSAL_INVALID", "proposal byte budget"));
        }
        crate::check_json_depth(bytes)
            .map_err(|_| error("PA_PROPOSAL_INVALID", "proposal depth"))?;
        let strict: crate::StrictValue = serde_json::from_slice(bytes)
            .map_err(|_| error("PA_PROPOSAL_INVALID", "strict proposal JSON"))?;
        let proposal = strict.to_json();
        if canonical(&proposal) != bytes {
            return Err(error("PA_PROPOSAL_INVALID", "canonical proposal required"));
        }
        exact(
            &proposal,
            &[
                "domain",
                "schema_version",
                "project_root",
                "knowledge_revision",
                "preparation_id",
                "intent",
                "plan",
            ],
        )?;
        let template = self.proposal_template()?;
        for field in [
            "domain",
            "schema_version",
            "project_root",
            "knowledge_revision",
            "preparation_id",
            "intent",
        ] {
            if proposal[field] != template[field] {
                return Err(error(
                    "PA_STALE_PREPARATION",
                    "exact frozen v2 proposal bindings required",
                ));
            }
        }
        let plan = self
            .session
            .plan(
                &self.intent,
                &self.module_context,
                &canonical(&proposal["plan"]),
            )
            .map_err(|e| nested("PA_CANDIDATE_INVALID", &e.code))?;
        let materialized = self
            .session
            .materialize(&self.intent, &self.module_context, &plan)
            .map_err(|e| nested("PA_CANDIDATE_INVALID", &e.code))?;
        let original = self.source.audit();
        let module = materialized.bundle().audit();
        let mut manifest = original["manifest"].clone();
        manifest["modules"] = module["manifest"]["modules"].clone();
        let project_id = original["manifest"]["project_id"]
            .as_str()
            .expect("checked project ID");
        let candidate = ProjectSource::from_components(
            manifest,
            module["modules"].clone(),
            original["knowledge"].clone(),
            project_id,
        )?;
        if candidate.module_bundle().canonical_bytes() != materialized.bundle().canonical_bytes() {
            return Err(error(
                "PA_CANDIDATE_INVALID",
                "normalized module candidate differs",
            ));
        }
        let pointer = |s: &str| s.replace('~', "~0").replace('/', "~1");
        let targets: Vec<String> = self.intent.audit()["targets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| {
                format!(
                    "decl/{}/{}",
                    pointer(t["section"].as_str().unwrap()),
                    pointer(t["id"].as_str().unwrap())
                )
            })
            .collect();
        let guarded = self
            .source
            .knowledge()
            .guarded_transition_program(
                self.source.module_bundle(),
                candidate.module_bundle(),
                &targets,
            )
            .map_err(|e| {
                let code = match e.code {
                    "PK_RULE_INITIAL_FAILED" => "PA_RULE_INITIAL_FAILED",
                    "PK_RULE_SELECTION_LIMIT" => "PA_RULE_SELECTION_LIMIT",
                    "PK_RULE_NAMESPACE_COLLISION" => "PA_RULE_NAMESPACE_COLLISION",
                    _ => "PA_RULE_COMPILER_INVALID",
                };
                let mut out = nested(code, e.code);
                out.detail = e.detail;
                out
            })?;
        let module_verification = self
            .session
            .qualify(&self.intent, &self.module_context, &plan, &materialized)
            .map_err(|e| nested("PA_MODULE_QUALIFICATION", &e.code))?;
        let mut execution = Value::Null;
        let mut guarded_program_sha256 = Value::Null;
        if let Some(program) = &guarded.program {
            let mut report = execute_checked_program(
                program,
                self.session.project_profile(),
                self.session.project_tools(),
                Some(&guarded.codes),
            )
            .map_err(|e| {
                let code = match e.code {
                    "MA_RULE_RESOURCE_LIMIT" => "PA_RULE_RESOURCE_LIMIT",
                    "MA_RULE_COVERAGE_GAP" => "PA_RULE_COVERAGE_GAP",
                    "MA_RULE_VIOLATION" => "PA_RULE_VIOLATION",
                    _ => "PA_RULE_EXECUTION",
                };
                let mut out = nested(code, &e.code);
                if let Some(id) = e.details.get("rule_id").and_then(Value::as_str) {
                    out.detail = format!("rule_id={id}");
                }
                out
            })?;
            let original_digest = module_verification.semantic_trace_sha256().ok_or_else(|| {
                error(
                    "PA_RULE_COVERAGE_GAP",
                    "original semantic prefix coverage unavailable",
                )
            })?;
            let derived_digest = report.semantic_trace_sha256.as_deref().ok_or_else(|| {
                error(
                    "PA_RULE_COVERAGE_GAP",
                    "guarded semantic prefix coverage unavailable",
                )
            })?;
            if original_digest != derived_digest {
                return Err(error(
                    "PA_RULE_COVERAGE_GAP",
                    "original/guarded semantic prefix traces differ",
                ));
            }
            report.audit["semantic_trace_schema"] = json!(SEMANTIC_TRACE_SCHEMA);
            report.audit["original_semantic_trace_sha256"] = json!(original_digest);
            report.audit["semantic_trace_sha256"] = json!(derived_digest);
            report.audit["successful_receipts_observed"] =
                json!(report.successful_receipts_observed);
            execution = report.audit;
            guarded_program_sha256 = json!(program.source_id());
        }
        let ids = |family: &str| {
            guarded.selection[family]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r["id"].clone())
                .collect::<Vec<_>>()
        };
        let rule_check = json!({"compiler_version":crate::project_knowledge::guards_compiler_version(),
            "selection_sha256":crate::hex_sha256(&canonical(&guarded.selection)),"rule_ids":ids("rules"),"decision_ids":ids("decisions"),
            "base_graph_id":guarded.base_graph_id,"candidate_graph_id":guarded.candidate_graph_id,
            "initial":guarded.initial,"guarded_program_sha256":guarded_program_sha256,"execution":execution,
            "proof_level":if guarded.program.is_some(){"SCENARIO_TRANSITION_RULE_CHECKS"}else{"NO_SELECTED_RULES"}});
        let value = json!({"domain":"clickstack.project-verification","schema_version":1,"authority":"TEST_ONLY_ADMITTED_ROOT","release_authorized":false,
            "status":"PASS","preparation_id":self.id(),"base_project_root":self.source.root(),"candidate_project_root":candidate.root(),
            "knowledge_revision":self.source.knowledge().revision(),"module_verification":module_verification.audit(),"rule_check":rule_check});
        if canonical(&value).len() > 262_144 {
            return Err(error(
                "PA_RULE_SELECTION_LIMIT",
                "complete verification audit byte budget",
            ));
        }
        Ok(ProjectVerification {
            candidate,
            value,
            module: module_verification,
        })
    }
}
