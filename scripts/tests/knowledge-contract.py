"""Engineering schema fixtures; runtime tests do not require jsonschema."""
import copy
import json
from pathlib import Path
from jsonschema import Draft202012Validator

root = Path(__file__).resolve().parents[2] / "docs/v2"
schema = json.loads((root / "knowledge-contract.schema.json").read_text())
good = json.loads((root / "knowledge-contract.fixture.json").read_text())
Draft202012Validator.check_schema(schema)
validator = Draft202012Validator(schema)
validator.validate(good)

def put(value, keys, replacement):
    target = value
    for key in keys[:-1]:
        target = target[key]
    target[keys[-1]] = replacement

cases = [
    (["schema_version"], 2),
    (["project_id"], "../other-project"),
    (["parent"], "main"),
    (["decisions", 0, "reason"], ""),
    (["rules", 0, "status"], "implicitly-approved"),
    (["rules", 0, "kind"], "all_behavior_proven"),
    (["rules", 0, "decision_ids"], []),
    (["rules", 0, "scope", "nodes"], []),
    (["rules", 0, "predicate", "right", "value"], 9007199254740992),
    (["rules", 0, "predicate", "left", "kind"], "before"),
    (["rules", 0, "predicate"], {"kind": "all", "values": []}),
]
for keys, replacement in cases:
    changed = copy.deepcopy(good)
    put(changed, keys, replacement)
    assert list(validator.iter_errors(changed)), keys
for missing in ["source_task", "replaces", "predicate"]:
    changed = copy.deepcopy(good)
    del changed["rules"][0][missing]
    assert list(validator.iter_errors(changed)), missing
changed = copy.deepcopy(good)
changed["rules"][0]["owner_approved_by_model"] = True
assert list(validator.iter_errors(changed))
print(json.dumps({"status": "PASS", "positive": 1, "negative": len(cases) + 4}))
