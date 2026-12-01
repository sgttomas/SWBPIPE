import {act,fireEvent,render,screen,waitFor} from '@testing-library/react';
import {afterEach,it,expect,vi} from 'vitest';
import {invoke} from '@tauri-apps/api/core';
import {buildCurrentSessionInputManifest} from '../../services/inputManifestService';
import {awaitPreviewMechanicsJob,buildAnalysisRunPreview,disposeDeliveredMechanicsResult,loadBundledMechanicsReference,loadNativeFullResult,readNativeFreshResult,runPreviewMechanics,startPreviewMechanicsJob} from '../../services/previewService';
import {buildCurrentResultExport,resultDigest} from './resultExportAdapter';
import {ResultExportPanel} from './ResultExportPanel';
import {createNativeMechanicsReplay,nativeMechanicsReplayPair} from '../../test/nativeMechanicsReplay';
import {ingressArgs} from '../../test/nativeIngress';
import {WorkspaceSessionProvider} from '../workspace/WorkspaceSessionContext';
import type {WorkspaceSession} from '../workspace/workspaceSession';
vi.mock('@tauri-apps/api/core',()=>({invoke:vi.fn()}));
// The builder, passed through: a test may hold a build before it starts (`gates`, one per build
// in order) or act once it has returned its document (`after`); `resolved` counts the builds that
// returned a document.
const build=vi.hoisted(()=>({gates:[] as Promise<void>[],after:null as null|(()=>void),resolved:0}));
vi.mock('./resultExportAdapter',async importOriginal=>{
 const actual=await importOriginal<typeof import('./resultExportAdapter')>();
 return {...actual,buildCurrentResultExport:async(...args:Parameters<typeof actual.buildCurrentResultExport>)=>{
  const gate=build.gates.shift();if(gate)await gate;
  const doc=await actual.buildCurrentResultExport(...args);build.resolved+=1;build.after?.();return doc;
 }};
});
afterEach(()=>{delete (window as any).__TAURI_INTERNALS__;vi.mocked(invoke).mockReset();build.gates=[];build.after=null;build.resolved=0;});

// Scoped IPC simulation of a genuine supported input/output pair, not a native
// product witness. Registration goes through the production invocation path.
// B7b: the exportable pair is preview-physics-2's; the exact route's pressure-2 (the
// v3 twin of the retired physics-1) is recorded but has no desktop export.
const IDLE='Run mechanics preview with valid Current input proof to assemble a local result JSON for review.';
const ASSEMBLING='Assembling the local result JSON for this result.';
const HELD_NOT_ELIGIBLE='This result is not offered as a local result JSON: it has no numerical standing eligible for export. Results shows its standing.';
const HELD_NOT_CURRENT='This result is not offered as a local result JSON: the export takes only a Current result, solved in this session from the model as it now is. Run mechanics to make one.';
const NOT_OFFERED='The local result JSON is not offered: this result is not admitted for export, or its model, its values or the records of its run changed after this export began. Run mechanics again.';
const line=()=>screen.getByTestId('result-export-empty');
/** What the line states, by its attributes and its words. */
const stated=()=>({state:line().getAttribute('data-state'),held:line().getAttribute('data-held'),text:line().textContent});
function gate(){let open!:()=>void;build.gates.push(new Promise<void>(resolve=>{open=resolve;}));return ()=>open();}

async function currentProps(){
 const {model}=nativeMechanicsReplayPair('sparse_interactive',{profile:'preview'});
 (window as any).__TAURI_INTERNALS__={};
 vi.mocked(invoke).mockImplementation(createNativeMechanicsReplay({profile:'preview'}).invoke);
 const result=await runPreviewMechanics(model);
 const inputManifest=await buildCurrentSessionInputManifest({model,solver:{solver_name:result.producer!.component_name,solver_version:result.producer!.component_version,solver_build_ref:'open_pipe_stress_product_physics@0.2.0',solver_mode:'sparse_interactive',settings:{}},active_rule_packs:[],external_assets:[]});
 const analysisRun=await buildAnalysisRunPreview(result,{inputManifest});
 vi.mocked(invoke).mockReset();
 return {model,result,analysisRun,inputManifest};
}

