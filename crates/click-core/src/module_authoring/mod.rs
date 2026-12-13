//! Explicit local qualification profile for semantic module edits.
//! Audit JSON never constructs a trusted stage or grants production authority.
mod bundle;
mod cli;
mod qualify;
use crate::{ClickError, CommitReceipt, RootRef, StrictValue};
pub use bundle::ModuleBundle;
pub use cli::run_test_cli;
pub(crate) use qualify::{SEMANTIC_TRACE_SCHEMA, execute_checked_program};
pub use qualify::{Scenario, ToolPin, Toolchain, VerifierProfile};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(crate) const MAX_MODULE_BUNDLE_BYTES: usize = 2 * 1024 * 1024;

/// Local test repository, pinned before AI proposals are evaluated.
#[derive(Debug)]
pub struct ModuleRepository {
    handle: crate::mutation::MutationRepositoryHandle,
}
impl ModuleRepository {
    pub fn open_test(path: &Path) -> Result<Self> {
        Ok(Self {
            handle: crate::mutation::open_mutation_repository(path)?,
        })
    }
    pub fn read(&self) -> Result<ModuleBundle> {
        crate::mutation::read_module_repository(&self.handle)
    }
}

pub type Result<T> = std::result::Result<T, ClickError>;
pub(super) fn err(code: &'static str, detail: &str) -> ClickError {
    ClickError::new(code, detail)
}
pub(super) fn need(ok: bool, code: &'static str, detail: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(err(code, detail)) }
}
pub(super) fn canonical(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).expect("JSON value")
}
pub(super) fn sha(v: &Value) -> String {
    crate::hex_sha256(&canonical(v))
}
pub(super) fn parse(b: &[u8], limit: usize) -> Result<Value> {
    need(b.len() <= limit, "MA_RESOURCE_LIMIT", "input bytes")?;
    crate::check_json_depth(b)?;
    let strict: StrictValue =
        serde_json::from_slice(b).map_err(|_| err("MA_WIRE_INVALID", "strict JSON"))?;
    Ok(strict.to_json())
}

