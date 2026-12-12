use super::{
    ClickError, StrictValue, as_array, as_object, check_json_depth, hex_sha256, map_json_error,
    non_empty_string, reject_unknown_fields, required,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const TYPE_PROGRAM_MAX_BYTES: usize = 1_048_576;
const MAX_TYPES: usize = 4_096;
const MAX_FIELDS: usize = 16_384;
const MAX_CASES: usize = 16_384;
const MAX_CAPABILITIES: usize = 4_096;
const MAX_EFFECTS: usize = 4_096;
const MAX_COMMANDS: usize = 4_096;
const MAX_MATCHES: usize = 4_096;
const MAX_EDGES: usize = 32_768;
const PROGRAM_DOMAIN: &str = "clickstack.type-program";
const PROOF_DOMAIN: &str = "clickstack.type-proof";
const CHECKER_VERSION: &str = "clicktype-v1";
const PROOF_LEVEL: &str = "TYPE_EFFECT_CONTRACT_PROVEN";

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct TypeProofCheck {
    id: &'static str,
    result: &'static str,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct TypeProofReceipt {
    checker_version: &'static str,
    checks: Vec<TypeProofCheck>,
    domain: &'static str,
    program_id: String,
    proof_level: &'static str,
    schema_version: u64,
}

/// A type program whose identities and proof receipt were produced by the
/// complete schema-v1 validator.
///
/// Validated identities and proof claims are intentionally immutable:
///
/// ```compile_fail
/// fn forge(program: &mut click_core::ValidatedTypeProgram) {
///     program.program_id = "forged".into();
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedTypeProgram {
    schema_version: u64,
    canonical_bytes: Vec<u8>,
    program_id: String,
    receipt: TypeProofReceipt,
    receipt_id: String,
}

impl TypeProofCheck {
    pub fn id(&self) -> &str {
        self.id
    }
    pub fn result(&self) -> &str {
        self.result
    }
}

impl TypeProofReceipt {
    pub fn checker_version(&self) -> &str {
        self.checker_version
    }
    pub fn checks(&self) -> &[TypeProofCheck] {
        &self.checks
    }
    pub fn domain(&self) -> &str {
        self.domain
    }
    pub fn program_id(&self) -> &str {
        &self.program_id
    }
    pub fn proof_level(&self) -> &str {
        self.proof_level
    }
    pub fn schema_version(&self) -> u64 {
        self.schema_version
    }
}

impl ValidatedTypeProgram {
    pub fn schema_version(&self) -> u64 {
        self.schema_version
    }
    pub fn canonical_bytes(&self) -> &[u8] {
        &self.canonical_bytes
    }
    pub fn program_id(&self) -> &str {
        &self.program_id
    }
    pub fn receipt(&self) -> &TypeProofReceipt {
        &self.receipt
    }
    pub fn receipt_id(&self) -> &str {
        &self.receipt_id
    }
}

#[derive(Clone, Debug)]
struct CapabilityDef {
    id: String,
    implies: Vec<String>,
}

#[derive(Clone, Debug)]
struct EffectDef {
    id: String,
    requires_capability: String,
}

#[derive(Clone, Debug)]
struct CommandContract {
    id: String,
    input_type: String,
    output_type: String,
    effects: Vec<String>,
    capability_roots: Vec<String>,
}

#[derive(Clone, Debug)]
struct MatchObligation {
    id: String,
    variant_type: String,
    handled_cases: Vec<String>,
}

#[derive(Clone, Debug)]
struct RecordField {
    name: String,
    type_id: String,
}

#[derive(Clone, Debug)]
struct VariantCase {
    name: String,
    payload_type: String,
}

#[derive(Clone, Debug)]
enum IntegerBound {
    Signed(i64),
    Unsigned(u64),
}

#[derive(Clone, Debug)]
enum TypeKind {
    Unit,
    Bool,
    U64Range {
        min: IntegerBound,
        max: IntegerBound,
    },
    Record(Vec<RecordField>),
    Variant(Vec<VariantCase>),
}

#[derive(Clone, Debug)]
struct TypeDef {
    id: String,
    kind: TypeKind,
}

#[derive(Clone, Debug)]
struct TypeProgram {
    capabilities: Vec<CapabilityDef>,
    commands: Vec<CommandContract>,
    effects: Vec<EffectDef>,
    matches: Vec<MatchObligation>,
    types: Vec<TypeDef>,
}

pub fn parse_validate_type_program(input: &[u8]) -> Result<ValidatedTypeProgram, ClickError> {
    if input.len() > TYPE_PROGRAM_MAX_BYTES {
        return Err(resource_limit(
            "program_bytes",
            TYPE_PROGRAM_MAX_BYTES,
            input.len(),
        ));
    }
    check_json_depth(input)?;
    let strict: StrictValue =
        serde_json::from_slice(input).map_err(|error| map_type_json_error(input, error))?;
    let object = as_object(&strict, "$")?;

    let domain = non_empty_string(required(object, "domain", "$")?, "$.domain")?;
    let schema = parse_schema_version(required(object, "schema_version", "$")?)?;
    if domain != PROGRAM_DOMAIN {
        return Err(
            ClickError::new("UNKNOWN_DOMAIN", "type program domain is not supported")
                .detail("actual", domain),
        );
    }
    if schema != 1 {
        return Err(ClickError::new(
            "UNKNOWN_SCHEMA",
            "only type program schema_version 1 is supported",
        )
        .detail("actual", schema));
    }
    reject_unknown_fields(
        object,
        &[
            "capabilities",
            "commands",
            "domain",
            "effects",
            "matches",
            "schema_version",
            "types",
        ],
        "$",
    )?;

    let program = TypeProgram {
        capabilities: parse_capabilities(required(object, "capabilities", "$")?)?,
        commands: parse_commands(required(object, "commands", "$")?)?,
        effects: parse_effects(required(object, "effects", "$")?)?,
        matches: parse_matches(required(object, "matches", "$")?)?,
        types: parse_types(required(object, "types", "$")?)?,
    };
    validate_program(&program)?;

    let canonical_bytes = serde_json::to_vec(&strict.to_json())
        .map_err(|error| ClickError::new("CANONICAL_ENCODING_FAILED", error.to_string()))?;
    let program_id = hex_sha256(&canonical_bytes);
    let receipt = TypeProofReceipt {
        checker_version: CHECKER_VERSION,
        checks: proof_checks(),
        domain: PROOF_DOMAIN,
        program_id: program_id.clone(),
        proof_level: PROOF_LEVEL,
        schema_version: 1,
    };
    let receipt_bytes = serde_json::to_vec(&receipt)
        .map_err(|error| ClickError::new("CANONICAL_ENCODING_FAILED", error.to_string()))?;
    let receipt_id = hex_sha256(&receipt_bytes);
    Ok(ValidatedTypeProgram {
        schema_version: 1,
        canonical_bytes,
        program_id,
        receipt,
        receipt_id,
    })
}

pub fn type_program_success_json(program: &ValidatedTypeProgram) -> Value {
    json!({
        "ok": true,
        "schema_version": program.schema_version,
        "program_id": program.program_id,
        "receipt_id": program.receipt_id,
        "checker_version": program.receipt.checker_version,
        "proof_level": program.receipt.proof_level,
        "checks": program.receipt.checks,
    })
}

fn proof_checks() -> Vec<TypeProofCheck> {
    [
        "type.references",
        "type.refinements",
        "type.acyclic",
        "variant.exhaustiveness",
        "effect.references",
        "capability.reachability",
    ]
    .into_iter()
    .map(|id| TypeProofCheck { id, result: "PASS" })
    .collect()
}

fn parse_capabilities(value: &StrictValue) -> Result<Vec<CapabilityDef>, ClickError> {
    let values = as_array(value, "$.capabilities")?;
    collection_limit("capabilities", MAX_CAPABILITIES, values.len())?;
    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let path = format!("$.capabilities[{index}]");
            let object = as_object(value, &path)?;
            reject_unknown_fields(object, &["id", "implies"], &path)?;
            Ok(CapabilityDef {
                id: string_field(object, "id", &path)?,
                implies: string_array(object, "implies", &path)?,
            })
        })
        .collect()
}