it('only exposes invocation-bound JSON and invalidates it on same-id edit',async()=>{
 const props=await currentProps(),view=render(<ResultExportPanel {...props}/>);
 const button=await screen.findByTestId('result-export-link');expect(button).toBeDisabled();
 fireEvent.click(screen.getByTestId('result-export-link-local-private-intent'));expect(button).toBeEnabled();
 expect(button).not.toHaveAttribute('href');
 const packet=await buildCurrentResultExport(props);expect(packet.schema_version).toBe('0.3.0');
 expect(packet.export_format_status.additional_formats).toBe('TBD');
 const payload=structuredClone(packet);delete payload.result_envelope.reproducibility.derivative_hash;
 expect(packet.result_envelope.reproducibility.derivative_hash.value).toBe(await resultDigest(payload));
 const changed=structuredClone(props.model);(changed as any).unknown_metadata='edited';
 view.rerender(<ResultExportPanel {...props} model={changed}/>);expect(screen.queryByTestId('result-export-link')).toBeNull();
 await waitFor(()=>expect(screen.getByTestId('result-export-empty').textContent).toContain('MISMATCH'));
});

it('native save sends exact serialized bytes and suppresses a stale edit completion',async()=>{
 const props=await currentProps();const originalHref=`data:application/json;charset=utf-8,${encodeURIComponent(JSON.stringify(await buildCurrentResultExport(props)))}`;
 const view=render(<ResultExportPanel {...props}/>);
 await screen.findByTestId('result-export-link');fireEvent.click(screen.getByTestId('result-export-link-local-private-intent'));
 const button=screen.getByTestId('result-export-link');expect(button.tagName).toBe('BUTTON');expect(button).not.toHaveAttribute('href');expect(button).not.toHaveAttribute('download');
 let finish!:(value:unknown)=>void;vi.mocked(invoke).mockImplementation((()=>new Promise<unknown>(resolve=>{finish=resolve;})) as typeof invoke);fireEvent.click(button);
 expect(invoke).toHaveBeenCalledTimes(1);const request=ingressArgs(vi.mocked(invoke).mock.calls[0]).request as any;
 expect(request.href).toBe(originalHref);expect(request.file_name).toMatch(/^openpipestress-preview-results-.*\.json$/);expect(request.screening.exact_payload_match).toBe(true);
 const doc=JSON.parse(decodeURIComponent(request.href.slice(request.href.indexOf(',')+1)));expect(doc.schema_version).toBe('0.3.0');expect(doc.result_envelope.model_ref.ref_id).toBe(props.model.project.id);expect(doc.result_envelope.run_ref.ref_id).toBe(props.result.run_id);expect(doc.result_envelope.row_accounting.map((row:any)=>row.source_result_id)).toEqual(props.result.results.map(row=>row.id));
 const payload=structuredClone(doc);delete payload.result_envelope.reproducibility.derivative_hash;expect(doc.result_envelope.reproducibility.derivative_hash.value).toBe(await resultDigest(payload));
 const changed=structuredClone(props.model);(changed as any).unknown_metadata='same-id edited';view.rerender(<ResultExportPanel {...props} model={changed}/>);expect(screen.queryByTestId('result-export-link')).toBeNull();
 await act(async()=>{finish({outcome:'saved',file_name:request.file_name,byte_count:123,replaced_existing:false,durability:'not_guaranteed',path_containment:'best_effort_non_adversarial'});});expect(screen.queryByTestId('result-export-link-native-save-status')).toBeNull();await waitFor(()=>expect(screen.getByTestId('result-export-empty')).toHaveTextContent('MISMATCH'));
});
it('Historical or absent Current manifest cannot expose native save or publish an earlier completion',async()=>{
 const props=await currentProps();const view=render(<ResultExportPanel {...props}/>);await screen.findByTestId('result-export-link');fireEvent.click(screen.getByTestId('result-export-link-local-private-intent'));
 let finish!:(value:unknown)=>void;vi.mocked(invoke).mockImplementation((()=>new Promise<unknown>(resolve=>{finish=resolve;})) as typeof invoke);fireEvent.click(screen.getByTestId('result-export-link'));const request=ingressArgs(vi.mocked(invoke).mock.calls[0]).request as any;
 view.rerender(<ResultExportPanel {...props} inputManifest={null}/>);expect(screen.queryByTestId('result-export-link')).toBeNull();await act(async()=>{finish({outcome:'saved',file_name:request.file_name,byte_count:123,replaced_existing:false,durability:'not_guaranteed',path_containment:'best_effort_non_adversarial'});});await waitFor(()=>expect(screen.getByTestId('result-export-empty')).toHaveTextContent('CURRENT_INPUT_MANIFEST_UNAVAILABLE'));expect(screen.queryByRole('button',{name:'Local result JSON'})).toBeNull();expect(screen.queryByTestId('result-export-link-native-save-status')).toBeNull();
});
it('a bundled record stays unavailable even with a correctly bound reference analysis',async()=>{
 const {model,source:result}=await loadBundledMechanicsReference();
 const inputManifest=await buildCurrentSessionInputManifest({model,solver:{solver_name:result.producer!.component_name,solver_version:result.producer!.component_version,solver_build_ref:'reference-only',solver_mode:'sparse_interactive',settings:{}},active_rule_packs:[],external_assets:[]});
 const analysisRun=await buildAnalysisRunPreview(result,{inputManifest});
 render(<ResultExportPanel model={model} result={result} analysisRun={analysisRun} inputManifest={inputManifest}/>);
 // The bundled reference is the demo's preview-physics-2 output: its numerical evidence passes
 // (its nonlinear cases are confirmed),
 // so the invocation gate refuses it (no native solve produced it).
 await waitFor(()=>expect(screen.getByTestId('result-export-empty')).toHaveTextContent('CURRENT_NATIVE_INVOCATION_REQUIRED'));
 expect(line()).toHaveAttribute('data-state','refused');
 expect(screen.queryByTestId('result-export-link')).toBeNull();
});

