"""Exercise the panel and surface inputs in the real product window."""
from hashlib import sha256
from importlib import import_module
from itertools import batched
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import tempfile
import unittest

from product.checks import assurance_run, changeset, hygiene, workspace


ROOT = Path(__file__).resolve().parents[2]
RUNNER = import_module("product.checks.real-window.product_window")
SHELL = Path("window/shell")
OPEN = [["region", "3D view"], ["region", "Layout table"]]
BUTTONS = [["button", "Commands"], ["button", "Solve"]]
DRAWING = [["button", name] for name in (
    "Draw", "Fit", "Iso", "Front", "Top", "Side", "Grid", "Labels", "More view controls")]
LAYOUT = [["button", title] for title in ("Add row", "Add support", "Numbering")]
PICKER = ["button", "Panels"]


def read(name, label, value, **action):
    return dict(id=name, requirements=[], items=[], read=label, expect=value, **action)


def variant(directory, tag):
    title = "Inspection " + secrets.token_hex(4)
    content = "Observation " + secrets.token_hex(4)
    example = "Walkthrough " + secrets.token_hex(4)
    directory.mkdir()
    spec = dict(id=tag, title=title, example=example, entry="Inspect.tsx")
    (directory / "panel.json").write_text(json.dumps(spec), encoding="utf8")
    (directory / "Inspect.tsx").write_text(f"""
import registration from "./panel.json" with {{type: "json"}};
export default {{
  ...registration,
  content: () => <div><span id="caption-{tag}">Inspection result</span>
    <output aria-labelledby="caption-{tag}">{content}</output></div>
}};
""", encoding="utf8")
    return title, content, example


def shell_inputs(product):
    folder = product / SHELL
    return {p.relative_to(folder): sha256(p.read_bytes()).digest() for p in folder.rglob("*")
            if p.is_file() and not {"dist", "node_modules"}.intersection(p.relative_to(folder).parts)}


def panel_steps(features, panels):
    titles = [json.loads(path.read_bytes())["title"] for path in sorted(features.glob("*/panel.json"))]
    buttons = [PICKER, *[["button", title] for title in titles], *BUTTONS, *DRAWING, *LAYOUT]
    steps = [
        read("regions", {"list": "regions"}, OPEN),
        read("controls", {"list": "controls"}, buttons, click="Panels"),
        read("close-menu", {"list": "controls"}, [PICKER, *BUTTONS, *DRAWING, *LAYOUT], click="Panels"),
    ]
    for i, (title, content, _) in enumerate(panels):
        steps.extend([
            read(f"choose-{i}", {"list": "controls"}, buttons, click="Panels"),
            read(f"enter-{i}", "Inspection result", content, click=title),
            read(f"visible-{i}", {"list": "regions"}, [*OPEN, ["complementary", title]]),
            read(f"leave-{i}", {"list": "regions"}, OPEN, click="Close panel"),
        ])
    return steps


