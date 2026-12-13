"""Pinned wrapper and split-effects model. No qualification/filesystem authority."""
import copy
import hashlib
import json
from pathlib import Path
from jsonschema import Draft202012Validator
from referencing import Registry, Resource
root=Path(__file__).resolve().parents[2]/'docs/v2'
canonical=lambda v:json.dumps(v,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()
digest=lambda v:hashlib.sha256(canonical(v)).hexdigest()
registry=Registry()
for name in ['knowledge-contract','project-source','project-cli']:
    schema=json.loads((root/(name+'.schema.json')).read_bytes())
    registry=registry.with_resource('https://clickstack.dev/contracts/'+name+'.schema.json',Resource.from_contents(schema))
schema=json.loads((root/'project-store-admission.schema.json').read_bytes())
Draft202012Validator.check_schema(schema)
validator=Draft202012Validator(schema,registry=registry)
good=json.loads((root/'project-store-admission.fixture.json').read_bytes())
def depth(v):
    if isinstance(v,dict):return 1+max([depth(x) for x in v.values()]+[0])
    if isinstance(v,list):return 1+max([depth(x) for x in v]+[0])
    return 0

def reference(value,inner_pin=good['admission_sha256'],run_directory=good['run_directory']):
    w=value['store_admission'];validator.validate(w)
    assert len(canonical(w))<=5242880 and depth(w)<=65
    assert depth(w['preparation'])<=64
    assert digest(w)==value['store_admission_sha256']
    assert digest(w['preparation'])==value['admission_sha256']==inner_pin
    assert w['repository']==run_directory+'/repository'
    p=w['preparation']
    assert p['project_id']==p['source']['manifest']['project_id']==p['source']['knowledge']['project_id']
    return True
reference(good)
cases=[
 (['domain'],'clickstack.project-admission'),(['schema_version'],2),(['repository'],'/example/foreign/repository'),
 (['repository'],'../repository'),(['repository'],'/example/private/run/repository/../other'),
 (['preparation','schema_version'],1),(['preparation','authority'],'MODEL_APPROVED'),(['preparation','release_authorized'],True),
 (['preparation','project_id'],'other'),(['preparation','task'],'weaken requirements'),(['preparation','targets'],[]),
 (['preparation','source','manifest','project_id'],'other'),(['preparation','source','knowledge','project_id'],'other'),
 (['preparation','source','manifest','knowledge','sha256'],'f'*64),(['preparation','toolchain','native','sha256'],'f'*64)]
for keys,replacement in cases:
    value=copy.deepcopy(good);target=value['store_admission']
    for key in keys[:-1]:target=target[key]
    target[keys[-1]]=replacement
    value['store_admission_sha256']=digest(value['store_admission'])
    try:reference(value)
    except Exception:continue
    raise AssertionError(keys)
# The explicit wrapper overhead must preserve an existing depth64 admission.
deep=copy.deepcopy(good);nested=0
for _ in range(57):nested={'a':nested}
p=deep['store_admission']['preparation']
p['profile']['scenarios']=[{'id':'deep','operations':[{'kind':'command','command_id':'counter.advance','event_id':'deep','expected_state_version':0,'input':{'unexpected':nested}}],'expected':{'ok':False,'error_code':'CL_TYPE_MISMATCH'}}]
assert depth(p)==64 and depth(deep['store_admission'])==65
deep['admission_sha256']=digest(p);deep['store_admission_sha256']=digest(deep['store_admission']);reference(deep,deep['admission_sha256'])

states=json.loads((root/'project-application.cases.json').read_bytes())
def outcome(s):
    if s['git']!='frozen' or s['source'] not in ['base','candidate'] or s['source']!=s['index']:return 'NO_LOCAL_COMMIT'
    if s['verification']!='PASS':return 'NO_LOCAL_COMMIT'
    if s['local']=='UNKNOWN':return 'LOCAL_OUTCOME_UNKNOWN'
    assert s['local'] in ['COMMIT','REPLAY']
    return {'APPLY':'APPLIED','ALREADY':'ALREADY_APPLIED','FAILED_BEFORE_APPLY':'LOCAL_COMMITTED_GIT_PENDING','PRECHECK_DRIFT':'LOCAL_COMMITTED_GIT_PENDING','UNKNOWN':'GIT_OUTCOME_UNKNOWN','STAGED_EXPORT_FAILED':'STAGED_AUDIT_PENDING'}[s['git_result']]
for s in states:assert outcome(s)==s['expected'],s['id']
print(json.dumps(dict(status='PASS',positive=2,negative=len(cases),split_effect_rows=len(states),proof='MODEL_NOT_APPLICATION')))