it.each(['source','model','analysis','manifest','mode'] as const)('rejects an in-place %s edit at native save activation',async change=>{
 const props=await currentProps(),view=render(<ResultExportPanel {...props}/>);
 await screen.findByTestId('result-export-link');fireEvent.click(screen.getByTestId('result-export-link-local-private-intent'));
 const button=screen.getByTestId('result-export-link');await waitFor(()=>expect(button).toBeEnabled());
 if(change==='source')props.result.results[0].value+=1;
 else if(change==='model')props.model.project.name+=' changed';
 else if(change==='analysis')props.analysisRun.analysis_run.run_name+=' changed';
 else if(change==='manifest')props.inputManifest.manifest.model_basis.model_payload.project.name+=' changed';
 else props.inputManifest.manifest.solver_basis.solver_mode='dense_scrutiny';
 expect(fireEvent.click(button)).toBe(false);expect(invoke).not.toHaveBeenCalled();
 expect(view.queryByTestId('result-export-link')).toBeNull();
 // The link withdrawn at the click: the build had settled and published; nothing is offered now.
 expect(stated()).toEqual({state:'not_offered',held:null,text:NOT_OFFERED});
});

/* The line in the link's place states which of its five states it is in (data-state), and the
 * session's reason for a held result (data-held). */
it('given no result outside a session, the line states idle with its sentence',()=>{
 const {model}=nativeMechanicsReplayPair('sparse_interactive',{profile:'preview'});
 render(<ResultExportPanel model={model} result={null} analysisRun={null}/>);
 expect(stated()).toEqual({state:'idle',held:null,text:IDLE});
 expect(line()).toHaveAttribute('role','status');
});

it.each([
 ['no result and no historical run in the session','idle',null,IDLE,{result:null,currentSolvedResult:null,numericallyEligible:false,historicalRun:null}],
 ['a result whose numerical standing is not eligible','held','not_eligible',HELD_NOT_ELIGIBLE,{result:{},currentSolvedResult:null,numericallyEligible:false,historicalRun:null}],
 ['a result at eligible standing that is not Current','held','not_current',HELD_NOT_CURRENT,{result:{},currentSolvedResult:null,numericallyEligible:true,historicalRun:null}],
 ['no result and a historical run shown, whatever the standing read','held','not_current',HELD_NOT_CURRENT,{result:null,currentSolvedResult:null,numericallyEligible:false,historicalRun:{}}],
] as const)('given no result, with %s in the session, the line states %s (%s)',(_name,state,held,text,results)=>{
 const {model}=nativeMechanicsReplayPair('sparse_interactive',{profile:'preview'});
 const session={results} as unknown as WorkspaceSession;
 render(<WorkspaceSessionProvider session={session}><ResultExportPanel model={model} result={null} analysisRun={null}/></WorkspaceSessionProvider>);
 expect(stated()).toEqual({state,held,text});
});

