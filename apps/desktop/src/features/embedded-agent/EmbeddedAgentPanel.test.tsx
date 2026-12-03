import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { EmbeddedAgentPanel } from './EmbeddedAgentPanel';
import type { EmbeddedAgentSession, AgentSessionView } from '../../services/embeddedAgentSession';
const checked={state:'checked',version:'0.171.0',path:'/fixture/Codex Program/codex',identity:'shown-fingerprint'};
const metadata={revision:'a'.repeat(48),endpoint:'http://127.0.0.1:12345/v1',model:'invented-model',contextWindow:32768,credentialMode:'keychain'};
const settings={provider:metadata,cleanupPending:0,cleanupError:null};
function setup(configured=true){
 let listener:(view:AgentSessionView)=>void=()=>{};
 const closed:AgentSessionView={status:'closed',closed:true,turnActive:false,turnStatus:'none',failure:null,messages:[]};
 const port={
  subscribe:vi.fn((fn:typeof listener)=>{listener=fn;fn(closed);return ()=>{};}),
  availability:vi.fn(async():Promise<unknown>=>({available:true,installation:checked})),
  chooseInstallation:vi.fn(async():Promise<unknown>=>({status:'cancelled'})),
  provider:vi.fn(async(_request:Record<string,unknown>):Promise<unknown>=>({status:'ok',snapshot:configured?settings:{provider:null,cleanupPending:0,cleanupError:null}})),
  start:vi.fn(async(_revision:string,_installation:string):Promise<unknown>=>{listener({...closed,status:'ready',closed:false});return {status:'starting'};}),
  close:vi.fn(async()=>{listener(closed);}),text:vi.fn(async(_text:string)=>({status:'queued'})),interrupt:vi.fn(async()=>({status:'queued'}))
 };
 const session=port as unknown as EmbeddedAgentSession;
 const emit=(changes:Partial<AgentSessionView>)=>listener({...closed,...changes});
 return {session,port,emit};
}
describe('minimal embedded agent panel',()=>{
 it('does no availability or provider IO until its page is opened',async()=>{
  const {session,port}=setup();const page=render(<EmbeddedAgentPanel session={session} active={false} onReview={()=>{}}/>);
  expect(port.availability).not.toHaveBeenCalled();page.rerender(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  await screen.findByText('Start agent');expect(port.start).not.toHaveBeenCalled();
 });
 it('shows unavailable isolation and never asks for a key',async()=>{
  const {session,port}=setup();port.availability.mockResolvedValueOnce({available:false});
  render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  await screen.findByText('The embedded agent runs only in the SWBPIPE app for Mac.');
  expect(port.provider).not.toHaveBeenCalled();expect(screen.queryByLabelText('Agent API key')).toBeNull();
 });
 it('saves a key only through native custody and never puts it in a conversation',async()=>{
  const {session,port}=setup(false);render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  await screen.findByText('Save a provider and model to begin.');
  fireEvent.change(screen.getByLabelText('Agent endpoint'),{target:{value:metadata.endpoint}});
  fireEvent.change(screen.getByLabelText('Agent model'),{target:{value:metadata.model}});
  fireEvent.change(screen.getByLabelText('Agent context window'),{target:{value:'32768'}});
  fireEvent.change(screen.getByLabelText('Agent authentication'),{target:{value:'replace'}});
  fireEvent.change(screen.getByLabelText('Agent API key'),{target:{value:'invented-fixture-credential'}});
  port.provider.mockResolvedValueOnce({status:'ok',snapshot:settings});
  fireEvent.click(screen.getByText('Save provider'));
  await screen.findByText('Provider saved.');
  expect(port.provider).toHaveBeenLastCalledWith({kind:'provider_save',expected:null,endpoint:metadata.endpoint,model:metadata.model,contextWindow:32768,credentialMode:'replace',key:'invented-fixture-credential'});
  expect(screen.queryByLabelText('Agent API key')).toBeNull();
  fireEvent.click(screen.getByText('Start agent'));await screen.findByText('Ready.');
  fireEvent.change(screen.getByLabelText('Message to agent'),{target:{value:'Read the workspace summary.'}});fireEvent.click(screen.getByText('Send'));
  await waitFor(()=>expect(port.text).toHaveBeenCalledWith('Read the workspace summary.'));
  expect(JSON.stringify(port.text.mock.calls)).not.toContain('invented-fixture-credential');
 });
 it.each(['missing','denied'] as const)('keeps %s as typed recoverable re-entry',async reason=>{
  const {session,port}=setup();port.start.mockResolvedValueOnce({status:'credential_error',error:{reenter_key:{reason}}});
  render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  await screen.findByText('Start agent');fireEvent.click(screen.getByText('Start agent'));
  await screen.findByText(reason==='missing'?'The saved key is missing. Re-enter your key.':'This build cannot use the saved key. Re-enter your key.');
  expect(screen.getByLabelText('Agent authentication')).toHaveValue('replace');expect(screen.getByLabelText('Agent API key')).toHaveValue('');
 });
 it('leaves other keychain errors as errors without switching to re-entry',async()=>{
  const {session,port}=setup();port.start.mockResolvedValueOnce({status:'credential_error',error:{keychain:'unknown'}});
  render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);await screen.findByText('Start agent');fireEvent.click(screen.getByText('Start agent'));
  await screen.findByText('Provider settings could not be used. Check Keychain access and refresh settings.');
  expect(screen.getByLabelText('Agent authentication')).toHaveValue('keep');
 });
 it('names the scripted build\'s Keychain refusal at save, at Start and at cleanup, never as a Keychain fault',async()=>{
  const denial='This scripted test build refuses Keychain use, so saved API keys are unavailable. Save the provider with no API key.';
  const {session,port}=setup();render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);await screen.findByText('Start agent');
  port.start.mockResolvedValueOnce({status:'credential_error',error:{keychain:'smoke_configuration_denied'}});
  fireEvent.click(screen.getByText('Start agent'));await screen.findByText(denial);
  expect(screen.getByLabelText('Agent authentication')).toHaveValue('no_key');
  expect(screen.queryByText(/Check Keychain access|Re-enter your key|Unlock/)).toBeNull();
  fireEvent.change(screen.getByLabelText('Agent authentication'),{target:{value:'replace'}});
  fireEvent.change(screen.getByLabelText('Agent API key'),{target:{value:'invented-fixture-credential'}});
  port.provider.mockResolvedValueOnce({status:'credential_error',error:{keychain:'smoke_configuration_denied'},message:denial});
  fireEvent.click(screen.getByText('Save provider'));
  await waitFor(()=>expect(port.provider).toHaveBeenLastCalledWith(expect.objectContaining({kind:'provider_save',credentialMode:'replace'})));
  await screen.findByText(denial);
  fireEvent.change(screen.getByLabelText('Agent authentication'),{target:{value:'no_key'}});
  port.provider.mockResolvedValueOnce({status:'ok',snapshot:{...settings,cleanupPending:null,cleanupError:'smoke_configuration_denied'}});
  fireEvent.click(screen.getByText('Save provider'));
  await screen.findByText('Provider saved; this scripted test build refuses Keychain use, so credential cleanup did not run.');
 });
 it('requires an entered context window in range and sends no default',async()=>{
  const {session,port}=setup(false);render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  await screen.findByText('Save a provider and model to begin.');
  fireEvent.change(screen.getByLabelText('Agent endpoint'),{target:{value:metadata.endpoint}});
  fireEvent.change(screen.getByLabelText('Agent model'),{target:{value:metadata.model}});
  for(const value of ['8191','131073','32768.5']){
   fireEvent.change(screen.getByLabelText('Agent context window'),{target:{value}});
   fireEvent.submit(screen.getByText('Save provider').closest('form')!);
   await screen.findByText(/context window from 8192 to 131072 tokens/);
  }
  expect(port.provider.mock.calls.filter(([request])=>request.kind==='provider_save')).toHaveLength(0);
 });
 it('shows the saved window and refuses Start for settings saved before the field existed',async()=>{
  const {session,port}=setup();port.provider.mockResolvedValue({status:'ok',snapshot:{...settings,provider:{...metadata,contextWindow:null}}});
  port.start.mockResolvedValueOnce({status:'credential_error',error:'context_window_required'});
  render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  await screen.findByText(/context window not entered/);
  fireEvent.click(screen.getByText('Start agent'));
  await screen.findByText("Enter the model's context window in tokens and save the provider before starting.");
  expect(screen.getByLabelText('Agent context window')).toHaveValue(null);
 });
 it('shows a saved window beside the model',async()=>{
  const {session}=setup();render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  await screen.findByText(/invented-model · 32,768-token context window ·/);
 });
 it('retains the committed save when cleanup standing is unknown',async()=>{
  const {session,port}=setup();render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);await screen.findByText('Start agent');
  fireEvent.click(screen.getByText('Provider settings'));port.provider.mockResolvedValueOnce({status:'ok',snapshot:{...settings,cleanupPending:null,cleanupError:'unknown'}});
  fireEvent.click(screen.getByText('Save provider'));await screen.findByText('Provider saved; credential cleanup status is unavailable.');
  expect(port.provider).toHaveBeenCalledTimes(2);
 });
});

