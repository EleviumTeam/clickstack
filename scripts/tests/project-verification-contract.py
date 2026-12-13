"""Synthetic audit consistency reference; never reconstitutes trusted PASS."""
import copy
import hashlib
import json
from pathlib import Path
from jsonschema import Draft202012Validator
from referencing import Registry, Resource

root=Path(__file__).resolve().parents[2] / 'docs/v2'
canonical=lambda v:json.dumps(v,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()
digest=lambda v:hashlib.sha256(canonical(v)).hexdigest()
knowledge=json.loads((root/'knowledge-contract.schema.json').read_bytes())
registry=Registry().with_resource('https://clickstack.dev/contracts/knowledge-contract.schema.json',Resource.from_contents(knowledge))
schema=json.loads((root/'project-verification.schema.json').read_bytes())
Draft202012Validator.check_schema(schema)
validator=Draft202012Validator(schema,registry=registry)
good=json.loads((root/'project-verification.fixture.json').read_bytes())
prep=json.loads((root/'project-preparation.fixture.json').read_bytes())

def reference(value):
    validator.validate(value)
    selection,verification=value['selection'],value['verification']
    check=verification['rule_check']
    assert len(canonical(selection)) <= 262144 and len(canonical(verification)) <= 262144
    assert check['selection_sha256'] == digest(selection)
    for family,key in [('rules','rule_ids'),('decisions','decision_ids')]:
        ids=[r['id'] for r in selection[family]]
        assert ids == sorted(set(ids)) == check[key]
        assert all(r['status']=='accepted' for r in selection[family])
    assert all(set(r['decision_ids']) <= set(check['decision_ids']) for r in selection['rules'])
    assert verification['preparation_id'] == prep['proposal_template']['preparation_id']
    assert verification['base_project_root'] == prep['context']['project_root']
    assert verification['knowledge_revision'] == prep['context']['knowledge_revision']
    assert verification['candidate_project_root'] != verification['base_project_root']
    assert verification['module_verification']['status'] == 'PASS'
    assert verification['module_verification']['release_authorized'] is False
    if check['rule_ids']:
        assert check['proof_level'] == 'SCENARIO_TRANSITION_RULE_CHECKS'
        assert check['initial']['all_hold'] is True
        assert check['guarded_program_sha256'] is not None and check['execution'] is not None
        assert 'STATE_RULE_GUARDS' in check['execution']['checks']
        assert check['execution']['semantic_trace_schema'] == 'clickstack.module-prefix-semantics/1'
        assert check['execution']['semantic_trace_sha256'] == check['execution']['original_semantic_trace_sha256']
        assert type(check['execution']['successful_receipts_observed']) is int and check['execution']['successful_receipts_observed'] > 0
    else:
        assert check['proof_level'] == 'NO_SELECTED_RULES'
        assert check['initial'] is None and check['execution'] is None and check['guarded_program_sha256'] is None

reference(good)
empty=copy.deepcopy(good)
empty['selection']['rules']=[]
check=empty['verification']['rule_check']
check.update(rule_ids=[],selection_sha256=digest(empty['selection']),initial=None,execution=None,guarded_program_sha256=None,proof_level='NO_SELECTED_RULES')
reference(empty)
cases=[
    (['verification','schema_version'],2),
    (['verification','release_authorized'],True),
    (['verification','authority'],'MODEL_APPROVED'),
    (['verification','status'],'UNKNOWN'),
    (['verification','preparation_id'],'f'*64),
    (['verification','knowledge_revision'],'f'*64),
    (['verification','base_project_root'],'f'*64),
    (['verification','candidate_project_root'],good['verification']['base_project_root']),
    (['verification','module_verification','status'],'UNKNOWN'),
    (['verification','rule_check','compiler_version'],'unreviewed'),
    (['verification','rule_check','selection_sha256'],'f'*64),
    (['verification','rule_check','rule_ids'],[]),
    (['verification','rule_check','decision_ids'],[]),
    (['verification','rule_check','initial','all_hold'],False),
    (['verification','rule_check','initial'],None),
    (['verification','rule_check','execution'],None),
    (['verification','rule_check','guarded_program_sha256'],None),
    (['verification','rule_check','proof_level'],'UNIVERSAL_PROOF'),
    (['verification','rule_check','execution','semantic_trace_sha256'],'f'*64),
    (['verification','rule_check','execution','semantic_trace_schema'],'unreviewed'),
    (['verification','rule_check','execution','successful_receipts_observed'],0),
    (['selection','rules',0,'status'],'proposed'),
]
for keys,replacement in cases:
    value=copy.deepcopy(good);target=value
    for key in keys[:-1]:target=target[key]
    target[keys[-1]]=replacement
    try:reference(value)
    except Exception:continue
    raise AssertionError(keys)
value=copy.deepcopy(good);value['verification']['raw_state']={}
assert list(validator.iter_errors(value))
print(json.dumps(dict(status='PASS',positive=2,negative=len(cases)+1,proof='WIRE_MODEL_NOT_RUNTIME')))
