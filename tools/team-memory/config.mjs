import net from 'node:net';
import tls from 'node:tls';
import {read} from '../../scripts/common.mjs';
export const need=(ok,code)=>{if(!ok)throw new Error(code);};
export function dbCode(error){return /^[A-Z0-9_]{1,48}$/.test(error?.code??'')?error.code:'FAILURE';}
export function clientConfig(env=process.env,admin=false){
 try{
  const value=env[admin?'CLICKSTACK_MEMORY_ADMIN_URL':'CLICKSTACK_MEMORY_DATABASE_URL'];need(typeof value==='string'&&value.length<=16384,'CM_CONFIG_REQUIRED');
  const url=new URL(value);need(['postgres:','postgresql:'].includes(url.protocol)&&!url.search&&!url.hash,'CM_CONFIG_URL');
  const host=url.hostname.replace(/^\[(.*)\]$/,'$1'),port=Number(url.port||5432),user=decodeURIComponent(url.username),password=decodeURIComponent(url.password),database=decodeURIComponent(url.pathname.slice(1));
  need(host&&user&&password&&database&&![host,user,password,database].some(s=>s.includes('\0'))&&Number.isInteger(port)&&port>=1&&port<=65535,'CM_CONFIG_URL');
  const loopback=host==='localhost'||host==='::1'||net.isIP(host)===4&&host.startsWith('127.');
  const ca=env.CLICKSTACK_MEMORY_CA_FILE?read(env.CLICKSTACK_MEMORY_CA_FILE,1048576):undefined;
  const ssl=loopback&&!ca?false:{rejectUnauthorized:true,...(ca?{ca}:{}),...(net.isIP(host)?{}:{servername:host}),checkServerIdentity:(_name,cert)=>tls.checkServerIdentity(host,cert)};
  return{host,port,user,password,database,ssl,options:'-c search_path=pg_catalog',client_encoding:'UTF8',application_name:'clickstack-memory-v1',connectionTimeoutMillis:5000,statement_timeout:5000,query_timeout:7000,lock_timeout:2000,idle_in_transaction_session_timeout:10000,enableChannelBinding:true};
 }catch(error){if(error.message.startsWith('CM_'))throw error;throw new Error('CM_CONFIG_INVALID');}
}
export function projectId(value){need(typeof value==='string'&&/^[A-Za-z0-9._-]{1,96}$/.test(value),'CM_PROJECT_ID');return value;}
export function rootId(value){need(typeof value==='string'&&/^[a-f0-9]{64}$/.test(value),'CM_ROOT_ID');return value;}
