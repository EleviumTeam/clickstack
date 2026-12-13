"""Finite split-effect and identity model; not actual Native/SQL proof."""
import json,hashlib
from pathlib import Path
root=Path(__file__).resolve().parents[2]
cases=json.loads((root/'docs/v2/audit-ingestion.cases.json').read_text())['cases']
def run(events):
 state='START';local=False;db=False;replay=False
 for event in events:
  if event=='preflight_deny' and state=='START':return 'NOT_COMMITTED',local,db
  if event=='preflight' and state=='START':state='AUTHORIZED';continue
  if event=='native_reject' and state=='AUTHORIZED':return 'NOT_COMMITTED',local,db
  if event=='native_unknown' and state=='AUTHORIZED':return 'LOCAL_OUTCOME_UNKNOWN',None,db
  if event=='native_ack' and state=='AUTHORIZED':local=True;state='LOCAL';continue
  if event=='db_failure' and state in ('LOCAL','TX','SOURCES','AUDIT'):return 'LOCAL_VERIFIED_MEMORY_PENDING',local,db
  if event=='begin' and state=='LOCAL':state='TX';continue
  if event=='sources' and state=='TX':state='SOURCES';continue
  if event=='conflict' and state=='SOURCES':return 'LOCAL_VERIFIED_MEMORY_PENDING',local,db
  if event=='audit' and state=='SOURCES':state='AUDIT';continue
  if event=='identical' and state=='TX':state='AUDIT';replay=True;continue
  if event in ('commit_ack','commit_unknown') and state=='AUDIT':
   db=True;return ('LOCAL_VERIFIED_MEMORY_UNKNOWN' if event=='commit_unknown' else 'ALREADY_RECORDED' if replay else 'RECORDED'),local,db
  return 'INVALID_TRACE',local,db
 return 'INVALID_TRACE',local,db
for c in cases:
 result,local,db=run(c['events']);assert result==c['result'],c['name']
 if db:assert local is True
 if result=='LOCAL_VERIFIED_MEMORY_PENDING':assert local is True and db is False
 if result=='LOCAL_OUTCOME_UNKNOWN':assert local is None and db is False
 if result=='NOT_COMMITTED':assert local is False and db is False
# Identity excludes retry/transport/local-Git bookkeeping. It includes every
# actual immutable native operation/receipt field and the actual verification.
immutable={'project_id':'counter','mutation_id':'a'*64,'receipt_id':'b'*64,'base_project_root':'c'*64,'candidate_project_root':'d'*64,'knowledge_revision':'e'*64,'preparation_id':'f'*64,'verification':{'status':'PASS','proof':'FINITE_ONLY'}}
def payload(native):
 return json.dumps({key:native[key] for key in immutable},sort_keys=True,separators=(',',':')).encode()
first={**immutable,'replayed':False,'git_state':'STAGED','run_path':'/first'}
retry={**immutable,'replayed':True,'git_state':'COMMITTED','run_path':'/second'}
assert payload(first)==payload(retry)
original=hashlib.sha256(payload(first)).digest()
for key in immutable:
 changed=dict(retry);changed[key]='different';assert hashlib.sha256(payload(changed)).digest()!=original,key
print(json.dumps({'status':'PASS','protocol_cases':len(cases),'immutable_fields':len(immutable),'authority':'DESIGN_MODEL_ONLY'}))