it('while its build is pending the line states assembling, and gives way to the link',async()=>{
 const props=await currentProps();render(<ResultExportPanel {...props}/>);
 expect(stated()).toEqual({state:'assembling',held:null,text:ASSEMBLING});
 expect(line()).toHaveAttribute('role','status');
 await screen.findByTestId('result-export-link');
 expect(screen.queryByTestId('result-export-empty')).toBeNull();
});

it('the same props rendered again keep the line assembling, and then the link',async()=>{
 const props=await currentProps(),open=gate(),view=render(<ResultExportPanel {...props}/>);
 view.rerender(<ResultExportPanel {...props}/>);view.rerender(<ResultExportPanel {...props}/>);
 await act(async()=>{});
 expect(stated()).toEqual({state:'assembling',held:null,text:ASSEMBLING});
 open();
 await screen.findByTestId('result-export-link');
 view.rerender(<ResultExportPanel {...props}/>);
 expect(screen.getByTestId('result-export-link')).toBeTruthy();
});

it('a model replaced while its build is pending: the new props state assembling and are then refused with the mismatch finding, and the old build settling later states nothing',async()=>{
 const props=await currentProps(),open=gate(),view=render(<ResultExportPanel {...props}/>);
 const changed=structuredClone(props.model);(changed as any).unknown_metadata='replaced';
 view.rerender(<ResultExportPanel {...props} model={changed}/>);
 expect(stated().state).toBe('assembling');
 await waitFor(()=>expect(stated().state).toBe('refused'));
 const refused=stated();expect(refused.text).toContain('MISMATCH');
 // The first build, for the props replaced (its model unchanged), now runs and returns its
 // document: it is seen to return, and publishes nothing.
 expect(build.resolved).toBe(0);
 await act(async()=>{open();});
 await waitFor(()=>expect(build.resolved).toBe(1));
 await act(async()=>{});
 expect(stated()).toEqual(refused);
 expect(screen.queryByTestId('result-export-link')).toBeNull();
});

it('a result replaced by another solve while its build is pending: the new one is assembled and offered, and the old build, seen to return its document, changes nothing',async()=>{
 const first=await currentProps(),second=await currentProps(),open=gate();
 const view=render(<ResultExportPanel {...first}/>);
 expect(stated().state).toBe('assembling');
 view.rerender(<ResultExportPanel {...second}/>);
 expect(stated()).toEqual({state:'assembling',held:null,text:ASSEMBLING});
 const link=await screen.findByTestId('result-export-link');
 expect(build.resolved).toBe(1);
 // The first build, for the result replaced, now runs and returns its document.
 await act(async()=>{open();});
 await waitFor(()=>expect(build.resolved).toBe(2));
 await act(async()=>{});
 expect(screen.getByTestId('result-export-link')).toBe(link);
 expect(screen.getByTestId('result-export-state-binding').textContent).toContain(second.result.run_id);
 expect(screen.queryByTestId('result-export-empty')).toBeNull();
});

// A result the live binding does not admit when its build begins is refused by the builder with
// its finding: each of the binding's conditions (ResultExportPanel.tsx, liveResultBinding) is
// checked by the builder too (resultExportAdapter.ts, buildCurrentResultExport), so the line
// states refused and never not offered.
it.each([
 ['no input manifest',(p:any)=>({...p,inputManifest:null}),'CURRENT_INPUT_MANIFEST_UNAVAILABLE'],
 ['not the native invocation of the rendered model (a copy of the result)',(p:any)=>({...p,result:structuredClone(p.result)}),'CURRENT_NATIVE_INVOCATION_REQUIRED'],
 ['a standing that is not eligible',(p:any)=>{p.result.numerical_quality.status='sensitive';p.result.numerical_quality.cases[0].solve_quality='sensitive';return p;},'CURRENT_NUMERICAL_INTEGRITY_NEEDS_RECOMPUTE'],
 ['no current source contract',(p:any)=>{p.result.producer.semantic_contract_id='openpipestress.result_semantics/edited';return p;},null],
 ['a model whose checked JSON text is refused',(p:any)=>({...p,model:{...p.model,unknown_metadata:Number.NaN}}),null],
] as const)('a result the live binding does not admit when its build begins (%s) is refused, never not offered',async(_name,make,code)=>{
 const props=make(await currentProps());
 render(<ResultExportPanel {...props}/>);
 await waitFor(()=>expect(stated().state).toBe('refused'));
 if(code)expect(stated().text).toContain(code);
 expect(stated().text).not.toBe(NOT_OFFERED);
 expect(screen.queryByTestId('result-export-link')).toBeNull();
});