fn parse_effects(value: &StrictValue) -> Result<Vec<EffectDef>, ClickError> {
    let values = as_array(value, "$.effects")?;
    collection_limit("effects", MAX_EFFECTS, values.len())?;
    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let path = format!("$.effects[{index}]");
            let object = as_object(value, &path)?;
            reject_unknown_fields(object, &["id", "requires_capability"], &path)?;
            Ok(EffectDef {
                id: string_field(object, "id", &path)?,
                requires_capability: string_field(object, "requires_capability", &path)?,
            })
        })
        .collect()
}

fn parse_commands(value: &StrictValue) -> Result<Vec<CommandContract>, ClickError> {
    let values = as_array(value, "$.commands")?;
    collection_limit("commands", MAX_COMMANDS, values.len())?;
    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let path = format!("$.commands[{index}]");
            let object = as_object(value, &path)?;
            reject_unknown_fields(
                object,
                &[
                    "capability_roots",
                    "effects",
                    "id",
                    "input_type",
                    "output_type",
                ],
                &path,
            )?;
            Ok(CommandContract {
                capability_roots: string_array(object, "capability_roots", &path)?,
                effects: string_array(object, "effects", &path)?,
                id: string_field(object, "id", &path)?,
                input_type: string_field(object, "input_type", &path)?,
                output_type: string_field(object, "output_type", &path)?,
            })
        })
        .collect()
}

fn parse_matches(value: &StrictValue) -> Result<Vec<MatchObligation>, ClickError> {
    let values = as_array(value, "$.matches")?;
    collection_limit("matches", MAX_MATCHES, values.len())?;
    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let path = format!("$.matches[{index}]");
            let object = as_object(value, &path)?;
            reject_unknown_fields(object, &["handled_cases", "id", "variant_type"], &path)?;
            Ok(MatchObligation {
                handled_cases: string_array(object, "handled_cases", &path)?,
                id: string_field(object, "id", &path)?,
                variant_type: string_field(object, "variant_type", &path)?,
            })
        })
        .collect()
}

fn parse_types(value: &StrictValue) -> Result<Vec<TypeDef>, ClickError> {
    let values = as_array(value, "$.types")?;
    collection_limit("types", MAX_TYPES, values.len())?;
    values
        .iter()
        .enumerate()
        .map(|(index, value)| parse_type(value, index))
        .collect()
}

fn parse_type(value: &StrictValue, index: usize) -> Result<TypeDef, ClickError> {
    let path = format!("$.types[{index}]");
    let object = as_object(value, &path)?;
    let id = string_field(object, "id", &path)?;
    let kind_name = string_field(object, "kind", &path)?;
    let kind = match kind_name.as_str() {
        "UNIT" => {
            reject_unknown_fields(object, &["id", "kind"], &path)?;
            TypeKind::Unit
        }
        "BOOL" => {
            reject_unknown_fields(object, &["id", "kind"], &path)?;
            TypeKind::Bool
        }
        "U64_RANGE" => {
            reject_unknown_fields(object, &["id", "kind", "max", "min"], &path)?;
            TypeKind::U64Range {
                min: integer_bound(required(object, "min", &path)?, &format!("{path}.min"))?,
                max: integer_bound(required(object, "max", &path)?, &format!("{path}.max"))?,
            }
        }
        "RECORD" => {
            reject_unknown_fields(object, &["fields", "id", "kind"], &path)?;
            let fields_path = format!("{path}.fields");
            let fields = as_array(required(object, "fields", &path)?, &fields_path)?;
            let parsed = fields
                .iter()
                .enumerate()
                .map(|(field_index, field)| {
                    let field_path = format!("{fields_path}[{field_index}]");
                    let field = as_object(field, &field_path)?;
                    reject_unknown_fields(field, &["name", "type"], &field_path)?;
                    Ok(RecordField {
                        name: string_field(field, "name", &field_path)?,
                        type_id: string_field(field, "type", &field_path)?,
                    })
                })
                .collect::<Result<Vec<_>, ClickError>>()?;
            TypeKind::Record(parsed)
        }
        "VARIANT" => {
            reject_unknown_fields(object, &["cases", "id", "kind"], &path)?;
            let cases_path = format!("{path}.cases");
            let cases = as_array(required(object, "cases", &path)?, &cases_path)?;
            let parsed = cases
                .iter()
                .enumerate()
                .map(|(case_index, case)| {
                    let case_path = format!("{cases_path}[{case_index}]");
                    let case = as_object(case, &case_path)?;
                    reject_unknown_fields(case, &["name", "payload_type"], &case_path)?;
                    Ok(VariantCase {
                        name: string_field(case, "name", &case_path)?,
                        payload_type: string_field(case, "payload_type", &case_path)?,
                    })
                })
                .collect::<Result<Vec<_>, ClickError>>()?;
            TypeKind::Variant(parsed)
        }
        _ => {
            return Err(
                ClickError::new("UNKNOWN_TYPE_KIND", "type kind is not supported")
                    .detail("kind", kind_name),
            );
        }
    };
    Ok(TypeDef { id, kind })
}

