import {useId, useRef, useState} from "react";
import {label, rowName, routes, type TableRow} from "@swbpipe/tables";
import {Commit, Current, Input, quantity, text} from "../entry/controls.js";
import type {Change, Entry, EntryProps} from "../entry/types.js";
import {LoadReferenceStateInputs, CaseSupportChoices} from "./LoadReferenceStateInputs.js";
import {CaseFriction, NewCaseFriction, newCaseFriction} from "./CaseFriction.js";
import {HydrostaticTestControl, describeTestCondition} from "./HydrostaticTestControl.js";
import {OPERATING_DIFFERENCE_SOLVE_NOTE, OPERATING_DIFFERENCE_TEMPLATE_LABEL, differenceTerms} from "./operatingDifferenceTemplate.js";
import {
  categories, primitiveField, primitiveLoadAllowsStation, primitiveLoadDefaultUnitChoice, primitiveLoadDirectionOptions,
  primitiveLoadUnitOptions, primitiveLoadUsesPipeTarget, primitiveLoadUsesSupportTarget,
  primitiveUnitField, type PrimitiveLoadCategory
} from "./primitiveLoadVocabulary.js";
import {combinationTerms, combinationTermsText, combinationTermText} from "./combinationOperands.js";
import {
  TERMS_BASES, combinationOperandRefusal, buildCreateCombinationTermIntent, combinationChanges, moveTerm, resolveReference,
  termsDraftProblem, type TermDraft
} from "./combinationAuthoring.js";
import {ThermalTargets, thermalTargets} from "./ThermalTargets.js";
import {SeismicTemplateSection} from "./SeismicTemplateSection.js";
import {canEnterSeismicLoad, seismicFields, SeismicLoadEntry, SeismicSolveStatus} from "./SeismicLoadEntry.js";
import {SEISMIC_TEMPLATE_LABEL} from "./seismicTemplate.js";
import {CaseSectionList, More, basisLabel, categoryLabel, directionLabel, plural} from "./LoadsPageParts.js";
import {buildDeleteCombinationIntent, buildDeleteCombinationTermIntent, combinationReferencePaths} from "./combinationDelete.js";
import {conditionFields, readConditionUse} from "./storedValues.js";
import {Text, NumberText, replaceAt} from "./loadStateAuthoring.js";
import {EverySourceFill} from "./BulkFillControls.js";

type Records = readonly TableRow[];
const tasks = ["New load","New seismic load","New case","Edit case","Edit load","New combination","Edit combination","New envelope","Edit envelope",SEISMIC_TEMPLATE_LABEL];
const ids = (records:Records,kind:string)=>records.filter(row=>row.kind===kind).map(row=>row.id);

function choose(title:string, value:string, choices:readonly string[], set:(item:string)=>void,
  shown:(item:string)=>string = item=>item) {
  return <label>{title}
    <select aria-label={title} value={value} onChange={e=>set(e.currentTarget.value)}>
      <option value="">Choose…</option>
      {choices.map(item=><option key={item} value={item}>{shown(item)}</option>)}
    </select>
  </label>;
}

const categoryChoices = ["sustained","operating","expansion","occasional","test"];

function CategoryField({edit=false}:{edit?:boolean}) {
  const [value,setValue] = useState("");
  const title = edit ? "New category" : "Category";
  return <>
    <div className="entry-field">
      {choose("Category choices",categoryChoices.includes(value) ? value : "",categoryChoices,setValue)}
      <label>{title}
        <input name={edit ? "value" : "category"} aria-label={title} required={edit} autoComplete="off"
          value={value} onChange={event=>setValue(event.currentTarget.value)}/>
      </label>
    </div>
    <small>Choose a label or type your own. A category adds no check or limit.</small>
  </>;
}

function categoryInput(data:FormData) {
  const category = String(data.get("category") ?? "");
  if (category && !category.trim()) throw Error("Enter a category name or leave it blank.");
  return category;
}

export function buildCreateLoadCaseIntent(data: FormData, position: number):Change {
  if (text(data,"initial") !== "Start empty" || text(data,"regions") !== "No pressure regions") {
    throw Error("Choose the initial loads and pressure regions.");
  }
  const name = String(data.get("name") ?? "");
  const category = categoryInput(data);
  return {operation:"create_load_case",arguments:{
    target:text(data,"caseId"),position,values:{...(category ? {category} : {}),loads:[],pressure_regions:[],
      ...(name.trim() ? {name} : {}),...newCaseFriction(data)}
  }};
}

