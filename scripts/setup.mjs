import fs from 'node:fs';
import path from 'node:path';
import {root,canonical,sha,command,privateDir} from './common.mjs';
import {createWideBuildIdentity} from '../tools/wasm/language-build-profile.mjs';
import {writeProjectTools} from '../tools/project-authoring/workflow.mjs';

try{
 if(process.platform==='win32')throw new Error('Use Linux through WSL; native Windows is not supported in this release');
 if(Number(process.versions.node.split('.')[0])<22)throw new Error('Node.js 22 or newer is required');
 const env={...process.env,CARGO_TARGET_DIR:path.join(root,'target'),CARGO_BUILD_JOBS:process.env.CARGO_BUILD_JOBS??'2'};
 command('rustup',['toolchain','install','1.100.1','--profile','minimal','--component','rustfmt','--target','wasm32-unknown-unknown','--no-self-update'],{env,inherit:true});
 command('cargo',['build','--locked','--release','-p','click-core','--features','module-authoring-qualification','--bins'],{env,inherit:true});
 const wasmEnv={...env,CLICKSTACK_LANGUAGE_CONTRACT_TEST:'1',CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS:'-C link-arg=--initial-memory=1179648 -C link-arg=--max-memory=67108864'};
 delete wasmEnv.CARGO_ENCODED_RUSTFLAGS;delete wasmEnv.RUSTFLAGS;
 command('cargo',['build','--locked','--release','-p','click-wasm','--target','wasm32-unknown-unknown'],{env:wasmEnv,inherit:true});
 const local=privateDir(path.join(root,'.clickstack')),runtime=privateDir(path.join(local,'runtime'));
 const raw=fs.readFileSync(path.join(root,'target/wasm32-unknown-unknown/release/click_wasm.wasm'));
 const identity=createWideBuildIdentity(raw);
 fs.writeFileSync(path.join(runtime,'wide.wasm'),raw);
 fs.writeFileSync(path.join(runtime,'wasm-identity.json'),canonical(identity)+'\n');
 const pin=file=>{const p=fs.realpathSync(file);return{path:p,sha256:sha(fs.readFileSync(p))};};
 const config={domain:'clickstack.local-tools',schema_version:1,
  host:pin(path.join(root,'target/release/clickstack-module-authoring')),
  toolchain:{native:pin(path.join(root,'target/release/clickstack')),node:pin(process.execPath),wasm:pin(path.join(runtime,'wide.wasm')),
   wasm_identity:pin(path.join(runtime,'wasm-identity.json')),runner:pin(path.join(root,'tools/wasm/run-clickstack-language.mjs')),
   runner_helper:pin(path.join(root,'tools/wasm/language-build-profile.mjs'))}};
 fs.writeFileSync(path.join(local,'toolchain.json'),canonical(config)+'\n',{mode:0o600});
 const projectConfig={domain:'clickstack.project-tools',schema_version:2,
  host:pin(path.join(root,'target/release/clickstack-project-authoring')),toolchain:config.toolchain};
 writeProjectTools(local,projectConfig);
 console.log(canonical({ok:true,status:'READY',next:'npm run demo',native_sha256:config.toolchain.native.sha256,wasm_sha256:config.toolchain.wasm.sha256}));
}catch(error){console.error(error.message);process.exitCode=1;}
