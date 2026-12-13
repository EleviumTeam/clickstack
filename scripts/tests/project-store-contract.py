"""Project wire/identity and twelve-row CAS model, not storage acceptance."""
import copy
import hashlib
import json
from pathlib import Path
from jsonschema import Draft202012Validator

root=Path(__file__).resolve().parents[2] / 'docs/v2'
canonical=lambda v:json.dumps(v,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()
digest=lambda v:hashlib.sha256(canonical(v)).hexdigest()
schema=json.loads((root/'project-store.schema.json').read_bytes())
Draft202012Validator.check_schema(schema)
validator=Draft202012Validator(schema)
good=json.loads((root/'project-store.fixture.json').read_bytes())
identities=json.loads((root/'project-store.identities.json').read_bytes())

def reference(value, project_id='counter'):
    validator.validate(value)
    for family in ['initial_root','committed_root']:
        state=value[family]
        assert state['project_id']==project_id
        assert len(canonical(state))+1<=16384
        # A v1 parser is closed over domain/root/schema1 and cannot mutate this namespace.
        assert set(state)!={'domain','root','schema_version'} and state['schema_version']!=1
    for family in ['initial_receipt','verified_receipt']:
        body=value[family]
        initial=family=='initial_receipt'
        evidence=body['verification']
        assert len(canonical(body))<=294912
        assert len(canonical(evidence))<=262144
        assert evidence['authority']=='TEST_ONLY_ADMITTED_ROOT' and evidence['release_authorized'] is False
        assert body['candidate_root']['kind']=='HASH'
        candidate=body['candidate_root']['value']
        assert body['candidate_root']!=body['expected_root']
        expected_checks=['project.source','project.knowledge','project.evidence']+([] if initial else ['project.scenarios','project.rules'])+['object.persisted']
        assert body['checks']==[dict(id=x,result='PASS') for x in expected_checks]
        assert body['proof_level']==('INITIAL_PROJECT_ADMISSIBLE' if initial else 'PROJECT_VERIFIED_CANDIDATE_COMMIT')
        if initial:
            assert body['expected_root']=={'kind':'ABSENT'}
            assert evidence['domain']=='clickstack.project-initial-admission' and evidence['schema_version']==2
            assert evidence['project_id']==project_id
        else:
            assert body['expected_root']=={'kind':'HASH','value':evidence['base_project_root']}
            assert evidence['domain']=='clickstack.project-verification' and evidence['schema_version']==1
            assert evidence['status']=='PASS'
        assert candidate==evidence['candidate_project_root']
        intent=dict(domain='clickstack.project-mutation.intent',schema_version=2,expected_root=body['expected_root'],candidate_root=body['candidate_root'],verification_sha256=digest(evidence))
        assert body['mutation_id']==digest(intent)
    return {f:dict(mutation_id=value[f]['mutation_id'],receipt_id=digest(value[f])) for f in identities}

assert reference(good)==identities
cases=[
    (['initial_root','domain'],'clickstack.root-ref'),
    (['initial_root','schema_version'],1),
    (['initial_root','project_id'],'other'),
    (['committed_root','root','value'],'main'),
    (['verified_receipt','domain'],'clickstack.module-mutation.receipt'),
    (['verified_receipt','schema_version'],1),
    (['verified_receipt','checker_version'],'clickmodule-authoring-v1'),
    (['verified_receipt','proof_level'],'MODULE_VERIFIED_CANDIDATE_COMMIT'),
    (['verified_receipt','mutation_id'],'f'*64),
    (['verified_receipt','expected_root'],{'kind':'ABSENT'}),
    (['verified_receipt','candidate_root'],good['verified_receipt']['expected_root']),
    (['verified_receipt','verification','status'],'UNKNOWN'),
    (['verified_receipt','verification','release_authorized'],True),
    (['verified_receipt','checks',0,'id'],'module.bundle'),
    (['initial_receipt','verification','project_id'],'other'),
    (['initial_receipt','expected_root'],good['verified_receipt']['expected_root']),
]
for keys,replacement in cases:
    value=copy.deepcopy(good);target=value
    for key in keys[:-1]:target=target[key]
    target[keys[-1]]=replacement
    try:reference(value)
    except Exception:continue
    raise AssertionError(keys)

expected={
 ('expected','missing'):'COMMIT',('expected','exact'):'COMMIT',('expected','conflicting'):'RECEIPT_CONFLICT',('expected','corrupt'):'RECEIPT_CORRUPT',
 ('candidate','missing'):'ROOT_RECEIPT_MISMATCH',('candidate','exact'):'REPLAY',('candidate','conflicting'):'RECEIPT_CONFLICT',('candidate','corrupt'):'RECEIPT_CORRUPT',
 ('other','missing'):'STALE_ROOT',('other','exact'):'STALE_ROOT',('other','conflicting'):'RECEIPT_CONFLICT',('other','corrupt'):'RECEIPT_CORRUPT'}
def reconcile(current,receipt):
    if receipt in ['conflicting','corrupt']:return 'RECEIPT_CONFLICT' if receipt=='conflicting' else 'RECEIPT_CORRUPT'
    if current=='expected':return 'COMMIT'
    if current=='candidate':return 'REPLAY' if receipt=='exact' else 'ROOT_RECEIPT_MISMATCH'
    return 'STALE_ROOT'
for inputs,outcome in expected.items():assert reconcile(*inputs)==outcome
print(json.dumps(dict(status='PASS',positive=1,negative=len(cases),reconciliation_rows=len(expected),proof='MODEL_NOT_STORAGE')))
