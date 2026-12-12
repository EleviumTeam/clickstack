//! Operator admission and AI proposals are distinct inputs. No serialized stage is trusted.
use click_core::module_authoring::run_test_cli;
use serde_json::{Value, json};
use std::io::{Read, Write};
fn cli_error(error: impl ToString) -> Value {
    json!({"code":"MA_CLI_ERROR","message":error.to_string(),"details":{}})
}
fn diagnostic(error: click_core::ClickError) -> Value {
    serde_json::to_value(error).unwrap()
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let result = if args.len() == 1 && args[0] == "assemble" {
        let mut bytes = Vec::new();
        std::io::stdin()
            .take(2_359_297)
            .read_to_end(&mut bytes)
            .map_err(cli_error)
            .and_then(|_| run_test_cli("assemble", &bytes, None, None).map_err(diagnostic))
    } else if args.len() == 4
        && ["init", "context", "qualify", "commit", "read"].contains(&args[0].as_str())
    {
        match std::fs::File::open(&args[1]) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(2_097_153)
                    .read_to_end(&mut bytes)
                    .map_err(cli_error)
                    .and_then(|_| {
                        let mut proposal = Vec::new();
                        std::io::stdin()
                            .take(294_913)
                            .read_to_end(&mut proposal)
                            .map_err(cli_error)?;
                        if args[3] != "--test-only" {
                            return Err(cli_error("explicit --test-only required"));
                        }
                        run_test_cli(&args[0], &bytes, Some(&args[2]), Some(&proposal))
                            .map_err(diagnostic)
                    })
            }
            Err(e) => Err(cli_error(e)),
        }
    } else {
        Err(cli_error(
            "usage: clickstack-module-authoring assemble < source.json; or ACTION ADMISSION_FILE ADMISSION_RAW_SHA256 --test-only < proposal.json",
        ))
    };
    let (value, code) = match result {
        Ok(value) => (
            json!({"ok":true,"authority":"TEST_ONLY_ADMITTED_ROOT","release_authorized":false,"payload":value}),
            0,
        ),
        Err(error) => (
            json!({"ok":false,"error":format!("{}: {}",error["code"].as_str().unwrap(),error["message"].as_str().unwrap()),"diagnostic":error}),
            1,
        ),
    };
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{}", serde_json::to_string(&value).unwrap());
    std::process::exit(code);
}
