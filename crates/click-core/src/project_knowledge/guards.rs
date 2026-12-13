use super::*;
use crate::language::{PROGRAM_MAX_BYTES, VerifiedProgram};

pub(crate) const COMPILER: &str = "clickstack.rule-guards/1";
const DETAILS: &str = "cs_rule_details";
const INDEX: &str = "cs_rule_bit_index";
pub(crate) struct GuardProgram {
    pub(crate) program: Option<VerifiedProgram>,
    pub(crate) selection: Value,
    pub(crate) codes: BTreeMap<String, String>,
    pub(crate) initial: Option<Value>,
    pub(crate) base_graph_id: String,
    pub(crate) candidate_graph_id: String,
}

#[cfg(test)]
mod lowering_tests {
    use super::*;
    #[test]
    #[ignore = "explicit source-built guard/oracle profile; requires CLICKSTACK_REAL_TOOLCHAIN"]
    fn generated_guard_error_is_fatal_even_when_the_oracle_names_it() {
        use crate::module_authoring::{Toolchain, VerifierProfile, execute_checked_program};
        let file =
            std::env::var("CLICKSTACK_REAL_TOOLCHAIN").expect("explicit source-built config");
        let local: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
        let tools: Toolchain = serde_json::from_value(local["toolchain"].clone()).unwrap();
        let mut data: Value = serde_json::from_slice(include_bytes!(
            "../../../../docs/v2/project-source.fixture.json"
        ))
        .unwrap();
        let fields = data["manifest"].as_object_mut().unwrap();
        fields.remove("project_id");
        fields.remove("knowledge");
        fields.insert("schema_version".into(), json!(1));
        data["modules"]["entry"]["body"]["privacy"]["fields"]["state.value"] = json!("PRIVATE");
        data["modules"]["view"]["body"]["projections"][0]["fields"]["value"] =
            json!({"kind":"const","type":"Count","value":0});
        fn bundle(data: &mut Value) -> ModuleBundle {
            let modules = data["modules"].clone();
            for pin in data["manifest"]["modules"].as_array_mut().unwrap() {
                pin["sha256"] = json!(crate::hex_sha256(
                    &[
                        canonical(&modules[pin["name"].as_str().unwrap()]),
                        b"\n".to_vec()
                    ]
                    .concat()
                ));
            }
            ModuleBundle::from_source(data["manifest"].clone(), modules).unwrap()
        }
        let base = bundle(&mut data);
        let knowledge =
            ProjectKnowledge::parse(&canonical(&data["knowledge"]), "counter", &base).unwrap();
        data["modules"]["operation.000"]["body"]["transactions"][0]["steps"][1]["by"]["value"] =
            json!(5);
        let candidate = bundle(&mut data);
        let guarded = knowledge
            .guarded_transition_program(
                &base,
                &candidate,
                &["decl/transactions/counter.advance".into()],
            )
            .unwrap();
        let code = guarded.codes.keys().next().unwrap();
        let profile:VerifierProfile=serde_json::from_value(json!({"id":"guard-code-oracle-collision","scenarios":[
            {"id":"initial","operations":[{"kind":"project","projection_id":"counter.public"}],"expected":{"ok":true,"projection":{"value":0,"finished":false,"epoch":0,"table_closed":false}}},
            {"id":"violation","operations":[{"kind":"command","command_id":"counter.advance","event_id":"a","expected_state_version":0,"input":{}}],"expected":{"ok":false,"error_code":code}}
        ]})).unwrap();
        let program = guarded.program.as_ref().unwrap();
        execute_checked_program(program, &profile, &tools, None)
            .expect("ordinary oracle accepts its explicit expected error");
        let failure = execute_checked_program(program, &profile, &tools, Some(&guarded.codes))
            .err()
            .expect("guard error cannot become a rule pass");
        assert_eq!(failure.code, "MA_RULE_VIOLATION");
        assert_eq!(failure.details["rule_id"], "rule.value-limit");
    }
    #[test]
    fn compiler_matches_independent_bit_and_brand_lowering_goldens() {
        let fixture: Value = serde_json::from_slice(include_bytes!(
            "../../../../fixtures/clickstack-language/rule-guards/lowering-goldens.json"
        ))
        .unwrap();
        assert_eq!(
            fixture["reference_sha256"],
            crate::hex_sha256(include_bytes!(
                "../../../../scripts/tests/rule-guard-lowering.py"
            ))
        );
        for case in fixture["cases"].as_array().unwrap() {
            let predicate: Predicate = serde_json::from_value(case["predicate"].clone()).unwrap();
            let expression = Compiler::new(&fixture["program"])
                .unwrap()
                .predicate(&predicate)
                .unwrap();
            assert_eq!(
                crate::hex_sha256(&canonical(&expression.value)),
                case["expression_sha256"],
                "{}",
                case["id"]
            );
            assert_eq!(expression.nodes, case["nodes"].as_u64().unwrap() as usize);
            assert_eq!(expression.depth, case["depth"].as_u64().unwrap() as usize);
        }
    }
    #[test]
    fn compiler_refuses_a_valid_small_predicate_with_oversized_generated_expression() {
        let fixture: Value = serde_json::from_slice(include_bytes!(
            "../../../../fixtures/clickstack-language/rule-guards/lowering-goldens.json"
        ))
        .unwrap();
        let predicate:Predicate=serde_json::from_value(json!({"kind":"all","values":vec![json!({"kind":"lte","left":{"kind":"state","field":"left"},"right":{"kind":"state","field":"right"}});3]})).unwrap();
        assert!(
            Compiler::new(&fixture["program"])
                .unwrap()
                .predicate(&predicate)
                .is_err()
        );
    }
}
fn compiler_error(detail: impl Into<String>) -> KnowledgeError {
    error("PK_RULE_COMPILER_INVALID", detail)
}
fn union(base: &Value, next: &Value, family: &str) -> Result<Vec<Value>> {
    let mut records = BTreeMap::<String, Value>::new();
    for record in base[family]
        .as_array()
        .expect("constructed context")
        .iter()
        .chain(next[family].as_array().expect("constructed context"))
    {
        let id = record["id"].as_str().expect("checked ID").to_owned();
        if records.get(&id).is_some_and(|old| old != record) {
            return Err(compiler_error("conflicting frozen record"));
        }
        records.insert(id, record.clone());
    }
    Ok(records.into_values().collect())
}
impl ProjectKnowledge {
    pub(crate) fn guarded_transition_program(
        &self,
        base: &ModuleBundle,
        candidate: &ModuleBundle,
        targets: &[String],
    ) -> Result<GuardProgram> {
        let before = self.context(base, targets)?;
        let rebound = Self::parse(
            &canonical(&self.audit()),
            &self.document.project_id,
            candidate,
        )?;
        let after = rebound.context(candidate, targets)?;
        let selection = json!({"rules":union(&before,&after,"mandatory_rules")?,"decisions":union(&before,&after,"decisions")?});
        if canonical(&selection).len() > 262_144 {
            return Err(error(
                "PK_RULE_SELECTION_LIMIT",
                "complete base/candidate obligation union",
            ));
        }
        let mut output = GuardProgram {
            program: None,
            selection,
            codes: BTreeMap::new(),
            initial: None,
            base_graph_id: before["graph_id"].as_str().unwrap().into(),
            candidate_graph_id: after["graph_id"].as_str().unwrap().into(),
        };
        if output.selection["rules"].as_array().unwrap().is_empty() {
            return Ok(output);
        }
        let selected: BTreeSet<_> = output.selection["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].as_str().unwrap())
            .collect();
        let rules: Vec<_> = rebound
            .document
            .rules
            .iter()
            .filter(|r| selected.contains(r.id.as_str()))
            .collect();
        let mut program = candidate.audit()["program"].clone();
        for rule in &rules {
            if !super::evaluate::predicate(&rule.predicate, &program["state"]["initial"])? {
                return Err(error(
                    "PK_RULE_INITIAL_FAILED",
                    format!("rule_id={}", rule.id),
                ));
            }
        }
        output.initial = Some(
            json!({"mode":"INITIAL_TYPED_RULE_EVALUATION","all_hold":true,"state_sha256":crate::hex_sha256(&canonical(&program["state"]["initial"]))}),
        );
        let original_len = canonical(&program).len();
        let transactions = program["transactions"].as_array().unwrap().len().max(1);
        let mut compiler = Compiler::new(&program)?;
        let mut steps = Vec::new();
        let mut guard_bytes = 0usize;
        for rule in rules {
            let code = format!("CS_V2_RULE_{}", crate::hex_sha256(rule.id.as_bytes()));
            if program["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["code"] == code)
                || output.codes.insert(code.clone(), rule.id.clone()).is_some()
            {
                return Err(error(
                    "PK_RULE_NAMESPACE_COLLISION",
                    "guard diagnostic namespace",
                ));
            }
            let condition = compiler.predicate(&rule.predicate)?.value;
            let step = json!({"kind":"require","condition":condition,"code":code,"details":{}});
            guard_bytes = guard_bytes
                .checked_add(canonical(&step).len() + 1)
                .ok_or_else(|| compiler_error("guard expansion"))?;
            if guard_bytes
                .checked_mul(transactions)
                .and_then(|n| n.checked_add(original_len))
                .is_none_or(|n| n > PROGRAM_MAX_BYTES)
            {
                return Err(compiler_error("guarded program byte budget"));
            }
            steps.push(step);
        }
        let used_index = compiler.used_index;
        for id in std::iter::once(DETAILS).chain(used_index.then_some(INDEX)) {
            if program["types"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["id"] == id)
            {
                return Err(error("PK_RULE_NAMESPACE_COLLISION", "guard type namespace"));
            }
        }
        program["types"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":DETAILS,"kind":"record","fields":{}}));
        if used_index {
            program["types"]
                .as_array_mut()
                .unwrap()
                .push(json!({"id":INDEX,"kind":"bounded_u64","min":0,"max":63}));
        }
        for code in output.codes.keys() {
            program["diagnostics"]
                .as_array_mut()
                .unwrap()
                .push(json!({"code":code,"details_type":DETAILS}));
        }
        for transaction in program["transactions"].as_array_mut().unwrap() {
            transaction["steps"]
                .as_array_mut()
                .unwrap()
                .extend(steps.iter().cloned());
            let effects = transaction["effects"].as_array_mut().unwrap();
            if !effects.iter().any(|e| e == "STATE_READ") {
                effects.push(json!("STATE_READ"));
            }
        }
        output.program = Some(
            VerifiedProgram::parse(&canonical(&program))
                .map_err(|d| compiler_error(format!("language_code={}", d.code)))?,
        );
        Ok(output)
    }
}

struct Expr {
    value: Value,
    nodes: usize,
    depth: usize,
}
fn node(value: Value, children: &[&Expr]) -> Result<Expr> {
    let nodes = 1 + children.iter().map(|c| c.nodes).sum::<usize>();
    let depth = 1 + children.iter().map(|c| c.depth).max().unwrap_or(0);
    if nodes > 4096 || depth > 32 || canonical(&value).len() > PROGRAM_MAX_BYTES {
        return Err(compiler_error("generated expression budget"));
    }
    Ok(Expr {
        value,
        nodes,
        depth,
    })
}
struct Compiler {
    bool_id: String,
    fields: BTreeMap<String, (String, Option<u64>)>,
    used_index: bool,
}
impl Compiler {
    fn new(program: &Value) -> Result<Self> {
        let types: BTreeMap<_, _> = program["types"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| (t["id"].as_str().unwrap(), t))
            .collect();
        let mut fields = BTreeMap::new();
        for (field, id) in program["state"]["fields"].as_object().unwrap() {
            let id = id.as_str().unwrap();
            let ty = types[id];
            let bound = match ty["kind"].as_str() {
                Some("bool") => None,
                Some("bounded_u64") => Some(ty["max"].as_u64().unwrap()),
                _ => continue,
            };
            fields.insert(field.clone(), (id.to_owned(), bound));
        }
        Ok(Self {
            bool_id: program["roles"]["boolean_type"].as_str().unwrap().into(),
            fields,
            used_index: false,
        })
    }
    fn boolean(&self, value: bool) -> Result<Expr> {
        node(
            json!({"kind":"const","type":self.bool_id,"value":value}),
            &[],
        )
    }
    fn unary(&self, kind: &str, value: Expr) -> Result<Expr> {
        node(json!({"kind":kind,"value":value.value}), &[&value])
    }
    fn binary(&self, kind: &str, left: Expr, right: Expr) -> Result<Expr> {
        node(
            json!({"kind":kind,"left":left.value,"right":right.value}),
            &[&left, &right],
        )
    }
    fn logical(&self, kind: &str, items: Vec<Expr>) -> Result<Expr> {
        node(
            json!({"kind":kind,"items":items.iter().map(|x|&x.value).collect::<Vec<_>>()}),
            &items.iter().collect::<Vec<_>>(),
        )
    }
    fn bool_term(&self, term: &Operand) -> Result<Expr> {
        match term {
            Operand::Bool { value } => self.boolean(*value),
            Operand::State { field } => {
                let (id, bound) = self
                    .fields
                    .get(field)
                    .ok_or_else(|| compiler_error("unknown field"))?;
                if bound.is_some() {
                    return Err(compiler_error("Bool operand required"));
                }
                let reference = node(json!({"kind":"ref","path":format!("state.{field}")}), &[])?;
                let constant = node(json!({"kind":"const","type":id,"value":true}), &[])?;
                self.binary("eq", reference, constant)
            }
            _ => Err(compiler_error("Bool operand required")),
        }
    }
    fn is_bool(&self, term: &Operand) -> bool {
        matches!(term, Operand::Bool { .. })
            || matches!(term,Operand::State{field} if self.fields.get(field).is_some_and(|(_,bound)|bound.is_none()))
    }
    fn maximum(&self, term: &Operand) -> Result<u64> {
        let value = match term {
            Operand::U64 { value } => *value,
            Operand::State { field } => self
                .fields
                .get(field)
                .and_then(|(_, b)| *b)
                .ok_or_else(|| compiler_error("unsigned operand required"))?,
            _ => return Err(compiler_error("unsigned operand required")),
        };
        if value > 9_007_199_254_740_991 {
            return Err(compiler_error("safe unsigned source required"));
        }
        Ok(value)
    }
    fn bit(&mut self, term: &Operand, index: u32) -> Result<Expr> {
        match term {
            Operand::U64 { value } => self.boolean(value & (1u64 << index) != 0),
            Operand::State { field } => {
                self.maximum(term)?;
                self.used_index = true;
                let value = node(json!({"kind":"ref","path":format!("state.{field}")}), &[])?;
                let bit = node(json!({"kind":"const","type":INDEX,"value":index}), &[])?;
                node(
                    json!({"kind":"bit_test","value":value.value,"bit":bit.value}),
                    &[&value, &bit],
                )
            }
            _ => Err(compiler_error("unsigned bit operand")),
        }
    }
    fn equal(&mut self, left: &Operand, right: &Operand, first: u32, end: u32) -> Result<Expr> {
        let mut items = Vec::new();
        for bit in first..end {
            let a = self.bit(left, bit)?;
            let b = self.bit(right, bit)?;
            items.push(self.binary("eq", a, b)?);
        }
        self.logical("and", items)
    }
    fn less(&mut self, left: &Operand, right: &Operand, first: u32, end: u32) -> Result<Expr> {
        if end - first == 1 {
            let a = self.bit(left, first)?;
            let b = self.bit(right, first)?;
            let not = self.unary("not", a)?;
            return self.logical("and", vec![not, b]);
        }
        let middle = first + (end - first) / 2;
        let high = self.less(left, right, middle, end)?;
        let same = self.equal(left, right, middle, end)?;
        let low = self.less(left, right, first, middle)?;
        let tail = self.logical("and", vec![same, low])?;
        self.logical("or", vec![high, tail])
    }
    fn predicate(&mut self, predicate: &Predicate) -> Result<Expr> {
        match predicate {
            Predicate::Bool { value } => self.boolean(*value),
            Predicate::Not { value } => {
                let child = self.predicate(value)?;
                self.unary("not", child)
            }
            Predicate::All { values } | Predicate::Any { values } => {
                let mut items = Vec::new();
                let mut nodes = 1usize;
                let mut bytes = 0usize;
                for value in values {
                    let child = self.predicate(value)?;
                    nodes += child.nodes;
                    bytes += canonical(&child.value).len();
                    if nodes > 4096 || bytes > PROGRAM_MAX_BYTES {
                        return Err(compiler_error("generated expression budget"));
                    }
                    items.push(child);
                }
                self.logical(
                    if matches!(predicate, Predicate::All { .. }) {
                        "and"
                    } else {
                        "or"
                    },
                    items,
                )
            }
            Predicate::IsTrue { value } => self.bool_term(value),
            Predicate::Eq { left, right }
            | Predicate::Lt { left, right }
            | Predicate::Lte { left, right } => {
                if self.is_bool(left) {
                    if !matches!(predicate, Predicate::Eq { .. }) {
                        return Err(compiler_error("unsigned ordering required"));
                    }
                    return self.binary("eq", self.bool_term(left)?, self.bool_term(right)?);
                }
                let maximum = self.maximum(left)?.max(self.maximum(right)?);
                let width = (64 - maximum.leading_zeros()).max(1);
                if matches!(predicate, Predicate::Eq { .. }) {
                    return self.equal(left, right, 0, width);
                }
                let less = self.less(left, right, 0, width)?;
                if matches!(predicate, Predicate::Lt { .. }) {
                    Ok(less)
                } else {
                    let same = self.equal(left, right, 0, width)?;
                    self.logical("or", vec![less, same])
                }
            }
        }
    }
}