fn validate_program(program: &TypeProgram) -> Result<(), ClickError> {
    validate_sorted(&program.capabilities, |value| &value.id, "DUPLICATE_ID")?;
    validate_sorted(&program.commands, |value| &value.id, "DUPLICATE_ID")?;
    validate_sorted(&program.effects, |value| &value.id, "DUPLICATE_ID")?;
    validate_sorted(&program.matches, |value| &value.id, "DUPLICATE_ID")?;
    validate_sorted(&program.types, |value| &value.id, "DUPLICATE_ID")?;

    let mut fields_total = 0usize;
    let mut cases_total = 0usize;
    let mut edges_total = 0usize;
    for capability in &program.capabilities {
        validate_string_set(&capability.implies, "DUPLICATE_SET_ENTRY", false)?;
        edges_total = checked_add(edges_total, capability.implies.len(), "edges_total")?;
    }
    for command in &program.commands {
        validate_string_set(&command.capability_roots, "DUPLICATE_SET_ENTRY", false)?;
        validate_string_set(&command.effects, "DUPLICATE_SET_ENTRY", false)?;
        edges_total = checked_add(
            edges_total,
            2 + command.capability_roots.len() + command.effects.len(),
            "edges_total",
        )?;
    }
    for match_obligation in &program.matches {
        validate_string_set(
            &match_obligation.handled_cases,
            "DUPLICATE_MATCH_CASE",
            true,
        )?;
        edges_total = checked_add(
            edges_total,
            1 + match_obligation.handled_cases.len(),
            "edges_total",
        )?;
    }
    edges_total = checked_add(edges_total, program.effects.len(), "edges_total")?;
    for type_def in &program.types {
        match &type_def.kind {
            TypeKind::Record(fields) => {
                if fields.is_empty() {
                    return Err(ClickError::new(
                        "EMPTY_RECORD",
                        "record must contain a field",
                    ));
                }
                validate_sorted(fields, |value| &value.name, "DUPLICATE_SET_ENTRY")?;
                fields_total = checked_add(fields_total, fields.len(), "fields_total")?;
                edges_total = checked_add(edges_total, fields.len(), "edges_total")?;
            }
            TypeKind::Variant(cases) => {
                if cases.is_empty() {
                    return Err(ClickError::new(
                        "EMPTY_VARIANT",
                        "variant must contain a case",
                    ));
                }
                validate_sorted(cases, |value| &value.name, "DUPLICATE_SET_ENTRY")?;
                cases_total = checked_add(cases_total, cases.len(), "cases_total")?;
                edges_total = checked_add(edges_total, cases.len(), "edges_total")?;
            }
            _ => {}
        }
    }
    collection_limit("fields_total", MAX_FIELDS, fields_total)?;
    collection_limit("cases_total", MAX_CASES, cases_total)?;
    collection_limit("edges_total", MAX_EDGES, edges_total)?;

    let types: BTreeMap<_, _> = program
        .types
        .iter()
        .map(|value| (&value.id, value))
        .collect();
    validate_type_refs_and_ranges(program, &types)?;
    reject_type_cycles(&types)?;
    validate_matches(program, &types)?;
    validate_effects_and_capabilities(program)?;
    Ok(())
}

fn validate_type_refs_and_ranges(
    program: &TypeProgram,
    types: &BTreeMap<&String, &TypeDef>,
) -> Result<(), ClickError> {
    for type_def in &program.types {
        match &type_def.kind {
            TypeKind::U64Range { min, max } => {
                let min = bound_to_u64(min)?;
                let max = bound_to_u64(max)?;
                if min > max {
                    return Err(ClickError::new(
                        "INVALID_REFINEMENT",
                        "U64_RANGE requires min less than or equal to max",
                    ));
                }
            }
            TypeKind::Record(fields) => {
                for field in fields {
                    require_type(types, &field.type_id)?;
                }
            }
            TypeKind::Variant(cases) => {
                for case in cases {
                    require_type(types, &case.payload_type)?;
                }
            }
            TypeKind::Unit | TypeKind::Bool => {}
        }
    }
    for command in &program.commands {
        require_type(types, &command.input_type)?;
        require_type(types, &command.output_type)?;
    }
    Ok(())
}

fn reject_type_cycles(types: &BTreeMap<&String, &TypeDef>) -> Result<(), ClickError> {
    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    for start in types.keys().copied() {
        if visited.contains(start) {
            continue;
        }
        let mut stack = vec![(start, false)];
        while let Some((id, exiting)) = stack.pop() {
            if exiting {
                visiting.remove(id);
                visited.insert(id);
                continue;
            }
            if visited.contains(id) {
                continue;
            }
            if !visiting.insert(id) {
                return Err(recursive_type_error(id));
            }
            stack.push((id, true));
            let references: Vec<&String> = match &types[id].kind {
                TypeKind::Record(fields) => fields.iter().map(|field| &field.type_id).collect(),
                TypeKind::Variant(cases) => cases.iter().map(|case| &case.payload_type).collect(),
                _ => Vec::new(),
            };
            for reference in references.into_iter().rev() {
                if visiting.contains(reference) {
                    return Err(recursive_type_error(reference));
                }
                if !visited.contains(reference) {
                    stack.push((reference, false));
                }
            }
        }
    }
    Ok(())
}

