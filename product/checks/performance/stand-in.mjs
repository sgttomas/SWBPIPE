import {Script} from "node:vm";
import {driver} from "./perf.mjs";
import {workload} from "./rack.mjs";

export async function standIn(rack, fault = "") {
  const receipt = Promise.withResolvers();
  const identity = {solve:"job", state:rack.state, revision:2};
  const plan = {window:"product", launch:1, nonce:"stand-in", head:"invented", file:"rack", rack, turn:true};
  let time = 1, opened = false, solved = false, showing = false, pressed = false;
  let event, showAt, moves = 0, paints = 0, repeats = 0;
  const element = {getClientRects:() => [1], checkVisibility:() => true};
  const options = {onAfterMainFrame() {}};
  const resource = {options, renderer:{}, contextSnapshot:{generation:1}, submissionSequence:1,
    overlayLabelUpdater:fault === "labels" ? null : () => {}, gridVisible:fault !== "grid", resultColours:null,
    camera:{matrixWorldInverse:{elements:Array(16).fill(0)}}};
  const drawing = {current:{resource, index:{revision:2}}};
  function submit() {
    options.onAfterMainFrame(resource, time, ++resource.submissionSequence, {});
  }
  const surface = {
    parentElement:{"__reactFiber$fixture":{return:{memoizedProps:{drawing}}}},
    getBoundingClientRect:() => ({left:80, top:30, width:240, height:180}),
    dispatchEvent(e) {
      if (e.type === "pointerdown") pressed = true;
      if (e.type === "pointerup") pressed = false;
      if (!pressed || e.type !== "pointermove") return;
      const n = moves++;
      if (fault === "changed while turning") picker.value = cases[1].value;
      const unchanged = fault === "unchanged" && n >= 101 && n <= 110;
      if (!unchanged) resource.camera.matrixWorldInverse.elements[0] = e.clientX;
      if (fault === "stall" && n && n % 10 === 0) {
        // Why: Three compositor repeats must leave a single long interval between submissions.
        for (let i = 0; i < 3; i++) { time += 16; repeats++; }
      }
      if (fault === "late turn" && n && n % 10 === 0) time += 50;
      if (unchanged) time += 54;
      submit();
    },
  };
  resource.renderer.domElement = surface;
  if (fault === "missing") delete options.onAfterMainFrame;
  if (fault === "old drawing") resource.resultColours = new Map();
  const columns = Array.from({length:8}, (_,i) => [String(i)]);
  const rows = columns.map(cells => ({...element, cells:cells.map(textContent => ({textContent}))}));
  const buttons = {
    Panels() {}, Results() {}, "Model file"() {}, Fit() {},
    "Open model"() { opened = true; },
    Solve() {
      time += fault === "worker" ? 150 : 10;
      solved = true;
      event({payload:{event:"progress", revision:fault === "old progress" ? 1 : 2, solve:"job"}});
      event({payload:{event:"outcome",current:true,revision:2,report:{job_id:"job",revision:2,
        state:fault === "failed" ? "failed" : "completed", result_available:true,
        resource:{received:true,worker_pid:123}}}});
    },
    "Show results on model"() {
      showing = true;
      // Why: A resize can submit a frame before the result colours arrive.
      submit();
      showAt = time + (fault === "display" ? 150 : 10);
    },
  };
  const cases = rack.cases.map(c => ({value:"load_case:" + c.id}));
  const pickers = {"Drawing solve":{value:"job"}, "Result solve":{value:"job"},
    "Drawing case":{value:cases[0].value,options:cases}, "Colour by":{value:"global_nodal_displacement_y"}};
  const picker = pickers["Drawing case"];
  if (fault === "no selected case") picker.value = "";
  if (fault === "wrong case") picker.value = cases[1].value;
  if (fault === "partial case") picker.value = cases[0].value.slice(0,-1);
  if (fault === "foreign case") {
    picker.value = "load_case:other";
    picker.options = [...cases, {value:picker.value}];
  }
  const basis = fault === "foreign case" ? picker.value : cases[0].value;
  const heading = "Nodal displacement Y · " + basis + (fault === "case collision" ? "-extra" : "");
  const outputs = {"File action":"Opened revision 2", "Drawing revision":"2", "Table status":"Current revision",
    "Drawing results":"Current revision", "Colour peak at":"node"};
  const document = {
    body:{dataset:{ready:"true"}}, getElementById:textContent => ({textContent}),
    querySelectorAll(key) {
      if (key === "button") return Object.entries(buttons).filter(([label]) => solved || label !== "Show results on model")
        .map(([innerText,click]) => ({...element,innerText,click,getAttribute:() => null}));
      if (key === "output") return Object.entries(outputs).map(([label,textContent]) => ({getAttribute:()=>label,textContent}));
      return key === ".results-grid tbody tr" ? rows : [];
    },
    querySelector(key) {
      if (key.startsWith("canvas")) return surface;
      if (key.startsWith("aside")) return {innerText:"Run Solve"};
      if (!showing) return null;
      if (key === ".drawing-key > strong") return {...element, innerText:heading};
      if (key === ".drawing-key .colour-scale" || key === ".results-grid tbody tr") return element;
      return pickers[key.split('"')[1]] ?? null;
    },
  };
  const quantities = [];
  let total = 0;
  function add(kind,count,basis) {
    const declaration = rack.kinds.find(d => d.kind === kind);
    quantities.push({...declaration,quantity:declaration.label,basis,count});
    total += count;
  }
  add("curved_bend_macro_element_review",rack.count.bends,null);
  for (const item of rack.cases) for (const [kind,count] of Object.entries(workload(rack,item,3).required)) {
    add(kind,count,{ref_type:"load_case",ref_id:item.id});
  }
  const ipc = {
    transformCallback(fn) { event = fn; return 1; },
    async invoke(name, data) {
      switch (name) {
        case "native_smoke_plan": return plan;
        case "plugin:event|listen": case "native_smoke_choose": case "native_smoke_log": return;
        case "native_smoke_clear_choices": return 0;
        case "native_smoke_finish": receipt.resolve(structuredClone(data.report)); return;
        case "native_smoke_pause":
          time += fault === "resize only" ? 31000 : 10;
          if (resource.resultColours) time += 31000;
          if (showing && time >= showAt && fault !== "resize only") {
            resource.resultColours = new Map([["node",1]]);
            if (fault === "replaced") drawing.current = null;
            submit();
            if (fault === "stale table") resource.resultColours = new Map();
          }
          return;
        case "read_model": return opened ? {revision:2,state:rack.state,geometry:{points:Array(1000)}} :
          {revision:1,document:{records:[]}};
        case "solve_status": return {...identity,current:true,
          report:{state:"completed",revision:2,job_id:fault === "old job" ? "previous" : "job"}};
        case "read_project_history": {
          const {expected} = JSON.parse(new TextDecoder().decode(data));
          if (expected.model !== identity.revision) throw Error("Wrong open model revision");
          const run = {...identity,rows:total,cases:rack.cases.map(({id}) => ({id,basis:"load_case",result:{end:"solved"}}))};
          return {revision:identity.revision, states: [{state:rack.state,solves:[run]}]};
        }
        case "read_solved_view": return {...identity,current:true,quantities};
        case "prepare_result_table": {
          const bends = rack.bends.map(({component,member,value},ordinal) =>
            ({ordinal,value,cells:["",component,"unstated",member,"","","","unitless","","curved_bend_macro_element_review"]}));
          const {query} = JSON.parse(new TextDecoder().decode(data)).arguments;
          return {identity,current:true,total,rows:query.limit === 8 ? columns.map(cells => ({cells})) : bends};
        }
        case "read_view_array": {
          const {kind,basis} = JSON.parse(new TextDecoder().decode(data)).arguments;
          const value = kind.endsWith("iteration_count") ? 3 : Number(fault !== "case" || basis.ref_id !== rack.cases[0].id);
          return {identity,current:true,entries:[{row:{value,basis_ref:basis}}]};
        }
        default: throw Error("Unexpected request " + name);
      }
    },
  };
  new Script(driver()).runInNewContext({
    window:{__TAURI_INTERNALS__:ipc,innerWidth:400,innerHeight:240},document,TextEncoder,
    innerWidth:400,innerHeight:240,Date:{now:()=>100000 + time},performance:{now:()=>time},
    PointerEvent:class {constructor(type, data) { Object.assign(this, data, {type}); }},
    setTimeout(fn,ms) { time += ms; fn(); },
    requestAnimationFrame(fn) {
      time += 16;
      if (!pressed) paints++;
      if (fault === "lost case" && paints === 2) picker.value = "";
      fn(time);
    },
  });
  return {report:await receipt.promise,paints,repeats};
}
