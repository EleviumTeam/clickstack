import {test} from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawnSync,execFileSync} from 'node:child_process';
import {root,canonical,sha,load,gitEnv} from '../scripts/common.mjs';
import {snapshotProject} from '../tools/project-authoring/source.mjs';
import {taskAnchor} from '../tools/project-authoring/task-anchor.mjs';

const projectHost=path.join(root,'target/release/clickstack-project-authoring');
const moduleHost=path.join(root,'target/release/clickstack-module-authoring');
function cli(args){
 if(args[0]==='prepare-v2'&&args.length===3)args=[...args,taskAnchor(snapshotProject(args[1]).source,load(path.join(args[1],args[2])))];
 const r=spawnSync(process.execPath,[path.join(root,'bin/clickstack.mjs'),...args],{env:gitEnv,encoding:'utf8',timeout:30000,maxBuffer:6291456});
 assert.ifError(r.error);assert.equal(r.status,0,r.stdout+r.stderr);return JSON.parse(r.stdout);
}
function host(action,file,proposal,host=projectHost){
 const bytes=fs.readFileSync(file);
 const r=spawnSync(host,[action,file,sha(bytes),'--test-only'],{env:gitEnv,input:canonical(proposal),encoding:'utf8',timeout:300000,maxBuffer:6291456});
 assert.ifError(r.error);assert.equal(r.stderr,'');return{exit:r.status,...JSON.parse(r.stdout)};
}
function git(app,args){return execFileSync('git',['-c','core.hooksPath=/dev/null','-c','commit.gpgsign=false',...args],{cwd:app,env:{...gitEnv,GIT_OPTIONAL_LOCKS:'0'},encoding:'utf8'});}
const write=(file,value,newline=true)=>fs.writeFileSync(file,canonical(value)+(newline?'\n':''));
function project(dir,configure=()=>{}){
 const app=path.join(dir,'app');cli(['init-v2',app,'counter']);
 const manifest=load(path.join(app,'modules.project.json'));
 const modules=Object.fromEntries(manifest.modules.map(p=>[p.name,load(path.join(app,p.path))]));
 const knowledge=load(path.join(app,manifest.knowledge.path));
 // The product oracle deliberately cannot see this private linked state field.
 modules.entry.body.privacy.fields['state.value']='PRIVATE';
 modules.view.body.projections[0].fields.value={kind:'const',type:'Count',value:0};
 const task={id:'linked-rule',task:'Change the private increment while retaining the accepted linked state rule.',scope:['operation.000'],targets:[{section:'transactions',id:'counter.advance'}],
  profile:{id:'private-rule-scenario',scenarios:[{id:'advance',operations:[{kind:'command',command_id:'counter.advance',event_id:'advance',expected_state_version:0,input:{}}],expected:{ok:true,projection:{value:0,finished:false,epoch:0,table_closed:false}}}]}};
 configure({manifest,modules,knowledge,task});
 for(const p of manifest.modules){const bytes=canonical(modules[p.name])+'\n';fs.writeFileSync(path.join(app,p.path),bytes);p.sha256=sha(bytes);}
 manifest.knowledge.sha256=sha(canonical(knowledge));write(path.join(app,manifest.knowledge.path),knowledge,false);write(path.join(app,'modules.project.json'),manifest);
 write(path.join(app,'tasks/linked-rule.json'),task);
 git(app,['add','modules','modules.project.json',manifest.knowledge.path,'tasks/linked-rule.json']);
 git(app,['-c','user.name=Test','-c','user.email=test@localhost.invalid','commit','--quiet','-m','Freeze a synthetic private-state rule task']);
 const prepared=cli(['prepare-v2',app,'tasks/linked-rule.json']);
 return{app,prepared,admission:path.join(path.dirname(prepared.run),'admission.json'),template:load(prepared.proposal_template)};
}
function proposal(template,by){
 const value=structuredClone(template);value.plan.operations[0].replacement.steps.find(s=>s.kind==='increment_checked').by.value=by;return value;
}
function temporary(prefix,run){
 const dir=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),prefix)));
 try{return run(dir);}finally{fs.rmSync(dir,{recursive:true});}
}
function addField(modules,manifest,name,id,definition,initial){
 modules.types.body.types.find(t=>t.id==='State').fields[name]=id;modules.types.body.types.push({id,...definition});
 modules.state.body.state.fields[name]=id;modules.state.body.state.initial[name]=initial;
 modules.entry.body.privacy.fields['state.'+name]='PRIVATE';manifest.link_order.types.push(id);
}