function NewCase({records,offered}: EntryProps) {
  return <Commit label="Create case" build={data=>buildCreateLoadCaseIntent(data,records.length)}>
    <Input name="caseId" label="Case ID" required/>
    <Input name="name" label="Case name"/>
    <CategoryField/>
    <Input name="initial" label="Initial loads" options={["Start empty"]} required/>
    <Input name="regions" label="Pressure regions" options={["No pressure regions"]} required/>
    <NewCaseFriction records={records} offered={offered}/>
  </Commit>;
}

function loadLocation(data:FormData,category:PrimitiveLoadCategory) {
  if (primitiveLoadAllowsStation(category) && data.has("member")) {
    return {element:text(data,"member"), distance:quantity(data,"distance")};
  }
  if (category==="thermal") return thermalTargets(data);
  const target = text(data,"target");
  return category==="distributed_force" ? {element:target}
    : primitiveLoadUsesSupportTarget(category) ? {support:target} : {node:target};
}

export function buildCreatePrimitiveLoadIntent(data:FormData,position:number,category:PrimitiveLoadCategory,direction:string):Change {
  const {record,field} = primitiveField(category,direction);
  const location = loadLocation(data,category);
  const magnitude = quantity(data,"magnitude");
  return {operation:"create_primitive_load",arguments:{
    target:text(data,"loadId"),position,case:text(data,"case"),record,
    values:{...location,...(category==="thermal" ? {} : {axes:text(data,"axes")}),[field]:magnitude}
  }};
}

function PointTarget({records}:{records:Records}) {
  const [along,setAlong] = useState(false);
  const [member,setMember] = useState("");
  const members = records.filter(row=>row.kind==="pipe" || row.kind==="bend");
  const selected = members.find(row=>row.id===member);
  const start = selected?.fields.from_node?.entered?.value;
  const end = selected?.fields.to_node?.entered?.value;
  return <>
    <button type="button" onClick={()=>{setAlong(!along);setMember("");}}>
      {along ? "Place at a node" : "Place along a member"}
    </button>
    {along ? <>
      <Input name="member" label="Target member" options={members.map(row=>row.id)}
        onChoice={(_,id)=>setMember(id)} required/>
      {typeof start==="string" && typeof end==="string" &&
        <small>Measure {selected?.kind==="bend" ? "along the bend" : "along the pipe"} from {start} toward {end}.</small>}
      <Input key={member} name="distance" label="Distance from start"
        units={primitiveUnitField({kind:"point_load",fields:{}},"distance")} required/>
      <small>You can save this load. The solver cannot yet apply a load along a member.</small>
    </> : <Input name="target" label="Target node" options={ids(records,"node")} required/>}
  </>;
}

function NewLoad({records,project}:EntryProps) {
  const [category,setCategory] = useState<PrimitiveLoadCategory|"">("");
  const [direction,setDirection] = useState("");
  const kind = category && primitiveLoadUsesPipeTarget(category) ? "pipe" :
    category && primitiveLoadUsesSupportTarget(category) ? "support" : "node";
  const units = category ? primitiveLoadUnitOptions(project,category,direction) : [];
  const offer = category && primitiveLoadDefaultUnitChoice(project,category,direction);
  return <Commit label="Add load" build={data=>{
    if (!category) throw Error("Choose the load kind.");
    return buildCreatePrimitiveLoadIntent(data,records.length,category,direction);
  }}>
    <Input name="case" label="Load case" options={ids(records,"case")} required/>
    <Input name="loadId" label="Load ID" required/>
    {choose("Load kind",category,categories,value=>{
      setCategory(categories.find(item=>item===value) ?? "");
      setDirection("");
    },categoryLabel)}
    <div key={category}>
      {category && primitiveLoadAllowsStation(category) ? <PointTarget records={records}/> :
        category==="thermal" ? <ThermalTargets pipes={ids(records,"pipe")}/> :
        <Input name="target" label={"Target "+kind} options={ids(records,kind)} required/>}
      {category && category!=="thermal" && <>
        {choose("Direction",direction,primitiveLoadDirectionOptions(category),setDirection,directionLabel)}
        <Input name="axes" options={["model"]} required/>
      </>}
      {category==="distributed_force" && <small>The load covers the whole pipe.</small>}
      <Input key={direction} name="magnitude" units={units} required/>
      {offer && <small>Offered project unit · {offer}. Select a unit to use it.</small>}
    </div>
  </Commit>;
}