describe('selected Codex installation',()=>{
 it.each([
  [{state:'none'},'No Codex installation is selected. Choose the Codex program on this Mac.',false],
  [checked,'Codex 0.171.0, at /fixture/Codex Program/codex. This installation was checked with this release of SWBPIPE.',true],
  [{...checked,state:'unchecked'},"Codex 0.171.0, at /fixture/Codex Program/codex. This installation was not checked with this release of SWBPIPE, and SWBPIPE has not confirmed that it keeps the agent to SWBPIPE's own tools. That alone does not stop the agent from starting.",true],
  [{...checked,state:'known_bad'},"Unavailable: Codex 0.171.0 does not keep the agent to SWBPIPE's own tools. Choose another version of Codex.",false],
  [{state:'unusable',path:checked.path,reason:'supplier_path_missing'},'Unavailable: SWBPIPE could not identify a Codex program at /fixture/Codex Program/codex. Choose the Codex program again.',false]
 ] as const)('presents the native finding and start decision for %o',async(installation,words,mayStart)=>{
  const {session,port}=setup();
  port.availability.mockResolvedValue({available:true,installation});
  render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  const statement=await screen.findByText(words);
  if(installation.state==='known_bad')expect(screen.getByText(checked.path)).toBeInTheDocument();
  if(installation.state==='unusable')expect(statement.textContent?.endsWith('supplier_path_missing')).toBe(true);
  const start=await screen.findByRole('button',{name:'Start agent'});
  expect(start).toHaveProperty('disabled',!mayStart);
  const reasons:Record<string,string>={none:'Start is unavailable until a Codex program is chosen.',known_bad:'Start is unavailable while this version of Codex is unavailable.',unusable:'Start is unavailable until SWBPIPE can identify the Codex program.'};
  if(!mayStart){
   expect(start).toHaveAccessibleDescription(reasons[installation.state]);
   expect(screen.getByText(reasons[installation.state])).toBeVisible();
  }else expect(start).not.toHaveAttribute('aria-describedby');
  expect(port.start).not.toHaveBeenCalled();
 });

 it('opens the native chooser without a path and leaves a cancelled choice unchanged',async()=>{
  const {session,port}=setup();render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  const choose=await screen.findByRole('button',{name:'Choose…'});
  fireEvent.click(choose);await waitFor(()=>expect(choose).toBeEnabled());
  expect(port.chooseInstallation).toHaveBeenCalledWith();
  const start=screen.getByRole('button',{name:'Start agent'});
  fireEvent.click(start);await screen.findByText('Ready.');
  expect(port.start).toHaveBeenCalledWith(metadata.revision,checked.identity);
  expect(choose).toBeDisabled();
 });

 it('uses the stored selection returned by a read when the chooser reply is lost, without repeating the write',async()=>{
  const {session,port}=setup();
  port.availability.mockResolvedValueOnce({available:true,installation:{state:'none'}})
    .mockResolvedValue({available:true,installation:checked});
  port.chooseInstallation.mockRejectedValueOnce(new Error('reply lost'));
  render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  await screen.findByText(/No Codex installation is selected/);
  fireEvent.click(screen.getByRole('button',{name:'Choose…'}));
  await screen.findByText(/This installation was checked/);
  expect(port.availability).toHaveBeenCalledTimes(2);expect(port.chooseInstallation).toHaveBeenCalledTimes(1);
 });

 it('disables Start when the selection cannot be read and recovers it through Refresh',async()=>{
  const {session,port}=setup();port.availability.mockRejectedValueOnce(new Error('read failed'));
  render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  await screen.findByText(/Selection not confirmed/);
  const start=screen.getByRole('button',{name:'Start agent'});expect(start).toBeDisabled();
  expect(start).toHaveAccessibleDescription('Start is unavailable until the Codex selection is confirmed.');
  fireEvent.click(screen.getByRole('button',{name:'Refresh'}));
  await screen.findByText(/This installation was checked/);
  expect(await screen.findByText('Start agent')).toBeEnabled();expect(port.chooseInstallation).not.toHaveBeenCalled();
 });

 it('preserves the native raw-body refusal and offers no impossible retry',async()=>{
  const {session,port}=setup();
  const refusal='INVALID_REQUEST: INGRESS-RAW-BODY-REQUIRED: send raw UTF-8 JSON bytes.';
  port.chooseInstallation.mockRejectedValueOnce(new Error(refusal));
  render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  fireEvent.click(await screen.findByRole('button',{name:'Choose…'}));await screen.findByText(refusal);
  expect(screen.queryByRole('button',{name:/Refresh|Choose/})).toBeNull();
  expect(port.availability).toHaveBeenCalledTimes(1);
 });

 it('shows the installation again when Start reports it changed without a status',async()=>{
  const {session,port}=setup();const replacement={...checked,state:'unchecked',version:'0.172.0',identity:'new-ticket'};
  port.start.mockResolvedValueOnce({status:'installation_changed'});
  render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  const start=await screen.findByRole('button',{name:'Start agent'});
  port.availability.mockResolvedValueOnce({available:true,installation:replacement});
  fireEvent.click(start);
  await screen.findByText(/Not started: the Codex program/);
  expect(screen.getByText(/This installation was not checked/)).toHaveTextContent('0.172.0');
  expect(port.availability).toHaveBeenCalledTimes(2);
  fireEvent.click(start);await screen.findByText('Ready.');
  expect(port.start).toHaveBeenLastCalledWith(metadata.revision,replacement.identity);
 });
 it('requires another explicit Start after an update changes the observed executable',async()=>{
  const {session,port}=setup();const replacement={...checked,state:'unchecked',version:'0.172.0',identity:'new-ticket'};
  port.start.mockResolvedValueOnce({status:'installation_changed',installation:replacement});
  render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
  const start=await screen.findByRole('button',{name:'Start agent'});fireEvent.click(start);
  await screen.findByText(/Not started: the Codex program/);
  const status=screen.getByText(/This installation was not checked/);
  expect(status).toHaveTextContent('0.172.0');expect(status.textContent?.endsWith('installation_changed')).toBe(true);
  expect(port.start).toHaveBeenCalledTimes(1);expect(port.start).toHaveBeenLastCalledWith(metadata.revision,checked.identity);
  fireEvent.click(start);await screen.findByText('Ready.');
  expect(port.start).toHaveBeenLastCalledWith(metadata.revision,replacement.identity);
 });
});

