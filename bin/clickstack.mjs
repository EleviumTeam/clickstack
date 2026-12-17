#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {root,canonical,sha,read,load,gitEnv,command,privateDir} from '../scripts/common.mjs';
import {exact} from '../tools/modules/source.mjs';
import {initProject,prepareProject,inspectTaskAnchor} from '../tools/project-authoring/workflow.mjs';
import {applyProject} from '../tools/project-authoring/application.mjs';

const workflow=path.join(root,'tools/module-authoring/workflow.mjs');
const cli=path.join(root,'bin/clickstack.mjs');
const quote=s=>"'"+s.replaceAll("'","'\\''")+"'";
function invoke(action,args){
 const r=spawnSync(process.execPath,[workflow,action,...args],{env:gitEnv,encoding:'utf8',timeout:300000,maxBuffer:5*1024*1024});
 if(r.error)throw r.error;
 if(r.stderr)throw new Error(r.stderr);
 const v=JSON.parse(r.stdout);if(r.status!==0||!v.ok)throw new Error(v.error??'Verification failed');return v;
}
function init(destination){
 const out=path.resolve(destination);fs.mkdirSync(out,{mode:0o700});const project=fs.realpathSync(out);
 fs.cpSync(path.join(root,'fixtures/clickstack-modules/v1/counter-v2'),project,{recursive:true});
 fs.mkdirSync(path.join(project,'tasks'));
 fs.copyFileSync(path.join(root,'examples/increment-by-two.json'),path.join(project,'tasks/increment-by-two.json'));
 fs.copyFileSync(path.join(root,'templates/AGENTS.md'),path.join(project,'AGENTS.md'));
 fs.writeFileSync(path.join(project,'.gitignore'),'.clickstack/\nproposal.json\n');
 fs.writeFileSync(path.join(project,'README.md'),'# ClickStack counter starter\n\nRead AGENTS.md. The operator freezes tasks/increment-by-two.json before an agent proposes a change.\n');
 const git=args=>command('git',['-c','core.hooksPath=/dev/null','-c','commit.gpgsign=false',...args],{cwd:project});
 git(['init','--quiet','-b','main']);git(['add','--','.']);
 git(['-c','user.name=ClickStack Starter','-c','user.email=starter@localhost.invalid','commit','--quiet','-m','Initialize ClickStack counter starter']);
 return{ok:true,result:'INITIALIZED',project,next:`node ${quote(cli)} prepare ${quote(project)} tasks/increment-by-two.json`};
}
function prepare(destination,taskPath){
 const project=fs.realpathSync(path.resolve(destination));
 const task=load(path.resolve(project,taskPath));exact(task,['id','task','scope','targets','profile']);
 if(typeof task.id!=='string'||!/^[a-zA-Z0-9._-]{1,64}$/.test(task.id))throw new Error('Task id must be a short filesystem-safe identifier');
 const local=load(path.join(root,'.clickstack/toolchain.json'),16384);
 exact(local,['domain','schema_version','host','toolchain']);
 if(local.domain!=='clickstack.local-tools'||local.schema_version!==1)throw new Error('Run npm run setup first');
 const privateRoot=privateDir(path.join(project,'.clickstack')),runs=privateDir(path.join(privateRoot,'runs'));
 const directory=fs.mkdtempSync(path.join(runs,task.id+'-'));
 const config={domain:'clickstack.edit-task',schema_version:1,task:task.task,scope:task.scope,targets:task.targets,profile:task.profile,toolchain:local.toolchain,host:local.host};
 const file=path.join(directory,'task-config.json'),raw=canonical(config);fs.writeFileSync(file,raw,{flag:'wx',mode:0o400});
 const result=invoke('prepare',[project,file,sha(raw),path.join(directory,'run')]);
 const proposal=path.join(project,'proposal.json');
 const argv=[process.execPath,cli,'apply',result.run,result.run_sha256,proposal];
 return{...result,context:path.join(path.dirname(result.run),'context.json'),proposal_template:path.join(path.dirname(result.run),'proposal-template.json'),
  apply_argv:argv,apply_command:argv.map(quote).join(' ')};
}
function demo(destination){
 const local=privateDir(path.join(root,'.clickstack'));
 const app=destination?path.resolve(destination):path.join(local,`demo-${Date.now()}-${process.pid}`);
 init(app);const prepared=prepare(app,'tasks/increment-by-two.json'),proposal=load(prepared.proposal_template);
 proposal.plan.operations[0].replacement.steps[1].by.value=2;
 const correct=path.join(app,'proposal.json'),wrongFile=path.join(path.dirname(prepared.run),'wrong-proposal.json');
 fs.writeFileSync(correct,canonical(proposal)+'\n');
 const wrong=structuredClone(proposal);wrong.plan.operations[0].replacement.steps[1].by.value=3;fs.writeFileSync(wrongFile,canonical(wrong));
 const run=load(prepared.run),repository=path.join(path.dirname(prepared.run),'repository'),rootFile=path.join(repository,'state/root'),before=read(rootFile,4096);
 let rejected=false;try{invoke('apply',[prepared.run,prepared.run_sha256,wrongFile]);}catch(e){if(!e.message.includes('MA_ORACLE_FAILED'))throw e;rejected=true;}
 if(!rejected||!read(rootFile,4096).equals(before))throw new Error('Wrong behavior must fail without advancing the root');
 const applied=invoke('apply',[prepared.run,prepared.run_sha256,correct]);
 const repeated=invoke('apply',[prepared.run,prepared.run_sha256,correct]);
 if(repeated.result!=='ALREADY_APPLIED'||repeated.receipt_id!==applied.receipt_id)throw new Error('Exact retry did not retain the verified receipt');
 const receipt=read(path.join(repository,'receipts',applied.mutation_id.slice(0,2),applied.mutation_id.slice(2)),2097152);
 if(sha(receipt)!==applied.receipt_id)throw new Error('Durable receipt hash differs');
 return{...applied,result:'DEMO_PASS',project:run.git_root,run:prepared.run,run_sha256:prepared.run_sha256,
  proposal:correct,wrong_behavior_rejected:true,exact_retry:true,durable_receipt_readback:true,
  explanation:'Reference proposal verified on source-built Native and Wasm; inspect the staged Git diff. No AI provider was called.'};
}
try{
 const [action,...args]=process.argv.slice(2);
 if(!action||action==='--help'||action==='help'){
  console.log('ClickStack 2.0 — AI-native programming with project continuity\n\nSetup: npm run setup\nDemo: npm run demo:v2\n\nCommands:\n  init DIRECTORY\n  prepare PROJECT TASK_JSON\n  apply RUN_JSON RUN_SHA256 PROPOSAL_JSON\n  demo [FRESH_DIRECTORY]\n  demo-v2 [FRESH_DIRECTORY]\n\nV2 project workflow:\n  init-v2 DIRECTORY PROJECT_ID\n  task-anchor-v2 PROJECT TASK_JSON\n  view-v2 PROJECT NODE_ID VIEW_KIND [EXPECTED_PROJECT_ROOT]\n  handoff-v2 PROJECT NODE_ID [RUN_JSON RUN_RAW_SHA256]\n  evolution-analyze-v2 BASE_PROJECT CANDIDATE_PROJECT\n  state-snapshot-v2 PROJECT STATE_JSON STATE_RAW_SHA256\n  state-migrate-v2 BASE_PROJECT CANDIDATE_PROJECT PLAN_JSON PLAN_RAW_SHA256 SNAPSHOT_JSON SNAPSHOT_RAW_SHA256\n  prepare-v2 PROJECT TASK_JSON OPERATOR_TASK_ANCHOR_SHA256\n  apply-v2 RUN_JSON RUN_SHA256 PROPOSAL_JSON OPERATOR_TASK_ANCHOR_SHA256\n\nOptional team memory:\n  memory migrate\n  memory status PROJECT_ID\n  memory put-revision PROJECT\n  memory get-revision PROJECT_ID PROJECT_ROOT NEW_OUTPUT_JSON\n  memory ingest-run RUN_JSON RUN_SHA256 PROPOSAL_JSON\n  memory get-change PROJECT_ID MUTATION_ID\n  memory model-status\n  memory index-revision PROJECT_ID PROJECT_ROOT\n  memory search PROJECT_ID PROJECT_ROOT QUERY [LIMIT]\n\nSee README.md and docs/WORKFLOW.md.');
 }else{
  let value;
  if(action==='demo-v2'&&args.length<=1)value=(await import('../tools/project-authoring/demo.mjs')).demoProjectV2(...args);
  else if(action==='memory')value=await (await import('../tools/team-memory/cli.mjs')).runMemory(args);
  else if(['evolution-analyze-v2','state-snapshot-v2','state-migrate-v2'].includes(action)&&args.length===({'evolution-analyze-v2':2,'state-snapshot-v2':3,'state-migrate-v2':6}[action]))value=(await import('../tools/project-authoring/evolution.mjs')).evolutionProject(action.slice(0,-3),args);
  else if(action==='view-v2'&&(args.length===3||args.length===4))value=await (await import('../tools/project-authoring/views.mjs')).viewProject(...args);
  else if(action==='handoff-v2'&&(args.length===2||args.length===4))value=(await import('../tools/project-authoring/handoff.mjs')).projectHandoff(...args);
  else if(action==='init-v2'&&args.length===2)value=initProject(...args);
  else if(action==='task-anchor-v2'&&args.length===2)value=inspectTaskAnchor(...args);
  else if(action==='prepare-v2'&&(args.length===2||args.length===3))value=prepareProject(...args);
  else if(action==='apply-v2'&&(args.length===3||args.length===4))value=applyProject(...args);
  else if(action==='init'&&args.length===1)value=init(...args);
  else if(action==='prepare'&&args.length===2)value=prepare(...args);
  else if(action==='apply'&&args.length===3)value=invoke('apply',args);
  else if(action==='demo'&&args.length<=1)value=demo(...args);
  else throw new Error('Unknown command or arguments; use --help');
  console.log(canonical(value));if(value.ok===false)process.exitCode=1;
 }
}catch(error){console.log(canonical({ok:false,error:error.message}));process.exitCode=1;}
