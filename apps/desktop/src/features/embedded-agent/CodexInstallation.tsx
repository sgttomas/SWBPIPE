import { useCallback, useEffect, useId, useRef, useState } from 'react';
import type { EmbeddedAgentSession } from '../../services/embeddedAgentSession';
import { nativeFailureText } from '../../services/nativeIngress';
import { isRawBodyRefusal } from '../workspace/outcomeWords';

type Installation =
 | { state:'none' }
 | { state:'checked'|'unchecked'; path:string; version:string; identity:string }
 | { state:'known_bad'; path:string; version:string; reason?:string }
 | { state:'unusable'; path:string; reason?:string };
export type StartRefusal = {state:'installation_changed'|'installation_refused';path:string;reason?:string};
type Availability =
 | { state:'loading'|'desktop_only'|'unconfirmed' }
 | { state:'ingress_refused'; message:string }
 | { state:'loaded'; installation:Installation };
const object=(v:unknown):v is Record<string,unknown>=>v!==null&&typeof v==='object'&&!Array.isArray(v);
const string=(v:unknown):v is string=>typeof v==='string'&&v.length>0;

function decode(value:unknown):Installation {
 if(object(value)){
  if(value.state==='none')return {state:'none'};
  const {state,path,version,identity,reason}=value;
  if(string(path)&&(reason===undefined||reason===null||string(reason))){
   if((state==='checked'||state==='unchecked')&&string(version)&&string(identity))return {state,path,version,identity};
   if(state==='known_bad'&&string(version))return {state,path,version,...(reason?{reason}:{})};
   if(state==='unusable')return {state,path,...(reason?{reason}:{})};
  }
 }
 throw new Error('Invalid Codex installation status');
}

function readAvailability(result:unknown):Availability {
 if(object(result)&&result.available===false)return {state:'desktop_only'};
 if(object(result)&&result.available===true)return {state:'loaded',installation:decode(result.installation)};
 throw new Error('Invalid Codex availability');
}

function failed(error:unknown):Availability {
 const message=error instanceof Error?error.message:nativeFailureText(error);
 return isRawBodyRefusal(message)?{state:'ingress_refused',message}:{state:'unconfirmed'};
}

export function useCodexInstallation(session:EmbeddedAgentSession,active:boolean,closed:boolean){
 const [status,setStatus]=useState<Availability>({state:'loading'});
 const sequence=useRef(0);
 const loadedFor=useRef<EmbeddedAgentSession|null>(null),rawRefused=useRef(false);
 const adopt=useCallback((next:Availability)=>{
  loadedFor.current=next.state==='loaded'?session:null;
  if(next.state==='ingress_refused')rawRefused.current=true;
  setStatus(next);
 },[session]);
 const refresh=useCallback(async()=>{
  if(rawRefused.current)return;
  const order=++sequence.current;
  try{
   const result=readAvailability(await session.availability());
   if(sequence.current===order)adopt(result);
  }catch(error){if(sequence.current===order)adopt(failed(error));}
 },[session,adopt]);
 useEffect(()=>{
  // Keep the shown launch identity throughout its session. A panel mounted mid-session
  // reads the running identity from the host; the next close rechecks the disk.
  if(active&&(closed||loadedFor.current!==session))void refresh();
  return ()=>{sequence.current++;};
 },[active,closed,session,refresh]);
 const choose=async()=>{
  const order=++sequence.current;
  try{
   const reply=await session.chooseInstallation();
   if(sequence.current!==order||object(reply)&&reply.status==='cancelled')return;
   adopt(readAvailability(reply));
  }catch(error){
   if(sequence.current!==order)return;
   const result=failed(error);
   if(result.state==='ingress_refused'){adopt(result);return;}
   // The selection could have been saved before the response was lost. Never resubmit the write.
   await refresh();
  }
 };
 const changed=(value:unknown)=>{
  sequence.current++;
  try{adopt({state:'loaded',installation:decode(value)});return true;}
  catch{adopt({state:'unconfirmed'});return false;}
 };
 const terminal=(error:unknown)=>{
  const result=failed(error);
  if(result.state!=='ingress_refused')return false;
  sequence.current++;adopt(result);return true;
 };
 return {status,choose,refresh,changed,terminal};
}

