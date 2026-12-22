import "../../test/dom.js";
import {afterEach,it} from "node:test";
import assert from "node:assert/strict";
import {cleanup,fireEvent,render,screen,waitFor} from "@testing-library/react";
import type {TableRow} from "@swbpipe/tables";
import type {EntryProps} from "../entry/types.js";
import {DisplayUnits,type DisplayQuantityRequest} from "./index.js";
import {displayDimension} from "./targets.js";

afterEach(cleanup);

const source = {author:"assistant",pending:true,origin:{kind:"entered_by_assistant"}};
const entry = (value: string | {value:number;unit:string}) => ({entered:{value,source}});
const project:TableRow = {id:"study",kind:"project",source,fields:{display_length:entry("in")}};
const node:TableRow = {id:"node:1",kind:"node",source,fields:{x:entry({value:0.0254,unit:"m"}),y:entry({value:-0,unit:"in"})}};
const temperature:TableRow = {id:"thermal",kind:"temperature_load",source,fields:{
  temperature:entry({value:0,unit:"degC"}),interval:entry({value:10,unit:"degC"}),
}};
const choose = (name:string,value:string)=>fireEvent.change(screen.getByLabelText(name),{target:{value}});
const displayed = (field:string)=>screen.getByLabelText("Displayed "+field).textContent;

function setup() {
  const batches: DisplayQuantityRequest[][] = [];
  const read:EntryProps["read"] = async (name,args)=>{
    assert.equal(name,"convert_quantities");
    const items=args.items as DisplayQuantityRequest[];
    batches.push(items);
    return {items:items.map(item=>{
      let value=item.value;
      if (item.to_unit === "in" && item.from_unit==="m") value=1;
      if (item.to_unit === "degF") value=item.dimension_id === "temperature_interval" ? 18 : 32;
      return {id:item.id,status:"converted",value,unit:item.to_unit};
    })};
  };
  const props = {read,revision:1,project,records:[node,temperature],offered:new Map()};
  const view = render(<DisplayUnits {...props}/>);
  return {view,batches,props};
}

it("reads the selected record, retaining original units and pending status beside native conversions",async()=>{
  const before=JSON.stringify(node);
  const {batches}=setup();
  choose("Display record",node.id);
  assert.equal(screen.getByLabelText("node:1 · X").textContent,"0.0254 m");
  assert.equal(screen.getByLabelText("node:1 · Y").textContent,"-0 in");
  assert.equal(screen.getAllByText(/Pending/).length,2);
  assert.equal(batches.length,0);
  choose("Display units","project");
  await waitFor(()=>assert.equal(displayed("X"),"1 in"));
  assert.equal(displayed("Y"),"-0 in");
  assert.ok(Object.is(batches[0][1].value,-0));
  assert.equal(screen.getByLabelText("node:1 · X").textContent,"0.0254 m");
  assert.equal(JSON.stringify(node),before);
  choose("Display units","entered");
  assert.equal(screen.queryByLabelText("Displayed X"),null);
});

it("uses the project's stated units, preserving entered values for a missing choice",async()=>{
  const {view,batches,props}=setup();
  choose("Display units","project");
  choose("Display record",temperature.id);
  assert.equal(screen.getAllByText(/no project catalog target/).length,2);
  assert.equal(batches.length,0);
  view.rerender(<DisplayUnits {...props} revision={2}
    project={{...project,fields:{display_temperature:entry("degF")}}}/>);
  await waitFor(()=>assert.equal(displayed("Temperature"),"32 degF"));
  assert.equal(displayed("Interval"),"18 degF");
  assert.deepEqual(batches[0].map(x=>x.dimension_id),["temperature","temperature_interval"]);
  assert.equal(screen.getByLabelText("thermal · Interval").textContent,"10 degC");
});

it("keeps quantity meaning where symbols overlap and leaves unsupported units untouched",()=>{
  assert.equal(displayDimension("elastic_modulus","GPa"),"stress");
  assert.equal(displayDimension("pressure","GPa"),"pressure");
  assert.equal(displayDimension("y","N/m"),"force_per_length");
  assert.equal(displayDimension("spring_stiffness","N/m"),"linear_stiffness");
  assert.equal(displayDimension("interval","K"),"temperature_interval");
  assert.equal(displayDimension("temperature","K"),"temperature");
  assert.equal(displayDimension("unclassified","unknown"),"");
});
