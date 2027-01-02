"""Compare native CSV bytes, displayed cells and the values behind the two window trials."""
import copy
from contextlib import redirect_stdout
import csv
from hashlib import sha256
from importlib import import_module
import io
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import sys
import tempfile
import unittest

from product.checks import assurance_run, hygiene, selection, verdict
from product.reference.archive import inventory
from product.reference.comparison import compare_expected
from product.runner.verification import straight
from product.runner.verification.expected.systems import t3
from product.runner.verification.expected.systems.system_common import Observations, ref

ROOT = Path(__file__).resolve().parents[2]
RUNNER = import_module("product.checks.real-window.product_window")
REFERENCE = "13fbd1a8bd2535ed3dc1eb336993fdfba220692dddf42cb93b0dfb4371b09a26"
COLUMNS = ["Quantity", "Entity", "Case", "Location", "Frame", "Component", "Value", "Unit", "Entered source", "Kind", "ID", "Sign convention"]
UNITS = {"mm": ("m", .001), "N": ("N", 1.), "N*m": ("N*m", 1.), "rad": ("rad", 1.)}


def displayed(value):
    rounded, power = format(value, ".5e").split("e")
    exponent = int(power)
    if -4 <= exponent < 6:
        return format(value, f".{5 - exponent}f")
    return rounded + "e" + str(exponent)


def digest(rows):
    return sha256(json.dumps(rows, ensure_ascii=False, separators=(",", ":")).encode()).hexdigest()


def insert(path, marker, replacement):
    if path.resolve().is_relative_to(ROOT / "product"):
        raise ValueError("The observation build needs a separate source export")
    text = path.read_text()
    if text.count(marker) != 1:
        raise ValueError(f"Cannot instrument {path.name} at {marker}")
    path.write_text(text.replace(marker, replacement))


def after(path, marker, source):
    insert(path, marker, marker + "\n" + source)


def count_member_solves(product):
    """Instrument the linked kernel in a private build of the public reading tests."""
    if product.resolve().is_relative_to(ROOT / "product"):
        raise ValueError("The solve observation needs a separate source export")
    kernel = product / "crates/solver-kernel/src"
    observed = set()
    for path in kernel.rglob("*.rs"):
        source = path.read_bytes()
        if b"solve" not in source:
            continue
        sites = []
        for node in hygiene._walk(hygiene.parse_source(str(path), source).root_node):
            if node.type != "function_item":
                continue
            name = node.child_by_field_name("name").text
            if name == b"solve" or name.startswith(b"solve_"):
                observed.add(name)
                sites.append(node.child_by_field_name("body").start_byte + 1)
        if sites:
            for offset in sorted(sites, reverse=True):
                count = b"crate::OBSERVED_SOLVES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);"
                source = source[:offset] + count + source[offset:]
            path.write_bytes(source)
    required = {b"solve_dense", b"solve_structural_dense", b"solve_structural_sparse", b"solve_active_set_frame"}
    if not required <= observed:
        raise ValueError(f"Missing kernel solve observations: {required - observed}")
    with (kernel / "lib.rs").open("a") as stream:
        stream.write("\npub static OBSERVED_SOLVES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);\n")
    # Why: The positive control and the field queries must see the same linked kernel counter.
    after(product / "crates/results/tests/reading/member.rs",
          "fn two_operands_remain_readable_at_common_stations_and_both_sides_of_a_jump() {", """
        use open_pipe_stress_frame_kernel::{OBSERVED_SOLVES, solve_dense};
        use std::sync::atomic::Ordering::SeqCst;
        assert_eq!(OBSERVED_SOLVES.load(SeqCst), 0, "A reading started a solve before the control");
        solve_dense(&[vec![2.]], &[6.]).unwrap();
        assert_eq!(OBSERVED_SOLVES.swap(0, SeqCst), 1);
        read_both_fields();
        assert_eq!(OBSERVED_SOLVES.load(SeqCst), 0, "Reading a supplied field started a solve");
    }
    fn read_both_fields() {""")


class MemberObservation(unittest.TestCase):
    def test_reading_common_stations_starts_no_solve(self):
        head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
        with tempfile.TemporaryDirectory(prefix="member-readings-") as scratch:
            work = Path(scratch).resolve()
            product = assurance_run.export(ROOT, head, work, native_inputs=True)
            count_member_solves(product)
            args = ["cargo", "test", "--locked", "--offline", "-p", "open_pipe_stress_result_export",
                    "--test", "reading", "--config", "profile.test.debug=false", "--config", "profile.test.opt-level=0"]
            env = verdict.isolate_cargo(dict(os.environ, CARGO_TARGET_DIR=str(work / "target"), RUST_TEST_THREADS="1"), args)
            result = subprocess.run(args, cwd=product, env=env, capture_output=True)
            self.assertEqual(result.returncode, 0, (result.stderr[-2000:] + result.stdout[-2000:]).decode(errors="replace"))
            out = list(verdict._lines(io.BytesIO(result.stdout)))
            err = list(verdict._lines(io.BytesIO(result.stderr)))
            self.assertGreater(verdict.cargo_outcome(out, err, complete=False).passed, 0)
            self.assertIn(b"test member::two_operands_remain_readable_at_common_stations_and_both_sides_of_a_jump ... ok",
                          result.stdout.splitlines())