fn recursive_type_error(id: &str) -> ClickError {
    ClickError::new(
        "RECURSIVE_TYPE",
        "recursive types are forbidden in schema version 1",
    )
    .detail("type", id.to_owned())
}

fn validate_matches(
    program: &TypeProgram,
    types: &BTreeMap<&String, &TypeDef>,
) -> Result<(), ClickError> {
    for obligation in &program.matches {
        let Some(type_def) = types.get(&obligation.variant_type) else {
            return Err(ClickError::new(
                "UNKNOWN_VARIANT_TYPE",
                "match variant_type does not resolve",
            ));
        };
        let TypeKind::Variant(cases) = &type_def.kind else {
            return Err(ClickError::new(
                "UNKNOWN_VARIANT_TYPE",
                "match variant_type is not a VARIANT",
            ));
        };
        detect_deferred_handled_duplicate(&obligation.handled_cases)?;
        let declared: BTreeSet<_> = cases.iter().map(|case| case.name.as_str()).collect();
        for handled in &obligation.handled_cases {
            if !declared.contains(handled.as_str()) {
                return Err(ClickError::new(
                    "UNKNOWN_MATCH_CASE",
                    "handled case is not declared by the variant",
                )
                .detail("case", handled.clone()));
            }
        }
        let handled: BTreeSet<_> = obligation
            .handled_cases
            .iter()
            .map(String::as_str)
            .collect();
        if handled != declared {
            return Err(ClickError::new(
                "NON_EXHAUSTIVE_MATCH",
                "match does not handle every declared variant case",
            ));
        }
    }
    Ok(())
}

fn validate_effects_and_capabilities(program: &TypeProgram) -> Result<(), ClickError> {
    let capabilities: BTreeMap<_, _> = program
        .capabilities
        .iter()
        .map(|value| (value.id.as_str(), value))
        .collect();
    let effects: BTreeMap<_, _> = program
        .effects
        .iter()
        .map(|value| (value.id.as_str(), value))
        .collect();
    for capability in &program.capabilities {
        for implied in &capability.implies {
            if !capabilities.contains_key(implied.as_str()) {
                return Err(ClickError::new(
                    "UNKNOWN_CAPABILITY",
                    "implied capability does not resolve",
                ));
            }
        }
    }
    reject_capability_cycles(&capabilities)?;
    for effect in &program.effects {
        if !capabilities.contains_key(effect.requires_capability.as_str()) {
            return Err(ClickError::new(
                "UNKNOWN_CAPABILITY",
                "effect required capability does not resolve",
            ));
        }
    }
    for command in &program.commands {
        for root in &command.capability_roots {
            if !capabilities.contains_key(root.as_str()) {
                return Err(ClickError::new(
                    "UNKNOWN_CAPABILITY",
                    "command capability root does not resolve",
                ));
            }
        }
        let reachable = capability_closure(&command.capability_roots, &capabilities);
        for effect_id in &command.effects {
            let Some(effect) = effects.get(effect_id.as_str()) else {
                return Err(ClickError::new(
                    "UNKNOWN_EFFECT",
                    "command effect does not resolve",
                ));
            };
            if !reachable.contains(effect.requires_capability.as_str()) {
                return Err(ClickError::new(
                    "CAPABILITY_NOT_REACHABLE",
                    "required effect capability is unreachable from command roots",
                )
                .detail("command", command.id.clone())
                .detail("effect", effect.id.clone())
                .detail("capability", effect.requires_capability.clone()));
            }
        }
    }
    Ok(())
}

fn reject_capability_cycles(
    capabilities: &BTreeMap<&str, &CapabilityDef>,
) -> Result<(), ClickError> {
    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    for start in capabilities.keys().copied() {
        if visited.contains(start) {
            continue;
        }
        let mut stack = vec![(start, false)];
        while let Some((id, exiting)) = stack.pop() {
            if exiting {
                visiting.remove(id);
                visited.insert(id);
                continue;
            }
            if visited.contains(id) {
                continue;
            }
            if !visiting.insert(id) {
                return Err(capability_cycle_error());
            }
            stack.push((id, true));
            for implied in capabilities[id].implies.iter().rev() {
                let implied = implied.as_str();
                if visiting.contains(implied) {
                    return Err(capability_cycle_error());
                }
                if !visited.contains(implied) {
                    stack.push((implied, false));
                }
            }
        }
    }
    Ok(())
}

fn capability_cycle_error() -> ClickError {
    ClickError::new(
        "CAPABILITY_CYCLE",
        "capability implies graph must be acyclic",
    )
}

fn capability_closure<'a>(
    roots: &'a [String],
    capabilities: &BTreeMap<&'a str, &'a CapabilityDef>,
) -> BTreeSet<&'a str> {
    let mut reachable = BTreeSet::new();
    let mut pending: Vec<&str> = roots.iter().map(String::as_str).collect();
    while let Some(id) = pending.pop() {
        if reachable.insert(id)
            && let Some(capability) = capabilities.get(id)
        {
            pending.extend(capability.implies.iter().map(String::as_str));
        }
    }
    reachable
}

fn validate_sorted<T, F>(
    values: &[T],
    key: F,
    duplicate_code: &'static str,
) -> Result<(), ClickError>
where
    F: Fn(&T) -> &String,
{
    for pair in values.windows(2) {
        match key(&pair[0]).as_bytes().cmp(key(&pair[1]).as_bytes()) {
            std::cmp::Ordering::Equal => {
                return Err(ClickError::new(
                    duplicate_code,
                    "set identity is duplicated",
                ));
            }
            std::cmp::Ordering::Greater => {
                return Err(ClickError::new(
                    "NON_CANONICAL_SET_ORDER",
                    "set-like arrays must be strictly ordered by UTF-8 bytes",
                ));
            }
            std::cmp::Ordering::Less => {}
        }
    }
    Ok(())
}

