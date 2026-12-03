// Every ending the host states reaches the person: the real panel over the real session, whose
// scheduled poll updates the basis before it reads Poll. A host that refuses that update once the
// session has ended (as main's did) and one that answers it must both leave the reason shown.
import { render, screen, fireEvent } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { EmbeddedAgentPanel } from './EmbeddedAgentPanel';
import { EmbeddedAgentSession, type WorkspaceExecution } from '../../services/embeddedAgentSession';
import type { ModelHashEvidence, PreviewModel } from '../../types';

const hash={algorithm:'sha256',canonicalization:'rfc8785_jcs',payload_scope:'model_payload',payload_ref:'invented',value:`sha256:${'a'.repeat(64)}`,hash_status:'computed_local_preview'} as ModelHashEvidence;
const model={schema_version:'0.9.0',project:{id:'invented',units:{length:'m'}},nodes:[]} as unknown as PreviewModel;
const installation={state:'unchecked',version:'0.171.0',path:'/fixture/codex',identity:'shown-ticket'};
const provider={revision:'a'.repeat(48),endpoint:'http://127.0.0.1:12345/v1',model:'invented-model',contextWindow:32768,credentialMode:'keychain'};
const ENDINGS:[string,string][]=[
 ['supplier_remote_control','Agent stopped: Codex did not report that remote control is off. If this happens again, choose another Codex installation. supplier_remote_control'],
 ['supplier_tool_report','Agent stopped: Codex named a tool that SWBPIPE does not offer. If this happens again, choose another Codex installation. supplier_tool_report'],
 ['supplier_tool_unrecognised','Agent stopped: Codex reported tool activity that SWBPIPE does not recognise. If this happens again, choose another Codex installation. supplier_tool_unrecognised'],
 ['supplier_request_too_large','Agent stopped: Codex sent a request larger than SWBPIPE accepts. Ask for the change in smaller parts. supplier_request_too_large'],
 ['supplier_tool_offer_mismatch',"Agent stopped: the tools Codex offered the model did not match SWBPIPE's catalog. If this happens again, choose another Codex installation. supplier_tool_offer_mismatch"],
 ['protocol','The agent protocol session ended with an error.'],
];
afterEach(()=>{vi.useRealTimers();});

function host(failure:string,refusesClosedBasis:boolean){
 let ended=false;
 const kinds:string[]=[];
 const invoke=vi.fn(async(request:Record<string,unknown>):Promise<unknown>=>{
  kinds.push(String(request.kind));
  switch(request.kind){
   case 'availability':return {available:true,installation};
   case 'provider_snapshot':return {status:'ok',snapshot:{provider,cleanupPending:0,cleanupError:null}};
   case 'register':return {workspaceHandle:'workspace-invented',applicationGeneration:1,modelRevision:1,ownerCapability:'owner-capability'};
   case 'start':return {status:'starting'};
   case 'basis':
    if(ended&&refusesClosedBasis)throw new Error('INVALID_REQUEST: the workspace is closed');
    return ended?{updated:false,closed:true}:{updated:true};
   case 'poll':return ended
    ?{status:'stopped',notices:[],messages:[],closed:true,rejection:null,failure,turnActive:false,turnId:null,turnStatus:'none'}
    :{status:'ready',notices:[],messages:[],closed:false,rejection:null,failure:null,turnActive:false,turnId:null,turnStatus:'none'};
   case 'close':return {status:'stopping'};
   default:return {};
  }
 });
 return {invoke,kinds,end:()=>{ended=true;}};
}

for(const refusesClosedBasis of [true,false]){
 it.each(ENDINGS)(`shows the reason for %s when the host ${refusesClosedBasis?'refuses':'answers'} the basis update after the end`,async(failure,sentence)=>{
  const h=host(failure,refusesClosedBasis);
  const owner={snapshot:()=>({model,hash,revision:1,generation:1,result:null,standing:null})} as unknown as WorkspaceExecution;
  const session=new EmbeddedAgentSession(owner,h.invoke);
  render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  fireEvent.click(await screen.findByRole('button',{name:'Start agent'}));
  await screen.findByText('Ready.');
  h.end();
  const alert=await screen.findByRole('alert',{},{timeout:2000});
  expect(alert).toHaveTextContent(sentence);
  // The ending was read from Poll after the basis update, whatever the host said to that update.
  const last=h.kinds.lastIndexOf('poll');
  expect(last).toBeGreaterThan(h.kinds.lastIndexOf('basis'));
  await session.close();
 });
}
