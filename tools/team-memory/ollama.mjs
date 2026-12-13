import net from 'node:net';
import http from 'node:http';
import https from 'node:https';
import tls from 'node:tls';
const need=(ok,code)=>{if(!ok)throw new Error(code);};
export const EMBEDDING_DIMENSIONS=1024;
export const ENCODER_VERSION=1;
export function ollamaConfig(env=process.env){
 try{
  const raw=env.CLICKSTACK_OLLAMA_URL,model=env.CLICKSTACK_OLLAMA_MODEL,digest=env.CLICKSTACK_OLLAMA_MODEL_DIGEST;
  need(typeof raw==='string'&&raw.length<=2048&&raw===raw.trim(),'CM_OLLAMA_CONFIG_REQUIRED');
  const url=new URL(raw),host=url.hostname.replace(/^\[(.*)\]$/,'$1');
  need(['http:','https:'].includes(url.protocol)&&!url.username&&!url.password&&!url.search&&!url.hash&&url.pathname==='/','CM_OLLAMA_URL');
  const loop=host==='localhost'||host==='::1'||net.isIP(host)===4&&host.startsWith('127.');
  const parts=host.split('.').map(Number),privateIP=net.isIP(host)===4&&(parts[0]===10||parts[0]===172&&parts[1]>=16&&parts[1]<=31||parts[0]===192&&parts[1]===168);
  need(url.protocol==='https:'||loop||privateIP&&env.CLICKSTACK_OLLAMA_ALLOW_PRIVATE_HTTP==='1','CM_OLLAMA_TLS_REQUIRED');
  need(typeof model==='string'&&/^[A-Za-z0-9._:/-]{1,192}$/.test(model)&&typeof digest==='string'&&/^[a-f0-9]{64}$/.test(digest),'CM_OLLAMA_MODEL_PIN');
  return Object.freeze({origin:url.origin,model,digest,dimensions:EMBEDDING_DIMENSIONS,encoder_version:ENCODER_VERSION});
 }catch(error){if(error.message.startsWith('CM_'))throw error;throw new Error('CM_OLLAMA_CONFIG_INVALID');}
}
export function inputText(text){need(typeof text==='string'&&text.length>0&&Buffer.byteLength(text)<=8192&&Buffer.from(text).toString()===text,'CM_EMBED_INPUT_LIMIT');return text;}
export function floatVector(value){
 need(Array.isArray(value)&&value.length===EMBEDDING_DIMENSIONS,'CM_EMBED_VECTOR');
 const result=value.map(v=>{need(typeof v==='number'&&Number.isFinite(v),'CM_EMBED_VECTOR');const f=Math.fround(v);need(Number.isFinite(f)&&Math.abs(f)<=1000,'CM_EMBED_VECTOR');return Object.is(f,-0)?0:f;});
 need(result.reduce((sum,v)=>sum+v*v,0)>0,'CM_EMBED_VECTOR');return result;
}
async function requestJSON(config,route,body){
 const url=new URL(config.origin+route),host=url.hostname.replace(/^\[(.*)\]$/,'$1'),secure=url.protocol==='https:',transport=secure?https:http;
 const encoded=body===undefined?undefined:JSON.stringify(body);need(encoded===undefined||Buffer.byteLength(encoded)<=1048576,'CM_EMBED_INPUT_LIMIT');
 // Separate direct agents never inherit global proxy settings. Explicit TLS
 // options also override NODE_TLS_REJECT_UNAUTHORIZED=0 without mutating env.
 const security=secure?{rejectUnauthorized:true,checkServerIdentity:(_name,cert)=>tls.checkServerIdentity(host,cert)}:{};
 const agent=new transport.Agent({keepAlive:false,proxyEnv:{},...security});
 return new Promise((resolve,reject)=>{
  let request,response,timer,settled=false;
  const finish=(error,value)=>{if(settled)return;settled=true;clearTimeout(timer);request?.destroy();response?.destroy();agent.destroy();
   if(error)reject(new Error(error.message?.startsWith('CM_')?error.message:'CM_OLLAMA_UNAVAILABLE'));else resolve(value);
  };
  try{
   request=transport.request(url,{agent,...security,method:encoded===undefined?'GET':'POST',headers:{accept:'application/json','accept-encoding':'identity',...(encoded===undefined?{}:{'content-type':'application/json','content-length':Buffer.byteLength(encoded)})}},res=>{
    response=res;res.on('error',finish);res.on('aborted',()=>finish(new Error('CM_OLLAMA_UNAVAILABLE')));
    if(res.statusCode!==200){finish(new Error('CM_OLLAMA_HTTP'));return;}
    const maximum=route==='/api/embed'?2097152:1048576,size=res.headers['content-length'];
    if(size!==undefined&&!(typeof size==='string'&&/^\d+$/.test(size)&&Number(size)<=maximum)){finish(new Error('CM_OLLAMA_RESPONSE_LIMIT'));return;}
    const chunks=[];let total=0;
    res.on('data',chunk=>{total+=chunk.length;if(total>maximum){finish(new Error('CM_OLLAMA_RESPONSE_LIMIT'));return;}chunks.push(chunk);});
    res.on('end',()=>{if(settled)return;try{const bytes=Buffer.concat(chunks),text=bytes.toString('utf8');need(Buffer.from(text).equals(bytes),'CM_OLLAMA_RESPONSE');let value;try{value=JSON.parse(text);}catch{throw new Error('CM_OLLAMA_RESPONSE');}finish(null,value);}catch(error){finish(error);}});
   });
   request.on('error',finish);timer=setTimeout(()=>finish(new Error('CM_OLLAMA_TIMEOUT')),30000);request.end(encoded);
  }catch(error){finish(error);}
 });
}
// Alternate request transport is solely for bounded integration/protocol tests.
// Returned JSON remains untrusted data and passes the same protocol checks.
export function createOllama(env=process.env,{request=requestJSON}={}){
 const config=ollamaConfig(env);
 async function status(){
  const version=await request(config,'/api/version'),tags=await request(config,'/api/tags');
  need(version&&typeof version.version==='string'&&/^\d+\.\d+\.\d+(?:[-+][A-Za-z0-9.-]+)?$/.test(version.version)&&version.version.length<=64,'CM_OLLAMA_RESPONSE');
  need(tags&&Array.isArray(tags.models)&&tags.models.length<=512,'CM_OLLAMA_RESPONSE');
  const found=tags.models.filter(m=>m&&m.name===config.model);need(found.length===1,'CM_OLLAMA_MODEL_MISSING');const m=found[0];
  need(m.digest===config.digest&&(!m.model||m.model===config.model)&&!m.remote_host&&!m.remote_model&&m.remote!==true,'CM_OLLAMA_MODEL_CHANGED');
  return {ok:true,model:config.model,model_digest:config.digest,dimensions:config.dimensions,encoder_version:config.encoder_version,ollama_version:version.version,authority:'ADVISORY_ONLY',release_authorized:false};
 }
 async function embed(inputs){
  need(Array.isArray(inputs)&&inputs.length>0&&inputs.length<=512,'CM_EMBED_INPUT_LIMIT');inputs=inputs.map(inputText);const vectors=[];
  for(let offset=0;offset<inputs.length;offset+=16){
   const batch=inputs.slice(offset,offset+16);need(batch.reduce((n,v)=>n+Buffer.byteLength(v),0)<=131072,'CM_EMBED_INPUT_LIMIT');
   await status();const result=await request(config,'/api/embed',{model:config.model,input:batch,truncate:false,keep_alive:'0s'});
   need(result&&result.model===config.model&&Array.isArray(result.embeddings)&&result.embeddings.length===batch.length,'CM_EMBED_RESPONSE');
   const checked=result.embeddings.map(floatVector);await status();vectors.push(...checked);
  }
  return vectors;
 }
 return Object.freeze({profile:Object.freeze({model:config.model,model_digest:config.digest,dimensions:config.dimensions,encoder_version:config.encoder_version}),status,embed});
}