function editRoute(props:EntryProps,row:TableRow,field:string) {
  const route = routes(props.offered,row.kind).fields.get(field);
  return route?.action==="modify" ? route.command : undefined;
}

function loadCaseIds(records:Records,load:string) {
  return records.filter(row=>{
    const loads = row.fields.loads?.entered?.value;
    return row.kind==="case" && Array.isArray(loads) && loads.includes(load);
  }).map(row=>row.id);
}

function caseChange(records:Records,id:string,load:string) {
  const resisted = records.find(row=>row.id===id)?.fields.resisted_loads;
  const [entered,offered] = [resisted?.entered?.value,resisted?.offered].map(ids=>Array.isArray(ids) && ids.includes(load));
  if (entered) return id+" (and the loads its snubbers resist"+(offered ? ", and those offered for them)" : ")");
  return offered ? id+" (and the loads offered for its snubbers, not entered)" : id;
}

function PrimitiveEditor({row,...props}:EntryProps & {row:TableRow}) {
  const [field,setField] = useState("");
  const changed = useId();
  const cases = loadCaseIds(props.records,row.id);
  const options = Object.keys(row.fields).filter(key=>{
    const value = row.fields[key]?.entered?.value;
    return value && typeof value==="object" && "unit" in value && editRoute(props,row,key);
  });
  const command = editRoute(props,row,field);
  return <>
    <Current row={row} fields={row.kind==="seismic_load" ? seismicFields(row) : undefined}/>
    {cases.length>0 && <p>Used by {cases.join(", ")}. {options.length>0
      ? "A change applies in every case using this load." : "It can only be deleted here."}</p>}
    {options.length>0 && choose("Component",field,options,setField,label)}
    {command && <Commit key={field} label="Change magnitude" build={data=>({
      operation:command,arguments:{target:row.id,record:row.kind,values:{[field]:quantity(data,"magnitude")}}
    })}>
      <Input name="magnitude" label="New magnitude" units={primitiveUnitField(row,field)} required/>
    </Commit>}
    <Commit label="Delete load" build={()=>({
      operation:"delete_primitive_load",arguments:{target:row.id,record:row.kind,cases}
    })}>
      <p><span id={changed}>Cases that change</span>{" "}
        <output aria-labelledby={changed}>{cases.map(id=>caseChange(props.records,id,row.id)).join(", ") || "None"}</output></p>
      {row.kind==="pressure_load" && <p>Pressure is read from pressure regions, not from pressure loads.
        Before deleting the load, make sure a pressure region holds this pressure
        and is listed in every case that should carry it.</p>}
      <small>{cases.length>0 && "Deleting "+row.id+" takes it out of every case above. "}Any
        other reference prevents deletion.</small>
    </Commit>
  </>;
}

function OperandButton({id,included,onChange}:{id:string;included:boolean;onChange:(include:boolean)=>void}) {
  const member=useRef<HTMLInputElement>(null);
  // Why: A native field change clears the form's refusal and supplies the selected IDs in model order.
  return <span>
    <button type="button" aria-pressed={included} onClick={()=>member.current?.click()}>
      {included ? "Remove " : "Include "}{id}
    </button>
    <input ref={member} hidden type="checkbox" name="members" value={id} checked={included}
      onChange={event=>onChange(event.currentTarget.checked)}/>
  </span>;
}

function ListChoices({records,row}: {records:Records;row?:TableRow}) {
  const status=useId();
  const choices = records.filter(item => item.id !== row?.id &&
    ["case","combination","envelope"].includes(item.kind)).map(item => item.id);
  const [selected,setSelected]=useState<string[]>([]);
  const members = choices.filter(id=>selected.includes(id));
  return <fieldset>
    <legend>Operands</legend>
    <span id={status}>Envelope status</span>{" "}
    <output aria-labelledby={status}>{members.length ? members.join(", ") : "Choose at least one operand."}</output>
    {choices.map(id=><OperandButton key={id} id={id} included={selected.includes(id)}
      onChange={include=>setSelected(current=>include ? [...current,id] : current.filter(key=>key!==id))}/>)}
  </fieldset>;
}

