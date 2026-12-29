import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

const file = "steps/DEL-10-05/spring-offers.json";
const read = path => JSON.parse(readFileSync(new URL(path,import.meta.url)));
const plan = read(file);
const person = {author:"person",origin:{kind:"entered"},pending:false};
const entered = value => ({entered:{value,source:person}});
const fields = (doc,id) => doc.records.find(row=>row.id===id).fields;
const documents = {model:true,pack:false};

// Why: Snubbers offer resisted loads on the case itself, outside the spring choice record.
function population() {
  const {records,types} = read("../../crates/model-records/schemas/records.json");
  const choices = records.support_choice.fields;
  const defaults = Object.entries(choices).filter(([,type])=>types[type].offer);
  assert.deepEqual(defaults.map(([field,type])=>[field,types[type].offer]),[["behaviour","as_designed"]]);
  const support = records.support.fields;
  const families = ["linear_spring",...types[support.hanger_type].of];
  const supports = plan.setup.filter(step=>step.operation==="create_support").map(step=>step.arguments);
  assert.equal(new Set(families).size,4);
  assert.deepEqual(supports.map(s=>s.values.family).sort(),families.sort());
  for (const family of families) assert.ok(types[support.family].of.includes(family),family);
  return supports.map(s=>s.target);
}

// Why: IF-02 hashes the canonical document. This fixture has only ASCII keys and integer quantities.
function stateOf(document) {
  const text = JSON.stringify(document,(_,value)=>
    value && typeof value==="object" && !Array.isArray(value)
      ? Object.fromEntries(Object.keys(value).sort().map(key=>[key,value[key]]))
      : value);
  return createHash("sha256").update(text).digest("hex");
}

function check(actions,observations,supports) {
  const document = {schema_version:"1.0.0",project:{kind:"project",id:"project",source:person,fields:{}},records:[]};
  const kinds = {create_support:"support",create_load_case:"case",create_node:"node"};
  const changes = plan.setup.map(({operation,id,arguments:{position,target,values}})=>{
    assert.equal(position,document.records.length);
    const entries = Object.entries(values).map(([key,value])=>[key,entered(value)]);
    document.records.push({kind:kinds[operation],id:target,source:person,fields:Object.fromEntries(entries)});
    return {operation,id,target};
  });
  const history = [{step:1,applied:true,author:"person",request:"fixture",scope:null,documents,changes}];
  const reads = actions.filter(a=>["read_model","read_history"].includes(a.tool?.name));
  let revision=2, index=0;
  function expect(id,doc) {
    const model=reads[index++], log=reads[index++];
    assert.equal(model?.id,id+"-model");
    assert.equal(log?.id,id+"-history");
    assert.equal(model.tool.result.revision,revision,id);
    assert.deepEqual(model.tool.result.document,doc,id+" document");
    assert.equal(model.tool.result.state,stateOf(doc),id+" state");
    assert.equal(log.tool.result.model,revision,id);
    assert.equal(log.tool.result.pack,1,id+" pack revision");
    assert.deepEqual(log.tool.result.steps,history,id+" history");
  }
  function shown(id,label,value) {
    const observation=observations.get(id);
    assert.equal(observation?.label,label,id);
    assert.equal(observation.value,value,id);
  }
  function commit(id,operation,target,doc,tool) {
    const change={id:tool ? tool.input.id : "entry-0",operation,target};
    const scope=tool ? {session:"window",sequence:tool.key.sequence} : null;
    history.push({step:history.length+1,applied:true,author:tool ? "assistant" : "person",
      request:tool ? tool.key.request : "window",scope,documents,changes:[change]});
    revision++;
    expect(id,doc);
  }
  function travel(id,applied,doc) {
    history.at(-1).applied=applied;
    revision++;
    expect(id,doc);
  }
  expect("initial",document);
  const held="Stored default · As designed (not entered)";
  for (const support of supports) {
    const target="pick-"+support, label=support+" · Case behaviour";
    shown("unheld-"+support,label,"Default offer · As designed (not entered)");
    shown("blank-"+support,"Behaviour","Choose…");
    expect("absent-"+support,document);
    // Why: The blank submission must leave no pairing until Keep unanswered is chosen explicitly.
    shown("keep-"+support,"Behaviour","Keep unanswered");
    document.records.push({kind:"support_choice",id:target,source:person,fields:{
      case:entered("case-a"),support:entered(support),behaviour:{offered:"as_designed"}
    }});
    commit("kept-"+support,"create_support_choice",target,document);
    shown("marked-"+support,label,held);
    shown("empty-"+support,target+" · Behaviour","Not entered");
    shown("before-name-"+support,"Behaviour for "+target,"Choose…");
  }
  // Why: An unrelated edit tests retention without choosing any behaviour.
  const start=plan.steps.findIndex(s=>s.id==="show-"+supports.at(-1)+"-case");
  const end=plan.steps.findIndex(s=>s.id==="save-name");
  assert.deepEqual(plan.steps.slice(start+1,end).filter(s=>s.select || s.enter || s.click).map(s=>s.id),
    ["label-only","rename"]);
  expect("review-name",document);
  let named=structuredClone(document);
  fields(named,"case-a").name=entered("Held");
  commit("named","set_field","case-a",named);
  travel("undo-name",false,document);
  travel("redo-name",true,named);

  for (const support of supports) {
    const target="pick-"+support, label=support+" · Case behaviour";
    shown("preserved-"+support,label,held);
    shown("unchosen-"+support,"Behaviour for "+target,"Choose…");
    expect("review-"+support,named);
    const proposal=stateOf(named)+":"+target+".behaviour";
    for (const author of ["person","assistant"]) {
      const pending=author==="assistant";
      const id=author+"-"+support;
      const tool=pending ? actions.find(a=>a.id==="use-"+support)?.tool : undefined;
      if (pending) {
        assert.equal(tool?.name,"use_offered_value");
        assert.deepEqual(tool.before,{revision,state:stateOf(named)});
        assert.deepEqual(tool.input.arguments,{target,field:"behaviour"});
      }
      const next=structuredClone(named);
      const source={author,pending,origin:{kind:"proposed",proposal}};
      fields(next,target).behaviour.entered={value:"as_designed",source};
      commit(id,"use_offered_value",target,next,tool);
      shown((pending ? "proposed-" : "entered-")+support,label,(pending ? "Pending · " : "")+"Entered · As designed");
      travel("undo-"+id,false,named);
      travel("redo-"+id,true,next);
      if (pending) {
        // Why: Each later acceptance must preserve all earlier pending answers.
        named=next;
      } else {
        travel("restore-"+support,false,named);
        shown("restored-offer-"+support,label,held);
      }
    }
  }
  assert.equal(index,reads.length);
  return index/2;
}