test('real Native/Wasm qualification rejects a hidden linked violation after its local oracle passes',()=>temporary('clickstack-rules-real-',dir=>{
 const p=project(dir),admitted=load(p.admission,5242880),bad=proposal(p.template,5);
 const source=structuredClone(admitted.source);delete source.manifest.project_id;delete source.manifest.knowledge;source.manifest.schema_version=1;
 const repository=path.join(dir,'legacy-local-store');fs.mkdirSync(repository);for(const n of ['objects','receipts','state'])fs.mkdirSync(path.join(repository,n));
 fs.writeFileSync(path.join(repository,'state/lock'),'');write(path.join(repository,'state/root'),{domain:'clickstack.root-ref',schema_version:1,root:{kind:'ABSENT'}});
 const legacy={domain:'clickstack.module-authoring-admission',schema_version:1,authority:'TEST_ONLY_ADMITTED_ROOT',release_authorized:false,
  source:{manifest:source.manifest,modules:source.modules},task:admitted.task,scope:admitted.scope,profile:admitted.profile,toolchain:admitted.toolchain,repository};
 const legacyFile=path.join(dir,'legacy-admission.json');write(legacyFile,legacy,false);
 assert.equal(host('init',legacyFile,{},moduleHost).exit,0);
 const projectStore=path.join(path.dirname(p.prepared.run),'repository/state/root'),beforeProjectStore=fs.readFileSync(projectStore);
 const beforeStore=fs.readFileSync(path.join(repository,'state/root')),beforeIndex=fs.readFileSync(path.join(p.app,'.git/index'));
 const local=host('qualify',legacyFile,{intent:bad.intent,plan:bad.plan},moduleHost);
 assert.equal(local.exit,0,JSON.stringify(local));assert.equal(local.payload.verification.status,'PASS');
 assert.ok(local.payload.verification.execution.checks.includes('WASM_DIFFERENTIAL'));
 const rejected=host('qualify',p.admission,bad);assert.equal(rejected.exit,1);assert.equal(rejected.diagnostic.code,'PA_RULE_VIOLATION');assert.match(rejected.diagnostic.detail,/rule.value-limit/);
 const accepted=host('qualify',p.admission,proposal(p.template,2));assert.equal(accepted.exit,0,JSON.stringify(accepted));
 const {verification,candidate}=accepted.payload,check=verification.rule_check;
 assert.equal(verification.status,'PASS');assert.equal(verification.release_authorized,false);
 assert.equal(verification.base_project_root,admitted.source?sha(canonical(admitted.source)):null);
 assert.equal(verification.candidate_project_root,sha(canonical(candidate)));assert.notEqual(verification.candidate_project_root,verification.base_project_root);
 assert.deepEqual(candidate.knowledge,admitted.source.knowledge);
 assert.deepEqual(check.rule_ids,['rule.value-limit']);assert.equal(check.proof_level,'SCENARIO_TRANSITION_RULE_CHECKS');
 assert.ok(check.execution.checks.includes('STATE_RULE_GUARDS'));assert.equal(check.execution.semantic_trace_schema,'clickstack.module-prefix-semantics/1');
 assert.equal(check.execution.original_semantic_trace_sha256,check.execution.semantic_trace_sha256);assert.ok(check.execution.successful_receipts_observed>0);
 assert.equal(check.initial.mode,'INITIAL_TYPED_RULE_EVALUATION');assert.equal(check.initial.all_hold,true);
 assert.equal(Object.hasOwn(verification.module_verification.execution,'semantic_trace_sha256'),false);
 assert.deepEqual(fs.readFileSync(path.join(p.app,'.git/index')),beforeIndex);assert.deepEqual(fs.readFileSync(path.join(repository,'state/root')),beforeStore);
 assert.deepEqual(fs.readFileSync(projectStore),beforeProjectStore);assert.equal(load(projectStore).root.value,verification.base_project_root);
}));

test('guarded qualification evaluates every primitive operator across private brands and safe 53-bit values',()=>temporary('clickstack-rule-brands-',dir=>{
 const p=project(dir,({manifest,modules,knowledge})=>{
  addField(modules,manifest,'left','UIntA',{kind:'bounded_u64',min:0,max:Number.MAX_SAFE_INTEGER},2**52+7);
  addField(modules,manifest,'right','UIntB',{kind:'bounded_u64',min:0,max:Number.MAX_SAFE_INTEGER},2**52+8);
  addField(modules,manifest,'flag','BoolA',{kind:'bool'},true);addField(modules,manifest,'other_flag','BoolB',{kind:'bool'},true);
  addField(modules,manifest,'minimum','NonzeroCount',{kind:'bounded_u64',min:2,max:7},2);
  const state=field=>({kind:'state',field});
  knowledge.rules[0].predicate={kind:'all',values:[{kind:'bool',value:true},{kind:'not',value:{kind:'bool',value:false}},
   {kind:'any',values:[{kind:'bool',value:false},{kind:'bool',value:true}]},
   {kind:'eq',left:state('flag'),right:state('other_flag')},{kind:'is_true',value:state('flag')},
   {kind:'lt',left:state('left'),right:state('right')},{kind:'not',value:{kind:'eq',left:state('left'),right:state('right')}},
   {kind:'lte',left:state('value'),right:{kind:'u64',value:200}},{kind:'lt',left:{kind:'u64',value:1},right:state('minimum')}]};
 });
 const result=host('qualify',p.admission,proposal(p.template,2));assert.equal(result.exit,0,JSON.stringify(result));
 assert.equal(result.payload.verification.rule_check.proof_level,'SCENARIO_TRANSITION_RULE_CHECKS');
}));

