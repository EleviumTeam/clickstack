//! Read-only graph views over a canonical verified module bundle on stdin.
use click_core::{module_authoring::ModuleBundle, project_graph::ProjectGraph};
use serde_json::{Value, json};
use std::io::{self, Read};
use std::process::ExitCode;

fn run() -> Result<Value, Value> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !matches!(
        args.first().map(String::as_str),
        Some("graph" | "inspect" | "impact")
    ) {
        return Err(
            json!({"code":"PG_ARGUMENTS","detail":"graph | inspect NODE | impact NODE...; canonical bundle on stdin"}),
        );
    }
    if (args[0] == "graph" && args.len() != 1)
        || (args[0] == "inspect" && args.len() != 2)
        || (args[0] == "impact" && args.len() < 2)
    {
        return Err(json!({"code":"PG_ARGUMENTS","detail":"unexpected argument count"}));
    }
    let mut bytes = Vec::new();
    io::stdin()
        .take(2 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| json!({"code":"PG_INPUT_IO"}))?;
    let source =
        ModuleBundle::parse(&bytes).map_err(|e| json!({"code":e.code,"detail":e.details}))?;
    let graph = ProjectGraph::from_bundle(&source).map_err(|e| json!(e))?;
    match args[0].as_str() {
        "graph" => Ok(graph.audit()),
        "inspect" => graph.inspect(&args[1]).map_err(|e| json!(e)),
        "impact" => graph.impact(&args[1..]).map_err(|e| json!(e)),
        _ => unreachable!(),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(payload) => {
            println!("{}", json!({"ok":true,"payload":payload}));
            ExitCode::SUCCESS
        }
        Err(diagnostic) => {
            println!("{}", json!({"ok":false,"diagnostic":diagnostic}));
            ExitCode::FAILURE
        }
    }
}
