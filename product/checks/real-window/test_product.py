from copy import deepcopy
from importlib import import_module
import json
import runpy
from pathlib import Path
import subprocess
import tempfile
import unittest

from product.checks import changeset, policy, selection

reader = import_module("product.checks.real-window.product_window")
executable = reader.executable
verify = reader.verify
EDIT = "product/crates/operations/declarations/update_load.json"


class Product(unittest.TestCase):
    def test_array_length_is_an_exact_observation_on_the_named_array_only(self):
        check = reader.engine_action.match_fields
        data = {"steps": [{"changes": []}], "object": {"length": "long"}, "text": "abc"}
        check(data, {"steps.length": 1, "steps.0.changes.length": 0, "object.length": "long"})
        for path, value in [("steps.length", 0), ("steps.length", True), ("steps.length", "1"),
                            ("steps.LENGTH", 1), ("steps.00.changes.length", 0), ("steps.1.changes.length", 0),
                            ("steps.0.length", 1), ("missing.length", 0), ("text.length", 3),
                            ("steps.length.length", 1), ("object.length", 1)]:
            with self.subTest(path=path, value=value), self.assertRaises(ValueError):
                check(data, {path: value})


    def test_reduced_commands_do_not_require_an_absent_confirmation(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "checks/real-window/engine_action.py"
            path.parent.mkdir(parents=True)
            path.write_bytes(Path(reader.engine_action.__file__).read_bytes())
            judge = runpy.run_path(str(path))
            self.assertFalse(judge["is_confirmation"]("add"))
            declaration = judge["DECLARATION"]
            with self.assertRaises(FileNotFoundError):
                judge["is_confirmation"](declaration.stem)
            declaration.parent.mkdir(parents=True)
            declaration.write_text(json.dumps(dict(name=declaration.stem, effect={"action": "modify"})))
            with self.assertRaisesRegex(ValueError, "Invalid confirmation"):
                judge["is_confirmation"](declaration.stem)

    def test_unchanged_confirmation_requires_the_original_pending_entry_and_matching_event(self):
        name = reader.engine_action.DECLARATION.stem
        request = dict(id="q", request="verify", expected={"model": 4}, arguments={"target": "tip", "field": "x"})
        step = dict(call=dict(via="engine", tool=name, arguments=request),
                    toolCheck=dict(effect="change", fields={"model": 5}))
        key = dict(request="verify", session="window", sequence=1)
        entry = dict(value={"value": 1, "unit": "in"}, source=dict(pending=True, author="assistant"))
        record = dict(id="tip", fields={"x": {"entered": entry}})
        snapshot = dict(record=record)
        change = dict(operation=name, author="assistant", target="tip", request="verify",
                      entries={"x": entry}, records=[dict(before=snapshot, after=deepcopy(snapshot))])
        event = dict(event="change", model=5, operation=name, author="assistant", request="verify", change=deepcopy(change))
        before = dict(revision=4, state="a"*64)
        after = dict(revision=5, state=before["state"])
        tool = dict(route="engine", name=name, key=key, started=key, ended=key, before=before, after=after,
                    visible=after, input=request, events=[event], result=dict(model=5, changes=[change]), refusal=None)
        check = reader.engine_action.check
        self.assertEqual(check(step, tool, None, 0), 1)
        for field, value in [("pending", False), ("author", "person"), ("confirmation", {"by": "person"})]:
            bad = deepcopy(tool)
            edit = bad["result"]["changes"][0]
            edit["records"][0]["after"]["record"]["fields"]["x"]["entered"]["source"][field] = value
            bad["events"][0]["change"] = deepcopy(edit)
            with self.assertRaises(ValueError):
                check(step, bad, None, 0)
            edit["entries"]["x"]["source"][field] = value
            bad["events"][0]["change"] = deepcopy(edit)
            with self.assertRaises(ValueError):
                check(step, bad, None, 0)
        for mutation in [dict(events=[dict(event, change=dict(change, target="other"))]),
                         dict(events=[dict(event, author="person")]), dict(before=dict(before, state="b"*64))]:
            with self.assertRaises(ValueError):
                check(step, {**tool, **mutation}, None, 0)
        other = dict(step, call=dict(step["call"], tool="other"))
        substitute = dict(change, operation="other")
        with self.assertRaises(ValueError):
            check(other, dict(tool, name="other", result=dict(model=5, changes=[substitute]),
                              events=[dict(event, operation="other", change=substitute)]), None, 0)

    def test_late_solve_is_for_the_pre_edit_load_and_arrives_only_after_the_new_view(self):
        state = "a"*64
        held = dict(job="B", revision=6, modelState=state)
        delayed = dict(start="hold", target="pull", field="force_y")
        value = dict(value=850, unit="N")
        delivery = dict(job="B", order=[0, 1, 2, 3], author="person", revision=7, model=7, state="b"*64,
                        kind="point_load", entered=value, visible=value, **delayed,
                        source=dict(solve="B", revision=6, state=state, current=False, target="pull",
                                    value=dict(value=1, unit="kN")))
        def solve(job, current):
            native = dict(id=job, revision=6, modelState=state, solved=6, current=True, available=True,
                          worker=88, phase="completed", progress=[dict(state="queued", revision=6)],
                          status=dict(id=job, revision=6, current=current, phase="completed"))
            return dict(job=job, native=native, revision="6", outcome="Completed", progress=["Queued"],
                        panel=f"Job {job} Completed")

        expected = {("test", "first"): {"solve": {}}, ("test", "hold"): dict(id="hold", click="Solve", holdOutcome=True),
                    ("test", "late"): dict(solve=dict(delayed=delayed))}
        def check(evidence=delivery, saved=held, preview="Earlier revision", current=False):
            late = solve("B", current)
            late["native"]["delivery"] = evidence
            late["preview"] = preview
            launch = dict(pid=44, file="test", actions=[dict(id="first", solve=solve("A", True)),
                          dict(id="hold", held=saved), dict(id="late", solve=late)])
            reader.check_actions(launch, expected, False, Path("."), {})

        check()
        for bad in [dict(saved=dict(held, job="A")), dict(preview="Current revision"), dict(current=True)]:
            with self.assertRaises(ValueError):
                check(**bad)
        for bad in [dict(order=[0, 1, 3, 2]), dict(order=[0, True, 2, 3]), dict(target="other"), dict(model=6),
                    dict(source=dict(delivery["source"], solve="A")), dict(source=dict(delivery["source"], value=value)),
                    dict(state=state), dict(visible=dict(value=850, unit="kN"))]:
            with self.assertRaises(ValueError):
                check({**delivery, **bad})

    def test_the_engine_start_receipt_names_the_visible_job(self):
        input = dict(request="build", id="queue", expected=dict(model=3), arguments=dict(mode="sparse_interactive"))
        call = dict(via="engine", tool="solve", arguments=input)
        step = dict(call=call, solve={}, toolCheck=dict(effect="solve", fields=dict(state="queued")))
        key = dict(session="window", request="build", sequence=1)
        view = dict(revision=3, state="b"*64)
        result = dict(job_id="job", state="queued", revision=3, resource=dict(received=False))
        tool = dict(route="engine", name="solve", key=key, started=key, ended=key, input=input, before=view,
                    after=view, visible=view, refusal=None, events=[], result=result)
        status = dict(id="job", revision=3, current=True, phase="completed")
        native = dict(status, solved=3, worker=45, available=True, status=status,
                      progress=[dict(revision=3, state="queued")])
        solve = dict(job="job", native=native, revision="3", outcome="Completed", progress=["Queued"],
                     panel="Job job\nQueued\nOutcome for job\nCompleted")
        action = dict(id="run", tool=tool, solve=solve)
        def check(row):
            launch = dict(pid=40, file="engine", actions=[row], identity=dict(capabilities=["solve"]))
            reader.check_actions(launch, {("engine", "run"):step}, False, None, {})
        check(action)
        with self.assertRaises(ValueError):
            reader.engine_action.check(step, tool, "job", 0, solve=solve)
        for field, value in [("job_id", "other"), ("revision", 2), ("resource", dict(received=0))]:
            bad = deepcopy(action)
            bad["tool"]["result"][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                check(bad)
        bad = deepcopy(action)
        bad["solve"]["native"]["progress"][0]["state"] = "running"
        bad["solve"]["progress"] = ["Running"]
        with self.assertRaises(ValueError):
            check(bad)

    def test_the_table_and_an_engine_read_on_the_same_revision_must_name_the_same_solve(self):
        query = dict(request="read", id="array", expected=dict(model=3), arguments=dict(solve="@last", revision=3))
        call = dict(via="engine", tool="read_view_array", arguments=query)
        step = dict(call=call, read="Shown value", toolCheck=dict(effect="read", fields=dict(current=True)))
        key = dict(session="window", request="read", sequence=2)
        view = dict(revision=3, state="b"*64)
        sent = dict(query, arguments=dict(solve="second", revision=3))
        result = dict(current=True, identity=dict(view, solve="second"))
        tool = dict(route="engine", name=call["tool"], key=key, started=key, ended=key, input=sent, before=view,
                    after=view, visible=view, refusal=None, events=[], result=result, tableJob="second")
        self.assertEqual(reader.engine_action.check(step, tool, "second", 1), 2)
        for job in ("first", None):
            with self.subTest(job=job), self.assertRaises(ValueError):
                reader.engine_action.check(step, dict(tool, tableJob=job), "second", 1)
        with self.assertRaises(ValueError):
            reader.engine_action.check(step, tool, "first", 1)
        result["identity"]["solve"] = "first"
        with self.assertRaises(ValueError):
            reader.engine_action.check(step, tool, "second", 1)

    def test_frame_capture_replaces_the_image_when_results_are_withdrawn(self):
        with tempfile.TemporaryDirectory() as folder:
            product = Path(folder)
            source = product / "window/view3d/src/display.ts"
            source.parent.mkdir(parents=True)
            resource_file = source.with_name("viewportResource.ts")
            fixture = """
                import assert from "node:assert/strict";
                import { Resource } from "./viewportResource.ts";
                const pictures = process.argv[2] === "pictures";
                globalThis.window = {};
                const THREE = {
                  Matrix4: class {
                    position = 0;
                    premultiply(world) { this.position += world; }
                    toArray() { return [this.position]; }
                  },
                  Color: class { getHex() { return 0; } },
                  Vector3: class {
                    fromBufferAttribute(points,i) { this.x=points.at(i); return this; }
                    applyMatrix4(world) { this.x+=world; return this; }
                    toArray() { return [this.x,0,0]; }
                  },
                  LineSegments: class {
                    name = "support-attachment";
                    matrixWorld = 7;
                    material = {visible:true, colorWrite:true, opacity:1};
                    geometry = {
                      getAttribute(name) {
                        assert.equal(name,"position");
                        return {count:4,at:i=>[0,1,2,3][i]};
                      },
                      drawRange:{start:2,count:2}
                    };
                  },
                  InstancedMesh: class {
                    count = 1;
                    matrixWorld = 3;
                    geometry = {drawRange:{count:Infinity}};
                    material = {visible:true, colorWrite:true, opacity:.2, transparent:true, depthWrite:false};
                    userData = { instanceEntityKeys:["n"] };
                    getMatrixAt(i,matrix) { matrix.position = 2; }
                  }
                };
                const mesh = new THREE.InstancedMesh();
                const layer = {traverseVisible: visit => visit(mesh)};
                const camera = {toArray: () => []};
                const line = new THREE.LineSegments();
                const results = {traverseVisible: visit => visit(line)};
                let pixels = "shown";
                const output = {toDataURL: () => pixels};
                const resource = Object.assign(new Resource(), {
                  contextSnapshot: {}, modelLayer:layer, resultLayer:results,
                  camera:{matrixWorldInverse:camera, projectionMatrix:camera},
                  renderer:{domElement:output, info:{render:{calls:1}}},
                  submit() {},
                });
                function connect() {
                  return {
                    onAfterMainFrame: (resource, _time, sequence) => {
                      this.binding.afterFrame(resource.contextSnapshot.generation,this.generation,sequence);
                    }
                  };
                }
                const trial = connect.call({binding: {afterFrame() {}}});
                function show(r) {
                  r.presentChange();
                }
                if (!pictures) {
                  show(resource);
                  assert.equal(output.drawingPending, undefined);
                  window.observeDrawingNodes = true;
                }
                for (const [object,channel,other] of [[line,"leaders","meshes"],[mesh,"meshes","leaders"]]) {
                  for (const fault of [{visible:false},{colorWrite:false},{opacity:0}]) {
                    const material = object.material;
                    object.material = {...material,...fault};
                    trial.onAfterMainFrame(resource, 0, 1, {calls:2});
                    assert.deepEqual(output.drawingObservation[channel], []);
                    assert.ok(output.drawingObservation[other].length > 0);
                    object.material = material;
                  }
                  object.geometry.drawRange.count=0;
                  trial.onAfterMainFrame(resource, 0, 2, {calls:3});
                  assert.deepEqual(output.drawingObservation[channel], []);
                  assert.ok(output.drawingObservation[other].length > 0);
                  object.geometry.drawRange.count=Infinity;
                }
                trial.onAfterMainFrame(resource, 0, 4, {calls:17});
                assert.equal(output.drawingObservation.calls, 17);
                assert.equal(output.drawingImage, pictures ? "shown" : undefined);
                assert.deepEqual(output.drawingObservation.leaders, [[9,0,0],[10,0,0]]);
                assert.equal(output.drawingObservation.meshes[0].opacity,.2);
                assert.equal(output.drawingObservation.meshes[0].transparent,true);
                assert.equal(output.drawingObservation.meshes[0].depthWrite,false);
                // A new overlay can be ready before the browser submits its frame.
                resource.submit = () => assert.equal(output.drawingPending, true);
                show(resource);
                assert.equal(output.drawingObservation.sequence, 4);
                assert.equal(output.drawingPending, true);
                line.geometry.index={};
                assert.throws(()=>trial.onAfterMainFrame(resource,0,4,{calls:17}),/support line geometry/);
                assert.equal(output.drawingPending, true);
                line.geometry.index=null;
                pixels = "withdrawn";
                Object.assign(mesh.material, {opacity:1, transparent:false, depthWrite:true});
                resource.resultLayer = {traverseVisible() {}};
                trial.onAfterMainFrame(resource, 0, 5, {calls:0});
                assert.equal(output.drawingObservation.calls, 0);
                assert.equal(output.drawingObservation.meshes[0].opacity, 1);
                assert.equal(output.drawingObservation.meshes[0].transparent, false);
                assert.equal(output.drawingObservation.meshes[0].depthWrite, true);
                assert.equal(output.drawingImage, pictures ? "withdrawn" : undefined);
                assert.equal(output.drawingObservation.sequence, 5);
                assert.equal(output.drawingPending, false);
                assert.equal(output.imageSequence, pictures ? 5 : undefined);
                assert.deepEqual(output.drawingObservation.leaders, []);
                assert.deepEqual(output.drawingObservation.meshes.map(m => m.matrix), [[5]]);
                // Fit load arrows changes the camera without calling show.
                resource.presentChange();
                assert.equal(output.drawingPending, true);
                assert.equal(output.drawingObservation.sequence, 5);
                trial.onAfterMainFrame(resource, 0, 6, {calls:3});
                assert.equal(output.drawingPending, false);
                assert.equal(output.drawingObservation.sequence, 6);
                // A covered window submits synchronously inside presentChange.
                resource.submit = () => trial.onAfterMainFrame(resource, 0, 7, {calls:3});
                show(resource);
                assert.equal(output.drawingPending, false);
                assert.equal(output.drawingObservation.sequence, 7);
            """
            for pictures in (True, False):
                with self.subTest(pictures=pictures):
                    source.write_text(fixture)
                    resource_file.write_text("""
                        export class Resource {
                          presentChange(): void {
                            this.submit();
                          }
                        }
                    """)
                    reader.scene.capture(product, pictures=pictures)
                    subprocess.run(["node", source, "pictures" if pictures else "scene"], check=True)

    def test_csv_bytes_match_the_displayed_table_and_its_solved_state(self):
        from base64 import b64encode
        from hashlib import sha256

        name = "Selected.csv"
        step = dict(choose={"csv":name}, click="Save CSV", read="CSV save", expect="Saved 2 rows to Selected.csv")
        doc = dict(revision=7, solve="job-2", range="1–2 of 2", columns=["Quantity","Value","Unit"],
                   rows=[["Force, Y","-12.0000","N"],["Force, Z","4.00000","N"]])
        state = "a"*64
        csv = ('\ufeffSolve,job-2\r\nState,' + state + '\r\nRevision,7\r\nQuantity,Value,Unit\r\n'
               '"Force, Y",-12.0000,N\r\n"Force, Z",4.00000,N\r\n')

        def read(text=csv, table=doc, solve=("job-2",7,state), digest=None, plan=step):
            data = text.encode()
            receipt = dict(kind="csv", name=name, remaining=0, question=None, csv=b64encode(data).decode(),
                           sha256=digest or sha256(data).hexdigest())
            reader.check_choice(plan, dict(choice=receipt, table=table), Path(), {}, solved=solve)

        read()
        for before, after in (("\ufeff",""), ("job-2","other"), ("a"*64,"b"*64), ("Revision,7","Revision,8"),
                              ("Quantity","Kind"), ("-12.0000","12.0000"), (",N\r",",kN\r"),
                              ('"Force, Z",4.00000,N\r\n',''), ("4.00000","4")):
            with self.subTest(before=before), self.assertRaises(ValueError):
                read(csv.replace(before,after))
        for change in (dict(table={**doc, "rows":doc["rows"][::-1]}), dict(table={**doc, "range":"1–2 of 4"}),
                       dict(digest="0"*64), dict(solve=None), dict(solve=("other",7,state)), dict(solve=("job-2",6,state)),
                       dict(table={**doc,"solve":"job-1"}), dict(table={**doc,"revision":8}),
                       dict(solve=("job-2",7,"b"*64)), dict(solve=("job-2",7,None)),
                       dict(plan={**step, "click":"Save"}), dict(plan={**step, "expect":"Saved"})):
            with self.subTest(change=change), self.assertRaises(ValueError):
                read(**change)

    def test_a_forward_walk_binds_every_page_to_the_source_and_independent_readings(self):
        from base64 import b64encode
        from hashlib import sha256
        import csv
        import io

        view = dict(text="  ReAcTiOn  ", family="reaction", units="stored", sort=["value", "descending"],
                    filters={"Frame filter": "global"})
        keys = ["quantity", "entity", "case", "station", "frame", "component", "value",
                "unit", "source_value", "kind", "id", "sign_convention"]
        columns = ["Quantity", "Entity", "Case", "Location", "Frame", "Component", "Value", "Unit",
                   "Entered source", "Kind", "ID", "Sign convention"]
        original = [["Reaction", "fixed", f"load_case:{i}", "node", "global", "Fy",
                     "-30.0000" if i % 2 else "30.0000", "N", "-30 N" if i % 2 else "30 N",
                     "support_reaction_component_v2", f"row-{i}", "Positive along Y."] for i in range(18)]
        state = "a" * 64
        source = ("job", 7, state)
        step = dict(id="save", click="Save CSV", read="CSV save", expect="Saved 18 rows to Trial.csv",
                    csvView=view, csvRows=original)

        def page(id, start):
            return dict(id=id, solve="job", revision=7, state=state, view=deepcopy(view), keys=keys[:],
                        columns=columns[:], rows=deepcopy(original[start:start+8]),
                        range=f"{start+1}–{min(start+8,18)} of 18")

        table = dict(page("save",16), previous=[page("first",0), page("second",8)])

        def check(doc, file=original, plan=step):
            stream = io.StringIO(newline="")
            csv.writer(stream).writerows([["Solve","job"], ["State",state], ["Revision","7"], columns, *file])
            data = stream.getvalue().encode("utf-8-sig")
            receipt = dict(name="Trial.csv", csv=b64encode(data).decode(), sha256=sha256(data).hexdigest())
            reader.check_export(plan, receipt, doc, source, ["first","second"])

        check(table)
        for change in [
            lambda t: t.pop("previous"), lambda t: t["previous"].pop(), lambda t: t["previous"].reverse(),
            lambda t: t["previous"].append(t["previous"][0]), lambda t: t.update(range="17–18 of 19"),
            lambda t: t.update(id="other"), lambda t: t.update(state="b"*64),
            lambda t: t["previous"][0].update(range="1–7 of 18"), lambda t: t["previous"][0]["rows"].pop(),
            lambda t: t["previous"][0].update(revision=8), lambda t: t["previous"][1].update(solve="other"),
            lambda t: t["previous"][1].update(state="b"*64), lambda t: t["previous"][0].update(id="second"),
            lambda t: t["previous"][1]["columns"].reverse(), lambda t: t["previous"][0]["keys"].reverse(),
            lambda t: t["previous"][1]["rows"][0].__setitem__(7, "kN"),
            lambda t: t["view"].update(text="reaction"), lambda t: t["view"].update(family="all"),
            lambda t: t["view"].update(filters={}), lambda t: t["view"].update(units="si"),
            lambda t: t["view"].update(sort=["value","ascending"]),
        ]:
            wrong = deepcopy(table)
            change(wrong)
            with self.assertRaises(ValueError):
                check(wrong)
        with self.assertRaises(ValueError):
            check(table, plan={**step, "csvView":dict(view, units="si")})
        for corruption in ("tie", "sign", "unit", "duplicate"):
            wrong = deepcopy(table)
            a, b = [p["rows"] for p in wrong["previous"]]
            if corruption == "tie":
                a[7], b[0] = b[0], a[7]
            elif corruption == "duplicate":
                b[0] = a[7]
            else:
                b[0][6 if corruption == "sign" else 7] = "-30.0000" if corruption == "sign" else "kN"
            altered = [*a, *b, *wrong["rows"]]
            with self.assertRaisesRegex(ValueError, "differs from the solved table"):
                check(wrong)
            with self.assertRaisesRegex(ValueError, "differs from the solved table"):
                check(table, altered)
            with self.assertRaisesRegex(ValueError, "independent reference"):
                check(wrong, altered)

    def test_csv_source_distinguishes_two_solves_of_the_same_revision(self):
        from base64 import b64encode
        from hashlib import sha256

        def solved(step, job):
            status = dict(id=job, revision=2, current=True, phase="completed")
            native = dict(status, solved=2, modelState="a"*64, worker=8, available=True, status=status,
                          progress=[dict(revision=2, state="queued")])
            return dict(id=step, solve=dict(job=job, native=native, revision="2", outcome="Completed",
                        panel=job + " Completed", progress=["Queued"]))

        first, second = solved("original", "job-1"), solved("again", "job-2")
        name = "Earlier.csv"
        table = dict(revision=2, solve="job-1", range="1–1 of 1", columns=["Value"], rows=[["-3.0"]])
        data = ('\ufeffSolve,job-1\r\nState,' + "a"*64 + '\r\nRevision,2\r\nValue\r\n-3.0\r\n').encode()
        csv = dict(kind="csv", name=name, remaining=0, question=None, csv=b64encode(data).decode(), sha256=sha256(data).hexdigest())
        save = dict(id="save", choice=csv, table=table)
        plan = dict(click="Save CSV", read="CSV save", choose={"csv":name}, expect="Saved 1 row to Earlier.csv")

        def check(actions, **options):
            expected = {("example", key): {"solve": {}} for key in ("original", "again")}
            expected["example", "save"] = dict(plan, **options)
            reader.check_actions(dict(file="example", pid=3, actions=actions), expected, False, Path(), {})

        check([first, save])
        check([first, second, save], csvFrom="original")
        for source in ({}, {"csvFrom":"again"}, {"csvFrom":"unknown"}):
            with self.subTest(source=source), self.assertRaises(ValueError):
                check([first, second, save], **source)
        with self.assertRaisesRegex(ValueError, "previous solve"):
            check([save, first], csvFrom="original")
        with self.assertRaisesRegex(ValueError, "repeated solve"):
            check([first, dict(first, id="again"), save], csvFrom="original")

    def test_engine_read_checks_the_live_tool_and_the_visible_revision(self):
        request = dict(request="read", id="check", arguments={"record": "tip"}, expected=dict(model=2))
        call = dict(via="engine", tool="read_record", arguments=request)
        step = dict(id="select", read="Revision", call=call, toolCheck=dict(effect="read", fields={"record.id": "tip"}))
        key = dict(request="read", session="window", sequence=1)
        snapshot = dict(revision=2, state="a"*64)
        event = dict(route="engine", name="read_record", key=key, started=key, ended=key, before=snapshot,
                     after=snapshot, visible=snapshot, input=deepcopy(request), events=[],
                     result=dict(record=dict(id="tip"), **snapshot), refusal=None)
        expected = {("example", "select"): step}
        def check(tool):
            launch = dict(file="example", actions=[dict(id="select", tool=tool)], identity=dict(capabilities=["read_record"]))
            reader.check_actions(launch, expected, False, Path("."), {})
        check(event)
        for edited in [dict(ended=None), dict(key={**key, "sequence": True}), dict(route="interim"),
                       dict(visible=dict(revision=2, state="b"*64)), dict(result=dict(record=dict(id="moved"))),
                       dict(events=[dict(event="change")]), dict(name="read_model"), dict(result=None),
                       dict(before=dict(revision=True, state="a"*64)), dict(input={**request, "arguments": {}})]:
            with self.subTest(edited=edited), self.assertRaises(ValueError):
                check({**event, **edited})

    def test_scene_read_requires_one_unambiguous_completed_frame_callback(self):
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "display.ts"
            for text in ("before", "submit()\nsubmit()"):
                source.write_text(text)
                with self.assertRaisesRegex(ValueError, "observation point"):
                    reader.scene.after(source, "submit()", "observe()")
                self.assertEqual(source.read_text(), text)
            source.write_text("submit()\nnext()")
            reader.scene.after(source, "submit()", "observe()")
            self.assertEqual(source.read_text(), "submit()\nobserve()\nnext()")

    def test_exact_fixture_name_and_nonempty_bytes(self):
        from hashlib import sha256
        with tempfile.TemporaryDirectory() as folder:
            fixtures = Path(folder).resolve()
            source = fixtures / "Beam.json"
            source.write_bytes(b"original")
            name = "beam.json"
            plan = dict(click="Open", choose={"fixture": name})
            receipt = dict(kind="fixture", name=name, remaining=0, question=None, sha256=sha256(b"original").hexdigest())
            with self.subTest(name=name), self.assertRaises(ValueError):
                reader.check_choice(plan, dict(choice=receipt), fixtures, {})
            source.write_bytes(b"")
            empty = sha256(b"").hexdigest()
            for kind in ("fixture", "save", "reopen"):
                known = {"beam.json": (source.name, empty)} if kind == "reopen" else {}
                plan = dict(click="Choose", choose={kind: source.name})
                receipt = dict(kind=kind, name=source.name, remaining=0, question=None, sha256=empty)
                with self.subTest(kind=kind), self.assertRaises(ValueError):
                    reader.check_choice(plan, dict(choice=receipt), fixtures, known)

    def test_a_declined_choice_carries_only_the_question_it_answered(self):
        lost = "Opening another project will discard unsaved model changes."
        def check(kind, question, **step):
            receipt = dict(kind=kind, name=None, remaining=0, question=question)
            reader.check_choice(dict(click="Open project", choose={kind: True}, **step), dict(choice=receipt), Path(), {})
        check("cancel", None)
        check("cancel", lost, asks=lost)
        check("keep", lost, asks=lost)
        for kind, question, step in (("keep", None, {}), ("keep", lost, dict(asks=None)), ("cancel", None, dict(asks=lost)),
                                     ("cancel", "", {}), ("cancel", 1, {}), ("keep", lost + "?", dict(asks=lost))):
            with self.subTest(kind=kind, question=question, step=step), self.assertRaises(ValueError):
                check(kind, question, **step)
        for changes in (dict(remaining=1), dict(name="Beam.json"), dict(sha256="a"*64)):
            receipt = dict(dict(kind="cancel", name=None, remaining=0, question=None), **changes)
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                reader.check_choice(dict(click="Save project", choose={"cancel": True}), dict(choice=receipt), Path(), {})

    def test_a_kept_quit_must_have_raised_its_exact_question(self):
        lost = "Quitting will discard unsaved model changes."
        def check(step, **action):
            launch = dict(file="example", pid=3, actions=[dict(action, id="quit")])
            reader.check_actions(launch, {("example", "quit"): step}, False, Path(), {})
        step = dict(quit="menu", asks=lost)
        check(step, quit=dict(how="menu", question=lost))
        for bad in ({}, dict(quit=None), dict(quit=dict(how="key", question=lost)), dict(quit=dict(how="menu", question=None))):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                check(step, **bad)
        with self.assertRaises(ValueError):
            check({}, quit=dict(how="menu", question=lost))
        with self.assertRaises(ValueError):
            check({}, quit=None)
        for wrong in (dict(quit="menu"), dict(quit="menu", asks=" "), dict(quit="exit", asks=lost),
                      dict(step, click="Solve"), dict(step, ended="first")):
            with self.subTest(step=wrong), self.assertRaises(ValueError):
                check(wrong, quit=dict(how=wrong["quit"], question=wrong.get("asks")))

    def test_a_followed_solve_must_end_as_itself(self):
        begin, end = dict(click="Solve", starts=True), dict(ended="start")
        complete = dict(job="J", state="completed", available=True, current=True)
        def check(first, last, steps=(begin, end)):
            expected = {("example", "start"): steps[0], ("example", "end"): steps[1]}
            actions = [dict(first, id="start"), dict(last, id="end")]
            reader.check_actions(dict(file="example", pid=3, actions=actions), expected, False, Path(), {})
        started = dict(started=dict(job="J", revision=2))
        check(started, dict(ended=complete))
        for first, last in (({}, dict(ended=complete)), (started, {}), (dict(started=dict(job="")), dict(ended=complete)),
                            *((started, dict(ended=dict(complete, **change))) for change in (
                                dict(job="K"), dict(state="cancelled"), dict(available=False), dict(current=False)))):
            with self.subTest(first=first, last=last), self.assertRaises(ValueError):
                check(first, last)
        with self.assertRaises(ValueError):
            check(started, dict(ended=complete), steps=({}, {}))

    def test_running_revision_and_job_identity_in_both_readers(self):
        state = "a"*64
        start = dict(id="start", read="Revision", expect="2", click="Solve", starts=True)
        keep = dict(id="keep", quit="menu", asks="Quitting will discard a solve that is still running.")
        end = dict(id="end", ended="start")

        def follow(job="J", revision=2):
            return [(start, dict(started=dict(job=job, revision=revision))),
                    (keep, dict(quit=dict(how="menu", question=keep["asks"]))),
                    (end, dict(ended=dict(job=job, state="completed", available=True, current=True)))]

        def full(job, delayed=False):
            status = dict(id=job, revision=2, current=not delayed, phase="completed")
            native = dict(status, current=True, modelState=state, solved=2, worker=8, available=True,
                          status=status, progress=[dict(revision=2, state="queued")])
            result = dict(job=job, native=native, revision="2", outcome="Completed",
                          panel=f"Job {job} Completed", progress=["Queued"])
            if not delayed:
                return dict(id="full", click="Solve", solve={}), dict(solve=result)
            link = dict(start="hold", target="pull", field="force_y")
            amount = dict(value=850, unit="N")
            result["preview"] = "Earlier revision"
            native["delivery"] = dict(link, job=job, order=[0, 1, 2, 3], author="person", model=3, revision=3,
                                      state="b"*64, kind="point_load", entered=amount, visible=amount,
                                      source=dict(solve=job, revision=2, state=state, current=False,
                                                  target="pull", value=dict(value=1, unit="kN")))
            return dict(id="late", solve=dict(delayed=link)), dict(solve=result)

        def hold(job):
            return dict(id="hold", holdOutcome=True, click="Solve"), dict(held=dict(job=job, revision=2, modelState=state))

        held = [full("A"), hold("H"), full("H", True)]
        cases = []

        def case(name, valid, pairs):
            steps = [s for s, _ in pairs]
            actions = [dict(a, id=s["id"]) for s, a in pairs]
            cases.append((name, valid, steps, actions))

        case("keep and finish", True, follow())
        case("discard without waiting", True, follow()[:1])
        case("start before full", True, [*follow(), *held])
        case("start after full", True, [full("A"), *follow()])
        for job in ("J", "K"):
            again = dict(start, id="again"), follow(job)[0][1]
            case(f"second start {job}", job == "K", [*follow(), again])
        case("wrong finish", False, [*follow()[:2], follow("K")[-1]])
        case("second finish", False, [*follow(), (dict(end, id="again"), follow()[-1][1])])
        for revision in (0, True, 2**53):
            case(f"no display, revision {revision}", False,
                 [(dict(id="other", click="Solve", starts=True), follow(revision=revision)[0][1])])
        for revision in (1, 3, 0, -1, True, None, "2", 2.5, 2**53):
            case(f"revision {revision!r}", False, follow(revision=revision))
        absent = follow()
        del absent[0][1]["started"]["revision"]
        case("missing revision", False, absent)
        for job in ("", "  ", 12):
            case(f"job {job!r}", False, follow(job))
            case(f"full job {job!r}", False, [full(job)])
            case(f"held job {job!r}", False, [full("A"), hold(job), full(job, True)])
        case("start reuses full", False, [full("J"), *follow()])
        case("full reuses start", False, [*follow(), full("J")])
        case("held reuses start", False, [*follow("H"), *held])
        case("start during hold", False, [*held[:2], *follow("H"), held[-1]])
        case("start after delivery", False, [*held, *follow("H")])
        step, action = full("A")
        case("replay after another job", False, [full("A"), *follow(), (dict(step, id="again"), action)])

        module = Path(reader.__file__).with_name("product.mjs").as_uri()
        script = f"""
            import {{readFileSync}} from "node:fs";
            import {{productFailures}} from {json.dumps(module)};
            const cases = JSON.parse(readFileSync(0, "utf8"));
            const identity = {{title:"SWBPIPE", capabilities:["read_capabilities"]}};
            console.log(JSON.stringify(cases.map(([, , steps, actions]) => {{
                const rows = actions.map((a, i) => ({{...a, observed:[{{label:steps[i].read, value:steps[i].expect}}]}}));
                return productFailures({{steps}}, {{identity, steps:rows}}, 3);
            }})));
        """
        answers = subprocess.check_output(["node", "--input-type=module", "-e", script], input=json.dumps(cases), text=True)
        for (name, valid, steps, actions), failures in zip(cases, json.loads(answers), strict=True):
            with self.subTest(case=name, reader="Node"):
                if valid:
                    self.assertEqual(failures, [])
                else:
                    self.assertRegex(failures[0] if failures else "", "PRODUCT-SOLVE")
            with self.subTest(case=name, reader="Python"):
                launch = dict(file="test", pid=3, actions=actions)
                expected = {("test", step["id"]): step for step in steps}
                if valid:
                    reader.check_actions(launch, expected, False, Path(), {})
                else:
                    with self.assertRaises(ValueError):
                        reader.check_actions(launch, expected, False, Path(), {})

    def test_file_choice_requires_a_single_named_click(self):
        plan = dict(click="Save", choose={"save": "Beam.json"})
        receipt = dict(kind="save", name="Beam.json", remaining=0, question=None, sha256="a"*64)
        for extra in (dict(click=True), dict(click=" "), dict(call=None), dict(enter={}), dict(select={}),
                      dict(solve={}), dict(scroll="Result")):
            with self.subTest(extra=extra), self.assertRaises(ValueError):
                reader.check_choice({**plan, **extra}, dict(choice=receipt), Path(), {})

    def test_scroll_reads_only_the_value_it_brings_into_view(self):
        launch = dict(file="example", actions=[dict(id="move")])
        def examine(**extra):
            step = dict(id="move", read="Amount", scroll="Amount")
            reader.check_actions(launch, {("example", "move"): {**step, **extra}}, False, Path(), {})
        examine()
        for change in (dict(read="Wrong"), dict(scroll=False), dict(read=" ", scroll=" "),
                       dict(click="Click"), dict(enter={}), dict(select={})):
            with self.subTest(change=change), self.assertRaises(ValueError):
                examine(**change)

    def test_chooser_evidence_binds_fixtures_and_subsequent_reopens(self):
        from hashlib import sha256
        with tempfile.TemporaryDirectory() as folder:
            fixtures = Path(folder).resolve()
            name = "Beam.json"
            source = fixtures / name
            source.write_bytes(b"original")
            stamp = sha256(source.read_bytes()).hexdigest()
            def check(kind, known, **changes):
                planned = dict(click="Choose", choose={kind:name})
                actual = dict(kind=kind, name=name, remaining=0, question=None, sha256=stamp)
                reader.check_choice(planned, dict(choice={**actual, **changes}), fixtures, known)
            check("fixture", {})
            for change in (dict(name="Elsewhere.json"), dict(remaining=1), dict(remaining=False),
                           dict(sha256="bad"), dict(sha256="b"*64), dict(extra=True)):
                with self.subTest(change=change), self.assertRaises(ValueError):
                    check("fixture", {}, **change)
            for key in ("../Beam.json", "/Beam.json", "hidden/Beam.json"):
                with self.assertRaises(ValueError):
                    reader.check_choice(dict(click="Open",choose={"fixture":key}), {},fixtures,{})
            with self.assertRaises(ValueError):
                reader.check_choice(dict(choose={"save":name}), {}, fixtures, {})
            with self.assertRaises(ValueError):
                reader.check_choice({}, {"choice":{}}, fixtures, {})
            with self.assertRaises(ValueError):
                check("reopen",{})
            known = {}
            check("save",known)
            check("reopen",known)
            with self.assertRaises(ValueError):
                check("reopen",known,sha256="c"*64)
            with self.assertRaises(ValueError):
                check("save",known)

    def test_choice_history_survives_a_restart_but_not_a_new_scenario(self):
        with tempfile.TemporaryDirectory() as folder:
            steps = Path(folder).resolve() / "steps"
            scripts = steps / "DEL-10-06"
            scripts.mkdir(parents=True)
            built = dict(sha256="binary", head="head", invocation="test")
            data = dict(window="product", head="head", invocation="test", launches=[], steps=[])
            for file, stamp in [("opening.json", "a"*64), ("another.json", "b"*64)]:
                path = "steps/DEL-10-06/" + file
                plan = []
                for kind in ("save", "reopen"):
                    index = len(data["launches"]) + 1
                    choice = dict(kind=kind, name="File.json", remaining=0, question=None, sha256=stamp)
                    plan.append(dict(id=kind, click="Choose", choose={kind: "File.json"}, requirements=[],
                                     items=[], read="Name", expect="File.json"))
                    if kind == "save":
                        plan.append(dict(restart="quit"))
                    data["launches"].append(dict(file=path, executable="binary", failures=[], launch=index,
                        pid=index, ending="quit", status=0, signal=None, actions=[dict(id=kind, choice=choice)],
                        identity=dict(title="SWBPIPE", capabilities=["read_capabilities"])))
                    seen = dict(label="Name", value="File.json", expected="File.json", falsified="failed")
                    data["steps"].append(dict(id=kind, file=path, piece="DEL-10-06", status="passed",
                        requirements=[], items=[], observed=[seen], falsified="failed"))
                (scripts / file).write_text(json.dumps(dict(window="product", steps=plan)))
            self.assertEqual(verify(data, built, steps), 4)
            for index in range(4):
                forged = deepcopy(data)
                action, = forged["launches"][index]["actions"]
                action["choice"]["sha256"] = "c"*64
                with self.subTest(index=index), self.assertRaises(ValueError):
                    verify(forged, built, steps)

    def test_scripted_build_follows_the_actions_in_the_installed_scenarios(self):
        opening = [{"click": "Panels"}, {"restart": "quit"}, {"call": {"tool": "example"}}]
        self.assertFalse(reader.needs_engine(opening))
        path = Path(__file__).with_name("steps") / "DEL-10-06/solve.json"
        self.assertTrue(reader.needs_engine(opening + json.loads(path.read_bytes())["steps"]))

    def test_panel_trial_is_selected_for_its_scripted_client_and_command_inputs(self):
        root = Path(__file__).resolve().parents[3]
        declaration = "product/window/shell/swbpipe-checks.json"
        checks = selection.parse(declaration, (root / declaration).read_text())
        trial, = (check for check in checks if check.id == "extensions.window-panels")
        for path in ("product/crates/assistant-tools/tests/support/window.rs",
                     "product/crates/assistant-tools/tests/support/test-client.mjs",
                     "product/crates/operations/declarations/create_node.json", EDIT,
                     "product/checks/real-window/steps/DEL-10-06/solve.json"):
            with self.subTest(path=path):
                self.assertTrue((root / path).is_file())
                self.assertTrue(trial.matches(path))
        self.assertFalse(trial.matches("product/crates/assistant-host/src/lib.rs"))

    def test_mechanics_declarations_select_the_window_without_an_app_dependency(self):
        root = Path(__file__).resolve().parents[3]
        declaration = "product/checks/real-window/swbpipe-checks.json"
        checks = selection.parse(declaration, (root / declaration).read_text())
        window, = (check for check in checks if check.id == "real-window")
        graph = {"app": set(), "crates/operations": set()}
        # Why: Another tracked declaration in the same unit could select the reader by itself.
        for path in ("product/crates/operations/declarations/connect_pipe_run.json",
                     "product/crates/operations/declarations/create_load_case.json",
                     "product/crates/operations/declarations/create_material.json",
                     "product/crates/operations/declarations/create_node.json",
                     "product/crates/operations/declarations/create_primitive_load.json",
                     "product/crates/operations/declarations/create_section.json",
                     "product/crates/operations/declarations/create_support.json",
                     "product/crates/operations/declarations/set_model_setting.json"):
            with self.subTest(path=path):
                self.assertTrue((root / path).is_file())
                selected = selection.select(graph, checks, {path}, {path})
                self.assertFalse(selected.fallback)
                self.assertEqual((window.matches(path), window in selected.checks), (True, True))

        unrelated = "product/crates/operations/src/lib.rs"
        selected = selection.select(graph, checks, {unrelated}, {unrelated})
        self.assertFalse(selected.fallback)
        self.assertFalse(window.matches(unrelated))
        self.assertFalse(selected.checks)

    def test_reader_selection_and_window_routing(self):
        declaration = Path(__file__).with_name("swbpipe-checks.json")
        checks = selection.parse("product/checks/real-window/swbpipe-checks.json", declaration.read_text())
        graph = {"window/shell": {"window/tables", "window/view3d", "app"}, "app": {"crates/case-solving"},
                 "window/tables": {"app"}, "window/view3d": {"app"}, "crates/case-solving": {"crates/units"},
                 "crates/units": set(), "crates/assistant-host": set(), "crates/assistant-tools": set()}
        tracked = {"product/" + unit + "/package.json" for unit in graph}
        self.assertTrue(any(check.matches(EDIT) for check in checks))
        self.assertTrue(any(check.matches("product/crates/operations/declarations/confirm_value.json") for check in checks))
        self.assertTrue(any(check.matches("product/window/view3d/src/display.ts") for check in checks))
        self.assertTrue(any(check.matches("product/window/view3d/src/viewportResource.ts") for check in checks))
        for unit in graph:
            path = "product/" + unit + "/src/format.ts"
            selected = selection.select(graph, checks, tracked, {path})
            with self.subTest(unit=unit):
                self.assertEqual(bool(selected.checks), unit != "crates/assistant-host")
                if unit in {"window/view3d", "window/tables"}:
                    edit = changeset.Change(path, path, b"export const x = 1;", b"export const x = 2;", frozenset({1}))
                    self.assertFalse(policy._check_input(path, edit, checks))
        for path in ("product/crates/assistant-tools/tests/support/window.rs",
                     "product/crates/assistant-tools/tests/support/test-client.mjs",
                     "product/crates/operations/declarations/create_node.json",
                     "product/crates/operations/declarations/create_support.json"):
            self.assertTrue(any(check.matches(path) for check in checks))
        for name in ("changeset", "structure", "verdict", "workspace", "window_assets", "native_client",
                     "order", "assurance_run", "selection",
                     "model_projections", "hash_corpus", "departures", "rust_inputs", "hygiene", "policy", "lineage", "inherited"):
            with self.subTest(name=name):
                path = "product/checks/" + name + ".py"
                self.assertTrue(selection.select(graph, checks, tracked, {path}).checks)

    def test_independent_native_records_and_restart(self):
        with tempfile.TemporaryDirectory() as folder:
            steps = Path(folder) / "steps"
            source = steps / "DEL-10-06/opening.json"
            source.parent.mkdir(parents=True)
            key = "steps/DEL-10-06/opening.json"
            def step(name, **options):
                return dict(id=name, requirements=[], items=["SOW-001"], read="Result", expect="Shown", **options)
            operation = json.loads((Path(__file__).resolve().parents[3] / EDIT).read_bytes())["name"]
            call = dict(tool=operation, via="engine",
                        arguments=dict(id="edit", request="request", expected={"model": 2}, arguments={}))
            solve = dict(job="Job", revision="Revision", progress="Progress", outcome="Outcome for ")
            plan = [step("edit", call=call, toolCheck=dict(effect="change", fields={"model": 3})),
                    step("solve", click="Solve", solve=solve), {"restart": "quit"}, step("after")]
            source.write_text(json.dumps(dict(window="product", setup=[{}], steps=plan)))
            turn = dict(session="window", request="request", sequence=1)
            mutation = dict(operation=operation, author="assistant", request="request")
            current = dict(revision=3, state="b"*64)
            receipt = dict(route="engine", name=operation, input=call["arguments"], key=turn, started=turn, ended=turn,
                           before=dict(revision=2, state="a"*64), after=current, visible=current, refusal=None,
                           events=[dict(event="change", model=3, **mutation)], result=dict(model=3, changes=[mutation]))
            status = dict(id="job", current=True, revision=3, phase="completed")
            native = dict(status, solved=3, worker=55, available=True, status=status,
                          progress=[dict(revision=3, state="queued")])
            displayed = dict(native=native, job="job", revision="3", progress=["Queued"], outcome="Completed",
                             panel="Job job\nQueued\nOutcome for job\nCompleted")
            opening = dict(file=key, executable="test", failures=[], launch=1, pid=34, ending="quit", status=0, signal=None,
                           identity=dict(title="SWBPIPE", capabilities=["read_capabilities", operation]), opened=2,
                           actions=[dict(id="edit", tool=receipt), dict(id="solve", solve=displayed)])
            again = dict(opening, actions=[dict(id="after")], launch=2, pid=86, opened=None)
            built = dict(head="checked", invocation="fresh", sha256="test")
            shown = dict(label="Result", value="Shown", expected="Shown", falsified="failed")
            rows = [dict(id=name, file=key, piece="DEL-10-06", status="passed", requirements=[], items=["SOW-001"],
                         observed=[shown], falsified="failed") for name in ("edit", "solve", "after")]
            data = dict(window="product", head="checked", invocation="fresh", launches=[opening, again], steps=rows)
            self.assertEqual(verify(data, built, steps), 3)
            for path, value in [
                ([1, "pid"], 34), ([0, "opened"], 3),
                ([0, "actions", 0, "tool"], None), ([0, "actions", 1, "solve"], None),
                ([0, "actions", 0, "tool", "route"], "stub"), ([0, "actions", 0, "tool", "route"], "interim"),
                ([0, "actions", 0, "tool", "events", 0, "author"], "person"),
                ([0, "actions", 0, "tool", "name"], "other"), ([0, "actions", 0, "tool", "events", 0, "model"], 4),
                ([0, "actions", 0, "tool", "events", 0, "request"], "stale"),
                ([0, "actions", 1, "solve", "job"], "other"), ([0, "actions", 1, "solve", "progress"], ["Running"]),
                ([0, "actions", 1, "solve", "native", "worker"], 0), ([0, "actions", 1, "solve", "native", "worker"], True),
                ([0, "actions", 1, "solve", "native", "solved"], 1), ([0, "actions", 1, "solve", "native", "current"], False),
                ([0, "actions", 1, "solve", "native", "available"], False),
                ([0, "actions", 1, "solve", "native", "status", "revision"], 1),
                ([0, "actions", 1, "solve", "native", "progress", 0, "revision"], 2),
                ([0, "actions", 1, "solve", "outcome"], "Failed"),
                *[([0, "actions", 1, "solve", "panel"], panel) for panel in (
                    None, "", 1, "Completed", "job", "job Completed Result standing",
                    "job Completed Solver checks found no problem", "job Completed NEEDS\nRECOMPUTE",
                    "job Completed numerical standing", "job Completed not numerically eligible",
                    "job Completed Numerical health: 1 sensitive",
                    "job Completed Numerical health", "job Completed Sensitive", "job Completed Not assessed",
                    "job Completed Quality unresolved", "job Completed Solve failed",
                    "job Completed published solve quality", "job Completed checks passed",
                    "job Completed Approved", "job Completed compliant", "job Completed qualified")],
            ]:
                forged = deepcopy(data)
                item = forged["launches"]
                for part in path[:-1]:
                    item = item[part]
                if value is None:
                    del item[path[-1]]
                else:
                    item[path[-1]] = value
                with self.subTest(field=path), self.assertRaises(ValueError):
                    verify(forged, built, steps)

    def test_compiler_output(self):
        root = Path("/build")
        record = {"reason": "compiler-artifact", "target": {"name": "swbpipe-app", "kind": ["bin"]},
                  "features": ["native-smoke"], "executable": "/build/debug/swbpipe-app"}
        valid = json.dumps(record)
        self.assertEqual(executable(valid, root), Path(record["executable"]))
        for broken in ["", valid + "\n" + valid, json.dumps(dict(record, features=[])),
                       json.dumps(dict(record, executable="/another/build")), json.dumps(dict(record, reason="message"))]:
            with self.assertRaises(ValueError):
                executable(broken, root)

    def test_window_evidence(self):
        with tempfile.TemporaryDirectory() as folder:
            steps = Path(folder) / "steps"
            source = steps / "DEL-10-06/opening.json"
            source.parent.mkdir(parents=True)
            key = "steps/DEL-10-06/opening.json"
            step = dict(id="opening", requirements=[], items=["SOW-001"], read="Workspace", expect="Ready")
            source.write_text(json.dumps(dict(window="product", steps=[step])), encoding="utf8")
            built = dict(sha256="binary", head="commit", invocation="invocation")
            seen = dict(label="Workspace", value="Ready", expected="Ready", falsified="failed")
            launch = dict(file=key, executable="binary", failures=[], launch=1, pid=51, status=0, signal=None,
                          ending="quit", actions=[{"id": "opening"}],
                          identity=dict(title="SWBPIPE", capabilities=["read_capabilities"]))
            row = dict(id="opening", file=key, piece="DEL-10-06", status="passed", requirements=[], items=["SOW-001"],
                       observed=[seen], falsified="failed")
            result = dict(window="product", head="commit", invocation="invocation", launches=[launch], steps=[row])
            self.assertEqual(verify(result, built, steps), 1)
            for path, replacement in [
                (["head"], "previous"), (["invocation"], "earlier"), (["window"], "purpose-built"),
                (["launches"], []), (["launches", 0, "executable"], "old"), (["launches", 0, "failures"], ["failed"]),
                (["launches", 0, "pid"], 0), (["launches", 0, "launch"], 2), (["launches", 0, "actions"], []),
                (["launches", 0, "status"], 9), (["launches", 0, "signal"], "SIGKILL"),
                (["launches", 0, "actions", 0, "solve"], {"native": {"worker": 51}}),
                (["steps"], []), (["steps", 0, "piece"], "DEL-01-04"), (["steps", 0, "items"], []),
                (["steps", 0, "status"], "skipped"), (["steps", 0, "falsified"], "passed"),
                (["steps", 0, "observed"], []), (["steps", 0, "observed", 0, "label"], "Other"),
                (["steps", 0, "observed", 0, "value"], "Missing"),
            ]:
                trial = deepcopy(result)
                target = trial
                for part in path[:-1]:
                    target = target[part]
                target[path[-1]] = replacement
                with self.subTest(path=path), self.assertRaises(ValueError):
                    verify(trial, built, steps)
