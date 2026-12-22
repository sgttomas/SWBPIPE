/** The displayed coordinates are the ones the form takes and the create_node operation emits. */
import {assert,describe,it,enter,trial,screen,input,fireEvent,click,waitFor,within,convert} from "./trial.js";
import {computeDirectionEnd,emptyDirectionDraft,type DirectionDraft} from "./directionArithmetic.js";
const P = "Reconnect point";

function openReconnect() {
  const result = trial();
  enter("Geometry tool", "reconnect");
  enter("Source pipe run","pipe:H");
  enter("Reconnect end", "to");
  fireEvent.click(screen.getByRole("button",{name:"To a new point"}));
  enter("New point unit","ft");
  return result;
}

describe("end point from a slope in the reconnect form", () => {
  it("states that the slope is not saved and requires the up direction", async () => {
    openReconnect();
    const aid = screen.getByRole("group", { name: P+": end point from a length and direction" });
    assert.match(aid.textContent!,/direction, angle or slope is not saved/);
    enter(P+": Entry method", "slope");
    assert.equal(input(P+": Up direction").value,"");
    assert.equal(input(P+": Along the horizontal direction the line").value,"");
    assert.equal(input(P+": Slope 1 in n: rise or fall over the horizontal run, n").value,"");
    enter(P+": Horizontal run", "137.3");
    enter(P+": Length unit", "in");
    enter(P+": Horizontal direction X", "3");
    enter(P+": Horizontal direction Y", "-1");
    enter(P+": Horizontal direction Z", "0");
    enter(P+": Slope 1 in n: rise or fall over the horizontal run, n", "96");
    enter(P+": Along the horizontal direction the line", "falls");
    await within(aid).findByText(/State which global direction is up/);
    assert.equal((within(aid).getByRole("button") as HTMLButtonElement).disabled,true);
  });

  it("has no start until the moving end is chosen", () => {
    trial();
    enter("Geometry tool", "reconnect");
    enter("Source pipe run","pipe:H");
    fireEvent.click(screen.getByRole("button",{name:"To a new point"}));
    assert.ok(screen.getByText(/Choose the source pipe and which end moves/));
  });

  const angle: DirectionDraft = { ...emptyDirectionDraft("m"), mode: "angle", length: "2.71", direction: { x: "0", y: "1", z: "0" }, up: "+z", angle: "7.5", angleUnit: "deg" };
  const slope: DirectionDraft = { ...emptyDirectionDraft("in"), mode: "slope", length: "137.3", direction: { x: "3", y: "-1", z: "0" }, up: "+z", slopeN: "96", slopeSense: "falls" };
  for (const entry of [angle,slope]) it(entry.mode+": displayed and emitted coordinates are bit-identical",async () => {
    const {calls} = openReconnect();
    enter(P+": Entry method", entry.mode);
    enter(entry.mode === "slope" ? P+": Horizontal run" : P+": Length along the element", entry.length);
    enter(P+": Length unit", entry.lengthUnit);
    for (const axis of ["x","y","z"] as const) enter(P+": Horizontal direction "+axis.toUpperCase(),entry.direction[axis]);
    enter(P+": Up direction", entry.up);
    if (entry.mode === "angle") { enter(P+": Angle from the horizontal (positive rises)", entry.angle); enter(P+": Angle unit", entry.angleUnit); }
    else { enter(P+": Slope 1 in n: rise or fall over the horizontal run, n", entry.slopeN); enter(P+": Along the horizontal direction the line", entry.slopeSense); }
    const use = screen.getByRole("button", { name: "Use these coordinates for the reconnect point" }) as HTMLButtonElement;
    await waitFor(() => assert.equal(use.disabled,false));
    const [, ...readout] = /X (\S+), Y (\S+), Z (\S+)$/.exec(screen.getByLabelText(P+": Computed end point").textContent!)!;
    fireEvent.click(use);
    const fields = ["X","Y","Z"].map(axis => input("New point "+axis).value);
    enter("New node ID","node:R1");
    await click("Reconnect pipe");
    const emitted = calls[0].changes[0].arguments.values as Record<string,{value:number;unit:string}>;
    const computed = (await computeDirectionEnd(entry,{x:20,y:-3.7,z:9},"ft",convert)).position;
    (["x","y","z"] as const).forEach((axis,i) => {
      const values = [Number(readout[i]),Number(fields[i]),emitted[axis].value];
      assert.deepEqual(values.map(value => Object.is(value,computed[axis])),[true,true,true]);
      assert.equal(emitted[axis].unit,"ft");
    });
    if (entry.mode === "slope") assert.ok(Math.abs(emitted.z.value-(9-137.3/12/96)) < 1e-14);
  });
});