it.each([
 ['supplier_interpreter_required',`the program at ${checked.path} needs another program to run, which SWBPIPE does not allow yet. Choose the Codex program itself.`],
 ['supplier_identity_unavailable',`SWBPIPE could not confirm that the program it would start is the one selected at ${checked.path}. Choose the Codex program again.`]
])('distinguishes an initial %s from a refusal after the person presses Start',async(reason,words)=>{
 const {session,port}=setup();
 port.availability.mockResolvedValueOnce({available:true,installation:{state:'unusable',path:checked.path,reason}});
 port.chooseInstallation.mockResolvedValueOnce({available:true,installation:checked});
 port.start.mockResolvedValueOnce({status:'installation_refused',installation:checked,reason});
 render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
 const first=await screen.findByText(`Unavailable: ${words}`);expect(first.textContent).toContain(reason);
 fireEvent.click(screen.getByRole('button',{name:'Choose…'}));
 await screen.findByText(/This installation was checked/);
 fireEvent.click(screen.getByRole('button',{name:'Start agent'}));
 await screen.findByText(`Not started: ${words}`);
 expect(screen.getByText(/This installation was checked/).textContent?.endsWith(reason)).toBe(true);
});
it('keeps an ordinary launch refusal separate from a changed installation',async()=>{
 const {session,port}=setup();const reason='supplier_version_timeout';
 port.start.mockResolvedValueOnce({status:'installation_refused',installation:checked,reason});
 render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
 fireEvent.click(await screen.findByText('Start agent'));
 await screen.findByText(`Not started: SWBPIPE could not start the Codex program at ${checked.path}. Start the agent again; if this returns, choose the Codex program again.`);
 expect(screen.queryByText(/changed after its status was shown/)).toBeNull();
 expect(screen.getByText(/This installation was checked/).textContent?.endsWith(reason)).toBe(true);
});
it.each([
 ['checked',checked],
 ['unchecked',{...checked,state:'unchecked'}],
 ['known_bad',{state:'known_bad',path:checked.path,version:'0.160.0'}],
 ['unusable',{state:'unusable',path:checked.path,reason:'supplier_path_missing'}],
])('states that the person selected a %s installation, apart from its check result',async(_state,installation)=>{
 const {session,port}=setup();port.availability.mockResolvedValue({available:true,installation});
 render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
 const origin=await screen.findByText('You selected this installation.');
 expect(screen.getAllByRole('status').some(status=>status.contains(origin))).toBe(false);
});
it('states no origin when no installation is selected',async()=>{
 const {session,port}=setup();port.availability.mockResolvedValue({available:true,installation:{state:'none'}});
 render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
 await screen.findByText(/No Codex installation is selected/);
 expect(screen.queryByText('You selected this installation.')).toBeNull();
});
it('reports why the host ended the session for remote control or a tool outside the catalog',async()=>{
 const {session,emit}=setup();
 render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
 await screen.findByText('Start agent');
 act(()=>emit({failure:'supplier_remote_control'}));
 expect(screen.getByRole('alert')).toHaveTextContent('Agent stopped: Codex did not report that remote control is off. If this happens again, choose another Codex installation. supplier_remote_control');
 act(()=>emit({failure:'supplier_tool_report'}));
 expect(screen.getByRole('alert')).toHaveTextContent('Agent stopped: Codex named a tool that SWBPIPE does not offer. If this happens again, choose another Codex installation. supplier_tool_report');
 act(()=>emit({failure:'supplier_request_too_large'}));
 expect(screen.getByRole('alert')).toHaveTextContent('Agent stopped: Codex sent a request larger than SWBPIPE accepts. Ask for the change in smaller parts. supplier_request_too_large');
 act(()=>emit({failure:'supplier_tool_unrecognised'}));
 expect(screen.getByRole('alert')).toHaveTextContent('Agent stopped: Codex reported tool activity that SWBPIPE does not recognise. If this happens again, choose another Codex installation. supplier_tool_unrecognised');
});
it('reports the reason when the relay stopped an unexpected tool offer',async()=>{
 const {session,emit}=setup();
 render(<EmbeddedAgentPanel session={session} active onReview={()=>{}}/>);
 await screen.findByText('Start agent');
 act(()=>emit({failure:'supplier_tool_offer_mismatch'}));
 expect(screen.getByRole('alert')).toHaveTextContent("Agent stopped: the tools Codex offered the model did not match SWBPIPE's catalog. If this happens again, choose another Codex installation. supplier_tool_offer_mismatch");
});
