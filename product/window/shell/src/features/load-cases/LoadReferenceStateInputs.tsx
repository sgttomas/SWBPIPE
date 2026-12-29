import {useId, useState} from "react";
import {label, routes, rowName, type TableRow} from "@swbpipe/tables";
import type {Change, EntryProps} from "../entry/types.js";
import {Commit, Current, Input, quantity, text} from "../entry/controls.js";
import {CopyFromCase, TemplateFill} from "./BulkFillControls.js";
import {member, Quantity, replaceAt, Text, toPayload, type DraftRecord} from "./loadStateAuthoring.js";
import {reuseChoices, reuseOptions} from "./hydrostaticSources.js";

type Props = EntryProps & {loadCase: TableRow};
const pipeOptions = (records: readonly TableRow[]) => records.filter(r=>r.kind==="pipe")
  .map(p=>({value:p.id,label:rowName(p)===p.id ? p.id : rowName(p)+" ("+p.id+")"}));
const ownFields = ["temperature","pressure","contents_name","contents_density"] as const;
const links = reuseOptions.map(option=>option.link);

function assignments(records: readonly TableRow[],caseId: string) {
  return records.filter(row=>row.kind==="test_values" && row.fields.case?.entered?.value===caseId);
}

export function copyTestValues(records: readonly TableRow[],source: string) {
  return assignments(records,source).map(({fields})=>{
    const draft: DraftRecord = {};
    for (const key of ["element",...ownFields,...links]) {
      const entered = fields[key]?.entered;
      if (!entered) continue;
      const value = entered.value;
      draft[key] = value && typeof value === "object" && "unit" in value ?
        {value:Object.is(value.value,-0) ? "-0" : String(value.value),unit:value.unit} : value;
    }
    return draft;
  });
}

export function testValueChanges(records: readonly TableRow[],caseId: string,list: DraftRecord[]): Change[] {
  if (!list.length) throw Error("Add a test input.");
  return list.map((row,i)=>{
    const {id,element,...input} = row;
    if (typeof id!=="string" || !id.trim() || typeof element!=="string" || !element) throw Error("Identify test input "+(i+1)+" and its pipe.");
    if (!Object.keys(input).length) throw Error("Enter a value or select an operating input for "+element+".");
    const values: DraftRecord = {case:caseId,element};
    for (const {link,fields,name} of reuseOptions) {
      if (input[link] && fields.some(key=>key in input)) {
        throw Error("Enter separate "+name+" or choose reuse for "+element+".");
      }
    }
    for (const [key,value] of Object.entries(input)) {
      if (key==="contents_name" || links.includes(key)) {
        if (typeof value!=="string" || !value.trim()) throw Error("Choose or enter "+key+".");
        values[key]=value;
      } else if (key==="temperature" || key==="pressure" || key==="contents_density") {
        const q = toPayload(value) as DraftRecord|undefined;
        if (q?.value===undefined || !q.unit) throw Error("Enter a value and unit for "+key+".");
        values[key]=q;
      } else throw Error("Unknown test input "+key+".");
    }
    return {operation:"assign_test_values",arguments:{target:id,position:records.length+i,values}};
  });
}

function assignmentOptions(sources:readonly {id:string;label:string}[]) {
  return sources.map(source=><option key={source.id} value={source.id}>{source.label}</option>);
}

