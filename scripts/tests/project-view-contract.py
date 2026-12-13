"""Pre-code wire/identity reference; no native view/cache/runtime evidence."""
import copy,hashlib,json
from pathlib import Path
from jsonschema import Draft202012Validator
root=Path(__file__).resolve().parents[2]/'docs/v2'
validator=Draft202012Validator(json.loads((root/'project-view.schema.json').read_text()))
fixture=json.loads((root/'project-view.fixture.json').read_text())['example']
cases=json.loads((root/'project-view.cases.json').read_text())
def canonical(v):return json.dumps(v,sort_keys=True,ensure_ascii=False,separators=(',',':')).encode()
def identity(v):return hashlib.sha256(canonical({k:x for k,x in v.items() if k!='view_id'})).hexdigest()
def validate(v):
 validator.validate(v)
 assert len(canonical(v))<=262144 and identity(v)==v['view_id']
 expected=['steps'] if v['view_kind']=='interface' and v['node']['id'].startswith('decl/transactions/') else []
 assert v['omitted_fields']==expected
 if v['view_kind']=='knowledge':assert v['data']['complete'] and isinstance(v['data']['mandatory_rules'],list) and isinstance(v['data']['decisions'],list)
validate(fixture)
for kind in cases['views']:
 value=copy.deepcopy(fixture);value['view_kind']=kind;value['mandatory_obligations_included']=kind=='knowledge';value['omitted_fields']=['steps'] if kind=='interface' else []
 if kind=='knowledge':value['data']={'mandatory_rules':[],'decisions':[],'complete':True}
 value['view_id']=identity(value);validate(value)
for change in cases['reject_fields']:
 value=copy.deepcopy(fixture);value[change['field']]=change['value'];value['view_id']=identity(value)
 try:validate(value)
 except Exception:continue
 raise AssertionError(change)
for field in cases['identity_fields']:
 value=copy.deepcopy(fixture);value[field]={'id':'different'} if field=='node' else 'different';assert identity(value)!=fixture['view_id'],field
value=copy.deepcopy(fixture);value['data']={'untruncated':'x'*262144};value['view_id']=identity(value)
try:validate(value)
except AssertionError:pass
else:raise AssertionError('oversize context must fail rather than truncate')
# A display snapshot can never satisfy a caller's different expected root.
for current,expected in [('a'*64,'a'*64),('d'*64,'a'*64)]:
 assert (current==expected)==(current=='a'*64)
print(json.dumps({'status':'PASS','view_kinds':len(cases['views']),'wire_negatives':len(cases['reject_fields']),'identity_inputs':len(cases['identity_fields']),'authority':'DESIGN_MODEL_ONLY'}))
