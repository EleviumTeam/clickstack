"""Executable reference model for the P02 snapshot/parent transition contract."""
import json
import hashlib
from pathlib import Path

HISTORY = {"accepted", "superseded", "revoked"}
TERMINAL = {"rejected", "superseded", "revoked"}

def revision(value):
    raw = json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    return hashlib.sha256(raw.encode()).hexdigest()

def records(value):
    result = {}
    for family in ["rules", "decisions"]:
        for row in value[family]:
            assert row["id"] not in result, "duplicate record"
            result[row["id"]] = (family, row)
    return result

def snapshot(value):
    rows = records(value)
    successors = {}
    for identity, (family, row) in rows.items():
        previous = row["replaces"]
        if value["parent"] is None:
            assert row["status"] in {"proposed", "accepted"} and previous is None, "root history"
        if previous is not None:
            assert previous != identity and previous in rows, "missing/self replacement"
            target_family, target = rows[previous]
            assert family == target_family and target["status"] in HISTORY, "replacement family/status"
            if row["status"] in HISTORY:
                assert target["status"] == "superseded", "atomic replacement"
                assert previous not in successors, "historical fork"
                successors[previous] = identity
    for identity, (_, row) in rows.items():
        if row["status"] == "superseded":
            assert identity in successors, "missing historical successor"
        seen = set()
        current = identity
        while current is not None:
            assert current not in seen, "replacement cycle"
            seen.add(current)
            current = rows[current][1]["replaces"]
    return rows

def successor(before, after):
    old, new = snapshot(before), snapshot(after)
    assert before["project_id"] == after["project_id"], "project mismatch"
    assert after["parent"] == revision(before), "parent mismatch"
    assert old.keys() <= new.keys(), "missing historical record"
    for identity, (family, row) in new.items():
        if identity not in old:
            assert row["status"] in {"proposed", "accepted"}, "new terminal record"
            continue
        old_family, previous = old[identity]
        assert family == old_family, "family changed"
        assert {k: v for k, v in row.items() if k != "status"} == {k: v for k, v in previous.items() if k != "status"}, "record rewritten"
        start, end = previous["status"], row["status"]
        allowed = {"proposed": {"proposed", "accepted", "rejected"}, "accepted": {"accepted", "superseded", "revoked"}}
        assert end in allowed.get(start, {start}), "invalid status transition"
    return True

if __name__ == "__main__":
    source = Path(__file__).resolve().parents[2] / "docs/v2/knowledge-lifecycle.cases.json"
    cases = json.loads(source.read_text())
    for case in cases:
        try:
            snapshot(case["after"])
            if case["before"] is not None:
                successor(case["before"], case["after"])
            actual = "ACCEPT"
        except AssertionError:
            actual = "REJECT"
        assert actual == case["expected"], case["id"]
    print(json.dumps({"status": "PASS", "cases": len(cases)}))
