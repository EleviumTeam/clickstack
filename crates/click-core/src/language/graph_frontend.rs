use super::{Diagnostic, Result, VerifiedProgram};
use crate::{StrictValue, check_json_depth, hex_sha256, map_json_error};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

const GRAPH_NUMERIC_CARRIER_MAX: u64 = 9_007_199_254_740_991;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum GraphValueType {
    Bool,
    BoundedU64 { min: u64, max: u64 },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GraphField {
    pub field: String,
    pub node: String,
    pub value_type: GraphValueType,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GraphFrontendSpec {
    pub command_id: String,
    pub input_range_code: String,
    pub inputs: Vec<GraphField>,
    pub output_range_code: String,
    pub outputs: Vec<GraphField>,
    pub require_failure_code: String,
}

#[derive(Clone, Debug)]
pub struct GraphExecutable {
    pub canonical_ir_sha256: String,
    pub program: VerifiedProgram,
    pub program_bytes: Vec<u8>,
    pub source_to_ir: Vec<GraphOperationLink>,
}

#[derive(Clone, Debug, Serialize)]
pub struct GraphOperationLink {
    pub ir_node: String,
    pub operation: String,
    pub source_node: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceGraph {
    schema_version: u32,
    graph_id: String,
    nodes: Vec<GraphNode>,
    edges: Vec<GraphEdge>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GraphNode {
    logical_id: String,
    kind: String,
    name: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct GraphEdge {
    from: String,
    role: String,
    to: String,
}

pub fn compile_typed_graph(
    graph_bytes: &[u8],
    spec: &GraphFrontendSpec,
) -> Result<GraphExecutable> {
    check_json_depth(graph_bytes)
        .map_err(|error| Diagnostic::new("CL_WIRE_INVALID", error.to_string()))?;
    let strict: StrictValue = serde_json::from_slice(graph_bytes)
        .map_err(|error| Diagnostic::new("CL_WIRE_INVALID", map_json_error(error).to_string()))?;
    let graph: SourceGraph = serde_json::from_value(strict.to_json())
        .map_err(|error| Diagnostic::new("CL_WIRE_INVALID", error.to_string()))?;
    if graph.schema_version != 1 {
        return Err(Diagnostic::new("CL_UNKNOWN_SCHEMA", "typed graph"));
    }
    // graph_id is provenance only. It never participates in semantic dispatch.
    if graph.graph_id.is_empty() || spec.command_id.is_empty() {
        return Err(Diagnostic::new("CL_WIRE_INVALID", "graph identity"));
    }
    let nodes: BTreeMap<_, _> = graph
        .nodes
        .iter()
        .map(|node| (node.logical_id.clone(), node.clone()))
        .collect();
    if nodes.len() != graph.nodes.len() {
        return Err(Diagnostic::new("CL_DUPLICATE_ID", "graph node"));
    }
    for edge in &graph.edges {
        if !matches!(
            edge.role.as_str(),
            "input_type" | "requires" | "output_type"
        ) {
            return Err(Diagnostic::new("CL_UNKNOWN_KIND", &edge.role));
        }
        if !nodes.contains_key(&edge.from) || !nodes.contains_key(&edge.to) {
            return Err(Diagnostic::new("CL_UNKNOWN_REFERENCE", "graph edge"));
        }
    }
    let input_by_node: BTreeMap<_, _> = spec
        .inputs
        .iter()
        .map(|field| (field.node.clone(), field))
        .collect();
    let output_by_node: BTreeMap<_, _> = spec
        .outputs
        .iter()
        .map(|field| (field.node.clone(), field))
        .collect();
    if input_by_node.len() != spec.inputs.len() || output_by_node.len() != spec.outputs.len() {
        return Err(Diagnostic::new("CL_DUPLICATE_ID", "port mapping"));
    }
    for (node_id, field) in input_by_node.iter().chain(output_by_node.iter()) {
        if nodes
            .get(node_id)
            .is_none_or(|node| node.kind != "record_type")
            || field.field.is_empty()
        {
            return Err(Diagnostic::new("CL_TYPE_MISMATCH", "port mapping"));
        }
    }

    let operation_ordinals =
        canonical_operation_ordinals(&graph.edges, &nodes, &input_by_node, &output_by_node)?;

    let mut lowerer = Lowerer {
        edges: &graph.edges,
        input_by_node,
        nodes: &nodes,
        visiting: BTreeSet::new(),
        values: BTreeMap::new(),
        requirements: Vec::new(),
        output_by_producer: BTreeMap::new(),
        operation_ordinals,
        require_failure_code: &spec.require_failure_code,
    };
    for (output_node, field) in &output_by_node {
        let producer = lowerer.single_edge(output_node, "output_type")?.to_string();
        if lowerer
            .output_by_producer
            .insert(producer, *field)
            .is_some()
        {
            return Err(Diagnostic::new(
                "CL_TYPE_MISMATCH",
                "duplicate output producer",
            ));
        }
    }
    let mut output_expressions = BTreeMap::new();
    for (output_node, field) in &output_by_node {
        let source = lowerer.single_edge(output_node, "output_type")?.to_string();
        output_expressions.insert(field.field.clone(), lowerer.lower(&source)?);
    }
    let command_nodes: Vec<_> = nodes
        .values()
        .filter(|node| node.kind == "command_type")
        .map(|node| node.logical_id.clone())
        .collect();
    for node in command_nodes {
        lowerer.lower(&node)?;
    }
    lowerer
        .requirements
        .sort_by_key(|value| serde_json::to_vec(value).unwrap_or_default());

    let program_value = build_program(spec, &lowerer.requirements, &output_expressions)?;
    let program_bytes = serde_json::to_vec(&program_value)
        .map_err(|error| Diagnostic::new("CL_WIRE_INVALID", error.to_string()))?;
    let program = VerifiedProgram::parse(&program_bytes)?;
    let canonical_ir = json!({
        "command":spec.command_id,
        "outputs":output_expressions,
        "requirements":lowerer.requirements,
    });
    let canonical_ir_sha256 = hex_sha256(
        &serde_json::to_vec(&canonical_ir)
            .map_err(|error| Diagnostic::new("CL_WIRE_INVALID", error.to_string()))?,
    );
    let source_to_ir = graph
        .nodes
        .iter()
        .filter(|node| node.kind == "command_type")
        .flat_map(|node| {
            let operations: &[&str] = match node.name.as_str() {
                "bit_test" => &["bit_test"],
                "assert_false" => &["require"],
                "bit_set" => &["bit_set"],
                "add_bool" => &["bool_to_u64", "add_checked"],
                _ => &[],
            };
            operations.iter().map(|operation| GraphOperationLink {
                ir_node: format!("operation:{operation}"),
                operation: (*operation).into(),
                source_node: node.logical_id.clone(),
            })
        })
        .collect();
    Ok(GraphExecutable {
        canonical_ir_sha256,
        program,
        program_bytes,
        source_to_ir,
    })
}

struct Lowerer<'a> {
    edges: &'a [GraphEdge],
    input_by_node: BTreeMap<String, &'a GraphField>,
    nodes: &'a BTreeMap<String, GraphNode>,
    visiting: BTreeSet<String>,
    values: BTreeMap<String, Value>,
    requirements: Vec<Value>,
    output_by_producer: BTreeMap<String, &'a GraphField>,
    operation_ordinals: BTreeMap<String, u64>,
    require_failure_code: &'a str,
}

fn canonical_operation_ordinals(
    edges: &[GraphEdge],
    nodes: &BTreeMap<String, GraphNode>,
    input_by_node: &BTreeMap<String, &GraphField>,
    output_by_node: &BTreeMap<String, &GraphField>,
) -> Result<BTreeMap<String, u64>> {
    let mut ordinals = BTreeMap::new();
    let mut visiting = BTreeSet::new();
    let mut next = 0_u64;
    let mut requirements: Vec<_> = nodes
        .values()
        .filter(|node| node.kind == "command_type" && node.name == "assert_false")
        .map(|node| node.logical_id.clone())
        .collect();
    requirements.sort_by_key(|node| {
        operation_fingerprint(node, edges, nodes, input_by_node, &mut BTreeSet::new())
            .unwrap_or_default()
    });
    for node in requirements {
        assign_operation_ordinal(
            &node,
            edges,
            nodes,
            input_by_node,
            &mut visiting,
            &mut ordinals,
            &mut next,
        )?;
    }
    let mut outputs: Vec<_> = output_by_node
        .iter()
        .map(|(node, field)| (field.field.clone(), node.clone()))
        .collect();
    outputs.sort();
    for (_, output_node) in outputs {
        let producer = single_graph_edge(edges, &output_node, "output_type")?;
        assign_operation_ordinal(
            producer,
            edges,
            nodes,
            input_by_node,
            &mut visiting,
            &mut ordinals,
            &mut next,
        )?;
    }
    let mut remaining: Vec<_> = nodes
        .values()
        .filter(|node| node.kind == "command_type" && !ordinals.contains_key(&node.logical_id))
        .map(|node| node.logical_id.clone())
        .collect();
    remaining.sort_by_key(|node| {
        operation_fingerprint(node, edges, nodes, input_by_node, &mut BTreeSet::new())
            .unwrap_or_default()
    });
    for node in remaining {
        assign_operation_ordinal(
            &node,
            edges,
            nodes,
            input_by_node,
            &mut visiting,
            &mut ordinals,
            &mut next,
        )?;
    }
    Ok(ordinals)
}

fn operation_roles(name: &str) -> &'static [&'static str] {
    match name {
        "assert_false" => &["input_type"],
        "add_bool" | "bit_set" | "bit_test" => &["input_type", "requires"],
        _ => &[],
    }
}

fn single_graph_edge<'a>(edges: &'a [GraphEdge], from: &str, role: &str) -> Result<&'a str> {
    let mut matching = edges
        .iter()
        .filter(|edge| edge.from == from && edge.role == role);
    let edge = matching
        .next()
        .ok_or_else(|| Diagnostic::new("CL_TYPE_MISMATCH", format!("{from}.{role}")))?;
    if matching.next().is_some() {
        return Err(Diagnostic::new(
            "CL_TYPE_MISMATCH",
            format!("{from}.{role}"),
        ));
    }
    Ok(&edge.to)
}

fn operation_fingerprint(
    node_id: &str,
    edges: &[GraphEdge],
    nodes: &BTreeMap<String, GraphNode>,
    input_by_node: &BTreeMap<String, &GraphField>,
    visiting: &mut BTreeSet<String>,
) -> Result<String> {
    if let Some(field) = input_by_node.get(node_id) {
        return Ok(format!("input:{}", field.field));
    }
    if !visiting.insert(node_id.into()) {
        return Err(Diagnostic::new("CL_TYPE_MISMATCH", "graph cycle"));
    }
    let node = nodes
        .get(node_id)
        .ok_or_else(|| Diagnostic::new("CL_UNKNOWN_REFERENCE", node_id))?;
    let mut operands = Vec::new();
    for role in operation_roles(&node.name) {
        let target = single_graph_edge(edges, node_id, role)?;
        operands.push(format!(
            "{role}:{}",
            operation_fingerprint(target, edges, nodes, input_by_node, visiting)?
        ));
    }
    visiting.remove(node_id);
    Ok(format!("{}({})", node.name, operands.join(",")))
}

fn assign_operation_ordinal(
    node_id: &str,
    edges: &[GraphEdge],
    nodes: &BTreeMap<String, GraphNode>,
    input_by_node: &BTreeMap<String, &GraphField>,
    visiting: &mut BTreeSet<String>,
    ordinals: &mut BTreeMap<String, u64>,
    next: &mut u64,
) -> Result<()> {
    if input_by_node.contains_key(node_id) || ordinals.contains_key(node_id) {
        return Ok(());
    }
    if !visiting.insert(node_id.into()) {
        return Err(Diagnostic::new("CL_TYPE_MISMATCH", "graph cycle"));
    }
    let node = nodes
        .get(node_id)
        .ok_or_else(|| Diagnostic::new("CL_UNKNOWN_REFERENCE", node_id))?;
    for role in operation_roles(&node.name) {
        assign_operation_ordinal(
            single_graph_edge(edges, node_id, role)?,
            edges,
            nodes,
            input_by_node,
            visiting,
            ordinals,
            next,
        )?;
    }
    visiting.remove(node_id);
    ordinals.insert(node_id.into(), *next);
    *next = next
        .checked_add(1)
        .ok_or_else(|| Diagnostic::new("CL_RESOURCE_LIMIT", "operation ordinal"))?;
    Ok(())
}

impl Lowerer<'_> {
    fn lower(&mut self, node_id: &str) -> Result<Value> {
        if let Some(value) = self.values.get(node_id) {
            return Ok(value.clone());
        }
        if let Some(field) = self.input_by_node.get(node_id) {
            return Ok(json!({"kind":"ref","path":format!("input.{}",field.field)}));
        }
        if !self.visiting.insert(node_id.into()) {
            return Err(Diagnostic::new("CL_TYPE_MISMATCH", "graph cycle"));
        }
        let node = self
            .nodes
            .get(node_id)
            .ok_or_else(|| Diagnostic::new("CL_UNKNOWN_REFERENCE", node_id))?;
        if node.kind != "command_type" {
            return Err(Diagnostic::new("CL_TYPE_MISMATCH", node_id));
        }
        let value = match node.name.as_str() {
            "bit_test" => json!({
                "bit":self.lower_owned(node_id,"requires")?,
                "kind":"bit_test",
                "value":self.lower_owned(node_id,"input_type")?,
            }),
            "assert_false" => {
                let operand = self.lower_owned(node_id, "input_type")?;
                let instruction = self
                    .operation_ordinals
                    .get(node_id)
                    .copied()
                    .ok_or_else(|| Diagnostic::new("CL_UNKNOWN_REFERENCE", "operation ordinal"))?;
                self.requirements.push(json!({
                    "code":self.require_failure_code,
                    "condition":{"kind":"not","value":operand},
                    "details":{"instruction":{"kind":"const","type":"MirInstructionIndex","value":instruction}},
                    "kind":"require"
                }));
                json!({"kind":"const","type":"Bool","value":true})
            }
            "bit_set" => json!({
                "bit":self.lower_owned(node_id,"requires")?,
                "kind":"bit_set",
                "value":self.lower_owned(node_id,"input_type")?,
            }),
            "add_bool" => json!({
                "kind":"add_checked",
                "left":self.lower_owned(node_id,"input_type")?,
                "right":{"kind":"bool_to_u64","type":self.output_type_id(node_id)?,"value":self.lower_owned(node_id,"requires")?}
            }),
            other => return Err(Diagnostic::new("CL_CAPABILITY_GAP", other)),
        };
        self.visiting.remove(node_id);
        self.values.insert(node_id.into(), value.clone());
        Ok(value)
    }

    fn single_edge(&self, from: &str, role: &str) -> Result<&str> {
        let matches: Vec<_> = self
            .edges
            .iter()
            .filter(|edge| edge.from == from && edge.role == role)
            .collect();
        if matches.len() != 1 {
            return Err(Diagnostic::new(
                "CL_TYPE_MISMATCH",
                format!("{from}.{role}"),
            ));
        }
        Ok(&matches[0].to)
    }

    fn lower_owned(&mut self, from: &str, role: &str) -> Result<Value> {
        let target = self.single_edge(from, role)?.to_string();
        self.lower(&target)
    }

    fn output_type_id(&self, producer: &str) -> Result<String> {
        self.output_by_producer
            .get(producer)
            .map(|field| field_type_id(field))
            .ok_or_else(|| Diagnostic::new("CL_TYPE_MISMATCH", "operation output"))
    }
}

