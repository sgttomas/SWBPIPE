// The Result Export panel's line in the link's place, under forced orders of its inputs and of its
// build. Why these exist: on 1 December 2026 a native smoke gave up on the demo's export with the
// line stating "assembling" for 95 s. The cause was the host (a hidden app not scheduled at all),
// not the panel; these orders are what showed it. The panel recovers in every order in which every
// build settles: a new build starts at each change of its props, an older build's outcome states
// nothing, and a stale one ends as refused or not offered, never as assembling. The one way to stay
// on assembling is a build that never settles; today none can, as each await of the builder is a
// call into the loaded wasm engine, with no native reply and no timer.
import {act,render,screen} from '@testing-library/react';
import {afterEach,expect,it,vi} from 'vitest';
import {invoke} from '@tauri-apps/api/core';
import {buildCurrentSessionInputManifest} from '../../services/inputManifestService';
import {buildAnalysisRunPreview,runPreviewMechanics} from '../../services/previewService';
import {loadWasmEngine} from '../../services/wasmEngine/loadWasmEngine';
import {ResultExportPanel} from './ResultExportPanel';
import {createNativeMechanicsReplay,nativeMechanicsReplayPair} from '../../test/nativeMechanicsReplay';
vi.mock('@tauri-apps/api/core',()=>({invoke:vi.fn()}));
// The builder passed through, as ResultExportPanel.test.tsx does: each build takes the next gate
// (if any) before it starts; `started`, `resolved` and `rejected` count builds.
const build=vi.hoisted(()=>({gates:[] as Promise<void>[],started:0,resolved:0,rejected:0}));
vi.mock('./resultExportAdapter',async importOriginal=>{
 const actual=await importOriginal<typeof import('./resultExportAdapter')>();
 return {...actual,buildCurrentResultExport:async(...args:Parameters<typeof actual.buildCurrentResultExport>)=>{
  build.started+=1;const gate=build.gates.shift();if(gate)await gate;
  try{const doc=await actual.buildCurrentResultExport(...args);build.resolved+=1;return doc;}catch(error){build.rejected+=1;throw error;}
 }};
});
afterEach(()=>{vi.useRealTimers();delete (window as any).__TAURI_INTERNALS__;vi.mocked(invoke).mockReset();build.gates=[];build.started=0;build.resolved=0;build.rejected=0;});

/** What the panel shows in the link's place: the link, or the line's stated state. */
const shown=()=>screen.queryByTestId('result-export-link')?'link':screen.queryByTestId('result-export-empty')?.getAttribute('data-state')??'none';
/** Holds the next build before it starts; the returned function lets it go. */
function gate(){let open!:()=>void;build.gates.push(new Promise<void>(resolve=>{open=resolve;}));return ()=>open();}
/** Settles every promise chain a build makes, with no timer: the builder's awaits are calls into the
 * loaded wasm engine, so rounds of microtasks are enough. */
async function settle(rounds=2000){await act(async()=>{for(let i=0;i<rounds;i++)await Promise.resolve();});}

async function currentProps(){
 const {model}=nativeMechanicsReplayPair('sparse_interactive',{profile:'preview'});
 (window as any).__TAURI_INTERNALS__={};
 vi.mocked(invoke).mockImplementation(createNativeMechanicsReplay({profile:'preview'}).invoke);
 const result=await runPreviewMechanics(model);
 const inputManifest=await buildCurrentSessionInputManifest({model,solver:{solver_name:result.producer!.component_name,solver_version:result.producer!.component_version,solver_build_ref:'open_pipe_stress_product_physics@0.2.0',solver_mode:'sparse_interactive',settings:{}},active_rule_packs:[],external_assets:[]});
 const analysisRun=await buildAnalysisRunPreview(result,{inputManifest});
 vi.mocked(invoke).mockReset();
 await loadWasmEngine();
 return {model,result,analysisRun,inputManifest};
}

