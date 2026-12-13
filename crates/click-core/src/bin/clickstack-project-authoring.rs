//! Operator-pinned v2 preparation/qualification; no source or store writes.
use click_core::project_authoring::{
    PROJECT_ADMISSION_MAX_BYTES, prepare_admission_test, qualify_admission_test,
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
        || !["prepare", "qualify"].contains(&args[0].as_str())
        || args[3] != "--test-only"
    {
        return Err(failure(
            "PA_CLI_ARGUMENTS",
            "usage: prepare|qualify ADMISSION_FILE ADMISSION_RAW_SHA256 --test-only",
        ));
    }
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
    if !meta.is_file() || meta.len() > PROJECT_ADMISSION_MAX_BYTES as u64 {
        return Err(failure(
            "PA_RESOURCE_LIMIT",
            "bounded regular admission file required",
        ));
    }
    let mut bytes = Vec::new();
    file.take(PROJECT_ADMISSION_MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| failure("PA_CLI_IO", "admission read"))?;
    let result = if args[0] == "prepare" {
        prepare_admission_test(&bytes, &args[2])
    } else {
        let mut proposal = Vec::new();
        std::io::stdin()
            .take(294_913)
            .read_to_end(&mut proposal)
            .map_err(|_| failure("PA_CLI_IO", "proposal read"))?;
        qualify_admission_test(&bytes, &args[2], &proposal)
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