fn validate_string_set(
    values: &[String],
    duplicate_code: &'static str,
    defer_equal: bool,
) -> Result<(), ClickError> {
    for pair in values.windows(2) {
        match pair[0].as_bytes().cmp(pair[1].as_bytes()) {
            std::cmp::Ordering::Equal if defer_equal => {}
            std::cmp::Ordering::Equal => {
                return Err(ClickError::new(duplicate_code, "set entry is duplicated"));
            }
            std::cmp::Ordering::Greater => {
                return Err(ClickError::new(
                    "NON_CANONICAL_SET_ORDER",
                    "set-like arrays must be strictly ordered by UTF-8 bytes",
                ));
            }
            std::cmp::Ordering::Less => {}
        }
    }
    Ok(())
}

fn detect_deferred_handled_duplicate(values: &[String]) -> Result<(), ClickError> {
    if values.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(ClickError::new(
            "DUPLICATE_MATCH_CASE",
            "handled case is duplicated",
        ));
    }
    Ok(())
}

fn require_type(types: &BTreeMap<&String, &TypeDef>, id: &String) -> Result<(), ClickError> {
    if !types.contains_key(id) {
        return Err(
            ClickError::new("UNKNOWN_TYPE_REF", "type reference does not resolve")
                .detail("type", id.clone()),
        );
    }
    Ok(())
}

fn bound_to_u64(value: &IntegerBound) -> Result<u64, ClickError> {
    match value {
        IntegerBound::Unsigned(value) => Ok(*value),
        IntegerBound::Signed(value) if *value >= 0 => Ok(*value as u64),
        IntegerBound::Signed(_) => Err(ClickError::new(
            "INVALID_REFINEMENT",
            "U64_RANGE bounds cannot be negative",
        )),
    }
}

fn integer_bound(value: &StrictValue, path: &str) -> Result<IntegerBound, ClickError> {
    match value {
        StrictValue::I64(value) => Ok(IntegerBound::Signed(*value)),
        StrictValue::U64(value) => Ok(IntegerBound::Unsigned(*value)),
        _ => Err(
            ClickError::new("INVALID_TYPE", "range bound must be an integer")
                .detail("path", path.to_owned()),
        ),
    }
}

fn parse_schema_version(value: &StrictValue) -> Result<u64, ClickError> {
    match value {
        StrictValue::U64(value) => Ok(*value),
        StrictValue::I64(value) if *value >= 0 => Ok(*value as u64),
        _ => Err(ClickError::new(
            "INVALID_TYPE",
            "schema_version must be an unsigned integer",
        )),
    }
}

fn string_field(
    object: &BTreeMap<String, StrictValue>,
    key: &str,
    path: &str,
) -> Result<String, ClickError> {
    non_empty_string(required(object, key, path)?, &format!("{path}.{key}"))
}

fn string_array(
    object: &BTreeMap<String, StrictValue>,
    key: &str,
    path: &str,
) -> Result<Vec<String>, ClickError> {
    let array_path = format!("{path}.{key}");
    as_array(required(object, key, path)?, &array_path)?
        .iter()
        .enumerate()
        .map(|(index, value)| non_empty_string(value, &format!("{array_path}[{index}]")))
        .collect()
}

fn checked_add(current: usize, added: usize, resource: &str) -> Result<usize, ClickError> {
    current
        .checked_add(added)
        .ok_or_else(|| resource_limit(resource, usize::MAX, usize::MAX))
}

fn collection_limit(resource: &str, limit: usize, actual: usize) -> Result<(), ClickError> {
    if actual > limit {
        return Err(resource_limit(resource, limit, actual));
    }
    Ok(())
}

fn resource_limit(resource: &str, limit: usize, actual: usize) -> ClickError {
    ClickError::new("RESOURCE_LIMIT_EXCEEDED", "resource budget exceeded")
        .detail("resource", resource.to_owned())
        .detail("limit", limit as u64)
        .detail("actual", actual as u64)
}

fn map_type_json_error(input: &[u8], error: serde_json::Error) -> ClickError {
    let is_out_of_range = error.to_string().contains("number out of range");
    let line = error.line();
    let column = error.column();
    let mapped = map_json_error(error);
    if (is_out_of_range || mapped.code == "NON_INTEGER_NUMBER")
        && out_of_range_u64_bound_at(input, line, column)
    {
        return ClickError::new(
            "INVALID_REFINEMENT",
            "U64_RANGE bound is outside the unsigned 64-bit domain",
        );
    }
    mapped
}

fn out_of_range_u64_bound_at(input: &[u8], line: usize, column: usize) -> bool {
    if input.is_empty() {
        return false;
    }
    let line_start = if line <= 1 {
        0
    } else {
        input
            .iter()
            .enumerate()
            .filter(|(_, byte)| **byte == b'\n')
            .nth(line - 2)
            .map_or(0, |(index, _)| index + 1)
    };
    let mut index = line_start
        .saturating_add(column.saturating_sub(1))
        .min(input.len() - 1);
    while index > line_start && !is_number_byte(input[index]) {
        index -= 1;
    }
    if !is_number_byte(input[index]) {
        return false;
    }
    let mut start = index;
    while start > 0 && is_number_byte(input[start - 1]) {
        start -= 1;
    }
    let mut end = index + 1;
    while end < input.len() && is_number_byte(input[end]) {
        end += 1;
    }
    let Ok(token) = std::str::from_utf8(&input[start..end]) else {
        return false;
    };
    matches!(preceding_key(input, start).as_deref(), Some("min" | "max"))
        && !token.contains(['.', 'e', 'E'])
        && token.parse::<u64>().is_err()
}

fn is_number_byte(byte: u8) -> bool {
    byte.is_ascii_digit() || matches!(byte, b'-' | b'+' | b'.' | b'e' | b'E')
}

