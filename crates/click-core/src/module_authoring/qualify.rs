use super::{ModuleBundle, Result, canonical, err, need, parse, sha};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{
    Arc,
    atomic::{AtomicU64, AtomicUsize, Ordering},
};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ToolPin {
    pub path: String,
    pub sha256: String,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Toolchain {
    pub native: ToolPin,
    pub node: ToolPin,
    pub wasm: ToolPin,
    pub wasm_identity: ToolPin,
    pub runner: ToolPin,
    pub runner_helper: ToolPin,
}
impl Toolchain {
    pub fn verify(&self) -> Result<()> {
        for (pin, cap) in [
            (&self.native, 16_777_216),
            (&self.node, 268_435_456),
            (&self.wasm, 8_388_608),
            (&self.wasm_identity, 4096),
            (&self.runner, 32768),
            (&self.runner_helper, 32768),
        ] {
            need(
                Path::new(&pin.path).is_absolute(),
                "MA_TOOLCHAIN_INVALID",
                "absolute tool path",
            )?;
            let metadata =
                fs::metadata(&pin.path).map_err(|_| err("MA_TOOLCHAIN_INVALID", "missing tool"))?;
            need(
                metadata.is_file() && metadata.len() <= cap,
                "MA_TOOLCHAIN_INVALID",
                "bounded tool file",
            )?;
            need(
                crate::hex_sha256(
                    &fs::read(&pin.path).map_err(|_| err("MA_TOOLCHAIN_INVALID", "tool read"))?,
                ) == pin.sha256,
                "MA_TOOLCHAIN_INVALID",
                "tool hash",
            )?;
        }
        need(
            self.runner.sha256
                == crate::hex_sha256(include_bytes!(
                    "../../../../tools/wasm/run-clickstack-language.mjs"
                ))
                && self.runner_helper.sha256
                    == crate::hex_sha256(include_bytes!(
                        "../../../../tools/wasm/language-build-profile.mjs"
                    )),
            "MA_TOOLCHAIN_INVALID",
            "accepted runner code",
        )?;
        let parent = Path::new(&self.runner.path)
            .parent()
            .ok_or_else(|| err("MA_TOOLCHAIN_INVALID", "runner parent"))?;
        need(
            parent.join("language-build-profile.mjs") == Path::new(&self.runner_helper.path),
            "MA_TOOLCHAIN_INVALID",
            "runner dependency location",
        )?;
        Ok(())
    }
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub id: String,
    pub operations: Vec<Value>,
    pub expected: Value,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VerifierProfile {
    pub id: String,
    pub scenarios: Vec<Scenario>,
}
impl VerifierProfile {
    pub(super) fn validate(&self) -> Result<()> {
        need(
            !self.id.is_empty()
                && self.id.len() <= 128
                && !self.scenarios.is_empty()
                && self.scenarios.len() <= 16,
            "MA_PROFILE_INVALID",
            "profile membership",
        )?;
        need(
            self.scenarios.iter().any(|s| s.expected["ok"] == true),
            "MA_PROFILE_INVALID",
            "at least one successful runtime scenario is required",
        )?;
        let mut ids = std::collections::BTreeSet::new();
        for s in &self.scenarios {
            need(
                !s.id.is_empty()
                    && s.id.len() <= 128
                    && ids.insert(&s.id)
                    && !s.operations.is_empty()
                    && s.operations.len() <= 32,
                "MA_PROFILE_INVALID",
                "scenario identity/operations",
            )?;
            need(
                s.expected.get("ok").and_then(Value::as_bool).is_some(),
                "MA_PROFILE_INVALID",
                "expected outcome",
            )?;
            if s.expected["ok"] == true {
                super::bundle::exact(&s.expected, &["ok", "projection"])?;
                need(
                    s.expected["projection"].is_object(),
                    "MA_PROFILE_INVALID",
                    "projection oracle",
                )?;
            } else {
                super::bundle::exact(&s.expected, &["ok", "error_code"])?;
                need(
                    s.expected["error_code"]
                        .as_str()
                        .is_some_and(|s| !s.is_empty()),
                    "MA_PROFILE_INVALID",
                    "error oracle",
                )?;
            }
            for op in &s.operations {
                let keys = match op["kind"].as_str() {
                    Some("command") => vec![
                        "kind",
                        "command_id",
                        "event_id",
                        "expected_state_version",
                        "input",
                    ],
                    Some("project") => vec!["kind", "projection_id"],
                    Some("advance_time") => vec!["kind", "authoritative_now_ms"],
                    _ => return Err(err("MA_PROFILE_INVALID", "operation kind")),
                };
                super::bundle::exact(op, &keys)?;
            }
        }
        need(
            canonical(&serde_json::to_value(self).unwrap()).len() <= 6_144,
            "MA_RESOURCE_LIMIT",
            "profile bytes",
        )
    }
}
static SEQUENCE: AtomicU64 = AtomicU64::new(0);
struct Work {
    root: PathBuf,
    files: Vec<PathBuf>,
}
impl Work {
    fn new() -> Result<Self> {
        let parent = fs::canonicalize(std::env::temp_dir())
            .map_err(|_| err("MA_IO_ERROR", "temporary parent"))?;
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| err("MA_IO_ERROR", "clock"))?
            .as_nanos();
        let root = parent.join(format!(
            "clickstack-module-{}-{stamp}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).map_err(|_| err("MA_IO_ERROR", "fresh temporary directory"))?;
        Ok(Self {
            root,
            files: Vec::new(),
        })
    }
    fn write(&mut self, name: &str, bytes: &[u8]) -> Result<PathBuf> {
        let p = self.root.join(name);
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&p)
            .map_err(|_| err("MA_IO_ERROR", "fresh work file"))?;
        self.files.push(p.clone());
        f.write_all(bytes)
            .map_err(|_| err("MA_IO_ERROR", "work write"))?;
        Ok(p)
    }
}
impl Drop for Work {
    fn drop(&mut self) {
        for p in &self.files {
            let _ = fs::remove_file(p);
        }
        let _ = fs::remove_dir(&self.root);
    }
}

fn child(executable: &str, args: &[String]) -> Result<Value> {
    let mut child = Command::new(executable)
        .args(args)
        .env_clear()
        .env("LANG", "C")
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| err("MA_EXECUTION_FAILED", "spawn"))?;
    let used = Arc::new(AtomicUsize::new(0));
    let cap = 1_048_576;
    fn read<R: Read + Send + 'static>(
        mut pipe: R,
        total: Arc<AtomicUsize>,
        cap: usize,
    ) -> thread::JoinHandle<std::io::Result<Vec<u8>>> {
        thread::spawn(move || {
            let mut result = Vec::new();
            let mut b = [0u8; 4096];
            loop {
                let n = pipe.read(&mut b)?;
                if n == 0 {
                    break;
                }
                if total.fetch_add(n, Ordering::Relaxed) + n > cap {
                    break;
                }
                result.extend_from_slice(&b[..n]);
            }
            Ok(result)
        })
    }
    let output = read(child.stdout.take().unwrap(), used.clone(), cap);
    let errors = read(child.stderr.take().unwrap(), used.clone(), cap);
    let start = Instant::now();
    let mut limited = false;
    let status = loop {
        if used.load(Ordering::Relaxed) > cap || start.elapsed() > Duration::from_secs(5) {
            limited = true;
            let _ = child.kill();
            break child.wait();
        }
        match child.try_wait() {
            Ok(Some(s)) => break Ok(s),
            Ok(None) => thread::sleep(Duration::from_millis(2)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(e);
            }
        }
    };
    let out = output
        .join()
        .map_err(|_| err("MA_EXECUTION_FAILED", "output thread"))?
        .map_err(|_| err("MA_EXECUTION_FAILED", "output read"))?;
    let stderr = errors
        .join()
        .map_err(|_| err("MA_EXECUTION_FAILED", "stderr thread"))?
        .map_err(|_| err("MA_EXECUTION_FAILED", "stderr read"))?;
    need(
        !limited && used.load(Ordering::Relaxed) <= cap,
        "MA_RESOURCE_LIMIT",
        "child time/output",
    )?;
    need(stderr.is_empty(), "MA_EXECUTION_FAILED", "child stderr")?;
    let status = status.map_err(|_| err("MA_EXECUTION_FAILED", "child wait"))?;
    let v = parse(&out, cap)?;
    need(
        v["ok"].is_boolean() && status.code() == Some(if v["ok"] == true { 0 } else { 1 }),
        "MA_EXECUTION_FAILED",
        "child exit/envelope",
    )?;
    Ok(v)
}
fn normalize(mut v: Value, root: &str) -> Result<Value> {
    need(
        v["ok"].is_boolean() && v["diagnostics"].is_array(),
        "MA_EXECUTION_FAILED",
        "result shape",
    )?;
    if v["ok"] == true {
        need(
            v["program_root"] == root,
            "MA_EXECUTION_FAILED",
            "actual runtime root",
        )?;
    } else {
        need(
            v["program_root"] == root || v["program_root"] == "0".repeat(64),
            "MA_EXECUTION_FAILED",
            "error root",
        )?;
    }
    v.as_object_mut().unwrap().remove("program_root");
    Ok(v)
}
pub(super) fn execute(
    bundle: &ModuleBundle,
    profile: &VerifierProfile,
    tools: &Toolchain,
) -> Result<Value> {
    tools.verify()?;
    profile.validate()?;
    let mut work = Work::new()?;
    let bytes = bundle.program_bytes();
    let p = &bundle.value["program"];
    need(
        p["language_version"] == 2,
        "MA_PROFILE_INVALID",
        "first profile requires LanguageV2",
    )?;
    let language = crate::language::language_profile(2).unwrap();
    let applications = json!([{"path":"program.json","sha256":crate::hex_sha256(&bytes)}]);
    let program_root = sha(&json!({"applications":applications,"language_version":2}));
    let receipt = json!({"authority":"CONTRACT_TEST_ONLY","checker":"clickstack-language-contract-model-v1","domain":"clickstack.language-admissibility-receipt","language_schema_sha256":language.language_schema_sha256,"language_version":2,"program_root":program_root,"release_authorized":false,"schema_version":1,"semantics_sha256":language.semantics_sha256,"verdict":"VALID_CONTRACT_TEST_ONLY"});
    let qualification = json!({"applications":applications,"authority":"CONTRACT_TEST_ONLY","domain":"clickstack.source-qualification-manifest","language_schema_sha256":language.language_schema_sha256,"language_version":2,"production_loader_policy":"REJECT_CONTRACT_TEST_ONLY","profile":language.qualification_profile,"program_root":program_root,"receipt_sha256":sha(&receipt),"release_authorized":false,"schema_version":1,"semantics_sha256":language.semantics_sha256,"status":"VALID_CONTRACT_TEST_ONLY"});
    // This is the existing contract-test loader metadata, not release authority.
    let manifest = json!({"applications":[{"artifact":"program.json","path":"program.json","sha256":crate::hex_sha256(&bytes)}],"authority":"CONTRACT_TEST_ONLY","domain":"clickstack.language-build-manifest","language_schema_sha256":language.language_schema_sha256,"language_version":2,"program_root":program_root,"qualification_manifest":"qualification.json","qualification_manifest_sha256":crate::hex_sha256(&super::bundle::file_bytes(&qualification)),"qualification_receipt":"receipt.json","qualification_receipt_sha256":sha(&receipt),"schema_version":1,"semantics_sha256":language.semantics_sha256});
    work.write("program.json", &bytes)?;
    work.write("receipt.json", &canonical(&receipt))?;
    work.write(
        "qualification.json",
        &super::bundle::file_bytes(&qualification),
    )?;
    let artifact = work.write("manifest.json", &canonical(&manifest))?;
    let identity: Value = serde_json::from_slice(
        &fs::read(&tools.wasm_identity.path)
            .map_err(|_| err("MA_TOOLCHAIN_INVALID", "identity"))?,
    )
    .map_err(|_| err("MA_TOOLCHAIN_INVALID", "identity JSON"))?;
    let admitted_identity = sha(&identity);
    let mut native_trace = Vec::new();
    let mut wasm_trace = Vec::new();
    let mut outcomes = Vec::new();
    for (index, scenario) in profile.scenarios.iter().enumerate() {
        let mut last = None;
        for prefix in 1..=scenario.operations.len() {
            let fixture = json!({"program":"program.json","session_id":format!("module-scenario-{index}"),"operations":&scenario.operations[..prefix]});
            let fixture = work.write(
                &format!("fixture-{index}-{prefix}.json"),
                &canonical(&fixture),
            )?;
            let native = child(
                &tools.native.path,
                &[
                    "run".into(),
                    "--artifact".into(),
                    artifact.to_string_lossy().into(),
                    "--fixture".into(),
                    fixture.to_string_lossy().into(),
                    "--authority".into(),
                    "CONTRACT_TEST_ONLY".into(),
                ],
            )?;
            let wasm = child(
                &tools.node.path,
                &[
                    tools.runner.path.clone(),
                    tools.wasm.path.clone(),
                    artifact.to_string_lossy().into(),
                    fixture.to_string_lossy().into(),
                    tools.wasm_identity.path.clone(),
                    admitted_identity.clone(),
                ],
            )?;
            let native = normalize(native, &program_root)?;
            let wasm = normalize(wasm, &program_root)?;
            need(
                native == wasm,
                "MA_EXECUTION_DIVERGED",
                "Native/Wasm prefix",
            )?;
            native_trace.push(json!({"scenario":scenario.id,"prefix":prefix,"envelope":native}));
            wasm_trace.push(json!({"scenario":scenario.id,"prefix":prefix,"envelope":wasm}));
            last = Some(native);
        }
        let last = last.unwrap();
        let expected = &scenario.expected;
        need(
            last["ok"] == expected["ok"],
            "MA_ORACLE_FAILED",
            "scenario outcome",
        )?;
        if expected["ok"] == true {
            need(
                last["payload"]["projection"] == expected["projection"],
                "MA_ORACLE_FAILED",
                "scenario projection",
            )?;
        } else {
            need(
                last["diagnostics"]
                    .as_array()
                    .is_some_and(|d| d.len() == 1 && d[0]["code"] == expected["error_code"]),
                "MA_ORACLE_FAILED",
                "scenario error",
            )?;
        }
        outcomes
            .push(json!({"id":scenario.id,"result":"PASS","prefixes":scenario.operations.len()}));
    }
    tools.verify()?;
    Ok(
        json!({"backend_program_root":program_root,"native_trace_sha256":sha(&json!(native_trace)),"wasm_trace_sha256":sha(&json!(wasm_trace)),"prefixes":native_trace.len(),"scenarios":outcomes,"checks":["ASSEMBLY","TYPE_EFFECT","NATIVE_EXECUTION","WASM_DIFFERENTIAL","PRODUCT_ORACLE"]}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn child_failure_output_and_timeout_never_return_pass() {
        assert_eq!(
            child("/bin/echo", &["not-json".into()]).unwrap_err().code,
            "MA_WIRE_INVALID"
        );
        assert_eq!(
            child("/bin/echo", &["{\"ok\":false}".into()])
                .unwrap_err()
                .code,
            "MA_EXECUTION_FAILED"
        );
        assert_eq!(
            child("/usr/bin/yes", &[]).unwrap_err().code,
            "MA_RESOURCE_LIMIT"
        );
        assert_eq!(
            child("/bin/sleep", &["6".into()]).unwrap_err().code,
            "MA_RESOURCE_LIMIT"
        );
    }
    #[test]
    fn profile_oracles_and_tool_hashes_fail_closed() {
        let negative_only = VerifierProfile {
            id: "error-only".into(),
            scenarios: vec![Scenario {
                id: "case".into(),
                operations: vec![json!({"kind":"project","projection_id":"view"})],
                expected: json!({"ok":false,"error_code":"CL_QUALIFICATION_REQUIRED"}),
            }],
        };
        assert_eq!(
            negative_only.validate().unwrap_err().code,
            "MA_PROFILE_INVALID"
        );
        for expected in [
            json!({"ok":true}),
            json!({"ok":false,"projection":{}}),
            json!({"ok":true,"projection":{},"extra":true}),
        ] {
            let p = VerifierProfile {
                id: "test".into(),
                scenarios: vec![Scenario {
                    id: "case".into(),
                    operations: vec![json!({"kind":"project","projection_id":"view"})],
                    expected,
                }],
            };
            assert!(p.validate().is_err());
        }
        let pin = ToolPin {
            path: "/bin/echo".into(),
            sha256: "0".repeat(64),
        };
        let tools = Toolchain {
            native: pin.clone(),
            node: pin.clone(),
            wasm: pin.clone(),
            wasm_identity: pin.clone(),
            runner: pin.clone(),
            runner_helper: pin,
        };
        assert_eq!(tools.verify().unwrap_err().code, "MA_TOOLCHAIN_INVALID");
    }
}