/** A native handle solved through the replay, and its C2 full copy (registered with the job's capture,
 * as the gate's copy is), with the copy's own manifest and run record: the panel's props are the copy's. */
async function nativeCopyProps(){
 const {model}=nativeMechanicsReplayPair('sparse_interactive',{profile:'preview'});
 (window as any).__TAURI_INTERNALS__={};
 vi.mocked(invoke).mockImplementation(createNativeMechanicsReplay({profile:'preview'}).invoke);
 const started=await startPreviewMechanicsJob(model,'sparse_interactive',{custody:'native'});
 if(started.mode!=='backend_job')throw new Error('not a backend job');
 const terminal=await awaitPreviewMechanicsJob(started.job_id);
 const handle=(await readNativeFreshResult(started.job_id,terminal.result_bytes??0,{standingModel:model,summaryModel:model})).result;
 const result=await loadNativeFullResult(handle);
 const inputManifest=await buildCurrentSessionInputManifest({model,solver:{solver_name:result.producer!.component_name,solver_version:result.producer!.component_version,solver_build_ref:'open_pipe_stress_product_physics@0.2.0',solver_mode:'sparse_interactive',settings:{}},active_rule_packs:[],external_assets:[]});
 const analysisRun=await buildAnalysisRunPreview(result,{inputManifest});
 return {handle,props:{model,result,analysisRun,inputManifest}};
}
// The first clause of the not-offered sentence: the binding ceases to admit the result with none of
// the four changed, when the native capture it reads is invalidated (here by disposing the copy's
// source handle, as the session does). Built by the independent reader of the delta and adopted.
it('a copy whose source is disposed as its build returns publishes nothing, its four inputs unchanged, and the line states not offered',async()=>{
 const {handle,props}=await nativeCopyProps();
 const before=JSON.stringify([props.model,props.result,props.analysisRun,props.inputManifest]);
 build.after=()=>{void disposeDeliveredMechanicsResult(handle);};
 render(<ResultExportPanel {...props}/>);
 await waitFor(()=>expect(stated().state).toBe('not_offered'));
 expect(stated()).toEqual({state:'not_offered',held:null,text:NOT_OFFERED});
 expect(build.resolved).toBe(1);
 expect(JSON.stringify([props.model,props.result,props.analysisRun,props.inputManifest])).toBe(before);
 expect(screen.queryByTestId('result-export-link')).toBeNull();
});
it('a published link whose copy\'s source is disposed is withdrawn at the next render, its four inputs unchanged, and the line states not offered',async()=>{
 const {handle,props}=await nativeCopyProps();
 const view=render(<ResultExportPanel {...props}/>);
 await screen.findByTestId('result-export-link');
 const before=JSON.stringify([props.model,props.result,props.analysisRun,props.inputManifest]);
 await act(async()=>{await disposeDeliveredMechanicsResult(handle);});
 view.rerender(<ResultExportPanel {...props}/>);
 expect(screen.queryByTestId('result-export-link')).toBeNull();
 expect(stated()).toEqual({state:'not_offered',held:null,text:NOT_OFFERED});
 expect(JSON.stringify([props.model,props.result,props.analysisRun,props.inputManifest])).toBe(before);
});

it('a result changed in place after the builder\'s last comparison (as its build returns) publishes nothing, and the line states not offered',async()=>{
 const props=await currentProps();
 build.after=()=>{props.result.results[0].value+=1;};
 render(<ResultExportPanel {...props}/>);
 await waitFor(()=>expect(stated().state).toBe('not_offered'));
 expect(stated()).toEqual({state:'not_offered',held:null,text:NOT_OFFERED});
 expect(screen.queryByTestId('result-export-link')).toBeNull();
});

it('a published link whose result is changed in place and rendered again is withdrawn, and the line states not offered',async()=>{
 const props=await currentProps(),view=render(<ResultExportPanel {...props}/>);
 await screen.findByTestId('result-export-link');
 props.result.results[0].value+=1;view.rerender(<ResultExportPanel {...props}/>);
 expect(screen.queryByTestId('result-export-link')).toBeNull();
 expect(stated()).toEqual({state:'not_offered',held:null,text:NOT_OFFERED});
});