function ElementStates({records,list,onChange}: {records:readonly TableRow[];list:DraftRecord[];onChange:(list:DraftRecord[])=>void}) {
  const targets=pipeOptions(records);
  return <>
    {list.map((row,i)=>{
      const k = "Test input "+(i+1);
      const set = (key:string,value:unknown)=>onChange(replaceAt(list,i,member(row,key,value)));
      const choices = reuseChoices(records,row.element);
      return <fieldset key={i}><legend>{k}</legend>
        <Text label={k+" ID"} value={row.id} onChange={v=>set("id",v)}/>
        <Text label={k+" pipe"} value={row.element} choices={targets.map(t=>t.value)} onChange={v=>{
          // Why: Reuse references belong only to the original element.
          const next=member(row,"element",v);
          for (const field of links) delete next[field];
          onChange(replaceAt(list,i,next));
        }}/>
        <Quantity label={k+" temperature"} dimension="temperature" value={row.temperature} onChange={v=>set("temperature",v)}/>
        <Quantity label={k+" gauge pressure"} dimension="pressure" value={row.pressure} onChange={v=>set("pressure",v)}/>
        <Text label={k+" contents"} value={row.contents_name} onChange={v=>set("contents_name",v)}/>
        <Quantity label={k+" contents density"} dimension="density" value={row.contents_density} onChange={v=>set("contents_density",v)}/>
        {choices.map(({link,name,sources})=>{
          const selected = typeof row[link]==="string" ? row[link] : "";
          if (!sources.length && !selected) return null;
          const label = k+" reuse "+name;
          return <label key={link}>{label}
            <select aria-label={label} value={selected} onChange={event=>set(link,event.currentTarget.value)}>
              <option value="">Not provided</option>
              {assignmentOptions(sources)}
              {selected && !sources.some(source=>source.id===selected) &&
                <option value={selected}>{selected} · Incomplete assignment</option>}
            </select>
          </label>;
        })}
        <button type="button" onClick={()=>onChange(list.filter((_,n)=>n!==i))}>Remove {k}</button>
      </fieldset>;
    })}
    <button type="button" onClick={()=>onChange([...list,{}])}>Add test input</button>
    <TemplateFill name="Test input" noun="pipe" list={list} keyName="element" targets={targets}
      onChange={onChange} omit={["id",...links]}/>
  </>;
}

const pair = "Contents and density";

function StoredInput({row,records}: {row:TableRow;records:readonly TableRow[]}) {
  const [field,setField] = useState("");
  const options = reuseChoices(records,row.fields.element?.entered?.value).filter(option=>option.sources.length);
  const reuse = options.find(option=>option.label===field);
  const separate = ownFields.filter(key=>!row.fields.reuse_contents?.entered || !key.startsWith("contents_"));
  const prior = reuseOptions.find(option=>option.fields.includes(field===pair ? "contents_name" : field));
  const units = field==="temperature" ? ["degC","degF","K","degR"] :
    field==="pressure" ? ["Pa","kPa","MPa","bar","psi"] : ["kg/m^3","lb/in^3"];
  function change(data:FormData):Change {
    const values = reuse ? {[reuse.link]:text(data,"assignment")} : field===pair ?
      {contents_name:text(data,"contents"),contents_density:quantity(data,"replacement")} :
      {[field]:field==="contents_name" ? text(data,"replacement") : quantity(data,"replacement")};
    const remove = (reuse ? reuse.fields : prior ? [prior.link] : []).filter(key=>row.fields[key]?.entered);
    return {operation:"set_field",arguments:{target:row.id,record:row.kind,values,...(remove.length ? {remove} : {})}};
  }
  return <>
    <Current row={row}/>
    <Text label="Test field" value={field} choices={[...separate,pair,...options.map(option=>option.label)]} onChange={setField}/>
    {field && <Commit key={field} label="Change test value" build={change}>
      {reuse ? <>
        <label>Operating assignment
          <select aria-label="Operating assignment" name="assignment" required defaultValue="">
            <option value="">Choose…</option>
            {assignmentOptions(reuse.sources)}
          </select>
        </label>
        <small>Use this assignment instead of the separate test {reuse.name}.
          {reuse.link==="reuse_contents" && " This replaces both the name and density."}</small>
      </> : <>
        {prior && row.fields[prior.link]?.entered && <small>Entering a separate value stops reuse for this quantity.</small>}
        {field===pair && <Input name="contents" label="New test contents" required/>}
        <Input name="replacement" label={field==="pressure" ? "New gauge pressure" :
          field===pair ? "New test density" : "New test value"} required units={field==="contents_name" ? undefined : units}/>
      </>}
    </Commit>}
    <Commit label="Remove test input" build={()=>({operation:"assign_test_values",arguments:{target:row.id}})}/>
  </>;
}

