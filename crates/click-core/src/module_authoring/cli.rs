use super::*;

/// Local qualification adapter. The operator pins the entire admission before AI
/// proposals; each invocation reconstructs all opaque stages inside the kernel.
pub fn run_test_cli(
    action: &str,
    admission: &[u8],
    admitted_sha256: Option<&str>,
    proposal: Option<&[u8]>,
) -> Result<Value> {
    if action == "assemble" {
        let source = parse(admission, 2_359_296)?;
        bundle::exact(&source, &["manifest", "modules"])?;
        let program = bundle::assemble(&source["manifest"], &source["modules"])?;
        crate::language::VerifiedProgram::parse(&canonical(&program))
            .map_err(|d| err("MA_PROGRAM_INVALID", &d.code))?;
        // Full-size conformance is available even when a duplicated bundle exceeds 1MiB.
        return Ok(
            json!({"program":program,"flat_sha256":crate::hex_sha256(&bundle::file_bytes(&program))}),
        );
    }
    need(
        ["init", "read", "context", "qualify", "commit"].contains(&action),
        "MA_WIRE_INVALID",
        "action",
    )?;
    need(
        admission.len() <= 2_097_152
            && Some(crate::hex_sha256(admission).as_str()) == admitted_sha256,
        "MA_ADMISSION_INVALID",
        "operator admission pin",
    )?;
    let a = parse(admission, 2_097_152)?;
    bundle::exact(
        &a,
        &[
            "domain",
            "schema_version",
            "authority",
            "release_authorized",
            "source",
            "task",
            "scope",
            "profile",
            "toolchain",
            "repository",
        ],
    )?;
    need(
        a["domain"] == "clickstack.module-authoring-admission"
            && a["schema_version"] == 1
            && a["authority"] == "TEST_ONLY_ADMITTED_ROOT"
            && a["release_authorized"] == false,
        "MA_ADMISSION_INVALID",
        "test admission identity",
    )?;
    bundle::exact(&a["source"], &["manifest", "modules"])?;
    let source = ModuleBundle::from_source(
        a["source"]["manifest"].clone(),
        a["source"]["modules"].clone(),
    )?;
    let path = a["repository"]
        .as_str()
        .ok_or_else(|| err("MA_ADMISSION_INVALID", "repository"))?;
    need(
        Path::new(path).is_absolute(),
        "MA_ADMISSION_INVALID",
        "absolute repository",
    )?;
    let repository = ModuleRepository::open_test(Path::new(path))?;
    if action == "init" {
        return Ok(
            serde_json::to_value(initialize_test_repository(&source, &repository)?).unwrap(),
        );
    }
    if action == "read" {
        return Ok(repository.read()?.audit());
    }
    let session = ModuleSession::admit_test(
        source,
        a["task"]
            .as_str()
            .ok_or_else(|| err("MA_ADMISSION_INVALID", "task"))?,
        serde_json::from_value(a["scope"].clone())
            .map_err(|_| err("MA_ADMISSION_INVALID", "scope"))?,
        serde_json::from_value(a["profile"].clone())
            .map_err(|_| err("MA_PROFILE_INVALID", "profile"))?,
        serde_json::from_value(a["toolchain"].clone())
            .map_err(|_| err("MA_TOOLCHAIN_INVALID", "tools"))?,
    )?;
    let v = parse(proposal.unwrap_or_default(), 294_912)?;
    bundle::exact(
        &v,
        if action == "context" {
            &["intent"]
        } else {
            &["intent", "plan"]
        },
    )?;
    let intent = session.resolve(&canonical(&v["intent"]))?;
    if intent.audit()["status"] != "RESOLVED" {
        return Ok(json!({"intent":intent.audit()}));
    }
    let context = session.context(&intent)?;
    if action == "context" {
        return Ok(
            json!({"intent":intent.audit(),"context_id":context.id(),"context":context.audit(),"proposal_template":session.proposal_template(&intent,&context)?}),
        );
    }
    let plan = session.plan(&intent, &context, &canonical(&v["plan"]))?;
    let candidate = session.materialize(&intent, &context, &plan)?;
    let verification = session.qualify(&intent, &context, &plan, &candidate)?;
    if action == "qualify" {
        return Ok(
            json!({"plan":plan.audit(),"candidate":candidate.audit(),"verification":verification.audit()}),
        );
    }
    need(action == "commit", "MA_WIRE_INVALID", "action")?;
    let receipt = session.commit_verified(
        &repository,
        &intent,
        &context,
        &plan,
        &candidate,
        &verification,
    )?;
    let stored = repository.read()?;
    need(
        stored.root() == candidate.bundle().root(),
        "MA_STALE_ROOT",
        "post-commit current root changed",
    )?;
    Ok(
        json!({"receipt":receipt,"verification":verification.audit(),"stored_root":stored.root(),"stored_source_root":stored.source_root()}),
    )
}