export function verifySpringOffers(results) {
  assert.equal(results.window,"product");
  const launches=results.launches.filter(l=>l.file===file);
  assert.equal(launches.length,1,"spring-offers launch");
  const [{actions,failures}]=launches;
  assert.deepEqual(failures,[]);
  const steps=results.steps.filter(s=>s.file===file);
  assert.deepEqual(steps.map(s=>s.id),plan.steps.map(s=>s.id));
  assert.deepEqual(actions.map(a=>a.id),steps.map(s=>s.id));
  assert.ok(steps.every(s=>s.status==="passed" && s.falsified==="failed"));
  const observations=new Map(steps.map(s=>[s.id,s.observed[0]]));
  const supports=population();
  const count=check(actions,observations,supports);
  const rejectedAt = label => error => error instanceof assert.AssertionError && error.message.startsWith(label);
  const historyIndex=actions.findIndex(a=>a.id==="named-history");
  const changedPack=structuredClone(actions[historyIndex]);
  changedPack.tool.result.pack++;
  assert.throws(()=>check(actions.with(historyIndex,changedPack),observations,supports),rejectedAt("named pack revision"));
  const namedIndex=actions.findIndex(a=>a.id==="named-model");
  for (const support of supports) {
    const id="preserved-"+support;
    const unmarked=new Map(observations).set(id,{...observations.get(id),value:"As designed"});
    assert.throws(()=>check(actions,unmarked,supports),rejectedAt(id));
    const silent=structuredClone(actions[namedIndex]);
    fields(silent.tool.result.document,"pick-"+support).behaviour.entered=entered("as_designed").entered;
    assert.throws(()=>check(actions.with(namedIndex,silent),observations,supports),rejectedAt("named document"));
  }
  return count;
}