export function LoadReferenceStateInputs({records,loadCase}:Props) {
  const [list,setList] = useState<DraftRecord[]>([]);
  const [selected,setSelected] = useState<string>();
  const inventory = useId();
  const stored = assignments(records,loadCase.id);
  const cases = records.filter(row=>row.kind==="case" && row.id!==loadCase.id && assignments(records,row.id).length);
  return <section aria-label="Test inputs">
    <span id={inventory}>Stored test inputs</span>
    <output aria-labelledby={inventory}>{stored.map(row=>row.id).join(", ") || "None"}</output>
    {stored.map(row=><div key={row.id}>
      <button type="button" aria-expanded={selected===row.id}
        onClick={()=>setSelected(selected===row.id ? undefined : row.id)}>Test input {row.id}</button>
      {selected===row.id && <StoredInput row={row} records={records}/>}
    </div>)}
    <Commit label="Apply test inputs" build={()=>testValueChanges(records,loadCase.id,list)}>
      <p>Use separate test values, or choose operating inputs on the same pipe.</p>
      <ElementStates records={records} list={list} onChange={setList}/>
      {cases.length>0 && <CopyFromCase what="test inputs" cases={cases.map(row=>({value:row.id,label:row.id}))}
        note="Copy replaces this draft. Enter new IDs for the copied values."
        onCopy={id=>{setList(copyTestValues(records,id));return "Test inputs copied from "+id+".";}}/>}
    </Commit>
  </section>;
}

const behaviour = ["as_designed","locked","left_out"];
const keepUnanswered = "Keep unanswered";
const springFamilies = new Map([
  ["linear_spring","Linear spring"],
  ["spring_hanger","Spring hanger"],
  ["variable_spring_hanger","Variable spring hanger"],
  ["constant_effort_support","Constant-effort hanger"]
]);

function identity(row:TableRow) {
  const name=rowName(row);
  return name===row.id ? row.id : name+" ("+row.id+")";
}

function spring(row:TableRow) {
  const family=row.fields.family?.entered?.value;
  return typeof family==="string" && springFamilies.has(family);
}

function supportName(row:TableRow) {
  const family=row.fields.family?.entered?.value;
  const node=row.fields.node?.entered?.value;
  const kind=typeof family==="string" ? springFamilies.get(family) ?? label(family) : "Family not entered";
  return [kind,identity(row),node && "Node "+node].filter(Boolean).join(" · ");
}

type Pair = {support:TableRow; choice?:TableRow};
type Answer = Pair & {id:string; value:string};
type Plan = {answer:Answer; change:Change};

function heldOffer(choice?:TableRow) {
  return choice?.fields.behaviour?.offered==="as_designed";
}

function choiceCommands(offered:Props["offered"]) {
  const {fields,offer}=routes(offered,"support_choice");
  const edit=fields.get("behaviour");
  const modify=edit?.action==="modify" ? edit.command : undefined;
  const override=fields.get("friction_override");
  const repair=override?.action==="modify" ? override.command : undefined;
  let create:{command:string;unanswered:boolean}|undefined, remove:string|undefined;
  for (const [command,description] of offered) {
    const operation=description.operation as {action:string;record?:string;fields?:string[];unanswered?:string}|undefined;
    if (operation?.record!=="support_choice") continue;
    if (operation.action==="delete") remove=command;
    if (operation.action==="create" && ["case","support","behaviour"].every(field=>operation.fields?.includes(field))) {
      create={command,unanswered:operation.unanswered==="behaviour"};
    }
  }
  function options(choice?:TableRow) {
    if (!choice) return create ? behaviour : [];
    if (!modify && choice.fields.behaviour?.entered?.value==="as_designed") return [];
    return behaviour.filter(value=>heldOffer(choice) && value==="as_designed" ? offer : modify);
  }
  return {create,remove,modify,offer,options,repair};
}

