use click_core::language::{
    CommandInput, Diagnostic, GraphFrontendSpec, GraphValueType, LoaderPolicy,
    QualificationManifest, QualificationReceipt, Session, VerifiedArtifact, VerifiedProgram,
    compile_typed_graph, language_profile, parse_canonical_wire,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::process::ExitCode;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Project {
    application: Vec<String>,
    domain: String,
    entrypoints: Entrypoints,
    language_schema_sha256: String,
    language_version: u32,
    program_root: String,
    qualification: Qualification,
    schema_version: u32,
    semantics_sha256: String,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Entrypoints {
    commands: Vec<String>,
    deadlines: Vec<String>,
    projections: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Qualification {
    authority: String,
    manifest: String,
    manifest_sha256: String,
    profile: String,
    receipt: String,
    receipt_sha256: String,
    release_authorized: bool,
}

#[derive(Debug, Serialize)]
struct BuildApplication {
    artifact: String,
    path: String,
    sha256: String,
}

#[derive(Debug, Serialize)]
struct BuildManifest {
    applications: Vec<BuildApplication>,
    authority: String,
    domain: &'static str,
    language_schema_sha256: String,
    language_version: u32,
    program_root: String,
    qualification_manifest: String,
    qualification_manifest_sha256: String,
    qualification_receipt: String,
    qualification_receipt_sha256: String,
    schema_version: u32,
    semantics_sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RunFixture {
    program: String,
    session_id: String,
    initial_state: Option<Value>,
    operations: Vec<Operation>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Operation {
    Command {
        command_id: String,
        event_id: String,
        expected_state_version: u64,
        input: Value,
    },
    AdvanceTime {
        authoritative_now_ms: u64,
    },
    Project {
        projection_id: String,
    },
}

fn main() -> ExitCode {
    let result = run();
    let value = match result {
        Ok(value) => value,
        Err(error) => json!({"diagnostics":[error],"ok":false,"program_root":zero_root()}),
    };
    match serde_json::to_string(&value) {
        Ok(line) => println!("{line}"),
        Err(error) => eprintln!("{error}"),
    }
    if value.get("ok").and_then(Value::as_bool) == Some(false) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn run() -> Result<Value, Diagnostic> {
    let args: Vec<String> = env::args().skip(1).collect();
    let command = args.first().ok_or_else(|| wire("command"))?;
    let values = flags(&args[1..])?;
    match command.as_str() {
        "surface" => {
            let version = values
                .get("language-version")
                .map(|v| v.parse::<u32>().map_err(|_| wire("language-version")))
                .transpose()?
                .unwrap_or(1);
            let profile = language_profile(version)
                .ok_or_else(|| Diagnostic::new("CL_UNKNOWN_SCHEMA", "surface"))?;
            Ok(surface(profile))
        }
        "validate" => validate_command(required_flag(&values, "project")?),
        "build" => build_command(
            required_flag(&values, "project")?,
            required_flag(&values, "out")?,
        ),
        "run" => run_command(
            required_flag(&values, "artifact")?,
            required_flag(&values, "fixture")?,
            required_flag(&values, "authority")?,
        ),
        "lower-graph" => lower_graph_command(
            required_flag(&values, "source")?,
            required_flag(&values, "spec")?,
            required_flag(&values, "out")?,
        ),
        "graph-domain" => graph_domain_command(
            required_flag(&values, "source")?,
            required_flag(&values, "spec")?,
            required_flag(&values, "out")?,
        ),
        _ => Err(wire("unknown command")),
    }
}

fn graph_domain_command(source: &str, spec: &str, output: &str) -> Result<Value, Diagnostic> {
    let source = fs::read(source).map_err(io_error)?;
    let spec: GraphFrontendSpec =
        serde_json::from_slice(&fs::read(spec).map_err(io_error)?).map_err(json_error)?;
    let executable = compile_typed_graph(&source, &spec)?;
    let mut case_count = 1_u64;
    for field in &spec.inputs {
        let size = match field.value_type {
            GraphValueType::Bool => 2,
            GraphValueType::BoundedU64 { min, max } => max
                .checked_sub(min)
                .and_then(|value| value.checked_add(1))
                .ok_or_else(|| Diagnostic::new("CL_RESOURCE_LIMIT", "graph domain"))?,
        };
        case_count = case_count
            .checked_mul(size)
            .filter(|value| *value <= 1_000_000)
            .ok_or_else(|| Diagnostic::new("CL_RESOURCE_LIMIT", "graph domain"))?;
    }
    let file = fs::File::create(output).map_err(io_error)?;
    let mut writer = BufWriter::new(file);
    let mut input = serde_json::Map::new();
    let mut written = 0_u64;
    write_graph_domain_cases(
        &mut writer,
        &spec,
        &executable.program,
        0,
        &mut input,
        &mut written,
    )?;
    writer.flush().map_err(io_error)?;
    if written != case_count {
        return Err(Diagnostic::new("CL_RESOURCE_LIMIT", "graph domain count"));
    }
    let mut boundary_cases = Vec::new();
    for (boundary_index, field) in spec.inputs.iter().enumerate() {
        let GraphValueType::BoundedU64 { max, .. } = field.value_type else {
            continue;
        };
        let Some(outside) = max.checked_add(1) else {
            continue;
        };
        let mut boundary_input = serde_json::Map::new();
        for input_field in &spec.inputs {
            let value = match input_field.value_type {
                GraphValueType::Bool => Value::Bool(false),
                GraphValueType::BoundedU64 { min, .. } => json!(min),
            };
            boundary_input.insert(input_field.field.clone(), value);
        }
        boundary_input.insert(field.field.clone(), json!(outside));
        let input = Value::Object(boundary_input);
        let (native, native_envelope) = execute_graph_command(
            &spec,
            &executable.program,
            input.clone(),
            format!("boundary-{boundary_index}"),
        )?;
        boundary_cases.push(json!({
            "field":field.field,
            "input":input,
            "native":native,
            "native_envelope":native_envelope
        }));
    }
    Ok(json!({
        "boundary_cases":boundary_cases,
        "cases":written,
        "diagnostics":[],
        "ir_sha256":executable.canonical_ir_sha256,
        "ok":true,
        "program_sha256":sha256(&executable.program_bytes),
        "source_sha256":sha256(&source),
        "source_to_ir":executable.source_to_ir,
    }))
}

fn write_graph_domain_cases(
    writer: &mut impl Write,
    spec: &GraphFrontendSpec,
    program: &VerifiedProgram,
    index: usize,
    input: &mut serde_json::Map<String, Value>,
    written: &mut u64,
) -> Result<(), Diagnostic> {
    if index < spec.inputs.len() {
        let field = &spec.inputs[index];
        match field.value_type {
            GraphValueType::Bool => {
                for value in [false, true] {
                    input.insert(field.field.clone(), json!(value));
                    write_graph_domain_cases(writer, spec, program, index + 1, input, written)?;
                }
            }
            GraphValueType::BoundedU64 { min, max } => {
                for value in min..=max {
                    input.insert(field.field.clone(), json!(value));
                    write_graph_domain_cases(writer, spec, program, index + 1, input, written)?;
                }
            }
        }
        input.remove(&field.field);
        return Ok(());
    }
    let input_value = Value::Object(input.clone());
    let (native, native_envelope) = execute_graph_command(
        spec,
        program,
        input_value.clone(),
        format!("domain-{written}"),
    )?;
    serde_json::to_writer(
        &mut *writer,
        &json!({"input":input_value,"native":native,"native_envelope":native_envelope}),
    )
    .map_err(json_error)?;
    writer.write_all(b"\n").map_err(io_error)?;
    *written += 1;
    Ok(())
}

fn execute_graph_command(
    spec: &GraphFrontendSpec,
    program: &VerifiedProgram,
    input: Value,
    session_id: String,
) -> Result<(Value, Value), Diagnostic> {
    let mut session = Session::start(program.clone(), session_id, None)?;
    Ok(
        match session.apply_command(CommandInput {
            command_id: spec.command_id.clone(),
            event_id: "domain-event".into(),
            expected_state_version: 0,
            input,
        }) {
            Ok(receipt) => {
                let projection = session.default_projection()?;
                (
                    json!({"state":projection}),
                    json!({"kind":"COMMAND_APPLIED","projection":projection,"receipt":receipt}),
                )
            }
            Err(error) => (
                json!({"error":{"code":error.code,"details":error.details}}),
                json!({"diagnostic":error}),
            ),
        },
    )
}

fn lower_graph_command(source: &str, spec: &str, output: &str) -> Result<Value, Diagnostic> {
    let source = fs::read(source).map_err(io_error)?;
    let spec: GraphFrontendSpec =
        serde_json::from_slice(&fs::read(spec).map_err(io_error)?).map_err(json_error)?;
    let executable = compile_typed_graph(&source, &spec)?;
    fs::write(output, &executable.program_bytes).map_err(io_error)?;
    Ok(json!({
        "diagnostics":[],
        "ir_sha256":executable.canonical_ir_sha256,
        "ok":true,
        "program_root":executable.program.source_id(),
        "sha256":sha256(&executable.program_bytes),
    }))
}

fn validate_command(project_path: &str) -> Result<Value, Diagnostic> {
    let (project, programs, _, _) = load_project(Path::new(project_path))?;
    Ok(
        json!({"diagnostics":[],"ok":true,"program_root":project.program_root,"programs":programs.len()}),
    )
}

fn build_command(project_path: &str, output: &str) -> Result<Value, Diagnostic> {
    let project_path = Path::new(project_path);
    let (project, programs, qualification_manifest_bytes, receipt_bytes) =
        load_project(project_path)?;
    let output = Path::new(output);
    fs::create_dir_all(output.join("programs")).map_err(io_error)?;
    let mut applications = Vec::new();
    for (index, (path, bytes, _)) in programs.iter().enumerate() {
        let artifact = format!("programs/{index:03}.json");
        fs::write(output.join(&artifact), bytes).map_err(io_error)?;
        applications.push(BuildApplication {
            artifact,
            path: path.clone(),
            sha256: sha256(bytes),
        });
    }
    let qualification_manifest_name = "qualification-manifest.json";
    fs::write(
        output.join(qualification_manifest_name),
        &qualification_manifest_bytes,
    )
    .map_err(io_error)?;
    let receipt_name = "qualification-receipt.json";
    fs::write(output.join(receipt_name), &receipt_bytes).map_err(io_error)?;
    let manifest = BuildManifest {
        applications,
        authority: project.qualification.authority,
        domain: "clickstack.language-build-manifest",
        language_schema_sha256: project.language_schema_sha256,
        language_version: project.language_version,
        program_root: project.program_root.clone(),
        qualification_manifest: qualification_manifest_name.into(),
        qualification_manifest_sha256: sha256(&qualification_manifest_bytes),
        qualification_receipt: receipt_name.into(),
        qualification_receipt_sha256: sha256(&receipt_bytes),
        schema_version: 1,
        semantics_sha256: project.semantics_sha256,
    };
    let manifest_bytes = serde_json::to_vec(&manifest).map_err(json_error)?;
    fs::write(output.join("manifest.json"), &manifest_bytes).map_err(io_error)?;
    Ok(
        json!({"artifact":"manifest.json","diagnostics":[],"ok":true,"program_root":project.program_root,"sha256":sha256(&manifest_bytes)}),
    )
}

fn run_command(artifact: &str, fixture: &str, authority: &str) -> Result<Value, Diagnostic> {
    let manifest_path = Path::new(artifact);
    let manifest_bytes = fs::read(manifest_path).map_err(io_error)?;
    let manifest: BuildManifestRead =
        serde_json::from_slice(&manifest_bytes).map_err(json_error)?;
    let profile = language_profile(manifest.language_version)
        .ok_or_else(|| Diagnostic::new("CL_QUALIFICATION_REQUIRED", "manifest identity"))?;
    if manifest.domain != "clickstack.language-build-manifest"
        || manifest.schema_version != 1
        || manifest.authority != authority
        || manifest.language_schema_sha256 != profile.language_schema_sha256
        || manifest.semantics_sha256 != profile.semantics_sha256
    {
        return Err(Diagnostic::new(
            "CL_QUALIFICATION_REQUIRED",
            "manifest identity",
        ));
    }
    let fixture: RunFixture =
        serde_json::from_slice(&fs::read(fixture).map_err(io_error)?).map_err(json_error)?;
    let application = manifest
        .applications
        .iter()
        .find(|value| value.path == fixture.program || value.artifact == fixture.program)
        .ok_or_else(|| Diagnostic::new("CL_UNKNOWN_REFERENCE", &fixture.program))?;
    let root = manifest_path.parent().unwrap_or_else(|| Path::new("."));
    let program_bytes = fs::read(root.join(&application.artifact)).map_err(io_error)?;
    if sha256(&program_bytes) != application.sha256 {
        return Err(Diagnostic::new("CL_QUALIFICATION_REQUIRED", "program hash"));
    }
    let receipt_bytes = fs::read(root.join(&manifest.qualification_receipt)).map_err(io_error)?;
    if sha256(&receipt_bytes) != manifest.qualification_receipt_sha256 {
        return Err(Diagnostic::new("CL_QUALIFICATION_REQUIRED", "receipt hash"));
    }
    let qualification_manifest_file =
        fs::read(root.join(&manifest.qualification_manifest)).map_err(io_error)?;
    if sha256(&qualification_manifest_file) != manifest.qualification_manifest_sha256 {
        return Err(Diagnostic::new(
            "CL_QUALIFICATION_REQUIRED",
            "qualification manifest hash",
        ));
    }
    let (_, qualification_manifest_bytes): (QualificationManifest, Vec<u8>) =
        parse_canonical_file(&qualification_manifest_file)?;
    let artifact = VerifiedArtifact::load(
        &program_bytes,
        &receipt_bytes,
        &qualification_manifest_bytes,
        &application.path,
        authority,
        LoaderPolicy::ContractQualification,
    )?;
    if artifact.program_root != manifest.program_root
        || artifact.program.language_version() != manifest.language_version
    {
        return Err(Diagnostic::new("CL_QUALIFICATION_REQUIRED", "program root"));
    }
    let mut session = Session::start_with_root(
        artifact.program,
        artifact.program_root.clone(),
        fixture.session_id,
        fixture.initial_state,
    )?;
    let mut payload = None;
    for operation in fixture.operations {
        payload = Some(match operation {
            Operation::Command {
                command_id,
                event_id,
                expected_state_version,
                input,
            } => {
                session.advance_time(session.authoritative_now_ms())?;
                let receipt = session.apply_command(CommandInput {
                    command_id,
                    event_id,
                    expected_state_version,
                    input,
                })?;
                json!({"kind":"COMMAND_APPLIED","projection":session.default_projection()?,"receipt":receipt})
            }
            Operation::AdvanceTime {
                authoritative_now_ms,
            } => {
                let receipts = session.advance_time(authoritative_now_ms)?;
                json!({"kind":"TIME_ADVANCED","projection":session.default_projection()?,"receipts":receipts})
            }
            Operation::Project { projection_id } => {
                json!({"kind":"PROJECTION","projection":session.project(&projection_id)?})
            }
        });
    }
    let payload = payload.ok_or_else(|| wire("operations"))?;
    Ok(json!({"diagnostics":[],"ok":true,"payload":payload,"program_root":manifest.program_root}))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildManifestRead {
    applications: Vec<BuildApplicationRead>,
    authority: String,
    domain: String,
    language_schema_sha256: String,
    language_version: u32,
    program_root: String,
    qualification_manifest: String,
    qualification_manifest_sha256: String,
    qualification_receipt: String,
    qualification_receipt_sha256: String,
    schema_version: u32,
    semantics_sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildApplicationRead {
    artifact: String,
    path: String,
    sha256: String,
}

fn load_project(
    path: &Path,
) -> Result<
    (
        Project,
        Vec<(String, Vec<u8>, VerifiedProgram)>,
        Vec<u8>,
        Vec<u8>,
    ),
    Diagnostic,
> {
    let bytes = fs::read(path).map_err(io_error)?;
    let project: Project = serde_json::from_slice(&bytes).map_err(json_error)?;
    let profile = language_profile(project.language_version)
        .ok_or_else(|| Diagnostic::new("CL_UNKNOWN_SCHEMA", "project"))?;
    if project.schema_version != 1
        || project.domain != "clickstack.project"
        || project.language_schema_sha256 != profile.language_schema_sha256
        || project.semantics_sha256 != profile.semantics_sha256
    {
        return Err(Diagnostic::new("CL_UNKNOWN_SCHEMA", "project"));
    }
    let root = path.parent().unwrap_or_else(|| Path::new("."));
    let mut applications = Vec::new();
    let mut pins = Vec::new();
    let mut commands = Vec::new();
    let mut deadlines = Vec::new();
    let mut projections = Vec::new();
    for relative in &project.application {
        let program_bytes = fs::read(root.join(relative)).map_err(io_error)?;
        let program = VerifiedProgram::parse(&program_bytes)?;
        let parsed: click_core::language::Program =
            serde_json::from_slice(program.canonical_bytes()).map_err(json_error)?;
        if parsed.language_version != project.language_version {
            return Err(Diagnostic::new(
                "CL_QUALIFICATION_REQUIRED",
                "program language identity",
            ));
        }
        commands.extend(parsed.commands.iter().map(|value| value.id.clone()));
        deadlines.extend(
            parsed
                .deadlines
                .iter()
                .map(|value| value.event_type.clone()),
        );
        projections.extend(parsed.projections.iter().map(|value| value.id.clone()));
        pins.push(json!({"path":relative,"sha256":sha256(&program_bytes)}));
        applications.push((relative.clone(), program_bytes, program));
    }
    pins.sort_by_key(|value| value["path"].as_str().unwrap_or("").to_string());
    let computed_root = sha256(
        &serde_json::to_vec(
            &json!({"applications":pins,"language_version":project.language_version}),
        )
        .map_err(json_error)?,
    );
    commands.sort();
    deadlines.sort();
    projections.sort();
    if computed_root != project.program_root
        || project.entrypoints
            != (Entrypoints {
                commands,
                deadlines,
                projections,
            })
    {
        return Err(Diagnostic::new("CL_QUALIFICATION_REQUIRED", "project pins"));
    }
    let manifest_bytes = fs::read(root.join(&project.qualification.manifest)).map_err(io_error)?;
    let (_, manifest_wire_bytes): (QualificationManifest, Vec<u8>) =
        parse_canonical_file(&manifest_bytes)?;
    let receipt_file = fs::read(root.join(&project.qualification.receipt)).map_err(io_error)?;
    let (receipt, receipt_bytes): (QualificationReceipt, Vec<u8>) =
        parse_canonical_file(&receipt_file)?;
    if sha256(&manifest_bytes) != project.qualification.manifest_sha256
        || sha256(&receipt_bytes) != project.qualification.receipt_sha256
        || project.qualification.release_authorized
        || project.qualification.profile != profile.qualification_profile
    {
        return Err(Diagnostic::new(
            "CL_QUALIFICATION_REQUIRED",
            "qualification pins",
        ));
    }
    if receipt.program_root != project.program_root
        || receipt.authority != project.qualification.authority
    {
        return Err(Diagnostic::new(
            "CL_QUALIFICATION_REQUIRED",
            "qualification root",
        ));
    }
    for (application_path, program_bytes, _) in &applications {
        VerifiedArtifact::load(
            program_bytes,
            &receipt_bytes,
            &manifest_wire_bytes,
            application_path,
            &project.qualification.authority,
            LoaderPolicy::ContractQualification,
        )?;
    }
    Ok((project, applications, manifest_bytes, receipt_bytes))
}

fn surface(profile: click_core::language::LanguageProfile) -> Value {
    json!({
        "commands":["validate","build","graph-domain","lower-graph","run","surface"],
        "domain":"clickstack.language-cli-surface",
        "effects":["DEADLINE_CANCEL","DEADLINE_SCHEDULE","EVENT_EMIT","STATE_READ","STATE_WRITE"],
        "expression_kinds":["add_checked","and","any","bit_set","bit_test","bool_to_u64","const","contains","count","eq","field","if","lt","lte","not","or","ref","sub_checked"],
        "language_schema_sha256":profile.language_schema_sha256,
        "language_version":profile.language_version,
        "run_operations":["command","advance_time","project"],
        "schema_version":1
        ,"semantics_sha256":profile.semantics_sha256,
        "statement_kinds":["append_bounded","cancel_deadline","emit","increment_checked","require","schedule_deadline","set"],
        "type_kinds":["bool","bounded_list","bounded_u64","branded_id","record"]
    })
}

fn flags(args: &[String]) -> Result<BTreeMap<String, String>, Diagnostic> {
    if args.len() % 2 != 0 {
        return Err(wire("flags"));
    }
    let mut output = BTreeMap::new();
    for pair in args.chunks(2) {
        let key = pair[0].strip_prefix("--").ok_or_else(|| wire("flag"))?;
        if output.insert(key.into(), pair[1].clone()).is_some() {
            return Err(wire("duplicate flag"));
        }
    }
    Ok(output)
}

fn required_flag<'a>(
    values: &'a BTreeMap<String, String>,
    name: &str,
) -> Result<&'a str, Diagnostic> {
    values
        .get(name)
        .map(String::as_str)
        .ok_or_else(|| wire(name))
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn parse_canonical_file<T: serde::de::DeserializeOwned>(
    bytes: &[u8],
) -> Result<(T, Vec<u8>), Diagnostic> {
    let wire_bytes = bytes
        .strip_suffix(b"\n")
        .ok_or_else(|| wire("canonical file must end with one LF"))?;
    let parsed = parse_canonical_wire(wire_bytes)?;
    Ok((parsed, wire_bytes.to_vec()))
}

fn wire(detail: impl Into<String>) -> Diagnostic {
    Diagnostic::new("CL_WIRE_INVALID", detail)
}

fn io_error(error: std::io::Error) -> Diagnostic {
    wire(error.to_string())
}

fn json_error(error: serde_json::Error) -> Diagnostic {
    wire(error.to_string())
}

fn zero_root() -> String {
    "0".repeat(64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture_root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("fixtures/clickstack-language")
    }

    #[test]
    fn accepted_project_validates_builds_and_runs() {
        let fixtures = fixture_root();
        let project = fixtures.join("v1/project.canonical.json");
        assert!(validate_command(project.to_str().unwrap()).is_ok());

        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let output = std::env::temp_dir().join(format!(
            "clickstack-language-cli-{}-{nonce}",
            std::process::id()
        ));
        let result = (|| {
            build_command(project.to_str().unwrap(), output.to_str().unwrap())?;
            run_command(
                output.join("manifest.json").to_str().unwrap(),
                fixtures
                    .join("implementation/generic-counter-run.json")
                    .to_str()
                    .unwrap(),
                "CONTRACT_TEST_ONLY",
            )
        })();
        let _ = fs::remove_dir_all(&output);
        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn canonical_source_file_rejects_whitespace_and_key_order_attacks() {
        let manifest =
            fs::read(fixture_root().join("v1/qualification-manifest.canonical.json")).unwrap();
        assert!(parse_canonical_file::<QualificationManifest>(&manifest).is_ok());

        let mut whitespace = b" ".to_vec();
        whitespace.extend_from_slice(&manifest);
        assert!(parse_canonical_file::<QualificationManifest>(&whitespace).is_err());

        let value: Value = serde_json::from_slice(&manifest).unwrap();
        let reordered = format!(
            "{{{}}}\n",
            value
                .as_object()
                .unwrap()
                .iter()
                .rev()
                .map(|(key, value)| format!(
                    "{}:{}",
                    serde_json::to_string(key).unwrap(),
                    serde_json::to_string(value).unwrap()
                ))
                .collect::<Vec<_>>()
                .join(",")
        );
        assert!(parse_canonical_file::<QualificationManifest>(reordered.as_bytes()).is_err());
    }
}