function sourceRefusal(path:string,reason:string|undefined,lead:'Unavailable'|'Not started'):string|null {
 if(reason==='supplier_interpreter_required')return `${lead}: the program at ${path} needs another program to run, which SWBPIPE does not allow yet. Choose the Codex program itself.`;
 if(reason==='supplier_identity_unavailable')return `${lead}: SWBPIPE could not confirm that the program it would start is the one selected at ${path}. Choose the Codex program again.`;
 return null;
}

function startRefusalText(refusal:StartRefusal):string {
 if(refusal.state==='installation_changed')return `Not started: the Codex program at ${refusal.path} changed after its status was shown. Its status has been read again.`;
 return sourceRefusal(refusal.path,refusal.reason,'Not started')??
  `Not started: SWBPIPE could not start the Codex program at ${refusal.path}. Start the agent again; if this returns, choose the Codex program again.`;
}

const startReasons:Partial<Record<Availability['state']|Installation['state'],string>>={
 none:'Start is unavailable until a Codex program is chosen.',
 known_bad:'Start is unavailable while this version of Codex is unavailable.',
 unusable:'Start is unavailable until SWBPIPE can identify the Codex program.',
 unconfirmed:'Start is unavailable until the Codex selection is confirmed.',
};

/** Keep the reason visible next to its disabled control and available to assistive technology. */
export function StartAgentButton({status,disabled,onClick}:{status:Availability;disabled?:boolean;onClick?:()=>void}){
 const descriptionId=useId();
 const state=status.state==='loaded'?status.installation.state:status.state;
 const reason=startReasons[state];
 return <>
  {reason?<p id={descriptionId}>{reason}</p>:null}
  <button type="button" disabled={disabled||!!reason} aria-describedby={reason?descriptionId:undefined} onClick={onClick}>Start agent</button>
 </>;
}

export function CodexInstallation({status,choose,refresh,disabled,refusal}:{
 status:Availability; choose:()=>void; refresh:()=>void; disabled:boolean; refusal:StartRefusal|null;
}){
 if(status.state==='ingress_refused')return <p role="alert">{status.message}</p>;
 if(status.state==='unconfirmed')return <div>
  <p role="status">Selection not confirmed: SWBPIPE could not read which Codex program is selected. Use Refresh to read it again, or choose the program again.</p>
  <StartAgentButton status={status} disabled/>{' '}
  <button type="button" onClick={refresh} disabled={disabled}>Refresh</button>{' '}
  <button type="button" onClick={choose} disabled={disabled}>Choose…</button>
 </div>;
 if(status.state!=='loaded')return null;
 const i=status.installation;
 let text:string;
 switch(i.state){
  case 'none':text='No Codex installation is selected. Choose the Codex program on this Mac.';break;
  case 'checked':text=`Codex ${i.version}, at ${i.path}. This installation was checked with this release of SWBPIPE.`;break;
  case 'unchecked':text=`Codex ${i.version}, at ${i.path}. This installation was not checked with this release of SWBPIPE, and SWBPIPE has not confirmed that it keeps the agent to SWBPIPE's own tools. That alone does not stop the agent from starting.`;break;
  case 'known_bad':text=`Unavailable: Codex ${i.version} does not keep the agent to SWBPIPE's own tools. Choose another version of Codex.`;break;
  case 'unusable':text=sourceRefusal(i.path,i.reason,'Unavailable')??`Unavailable: SWBPIPE could not identify a Codex program at ${i.path}. Choose the Codex program again.`;break;
 }
 const code=refusal?.reason??refusal?.state;
 return <div role="group" aria-label="Codex installation" style={{overflowWrap:'anywhere',whiteSpace:'pre-wrap'}}>
  {refusal?<p role="status">{startRefusalText(refusal)}</p>:null}
  {i.state==='known_bad'?<p>{i.path}</p>:null}
  {i.state==='none'?null:<p>You selected this installation.</p>}
  <p role="status">{text}{'reason' in i&&i.reason&&i.reason!==code?<> <code>{i.reason}</code></>:null}{code?<> <code>{code}</code></>:null}</p>
  <button type="button" onClick={choose} disabled={disabled}>Choose…</button>
 </div>;
}
