#!/usr/bin/env node
import {root,canonical} from '../../scripts/common.mjs';
import {selfContext} from './source.mjs';
try{
 const args=process.argv.slice(2);if(args.length>1)throw new Error('SS_USAGE');
 process.stdout.write(canonical(selfContext(root,args[0]))+'\n');
}catch(error){process.stdout.write(canonical({ok:false,error:error.message.startsWith('SS_')?error.message:'SS_OPERATION_FAILED'})+'\n');process.exitCode=1;}