function Metadata({row,...props}:EntryProps & {row:TableRow}) {
  const options=["name","category","method","operand","factor","operands","tags","notes"].filter(field=>editRoute(props,row,field));
  const [field,setField] = useState("");
  const operation = editRoute(props,row,field);
  const title = row.kind==="term" ? "term "+row.id : row.kind;
  const list = field==="operands";
  function value(data:FormData) {
    if (list) {
      const members=data.getAll("members");
      if (!members.length) throw Error("Choose at least one operand.");
      return members;
    }
    if (field==="factor") return quantity(data,"value");
    const raw=text(data,"value");
    if (field==="tags") return raw.split("\n");
    if (field==="operand") {
      const owner=row.fields.combination?.entered?.value;
      if (typeof owner!=="string") throw Error("This term has no combination.");
      if (combinationTerms(props.records,owner).some(item=>item.id!==row.id && item.fields.operand?.entered?.value===raw)) {
        throw Error("The operand is already present.");
      }
      const refusal=combinationOperandRefusal(props.records,owner,raw);
      if (refusal) throw Error(refusal);
    }
    return raw;
  }
  if (!options.length) return null;
  return <>
    {options.includes("category") && !row.fields.category && <Current row={row} fields={["category"]}/>}
    {choose("Change "+title+" field",field,options,setField,label)}
    {operation && <Commit label={"Change "+label(field)} key={field} build={data=>({
      operation,arguments:{record:row.kind,target:row.id,values:{[field]:value(data)}}
    })}>
      {list ? <ListChoices records={props.records} row={row}/> :
        field==="category" ? <CategoryField edit/> :
        field==="tags" || field==="notes" ? <label>New {field}<textarea name="value" required/></label> :
        <Input name="value" label={"New "+field} options={field==="method" ? TERMS_BASES :
          field==="operand" ? operandIds(props.records) : undefined}
          units={field==="factor" ? ["1"] : undefined} required/>}
      {field==="tags" && <small>One tag per line</small>}
    </Commit>}
  </>;
}

function Envelope({row,...props}:EntryProps & {row?:TableRow}) {
  if (row) return <>
    <Current row={row}/>
    <Metadata {...props} row={row}/>
    <Commit label="Delete envelope" build={()=>({operation:"delete_envelope",arguments:{target:row.id}})}>
      <small>Remove envelope {row.id}.</small>
    </Commit>
  </>;
  return <Commit label="Create envelope" build={data=>{
    const operands=data.getAll("members");
    if (!operands.length) throw Error("Choose at least one operand.");
    const name=String(data.get("name")??"");
    const category=categoryInput(data);
    return {operation:"create_envelope",arguments:{target:text(data,"envelopeId"),position:props.records.length,
      values:{operands,...(name.trim()?{name}:{}),...(category?{category}:{})}}};
  }}>
    <Input name="envelopeId" label="Envelope ID" required/>
    <Input name="name" label="Envelope name"/>
    <CategoryField/>
    <ListChoices records={props.records}/>
    <small>Envelope operands have no factors.</small>
  </Commit>;
}

function CaseEditor({row,...props}:EntryProps & {row:TableRow}) {
  const loads = row.fields.loads?.entered?.value;
  const members = props.records.filter(item=>Array.isArray(loads) && loads.includes(item.id));
  const conditions = Object.fromEntries(conditionFields.filter(key=>row.fields[key]?.entered)
    .map(key=>[key,row.fields[key]?.entered?.value]));
  const use = readConditionUse(Object.keys(conditions).length ? conditions : undefined);
  return <>
    <Current row={row}/>
    <Metadata {...props} row={row}/>
    {use.state==="not-form" && <p>Unrecognised condition selections · {use.json}</p>}
    <CaseSectionList caseId={row.id} sections={[
      {id:"loads",title:"Loads",summary:plural(members.length,"load","loads"),hasContent:!!members.length,
        render:()=>members.map(load=><article key={load.id}><b>{rowName(load)}</b><Current row={load}/></article>)},
      {id:"hydrostatic",title:"Test condition",render:()=><HydrostaticTestControl {...props} loadCase={row}/>},
      {id:"supports",title:"Support behaviour",render:()=><>
        <CaseFriction {...props} loadCase={row}/>
        <CaseSupportChoices {...props} loadCase={row}/>
      </>},
      {id:"inputs",title:"Separate inputs",summary:describeTestCondition(row.fields.hydrostatic?.entered?.value),
        hasContent:row.fields.hydrostatic?.entered?.value===true ||
          props.records.some(input=>input.kind==="test_values" && input.fields.case?.entered?.value===row.id),
        render:()=><LoadReferenceStateInputs {...props} loadCase={row}/>}
    ]}/>
    <Commit label="Delete case" build={()=>({operation:"delete_load_case",arguments:{target:row.id}})}>
      <small>Remove case {row.id}. References from other records can prevent deletion.</small>
    </Commit>
  </>;
}

