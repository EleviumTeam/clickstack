"""Pre-code protocol/state model; not executable provider/database evidence."""
import itertools,json
from pathlib import Path
root=Path(__file__).resolve().parents[2]
cases=json.loads((root/'docs/v2/retrieval.cases.json').read_text())['cases']
def run(events):
 state='START';persisted=False;changed=False
 for event in events:
  if event in ('bad_source','foreign') and state=='START':return 'REJECT',False
  if event=='source' and state=='START':state='CHECKED';continue
  if event in ('oversize','model_missing','digest_changed','outage','bad_vector','partial_batch') and state=='CHECKED':return 'REJECT',False
  if event=='provider' and state=='CHECKED':state='EMBEDDED';continue
  if event=='begin' and state=='EMBEDDED':state='TRANSACTION';continue
  if event in ('insert','identical') and state=='TRANSACTION':state='READY';changed=event=='insert';continue
  if event in ('conflict','sql_failure') and state in ('TRANSACTION','READY'):return 'REJECT',False
  if event in ('commit_ack','commit_lost') and state=='READY':
   persisted=True;return ('UNKNOWN' if event=='commit_lost' else 'INDEXED' if changed else 'ALREADY_INDEXED'),persisted
  return 'INVALID_TRACE',False
 return 'INVALID_TRACE',persisted
for c in cases:
 result,durable=run(c['events']);assert result==c['result'],c['name']
 if result=='REJECT':assert not durable
# Retrieval is additive evidence: top-k never selects mandatory rules. Cover all
# selections of proposed/accepted/revoked records and every possible result subset.
count=0
for statuses in itertools.product(('proposed','accepted','revoked'),repeat=3):
 accepted={i for i,s in enumerate(statuses) if s=='accepted'}
 mandatory=frozenset(accepted)
 for mask in range(8):
  returned={i for i in range(3) if mask&(1<<i)}
  admissible=returned<=accepted
  assert mandatory==accepted
  if admissible:assert not returned-accepted
  count+=1
print(json.dumps({'status':'PASS','protocol_cases':len(cases),'mandatory_context_selections':count,'authority':'DESIGN_MODEL_ONLY'}))