fn language_contract() -> Result<Value> {
    let profile = crate::language::language_profile(2).unwrap();
    let schema = include_bytes!(
        "../../../../fixtures/clickstack-language/table-capacity-contract/language-schema-v2.canonical.json"
    );
    let semantics = include_bytes!(
        "../../../../fixtures/clickstack-language/table-capacity-contract/semantics-v2.canonical.json"
    );
    need(
        crate::hex_sha256(schema) == profile.language_schema_sha256
            && crate::hex_sha256(semantics) == profile.semantics_sha256,
        "MA_CONTRACT_INVALID",
        "embedded language contract pins",
    )?;
    Ok(
        json!({"language_version":2,"schema_sha256":profile.language_schema_sha256,
        "semantics_sha256":profile.semantics_sha256,"schema":parse(schema,32768)?,
        "semantics":parse(semantics,32768)?}),
    )
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DeclarationTarget {
    pub section: String,
    pub id: String,
}

macro_rules! token {
    ($name:ident) => {
        #[derive(Debug)]
        pub struct $name {
            value: Value,
        }
        impl $name {
            pub fn audit(&self) -> Value {
                self.value.clone()
            }
            pub fn id(&self) -> String {
                sha(&self.value)
            }
        }
    };
}
token!(ModuleIntent);
token!(ModuleContext);
token!(ModuleEditPlan);
/// A successful real qualification; audit JSON cannot recreate this authority.
/// ```compile_fail
/// use click_core::module_authoring::ModuleVerification;
/// let _: ModuleVerification = serde_json::from_str("{}").unwrap();
/// ```
#[derive(Debug)]
pub struct ModuleVerification {
    value: Value,
    semantic_trace_sha256: Option<String>,
}
impl ModuleVerification {
    pub fn audit(&self) -> Value {
        self.value.clone()
    }
    pub fn id(&self) -> String {
        sha(&self.value)
    }
    pub(crate) fn semantic_trace_sha256(&self) -> Option<&str> {
        self.semantic_trace_sha256.as_deref()
    }
}
#[derive(Debug)]
pub struct ModuleCandidate {
    bundle: ModuleBundle,
    chain: Value,
}
impl ModuleCandidate {
    pub fn bundle(&self) -> &ModuleBundle {
        &self.bundle
    }
    pub fn audit(&self) -> Value {
        json!({"chain":self.chain,"candidate_root":self.bundle.root(),"bundle":self.bundle.audit()})
    }
}

/// Stateful local qualification authority. Only the explicit feature exposes it.
/// ```compile_fail
/// use click_core::module_authoring::ModuleSession;
/// let _: ModuleSession = serde_json::from_str("{}").unwrap();
/// ```
#[derive(Debug)]
pub struct ModuleSession {
    source: ModuleBundle,
    task_hash: String,
    scope: BTreeSet<String>,
    profile: VerifierProfile,
    toolchain: Toolchain,
    session_id: String,
}
impl ModuleSession {
    pub fn admit_test(
        source: ModuleBundle,
        task: &str,
        scope: Vec<String>,
        profile: VerifierProfile,
        toolchain: Toolchain,
    ) -> Result<Self> {
        need(
            source.value["program"]["language_version"] == 2,
            "MA_PROFILE_INVALID",
            "first authoring profile requires LanguageV2",
        )?;
        need(
            !task.is_empty() && task.len() <= 16_384,
            "MA_RESOURCE_LIMIT",
            "task bytes",
        )?;
        need(
            !scope.is_empty() && scope.len() <= 64,
            "MA_SCOPE_DENIED",
            "scope",
        )?;
        let scope_set: BTreeSet<_> = scope.iter().cloned().collect();
        need(
            scope_set.len() == scope.len()
                && scope
                    .iter()
                    .all(|n| source.value["modules"].get(n).is_some()),
            "MA_SCOPE_DENIED",
            "scope membership",
        )?;
        profile.validate()?;
        toolchain.verify()?;
        let task_hash = crate::hex_sha256(task.as_bytes());
        let session_id = sha(
            &json!({"source":source.root(),"task":task_hash,"scope":scope_set,"profile":profile,"toolchain":toolchain}),
        );
        Ok(Self {
            source,
            task_hash,
            scope: scope_set,
            profile,
            toolchain,
            session_id,
        })
    }
    pub fn source(&self) -> &ModuleBundle {
        &self.source
    }
    pub(crate) fn project_profile(&self) -> &VerifierProfile {
        &self.profile
    }
    pub(crate) fn project_tools(&self) -> &Toolchain {
        &self.toolchain
    }
    pub fn resolve(&self, proposal: &[u8]) -> Result<ModuleIntent> {
        let v = parse(proposal, 32_768)?;
        bundle::exact(&v, &["targets"])?;
        let targets: Vec<DeclarationTarget> = serde_json::from_value(v["targets"].clone())
            .map_err(|_| err("MA_INTENT_INVALID", "targets"))?;
        need(targets.len() <= 16, "MA_RESOURCE_LIMIT", "targets")?;
        let all = self.source.declarations();
        let mut unique = BTreeSet::new();
        let mut resolved = Vec::new();
        for target in targets {
            need(
                unique.insert(target.clone()),
                "MA_INTENT_INVALID",
                "duplicate target",
            )?;
            let Some((owner, _)) = all.get(&(target.section.clone(), target.id.clone())) else {
                return Ok(ModuleIntent {
                    value: json!({"status":"UNKNOWN","session":self.session_id,"reason":"TARGET_MISSING"}),
                });
            };
            need(
                self.scope.contains(owner),
                "MA_SCOPE_DENIED",
                "target owner",
            )?;
            resolved.push(target);
        }
        resolved.sort();
        Ok(ModuleIntent {
            value: json!({"status":if resolved.is_empty(){"UNKNOWN"}else{"RESOLVED"},"session":self.session_id,"base_root":self.source.root(),"task_sha256":self.task_hash,"targets":resolved}),
        })
    }
    fn verify_intent(&self, i: &ModuleIntent) -> Result<Vec<DeclarationTarget>> {
        need(
            i.value["session"] == self.session_id
                && i.value["status"] == "RESOLVED"
                && i.value["base_root"] == self.source.root(),
            "MA_INTENT_REQUIRED",
            "resolved session-bound intent",
        )?;
        let expected = self.resolve(&canonical(&json!({"targets":i.value["targets"]})))?;
        need(
            expected.value == i.value,
            "MA_INTENT_INVALID",
            "intent binding",
        )?;
        serde_json::from_value(i.value["targets"].clone())
            .map_err(|_| err("MA_INTENT_INVALID", "targets"))
    }
    pub fn context(&self, i: &ModuleIntent) -> Result<ModuleContext> {
        let targets = self.verify_intent(i)?;
        let all = self.source.declarations();
        let mut impact: BTreeSet<String> = targets
            .iter()
            .map(|t| all[&(t.section.clone(), t.id.clone())].0.clone())
            .collect();
        loop {
            let before = impact.len();
            for (name, module) in self.source.value["modules"].as_object().unwrap() {
                let imports: Vec<_> = module["imports"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                if impact.contains(name) {
                    impact.extend(imports.iter().map(|n| (*n).to_owned()));
                }
                if imports.iter().any(|n| impact.contains(*n)) {
                    impact.insert(name.clone());
                }
            }
            if impact.len() == before {
                break;
            }
        }
        // Return executable source only for target owners and their imports.
        // Conservative reverse-import impact remains recorded separately and
        // does not change the obligation to execute every pinned scenario.
        let mut selected: BTreeSet<String> = targets
            .iter()
            .map(|t| all[&(t.section.clone(), t.id.clone())].0.clone())
            .collect();
        loop {
            let before = selected.len();
            for name in selected.clone() {
                selected.extend(
                    self.source.value["modules"][&name]["imports"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned),
                );
            }
            if selected.len() == before {
                break;
            }
        }
        let modules: BTreeMap<_, _> = selected
            .iter()
            .map(|n| (n.clone(), self.source.value["modules"][n].clone()))
            .collect();
        let hashes:Vec<_>=targets.iter().map(|t|json!({"section":t.section,"id":t.id,"sha256":sha(&all[&(t.section.clone(),t.id.clone())].1)})).collect();
        let value = json!({"session":self.session_id,"intent_id":i.id(),"base_root":self.source.root(),"source_root":self.source.source_root(),"targets":targets,"declaration_hashes":hashes,"modules":modules,"impact_modules":impact,"profile_sha256":sha(&serde_json::to_value(&self.profile).unwrap()),"language_contract":language_contract()?,"obligations":"ALL_PINNED_SCENARIO_PREFIXES"});
        need(
            canonical(&value).len() <= 262_144,
            "MA_RESOURCE_LIMIT",
            "context bytes",
        )?;
        Ok(ModuleContext { value })
    }
    /// Untrusted input template. Current replacements are rejected as no-ops.
    pub fn proposal_template(&self, i: &ModuleIntent, c: &ModuleContext) -> Result<Value> {
        need(
            self.context(i)?.value == c.value,
            "MA_CONTEXT_INVALID",
            "template context binding",
        )?;
        let all = self.source.declarations();
        let operations: Vec<_> = self
            .verify_intent(i)?
            .iter()
            .map(|t| {
                let old = &all[&(t.section.clone(), t.id.clone())].1;
                json!({"kind":"REPLACE_DECLARATION","section":t.section,"id":t.id,
                "expected_declaration_sha256":sha(old),"replacement":old})
            })
            .collect();
        Ok(json!({"intent":{"targets":i.value["targets"]},"plan":{
            "base_root":self.source.root(),"context_id":c.id(),"operations":operations}}))
    }
    pub fn plan(
        &self,
        i: &ModuleIntent,
        c: &ModuleContext,
        proposal: &[u8],
    ) -> Result<ModuleEditPlan> {
        need(
            self.context(i)?.value == c.value,
            "MA_CONTEXT_INVALID",
            "context binding",
        )?;
        let v = parse(proposal, 262_144)?;
        bundle::exact(&v, &["base_root", "context_id", "operations"])?;
        need(
            v["base_root"] == self.source.root() && v["context_id"] == c.id(),
            "MA_STALE_ROOT",
            "proposal base/context",
        )?;
        let ops = v["operations"]
            .as_array()
            .ok_or_else(|| err("MA_PLAN_INVALID", "operations"))?;
        need(
            !ops.is_empty() && ops.len() <= 16,
            "MA_RESOURCE_LIMIT",
            "operations",
        )?;
        let targets = self.verify_intent(i)?;
        let all = self.source.declarations();
        let mut seen = BTreeSet::new();
        let mut rollback = Vec::new();
        for op in ops {
            bundle::exact(
                op,
                &[
                    "kind",
                    "section",
                    "id",
                    "expected_declaration_sha256",
                    "replacement",
                ],
            )?;
            need(
                op["kind"] == "REPLACE_DECLARATION",
                "MA_PLAN_INVALID",
                "operation kind",
            )?;
            let t = DeclarationTarget {
                section: op["section"]
                    .as_str()
                    .ok_or_else(|| err("MA_PLAN_INVALID", "section"))?
                    .to_owned(),
                id: op["id"]
                    .as_str()
                    .ok_or_else(|| err("MA_PLAN_INVALID", "id"))?
                    .to_owned(),
            };
            need(
                targets.contains(&t) && seen.insert(t.clone()),
                "MA_TARGET_DENIED",
                "outside cone or duplicate",
            )?;
            let old = &all[&(t.section.clone(), t.id.clone())].1;
            need(
                op["expected_declaration_sha256"] == sha(old),
                "MA_PRECONDITION_MISMATCH",
                "declaration hash",
            )?;
            let new = &op["replacement"];
            need(
                new.is_object()
                    && new[bundle::identity(&t.section)] == t.id
                    && (t.section != "types" || new["kind"] == old["kind"]),
                "MA_PLAN_INVALID",
                "declaration identity/kind",
            )?;
            need(new != old, "MA_NO_OP", "unchanged declaration")?;
            rollback.push(json!({"kind":"REPLACE_DECLARATION","section":t.section,"id":t.id,"expected_declaration_sha256":sha(new),"replacement":old}));
        }
        need(
            seen.len() == targets.len(),
            "MA_PLAN_INVALID",
            "unfulfilled declared target",
        )?;
        Ok(ModuleEditPlan {
            value: json!({"session":self.session_id,"intent_id":i.id(),"context_id":c.id(),"base_root":self.source.root(),"operations":ops,"rollback":rollback,"impact_modules":c.value["impact_modules"],"profile_sha256":c.value["profile_sha256"]}),
        })
    }
    pub fn materialize(
        &self,
        i: &ModuleIntent,
        c: &ModuleContext,
        p: &ModuleEditPlan,
    ) -> Result<ModuleCandidate> {
        let proposal = json!({"base_root":p.value["base_root"],"context_id":p.value["context_id"],"operations":p.value["operations"]});
        need(
            self.plan(i, c, &canonical(&proposal))?.value == p.value,
            "MA_PLAN_INVALID",
            "plan binding",
        )?;
        let replacements = p.value["operations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|op| {
                (
                    op["section"].as_str().unwrap().to_owned(),
                    op["id"].as_str().unwrap().to_owned(),
                    op["replacement"].clone(),
                )
            })
            .collect::<Vec<_>>();
        let bundle = self.source.replace(&replacements)?;
        need(
            bundle.root() != self.source.root(),
            "MA_NO_OP",
            "candidate unchanged",
        )?;
        Ok(ModuleCandidate {
            chain: json!({"session":self.session_id,"intent_id":i.id(),"context_id":c.id(),"plan_id":p.id(),"candidate_root":bundle.root()}),
            bundle,
        })
    }
    pub fn qualify(
        &self,
        i: &ModuleIntent,
        c: &ModuleContext,
        p: &ModuleEditPlan,
        candidate: &ModuleCandidate,
    ) -> Result<ModuleVerification> {
        let expected = self.materialize(i, c, p)?;
        need(
            expected.chain == candidate.chain
                && expected.bundle.canonical_bytes() == candidate.bundle.canonical_bytes(),
            "MA_CANDIDATE_INVALID",
            "candidate binding",
        )?;
        let report = qualify::execute(&candidate.bundle, &self.profile, &self.toolchain)?;
        let execution = report.audit;
        let value = json!({"domain":"clickstack.module-verification","schema_version":1,"authority":"TEST_ONLY_ADMITTED_ROOT","release_authorized":false,"chain":candidate.chain,"task_sha256":self.task_hash,"base_root":self.source.root(),"candidate_root":candidate.bundle.root(),"source_root":candidate.bundle.source_root(),"flat_sha256":crate::hex_sha256(&candidate.bundle.program_bytes()),"profile":self.profile,"toolchain":self.toolchain,"execution":execution,"status":"PASS"});
        need(
            canonical(&value).len() <= 12_000,
            "MA_RESOURCE_LIMIT",
            "durable verification bytes",
        )?;
        Ok(ModuleVerification {
            value,
            semantic_trace_sha256: report.semantic_trace_sha256,
        })
    }
    pub fn commit_verified(
        &self,
        repository: &ModuleRepository,
        i: &ModuleIntent,
        c: &ModuleContext,
        p: &ModuleEditPlan,
        candidate: &ModuleCandidate,
        v: &ModuleVerification,
    ) -> Result<CommitReceipt> {
        let expected = self.materialize(i, c, p)?;
        need(
            expected.chain == candidate.chain
                && expected.bundle.canonical_bytes() == candidate.bundle.canonical_bytes(),
            "MA_CANDIDATE_INVALID",
            "candidate binding",
        )?;
        need(
            v.value["chain"] == candidate.chain
                && v.value["base_root"] == self.source.root()
                && v.value["candidate_root"] == candidate.bundle.root()
                && v.value["profile"] == serde_json::to_value(&self.profile).unwrap()
                && v.value["toolchain"] == serde_json::to_value(&self.toolchain).unwrap()
                && v.value["status"] == "PASS",
            "MA_RECEIPT_INVALID",
            "verified binding",
        )?;
        need(
            v.value["domain"] == "clickstack.module-verification"
                && v.value["schema_version"] == 1
                && v.value["authority"] == "TEST_ONLY_ADMITTED_ROOT"
                && v.value["release_authorized"] == false
                && v.value["task_sha256"] == self.task_hash
                && v.value["source_root"] == candidate.bundle.source_root()
                && v.value["flat_sha256"] == crate::hex_sha256(&candidate.bundle.program_bytes()),
            "MA_RECEIPT_INVALID",
            "verification identity",
        )?;
        let expected_root = RootRef::Hash {
            value: self.source.root().to_owned(),
        };
        self.toolchain.verify()?;
        crate::mutation::commit_module(
            &candidate.bundle,
            &repository.handle,
            expected_root,
            &v.value,
            false,
        )
    }
}

pub fn initialize_test_repository(
    bundle: &ModuleBundle,
    repository: &ModuleRepository,
) -> Result<CommitReceipt> {
    let checked = ModuleBundle::parse(bundle.canonical_bytes())?;
    let evidence = json!({"domain":"clickstack.module-initial-admission","schema_version":1,"candidate_root":bundle.root(),"authority":"TEST_ONLY_ADMITTED_ROOT","release_authorized":false});
    crate::mutation::commit_module(
        &checked,
        &repository.handle,
        RootRef::Absent,
        &evidence,
        true,
    )
}

pub(super) fn module_mutation_id(
    expected: &RootRef,
    candidate: &str,
    verification: &Value,
) -> String {
    sha(
        &json!({"domain":"clickstack.module-mutation.intent","schema_version":1,"expected_root":expected,"candidate_root":{"kind":"HASH","value":candidate},"verification_sha256":sha(verification)}),
    )
}

#[cfg(test)]
pub(crate) mod tests;