const operandIds = (records:Records)=>records.filter(row=>row.kind==="case" || row.kind==="combination").map(row=>row.id);
const newTerm = ():TermDraft=>({kind:"load_case",ref:"",factor:""});

function TermFields({records,term,onChange,index}:{
  records:Records;term:TermDraft;onChange:(term:TermDraft)=>void;index:number;
}) {
  return <>
    {choose("Operand "+index,term.ref,operandIds(records),ref=>{
      const resolved = resolveReference(records,ref);
      onChange({...term,ref,kind:resolved.kind==="combination" ? "combination" : "load_case"});
    },ref=>ref+" · "+(resolveReference(records,ref).kind==="combination" ? "combination" : "case"))}
    <NumberText label={"Factor "+index+" (dimensionless)"} value={term.factor} onChange={factor=>onChange({...term,factor})}/>
  </>;
}

function NewCombination({records}:EntryProps) {
  const status = useId();
  const [basis,setBasis] = useState("");
  const [terms,setTerms] = useState<TermDraft[]>([]);
  const difference = basis===OPERATING_DIFFERENCE_TEMPLATE_LABEL;
  return <Commit label="Create combination" build={data=>{
    const chosen = difference ? differenceTerms(text(data,"positive"),text(data,"negative"),text(data,"add"),text(data,"subtract")) : terms;
    return combinationChanges(records,text(data,"combinationId"),difference ? "algebraic" : basis,chosen,
      categoryInput(data),String(data.get("name") ?? ""));
  }}>
    <Input name="combinationId" label="Combination ID" required/>
    <Input name="name" label="Combination name"/>
    <CategoryField/>
    {choose("Combination method",basis,[...TERMS_BASES,OPERATING_DIFFERENCE_TEMPLATE_LABEL],value=>{
      setBasis(value);
      setTerms([]);
    },basisLabel)}
    {difference ? <>
      <p>{OPERATING_DIFFERENCE_SOLVE_NOTE}</p>
      <Input name="positive" label="Operating case" options={ids(records,"case")} required/>
      <Input name="add" label="Operating factor (+1)" required/>
      <Input name="negative" label="Sustained case" options={ids(records,"case")} required/>
      <Input name="subtract" label="Sustained factor (−1)" required/>
    </> : basis && <>
      <span id={status}>Combination status</span>{" "}
      <output aria-labelledby={status}>{termsDraftProblem(records,terms,"") ?? plural(terms.length,"term","terms")}</output>
      {terms.map((term,i)=><fieldset key={i}><legend>Term {i+1}</legend>
        <TermFields records={records} term={term} index={i+1} onChange={next=>setTerms(replaceAt(terms,i,next))}/>
        <button type="button" disabled={!i} onClick={()=>setTerms(moveTerm(terms,i,-1))}>Move up</button>
        <button type="button" disabled={i===terms.length-1} onClick={()=>setTerms(moveTerm(terms,i,1))}>Move down</button>
        <button type="button" onClick={()=>setTerms(terms.filter((_,n)=>n!==i))}>Remove term {i+1}</button>
      </fieldset>)}
      <button type="button" onClick={()=>setTerms([...terms,newTerm()])}>Add term</button>
      <More><EverySourceFill list={terms.map(term=>({source_ref:term.ref,factor:term.factor}))}
        primitives={ids(records,"case")} onChange={rows=>setTerms(rows.map((row,i)=>terms[i] ??
          {kind:"load_case",ref:String(row.source_ref),factor:String(row.factor)}))}/></More>
    </>}
  </Commit>;
}