function CaseBehaviour({support,choice}:Pair) {
  const id=useId();
  const entered=choice?.fields.behaviour?.entered;
  const value=entered?.value;
  const offer=heldOffer(choice) ? "Stored default" : "Default offer";
  return <li>
    <span id={id}>{support.id} · Case behaviour</span>
    <small>{supportName(support)}</small>
    <output aria-labelledby={id}>{entered?.source.pending && <strong>Pending · </strong>}{typeof value==="string" ? "Entered · "+label(value) :
      offer+" · As designed (not entered)"}</output>
  </li>;
}

function planChoices({offered,records,project,loadCase}:Props, answers:Answer[]):Plan[] {
  const ids=new Set([project.id,...records.map(row=>row.id)]);
  const commands=choiceCommands(offered);
  let position=records.length;
  return answers.map(answer=>{
    const {support,choice,id,value}=answer;
    const keep=value===keepUnanswered && !choice && answers.length===1 && commands.create?.unanswered && spring(support);
    if (!keep && !behaviour.includes(value)) throw Error("Choose behaviour for "+support.id+".");
    if (!choice) {
      if (!commands.create) throw Error("Cannot add a support choice.");
      if (!id.trim() || ids.has(id)) throw Error("Enter a unique ID for the support choice on "+support.id+".");
      ids.add(id);
      const values={case:loadCase.id,support:support.id};
      const input=keep ? {values,unanswered:"behaviour"} : {values:{...values,behaviour:value}};
      return {answer,change:{operation:commands.create.command,arguments:{target:id,position:position++,...input}}};
    }
    if (choice.fields.behaviour?.entered?.value===value) throw Error("Already entered for "+support.id+".");
    if (heldOffer(choice) && value==="as_designed") {
      if (!commands.offer) throw Error("Cannot accept the stored offer for "+support.id+".");
      return {answer,change:{operation:commands.offer,arguments:{target:id,field:"behaviour"}}};
    }
    if (!commands.modify) throw Error("Cannot change behaviour for "+support.id+".");
    return {answer,change:{operation:commands.modify,arguments:{record:"support_choice",target:id,values:{behaviour:value}}}};
  });
}

function ReviewLine({title,loadCase,support,choice,value}:Pair & {title:string;loadCase:TableRow;value:string}) {
  const id=useId();
  const description=value===keepUnanswered ? "Keep unanswered · As designed remains the default offer (not entered)" :
    value ? label(value) : "Choose behaviour";
  return <div>
    <span id={id}>{title}</span>
    <output aria-labelledby={id}>Case {identity(loadCase)} · {supportName(support)} · {description}
      {choice?.fields.behaviour?.entered?.value===value ? " (already entered)" :
        heldOffer(choice) && value==="as_designed" && " (accept stored offer)"}</output>
  </div>;
}

function ParticipationFields({loadCase,support,choice,options}: Pair & {loadCase:TableRow;options:string[]}) {
  const [value,setValue]=useState("");
  return <>
    <Input name="behaviour" label={choice ? "Behaviour for "+choice.id : "Behaviour"} options={options}
      onChoice={(_,next)=>setValue(next)} required/>
    {spring(support) && options.includes("as_designed") &&
      <small>As designed is the default offer. Select it explicitly to enter it.</small>}
    <ReviewLine title={choice ? "Change to "+choice.id : "Choice to add"}
      loadCase={loadCase} support={support} choice={choice} value={value}/>
  </>;
}

const groupChoice="Use group choice";

type Member = Pair & {options:string[]};

