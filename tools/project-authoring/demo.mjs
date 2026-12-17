// Deterministic reference workflow. Each project is newly created by this call.
import fs from 'node:fs';
import path from 'node:path';
import {root,canonical,sha,read,load,command,privateDir} from '../../scripts/common.mjs';
import {initProject,prepareProject} from './workflow.mjs';
import {applyProject} from './application.mjs';
import {need} from './common.mjs';
import {taskAnchor} from './task-anchor.mjs';
import {snapshotProject} from './source.mjs';

const write=(file,value)=>fs.writeFileSync(file,canonical(value)+'\n',{flag:'wx',mode:0o600});
function staged(prepared,file){
 const result=applyProject(prepared.run,prepared.run_sha256,file,prepared.operator_task_anchor_sha256);need(result.ok&&result.staging_status==='STAGED','DEMO_V2_APPLICATION_FAILED');
 const again=applyProject(prepared.run,prepared.run_sha256,file,prepared.operator_task_anchor_sha256);need(again.ok&&again.result==='ALREADY_APPLIED'&&again.receipt_id===result.receipt_id&&again.mutation_id===result.mutation_id,'DEMO_V2_RETRY_FAILED');
 const repository=path.join(path.dirname(prepared.run),'repository'),receipt=read(path.join(repository,'receipts',result.mutation_id.slice(0,2),result.mutation_id.slice(2)),294912);
 need(sha(receipt)===result.receipt_id&&load(path.join(repository,'state/root')).root.value===result.project_root,'DEMO_V2_DURABLE_READBACK');
 return result;
}
function before(app,prepared){const m=load(path.join(app,'modules.project.json'));return{root:read(path.join(path.dirname(prepared.run),'repository/state/root')),index:read(path.join(app,'.git/index'),1048576),source:['modules.project.json',m.knowledge.path,...m.modules.map(p=>p.path)].map(p=>read(path.join(app,p),1048576))};}
function refused(app,prepared,proposal,pattern){
 const initial=before(app,prepared),r=applyProject(prepared.run,prepared.run_sha256,proposal,prepared.operator_task_anchor_sha256);need(!r.ok&&r.stage==='NO_LOCAL_COMMIT'&&pattern.test(r.error),'DEMO_V2_EXPECTED_REJECTION');
 const after=before(app,prepared);need(initial.root.equals(after.root)&&initial.index.equals(after.index)&&initial.source.every((b,i)=>b.equals(after.source[i])),'DEMO_V2_REJECTION_EFFECT');
}
export function demoProjectV2(destination){
 // Fail before creating any project if the operator has not built its tools.
 load(path.join(root,'.clickstack/project-toolchain.json'),16384);
 const base=destination?path.resolve(destination):path.join(privateDir(path.join(root,'.clickstack')),`demo-v2-${Date.now()}-${process.pid}`);
 fs.mkdirSync(base,{mode:0o700});
 const app=path.join(base,'project');initProject(app,'demo');
 const anchor=taskAnchor(snapshotProject(app).source,load(path.join(app,'tasks/increment-by-two.json')));
 const prepared=prepareProject(app,'tasks/increment-by-two.json',anchor),good=load(prepared.proposal_template);good.plan.operations[0].replacement.steps[1].by.value=2;
 const goodFile=path.join(base,'proposal.json'),wrongFile=path.join(base,'wrong-proposal.json'),wrong=structuredClone(good);wrong.plan.operations[0].replacement.steps[1].by.value=3;write(goodFile,good);write(wrongFile,wrong);
 refused(app,prepared,wrongFile,/MA_ORACLE_FAILED/);const accepted=staged(prepared,goodFile);

 // The owner freezes a separate private-state example before preparation.
 // A constant public projection hides value; the accepted invariant still sees it.
 const ruleApp=path.join(base,'private-rule-project');initProject(ruleApp,'demo-rules');
 const manifest=load(path.join(ruleApp,'modules.project.json')),knowledge=read(path.join(ruleApp,manifest.knowledge.path),1048576);
 for(const pin of manifest.modules){const f=path.join(ruleApp,pin.path),m=load(f);if(pin.name==='entry')m.body.privacy.fields['state.value']='PRIVATE';if(pin.name==='view')m.body.projections[0].fields.value={kind:'const',type:'Count',value:0};fs.writeFileSync(f,canonical(m)+'\n');pin.sha256=sha(read(f,524288));}
 fs.writeFileSync(path.join(ruleApp,'modules.project.json'),canonical(manifest)+'\n');
 const task={id:'private-rule-demo',task:'Increment private value by two and retain its accepted limit.',scope:['operation.000'],targets:[{section:'transactions',id:'counter.advance'}],profile:{id:'private-rule-demo',scenarios:[{id:'advance',operations:[{kind:'command',command_id:'counter.advance',event_id:'advance',expected_state_version:0,input:{}}],expected:{ok:true,projection:{value:0,finished:false,epoch:0,table_closed:false}}}]}};
 write(path.join(ruleApp,'tasks/private-rule-demo.json'),task);
 const git=args=>command('git',['-c','core.hooksPath=/dev/null','-c','commit.gpgsign=false',...args],{cwd:ruleApp});
 git(['add','--','modules','modules.project.json','tasks/private-rule-demo.json']);git(['-c','user.name=ClickStack Demo','-c','user.email=demo@localhost.invalid','commit','--quiet','-m','Freeze private-state demo task and public projection']);
 const ruleAnchor=taskAnchor(snapshotProject(ruleApp).source,load(path.join(ruleApp,'tasks/private-rule-demo.json')));
 const rulePrepared=prepareProject(ruleApp,'tasks/private-rule-demo.json',ruleAnchor),ruleGood=load(rulePrepared.proposal_template);ruleGood.plan.operations[0].replacement.steps[1].by.value=2;
 const ruleBad=structuredClone(ruleGood);ruleBad.plan.operations[0].replacement.steps[1].by.value=5;
 const ruleGoodFile=path.join(base,'rule-proposal.json'),ruleBadFile=path.join(base,'rule-violation.json');write(ruleGoodFile,ruleGood);write(ruleBadFile,ruleBad);
 refused(ruleApp,rulePrepared,ruleBadFile,/PA_RULE_VIOLATION/);const ruleAccepted=staged(rulePrepared,ruleGoodFile);
 need(read(path.join(ruleApp,manifest.knowledge.path),1048576).equals(knowledge),'DEMO_V2_KNOWLEDGE_CHANGED');
 return{...accepted,result:'DEMO_V2_PASS',project:app,run:prepared.run,run_sha256:prepared.run_sha256,proposal:goodFile,wrong_behavior_rejected:true,hidden_rule_violation_rejected:true,exact_retry:true,durable_receipt_readback:true,knowledge_preserved:true,private_rule_example:{project:ruleApp,receipt_id:ruleAccepted.receipt_id,proof_level:ruleAccepted.rule_proof_level},network_used:false,model_called:false,explanation:'Two source-built v2 examples: frozen behavior and a private linked rule are enforced before checked Git staging. Inspect the projects and receipts; commit or release through your own workflow.'};
}
