use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scalar {
    Bool,
    U64,
}
fn id(value: &str) -> Result<()> {
    if value.is_empty()
        || value.len() > 96
        || !value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    {
        return Err(error("PK_ID_INVALID", "short ASCII identifier required"));
    }
    Ok(())
}
fn sorted(values: &[String], min: usize, max: usize) -> Result<()> {
    if values.len() < min || values.len() > max {
        return Err(error("PK_RESOURCE_LIMIT", "collection size"));
    }
    if values.windows(2).any(|p| p[0] >= p[1]) {
        return Err(error(
            "PK_ORDER_OR_DUPLICATE",
            "strict bytewise order required",
        ));
    }
    Ok(())
}
fn scope(value: &Scope, active: bool, graph: &ProjectGraph) -> Result<()> {
    if let Scope::Nodes { nodes } = value {
        sorted(nodes, 1, 64)?;
        for node in nodes {
            if node.is_empty() || node.chars().count() > 256 {
                return Err(error("PK_RESOURCE_LIMIT", "scope identity"));
            }
            if active && !graph.contains_node(node) {
                return Err(error("PK_UNKNOWN_SCOPE", node));
            }
        }
    }
    Ok(())
}
struct Typing<'a> {
    fields: &'a Value,
    types: BTreeMap<&'a str, &'a str>,
    active: bool,
    nodes: usize,
    reads: BTreeSet<String>,
}
impl Typing<'_> {
    fn charge(&mut self, depth: usize) -> Result<()> {
        self.nodes += 1;
        if depth > 16 || self.nodes > 256 {
            return Err(error("PK_RESOURCE_LIMIT", "predicate depth or nodes"));
        }
        Ok(())
    }
    fn operand(&mut self, term: &Operand, depth: usize) -> Result<Option<Scalar>> {
        self.charge(depth)?;
        match term {
            Operand::Bool { .. } => Ok(Some(Scalar::Bool)),
            Operand::U64 { value } => {
                if *value > 9_007_199_254_740_991 {
                    return Err(error("PK_WIRE_INVALID", "unsafe JSON integer"));
                }
                Ok(Some(Scalar::U64))
            }
            Operand::State { field } => {
                if field.is_empty() || field.chars().count() > 256 {
                    return Err(error("PK_RESOURCE_LIMIT", "state field identity"));
                }
                self.reads.insert(state_id(field));
                if !self.active {
                    return Ok(None);
                }
                let ty = self
                    .fields
                    .get(field)
                    .and_then(Value::as_str)
                    .ok_or_else(|| error("PK_UNKNOWN_FIELD", field))?;
                match self.types.get(ty).copied() {
                    Some("bool") => Ok(Some(Scalar::Bool)),
                    Some("bounded_u64") => Ok(Some(Scalar::U64)),
                    _ => Err(error("PK_UNSUPPORTED_TYPE", field)),
                }
            }
        }
    }
    fn predicate(&mut self, p: &Predicate, depth: usize) -> Result<()> {
        self.charge(depth)?;
        match p {
            Predicate::Bool { .. } => {}
            Predicate::Not { value } => self.predicate(value, depth + 1)?,
            Predicate::All { values } | Predicate::Any { values } => {
                if values.is_empty() || values.len() > 16 {
                    return Err(error("PK_RESOURCE_LIMIT", "predicate collection"));
                }
                for value in values {
                    self.predicate(value, depth + 1)?;
                }
            }
            Predicate::Eq { left, right }
            | Predicate::Lt { left, right }
            | Predicate::Lte { left, right } => {
                let a = self.operand(left, depth + 1)?;
                let b = self.operand(right, depth + 1)?;
                if a.is_some() && b.is_some() && a != b {
                    return Err(error("PK_TYPE_MISMATCH", "comparison operands"));
                }
                if !matches!(p, Predicate::Eq { .. })
                    && (a == Some(Scalar::Bool) || b == Some(Scalar::Bool))
                {
                    return Err(error("PK_TYPE_MISMATCH", "ordering requires u64"));
                }
            }
            Predicate::IsTrue { value } => {
                if self.operand(value, depth + 1)? == Some(Scalar::U64) {
                    return Err(error("PK_TYPE_MISMATCH", "is_true requires bool"));
                }
            }
        }
        Ok(())
    }
}

pub(super) fn document(
    doc: &Document,
    source: &ModuleBundle,
    graph: &ProjectGraph,
) -> Result<BTreeMap<String, BTreeSet<String>>> {
    id(&doc.project_id)?;
    if let Some(parent) = &doc.parent {
        if parent.len() != 64
            || !parent
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(error("PK_PARENT_INVALID", "revision digest"));
        }
    }
    if doc.rules.len() > 256 || doc.decisions.len() > 256 {
        return Err(error("PK_RESOURCE_LIMIT", "record count"));
    }
    sorted(
        &doc.rules.iter().map(|r| r.id.clone()).collect::<Vec<_>>(),
        0,
        256,
    )?;
    sorted(
        &doc.decisions
            .iter()
            .map(|r| r.id.clone())
            .collect::<Vec<_>>(),
        0,
        256,
    )?;
    let mut ids = BTreeSet::new();
    for (name, task, replaces) in doc
        .rules
        .iter()
        .map(|r| (&r.id, &r.source_task, &r.replaces))
        .chain(
            doc.decisions
                .iter()
                .map(|r| (&r.id, &r.source_task, &r.replaces)),
        )
    {
        id(name)?;
        id(task)?;
        if let Some(previous) = replaces {
            id(previous)?;
        }
        if !ids.insert(name) {
            return Err(error("PK_ORDER_OR_DUPLICATE", "record identity"));
        }
    }
    let decisions: BTreeMap<_, _> = doc.decisions.iter().map(|d| (d.id.as_str(), d)).collect();
    for decision in &doc.decisions {
        if decision.reason.is_empty() || decision.reason.chars().count() > 4096 {
            return Err(error("PK_RESOURCE_LIMIT", "decision reason"));
        }
        scope(&decision.scope, decision.status.active(), graph)?;
    }
    let snapshot = source.audit();
    let program = &snapshot["program"];
    let types: BTreeMap<_, _> = program["types"]
        .as_array()
        .expect("verified types")
        .iter()
        .map(|t| (t["id"].as_str().unwrap(), t["kind"].as_str().unwrap()))
        .collect();
    let mut refs = BTreeMap::new();
    for rule in &doc.rules {
        if rule.kind != "state_invariant" {
            return Err(error("PK_UNSUPPORTED_RULE_KIND", &rule.kind));
        }
        scope(&rule.scope, rule.status.active(), graph)?;
        sorted(&rule.decision_ids, 1, 16)?;
        for linked in &rule.decision_ids {
            id(linked)?;
            let decision = decisions
                .get(linked.as_str())
                .ok_or_else(|| error("PK_MISSING_DECISION", linked))?;
            if rule.status == Status::Accepted && decision.status != Status::Accepted {
                return Err(error("PK_DECISION_NOT_ACCEPTED", linked));
            }
        }
        let mut typing = Typing {
            fields: &program["state"]["fields"],
            types: types.clone(),
            active: rule.status.active(),
            nodes: 0,
            reads: BTreeSet::new(),
        };
        typing.predicate(&rule.predicate, 1)?;
        refs.insert(rule.id.clone(), typing.reads);
    }
    Ok(refs)
}
