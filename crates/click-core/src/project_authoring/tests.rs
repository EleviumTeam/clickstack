use super::*;
use crate::module_authoring::ModuleBundle;
use serde_json::json;

fn fixture() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../../docs/v2/project-source.fixture.json"
    ))
    .unwrap()
}
fn parse(value: &Value) -> Result<ProjectSource> {
    ProjectSource::parse(&canonical(value), "counter")
}
fn repin(value: &mut Value) {
    value["manifest"]["knowledge"]["sha256"] =
        json!(crate::hex_sha256(&canonical(&value["knowledge"])));
    let modules = value["modules"].clone();
    for row in value["manifest"]["modules"].as_array_mut().unwrap() {
        let mut bytes = canonical(&modules[row["name"].as_str().unwrap()]);
        bytes.push(b'\n');
        row["sha256"] = json!(crate::hex_sha256(&bytes));
    }
}

#[test]
fn project_source_matches_cross_language_composite_golden_identity() {
    let raw = include_bytes!("../../../../docs/v2/project-source.fixture.json");
    let source = ProjectSource::parse(raw, "counter").unwrap();
    let roots: Value = serde_json::from_slice(include_bytes!(
        "../../../../docs/v2/project-source.roots.json"
    ))
    .unwrap();
    assert_eq!(source.root(), roots["project_root"]);
    assert_eq!(source.knowledge().revision(), roots["knowledge_revision"]);
    assert_eq!(
        source.module_bundle().source_root(),
        roots["module_source_root"]
    );
    assert_eq!(source.canonical_bytes(), raw);
    assert_eq!(source.audit(), fixture());
    let value = source.audit();
    assert_eq!(
        ProjectSource::from_components(
            value["manifest"].clone(),
            value["modules"].clone(),
            value["knowledge"].clone(),
            "counter"
        )
        .unwrap()
        .root(),
        source.root()
    );
    assert!(
        ModuleBundle::from_source(value["manifest"].clone(), value["modules"].clone()).is_err()
    );
}

#[test]
fn project_source_identity_covers_modules_rules_reasons_metadata_and_project() {
    let before = parse(&fixture()).unwrap();
    let mutations: [fn(&mut Value); 6] = [
        |v| v["knowledge"]["decisions"][0]["reason"] = json!("A revised explicit reason."),
        |v| v["knowledge"]["rules"][0]["predicate"]["right"]["value"] = json!(5),
        |v| {
            v["knowledge"]["parent"] = json!(crate::hex_sha256(&canonical(&v["knowledge"])));
            v["knowledge"]["rules"][0]["status"] = json!("revoked");
        },
        |v| v["modules"]["types"]["body"]["types"][1]["max"] = json!(101),
        |v| v["manifest"]["knowledge"]["path"] = json!("knowledge/reasons.json"),
        |v| {
            v["manifest"]["project_id"] = json!("other");
            v["knowledge"]["project_id"] = json!("other");
        },
    ];
    for mutate in mutations {
        let mut value = fixture();
        mutate(&mut value);
        repin(&mut value);
        let source = ProjectSource::parse(
            &canonical(&value),
            value["manifest"]["project_id"].as_str().unwrap(),
        )
        .unwrap();
        assert_ne!(before.root(), source.root());
    }
    // Changing only advisory index data is impossible in this closed source wire.
    let mut extra = fixture();
    extra["embedding"] = json!([0]);
    assert_eq!(parse(&extra).unwrap_err().code, "PA_WIRE_INVALID");
}

#[test]
fn project_source_refuses_stale_tampered_cross_project_and_unsupported_components() {
    let cases: [(fn(&mut Value), &str, Option<&str>); 7] = [
        (
            |v| v["knowledge"]["decisions"][0]["reason"] = json!("Tampered"),
            "PA_KNOWLEDGE_PIN",
            None,
        ),
        (
            |v| {
                v["knowledge"]["project_id"] = json!("other");
                repin(v);
            },
            "PA_KNOWLEDGE_INVALID",
            Some("PK_PROJECT_MISMATCH"),
        ),
        (
            |v| v["manifest"]["project_id"] = json!("other"),
            "PA_PROJECT_MISMATCH",
            None,
        ),
        (
            |v| v["manifest"]["modules"][0]["sha256"] = json!("0".repeat(64)),
            "PA_MODULE_INVALID",
            Some("MA_BUNDLE_INVALID"),
        ),
        (
            |v| v["modules"]["types"]["body"]["types"][1]["max"] = json!(101),
            "PA_MODULE_INVALID",
            Some("MA_BUNDLE_INVALID"),
        ),
        (
            |v| {
                v["knowledge"]["rules"][0]["predicate"]["kind"] = json!("arbitrary_code");
                repin(v);
            },
            "PA_KNOWLEDGE_INVALID",
            Some("PK_WIRE_INVALID"),
        ),
        (
            |v| v["manifest"]["language_version"] = json!(3),
            "PA_MODULE_INVALID",
            Some("MA_BUNDLE_INVALID"),
        ),
    ];
    for (mutate, code, cause) in cases {
        let mut value = fixture();
        mutate(&mut value);
        let e = parse(&value).unwrap_err();
        assert_eq!(e.code, code);
        assert_eq!(e.cause_code.as_deref(), cause);
    }
}

