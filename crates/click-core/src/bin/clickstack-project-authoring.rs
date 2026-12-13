//! Operator-pinned v2 preparation, actual qualification and local store effects.
use click_core::project_authoring::{
    PROJECT_ADMISSION_MAX_BYTES, PROJECT_EVOLUTION_MAX_BYTES, inspect_project_source_test,
    inspect_project_view_test, prepare_admission_test, qualify_admission_test,
    run_project_evolution_test, run_project_store_test,
};
use rustix::fs::{Mode, OFlags};
use serde_json::{Value, json};
use std::{fs::File, io::Read};

fn failure(code: &str, detail: &str) -> Value {
    json!({"code":code,"detail":detail,"cause_code":null})
}
fn run() -> Result<Value, Value> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 4
        || ![
            "prepare",
            "qualify",
            "init",
            "read",
            "commit",
            "inspect-source",
            "view-source",
            "evolution-analyze",
            "state-snapshot",
            "state-migrate",
        ]
        .contains(&args[0].as_str())
        || args[3] != "--test-only"
    {
        return Err(failure(
            "PA_CLI_ARGUMENTS",
            "usage: prepare|qualify PREPARATION_ADMISSION SHA --test-only; init|read|commit STORE_ADMISSION SHA --test-only; inspect-source|view-source REQUEST SHA --test-only",
        ));
    }
    let evolution =
        ["evolution-analyze", "state-snapshot", "state-migrate"].contains(&args[0].as_str());
    let max = if evolution {
        PROJECT_EVOLUTION_MAX_BYTES
    } else {
        PROJECT_ADMISSION_MAX_BYTES
    };
    let fd = rustix::fs::open(
        args[1].as_str(),
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| failure("PA_CLI_IO", "bounded regular admission file required"))?;
    let file = File::from(fd);
    let meta = file
        .metadata()
        .map_err(|_| failure("PA_CLI_IO", "admission metadata"))?;
    if !meta.is_file() || meta.len() > max as u64 {
        return Err(failure(
            "PA_RESOURCE_LIMIT",
            "bounded regular admission file required",
        ));
    }
    let mut bytes = Vec::new();
    file.take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| failure("PA_CLI_IO", "admission read"))?;
    let result = if evolution {
        run_project_evolution_test(&args[0], &bytes, &args[2])
    } else if args[0] == "prepare" {
        prepare_admission_test(&bytes, &args[2])
    } else if args[0] == "inspect-source" {
        inspect_project_source_test(&bytes, &args[2])
    } else if args[0] == "view-source" {
        inspect_project_view_test(&bytes, &args[2])
    } else if args[0] == "qualify" || args[0] == "commit" {
        let mut proposal = Vec::new();
        std::io::stdin()
            .take(294_913)
            .read_to_end(&mut proposal)
            .map_err(|_| failure("PA_CLI_IO", "proposal read"))?;
        if args[0] == "qualify" {
            qualify_admission_test(&bytes, &args[2], &proposal)
        } else {
            run_project_store_test(&args[0], &bytes, &args[2], &proposal)
        }
    } else {
        run_project_store_test(&args[0], &bytes, &args[2], &[])
    };
    result.map_err(|e| serde_json::to_value(e).expect("diagnostic"))
}
fn main() {
    let (value, code) = match run() {
        Ok(payload) => (
            json!({"ok":true,"authority":"TEST_ONLY_ADMITTED_ROOT","release_authorized":false,"payload":payload}),
            0,
        ),
        Err(diagnostic) => (json!({"ok":false,"diagnostic":diagnostic}), 1),
    };
    println!("{}", serde_json::to_string(&value).expect("envelope"));
    std::process::exit(code);
}