function GroupMember({support,choice,index,options,group}:Member & {index:number;group:string}) {
  const [included,setIncluded]=useState(false);
  const canUseGroup=options.length===behaviour.length || options.includes(group);
  return <fieldset>
    <legend>{supportName(support)}</legend>
    <Input name={"pick"+index} label={"Apply to "+support.id} options={canUseGroup ? [groupChoice,...options] : options}
      onChoice={(_,value)=>setIncluded(!!value)}/>
    {included && !choice && <Input name={"id"+index} label={"Choice ID for "+support.id} required/>}
  </fieldset>;
}

function GroupChoices({pairs,...props}:Props & {pairs:Member[]}) {
  const summary=useId();
  const [review,setReview]=useState<Plan[]>();
  const [failure,setFailure]=useState("");
  const [common,setCommon]=useState("");
  const options=behaviour.filter(value=>pairs.some(pair=>pair.options.includes(value)));
  function prepare(data:FormData) {
    const group=String(data.get("group") ?? "");
    const answers=pairs.flatMap(({support,choice},i)=>{
      const pick=data.get("pick"+i);
      if (!pick) return [];
      if (pick===groupChoice && !group) throw Error("Choose the group behaviour for "+support.id+".");
      const id=choice?.id ?? String(data.get("id"+i) ?? "");
      return [{support,choice,id,value:pick===groupChoice ? group : String(pick)}];
    });
    if (answers.length<2) throw Error("Choose at least two supports for the group.");
    return planChoices(props,answers);
  }
  return <>
    <form className="entry-edit" onChange={()=>{setReview(undefined);setFailure("");}} onSubmit={event=>{
      event.preventDefault();
      try {setReview(prepare(new window.FormData(event.currentTarget)));}
      catch (error) {setReview(undefined);setFailure(String(error));}
    }}>
      <p>Choose a behaviour for each selected support or use the group choice. Leave a support blank to keep it unchanged.</p>
      <Input name="group" label="Group behaviour" options={options} onChoice={(_,value)=>setCommon(value)}/>
      {options.includes("as_designed") &&
        <small>As designed is the default offer. Confirming it accepts the stored offer where one exists.</small>}
      {pairs.map((pair,i)=><GroupMember key={pair.support.id} {...pair} index={i} group={common}/>)}
      {failure && <p role="alert">{failure}</p>}
      <button type="submit">Review support choices</button>
    </form>
    <span id={summary}>Group review</span>
    <output aria-labelledby={summary}>{review ? review.length+" changes" : "Review required"}</output>
    {review && <Commit label="Confirm support choices" build={()=>review.map(item=>item.change)}>
      {review.map(({answer})=><ReviewLine key={answer.support.id} loadCase={props.loadCase} {...answer}
        title={(answer.choice ? "Change choice " : "Add choice ")+answer.id}/>)}
    </Commit>}
  </>;
}

function AddChoice({available,unanswered,...props}:Props & {available:TableRow[];unanswered:boolean}) {
  const [target,setTarget]=useState("");
  const selected=available.find(row=>row.id===target);
  return <Commit label="Add support choice" build={data=>{
    if (!selected || text(data,"support")!==selected.id) throw Error("Choose a support for this case.");
    return planChoices(props,[{support:selected,id:text(data,"choiceId"),value:text(data,"behaviour")}])[0].change;
  }}>
    <Input name="choiceId" label="Support choice ID" required/>
    <Input name="support" label="Case support" options={available.map(row=>row.id)}
      onChoice={(_,next)=>setTarget(next)} required/>
    {selected && <ParticipationFields key={selected.id} loadCase={props.loadCase} support={selected}
      options={unanswered && spring(selected) ? [...behaviour,keepUnanswered] : behaviour}/>}
  </Commit>;
}