#[test]
fn project_source_has_closed_versioned_canonical_input() {
    for target in [
        "domain",
        "schema_version",
        "manifest",
        "modules",
        "knowledge",
    ] {
        let mut value = fixture();
        value.as_object_mut().unwrap().remove(target);
        assert_eq!(parse(&value).unwrap_err().code, "PA_WIRE_INVALID");
    }
    for target in ["project_id", "knowledge"] {
        let mut value = fixture();
        value["manifest"].as_object_mut().unwrap().remove(target);
        assert_eq!(parse(&value).unwrap_err().code, "PA_WIRE_INVALID");
    }
    for target in ["schema_version", "domain"] {
        let mut value = fixture();
        value[target] = json!(0);
        assert_eq!(parse(&value).unwrap_err().code, "PA_UNKNOWN_SCHEMA");
        let mut value = fixture();
        value["manifest"][target] = json!(0);
        assert_eq!(parse(&value).unwrap_err().code, "PA_UNKNOWN_SCHEMA");
    }
    let mut extra = fixture();
    extra["manifest"]["knowledge"]["model_approval"] = json!(true);
    assert_eq!(parse(&extra).unwrap_err().code, "PA_WIRE_INVALID");
    let mut raw = canonical(&fixture());
    raw.push(b'\n');
    assert_eq!(
        ProjectSource::parse(&raw, "counter").unwrap_err().code,
        "PA_WIRE_INVALID"
    );
    for raw in [
        b"{\"x\":1,\"x\":2}".as_slice(),
        b"{\"x\":1.0}",
        b"{\"x\":1e2}",
    ] {
        assert_eq!(
            ProjectSource::parse(raw, "counter").unwrap_err().code,
            "PA_WIRE_INVALID"
        );
    }
}

#[test]
fn project_source_refuses_path_alias_traversal_reserved_and_directory_collisions() {
    for path in [
        "",
        "/absolute",
        "../knowledge.json",
        "a//k",
        "a/./k",
        "a/../k",
        "a\\k",
        ".GIT/config",
        "a/.ClickStack/k",
    ] {
        let mut value = fixture();
        value["manifest"]["knowledge"]["path"] = json!(path);
        assert_eq!(parse(&value).unwrap_err().code, "PA_PATH_INVALID", "{path}");
    }
    for path in [
        "modules.project.json",
        "MODULES.PROJECT.JSON",
        "modules",
        "MODULES/ENTRY.JSON",
        "modules/entry.json/subfile",
        "modules.project.json/k",
    ] {
        let mut value = fixture();
        value["manifest"]["knowledge"]["path"] = json!(path);
        assert_eq!(
            parse(&value).unwrap_err().code,
            "PA_PATH_COLLISION",
            "{path}"
        );
    }
    for path in [
        ".GIT/module.json",
        "modules.project.json",
        "modules/types.json/k",
        "MODULES/TYPES.JSON",
    ] {
        let mut value = fixture();
        value["manifest"]["modules"][0]["path"] = json!(path);
        let e = parse(&value).unwrap_err();
        assert!(
            matches!(e.code, "PA_PATH_INVALID" | "PA_PATH_COLLISION"),
            "{path}: {e:?}"
        );
    }
}

#[test]
fn project_source_accounts_original_manifest_before_normalization_and_bounds_input() {
    let mut value = fixture();
    let overhead = canonical(&value["manifest"]).len() + 1
        - value["manifest"]["knowledge"]["path"]
            .as_str()
            .unwrap()
            .len();
    value["manifest"]["knowledge"]["path"] = json!("x".repeat(262_144 - overhead));
    assert_eq!(canonical(&value["manifest"]).len() + 1, 262_144);
    parse(&value).unwrap();
    value["manifest"]["knowledge"]["path"] = json!("x".repeat(262_145 - overhead));
    assert_eq!(parse(&value).unwrap_err().code, "PA_RESOURCE_LIMIT");
    assert_eq!(
        ProjectSource::parse(&vec![b' '; 4 * 1024 * 1024 + 1], "counter")
            .unwrap_err()
            .code,
        "PA_RESOURCE_LIMIT"
    );
    let deep = format!("{}0{}", "[".repeat(65), "]".repeat(65));
    assert_eq!(
        ProjectSource::parse(deep.as_bytes(), "counter")
            .unwrap_err()
            .code,
        "PA_RESOURCE_LIMIT"
    );
}

#[test]
fn project_source_keeps_both_queryable_language_versions_without_authoring_authority() {
    let mut value = fixture();
    value["manifest"]["language_version"] = json!(1);
    value["modules"]["entry"]["body"]["language_version"] = json!(1);
    repin(&mut value);
    let source = parse(&value).unwrap();
    assert_eq!(
        source.module_bundle().audit()["program"]["language_version"],
        1
    );
}
