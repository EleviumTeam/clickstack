use super::{ProjectSource, Result, canonical, error, nested};
use crate::module_authoring::{
    DeclarationTarget, ModuleContext, ModuleIntent, ModuleSession, Toolchain, VerifierProfile,
};
use serde_json::{Value, json};

const MAX_CONTEXT: usize = 524_288;
const MAX_TEMPLATE: usize = 294_912;

/// A checked preparation. Its serialized audit is not a constructor or approval.
/// ```compile_fail
/// use click_core::project_authoring::ProjectPreparation;
/// let _: ProjectPreparation = serde_json::from_str("{}").unwrap();
/// ```
#[derive(Debug)]
pub struct ProjectPreparation {
    pub(super) source: ProjectSource,
    pub(super) session: ModuleSession,
    pub(super) intent: ModuleIntent,
    pub(super) module_context: ModuleContext,
    context: Value,
    id: String,
}
impl ProjectPreparation {
    pub fn prepare_test(
        source: ProjectSource,
        task: &str,
        scope: Vec<String>,
        profile: VerifierProfile,
        tools: Toolchain,
        targets: Vec<DeclarationTarget>,
    ) -> Result<Self> {
        let profile_sha256 = crate::hex_sha256(&canonical(
            &serde_json::to_value(&profile).expect("profile"),
        ));
        let toolchain_sha256 = crate::hex_sha256(&canonical(
            &serde_json::to_value(&tools).expect("toolchain"),
        ));
        let session =
            ModuleSession::admit_test(source.module_bundle().clone(), task, scope, profile, tools)
                .map_err(|e| nested("PA_MODULE_PREPARATION", &e.code))?;
        let intent = session
            .resolve(&canonical(&json!({"targets":targets})))
            .map_err(|e| nested("PA_MODULE_PREPARATION", &e.code))?;
        let resolved = intent.audit();
        if resolved["status"] != "RESOLVED" {
            return Err(error("PA_TARGET_INVALID", "all targets must resolve"));
        }
        let module_context = session
            .context(&intent)
            .map_err(|e| nested("PA_MODULE_PREPARATION", &e.code))?;
        let pointer = |s: &str| s.replace('~', "~0").replace('/', "~1");
        let graph_targets: Vec<String> = resolved["targets"]
            .as_array()
            .expect("resolved targets")
            .iter()
            .map(|t| {
                format!(
                    "decl/{}/{}",
                    pointer(t["section"].as_str().expect("target section")),
                    pointer(t["id"].as_str().expect("target id"))
                )
            })
            .collect();
        let knowledge_context = source
            .knowledge()
            .context(source.module_bundle(), &graph_targets)
            .map_err(|e| nested("PA_KNOWLEDGE_CONTEXT", e.code))?;
        let context = json!({"domain":"clickstack.project-context", "schema_version":2,
            "project_root":source.root(),"knowledge_revision":source.knowledge().revision(),
            "task_sha256":crate::hex_sha256(task.as_bytes()),"profile_sha256":profile_sha256,
            "toolchain_sha256":toolchain_sha256,"module_context":module_context.audit(),
            "knowledge_context":knowledge_context,"proof_level":"PREPARATION_NOT_VERIFICATION"});
        context_bound(&context)?;
        let id = crate::hex_sha256(&canonical(&context));
        let prepared = Self {
            source,
            session,
            intent,
            module_context,
            context,
            id,
        };
        prepared.proposal_template()?;
        Ok(prepared)
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn source(&self) -> &ProjectSource {
        &self.source
    }
    pub fn context(&self) -> Value {
        self.context.clone()
    }
    pub fn proposal_template(&self) -> Result<Value> {
        let inner = self
            .session
            .proposal_template(&self.intent, &self.module_context)
            .map_err(|e| nested("PA_MODULE_PREPARATION", &e.code))?;
        let template = json!({"domain":"clickstack.project-proposal","schema_version":2,
            "project_root":self.source.root(),"knowledge_revision":self.source.knowledge().revision(),
            "preparation_id":self.id(),"intent":inner["intent"],"plan":inner["plan"]});
        if canonical(&template).len() > MAX_TEMPLATE {
            return Err(error(
                "PA_TEMPLATE_LIMIT",
                "complete proposal template bytes",
            ));
        }
        Ok(template)
    }
}
fn context_bound(context: &Value) -> Result<()> {
    if canonical(context).len() > MAX_CONTEXT {
        Err(error("PA_CONTEXT_LIMIT", "complete project context bytes"))
    } else {
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn complete_context_boundary_never_clips_nested_mandatory_data() {
    let mut context = json!({"module_context":"", "knowledge_context":""});
    let overhead = canonical(&context).len();
    context["module_context"] = json!("x".repeat(MAX_CONTEXT - overhead));
    assert_eq!(canonical(&context).len(), MAX_CONTEXT);
    context_bound(&context).unwrap();
    context["knowledge_context"] = json!("x");
    assert_eq!(
        context_bound(&context).unwrap_err().code,
        "PA_CONTEXT_LIMIT"
    );
}
