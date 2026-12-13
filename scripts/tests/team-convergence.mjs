// Finite functional acceptance using the public CLI; no model/network or new CAS.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {canonical,sha,load} from '../common.mjs';
import {snapshotProject} from '../../tools/project-authoring/source.mjs';
import {auditCLI,auditGit,auditCommit,writeAuditFixture as write} from './audit-fixture.mjs';
const good=r=>{assert.equal(r.exit,0,JSON.stringify(r));assert.equal(r.ok,true);return r;};
const command=(id,i)=>({kind:'command',command_id:`counter.${id}`,event_id:`event-${i}`,expected_state_version:i,input:{}});
const projection=(value,finished=false,table_closed=false)=>({value,finished,epoch:0,table_closed});
const scenario=(id,commands,expected)=>({id,operations:commands.map(command),expected});
const ok=p=>({ok:true,projection:p}),phase=()=>({ok:false,error_code:'PHASE_INVALID'});
const task=(id,scope,target,scenarios)=>({id,task:`Implement ${id} preserving all accepted rules and reasons.`,scope:[scope],targets:[{section:'transactions',id:`counter.${target}`}],profile:{id,scenarios}});
function freeze(app,name,value){write(path.join(app,'tasks',`${name}.json`),value);}
function prepare(app,name){return good(auditCLI(['prepare-v2',app,`tasks/${name}.json`]));}
function proposal(prepared,replacement,file){const p=load(prepared.proposal_template);assert.equal(p.plan.operations.length,1);assert.equal(p.plan.operations[0].id,replacement.id);p.plan.operations[0].replacement=structuredClone(replacement);write(file,p);return file;}
const apply=(run,file)=>auditCLI(['apply-v2',run.run,run.run_sha256,file]);
const storeRoot=run=>fs.readFileSync(path.join(path.dirname(run.run),'repository/state/root'));
function saved(run,file,retry=false){
 const r=good(apply(run,file));assert.equal(r.proof_level,'PROJECT_VERIFIED_CANDIDATE_COMMIT');assert.equal(r.staging_status,'STAGED');
 const receipt=fs.readFileSync(path.join(path.dirname(run.run),'repository/receipts',r.mutation_id.slice(0,2),r.mutation_id.slice(2)));assert.equal(sha(receipt),r.receipt_id);assert.equal(load(path.join(path.dirname(run.run),'repository/state/root')).root.value,r.project_root);
 if(retry){const again=good(apply(run,file));assert.equal(again.result,'ALREADY_APPLIED');assert.equal(again.receipt_id,r.receipt_id);assert.equal(again.mutation_id,r.mutation_id);}
 return r;
}
function sourcePaths(app){const m=load(path.join(app,'modules.project.json'));return['modules.project.json',m.knowledge.path,...m.modules.map(p=>p.path)];}
function state(app){return{source:sourcePaths(app).map(p=>[p,fs.readFileSync(path.join(app,p))]),head:auditGit(app,['rev-parse','HEAD']),index:fs.readFileSync(auditGit(app,['rev-parse','--path-format=absolute','--git-path','index'])),notes:fs.readFileSync(path.join(app,'notes.txt'))};}
function commitSource(app,message){auditGit(app,['-c','user.name=Test','-c','user.email=test@localhost.invalid','-c','commit.gpgsign=false','commit','--quiet','--only','-m',message,'--',...sourcePaths(app)]);}
function sentinel(app){assert.equal(fs.readFileSync(path.join(app,'notes.txt'),'utf8'),'unrelated dirty notes\n');assert.equal(auditGit(app,['show',':sentinel.txt']),'unrelated staged content');}
function fixture(directory,{hidden=false}={}){
 fs.mkdirSync(directory);const main=path.join(directory,'integration');good(auditCLI(['init-v2',main,'counter']));
 if(hidden){const manifest=load(path.join(main,'modules.project.json'));for(const pin of manifest.modules){const f=path.join(main,pin.path),m=load(f);if(pin.name==='entry')m.body.privacy.fields['state.value']='PRIVATE';if(pin.name==='view')m.body.projections[0].fields.value={kind:'const',type:'Count',value:0};write(f,m);pin.sha256=sha(fs.readFileSync(f));}write(path.join(main,'modules.project.json'),manifest);}
 fs.writeFileSync(path.join(main,'notes.txt'),'tracked notes\n');fs.writeFileSync(path.join(main,'sentinel.txt'),'tracked sentinel\n');
 return{directory,main,finish(){
  auditGit(main,['add','modules','modules.project.json','tasks','notes.txt','sentinel.txt']);auditCommit(main,'Freeze owner tasks and initial source');
  const a=path.join(directory,'executor-a'),b=path.join(directory,'executor-b');auditGit(main,['worktree','add','--quiet','-b','executor-a',a,'HEAD']);auditGit(main,['worktree','add','--quiet','-b','executor-b',b,'HEAD']);
  for(const p of[main,a,b]){fs.writeFileSync(path.join(p,'notes.txt'),'unrelated dirty notes\n');fs.writeFileSync(path.join(p,'sentinel.txt'),'unrelated staged content\n');auditGit(p,['add','sentinel.txt']);}
  return{a,b};
 }};
}
function positive(directory){
 const f=fixture(directory),app=f.main;
 freeze(app,'a',task('a','operation.000','advance',[scenario('once',['advance'],ok(projection(2))),scenario('twice',['advance','advance'],ok(projection(4)))]));
 freeze(app,'b-local',task('b-local','operation.001','finish',[scenario('too-early',['finish'],phase()),scenario('still-early',['advance','finish'],phase()),scenario('ready',['advance','advance','finish'],ok(projection(2,true)))]));
 freeze(app,'b-combined',task('b-combined','operation.001','finish',[scenario('too-early',['finish'],phase()),scenario('ready',['advance','finish'],ok(projection(2,true))),scenario('twice',['advance','advance','finish'],ok(projection(4,true)))]));
 const {a,b}=f.finish(),initial=snapshotProject(app),knowledge=canonical(initial.source.knowledge);
 const ar=prepare(a,'a'),br=prepare(b,'b-local');assert.equal(ar.project_root,br.project_root);assert.equal(ar.project_root,initial.projectRoot);
 const advance=load(ar.proposal_template).plan.operations[0].replacement;advance.steps[1].by.value=2;
 const finish=load(br.proposal_template).plan.operations[0].replacement;finish.steps.unshift({kind:'require',code:'PHASE_INVALID',condition:{kind:'lte',left:{kind:'const',type:'Count',value:2},right:{kind:'ref',path:'state.value'}}});
 const ap=proposal(ar,advance,path.join(a,'proposal.json')),bp=proposal(br,finish,path.join(b,'proposal.json'));
 const aLocal=saved(ar,ap,true),bLocal=saved(br,bp,true);sentinel(a);sentinel(b);
 // Integration owns the frozen tasks and templates. Only replacements cross lanes.
 const ia=prepare(app,'a'),oldB=prepare(app,'b-combined'),iap=proposal(ia,advance,path.join(directory,'integration-a.json')),oldBp=proposal(oldB,finish,path.join(directory,'old-integration-b.json'));
 const acceptedA=saved(ia,iap,true);commitSource(app,'Accept verified executor A source only');sentinel(app);
 const before=state(app),oldRoot=storeRoot(oldB),stale=apply(oldB,oldBp);assert.equal(stale.exit,1);assert.equal(stale.error,'PA_CLI_GIT_BASE_CHANGED');assert.equal(stale.stage,'NO_LOCAL_COMMIT');assert.deepEqual(state(app),before);assert.deepEqual(storeRoot(oldB),oldRoot);
 const forged=load(br.run);forged.git_root=app;const forgedFile=path.join(directory,'forged-run.json');write(forgedFile,forged);const rebind=auditCLI(['apply-v2',forgedFile,br.run_sha256,bp]);assert.equal(rebind.error,'PA_CLI_RUN_PIN');assert.deepEqual(state(app),before);
 const fresh=prepare(app,'b-combined');assert.equal(fresh.project_root,acceptedA.project_root);assert.notEqual(fresh.project_root,oldB.project_root);
 const freshFile=proposal(fresh,finish,path.join(directory,'fresh-integration-b.json')),acceptedB=saved(fresh,freshFile,true);commitSource(app,'Accept freshly requalified combined source only');sentinel(app);
 const final=snapshotProject(app);assert.deepEqual(final.source.modules['operation.000'].body.transactions[0],advance);assert.deepEqual(final.source.modules['operation.001'].body.transactions[0],finish);assert.equal(canonical(final.source.knowledge),knowledge);
 const context=load(fresh.context,524288);assert.deepEqual(context.knowledge_context.mandatory_rules.map(r=>r.id),['rule.value-limit']);assert.equal(context.knowledge_context.decisions[0].reason,initial.source.knowledge.decisions[0].reason);
 return{local_candidates:[aLocal.project_root,bLocal.project_root],accepted_root:acceptedB.project_root,receipt_id:acceptedB.receipt_id,stale_rejected:true,rebind_rejected:true,fresh_combined_native_wasm:true,exact_retries:4,knowledge_preserved:true,unrelated_work_preserved:true,scenarios:acceptedB.scenarios,prefixes:acceptedB.prefixes};
}
function conflict(directory){
 const f=fixture(directory,{hidden:true}),app=f.main;
 freeze(app,'a',task('a','operation.000','advance',[scenario('advance',['advance'],ok(projection(0)))]));
 freeze(app,'b',task('b','operation.003','close',[scenario('close',['close'],ok(projection(0,false,true))),scenario('both',['advance','close'],ok(projection(0,false,true)))]));
 const {a,b}=f.finish(),ar=prepare(a,'a'),br=prepare(b,'b'),advance=load(ar.proposal_template).plan.operations[0].replacement,close=load(br.proposal_template).plan.operations[0].replacement;
 advance.steps[1].by.value=3;close.steps.unshift({kind:'increment_checked',target:'state.value',by:{kind:'const',type:'Count',value:2}});
 const ap=proposal(ar,advance,path.join(a,'proposal.json')),bp=proposal(br,close,path.join(b,'proposal.json'));saved(ar,ap);saved(br,bp);
 const ia=prepare(app,'a'),iap=proposal(ia,advance,path.join(directory,'integration-a.json'));saved(ia,iap);commitSource(app,'Accept independent A before combined rule check');
 const fresh=prepare(app,'b'),file=proposal(fresh,close,path.join(directory,'integration-b.json')),before=state(app),root=storeRoot(fresh);
 write(path.join(path.dirname(fresh.run),'applied.json'),{ok:true,result:'APPLIED',claimed_from_executor:true});
 const rejected=apply(fresh,file);assert.equal(rejected.exit,1);assert.match(rejected.error,/PA_RULE_VIOLATION/);assert.equal(rejected.stage,'NO_LOCAL_COMMIT');assert.deepEqual(state(app),before);assert.deepEqual(storeRoot(fresh),root);sentinel(app);
 return{separate_candidates_passed:true,distinct_modules:['operation.000','operation.003'],shared_state:'value',combined_rule_rejected:true,saved_pass_ignored:true,no_effects:true};
}
export function runTeamProfile(){
 const d=fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(),'clickstack-team-profile-')));
 try{return{ok:true,result:'TEAM_CONVERGENCE_PASS',authority:'FINITE_FUNCTIONAL_ACCEPTANCE_ONLY',release_authorized:false,positive:positive(path.join(d,'positive')),conflict:conflict(path.join(d,'conflict')),network_used:false,model_benchmark:false};}
 finally{fs.rmSync(d,{recursive:true});}
}
if(process.argv[1]&&path.resolve(process.argv[1])===fileURLToPath(import.meta.url)){
 try{console.log(canonical(runTeamProfile()));}catch(error){console.error(error);process.exitCode=1;}
}
