import {assert,click,edit,entered,fireEvent,row,screen,test,trial} from "./trial.js";

test("file bytes stay with the line, valve and support and cannot supply or overwrite an entered value",async()=>{
  const values = ["  P=5 MPa  ","\uFEFF OUtLet\r\n90°C "," Steel 10 mm "];
  const records = ["line","valve","support"].map((kind,index)=>({
    ...row(kind,kind,{name:entered("Label")}),
    kept:[{id:"a"+index,file:"source",source_record:"r"+index,key:"Material",kind:"free_text",
      bytes:[...new TextEncoder().encode(values[index])]}],
  }));
  const t = await trial(records);
  for (const [index,item] of records.entries()) {
    click("Select "+item.kind+" "+item.id);
    const attribute = screen.getByRole("textbox",{name:"Material"});
    assert.equal(attribute.getAttribute("aria-readonly"),"true");
    assert.equal(attribute.textContent,values[index]);
    assert.equal(attribute.dataset.attributeId,"a"+index);
    const details=screen.getByRole("region",{name:"Record details"});
    const fields=[...details.querySelectorAll<HTMLElement>("[data-field]")];
    assert.ok(fields.some(field=>field.dataset.field!=="name"));
    for (const field of fields) {
      assert.equal(field.querySelector(".record-value")?.textContent,
        field.dataset.field==="name" ? "Label" : "Not entered",field.dataset.field);
    }
    fireEvent.keyDown(attribute,{key:"a"});
    fireEvent.paste(attribute,{clipboardData:{getData:()=>"changed"}});
    assert.equal(attribute.textContent,values[index]);
    screen.getByText("source · r"+index);
  }
  assert.equal(t.edits.length,0);
  click("Select valve valve");
  await edit("Name","New label");
  assert.deepEqual(t.edits[0].args,{target:"valve",record:"valve",values:{name:"New label"}});
  assert.equal(screen.getByRole("textbox").textContent,values[1]);
});