it('the session publishing an equal model and manifest anew while a build is pending: the newer build offers the link, and the older one settling later changes nothing',async()=>{
 const props=await currentProps(),open=gate();const view=render(<ResultExportPanel {...props}/>);
 expect(shown()).toBe('assembling');
 view.rerender(<ResultExportPanel {...props} model={structuredClone(props.model)} inputManifest={structuredClone(props.inputManifest)}/>);
 expect(shown()).toBe('assembling');
 await settle();
 expect(shown()).toBe('link');expect(build).toMatchObject({started:2,resolved:1});
 await act(async()=>{open();});await settle();
 expect(shown()).toBe('link');expect(build).toMatchObject({started:2,resolved:2});
});

it('a result replaced and then given back while each build is pending: the build for the result shown offers the link, though the replaced ones settle after it',async()=>{
 const a=await currentProps(),b=await currentProps();
 const open1=gate(),open2=gate(),open3=gate();
 const view=render(<ResultExportPanel {...a}/>);
 view.rerender(<ResultExportPanel {...b}/>);view.rerender(<ResultExportPanel {...a}/>);
 expect(shown()).toBe('assembling');expect(build.started).toBe(3);
 await act(async()=>{open3();});await settle();
 expect(shown()).toBe('link');
 await act(async()=>{open2();open1();});await settle();
 expect(shown()).toBe('link');expect(build.resolved).toBe(3);
});

it('builds for replaced props settling first leave the line assembling until the build for the props shown settles, then the link',async()=>{
 const a=await currentProps(),b=await currentProps();
 const open1=gate(),open2=gate(),open3=gate();
 const view=render(<ResultExportPanel {...a}/>);
 view.rerender(<ResultExportPanel {...b}/>);view.rerender(<ResultExportPanel {...a}/>);
 await act(async()=>{open1();open2();});await settle();
 expect(shown()).toBe('assembling');expect(build.resolved).toBe(2);
 await act(async()=>{open3();});await settle();
 expect(shown()).toBe('link');
});

it('a manifest given after the result and its run record: the line states refused without it, and the link once it is given',async()=>{
 const props=await currentProps();
 const view=render(<ResultExportPanel {...props} inputManifest={null}/>);
 await settle();
 expect(shown()).toBe('refused');expect(screen.getByTestId('result-export-empty').textContent).toContain('CURRENT_INPUT_MANIFEST_UNAVAILABLE');
 view.rerender(<ResultExportPanel {...props}/>);await settle();
 expect(shown()).toBe('link');expect(build).toMatchObject({started:2,resolved:1,rejected:1});
});

it('the manifest changed in place and changed back while the build is pending: the link is offered',async()=>{
 const props=await currentProps(),open=gate();render(<ResultExportPanel {...props}/>);
 const project=props.inputManifest.manifest.model_basis.model_payload.project,name=project.name;
 project.name+=' changed';project.name=name;
 await act(async()=>{open();});await settle();
 expect(shown()).toBe('link');
});

it('the manifest changed in place while the build is pending: the line ends refused, not assembling',async()=>{
 const props=await currentProps(),open=gate();render(<ResultExportPanel {...props}/>);
 props.inputManifest.manifest.model_basis.model_payload.project.name+=' changed';
 await act(async()=>{open();});await settle();
 // The builder's manifest check refuses it first (its hash no longer matches its bytes).
 expect(shown()).toBe('refused');expect(screen.getByTestId('result-export-empty').textContent).toContain('INPUT-MANIFEST-HASH-MISMATCH');
});

it('a build that never settles leaves the line assembling, with no timer and no other build to try again',async()=>{
 const props=await currentProps();gate();// never let go
 vi.useFakeTimers({toFake:['setTimeout','setInterval','requestAnimationFrame','Date']});
 render(<ResultExportPanel {...props}/>);await settle();
 expect(vi.getTimerCount()).toBe(0);
 await act(async()=>{vi.advanceTimersByTime(10*60*1000);});await settle();
 expect(shown()).toBe('assembling');expect(build.started).toBe(1);
});

it('a build needs no timer: with every timer stopped, the link is offered by promises alone',async()=>{
 const props=await currentProps();
 vi.useFakeTimers({toFake:['setTimeout','setInterval','requestAnimationFrame','Date']});
 render(<ResultExportPanel {...props}/>);await settle();
 expect(shown()).toBe('link');expect(vi.getTimerCount()).toBe(0);
});