fn preceding_key(input: &[u8], number_start: usize) -> Option<String> {
    let mut index = number_start;
    while index > 0 && input[index - 1].is_ascii_whitespace() {
        index -= 1;
    }
    if index == 0 || input[index - 1] != b':' {
        return None;
    }
    index -= 1;
    while index > 0 && input[index - 1].is_ascii_whitespace() {
        index -= 1;
    }
    if index == 0 || input[index - 1] != b'"' {
        return None;
    }
    let end_quote = index - 1;
    index = end_quote;
    while index > 0 {
        index -= 1;
        if input[index] == b'"' && !quote_is_escaped(input, index) {
            return serde_json::from_slice(&input[index..=end_quote]).ok();
        }
    }
    None
}

fn quote_is_escaped(input: &[u8], quote: usize) -> bool {
    let mut backslashes = 0usize;
    let mut index = quote;
    while index > 0 && input[index - 1] == b'\\' {
        backslashes += 1;
        index -= 1;
    }
    backslashes % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MAX_JSON_DEPTH, MAX_STRING_BYTES};
    use serde_json::{Map, Value, json};

    const MINIMAL: &[u8] =
        include_bytes!("../../../fixtures/type-program/v1/minimal.canonical.json");
    const RECEIPT: &[u8] =
        include_bytes!("../../../fixtures/type-program/v1/minimal-receipt.canonical.json");
    const U64_BOUNDARY: &[u8] =
        include_bytes!("../../../fixtures/type-program/v1/u64-boundaries.canonical.json");
    const U64_NEGATIVE: &[u8] =
        include_bytes!("../../../fixtures/type-program/v1/u64-negative.invalid.json");
    const U64_OVERFLOW: &[u8] =
        include_bytes!("../../../fixtures/type-program/v1/u64-overflow.invalid.json");

    fn minimal() -> Value {
        serde_json::from_slice(MINIMAL).unwrap()
    }

    fn error(value: &Value) -> &'static str {
        parse_validate_type_program(&serde_json::to_vec(value).unwrap())
            .unwrap_err()
            .code
    }

    fn assert_wire_collection_boundary(name: &str, limit: usize) {
        let mut exact = minimal();
        exact[name] = Value::Array(vec![json!({}); limit]);
        assert_ne!(error(&exact), "RESOURCE_LIMIT_EXCEEDED", "{name} exact");

        let mut excess = minimal();
        excess[name] = Value::Array(vec![json!({}); limit + 1]);
        assert_eq!(error(&excess), "RESOURCE_LIMIT_EXCEEDED", "{name} excess");
    }

    fn fields(count: usize) -> Vec<RecordField> {
        (0..count)
            .map(|index| RecordField {
                name: format!("field.{index:05}"),
                type_id: "type.Unit".into(),
            })
            .collect()
    }

    fn cases(count: usize) -> Vec<VariantCase> {
        (0..count)
            .map(|index| VariantCase {
                name: format!("CASE_{index:05}"),
                payload_type: "type.Unit".into(),
            })
            .collect()
    }

    fn aggregate_program(
        field_count: usize,
        case_count: usize,
        effect_count: usize,
    ) -> TypeProgram {
        let mut types = vec![TypeDef {
            id: "type.Unit".into(),
            kind: TypeKind::Unit,
        }];
        if field_count > 0 {
            types.insert(
                0,
                TypeDef {
                    id: "type.Record".into(),
                    kind: TypeKind::Record(fields(field_count)),
                },
            );
        }
        if case_count > 0 {
            types.insert(
                0,
                TypeDef {
                    id: "type.Variant".into(),
                    kind: TypeKind::Variant(cases(case_count)),
                },
            );
        }
        types.sort_by(|left, right| left.id.cmp(&right.id));
        TypeProgram {
            capabilities: Vec::new(),
            commands: Vec::new(),
            effects: (0..effect_count)
                .map(|index| EffectDef {
                    id: format!("effect.{index:05}"),
                    requires_capability: "cap.none".into(),
                })
                .collect(),
            matches: Vec::new(),
            types,
        }
    }

    fn type_mut<'a>(value: &'a mut Value, id: &str) -> &'a mut Map<String, Value> {
        value["types"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|value| value["id"] == id)
            .unwrap()
            .as_object_mut()
            .unwrap()
    }

    #[test]
    fn pinned_program_receipt_and_u64_boundaries_match() {
        let program = parse_validate_type_program(MINIMAL).unwrap();
        assert_eq!(
            program.program_id,
            "a760c06b087b23972afed6aba76e1da87a0a9dc9d36fc0dab49f98d46c87c3fd"
        );
        assert_eq!(
            program.receipt_id,
            "c875a19cad97a58ba9e7b5870ce948553df05057b3311d4ae68201f5961fbcfa"
        );
        assert_eq!(
            serde_json::to_vec(&program.receipt).unwrap(),
            RECEIPT[..RECEIPT.len() - 1]
        );
        assert_eq!(
            hex_sha256(&serde_json::to_vec(program.receipt()).unwrap()),
            program.receipt_id()
        );
        assert_eq!(program.program_id(), program.receipt().program_id());
        assert_eq!(program.receipt().proof_level(), PROOF_LEVEL);
        let boundary = parse_validate_type_program(U64_BOUNDARY).unwrap();
        assert_eq!(
            boundary.program_id,
            "00a33e0e45d5b8183c61aacdab63bf4414b882ad588b017a7c9ce40229f5d20f"
        );
        assert_eq!(
            parse_validate_type_program(U64_NEGATIVE).unwrap_err().code,
            "INVALID_REFINEMENT"
        );
        assert_eq!(
            parse_validate_type_program(U64_OVERFLOW).unwrap_err().code,
            "INVALID_REFINEMENT"
        );
    }

    #[test]
    fn strict_boundary_errors_are_stable() {
        assert_eq!(
            parse_validate_type_program(br#"{"domain":"x","domain":"y"}"#)
                .unwrap_err()
                .code,
            "DUPLICATE_JSON_KEY"
        );
        let mut value = minimal();
        value["schema_version"] = json!(1.5);
        assert_eq!(error(&value), "NON_INTEGER_NUMBER");
        let mut value = minimal();
        value["domain"] = json!("wrong");
        assert_eq!(error(&value), "UNKNOWN_DOMAIN");
        let mut value = minimal();
        value["schema_version"] = json!(2);
        assert_eq!(error(&value), "UNKNOWN_SCHEMA");
        let mut value = minimal();
        value.as_object_mut().unwrap().remove("commands");
        assert_eq!(error(&value), "MISSING_FIELD");
        let mut value = minimal();
        value["commands"] = json!(false);
        assert_eq!(error(&value), "INVALID_TYPE");
        let mut value = minimal();
        value["extra"] = json!(true);
        assert_eq!(error(&value), "UNKNOWN_FIELD");
        let mut value = minimal();
        type_mut(&mut value, "type.Bool").insert("kind".into(), json!("MAGIC"));
        assert_eq!(error(&value), "UNKNOWN_TYPE_KIND");
    }

    #[test]
    fn lexical_errors_follow_input_order_and_decode_keys() {
        assert_eq!(
            parse_validate_type_program(br#"{"domain":"x","domain":"y","schema_version":1.5}"#)
                .unwrap_err()
                .code,
            "DUPLICATE_JSON_KEY"
        );
        assert_eq!(
            parse_validate_type_program(br#"{"schema_version":1.5,"domain":"x","domain":"y"}"#)
                .unwrap_err()
                .code,
            "NON_INTEGER_NUMBER"
        );
        assert_eq!(
            parse_validate_type_program(br#"{"domain":"x","domain":1.5}"#)
                .unwrap_err()
                .code,
            "DUPLICATE_JSON_KEY"
        );
        assert_eq!(
            parse_validate_type_program(br#"{"min":0,"min":18446744073709551616}"#)
                .unwrap_err()
                .code,
            "DUPLICATE_JSON_KEY"
        );
        assert_eq!(
            parse_validate_type_program(br#"{"d\u006fmain":"x","domain":1.5}"#)
                .unwrap_err()
                .code,
            "DUPLICATE_JSON_KEY"
        );
        assert_eq!(
            parse_validate_type_program(br#"{"outer":{"m\u0069n":0,"min":18446744073709551616}}"#)
                .unwrap_err()
                .code,
            "DUPLICATE_JSON_KEY"
        );
        assert_eq!(
            parse_validate_type_program(br#"{"min":-}"#)
                .unwrap_err()
                .code,
            "INVALID_JSON"
        );
        assert_eq!(
            parse_validate_type_program(br#"{"m\u0069n":18446744073709551616}"#)
                .unwrap_err()
                .code,
            "INVALID_REFINEMENT"
        );
        assert_eq!(
            parse_validate_type_program(b"{\n  \"m\\u0069n\": 18446744073709551616\n}")
                .unwrap_err()
                .code,
            "INVALID_REFINEMENT"
        );
    }

    #[test]
    fn ordering_and_duplicate_codes_follow_exact_mapping() {
        let mut value = minimal();
        value["types"].as_array_mut().unwrap().swap(0, 1);
        assert_eq!(error(&value), "NON_CANONICAL_SET_ORDER");

        let mut value = minimal();
        let duplicate = value["types"][0].clone();
        value["types"].as_array_mut().unwrap().insert(1, duplicate);
        assert_eq!(error(&value), "DUPLICATE_ID");

        let mut value = minimal();
        let fields = type_mut(&mut value, "type.ClickInput")["fields"]
            .as_array_mut()
            .unwrap();
        fields.push(fields[0].clone());
        assert_eq!(error(&value), "DUPLICATE_SET_ENTRY");

        let mut value = minimal();
        let cases = type_mut(&mut value, "type.ClickResult")["cases"]
            .as_array_mut()
            .unwrap();
        cases.insert(1, cases[0].clone());
        assert_eq!(error(&value), "DUPLICATE_SET_ENTRY");

        let mut value = minimal();
        value["capabilities"][0]["implies"] = json!(["cap.state.read", "cap.state.read"]);
        assert_eq!(error(&value), "DUPLICATE_SET_ENTRY");

        let mut value = minimal();
        value["commands"][0]["effects"] = json!(["effect.state.read", "effect.state.read"]);
        assert_eq!(error(&value), "DUPLICATE_SET_ENTRY");

        let mut value = minimal();
        value["matches"][0]["handled_cases"] = json!(["ACCEPTED", "ACCEPTED"]);
        assert_eq!(error(&value), "DUPLICATE_MATCH_CASE");
    }

    #[test]
    fn match_multi_fault_precedence_is_deterministic() {
        let mut value = minimal();
        value["matches"][0]["handled_cases"] = json!(["REJECTED", "ACCEPTED"]);
        value["matches"][0]["variant_type"] = json!("type.Missing");
        assert_eq!(error(&value), "NON_CANONICAL_SET_ORDER");

        let mut value = minimal();
        value["matches"][0]["handled_cases"] = json!(["ACCEPTED", "ACCEPTED"]);
        value["matches"][0]["variant_type"] = json!("type.Missing");
        assert_eq!(error(&value), "UNKNOWN_VARIANT_TYPE");

        let mut value = minimal();
        value["matches"][0]["handled_cases"] = json!(["ACCEPTED", "UNKNOWN"]);
        value["matches"][0]["variant_type"] = json!("type.Bool");
        assert_eq!(error(&value), "UNKNOWN_VARIANT_TYPE");

        let mut value = minimal();
        value["matches"][0]["handled_cases"] = json!(["ACCEPTED", "UNKNOWN"]);
        assert_eq!(error(&value), "UNKNOWN_MATCH_CASE");

        let mut value = minimal();
        value["matches"][0]["handled_cases"] = json!(["ACCEPTED"]);
        assert_eq!(error(&value), "NON_EXHAUSTIVE_MATCH");
    }

    #[test]
    fn type_reference_refinement_and_cycle_fail_closed() {
        let mut value = minimal();
        type_mut(&mut value, "type.ClickInput")["fields"][0]["type"] = json!("type.Missing");
        assert_eq!(error(&value), "UNKNOWN_TYPE_REF");

        let mut value = minimal();
        type_mut(&mut value, "type.ClickAmount").insert("min".into(), json!(1001));
        assert_eq!(error(&value), "INVALID_REFINEMENT");

        let mut value = minimal();
        type_mut(&mut value, "type.ClickInput")["fields"][0]["type"] = json!("type.ClickInput");
        assert_eq!(error(&value), "RECURSIVE_TYPE");

        let mut value = minimal();
        type_mut(&mut value, "type.ClickInput")["fields"] = json!([]);
        assert_eq!(error(&value), "EMPTY_RECORD");

        let mut value = minimal();
        type_mut(&mut value, "type.ClickResult")["cases"] = json!([]);
        assert_eq!(error(&value), "EMPTY_VARIANT");
    }

    #[test]
    fn effect_and_capability_reachability_is_closed() {
        let mut value = minimal();
        value["commands"][0]["effects"] = json!(["effect.missing"]);
        assert_eq!(error(&value), "UNKNOWN_EFFECT");

        let mut value = minimal();
        value["effects"][0]["requires_capability"] = json!("cap.missing");
        assert_eq!(error(&value), "UNKNOWN_CAPABILITY");

        let mut value = minimal();
        value["capabilities"][0]["implies"] = json!(["cap.state.write"]);
        assert_eq!(error(&value), "CAPABILITY_CYCLE");

        let mut value = minimal();
        value["commands"][0]["capability_roots"] = json!(["cap.state.read"]);
        assert_eq!(error(&value), "CAPABILITY_NOT_REACHABLE");

        let mut value = minimal();
        value["commands"][0]["effects"] = json!([]);
        value["commands"][0]["capability_roots"] = json!([]);
        assert!(parse_validate_type_program(&serde_json::to_vec(&value).unwrap()).is_ok());
    }

    #[test]
    fn maximum_depth_semantic_cycles_fail_without_call_stack_recursion() {
        std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(|| {
                assert_maximum_depth_cycles_fail_closed();
            })
            .unwrap()
            .join()
            .unwrap();
    }

    fn assert_maximum_depth_cycles_fail_closed() {
        let types = (0..MAX_TYPES)
            .map(|index| TypeDef {
                id: format!("type.{index:04}"),
                kind: TypeKind::Record(vec![RecordField {
                    name: "next".into(),
                    type_id: format!("type.{:04}", (index + 1) % MAX_TYPES),
                }]),
            })
            .collect();
        let type_cycle = TypeProgram {
            capabilities: Vec::new(),
            commands: Vec::new(),
            effects: Vec::new(),
            matches: Vec::new(),
            types,
        };
        assert_eq!(
            validate_program(&type_cycle).unwrap_err().code,
            "RECURSIVE_TYPE"
        );

        let capabilities = (0..MAX_CAPABILITIES)
            .map(|index| CapabilityDef {
                id: format!("cap.{index:04}"),
                implies: vec![format!("cap.{:04}", (index + 1) % MAX_CAPABILITIES)],
            })
            .collect();
        let capability_cycle = TypeProgram {
            capabilities,
            commands: Vec::new(),
            effects: Vec::new(),
            matches: Vec::new(),
            types: Vec::new(),
        };
        assert_eq!(
            validate_program(&capability_cycle).unwrap_err().code,
            "CAPABILITY_CYCLE"
        );
    }

    #[test]
    fn byte_depth_string_and_collection_limits_have_boundaries() {
        let exact = vec![b' '; TYPE_PROGRAM_MAX_BYTES];
        assert_ne!(
            parse_validate_type_program(&exact).unwrap_err().code,
            "RESOURCE_LIMIT_EXCEEDED"
        );
        let excess = vec![b' '; TYPE_PROGRAM_MAX_BYTES + 1];
        assert_eq!(
            parse_validate_type_program(&excess).unwrap_err().code,
            "RESOURCE_LIMIT_EXCEEDED"
        );

        for (name, limit) in [
            ("capabilities", MAX_CAPABILITIES),
            ("commands", MAX_COMMANDS),
            ("effects", MAX_EFFECTS),
            ("matches", MAX_MATCHES),
            ("types", MAX_TYPES),
        ] {
            assert_wire_collection_boundary(name, limit);
        }

        let mut value = minimal();
        value["commands"][0]["id"] = json!("x".repeat(MAX_STRING_BYTES));
        assert!(parse_validate_type_program(&serde_json::to_vec(&value).unwrap()).is_ok());
        value["commands"][0]["id"] = json!("x".repeat(MAX_STRING_BYTES + 1));
        assert_eq!(error(&value), "RESOURCE_LIMIT_EXCEEDED");

        let nested = format!(
            "{}0{}",
            "[".repeat(MAX_JSON_DEPTH),
            "]".repeat(MAX_JSON_DEPTH)
        );
        assert_ne!(
            parse_validate_type_program(nested.as_bytes())
                .unwrap_err()
                .code,
            "RESOURCE_LIMIT_EXCEEDED"
        );
        let nested = format!(
            "{}0{}",
            "[".repeat(MAX_JSON_DEPTH + 1),
            "]".repeat(MAX_JSON_DEPTH + 1)
        );
        assert_eq!(
            parse_validate_type_program(nested.as_bytes())
                .unwrap_err()
                .code,
            "RESOURCE_LIMIT_EXCEEDED"
        );
    }

    #[test]
    fn field_case_and_edge_aggregate_limits_use_real_programs() {
        assert!(validate_program(&aggregate_program(MAX_FIELDS, 0, 0)).is_ok());
        assert_eq!(
            validate_program(&aggregate_program(MAX_FIELDS + 1, 0, 0))
                .unwrap_err()
                .code,
            "RESOURCE_LIMIT_EXCEEDED"
        );

        assert!(validate_program(&aggregate_program(0, MAX_CASES, 0)).is_ok());
        assert_eq!(
            validate_program(&aggregate_program(0, MAX_CASES + 1, 0))
                .unwrap_err()
                .code,
            "RESOURCE_LIMIT_EXCEEDED"
        );

        assert!(validate_program(&aggregate_program(MAX_FIELDS, MAX_CASES, 0)).is_ok());
        assert_eq!(
            validate_program(&aggregate_program(MAX_FIELDS, MAX_CASES, 1))
                .unwrap_err()
                .code,
            "RESOURCE_LIMIT_EXCEEDED"
        );
    }
}