function CombinationEditor({row,...props}:EntryProps & {row:TableRow}) {
  const {records} = props;
  const [term,setTerm] = useState(newTerm);
  const terms=combinationTerms(records,row.id);
  const paths=combinationReferencePaths(records,row.id);
  return <>
    <Current row={row}/>
    <Metadata {...props} row={row}/>
    <p>{combinationTermsText(row,records) ?? "No terms entered"}</p>
    {terms.map(item=><article key={item.id}>
      <h4>{item.id} · {combinationTermText(item,records)}</h4>
      <Current row={item}/>
      <Metadata {...props} row={item}/>
      <Commit label={"Delete term "+item.id} build={()=>buildDeleteCombinationTermIntent(item)}/>
    </article>)}
    <Commit label="Create term" build={data=>{
      const problem=termsDraftProblem(records,[term],row.id);
      if (problem) throw Error(problem);
      if (terms.some(item=>item.fields.operand?.entered?.value===term.ref)) throw Error("The operand is already present.");
      return buildCreateCombinationTermIntent(text(data,"termId"),row.id,term,records.length);
    }}>
      <Input name="termId" label="Term ID" required/>
      <TermFields index={1} term={term} records={records} onChange={setTerm}/>
    </Commit>
    <Commit label="Delete combination" build={()=>buildDeleteCombinationIntent(row)}>
      <p>Remove {row.id} and its terms.</p>
      {paths.length>0 && <p>Referenced by {paths.join(", ")}.</p>}
    </Commit>
  </>;
}

export function LoadCaseManagerPanel(props:EntryProps) {
  return <LoadCaseManagerPanelForDocument key={props.revision} {...props}/>;
}

function LoadCaseManagerPanelForDocument(props:EntryProps) {
  const {records}=props;
  const inventory=useId();
  const [task,setTask] = useState(props.draft?.current ? "Edit case" : tasks[0]);
  const [id,setId] = useState(props.draft?.current?.id ?? "");
  const edit = task.startsWith("Edit ");
  const kind = task.slice(5);
  const choices = records.filter(row=>kind==="load" ? row.kind.endsWith("_load") || row.kind==="imposed_motion" : row.kind===kind);
  const row=choices.find(item=>item.id===id);
  const seismic = canEnterSeismicLoad(props.offered);
  const addingSeismic = seismic && task==="New seismic load";
  return <>
    <div>
      <span id={inventory}>Load inventory</span>{" "}
      <output aria-labelledby={inventory}>{[
        plural(ids(records,"case").length,"case","cases"),
        plural(records.filter(row=>row.kind.endsWith("_load") || row.kind==="imposed_motion").length,"load","loads"),
        plural(ids(records,"combination").length,"combination","combinations"),
        plural(ids(records,"term").length,"term","terms"),
        plural(ids(records,"envelope").length,"envelope","envelopes")
      ].join(" · ")}</output>
    </div>
    <label>Load task<select aria-label="Load task" value={task} onChange={event=>{
      props.draft?.clear();
      setTask(event.currentTarget.value);
      setId("");
    }}>{tasks.filter(name=>name==="New seismic load" ? seismic :
      !name.includes("envelope") || props.offered.has("create_envelope")).map(name=><option key={name}>{name}</option>)}</select></label>
    <SeismicSolveStatus records={records} adding={addingSeismic}/>
    {addingSeismic && <SeismicLoadEntry records={records}/>}
    {task==="New envelope" && <Envelope {...props}/>}
    {row && task==="Edit envelope" && <Envelope key={row.id} {...props} row={row}/>}
    {task==="New load" && <NewLoad {...props}/>}
    {task==="New case" && <NewCase {...props}/>}
    {task==="New combination" && <NewCombination {...props}/>}
    {task===SEISMIC_TEMPLATE_LABEL && <SeismicTemplateSection {...props}/>}
    {edit && choose("Existing "+kind,id,choices.map(item=>item.id),next=>{props.draft?.clear();setId(next);})}
    {row && task==="Edit case" && <CaseEditor key={id} row={row} {...props}/>}
    {row && task==="Edit load" && <PrimitiveEditor key={id} row={row} {...props}/>}
    {row && task==="Edit combination" && <CombinationEditor key={id} row={row} {...props}/>}
  </>;
}

export default {title:"Loads and combinations",content:LoadCaseManagerPanel} satisfies Entry;