def observe_messages(product):
    app = product / "app/src"
    after(app / "lib.rs", "mod command_webview;", '#[path = "../tests/support/window_transfers.rs"] mod transfers;')
    after(app / "lib.rs", "session.connect(move |event| {",
          'transfers::record(serde_json::json!({"notice":&event}));')
    webview = app / "command_webview.rs"
    sites = re.findall(r"^    match reply[ \t]*\{", webview.read_text(), flags=re.MULTILINE)
    if len(sites) != 1:
        raise ValueError(f"Expected one reply dispatch in {webview.name}")
    insert(webview, sites[0], "    crate::transfers::window(&invoke, &reply);\n" + sites[0])
    insert(app / "session.rs", "        self.session.invoke(Some(&self.key), name, raw, None)",
           """        let result = self.session.invoke(Some(&self.key), name, raw, None);
        crate::transfers::tool(name, raw, &result);
        result""")


def storage_report(name, answer):
    # Why: The reader has one terminal verdict. Check the nested Rust test before reporting its observations.
    lines = [line for line in answer.splitlines() if line]
    if (len(lines) != 4 or lines[0] != "running 1 test"
            or not re.fullmatch(r"test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; "
                                r"[0-9]+ filtered out; finished in [0-9]+(?:\.[0-9]+)?s", lines[3])):
        raise ValueError(f"Missing result access observations at {name}: {answer[-1000:]}")
    prefix = f"test {name} ... "
    if lines[2] == prefix + "ok":
        reading = lines[1]
    elif lines[1].startswith(prefix) and lines[2] == "ok":
        # Why: With one thread libtest prints the name before uncaptured output and the verdict after it.
        reading = lines[1][len(prefix):]
    else:
        raise ValueError(f"Missing passing result access test at {name}: {answer[-1000:]}")
    observation = re.fullmatch(r"Observed one worker frame, ([1-9][0-9]*) rows, [1-9][0-9]* arrays "
                               r"and streams of ([1-9][0-9]*) and \1 rows", reading)
    if not observation or int(observation[2]) >= int(observation[1]):
        raise ValueError(f"Invalid result access counts at {name}: {reading}")
    return reading


def storage_probe(name, args, product, env):
    # Why: Rust uses a line of three dots for omitted code. unittest reserves dots for completed tests.
    answer = subprocess.check_output(args, cwd=product, env=env, text=True, stderr=sys.stdout)
    print(storage_report(name, answer))


def observe_storage(product, target):
    """Add passive recorders to a fresh export only, after the ordinary product trials."""
    reader = product / "crates/results/src/reader"
    app = product / "app/src"
    frame = reader / "frame.rs"
    after(frame, "use Field::*;", '#[path = "../../tests/support/observed.rs"] pub mod observed;')
    after(reader / "mod.rs", "mod frame;", "pub use frame::observed;")
    after(reader / "mod.rs", "pub fn identity(&self) -> &Identity {",
          "let Self { identity: _, table, kinds: _, member_fields } = self; assert!(member_fields.is_empty()); "
          "let Table::Frame(frame) = table else { panic!(\"Expected the worker's frame\") }; observed::sample(frame);")
    after(frame, "fn symbol(&self, ordinal: usize, field: Field) -> u32 {",
          "observed::field(self, ordinal, field);")
    after(frame, "fn amount(&self, ordinal: usize) -> Result<Option<f64>, String> {",
          "observed::read(self, observed::Read::Number(ordinal));")
    after(frame, "fn row(&self, ordinal: usize) -> Result<Row, String> {",
          "observed::read(self, observed::Read::Row(ordinal));")
    # Why: The observed model has fewer rows than an ordinary page, which alone could never show a bounded pass.
    insert(reader / "query.rs", "pub const MAX_PAGE_ROWS: usize = 1000;", "pub const MAX_PAGE_ROWS: usize = 16;")
    store = product / "crates/project-store/src/results_write.rs"
    handed = "swbpipe_results::reader::observed::handed_on();"
    after(store, "        cuts.add(&published.row);", handed)
    insert(store, "            blocks.add(&published.row)?;\n        }\n",
           "            blocks.add(&published.row)?;\n        }\n        " + handed + "\n")
    after(app / "publication.rs", "fn receive(bytes: Vec<u8>) -> Result<Frame, String> {",
          "swbpipe_results::reader::observed::receive(&bytes);")
    after(app / "solve_jobs.rs", "impl SolveBytes {", """
        pub fn check_storage(&self) {
            let Self { revision: _, state: _, job: _, frame, reservation: _ } = self;
            swbpipe_results::reader::observed::sample(frame);
            swbpipe_results::reader::observed::challenge(frame);
        }""")
    after(product / "app/tests/table_save.rs", "pub mod support;",
          '#[path = "support/reading_access.rs"] mod reading_access;')
    name = "reading_access::one_worker_frame_supplies_limited_reads_and_a_bounded_stream"
    args = ["cargo", "test", "--locked", "--offline", "-p", "swbpipe-app", "--test", "table_save",
            "--config", "profile.test.debug=false", "--config", "profile.test.opt-level=0",
            "--features", "native-smoke", "--", "--exact", name, "--nocapture"]
    env = verdict.isolate_cargo(dict(os.environ, CARGO_TARGET_DIR=str(target)), args)
    storage_probe(name, args, product, env)


