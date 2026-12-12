use super::*;

const SECTIONS: [&str; 7] = [
    "types",
    "commands",
    "transactions",
    "deadlines",
    "events",
    "diagnostics",
    "projections",
];

struct Builder {
    nodes: BTreeMap<String, Node>,
    edges: BTreeSet<Edge>,
}
impl Builder {
    fn node(&mut self, id: String, kind: &'static str, owner: &str, name: &str) -> Result<()> {
        if name.is_empty() || owner.is_empty() {
            return Err(error("PG_UNKNOWN_REFERENCE", "empty graph identity"));
        }
        if id.chars().count() > 256 || name.chars().count() > 256 || owner.chars().count() > 96 {
            return Err(error("PG_RESOURCE_LIMIT", "graph identity length"));
        }
        if self
            .nodes
            .insert(
                id.clone(),
                Node {
                    id,
                    kind,
                    owner: owner.into(),
                    name: name.into(),
                },
            )
            .is_some()
        {
            return Err(error("PG_DUPLICATE_NODE", name));
        }
        if self.nodes.len() > MAX_NODES {
            return Err(error("PG_RESOURCE_LIMIT", "nodes"));
        }
        Ok(())
    }
    fn edge(&mut self, from: &str, to: String, kind: &'static str) -> Result<()> {
        if !self.nodes.contains_key(from) || !self.nodes.contains_key(&to) {
            return Err(error("PG_UNKNOWN_REFERENCE", format!("{from} -> {to}")));
        }
        self.edges.insert(Edge {
            from: from.into(),
            to,
            kind,
        });
        if self.edges.len() > MAX_EDGES {
            return Err(error("PG_RESOURCE_LIMIT", "edges"));
        }
        Ok(())
    }
    fn reference(
        &mut self,
        from: &str,
        section: &str,
        value: &Value,
        kind: &'static str,
    ) -> Result<()> {
        let id = value
            .as_str()
            .ok_or_else(|| error("PG_UNKNOWN_REFERENCE", from))?;
        self.edge(from, declaration(section, id), kind)
    }
    fn read(&mut self, from: &str, field: &str) -> Result<()> {
        self.edge(from, state(field), "read")
    }
    fn walk(&mut self, from: &str, value: &Value) -> Result<()> {
        match value {
            Value::Object(object) => {
                if object.get("kind").and_then(Value::as_str) == Some("const") {
                    // Payloads can resemble source nodes; they remain literal data.
                    return self.reference(from, "types", &value["type"], "type");
                }
                if object.get("kind").and_then(Value::as_str) == Some("bool_to_u64") {
                    self.reference(from, "types", &value["type"], "type")?;
                }
                if object.get("kind").and_then(Value::as_str) == Some("ref") {
                    if let Some(path) = value["path"].as_str() {
                        if let Some(field) = path
                            .strip_prefix("state.")
                            .or_else(|| path.strip_prefix("before."))
                        {
                            self.read(from, field)?;
                        }
                    }
                }
                for child in object.values() {
                    self.walk(from, child)?;
                }
            }
            Value::Array(values) => {
                for child in values {
                    self.walk(from, child)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn declaration(&mut self, section: &str, item: &Value, terminal: &str) -> Result<()> {
        let name = item[if section == "diagnostics" {
            "code"
        } else {
            "id"
        }]
        .as_str()
        .expect("verified identity");
        let id = declaration(section, name);
        match section {
            "types" => {
                for t in item["fields"]
                    .as_object()
                    .into_iter()
                    .flat_map(|m| m.values())
                {
                    self.reference(&id, "types", t, "type")?;
                }
                if item["item_type"].is_string() {
                    self.reference(&id, "types", &item["item_type"], "type")?;
                }
            }
            "commands" => {
                self.reference(&id, "types", &item["input"], "type")?;
                self.reference(&id, "transactions", &item["transaction"], "reference")?;
            }
            "transactions" => {
                self.reference(&id, "types", &item["input"], "type")?;
                self.read(&id, terminal)?;
                for p in ["roles", "limits", "state-layout"] {
                    self.edge(&id, policy(p), "policy")?;
                }
                for (field, section) in [("command", "commands"), ("deadline", "deadlines")] {
                    if item["trigger"][field].is_string() {
                        self.reference(&id, section, &item["trigger"][field], "trigger")?;
                    }
                }
                for step in item["steps"].as_array().expect("verified steps") {
                    if let Some(target) = step["target"].as_str() {
                        let field = target
                            .strip_prefix("state.")
                            .ok_or_else(|| error("PG_UNKNOWN_REFERENCE", target))?;
                        self.edge(&id, state(field), "write")?;
                        self.edge(&state(field), id.clone(), "interference")?;
                        if matches!(
                            step["kind"].as_str(),
                            Some("increment_checked" | "append_bounded")
                        ) {
                            self.read(&id, field)?;
                        }
                    }
                    if let Some(code) = step["code"].as_str() {
                        let target = declaration("diagnostics", code);
                        if self.nodes.contains_key(&target) {
                            self.edge(&id, target, "reference")?;
                        }
                    }
                    for (field, section, kind) in [
                        ("event_type", "events", "emit"),
                        ("deadline_id", "deadlines", "deadline"),
                    ] {
                        if let Some(name) = step[field].as_str() {
                            let target = declaration(section, name);
                            self.edge(&id, target.clone(), kind)?;
                            self.edge(&target, id.clone(), "interference")?;
                        }
                    }
                }
                self.walk(&id, item)?;
            }
            "events" => {
                self.reference(&id, "types", &item["payload"], "type")?;
                self.edge(&id, policy("privacy"), "policy")?;
            }
            "deadlines" => {
                self.reference(&id, "types", &item["payload"], "type")?;
                self.reference(&id, "transactions", &item["event_type"], "deadline")?;
            }
            "diagnostics" => self.reference(&id, "types", &item["details_type"], "type")?,
            "projections" => {
                self.edge(&id, policy("privacy"), "policy")?;
                self.edge(&id, policy("state-layout"), "policy")?;
                self.walk(&id, item)?;
            }
            _ => return Err(error("PG_UNKNOWN_REFERENCE", section)),
        }
        Ok(())
    }
}

pub(super) fn build(bundle: &ModuleBundle) -> Result<ProjectGraph> {
    let source = bundle.audit();
    let modules = source["modules"].as_object().expect("verified modules");
    let program = &source["program"];
    let mut b = Builder {
        nodes: BTreeMap::new(),
        edges: BTreeSet::new(),
    };
    let mut owners = BTreeMap::new();
    for (owner, module) in modules {
        for header in ["domain", "roles", "privacy", "limits", "state"] {
            if module["body"].get(header).is_some() {
                owners.insert(header, owner.as_str());
            }
        }
        for section in SECTIONS {
            for item in module["body"][section].as_array().into_iter().flatten() {
                let name = item[if section == "diagnostics" {
                    "code"
                } else {
                    "id"
                }]
                .as_str()
                .expect("verified identity");
                b.node(declaration(section, name), "declaration", owner, name)?;
            }
        }
    }
    for (name, header) in [
        ("program", "domain"),
        ("roles", "roles"),
        ("privacy", "privacy"),
        ("limits", "limits"),
        ("state-layout", "state"),
    ] {
        b.node(policy(name), "policy", owners[header], name)?;
    }
    for (field, t) in program["state"]["fields"]
        .as_object()
        .expect("verified state")
    {
        b.node(state(field), "state", owners["state"], field)?;
        b.reference(&state(field), "types", t, "type")?;
        b.edge(&state(field), policy("state-layout"), "policy")?;
    }
    b.reference(
        &policy("state-layout"),
        "types",
        &program["state"]["type"],
        "type",
    )?;
    let terminal = program["roles"]["terminal_path"]
        .as_str()
        .expect("verified terminal")
        .strip_prefix("state.")
        .expect("verified terminal path");
    b.edge(&policy("roles"), state(terminal), "policy")?;
    for (key, t) in program["roles"].as_object().expect("verified roles") {
        if key != "terminal_path" {
            b.reference(&policy("roles"), "types", t, "type")?;
        }
    }
    for module in modules.values() {
        for section in SECTIONS {
            for item in module["body"][section].as_array().into_iter().flatten() {
                b.declaration(section, item, terminal)?;
            }
        }
    }
    for id in b.nodes.keys().cloned().collect::<Vec<_>>() {
        if id != policy("program") {
            b.edge(&id, policy("program"), "policy")?;
        }
    }
    let version = program["language_version"]
        .as_u64()
        .expect("verified version") as u32;
    let profile = crate::language::language_profile(version).expect("verified language profile");
    let mut value = json!({"domain":"clickstack.project-graph","schema_version":1,
        "analyzer_version":ANALYZER_VERSION,"source_root":bundle.source_root(),
        "language_version":version,"language_schema_sha256":profile.language_schema_sha256,
        "semantics_sha256":profile.semantics_sha256,"nodes":b.nodes.values().collect::<Vec<_>>(),
        "edges":b.edges.iter().collect::<Vec<_>>(),"impact_semantics":SEMANTICS});
    value["graph_id"] = json!(crate::hex_sha256(&canonical(&value)));
    let mut incoming = BTreeMap::<String, BTreeSet<String>>::new();
    for edge in &b.edges {
        incoming
            .entry(edge.to.clone())
            .or_default()
            .insert(edge.from.clone());
    }
    Ok(ProjectGraph {
        value,
        nodes: b.nodes,
        edges: b.edges,
        incoming,
    })
}