fn build_program(
    spec: &GraphFrontendSpec,
    requirements: &[Value],
    outputs: &BTreeMap<String, Value>,
) -> Result<Value> {
    let mut types = vec![
        json!({"id":"Bool","kind":"bool"}),
        json!({"id":"Count","kind":"bounded_u64","max":128,"min":0}),
        json!({"brand":"event","id":"EventId","kind":"branded_id"}),
        json!({"brand":"semantic-field","id":"MirFieldId","kind":"branded_id"}),
        json!({"id":"MirInstructionIndex","kind":"bounded_u64","max":63,"min":0}),
        json!({"fields":{"field":"MirFieldId"},"id":"MirFieldDetails","kind":"record"}),
        json!({"fields":{"instruction":"MirInstructionIndex"},"id":"MirInstructionDetails","kind":"record"}),
        json!({"id":"TimeMs","kind":"bounded_u64","max":9007199254740991_u64,"min":0}),
    ];
    let mut input_fields = Map::new();
    let mut state_fields = Map::new();
    let mut initial = Map::new();
    let mut privacy = Map::new();
    let mut field_types: BTreeMap<String, GraphValueType> = BTreeMap::new();
    for field in spec.inputs.iter().chain(spec.outputs.iter()) {
        if let Some(prior) = field_types.get(&field.field) {
            if !same_kind(prior, &field.value_type) {
                return Err(Diagnostic::new("CL_TYPE_MISMATCH", &field.field));
            }
            field_types.insert(field.field.clone(), union_type(prior, &field.value_type));
        } else {
            field_types.insert(field.field.clone(), field.value_type.clone());
        }
    }
    for (field, value_type) in &field_types {
        if matches!(value_type, GraphValueType::BoundedU64 { .. }) {
            // The wire carrier must admit values immediately outside a semantic
            // port bound so the source-declared range guard can return its
            // declared diagnostic. The transaction guard remains the authority
            // for the narrower source bound and runs before graph operations.
            types.push(json!({
                "id":format!("{field}.Value"),
                "kind":"bounded_u64",
                "max":GRAPH_NUMERIC_CARRIER_MAX,
                "min":0
            }));
        }
    }
    for field in &spec.inputs {
        let id = field_type_id(field);
        input_fields.insert(field.field.clone(), Value::String(id));
    }
    for field in &spec.outputs {
        let id = field_type_id(field);
        state_fields.insert(field.field.clone(), Value::String(id));
        initial.insert(field.field.clone(), initial_value(&field.value_type));
        privacy.insert(
            format!("state.{}", field.field),
            Value::String("PUBLIC".into()),
        );
    }
    state_fields.insert("terminal".into(), Value::String("Bool".into()));
    initial.insert("terminal".into(), Value::Bool(false));
    privacy.insert("state.terminal".into(), Value::String("PUBLIC".into()));
    types.push(json!({"fields":input_fields,"id":"GraphInput","kind":"record"}));
    types.push(json!({"fields":state_fields,"id":"GraphState","kind":"record"}));
    let mut steps = Vec::new();
    for field in &spec.inputs {
        if let GraphValueType::BoundedU64 { min, max } = field.value_type {
            steps.push(range_requirement(
                &format!("input.{}", field.field),
                &field.field,
                &format!("{}.Value", field.field),
                min,
                max,
                &spec.input_range_code,
            ));
        }
    }
    steps.extend_from_slice(requirements);
    for (field, expression) in outputs {
        if let Some(GraphField {
            value_type: GraphValueType::BoundedU64 { min, max },
            ..
        }) = spec.outputs.iter().find(|value| &value.field == field)
        {
            steps.push(range_expression_requirement(
                expression.clone(),
                field,
                &format!("{}.Value", field),
                *min,
                *max,
                &spec.output_range_code,
            ));
        }
        steps.push(json!({"kind":"set","target":format!("state.{field}"),"value":expression}));
    }
    let projection_fields: Map<String, Value> = outputs
        .keys()
        .map(|field| {
            (
                field.clone(),
                json!({"kind":"ref","path":format!("state.{field}")}),
            )
        })
        .collect();
    Ok(json!({
        "commands":[{"id":spec.command_id,"input":"GraphInput","transaction":"graph.execute"}],
        "deadlines":[],
        "diagnostics":[
            {"code":spec.input_range_code,"details_type":"MirFieldDetails"},
            {"code":spec.output_range_code,"details_type":"MirFieldDetails"},
            {"code":spec.require_failure_code,"details_type":"MirInstructionDetails"}
        ],
        "domain":"clickstack.program",
        "events":[],
        "language_version":1,
        "limits":{"max_events":1,"max_state_bytes":4096},
        "privacy":{"default":"PRIVATE","fields":privacy},
        "projections":[{"fields":projection_fields,"id":"graph.public","visibility":"PUBLIC"}],
        "roles":{"boolean_type":"Bool","count_type":"Count","event_id_type":"EventId","terminal_path":"state.terminal","time_type":"TimeMs"},
        "schema_version":1,
        "state":{"fields":state_fields,"initial":initial,"type":"GraphState"},
        "transactions":[{"effects":["STATE_READ","STATE_WRITE"],"id":"graph.execute","input":"GraphInput","steps":steps,"trigger":{"command":spec.command_id}}],
        "types":types
    }))
}