class StorageObservation(unittest.TestCase):
    def test_the_current_dispatcher_has_exactly_one_reply_observation_site(self):
        with tempfile.TemporaryDirectory() as folder:
            product = Path(folder)
            app = product / "app/src"
            app.mkdir(parents=True)
            for name in ("lib.rs", "command_webview.rs", "session.rs"):
                (app / name).write_bytes((ROOT / "product/app/src" / name).read_bytes())
            webview = app / "command_webview.rs"
            original = webview.read_text()
            observe_messages(product)
            probe = "crate::transfers::window(&invoke, &reply);"
            text = webview.read_text()
            self.assertEqual(text.count(probe), 1)
            self.assertLess(text.index("let reply ="), text.index(probe))
            self.assertLess(text.index(probe), text.index("invoke.resolver.resolve"))
            for ambiguous in ("", original + original):
                webview.write_text(ambiguous)
                with self.assertRaisesRegex(ValueError, "command_webview.rs"):
                    observe_messages(product)

    def test_single_thread_progress_can_precede_the_observation_but_still_needs_the_named_pass(self):
        name = "reading_access::one_worker_frame_supplies_limited_reads_and_a_bounded_stream"
        observation = "Observed one worker frame, 137 rows, 26 arrays and streams of 14 and 137 rows"
        report = (f"running 1 test\ntest {name} ... {observation}\nok\n\n"
                  "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 1.20s\n")
        self.assertEqual(storage_report(name, report), observation)
        for old, new in [(name, "other"), (" ... ", " "), ("\nok\n", "\nFAILED\n"),
                         ("\nok\n", ""), ("\nok\n", "\nok\nok\n"), ("1 passed", "0 passed"),
                         ("0 ignored", "1 ignored"), ("26 arrays", "0 arrays"), ("14 and", "138 and"),
                         ("and 137 rows", "and 136 rows"), (observation, ""), (observation, observation * 2)]:
            with self.subTest(old=old, new=new), self.assertRaises(ValueError):
                storage_report(name, report.replace(old, new))

    def test_only_the_observation_of_the_one_named_passing_test_is_reported(self):
        observation = "Observed one worker frame, 137 rows, 26 arrays and streams of 14 and 137 rows"
        report = ("running 1 test\n" + observation + "\ntest sample ... ok\n\n"
                  "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 1.32s\n")
        self.assertEqual(storage_report("sample", report), observation)
        child = [sys.executable, "-c", "import sys; print('...', file=sys.stderr); print(sys.argv[1])", report]
        with tempfile.TemporaryFile("w+") as messages, redirect_stdout(messages):
            storage_probe("sample", child, ROOT, None)
            messages.seek(0)
            self.assertEqual(messages.read().splitlines(), ["...", observation])
        for old, new in [("running 1 test", ""), ("test sample", "test other"), ("... ok", "... FAILED"),
                         ("1 passed", "0 passed"), ("0 failed", "1 failed"), ("0 ignored", "1 ignored"),
                         ("26 arrays", "0 arrays"), ("14 and", "137 and"), ("and 137 rows", "and 136 rows"),
                         (observation, ""), (observation, observation + "\n" + observation), ("1.32s", "1.32s\nOK")]:
            with self.subTest(old=old, new=new), self.assertRaises(ValueError):
                storage_report("sample", report.replace(old, new))


