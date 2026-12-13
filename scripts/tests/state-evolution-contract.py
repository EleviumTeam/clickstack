"""Independent pre-code fixture/reference. Not Native migration execution proof."""
import copy,hashlib,json
from pathlib import Path
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[2]
def canonical(v):return json.dumps(v,ensure_ascii=False,sort_keys=True,separators=(',',':')).encode()
def digest(v):return hashlib.sha256(canonical(v)).hexdigest()
def repin(v):
 for row in v['manifest']['modules']:row['sha256']=hashlib.sha256(canonical(v['modules'][row['name']])+b'\n').hexdigest()
 v['manifest']['knowledge']['sha256']=digest(v['knowledge'])
def program(v):
 p=copy.deepcopy(v['modules']['entry']['body']);p['state']=copy.deepcopy(v['modules']['state']['body']['state'])
 for section in ('types','commands','transactions','deadlines','events','diagnostics','projections'):
  key='code' if section=='diagnostics' else 'id';items={x[key]:x for m in v['modules'].values() for x in m['body'].get(section,[])}
  p[section]=[copy.deepcopy(items[x]) for x in v['manifest']['link_order'][section]]
 return p
def descriptor(v):
 p=program(v);types={t['id']:t for t in p['types']};pending=[p['state']['type'],*p['state']['fields'].values()];seen=set()
 while pending:
  name=pending.pop()
  if name in seen:continue
  seen.add(name);t=types[name];pending.extend(t.get('fields',{}).values())
  if 'item_type' in t:pending.append(t['item_type'])
 return dict(domain='clickstack.logical-state-schema',schema_version=1,project_id=v['manifest']['project_id'],state_type=p['state']['type'],fields=p['state']['fields'],types=[types[x] for x in sorted(seen)])
def interfaces(v):
 p=program(v);nodes={}
 def add(node_id,kind,owner,name,data):
  node=dict(id=node_id,kind=kind,owner=owner,name=name);nodes[node_id]={'node':node,'sha256':digest(dict(node=node,data=data))}
 for owner,m in v['modules'].items():
  for section in ('types','commands','transactions','deadlines','events','diagnostics','projections'):
   for item in m['body'].get(section,[]):
    name=item['code' if section=='diagnostics' else 'id'];data=copy.deepcopy(item)
    if section=='transactions':data.pop('steps')
    add('decl/'+section+'/'+name.replace('~','~0').replace('/','~1'),'declaration',owner,name,data)
 for name,type_id in p['state']['fields'].items():add('state/'+name,'state','state',name,dict(type=type_id,initial=p['state']['initial'][name],privacy=p['privacy']['fields'].get('state.'+name,p['privacy']['default'])))
 for name,owner,data in [('program','entry',{k:p[k] for k in ('domain','schema_version','language_version')}),('state-layout','state',p['state']),('roles','entry',p['roles']),('privacy','entry',p['privacy']),('limits','entry',p['limits'])]:add('policy/'+name,'policy',owner,name,data)
 return nodes
def delta(a,b):
 before,after=interfaces(a),interfaces(b);rows=[]
 for key in sorted(before.keys()|after.keys()):
  old,new=before.get(key),after.get(key)
  if old==new:continue
  rows.append(dict(node_id=key,change='ADDED' if old is None else 'REMOVED' if new is None else 'CHANGED',before_node=None if old is None else old['node'],after_node=None if new is None else new['node'],before_sha256=None if old is None else old['sha256'],after_sha256=None if new is None else new['sha256']))
 return rows
def private_field(base,field='paused',type_id='Bool',default=False):
 v=copy.deepcopy(base);p=program(v);assert field not in p['state']['fields']
 v['modules']['state']['body']['state']['fields'][field]=type_id;v['modules']['state']['body']['state']['initial'][field]=default
 state_type=next(t for t in v['modules']['types']['body']['types'] if t['id']==p['state']['type']);state_type['fields'][field]=type_id
 v['modules']['entry']['body']['privacy']['fields']['state.'+field]='PRIVATE';repin(v);return v