class WindowTrial(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
        temporary = tempfile.TemporaryDirectory(prefix="window-extensions-")
        cls.addClassCleanup(temporary.cleanup)
        cls.work = Path(temporary.name).resolve()
        cls.product = assurance_run.export(ROOT, cls.head, cls.work, native_inputs=True)
        cls.shell = cls.product / SHELL
        cls.steps = cls.product / "checks/real-window/steps"
        cls.original = cls.work / "examples"
        cls.steps.rename(cls.original)
        (cls.steps / "DEL-10-06").mkdir(parents=True)
        cls.base = shell_inputs(cls.product)

    def drive(self, target, actions, setup=None, solve=False):
        example = {"window": "product", "steps": actions}
        if setup:
            example["setup"] = setup
        (self.steps / "DEL-10-06/opening.json").write_text(json.dumps(example), encoding="utf8")
        solve_file = self.steps / "DEL-10-06/solve.json"
        solve_file.unlink(missing_ok=True)
        requested = list(actions)
        if solve:
            scenario = self.original / "DEL-10-06/solve.json"
            shutil.copyfile(scenario, solve_file)
            requested.extend(json.loads(scenario.read_bytes())["steps"])
        length = sum("restart" not in step for step in requested)
        invocation = secrets.token_hex(16)
        program = RUNNER.build(self.product, target, engine=RUNNER.needs_engine(requested))
        digest = sha256(program.read_bytes()).hexdigest()
        supplied = dict(head=self.head, invocation=invocation, app=str(program), sha256=digest)
        record = self.work / (invocation + ".json")
        command = ["node", "checks/real-window/product-check.mjs", self.head, invocation, str(record)]
        result = subprocess.run(command, text=True, input=json.dumps(supplied), cwd=self.product, capture_output=True)
        self.assertEqual(result.returncode, 0, result.stderr + result.stdout)
        data = json.loads(record.read_bytes())
        self.assertEqual(RUNNER.verify(data, supplied, self.steps), length)
        return data


class Extensions(WindowTrial):
    def test_panel_additions_and_removals(self):
        features = self.shell / "src/features"
        panels = {}
        outside = self.shell / "src/other"
        variant(outside, "outside")
        self.addCleanup(shutil.rmtree, outside)
        first = "trial_first"
        second = "trial_second"
        sequence = [(first,), (first, second), (second,), (first, second), (first,), ()]
        for names in sequence:
            for tag in set(panels) - set(names):
                shutil.rmtree(features / tag)
                del panels[tag]
            for tag in names:
                if tag not in panels:
                    panels[tag] = variant(features / tag, tag)
            actual = shell_inputs(self.product)
            self.assertEqual(self.base, {name: actual.get(name) for name in self.base})
            for name in actual.keys() - self.base.keys():
                self.assertIn(name.parts[:2], [("src", "other"), ("src", "features")])
            active = [panels[tag] for tag in names]
            for clean in (False, True):
                target = self.work / ("clean" if clean else "incremental")
                if clean:
                    if target.exists():
                        workspace.build_step(self.product, ["cargo", "clean", "--target-dir", str(target),
                                                            "-p", "swbpipe-app"])
                    for item in (self.shell / "dist", self.product / "app/bootstrap"):
                        if item.exists():
                            shutil.rmtree(item)
                self.drive(target, panel_steps(features, active), solve=not clean and names == (second,))
                bundle = (self.product / "app/bootstrap/window.js").read_text(encoding="utf8")
                for _, _, example in active:
                    self.assertIn(example, bundle)
        self.assertEqual(self.base.keys(), {name for name in shell_inputs(self.product) if name.parts[:2] != ("src", "other")})


def registry_code(source):
    # Why: A panel can share a change with new prop types without changing how panels register.
    tree = hygiene.parse_source("panels.ts", source)
    return [node.text for node in tree.root_node.named_children
            if not (node.type == "export_statement" and
                    [part.type for part in node.named_children] == ["type_alias_declaration"])]


def check_case_registration(root, base, head):
    # Why: The panel's own addition check cannot protect every later edit to the host.
    shell = f"product/{SHELL}/"
    feature = shell + "src/features/case-load/"
    manifest = feature + "panel.json"
    if not changeset.git(root, "diff", "--no-renames", "--name-only", "--diff-filter=A",
                         base, head, "--", manifest):
        return
    protected = ("index.ts", "package.json", "tsconfig.json", "scripts/", "src/start.tsx", "src/generated/")
    changed = changeset.git(root, "diff", "--name-only", "--no-renames", base, head,
                            "--", *(shell + name for name in protected))
    if changed:
        raise ValueError("Changed shell entry or discovery files: " + changed.decode().strip())
    registry = shell + "src/panels.ts"
    before, after = (registry_code(changeset.git(root, "show", revision + ":" + registry))
                     for revision in (base, head))
    if before != after:
        raise ValueError("Changed panel registration code in " + registry)
    references = changeset.git(root, "diff", "--name-only", "--no-renames",
                               "-G", r"case-load|CaseLoadPanel|Cases and loads|\.case-entry",
                               base, head, "--", shell, ":(exclude)" + feature,
                               ":(exclude)" + shell + "test/", ":(exclude)**/*.test.*",
                               ":(exclude)**/*.md", ":(exclude)**/swbpipe-checks.json")
    if references:
        raise ValueError("The host names the case panel in " + references.decode().strip())


class PanelRegistration(unittest.TestCase):
    def test_the_case_panel_uses_the_existing_entry_point(self):
        event = os.environ.get("GITHUB_EVENT_NAME", "local")
        base, head = changeset.revisions(ROOT, event, os.environ.get("BASE_SHA", "HEAD^1"), "HEAD")
        check_case_registration(ROOT, base, head)

    def test_registration_in_another_commit_is_still_registration(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            shell = root / "product" / SHELL
            changeset.git(root, "init", "-q")

            def snapshot():
                changeset.git(root, "add", "-A")
                return changeset.git(root, "write-tree").decode().strip()

            (shell / "src").mkdir(parents=True)
            registry = shell / "src/panels.ts"
            registry.write_text("export type Props = { id: string };\nexport const panels = [];\n")
            for name in ("index.ts", "package.json", "tsconfig.json", "src/styles.css"):
                (shell / name).write_text("")
            base = snapshot()
            feature = shell / "src/features/case-load"
            feature.mkdir(parents=True)
            (feature / "panel.json").write_text('{"id":"case-load"}')
            registry.write_text("export type Props = { id: string; solve?: string };\nexport const panels = [];\n")
            check_case_registration(root, base, snapshot())
            for name, line in [
                ("index.ts", 'export { CaseLoadPanel } from "./src/features/case-load/CaseLoadPanel.js";'),
                ("package.json", '{"imports":{"#loads":"./src/features/case-load/CaseLoadPanel.tsx"}}'),
                ("tsconfig.json", '{"compilerOptions":{"paths":{"#loads":["./src/features/case-load"]}}}'),
                ("src/panels.ts", 'import("./features/case" + "-load/panel.json");'),
                ("src/panels.ts", 'panels.find(p => p.title === "Cases and loads");'),
                ("src/styles.css", '.case-entry { display: none }'),
            ]:
                source = shell / name
                previous = source.read_text()
                source.write_text(previous + line + "\n")
                with self.subTest(name=name, line=line), self.assertRaisesRegex(ValueError, name):
                    check_case_registration(root, base, snapshot())
                source.write_text(previous)


def insert(path, marker, replacement):
    source = path.read_text(encoding="utf8")
    if source.count(marker) != 1:
        raise ValueError(f"Recheck the window trial against {path}")
    path.write_text(source.replace(marker, replacement), encoding="utf8")


def observe_native(product, assistant):
    native = product / "app/src"
    insert(native / "capabilities.rs", "spec.validate()?;", f'''spec.validate()?;
            let mut spec = spec;
            if spec.name == "{assistant}" {{
                spec.layers.retain(|layer| layer == &Layer::Assistant);
            }}''')
    # Why: The dispatcher and the reply both look up the desktop. Only the reply reads the payload.
    insert(native / "command_webview.rs", "invoke.message.payload()", """{
        crate::native_smoke::WINDOW_CALLS.lock().unwrap().push(invoke.message.command().to_owned());
        let payload = invoke.message.payload();
        if invoke.message.command() == "read_model" {
            let tauri::ipc::InvokeBody::Raw(bytes) = payload else { panic!("Missing model request") };
            let packet: serde_json::Value = serde_json::from_slice(bytes).unwrap();
            crate::native_smoke::MODEL_READS.lock().unwrap().push(packet["expected"]["model"].clone());
        }
        payload
    }""")
    insert(native / "native_smoke.rs", "#[tauri::command]\npub fn native_smoke_finish",
           """pub(crate) static WINDOW_CALLS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
pub(crate) static MODEL_READS: std::sync::Mutex<Vec<serde_json::Value>> = std::sync::Mutex::new(Vec::new());

#[tauri::command]
pub fn native_smoke_finish""")
    insert(native / "native_smoke.rs", "    let text = serde_json::to_string_pretty(&report)",
           """    let mut report = report;
    report["identity"]["native_calls"] = serde_json::json!(&*WINDOW_CALLS.lock().unwrap());
    report["identity"]["model_reads"] = serde_json::json!(&*MODEL_READS.lock().unwrap());
    let text = serde_json::to_string_pretty(&report)""")


def caption(name):
    return name.replace("_", " ").capitalize()


class CommandObserver(unittest.TestCase):
    def test_dialog_dispatch_and_reply_share_one_observed_input(self):
        with tempfile.TemporaryDirectory() as folder:
            product = Path(folder)
            native = product / "app/src"
            native.mkdir(parents=True)
            source = ROOT / "product/app/src"
            for name in ("capabilities.rs", "native_smoke.rs", "command_webview.rs"):
                shutil.copyfile(source / name, native / name)
            entry = native / "command_webview.rs"
            observe_native(product, "private_trial")
            text = entry.read_text(encoding="utf8")
            before, after = text.split("WINDOW_CALLS.lock()")
            self.assertIn("fn respond", before)
            self.assertNotIn("invoke.message.payload()", before)
            self.assertIn("invoke.message.payload()", after)
            for count in (0, 2):
                shutil.copyfile(source / "capabilities.rs", native / "capabilities.rs")
                entry.write_text("invoke.message.payload()\n" * count, encoding="utf8")
                with self.subTest(calls=count), self.assertRaisesRegex(ValueError, "command_webview"):
                    observe_native(product, "private_trial")


def command_steps(names, actions):
    commands = [PICKER, ["button", "Commands"]]
    choices = [*commands]
    if "solve" in names:
        choices.append(["button", "Solve"])
    choices.extend(["menuitem", caption(name)] for name in sorted(names - {"solve"}))
    if {"apply_changes", "convert_quantities"} <= names:
        choices.extend(DRAWING)
        choices.extend(LAYOUT)
    return [read("available", {"list": "controls"}, choices, click="Commands"),
            read("return", {"list": "regions"}, OPEN, click="Commands"), *actions]


class Commands(WindowTrial):
    def test_native_list_and_invocations(self):
        services = self.product / "app/services"
        operations = self.product / "crates/operations/declarations"
        target = self.work / "commands"
        window = "trial_" + secrets.token_hex(6)
        assistant = "private_" + secrets.token_hex(6)
        sample = json.loads((services / "read_model.json").read_bytes())
        modules = self.product / "app/src/services"
        for name in (window, assistant):
            item = dict(sample, name=name, description="Read " + name)
            if name == window:
                item["handler"] = "session_read"
            (services / (name + ".json")).write_text(json.dumps(item), encoding="utf8")
        (modules / (window + ".rs")).write_text("""
use super::{Implementation, Registration};
inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::Read(|ctx, _| Ok(serde_json::json!(ctx.revision))),
        integers: &[],
    }
}
""", encoding="utf8")
        observe_native(self.product, assistant)
        names = {json.loads(path.read_bytes())["name"] for root in (services, operations) for path in root.glob("*.json")}
        names.remove(assistant)
        self.assertIn("solve", names)
        self.assertIn(window, names)
        direct = {path.stem for path in services.glob("*.json") if not json.loads(path.read_bytes())["arguments"]}
        actions = []
        groups = list(batched(sorted(names - {"solve"}), 3))
        for group in groups:
            if actions:
                actions.append({"restart": "quit"})
            for name in group:
                actions.append(read("expand-" + name, {"list": "regions"}, OPEN, click="Commands"))
                choice = {"open_model": {"fixture": "cantilever-properties.json"},
                          "save_model": {"save": "Command trial.json"}}.get(name)
                actions.append(read("choose-" + name, {"list": "regions"}, OPEN, click=caption(name),
                                    **({"choose": choice} if choice else {})))
                if name in {"undo", "redo", "preview_conditions"}:
                    # Why: These calls fail in the new session and leave the menu open even at the end of a group.
                    actions.append(read("empty-model-" + name, {"list": "regions"}, OPEN, click="Dismiss"))
                    actions.append(read("finish-" + name, {"list": "regions"}, OPEN, click="Commands"))
                elif name not in direct:
                    actions.append(read("submit-" + name, {"list": "regions"}, OPEN, click="Run"))
                    actions.append(read("dismiss-" + name, {"list": "regions"}, OPEN, click="Dismiss"))
                    actions.append(read("close-" + name, {"list": "regions"}, OPEN, click="Cancel"))
                actions.append(read("frame-" + name, {"list": "unclassified"}, [
                    ["main", "Workspace"], ["header", "Workspace toolbar"], ["footer", "Session status"]]))
        actions.extend([read("blank-solve", {"list": "regions"}, OPEN, click="Solve"),
                        read("blank-reason", {"list": "regions"}, OPEN, click="Dismiss")])
        data = self.drive(target, command_steps(names, actions))
        groups[-1] += ("solve",)
        for launch, group in zip(data["launches"], groups, strict=True):
            identity = launch["identity"]
            self.assertEqual(identity["capabilities"], sorted(names))
            # Why: Both the drawing and layout table request the new revision at startup and after a file opens.
            surfaces = ["read_model", "read_model"]
            revision = 1
            reads = [None, revision, revision]
            invoked = []
            for name in group:
                invoked.append(name)
                if name == "read_model":
                    reads.append(revision)
                if name == "open_model":
                    revision += 1
                    invoked.extend(surfaces)
                    reads.extend([revision, revision])
            self.assertEqual(identity["native_calls"], ["read_capabilities", "read_model", "read_pack",
                                                        *surfaces, "read_capabilities", *invoked])
            self.assertEqual(identity["model_reads"], reads, group)
        self.assertEqual(self.base, shell_inputs(self.product))
        operations_by_file = {path: json.loads(path.read_bytes()) for path in operations.glob("*.json")}
        create, = (item for item in operations_by_file.values()
                   if item["effect"] == {"action": "create", "record": "node"})
        edit = create["name"]
        names = {"read_capabilities", "read_model", edit, window}
        for directory in (operations, services):
            for path in directory.glob("*.json"):
                if json.loads(path.read_bytes())["name"] not in names | {assistant}:
                    if directory == services:
                        # Why: A compiled service with no matching declaration must refuse startup.
                        (modules / (path.stem + ".rs")).unlink(missing_ok=True)
                    path.unlink()
        addition = self.shell / "src/features" / window
        _, message, _ = variant(addition, window)
        insert(addition / "Inspect.tsx", "...registration,", f'''...registration,
  directCommands: new Map([["{window}", () => ({{
    complete: (reply: unknown) => ({{message: "{message} " + reply}}),
    fail: () => {{}},
  }})]]),''')
        text = json.dumps(create["example"], separators=(",", ":"))
        actions = [
            read("opening", {"list": "controls"}, [PICKER, ["button", "Commands"]]),
            read("panels", {"list": "regions"}, OPEN, click="Panels"),
            read("activity", {"list": "regions"}, [*OPEN, ["complementary", "Solve activity"]], click="Solve activity"),
            read("close", {"list": "regions"}, OPEN, click="Close panel"),
            read("open-edit", {"list": "regions"}, OPEN, click="Commands"),
            read("choose-edit", "Arguments (JSON)", "{}", click=caption(edit)),
            read("cancel", {"list": "regions"}, OPEN, click="Cancel"),
            read("open-again", {"list": "regions"}, OPEN, click="Commands"),
            read("edit", "Arguments (JSON)", "{}", click=caption(edit)),
            read("enter", "Arguments (JSON)", text, enter={"label": "Arguments (JSON)", "text": text}),
            read("run", "Revision", "2", click="Run"),
            read("after-edit", {"list": "regions"}, OPEN),
            read("menu-after-edit", {"list": "regions"}, OPEN, click="Commands"),
            read("answer-after-edit", "Commands", message + " 2", click=caption(window)),
            {"restart": "quit"},
            read("empty-again", "Revision", "1"),
        ]
        reads = sorted(names - {edit})
        for name in reads:
            actions.append(read("open-" + name, {"list": "regions"}, OPEN, click="Commands"))
            actions.append(read("run-" + name, {"list": "regions"}, OPEN, click=caption(name)))
            if name == window:
                actions.append(read("answer-after-restart", "Commands", message + " 1"))
        data = self.drive(target, command_steps(names, actions))
        for launch, tasks in zip(data["launches"], [[edit, window], reads], strict=True):
            listing = launch["identity"]
            self.assertEqual(listing["capabilities"], sorted(names))
            self.assertEqual(listing["native_calls"], ["read_capabilities", "read_model", "read_capabilities", *tasks])
        shutil.rmtree(addition)
        restored = self.drive(target, [
            read("menu-restored", {"list": "regions"}, OPEN, click="Commands"),
            read("ordinary-answer", "Commands", caption(window) + " requested", click=caption(window)),
        ])
        self.assertEqual(restored["launches"][0]["identity"]["native_calls"],
                         ["read_capabilities", "read_model", "read_capabilities", window])
        self.assertEqual(self.base, shell_inputs(self.product))


class Surfaces(WindowTrial):
    def test_menu_and_selection_inputs_and_named_colour(self):
        script = self.shell / "scripts/window.mjs"
        insert(script, '    \'import "./src/styles.css";\',',
               '''    'import "./src/styles.css";',
    'import { surfaces } from "./src/probe.tsx";',''')
        insert(script, '], invoke, listen);', '], invoke, listen, surfaces);')
        css = self.shell / "src/styles.css"
        original = css.read_text(encoding="utf8")
        module = (self.product / "checks/shell_surfaces.tsx").read_text(encoding="utf8")
        setup = json.loads((self.original / "DEL-10-06/solve.json").read_bytes())["setup"]
        for label, colour in [("Choose", "rgb(5, 74, 138)"), ("Change", "rgb(0, 116, 90)")]:
            (self.shell / "src/probe.tsx").write_text(module.replace("ACTION_LABEL", label), encoding="utf8")
            css.write_text(original + f"""
.surfaces {{ --selection-bar: {colour}; }}
.surface-trial {{ border-top: 2px solid var(--selection-bar); }}
""", encoding="utf8")
            actions = [read("revision", "Revision", "2")]
            for name, before, after in [("View", "node a", "node b"), ("Table", "support fixed", "pipe span")]:
                actions.extend([
                    read(name + "-in", name + " input", before),
                    read(name + "-style", name + " colour", colour),
                    read(name + "-open", name + " reply", "Waiting", click=name + " actions"),
                    read(name + "-choice", name + " reply", after, click=name + " " + label),
                ])
            self.drive(self.work / "surface-target", actions, setup=setup)


class RealSurfaces(WindowTrial):
    maxDiff = None

    def test_menu_and_selection_with_both_real_surfaces(self):
        window = self.shell / "src/Window.tsx"
        contents = window.read_text(encoding="utf8")
        # Why: Supply different initial keys to the two real controls and record each unmodified reply.
        for surface, kind, key, handler in [("view", "node", "n0", "pick"), ("table", "pipe", "p1", "select")]:
            start = "  const revision=snapshot.view?.revision;" if surface == "view" else "  const unavailable = "
            self.assertEqual(contents.count(start), 1)
            contents = contents.replace(start, f'  const [selected,select] = useState<RecordKey>({{kind:"{kind}",id:"{key}"}});\n' + start)
            selection = "selected={navigation.selected}"
            self.assertIn(selection, contents)
            contents = contents.replace(selection, "selected={selected}", 1)
            receive = "onSelect={navigation." + handler + "}"
            self.assertIn(receive, contents)
            contents = contents.replace(receive, "onSelect={key=>{document.documentElement.dataset."
                                        + surface + "Reply=JSON.stringify(key);select(key);}}", 1)
        window.write_text(contents, encoding="utf8")
        insert(window, "entries: () => menu.entries", """entries: () => menu.entries.map(item=>{
        if (item.kind!=="command" || item.id!=="select") return item;
        const label=document.documentElement.dataset.menuAction+" · "+item.label;
        return {...item,label,run:()=>{
          item.run();
          document.documentElement.dataset.action=label;
        }};
      })""")
        driver = self.product / "checks/real-window/driver.js"
        marker = "report.completed = report.steps.length === plan.steps.length && report.steps.every((s) => !s.error);"
        exercise = (self.product / "checks/shell_pair.js").read_text(encoding="utf8")
        insert(driver, marker, marker + "\n" + exercise)
        setup = json.loads((self.original / "DEL-10-03/five-spans.json").read_bytes())["setup"]
        data = self.drive(self.work / "pair-target", [
            read("view", "Drawing revision", "2"), read("table", "Elements", "5"),
        ], setup=setup)
        actual = data["launches"][0]["identity"]["surfaces"]
        self.assertEqual(len(actual), 2)
        blue, green = "rgb(5, 74, 138)", "rgb(0, 116, 90)"
        for observed, label, border, band, first, last, previous, current in [
            (actual[0], "Choose", blue, green, "n0", "n2", "p1", "p4"),
            (actual[1], "Use", green, blue, "n2", "n4", "p4", "p3"),
        ]:
            def selection(node, pipe):
                return ["Select node " + node + " in drawing", pipe, border, band]

            def command(kind, identifier):
                name = label + " · Select " + identifier
                return ["Commands for " + kind + " " + identifier, name, name]

            self.assertEqual(observed, dict(initial=selection(first, previous), view=command("node", first),
                                             chosen=dict(kind="node", id=first), afterView=selection(last, previous),
                                             table=command("pipe", current), afterTable=selection(last, current),
                                             picked=dict(kind="node", id=last), selected=dict(kind="pipe", id=current)))