class ResultWindow(unittest.TestCase):
    def test_the_table_check_follows_the_scripted_engine_client(self):
        path = "product/crates/results/swbpipe-checks.json"
        presentation, = [r for r in selection.parse(path, (ROOT/path).read_text()) if r.id == "presentation"]
        for name in ("tests/support/window.rs", "src/dispatcher.rs", "Cargo.toml"):
            with self.subTest(name=name):
                self.assertTrue(presentation.matches("product/crates/assistant-tools/" + name))
        for name in ("native_launch.mjs", "native_trial.mjs", "native_client.py", "window_assets.py",
                     "real-window/session.mjs", "real-window/client.mjs"):
            with self.subTest(name=name):
                self.assertTrue(presentation.matches("product/checks/" + name))

        # Why: The app's dependency on the store would hide a missing input to observe_storage.
        graph = {"crates/project-store": set()}
        writer = "product/crates/project-store/src/results_write.rs"
        reader = "product/crates/project-store/src/results_read.rs"
        other = selection.Check("other", path, ("other",), (reader,))
        for source, expected in ((writer, presentation), (reader, other)):
            with self.subTest(direct=source):
                self.assertEqual(presentation.matches(source), source == writer)
            with self.subTest(selected=source):
                plan = selection.select(graph, [presentation, other], {source}, {source}, locations=set())
                self.assertFalse(plan.fallback)
                self.assertEqual(plan.checks, (expected,))

        # Why: Adding a nested file makes the launcher try to read its top-level directory as a file.
        directory = "product/crates/operations/declarations"
        entries = {item.relative_to(ROOT).as_posix() for item in (ROOT / directory).iterdir()}
        self.assertTrue(entries)
        inputs = entries | {
            f"{directory}/future.txt",
            f"{directory}/nested/other.json",
            f"{directory}/nested/deeper/other.txt",
            "product/runner/verification/product_source.py",
            "product/runner/verification/admission/witnesses.json",
        }
        unrelated = {
            "product/crates/operations/src/lib.rs",
            "product/runner/verification/other.py",
            "product/runner/verification/admission/other.json",
        }
        graph = {"crates/operations": set(), "runner": set()}
        for source in sorted(inputs | unrelated):
            with self.subTest(direct=source):
                self.assertEqual(presentation.matches(source), source in inputs)
            with self.subTest(selected=source):
                plan = selection.select(graph, [presentation], {source}, {source}, locations=set())
                self.assertFalse(plan.fallback)
                self.assertEqual(plan.checks, (presentation,) if source in inputs else ())

        # Why: Fixture changes select all checks, masking missing inputs to the Rust reading target.
        fixtures = ROOT / "fixtures/results"
        contracts = {item.name for item in fixtures.glob("semantic_contract_v0_3_*")}
        self.assertTrue(contracts)
        for name in sorted(contracts | {
            "semantic_contract_v0_3_future.txt",
            "semantic_contract_v0_3_future/nested/child.json",
            "skew_along_direction_combinations_preview.json",
            "pressure_v3_combination_reader_corpus.json",
            "preview_physics_held_status_corpus.json",
            "preview_physics_difference_basis_corpus.json",
        }):
            with self.subTest(fixture=name):
                self.assertTrue(presentation.matches(f"fixtures/results/{name}"))
        for name in ("base_reader_outcomes.json", "semantic_contract_v0_4_other.json",
                     "nested/semantic_contract_v0_3_other.json"):
            with self.subTest(unrelated=name):
                self.assertFalse(presentation.matches(f"fixtures/results/{name}"))

    def engine(self, report):
        identity = report["identity"]
        revision = identity["revision"]
        target = dict(solve=identity["solve"], revision=revision)
        query = dict(filter=dict(text="global"), sort=dict(column="value", direction="descending"), offset=0, limit=8)
        expected = [
            ("prepare_result_table", "prepare", dict(target, units="si", query=query), "read",
             dict(selection=None, current=True, total=report["total"])),
            ("save_result_table", "refuse", dict(target, selection=1), "refused", dict(reason="unknown_tool")),
        ]
        sequence = 0
        for receipt, (name, request, arguments, effect, fields) in zip(report["engine"], expected, strict=True):
            packet = dict(id=request, request=request, arguments=arguments, expected=dict(model=revision))
            step = dict(call=dict(via="engine", tool=name, arguments=packet), toolCheck=dict(effect=effect, fields=fields))
            sequence = RUNNER.engine_action.check(step, receipt, identity["solve"], sequence)
            self.assertEqual(receipt["visible"], dict(state=identity["state"],revision=revision))
        prepared = report["engine"][0]["result"]
        self.assertEqual(digest([row["cells"] for row in prepared["rows"]]), report["assistant"])

    def challenge_engine(self, report):
        self.engine(report)
        for name in ("interim", "wrong query", "other solve", "save offered", "same request", "missing end"):
            changed = copy.deepcopy(report)
            prepare, save = changed["engine"]
            if name == "interim":
                prepare["route"] = "interim"
            elif name == "wrong query":
                prepare["input"]["arguments"]["query"]["offset"] = 8
            elif name == "other solve":
                prepare["result"]["identity"]["solve"] = "unrelated"
            elif name == "save offered":
                save.update(result={"outcome":"saved"}, refusal=None)
            elif name == "same request":
                for phase in ("key","started","ended"):
                    save[phase]["sequence"] = prepare["key"]["sequence"]
            else:
                save["ended"] = None
            with self.subTest(name=name), self.assertRaises((AssertionError, ValueError)):
                self.engine(changed)

    def channel(self, messages, report):
        """Compare each transfer with the selection made in the cantilever window."""
        identity = report["identity"]
        target = {name: identity[name] for name in ("solve", "revision")}
        order = {"column":"value", "direction":"descending"}
        plans = []
        arrays = []
        comparisons = []
        saves = []
        notices = []
        selection = None

        # Why: A result can outlive later edits, so use the records at the solved state.
        models = [item["reply"]["Ok"] for item in messages if item.get("command") == "read_model"
                  and item["reply"]["Ok"]["revision"] == identity["revision"]]
        self.assertTrue(models)
        self.assertEqual(models[0]["state"], identity["state"])
        labels = {}
        for record in models[0]["document"]["records"]:
            fields = record["fields"]
            label = {"kind": record["kind"], "name": fields.get("name", {}).get("entered", {}).get("value")}
            if "number" in fields:
                label["number"] = fields["number"]["entered"]["value"]
            labels[record["id"]] = label
        self.assertEqual(labels["b"], {"kind":"node", "name":"East outlet", "number":"030"})

        def no_table(value):
            if isinstance(value, dict):
                self.assertFalse(set(value) & {"rows", "results", "csv", "cells"})
                if "entries" in value:
                    self.assertIsInstance(value["entries"], dict)
                    self.assertIn("operation", value)
                for part in value.values():
                    no_table(part)
            elif isinstance(value, list):
                for part in value:
                    no_table(part)

        def check_names(reply, entries, prepared=False):
            referenced = set()
            for entry in entries:
                if prepared:
                    # Why: This cantilever has unquoted ids and one load case.
                    entity, case = entry["cells"][1:3]
                    self.assertEqual(case, "load_case:tip-load")
                    referenced.add("tip-load")
                    if entry["cells"][9] == "linear_solver_mode_basis":
                        # Why: The solver has no model record.
                        self.assertEqual(entity, "solver:linear_static_preview")
                    else:
                        referenced.add(entity)
                else:
                    row = entry["row"]
                    referenced.update((row["entity_ref"], row["basis_ref"]["ref_id"]))
            self.assertLessEqual(referenced, labels.keys())
            no_table(reply["names"])
            self.assertEqual(reply["names"], {key: labels[key] for key in referenced})

        for item in messages:
            if "notice" in item:
                self.assertEqual(set(item), {"notice"})
                no_table(item)
                notices.append(item["notice"]["event"])
                continue
            self.assertEqual(set(item), {"layer", "command", "input", "reply"})
            layer, name = item["layer"], item["command"]
            self.assertIn(layer, ("window","assistant"))
            packet = item["input"]
            args = packet["arguments"]
            no_table(packet)
            if layer == "assistant":
                self.assertEqual(name, "prepare_result_table")
            self.assertEqual(set(item["reply"]), {"Ok"})
            reply = item["reply"]["Ok"]
            if name not in {"prepare_result_table","read_result_page","read_result_array","read_view_array","save_result_table"}:
                self.assertIn(name, {"read_capabilities","read_model","read_pack","apply_changes","solve","solve_status"})
                no_table(reply)
                continue
            self.assertEqual(set(packet), {"id","expected","arguments","request"})
            self.assertEqual(packet["expected"]["model"], identity["revision"])
            self.assertEqual(reply["identity"], identity)
            if name == "save_result_table":
                self.assertEqual(layer, "window")
                self.assertIsNotNone(selection)
                self.assertEqual(args, dict(target,selection=selection))
                self.assertEqual(set(reply), {"outcome","file_name","byte_count","identity","rows","durability"})
                self.assertEqual(reply["outcome"], "saved")
                self.assertIn(reply["durability"], ("synced", "uncertain"))
                self.assertEqual(reply["file_name"], Path(report["file"]).name)
                self.assertEqual(reply["byte_count"], Path(report["file"]).stat().st_size)
                self.assertEqual(reply["rows"], report["total"])
                saves.append(layer)
                continue
            self.assertIs(reply["current"], True)
            if name in {"read_result_array", "read_view_array"}:
                shape = {"current","identity","entries","names"}
                if name == "read_view_array":
                    shape.update({"quantity","sign","place","combine"})
                self.assertEqual(set(reply), shape)
                basis = {"ref_type":"load_case","ref_id":"tip-load"}
                self.assertEqual(args, dict(target,basis=basis,kind="global_nodal_displacement_y"))
                self.assertCountEqual([e["row"]["entity_ref"] for e in reply["entries"]], ["a","b"])
                for e in reply["entries"]:
                    self.assertEqual(e["row"]["kind"], args["kind"])
                    self.assertEqual(e["row"]["basis_ref"], basis)
                    no_table(e)
                check_names(reply, reply["entries"])
                arrays.append((layer, name))
                continue
            query = args["query"]
            prepared = name == "prepare_result_table"
            expected = dict(target, query=query)
            shape = {"current","identity","offset","total","located","rows","names"}
            if prepared:
                shape.update({"selection","columns"})
                expected["units"] = args["units"]
            self.assertEqual(set(reply), shape)
            self.assertEqual(args, expected)
            self.assertEqual(query["limit"], 8)
            self.assertEqual(reply["offset"], query["offset"])
            self.assertEqual(len(reply["rows"]), min(query["limit"],reply["total"]-query["offset"]))
            for entry in reply["rows"]:
                self.assertEqual(set(entry), {"ordinal","cells","value","sign","sources"} if prepared
                                 else {"ordinal","row"})
                if prepared:
                    self.assertEqual(len(entry["cells"]), len(COLUMNS))
                else:
                    no_table(entry)
            check_names(reply, reply["rows"], prepared)
            if not prepared:
                self.assertEqual(layer,"window")
                self.assertEqual(query["filter"], {"text":"global"})
                self.assertEqual(query["sort"],order)
                comparisons.append((query["offset"], [r["ordinal"] for r in reply["rows"]]))
            else:
                if layer == "window":
                    selection = reply["selection"]
                    self.assertIs(type(selection),int)
                else:
                    self.assertIsNone(reply["selection"])
                    self.assertEqual(digest([r["cells"] for r in reply["rows"]]),report["assistant"])
                plans.append((layer,expected["units"],query))
        self.assertIn("progress",notices)
        self.assertEqual(notices.count("outcome"),1)
        self.assertEqual(saves,["window"])
        self.assertEqual(arrays,[("window","read_result_array"), ("window","read_view_array")])
        opening = dict(offset=0,limit=8,filter={})
        filtered = dict(opening,filter={"text":"global"})
        sorted_page = dict(filtered,sort=order)
        wanted = [("window","stored",opening), ("window","stored",filtered),
                  ("window","si",filtered), ("window","si",sorted_page), ("assistant","si",sorted_page)]
        pages = [(index*8, p["ordinals"]) for index,p in enumerate(report["pages"])]
        wanted.extend(("window","si",dict(sorted_page,offset=offset)) for offset,_ in pages[1:])
        self.assertEqual(plans,wanted)
        self.assertEqual(comparisons,pages)

    def challenge_channel(self, directory, report):
        self.engine(report)
        messages = [json.loads(line) for line in (directory/"transfers.jsonl").read_bytes().splitlines()]
        self.channel(messages, report)
        def indices(command):
            return [i for i,row in enumerate(messages) if row.get("command") == command and row["layer"]=="window"]
        save, = indices("save_result_table")
        for status in ("synced", "uncertain"):
            changed = copy.deepcopy(messages)
            changed[save]["reply"]["Ok"]["durability"] = status
            with self.subTest(durability=status):
                self.channel(changed, report)
        for reason in ("missing", "invalid", "extra", "failed", "wrong file", "wrong size"):
            changed = copy.deepcopy(messages)
            receipt = changed[save]["reply"]["Ok"]
            if reason == "missing":
                del receipt["durability"]
            elif reason == "invalid":
                receipt["durability"] = "unknown"
            elif reason == "extra":
                receipt["synced"] = True
            elif reason == "failed":
                receipt["outcome"] = "failed"
            elif reason == "wrong file":
                receipt["file_name"] += ".other"
            else:
                receipt["byte_count"] += 1
            with self.subTest(receipt=reason), self.assertRaises(AssertionError):
                self.channel(changed, report)
        array, = indices("read_result_array")
        pages = indices("prepare_result_table")
        for command in ("prepare_result_table", "read_result_page", "read_result_array", "read_view_array"):
            index = next(i for i in indices(command) if "b" in messages[i]["reply"]["Ok"]["names"])
            for reason in ("missing", "later revision", "wrong number", "unrequested"):
                changed = copy.deepcopy(messages)
                names = changed[index]["reply"]["Ok"]["names"]
                if reason == "missing":
                    del names["b"]
                elif reason == "later revision":
                    names["b"]["name"] = "New outlet"
                elif reason == "wrong number":
                    names["b"]["number"] = "30"
                else:
                    names["material"] = {"kind":"material","name":None}
                with self.subTest(command=command, reason=reason), self.assertRaises(AssertionError):
                    self.channel(changed,report)
        for reason in ("extra row","extra array member","unsolicited result","CSV from the window",
                       "assistant save reached the session","preload pages"):
            changed = copy.deepcopy(messages)
            if reason == "extra row":
                rows = changed[pages[0]]["reply"]["Ok"]["rows"]
                rows.append(rows[0])
            elif reason == "extra array member":
                entries = changed[array]["reply"]["Ok"]["entries"]
                entries.append(entries[0])
            elif reason == "unsolicited result":
                notice = next(r["notice"] for r in changed if "notice" in r and r["notice"]["event"]=="outcome")
                notice["report"]["rows"] = changed[pages[0]]["reply"]["Ok"]["rows"]
            elif reason == "CSV from the window":
                changed[save]["input"]["arguments"]["csv"] = Path(report["file"]).read_text()
            elif reason == "assistant save reached the session":
                changed.insert(save, dict(layer="assistant", command="save_result_table",
                                          input=report["engine"][1]["input"], reply={"Err":"Unknown or unavailable"}))
            else:
                changed[save:save] = [changed[i] for i in pages[3:]]
            with self.subTest(reason=reason), self.assertRaises(AssertionError):
                self.channel(changed,report)

    def inclined(self, evidence, steps):
        item, = (r for r in inventory() if r["id"] == REFERENCE)
        self.assertIn("t3_r1", item["packages"])
        model = item["request"]["model"]
        self.assertEqual(model["project"]["id"], "invented:j7-census:RF-ZERO-TORSION")
        settings = [x["arguments"]["values"] for x in steps["setup"] if x["arguments"]["target"] == "project"]
        self.assertEqual(settings, [{"up": "+Z"}, {"pressure_treatment": model["pressure_contract"]["mode"]},
                                    {"shear_model": model["pressure_contract"]["shear_model"]}])
        inputs = {x["arguments"]["target"]: x["arguments"] for x in steps["setup"]}
        for node in model["nodes"]:
            self.assertEqual(inputs[node["id"]]["values"], {k: {"value": v, "unit": "m"} for k, v in node["position"].items()})
        material, = model["materials"]
        self.assertEqual(inputs[material["id"]]["values"], {k: material[k] for k in (
            "elastic_modulus", "poisson_ratio", "constitutive_basis")})
        pipe, = model["pipe_segments"]
        self.assertEqual(inputs["size"]["values"], pipe["section"])
        self.assertEqual(inputs[pipe["id"]]["values"], {
            "from_node":pipe["from"], "to_node":pipe["to"], "material":pipe["material"], "section":"size",
            **{"local_y_" + k: {"value": v, "unit": "1"} for k,v in pipe["y_reference"].items()}})
        fixed, = model["supports"]
        self.assertEqual(inputs[fixed["id"]]["values"], {k: fixed[k] for k in ("family", "node", "restraints")})
        case, = model["load_cases"]
        for load in case["primitive_loads"]:
            actual = inputs[load["id"]]
            self.assertEqual(actual["case"],case["id"])
            self.assertEqual(actual["values"], {
                "node":load["target"]["node"], "axes":"model", "moment_" + load["direction"][-1].lower():load["magnitude"]})
        source = ref("t3_r1/REFERENCES")["cases"]["RF-ZERO-TORSION"]
        self.assertEqual(evidence["columns"], COLUMNS)
        self.assertEqual(evidence["identity"]["state"], evidence["state"])
        self.assertEqual(evidence["phase"], "completed")
        rows = []
        positions = set()
        for shown in evidence["sources"]:
            page = shown["page"]
            self.assertEqual(page["identity"], evidence["identity"])
            self.assertIs(page["current"], True)
            self.assertEqual((page["offset"], page["total"]), (0, 1))
            entry, = page["rows"]
            self.assertIs(type(entry["ordinal"]), int)
            self.assertNotIn(entry["ordinal"], positions)
            positions.add(entry["ordinal"])
            row = entry["row"]
            self.assertEqual(row["id"], shown["id"])
            self.assertEqual(row["basis_ref"], {"ref_type":"load_case", "ref_id":case["id"]})
            self.check_display(row, shown)
            rows.append(row)
        # Why: Twist and extension use both nodes. Each bending magnitude needs two signed components.
        # Why: The native worker's completed phase names the solved outcome used by the reference reader.
        observed = Observations({"status": {"mechanics": "MECHANICS_SOLVED"}, "results": rows})
        marks = list(t3.expected(source))
        self.assertEqual(len(marks), 25)
        values = [observed.observed(mark["id"], mark["kind"],
                                    lambda data: t3.observation(data, case["id"], model, mark["id"]))
                  for mark in marks]
        used = {item["id"] for value in values for item in value["published"]}
        self.assertEqual(len(used), 26)
        self.assertCountEqual(used, [row["id"] for row in rows])
        expected = dict(reference="t3_r1/RF-ZERO-TORSION", request=REFERENCE, case=case["id"],
                        solved=True, states={}, values=marks)
        reading = dict(expected, states=observed.states[case["id"]], values=values)
        trial = compare_expected(expected, reading)
        self.assertTrue(trial.passed, trial.failures)
        self.assertEqual(len(trial.measurements), len(marks))

    def check_display(self, row, shown):
        kind = row["kind"]
        declaration = self.kind_files / (kind + ".json")
        definition = json.loads(declaration.read_bytes())
        self.assertEqual(definition["kind"], kind)
        self.assertEqual(shown["sign"], definition["sign"])
        self.assertIn(row["unit"], definition["units"])
        meta = row["metadata"]
        if kind.startswith("element_local_"):
            self.assertEqual(definition["axes"], "member")
            self.assertEqual(meta["coordinate_system"], "element_local")
            self.assertIn(meta["location"], ("end_i", "midspan", "end_j"))
            self.assertEqual(meta["component"], kind.removeprefix("element_local_"))
        else:
            self.assertEqual(definition["axes"], "model")
            self.assertEqual((meta["coordinate_system"], meta["location"]), ("global", "node"))
            if kind.startswith("global_nodal_"):
                self.assertEqual(meta["component"], kind.removeprefix("global_"))
                if "rotation" in kind:
                    self.assertIn("right-hand-rule", meta["sign_convention"])
            else:
                self.assertEqual(kind, "support_reaction_component_v2")
                self.assertIn("support-on-pipe", meta["sign_convention"])
        cells = shown["visible"]
        self.assertEqual(cells[:8], [definition["label"], row["entity_ref"], "load_case:case", meta["location"],
                                    meta["coordinate_system"], meta["component"], displayed(row["value"]), row["unit"]])
        self.assertEqual(cells[9:], [kind, row["id"], definition["sign"]])
        number, unit = cells[8].rsplit(" ", 1)
        self.assertEqual((float(number), unit), (row["value"], row["unit"]))

    def saved(self, report, parsed, support="fixed"):
        key = report["identity"]
        self.assertEqual(parsed[:3], [["Solve",key["solve"]],["State",key["state"]],["Revision",str(key["revision"])]])
        self.assertEqual(parsed[3], COLUMNS)
        self.assertEqual(report["columns"], COLUMNS)
        rows = parsed[4:]
        self.assertEqual(len(rows),report["total"])
        self.assertEqual(report["message"], f"Saved {len(rows)} rows to Beam Δ.csv")
        self.assertGreater(len(report["pages"]), 2)
        self.assertEqual(report["assistant"],report["pages"][0]["digest"])
        offset = 0
        positions = []
        for page in report["pages"]:
            end = offset + page["count"]
            self.assertEqual(page["digest"],digest(rows[offset:end]))
            self.assertEqual(len(page["ordinals"]),page["count"])
            positions.extend(page["ordinals"])
            offset = end
        self.assertEqual(offset,len(rows))
        self.assertEqual(len(set(positions)),len(rows))
        self.assertGreater(max(positions) - min(positions) + 1,len(rows))
        groups = {}
        selected = {}
        for ordinal, cells in zip(positions, rows, strict=True):
            self.assertEqual(len(cells),len(COLUMNS))
            self.assertEqual(cells[2], "load_case:tip-load")
            declaration = json.loads((self.kind_files / (cells[9] + ".json")).read_bytes())
            self.assertEqual(cells[11], declaration["sign"])
            number, stored = cells[8].rsplit(" ",1)
            unit, scale = UNITS[stored]
            original = float(number)
            converted = original * scale
            self.assertEqual(cells[6:8],[displayed(converted),unit])
            groups.setdefault(stored,[]).append((-abs(original),ordinal))
            if cells[1]=="b" and cells[9].startswith("global_nodal_displacement_"):
                selected[cells[10].split(":")[-1]]=converted
            if cells[1]==support and cells[9]=="support_reaction_component_v2":
                selected[cells[5]]=converted
        self.assertEqual(list(groups),["mm","rad","N","N*m"])
        for members in groups.values():
            self.assertEqual(members,sorted(members))
        self.assertEqual(set(selected),set(straight.NAMES))
        check=straight.comparison(key["state"],-1,[selected[name] for name in straight.NAMES])
        self.assertTrue(check.passed,check.failures)
        self.assertEqual(len(check.measurements),9)
        direct, = report["measurements"]
        self.assertEqual((direct["id"],direct["unit"],direct["symbol"]),("result:disp:b:uy","mm","m"))
        self.assertEqual(direct["value"]*.001,selected["uy"])
        self.assertEqual(direct["shown"],displayed(selected["uy"]))

    def compare(self, file, reference, steps):
        self.challenge_engine(file)
        self.inclined(reference,steps)
        for name,value in [("value", -1.), ("unit","deg"), ("entity_ref","wrong")]:
            changed=copy.deepcopy(reference)
            changed["sources"][0]["page"]["rows"][0]["row"][name]=value
            with self.subTest(changed=name), self.assertRaises(AssertionError):
                self.inclined(changed,steps)
        for name in ("sign", "sign cell", "state", "digits", "physical"):
            changed = copy.deepcopy(reference)
            sample = next(s for s in changed["sources"] if s["id"] == "result:disp:N1:rx")
            if name == "sign":
                sample["sign"] = "Positive by the left-hand rule about model X."
            elif name == "sign cell":
                sample["visible"][11] = "Unsigned rotation."
            elif name == "state":
                sample["page"]["identity"]["state"] = "wrong"
            elif name == "digits":
                sample["visible"][6] = "0.00000"
            else:
                # Why: A plausible display of an incorrect native value must still fail the independent reference.
                sample["page"]["rows"][0]["row"]["value"] = 1.
                sample["visible"][6] = "1.00000"
                sample["visible"][8] = "1 rad"
            with self.subTest(changed=name), self.assertRaises(AssertionError):
                self.inclined(changed, steps)
        contents = Path(file["file"]).read_bytes()
        self.assertTrue(contents.startswith(b"\xef\xbb\xbf"))
        rows = list(csv.reader(io.StringIO(contents.decode("utf-8-sig"),newline=""),strict=True))
        self.saved(file,rows)
        for changed in [rows[:-1], rows[:4]+rows[12:20]+rows[4:12]+rows[20:], rows[:3]+[["Other table"]]+rows[4:]]:
            with self.assertRaises(AssertionError):
                self.saved(file, changed)

    def test_person_saves_what_both_clients_read(self):
        head = subprocess.check_output(["git","rev-parse","HEAD"],cwd=ROOT,text=True).strip()
        with tempfile.TemporaryDirectory(prefix="result-window-") as scratch:
            work=Path(scratch).resolve()
            product=assurance_run.export(ROOT,head,work,native_inputs=True)
            self.kind_files = product / "crates/results/kinds"
            def run(app, name, destination):
                build=dict(head=head,app=str(app),invocation=secrets.token_hex(16),sha256=sha256(app.read_bytes()).hexdigest())
                destination.mkdir()
                subprocess.run(["node","checks/result_window.mjs",str(destination),name],cwd=product,
                               text=True,input=json.dumps(build),check=True)
                return json.loads((destination/"table.json").read_bytes())

            target = verdict.library_target(product, work / "target")
            app=RUNNER.build(product,target,engine=True)
            subprocess.run(["node", "checks/native_launch.mjs", app, "engine"], cwd=product, check=True)
            results = [run(app, name, work/name) for name in ("cantilever","inclined")]
            steps=product/"checks/real-window/steps/DEL-07-01/inclined.json"
            self.compare(*results,json.loads(steps.read_bytes()))
            for scenario, label in [("guarded", "'-N1"), ("spaced", "'-N  1")]:
                guarded = run(app, scenario, work / scenario)
                self.challenge_engine(guarded)
                with Path(guarded["file"]).open(encoding="utf-8-sig", newline="") as stream:
                    self.saved(guarded, list(csv.reader(stream, strict=True)), support=label)
            observe_messages(product)
            watched=RUNNER.build(product,target,engine=True)
            destination=work/"traffic"
            report=run(watched,"cantilever",destination)
            self.challenge_channel(destination,report)
            observe_storage(product, target)