def snapshot(source,state):
 v=dict(domain='clickstack.logical-state-snapshot',schema_version=1,project_id=source['manifest']['project_id'],project_root=digest(source),state_schema_sha256=digest(descriptor(source)),state=state);v['snapshot_id']=digest(v);return v
def plan(a,b,operation):return dict(domain='clickstack.logical-state-evolution-plan',schema_version=1,project_id=a['manifest']['project_id'],base_project_root=digest(a),candidate_project_root=digest(b),base_state_schema_sha256=digest(descriptor(a)),candidate_state_schema_sha256=digest(descriptor(b)),interface_delta_sha256=digest(delta(a,b)),operation=operation)
def generate():
 base=json.loads((ROOT/'docs/v2/project-source.fixture.json').read_text());same=copy.deepcopy(base);same['modules']['operation.000']['body']['transactions'][0]['steps'][1]['by']['value']=2;repin(same);added=private_field(base)
 state=copy.deepcopy(program(base)['state']['initial']);state['value']=1;old=snapshot(base,state)
 return dict(authority='DESIGN_REFERENCE_ONLY_NOT_NATIVE_MIGRATION',base=base,same_interface=same,add_field=added,old_snapshot=old,same_plan=plan(base,same,dict(kind='same_declared_interface')),add_plan=plan(base,added,dict(kind='add_private_scalar_field',field='paused',type='Bool',default=False,visibility='PRIVATE')),same_snapshot=snapshot(same,state),add_snapshot=snapshot(added,{**state,'paused':False}),add_interface_delta=delta(base,added))
def main():
 fixture=json.loads((ROOT/'docs/v2/state-evolution.fixture.json').read_text());assert fixture==generate()
 schemas={name:Draft202012Validator(json.loads((ROOT/f'docs/v2/{name}.schema.json').read_text())) for name in ('state-evolution-plan','logical-state-snapshot')}
 for key in ('same_plan','add_plan'):schemas['state-evolution-plan'].validate(fixture[key])
 for key in ('old_snapshot','same_snapshot','add_snapshot'):
  v=fixture[key];schemas['logical-state-snapshot'].validate(v);assert v['snapshot_id']==digest({k:x for k,x in v.items() if k!='snapshot_id'})
 for value in range(5):
  state={**fixture['old_snapshot']['state'],'value':value};migrated={**state,'paused':False};assert all(migrated[k]==v for k,v in state.items());assert migrated['value']<=4
 assert digest(descriptor(fixture['base']))==digest(descriptor(fixture['same_interface']))
 assert digest(descriptor(fixture['base']))!=digest(descriptor(fixture['add_field']))
 assert delta(fixture['base'],fixture['same_interface'])==[]
 assert [r['node_id'] for r in fixture['add_interface_delta']]==['decl/types/State','policy/privacy','policy/state-layout','state/paused']
 negatives=0
 for key,mutate in [('same_plan',lambda v:v.update(extra=True)),('add_plan',lambda v:v['operation'].update(visibility='PUBLIC')),('add_plan',lambda v:v['operation'].update(kind='arbitrary_script')),('add_plan',lambda v:v['operation'].update(field='state.value')),('add_plan',lambda v:v.update(candidate_project_root='floating'))]:
  v=copy.deepcopy(fixture[key]);mutate(v)
  try:schemas['state-evolution-plan'].validate(v)
  except Exception:negatives+=1;continue
  raise AssertionError('bad plan admitted')
 # Interrupted/corrupt wire is not a complete snapshot. A self-consistent hash
 # alone is intentionally not called native typed/rule/compatibility evidence.
 encoded=canonical(fixture['add_snapshot'])
 for cut in (1,len(encoded)//2,len(encoded)-1):
  try:json.loads(encoded[:cut])
  except Exception:negatives+=1;continue
  raise AssertionError('partial snapshot admitted')
 print(json.dumps(dict(status='PASS',plans=2,snapshots=3,preserved_state_fixtures=5,changed_nodes=4,wire_negatives=negatives,authority='DESIGN_MODEL_ONLY')))
if __name__=='__main__':main()