fn field_type_id(field: &GraphField) -> String {
    match field.value_type {
        GraphValueType::Bool => "Bool".into(),
        GraphValueType::BoundedU64 { .. } => format!("{}.Value", field.field),
    }
}

fn initial_value(value_type: &GraphValueType) -> Value {
    match value_type {
        GraphValueType::Bool => Value::Bool(false),
        GraphValueType::BoundedU64 { min, .. } => json!(min),
    }
}

fn same_kind(left: &GraphValueType, right: &GraphValueType) -> bool {
    matches!(
        (left, right),
        (GraphValueType::Bool, GraphValueType::Bool)
            | (
                GraphValueType::BoundedU64 { .. },
                GraphValueType::BoundedU64 { .. }
            )
    )
}

fn union_type(left: &GraphValueType, right: &GraphValueType) -> GraphValueType {
    match (left, right) {
        (GraphValueType::Bool, GraphValueType::Bool) => GraphValueType::Bool,
        (
            GraphValueType::BoundedU64 {
                min: left_min,
                max: left_max,
            },
            GraphValueType::BoundedU64 {
                min: right_min,
                max: right_max,
            },
        ) => GraphValueType::BoundedU64 {
            min: (*left_min).min(*right_min),
            max: (*left_max).max(*right_max),
        },
        _ => unreachable!("same_kind checked"),
    }
}

fn range_requirement(
    path: &str,
    field: &str,
    type_id: &str,
    min: u64,
    max: u64,
    code: &str,
) -> Value {
    range_expression_requirement(
        json!({"kind":"ref","path":path}),
        field,
        type_id,
        min,
        max,
        code,
    )
}

fn range_expression_requirement(
    expression: Value,
    field: &str,
    type_id: &str,
    min: u64,
    max: u64,
    code: &str,
) -> Value {
    json!({
        "code":code,
        "condition":{"items":[
            {"kind":"lte","left":{"kind":"const","type":type_id,"value":min},"right":expression},
            {"kind":"lte","left":expression,"right":{"kind":"const","type":type_id,"value":max}}
        ],"kind":"and"},
        "details":{"field":{"kind":"const","type":"MirFieldId","value":field}},
        "kind":"require"
    })
}