test('deadline transitions carry complete typed TIME_ADVANCED receipts and enforce the private rule',()=>temporary('clickstack-rule-deadlines-',dir=>{
 const p=project(dir,({manifest,modules,task})=>{
  const body=modules['operation.000'].body;
  body.deadlines.push({id:'counter.timeout',event_type:'counter.timer',payload:'Empty'});
  body.transactions.push({id:'counter.timer',input:'Empty',trigger:{deadline:'counter.timeout'},effects:['STATE_READ','STATE_WRITE'],
   steps:[{kind:'increment_checked',target:'state.value',by:{kind:'const',type:'Count',value:1}}]});
  body.transactions[0].effects.push('DEADLINE_SCHEDULE');
  body.transactions[0].steps.push({kind:'schedule_deadline',deadline_id:'counter.timeout',transaction:'counter.timer',input:{},
   due_at_ms:{kind:'const',type:'Count',value:1},event_id:{kind:'const',type:'EventId',value:'guard-tick'}});
  manifest.link_order.deadlines.push('counter.timeout');manifest.link_order.transactions.push('counter.timer');
  task.task='Change the deadline increment while preserving the admitted state invariant.';
  task.targets=[{section:'transactions',id:'counter.timer'}];
  task.profile.scenarios[0].operations.push({kind:'advance_time',authoritative_now_ms:1});
 });
 const accepted=host('qualify',p.admission,proposal(p.template,2));assert.equal(accepted.exit,0,JSON.stringify(accepted));
 assert.ok(accepted.payload.verification.rule_check.execution.successful_receipts_observed>=2);
 const rejected=host('qualify',p.admission,proposal(p.template,5));assert.equal(rejected.exit,1);assert.equal(rejected.diagnostic.code,'PA_RULE_VIOLATION');
}));

test('candidate dependencies add frozen obligations and removed edges cannot drop base obligations',()=>temporary('clickstack-rule-edges-',dir=>{
 const added=path.join(dir,'added');fs.mkdirSync(added);
 const p=project(added,({manifest,modules,knowledge})=>{
  addField(modules,manifest,'reserved','Reserved',{kind:'bounded_u64',min:0,max:10},0);
  knowledge.decisions.push({id:'decision.reserved',status:'accepted',scope:{kind:'nodes',nodes:['state/reserved']},source_task:'preserve-reservation',replaces:null,reason:'Reserved state must stay zero in this synthetic contract.'});
  knowledge.rules.push({id:'rule.reserved',status:'accepted',scope:{kind:'nodes',nodes:['state/reserved']},source_task:'preserve-reservation',replaces:null,kind:'state_invariant',predicate:{kind:'eq',left:{kind:'state',field:'reserved'},right:{kind:'u64',value:0}},decision_ids:['decision.reserved']});
  knowledge.rules.sort((a,b)=>a.id<b.id?-1:1);knowledge.decisions.sort((a,b)=>a.id<b.id?-1:1);
 });
 assert.deepEqual(load(p.prepared.context).knowledge_context.mandatory_rules.map(r=>r.id),['rule.value-limit']);
 const value=proposal(p.template,2);value.plan.operations[0].replacement.steps.push({kind:'set',target:'state.reserved',value:{kind:'const',type:'Reserved',value:1}});
 const result=host('qualify',p.admission,value);assert.equal(result.exit,1);assert.equal(result.diagnostic.code,'PA_RULE_VIOLATION');assert.match(result.diagnostic.detail,/rule.reserved/);
 const removed=path.join(dir,'removed');fs.mkdirSync(removed);
 const q=project(removed,({knowledge})=>{knowledge.rules[0].scope={kind:'nodes',nodes:['state/value']};});
 const noWrite=structuredClone(q.template);noWrite.plan.operations[0].replacement.steps=noWrite.plan.operations[0].replacement.steps.filter(s=>s.kind==='require');
 const checked=host('qualify',q.admission,noWrite);assert.equal(checked.exit,0,JSON.stringify(checked));assert.deepEqual(checked.payload.verification.rule_check.rule_ids,['rule.value-limit']);
 const next=load(q.admission,5242880);next.source=checked.payload.candidate;const file=path.join(dir,'candidate-admission.json');write(file,next,false);
 const candidateContext=host('prepare',file,{});assert.equal(candidateContext.exit,0,JSON.stringify(candidateContext));assert.equal(candidateContext.payload.context.knowledge_context.mandatory_rules.length,0);
}));

