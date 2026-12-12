use super::*;

#[derive(Clone)]
struct Record<'a> {
    family: &'static str,
    id: &'a str,
    status: Status,
    replaces: Option<&'a str>,
    body: Value,
}
fn records(doc: &Document) -> BTreeMap<&str, Record<'_>> {
    let mut out = BTreeMap::new();
    for row in &doc.rules {
        out.insert(
            row.id.as_str(),
            Record {
                family: "rule",
                id: &row.id,
                status: row.status,
                replaces: row.replaces.as_deref(),
                body: serde_json::to_value(row).unwrap(),
            },
        );
    }
    for row in &doc.decisions {
        out.insert(
            row.id.as_str(),
            Record {
                family: "decision",
                id: &row.id,
                status: row.status,
                replaces: row.replaces.as_deref(),
                body: serde_json::to_value(row).unwrap(),
            },
        );
    }
    out
}
pub(super) fn snapshot(doc: &Document) -> Result<()> {
    let rows = records(doc);
    let mut successors = BTreeMap::new();
    for row in rows.values() {
        if doc.parent.is_none() && (!row.status.active() || row.replaces.is_some()) {
            return Err(error("PK_ROOT_HISTORY", row.id));
        }
        if let Some(previous) = row.replaces {
            let target = rows
                .get(previous)
                .ok_or_else(|| error("PK_REPLACEMENT_INVALID", previous))?;
            if previous == row.id || target.family != row.family || !target.status.admitted() {
                return Err(error("PK_REPLACEMENT_INVALID", row.id));
            }
            if row.status.admitted() {
                if target.status != Status::Superseded {
                    return Err(error("PK_REPLACEMENT_NOT_ATOMIC", row.id));
                }
                if successors.insert(previous, row.id).is_some() {
                    return Err(error("PK_HISTORY_FORK", previous));
                }
            }
        }
    }
    for row in rows.values() {
        if row.status == Status::Superseded && !successors.contains_key(row.id) {
            return Err(error("PK_MISSING_SUCCESSOR", row.id));
        }
        let mut current = Some(row.id);
        let mut seen = BTreeSet::new();
        while let Some(id) = current {
            if !seen.insert(id) {
                return Err(error("PK_HISTORY_CYCLE", id));
            }
            current = rows[id].replaces;
        }
    }
    Ok(())
}
pub(super) fn successor(old: &Document, new: &Document) -> Result<()> {
    let before = records(old);
    let after = records(new);
    for id in before.keys() {
        if !after.contains_key(id) {
            return Err(error("PK_HISTORY_ERASED", *id));
        }
    }
    for (id, row) in &after {
        if let Some(previous) = before.get(id) {
            let mut original = previous.body.clone();
            original["status"] = serde_json::to_value(row.status).unwrap();
            if row.family != previous.family || original != row.body {
                return Err(error("PK_RECORD_REWRITTEN", *id));
            }
            let allowed = previous.status == row.status
                || matches!(
                    (previous.status, row.status),
                    (Status::Proposed, Status::Accepted | Status::Rejected)
                        | (Status::Accepted, Status::Superseded | Status::Revoked)
                );
            if !allowed {
                return Err(error("PK_STATUS_TRANSITION", *id));
            }
        } else if !row.status.active() {
            return Err(error("PK_NEW_TERMINAL_RECORD", *id));
        }
    }
    Ok(())
}
