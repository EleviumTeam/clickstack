"""Source/identity and authorization/transaction model; not PostgreSQL proof."""
import copy
import hashlib
import json
from pathlib import Path
from jsonschema import Draft202012Validator
from referencing import Registry,Resource
root=Path(__file__).resolve().parents[2]/'docs/v2'
canonical=lambda v:json.dumps(v,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()
h=lambda v:hashlib.sha256(canonical(v)).hexdigest()
registry=Registry()
for name in ['knowledge-contract','project-source']:
    s=json.loads((root/(name+'.schema.json')).read_bytes());registry=registry.with_resource('https://clickstack.dev/contracts/'+name+'.schema.json',Resource.from_contents(s))
schema=json.loads((root/'team-memory.schema.json').read_bytes());Draft202012Validator.check_schema(schema);validator=Draft202012Validator(schema,registry=registry)
good=json.loads((root/'team-memory.fixture.json').read_bytes());identity=json.loads((root/'team-memory.identities.json').read_bytes());cases=json.loads((root/'team-memory.cases.json').read_bytes())
def reference(v):
    validator.validate(v);req,summary=v['request'],v['summary'];s=req['source']
    assert len(canonical(req))<=5242880 and len(canonical(s))<=4194304
    assert req['project_id']==summary['project_id']==s['manifest']['project_id']==s['knowledge']['project_id']
    assert summary['project_root']==h(s) and summary['knowledge_revision']==h(s['knowledge'])==s['manifest']['knowledge']['sha256']
    normalized=copy.deepcopy(s['manifest']);del normalized['project_id'],normalized['knowledge'];normalized['schema_version']=1
    assert summary['module_source_root']==h(dict(domain='clickstack.module-root',schema_version=1,manifest_sha256=hashlib.sha256(canonical(normalized)+b'\n').hexdigest(),modules=normalized['modules']))
    assert summary['module_root']==json.loads((root/'project-preparation.fixture.json').read_bytes())['context']['module_context']['base_root']
    for p in s['manifest']['modules']:assert p['sha256']==hashlib.sha256(canonical(s['modules'][p['name']])+b'\n').hexdigest()
    return True
reference(good);assert h(good['request'])==identity['request_sha256'] and h(good['summary'])==identity['summary_sha256']
records=[]
for family,kind in [('rules','rule'),('decisions','decision')]:
    for r in good['request']['source']['knowledge'][family]:records.append(dict(kind=kind,id=r['id'],status=r['status'],content_sha256=h(r)))
assert sorted(records,key=lambda r:(r['kind'],r['id']))==identity['records']
# PostgreSQL JSONB is a metadata view, not a parser for all admitted source.
compat=json.loads((root/'team-memory.compatibility.json').read_bytes())
reference(compat['wire'])
record=compat['wire']['request']['source']['knowledge']['decisions'][0]
assert '\x00' in record['reason']
assert '\x00' not in compat['canonical_record_text'] and '\\u0000' in compat['canonical_record_text']
assert compat['canonical_record_text'].encode()==canonical(record)
assert compat['record_sha256']==h(record)
assert compat['jsonb_metadata']==compat['wire']['summary']
for value in compat['jsonb_metadata'].values():
    if isinstance(value,str):assert value.isascii() and '\x00' not in value
assert bytes.fromhex(hashlib.sha256(canonical(compat['wire']['request']['source'])).hexdigest()).hex()==compat['wire']['summary']['project_root']
negatives=[(['request','domain'],'clickstack.project-admission'),(['request','schema_version'],2),(['request','project_id'],'other'),(['request','source','manifest','project_id'],'other'),(['request','source','knowledge','project_id'],'other'),(['summary','domain'],'clickstack.project-verification'),(['summary','authority'],'VERIFIED_CHANGE'),(['summary','release_authorized'],True),(['summary','project_root'],'a'*64),(['summary','knowledge_revision'],'a'*64),(['summary','module_source_root'],'a'*64),(['summary','module_root'],'a'*64),(['request','source','knowledge','decisions',0,'reason'],'poisoned')]
for keys,value in negatives:
    v=copy.deepcopy(good);p=v
    for k in keys[:-1]:p=p[k]
    p[keys[-1]]=value
    try:reference(v)
    except Exception:continue
    raise AssertionError(keys)
for case in cases['authorization']:
    membership=next((m for m in cases['memberships'] if m['principal']==case['principal'] and m['project_id']==case['project_id']),None)
    allowed=bool(membership and (case['action']=='read' or case['action']=='insert' and membership['can_write']))
    assert allowed==case['allowed'],case
for case in cases['transactions']:
    if case['existing']=='conflicting' or case['records']=='conflicting':outcome='CONFLICT'
    elif case['effect']=='commit_ack_lost':outcome='OUTCOME_UNKNOWN'
    elif case['effect']!='committed':outcome='FAILED'
    elif case['existing']=='exact' and case['records']=='complete':outcome='ALREADY_STORED'
    else:outcome='STORED'
    assert outcome==case['expected'],case
print(json.dumps(dict(status='PASS',positive=2,negative=len(negatives),authorization_rows=len(cases['authorization']),transaction_rows=len(cases['transactions']),proof='MODEL_NOT_DATABASE')))