function OrphanedOverride({loadCase,support,choice,command}:{
  loadCase:TableRow;support:TableRow;choice:TableRow;command?:string;
}) {
  const [review,setReview]=useState(false);
  const id=useId();
  const value=choice.fields.friction_override.entered!.value;
  return <section aria-label={"Orphaned override "+choice.id}>
    <p>{support.id} is not a friction support. Its stored override cannot apply.</p>
    {command && <button type="button" aria-expanded={review} onClick={()=>setReview(!review)}>
      {review ? "Cancel repair "+choice.id : "Review orphaned override "+choice.id}
    </button>}
    {review && command && <Commit label={"Clear orphaned override "+choice.id} build={()=>({
      operation:command,arguments:{record:"support_choice",target:choice.id,values:{},remove:["friction_override"]}
    })}>
      <span id={id}>Clear override on {choice.id}</span>
      <output aria-labelledby={id}>Case {identity(loadCase)} · {supportName(support)} · Remove only friction override · {value ? "Acts" : "Does not act"}</output>
      <small>Keep the support choice, behaviour, notes and other fields.</small>
    </Commit>}
  </section>;
}

export function CaseSupportChoices(props:Props) {
  const {records,loadCase,offered}=props;
  const [group,setGroup]=useState(false);
  const choices=records.filter(row=>row.kind==="support_choice" && row.fields.case?.entered?.value===loadCase.id);
  const assigned=new Map(choices.map(row=>[row.fields.support?.entered?.value,row]));
  const supports=records.filter(row=>row.kind==="support");
  const byId=new Map(supports.map(row=>[row.id,row]));
  const springs=supports.filter(spring).map(support=>({support,choice:assigned.get(support.id)}));
  // Why: Keep draft records with no family editable without calling them springs or offering a default.
  const eligible=(row:TableRow)=>!row.fields.family?.entered || spring(row);
  const available=supports.filter(row=>!assigned.has(row.id) && eligible(row));
  const commands=choiceCommands(offered);
  const {remove}=commands;
  const pairs=springs.map(pair=>({...pair,options:commands.options(pair.choice)})).filter(pair=>pair.options.length);
  return <section aria-label="Case support choices">
    {springs.length>0 ? <>
      <h4>Springs and hangers in case {identity(loadCase)}</h4>
      <ul>{springs.map(pair=><CaseBehaviour key={pair.support.id} {...pair}/>)}</ul>
    </> : <p>No supports are identified as springs or hangers.</p>}
    {pairs.length>1 && <button type="button" aria-expanded={group} onClick={()=>setGroup(!group)}>
      {group ? "Cancel group choices" : "Choose for several supports"}
    </button>}
    {group && <GroupChoices {...props} pairs={pairs}/>}
    {choices.map(row=>{
      const ref=row.fields.support?.entered?.value;
      const support=typeof ref==="string" ? byId.get(ref) : undefined;
      const options=commands.options(row);
      return <article key={row.id}>
        <h4>Support choice {row.id}</h4>
        <Current row={row}/>
        {!group && support && eligible(support) && options.length>0 &&
          <Commit label={"Change support choice "+row.id} build={data=>planChoices(props,[
            {support,choice:row,id:row.id,value:text(data,"behaviour")}
          ])[0].change}>
            <ParticipationFields loadCase={loadCase} support={support} choice={row} options={options}/>
          </Commit>}
        {row.fields.friction_override?.entered && support && support.fields.family?.entered?.value!=="friction" ?
          <OrphanedOverride loadCase={loadCase} support={support} choice={row} command={commands.repair}/> :
          row.fields.friction_override ? <small>Removing this record would also remove its friction override.</small> :
          !group && remove && <Commit label={"Remove support choice "+row.id}
            build={()=>({operation:remove,arguments:{target:row.id}})}>
            <small>Remove the whole choice for case {identity(loadCase)} · {support ? supportName(support) : "Support not entered"}.</small>
          </Commit>}
      </article>;
    })}
    {!group && available.length>0 && commands.create &&
      <AddChoice {...props} available={available} unanswered={commands.create.unanswered}/>}
  </section>;
}