test('expected resource errors cannot hide guard exhaustion and project-only cases cannot claim guard execution',()=>temporary('clickstack-rule-coverage-',dir=>{
 const p=project(dir,({modules,task})=>{
  const yes=()=>({kind:'const',type:'Bool',value:true}),cost=n=>({kind:'require',code:'PHASE_INVALID',condition:{kind:'and',items:Array.from({length:n},yes)}});
  modules['operation.000'].body.transactions[0].steps.unshift(cost(4090));
  modules['operation.001'].body.transactions[0].steps=[cost(3000),cost(3000)];
  const projection={value:0,finished:false,epoch:0,table_closed:false};
  task.profile.scenarios=[{id:'initial',operations:[{kind:'project',projection_id:'counter.public'}],expected:{ok:true,projection}},
   {id:'resource',operations:[{kind:'command',command_id:'counter.advance',event_id:'advance',expected_state_version:0,input:{}},{kind:'command',command_id:'counter.finish',event_id:'finish',expected_state_version:1,input:{}}],expected:{ok:false,error_code:'CL_RESOURCE_LIMIT'}}];
 });
 const result=host('qualify',p.admission,proposal(p.template,5));assert.equal(result.exit,1);assert.equal(result.diagnostic.code,'PA_RULE_RESOURCE_LIMIT',JSON.stringify(result));
 const second=path.join(dir,'project-only');fs.mkdirSync(second);
 const q=project(second,({task})=>{task.profile.scenarios[0].operations=[{kind:'project',projection_id:'counter.public'}];});
 const noCoverage=host('qualify',q.admission,proposal(q.template,2));assert.equal(noCoverage.exit,1);assert.equal(noCoverage.diagnostic.code,'PA_RULE_COVERAGE_GAP');
}));

test('v2 qualification rejects changed frozen bindings and handles initial failure, reserved namespaces and empty rules truthfully',()=>temporary('clickstack-rule-bindings-',dir=>{
 const p=project(dir);
 for(const key of ['project_root','knowledge_revision','preparation_id']){
  const value=proposal(p.template,2);value[key]='f'.repeat(64);const r=host('qualify',p.admission,value);assert.equal(r.exit,1);assert.equal(r.diagnostic.code,'PA_STALE_PREPARATION',key);
 }
 const wrong=proposal(p.template,2);wrong.intent.targets[0].id='counter.finish';assert.equal(host('qualify',p.admission,wrong).diagnostic.code,'PA_STALE_PREPARATION');
 const extra=proposal(p.template,2);extra.knowledge_override={};assert.equal(host('qualify',p.admission,extra).exit,1);
 const noop=host('qualify',p.admission,p.template);assert.equal(noop.exit,1);assert.equal(noop.diagnostic.cause_code,'MA_NO_OP');
 for(const[kind,configure,code]of [
  ['initial',({knowledge})=>{knowledge.rules[0].predicate={kind:'bool',value:false};},'PA_RULE_INITIAL_FAILED'],
  ['namespace',({modules,manifest})=>{modules.types.body.types.push({id:'cs_rule_details',kind:'record',fields:{}});manifest.link_order.types.push('cs_rule_details');},'PA_RULE_NAMESPACE_COLLISION'],
 ]){
  const folder=path.join(dir,kind);fs.mkdirSync(folder);const q=project(folder,configure);const r=host('qualify',q.admission,proposal(q.template,2));assert.equal(r.exit,1);assert.equal(r.diagnostic.code,code,JSON.stringify(r));
 }
 const empty=path.join(dir,'empty');fs.mkdirSync(empty);const q=project(empty,({knowledge})=>{knowledge.rules=[];});
 const accepted=host('qualify',q.admission,proposal(q.template,5));assert.equal(accepted.exit,0,JSON.stringify(accepted));
 const check=accepted.payload.verification.rule_check;assert.equal(check.proof_level,'NO_SELECTED_RULES');assert.deepEqual(check.rule_ids,[]);assert.equal(check.initial,null);assert.equal(check.execution,null);
}));
