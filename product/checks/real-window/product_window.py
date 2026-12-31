"""Build and drive the checked revision in a private, disposable product installation."""
import argparse
from base64 import b64decode
from collections import defaultdict
import csv
from hashlib import sha256
import io
import json
import os
import re
from pathlib import Path
import secrets
import shutil
import subprocess
import sys
import tempfile

from product.checks import assurance_run, verdict, window_assets
from . import engine_action, pack_free, scene, supplied


def executable(output: str, target: Path, *, engine=False) -> Path:
    name, kind = ("tool_window", "example") if engine else ("swbpipe-app", "bin")
    programs = []
    for line in output.splitlines():
        message = json.loads(line)
        if (message.get("reason") == "compiler-artifact" and message.get("executable")
                and message["target"]["name"] == name and kind in message["target"]["kind"]
                and "native-smoke" in message["features"]):
            programs.append(Path(message["executable"]).resolve())
    if len(programs) != 1 or not programs[0].is_relative_to(target.resolve()):
        raise ValueError("Expected one new product executable built with the window hook")
    return programs[0]


def build(product: Path, target: Path, *, engine=False) -> Path:
    window_assets.assemble(product)
    env = verdict.isolate_cargo(dict(os.environ, CARGO_TARGET_DIR=str(target)))
    program = ["-p", "swbpipe-app"]
    if engine:
        node = subprocess.check_output(["node", "-p", "process.execPath"], text=True).strip()
        env["SWBPIPE_TEST_NODE"] = str(Path(node).resolve(strict=True))
        program = ["-p", "swbpipe-assistant-tools", "--example", "tool_window"]
    output = subprocess.check_output(
        ["cargo", "build", "--locked", *program, "--features", "native-smoke",
         "--config", "profile.dev.debug=false", "--message-format=json-render-diagnostics"],
        cwd=product, env=env, text=True, stderr=sys.stdout)
    binary = executable(output, target, engine=engine)
    if engine:
        notices = "THIRD_PARTY_NOTICES.md"
        supplied = binary.parent.parent / notices
        if supplied.read_bytes() != (product.parent / "docs" / notices).read_bytes():
            raise ValueError("Different product notices in the scripted build")
        shutil.copyfile(supplied, binary.parent / notices)
    return binary


RESULT_HEADERS = ["Quantity", "Entity", "Case", "Location", "Frame", "Component",
                  "Value", "Unit", "Entered source", "Kind", "ID", "Sign convention"]


def ordered_rows(step, table, solved, turns):
    previous = table.get("previous")
    view, reference = step.get("csvView"), step.get("csvRows")
    if (not isinstance(previous, list) or not 1 <= len(previous) <= 31 or len(previous) != len(turns)
            or not isinstance(reference, list) or not 8 * len(turns) < len(reference) <= 8 * (len(turns) + 1)
            or not isinstance(view, dict) or set(view) != {"text", "family", "filters", "units", "sort"}):
        raise ValueError("Incomplete CSV walk or reference")
    solve, revision, state = solved
    keys = ["quantity", "entity", "case", "station", "frame", "component", "value",
            "si_unit" if view["units"] == "si" else "unit", "source_value", "kind", "id", "sign_convention"]
    rows = []
    for page, action in zip([*previous, table], [*turns, step["id"]], strict=True):
        start = len(rows)
        end = min(start + 8, len(reference))
        if (not isinstance(page, dict) or page.get("id") != action or page.get("solve") != solve
                or type(page.get("revision")) is not int or page["revision"] != revision or page.get("state") != state
                or page.get("view") != view or page.get("columns") != RESULT_HEADERS or page.get("keys") != keys
                or page.get("range") != f"{start + 1}–{end} of {len(reference)}"
                or not isinstance(page.get("rows"), list) or len(page["rows"]) != end - start):
            raise ValueError("Missing, misplaced or mismatched CSV page")
        rows.extend(page["rows"])
    return rows


def check_export(step, receipt, table, solved, turns=()):
    if (not solved or step["click"] != "Save CSV" or step.get("read") != "CSV save"
            or not isinstance(table, dict) or not isinstance(receipt["csv"], str)):
        raise ValueError("A CSV save must follow a solve and display its receipt")
    solve, revision, state = solved
    if (not isinstance(state, str) or not re.fullmatch(r"[0-9a-f]{64}", state)
            or table.get("solve") != solve
            or type(table.get("revision")) is not int or table["revision"] != revision):
        raise ValueError("CSV table does not match the requested solve and revision")
    columns, rows = table.get("columns"), table.get("rows")
    if "csvView" in step:
        rows = ordered_rows(step, table, solved, turns)
    elif ("previous" in table or "csvRows" in step or not isinstance(rows, list)
          or table.get("range") != f"1–{len(rows)} of {len(rows)}"):
        raise ValueError("The complete selected page must be visible before saving")
    if (not isinstance(columns, list) or not columns or not all(isinstance(c, str) and c for c in columns)
            or not rows
            or not all(isinstance(row, list) and len(row) == len(columns) for row in rows)):
        raise ValueError("The complete selected page must be visible before saving")
    message = f"Saved {len(rows)} {'row' if len(rows) == 1 else 'rows'} to {receipt['name']}"
    data = b64decode(receipt["csv"], validate=True)
    if (step.get("expect") != message or not data.startswith(b"\xef\xbb\xbf")
            or sha256(data).hexdigest() != receipt["sha256"]):
        raise ValueError("Wrong CSV file receipt")
    metadata = [["Solve", solve], ["State", state], ["Revision", str(revision)]]
    records = csv.reader(io.StringIO(data.decode("utf-8-sig"), newline=""), strict=True)
    if list(records) != [*metadata, columns, *rows]:
        raise ValueError("CSV differs from the solved table on screen")
    # Why: Display and file can agree on the same wrong tie or value.
    if "csvView" in step and rows != step["csvRows"]:
        raise ValueError("Displayed rows and CSV differ from the independent reference")


def check_choice(step, action, fixtures, known, *, solved=None, turns=()):
    if ("choose" in step) != ("choice" in action):
        raise ValueError("Missing or unexpected chooser answer")
    if "choose" not in step:
        return
    selection = step["choose"]
    if (not isinstance(selection, dict) or len(selection) != 1
            or not isinstance(step.get("click"), str) or not step["click"].strip()
            or {"call", "solve", "enter", "select", "scroll"}.intersection(step)):
        raise ValueError("Invalid chooser request")
    (kind, name), = selection.items()
    receipt = action["choice"]
    question = receipt.get("question") if isinstance(receipt, dict) else 0
    if (question is not None and (not isinstance(question, str) or not question)
            or "asks" in step and question != step["asks"] or question and kind in {"save", "csv"}):
        raise ValueError("Wrong question before the file choice")
    if kind in {"cancel", "keep"}:
        if (name is not True or kind == "keep" and not question
                or receipt != {"kind": kind, "name": None, "remaining": 0, "question": question}):
            raise ValueError("Wrong receipt for a declined file choice")
        return
    extension = "csv" if kind == "csv" else "(json|swbpipe)"
    if kind not in {"fixture", "save", "reopen", "csv"} or not isinstance(name, str) or not re.fullmatch(
            r"[A-Za-z0-9][A-Za-z0-9 _-]*\." + extension, name):
        raise ValueError("Invalid chooser file name or operation")
    keys = {"kind","name","remaining","question","sha256"}
    if kind == "csv":
        keys.add("csv")
    if (not isinstance(receipt, dict) or set(receipt) != keys
            or receipt["kind"] != kind or receipt["name"] != name
            or type(receipt["remaining"]) is not int or receipt["remaining"] != 0
            or not isinstance(receipt["sha256"], str) or not re.fullmatch(r"[0-9a-f]{64}", receipt["sha256"])
            or receipt["sha256"] == sha256(b"").hexdigest()):
        raise ValueError("Missing or wrong file receipt")
    key = name.lower()
    if kind == "reopen":
        if known.get(key) != (name, receipt["sha256"]):
            raise ValueError("The reopened file does not match a preceding save")
        return
    if key in known:
        raise ValueError("Reused model destination")
    if kind == "csv":
        check_export(step, receipt, action.get("table"), solved, turns)
        known[key] = None
    elif kind == "fixture":
        path = fixtures / name
        if (path.resolve() != path.absolute() or not path.is_file() or path.stat().st_nlink != 1
                or name not in os.listdir(fixtures)):
            raise ValueError("Expected a regular model fixture")
        if sha256(path.read_bytes()).hexdigest() != receipt["sha256"]:
            raise ValueError("Wrong model fixture bytes")
        known[key] = None
    else:
        known[key] = (name, receipt["sha256"])


def check_delivery(solve, delayed, held):
    if not held:
        raise ValueError("Missing held solve")
    native = solve["native"]
    delivery = native["delivery"]
    source = delivery["source"]
    order = delivery["order"]
    revision = native["revision"]
    if (not engine_action.same(held, dict(job=native["id"], revision=revision, modelState=native["modelState"],
                                          start=delayed["start"]))
            or held["job"] != delivery["job"] or held["start"] != delivery["start"]
            or not isinstance(order, list) or len(order) != 4 or any(type(n) is not int or n < 0 for n in order)
            or order != sorted(set(order)) or delivery["target"] != delayed["target"]
            or delivery["field"] != delayed["field"] or delivery["author"] != "person"
            or delivery["kind"] != "point_load" or not engine_action.same(delivery["revision"], revision + 1)
            or not engine_action.same(delivery["model"], revision + 1)
            or not delivery["state"] or delivery["state"] == native["modelState"]
            or source["solve"] != native["id"] or source["current"] is not False
            or source["target"] != delayed["target"] or source["state"] != native["modelState"]
            or not engine_action.same(source["revision"], revision)
            or not engine_action.same(delivery["entered"], delivery["visible"])
            or engine_action.same(delivery["entered"], source["value"]) or solve["preview"] != "Earlier revision"):
        raise ValueError("Wrong order, identity or display for the delayed solve")
    for quantity in (delivery["entered"], source["value"]):
        if type(quantity["value"]) not in (int, float) or not isinstance(quantity["unit"], str) or not quantity["unit"]:
            raise ValueError("Missing load quantity at late delivery")


def check_actions(launch, expected, setup, fixtures, known):
    opened = launch.get("opened")
    if setup and (type(opened) is not int or opened < 2):
        raise ValueError("Missing opening model revision")
    changed = None
    last, sequence = None, 0
    solves = {}
    jobs = set()
    running = {}
    latest = held = None
    turns = []
    references = {}

    def claim(job):
        if not isinstance(job, str) or not job.strip() or job in jobs:
            raise ValueError("Invalid or repeated solve identity")
        jobs.add(job)

    for action in launch["actions"]:
        step = expected.get((launch["file"], action["id"]))
        if step is None or ("call" in step) != ("tool" in action) or ("solve" in step) != ("solve" in action):
            raise ValueError("Missing or substituted product action")
        if "scroll" in step and (not isinstance(step["scroll"], str) or not step["scroll"].strip()
                                 or step["scroll"] != step.get("read")
                                 or {"call", "click", "enter", "select", "solve", "choose"}.intersection(step)):
            raise ValueError("Scroll must name only the value being read")
        if "table" in action and not (isinstance(step.get("choose"), dict) and "csv" in step["choose"]):
            raise ValueError("Missing or unexpected results table")
        source = step.get("csvFrom", latest)
        if "csvFrom" in step and (not isinstance(source, str) or source not in solves
                                 or "csv" not in step.get("choose", {})):
            raise ValueError("CSV source must name a previous solve in this launch")
        if "csvPage" in step:
            if step["csvPage"] is not True or step.get("click") != "Next" or "choose" in step or len(turns) >= 31:
                raise ValueError("Invalid CSV page turn")
            turns.append(action["id"])
        elif turns or "csvView" in step or "csvRows" in step:
            if not turns or "csvView" not in step or "csv" not in step.get("choose", {}):
                raise ValueError("Interrupted CSV walk")
            reference = step.get("csvRows")
            view = step["csvView"]
            if not isinstance(view, dict):
                raise ValueError("Missing CSV view")
            selection = {**view, "sort": None, "solve": source}
            if isinstance(reference, dict):
                name, order = reference.get("from"), reference.get("order")
                original = references.get(name) if isinstance(name, str) else None
                if (set(reference) != {"from", "order"} or not original or not engine_action.same(original[0], selection)
                        or not isinstance(order, list) or any(type(i) is not int for i in order)
                        or sorted(order) != list(range(len(original[1])))):
                    raise ValueError("Invalid ordered CSV reference")
                step = {**step, "csvRows": [original[1][i] for i in order]}
            elif isinstance(reference, list):
                references[action["id"]] = selection, reference
        check_choice(step, action, fixtures, known, solved=solves.get(source), turns=turns)
        if "csvView" in step:
            turns.clear()
        if "call" in step:
            try:
                if step["call"].get("via") != "engine" or (setup and not sequence and action["tool"]["before"]["revision"] != opened):
                    raise ValueError("Wrong route or initial model revision")
                if step["call"]["tool"] not in launch["identity"]["capabilities"]:
                    raise ValueError("Engine trial needs an installed window command")
                sequence = engine_action.check(step, action["tool"], last, sequence, solve=action.get("solve"))
            except (KeyError, TypeError, IndexError, AttributeError) as exc:
                raise ValueError("Incomplete Engine receipt") from exc
            if action["tool"]["events"]:
                changed = action["tool"]["after"]["revision"]
        elif "toolCheck" in step:
            raise ValueError("Unexpected Engine verification")
        if ("quit" in step) != ("quit" in action):
            raise ValueError("Missing or wrong question for a quit")
        if "quit" in step:
            asks = step.get("asks")
            if (step["quit"] not in ("menu", "key", "dock", "logout") or not isinstance(asks, str)
                    or not asks.strip() or action["quit"] != dict(how=step["quit"], question=asks)
                    or {"call", "solve", "click", "enter", "select", "scroll", "choose", "starts", "ended",
                        "holdOutcome"}.intersection(step)):
                raise ValueError("Missing or wrong question for a quit")
        if ("starts" in step) != ("started" in action) or ("ended" in step) != ("ended" in action):
            raise ValueError("Missing or unexpected running solve")
        if "started" in action:
            start = action["started"]
            if step["starts"] is not True or step.get("click") != "Solve" or not isinstance(start, dict):
                raise ValueError("Missing running solve")
            job, revision = start.get("job"), start.get("revision")
            claim(job)
            # Why: verify checks the displayed text independently against this same expectation.
            if (type(revision) is not int or not 0 < revision < 2**53
                    or (step.get("read") == "Revision" and step.get("expect") != str(revision))):
                raise ValueError("Missing or wrong running solve revision")
            running[job] = action["id"]
        if "ended" in action:
            end = action["ended"]
            if (not isinstance(end, dict) or not isinstance(end.get("job"), str)
                    or running.pop(end["job"], None) != step["ended"] or end["state"] != "completed"
                    or end["available"] is not True or end["current"] is not True):
                raise ValueError("The running solve did not finish")
        if ("holdOutcome" in step) != ("held" in action):
            raise ValueError("Missing or unexpected held solve")
        if "held" in action:
            pending = action["held"]
            if (held or step["holdOutcome"] is not True or step.get("click") != "Solve" or not latest
                    or not isinstance(pending, dict)
                    or not engine_action.same(pending["revision"], solves[latest][1])
                    or pending["modelState"] != solves[latest][2]):
                raise ValueError("Expected a distinct solve on the same revision")
            claim(pending.get("job"))
            held = dict(pending, start=step["id"])
        if "solve" in step:
            solve = action["solve"]
            delayed = step["solve"].get("delayed")
            if delayed:
                check_delivery(solve, delayed, held)
                held = None
            elif held or "delivery" in solve["native"]:
                raise ValueError("Unexpected solve delivery")
            last = solve["job"]
            native = solve["native"]
            revision = native["revision"]
            worker = native["worker"]
            if type(worker) is not int or worker < 1 or worker == launch["pid"]:
                raise ValueError("The solve did not use a separate process")
            if (type(revision) is not int or revision < 1 or type(native["solved"]) is not int
                    or revision != native["solved"] or native["current"] is not True or native["available"] is not True
                    or native["phase"] != "completed" or not native["id"] or native["id"] != solve["job"]
                    or solve["revision"] != str(revision) or solve["outcome"] != "Completed"):
                raise ValueError("Wrong native or displayed outcome")
            if not delayed:
                claim(solve["job"])
            panel = solve.get("panel")
            if (not isinstance(panel, str) or solve["job"] not in panel or solve["outcome"] not in panel
                    or re.search(r"\b(standing|numerical health|not assessed|sensitive|quality unresolved|solve failed|"
                                 r"checks passed|checks found no problem|needs recompute|"
                                 r"published solve quality|eligible|approved|qualified|compliant)\b",
                                 re.sub(r"[\s_-]+", " ", panel), re.IGNORECASE)):
                raise ValueError("Missing solve panel evidence or retained standing display")
            if changed is not None and revision != changed:
                if revision < changed or native.get("laterPersonEdit") != revision:
                    raise ValueError("The solve lost the scripted edit")
            status = native["status"]
            if (status["current"] is not (not delayed) or type(status["revision"]) is not int or status["revision"] != revision
                    or status["phase"] != "completed" or status["id"] != native["id"]):
                raise ValueError("The job status disagrees with the outcome")
            messages = native["progress"]
            if (not messages or len(messages) != len(solve["progress"])
                    or any(type(item["revision"]) is not int or item["revision"] != revision
                           or item["state"].replace("_", " ") != visible.lower()
                           for item, visible in zip(messages, solve["progress"]))):
                raise ValueError("Progress differs from the solve messages")
            # Why: An earlier preview retains its own state across edits, undo and later solves.
            latest = action["id"]
            solves[latest] = solve["job"], revision, native.get("modelState")
    if turns:
        raise ValueError("Unfinished CSV walk")
    if held:
        raise ValueError("Unreleased solve outcome")


def verify(result, built, steps: Path) -> int:
    files = {}
    setups = set()
    supplied_files = set()
    for path in steps.glob("*/*.json"):
        document = json.loads(path.read_bytes())
        if document.get("window") == "product":
            name = path.relative_to(steps.parent).as_posix()
            files[name] = document["steps"]
            if "supplied" in document:
                if document["supplied"] != "cantilever" or "setup" in document:
                    raise ValueError("Unexpected supplied result")
                supplied_files.add(name)
            if "setup" in document:
                setups.add(name)
    first = "steps/DEL-10-06/opening.json"
    if first not in files:
        raise ValueError("Missing the first product step")
    if (result["window"] != "product" or result["head"] != built["head"] or result["invocation"] != built["invocation"]
            or not result["launches"] or not result["steps"] or result["launches"][0]["file"] != first
            or result["steps"][0]["file"] != first):
        raise ValueError("Product-window evidence does not match this build and invocation")
    launches = defaultdict(list)
    for file, sequence in files.items():
        ids = []
        for step in sequence:
            if "restart" in step:
                launches[file].append((ids, step["restart"]))
                ids = []
            else:
                ids.append(step["id"])
        launches[file].append((ids, "quit"))
    observed_files = defaultdict(list)
    choices = defaultdict(dict)
    processes = {}
    seen = set()
    expected = {(file, step["id"]): step for file, steps in files.items() for step in steps if "restart" not in step}
    for index, launch in enumerate(result["launches"], 1):
        if (launch["executable"] != built["sha256"] or launch["failures"]
                or launch["identity"]["title"] != "SWBPIPE" or "read_capabilities" not in launch["identity"]["capabilities"]):
            raise ValueError("Wrong or failed product launch")
        if (launch["launch"] != index or type(launch["pid"]) is not int or launch["pid"] < 1
                or launch["pid"] in seen):
            raise ValueError("Invalid process or launch identity")
        seen.add(launch["pid"])
        status = (None, "SIGKILL") if launch["ending"] == "kill" else (0, None)
        if (launch["status"], launch["signal"]) != status:
            raise ValueError("Wrong product exit")
        file = launch["file"]
        if file in supplied_files:
            supplied.verify(launch.get("supplied"), files[file], steps.resolve().parents[2])
            supplied.challenge(launch["supplied"], files[file], steps.resolve().parents[2])
        elif "supplied" in launch:
            raise ValueError("This trial requires a session without supplied results")
        check_actions(launch, expected, file in setups and not observed_files[file],
                      steps.resolve().parents[2] / "app/tests/fixtures", choices[file])
        if file == "steps/DEL-08-01/mechanics-without-pack.json":
            pack_free.verify(launch, result["steps"])
        action_ids = [row["id"] for row in launch["actions"]]
        observed_files[file].append((action_ids, launch["ending"]))
        for row in launch["actions"]:
            processes[file, row["id"]] = launch["pid"]
    if observed_files != launches:
        raise ValueError("Missing or unexpected product launches")
    for row in result["steps"]:
        step = expected.pop((row["file"], row["id"]), None)
        if (not step or row["status"] != "passed" or row["falsified"] != "failed" or row["piece"] != row["file"].split("/")[1]
                or row["requirements"] != step["requirements"] or row["items"] != step["items"]):
            raise ValueError("Unproved or misattributed product step")
        observed, = row["observed"]
        label, value = step["read"], step["expect"]
        if isinstance(label, dict):
            label = "Window " + label["list"]
            value = json.dumps(value, ensure_ascii=False, separators=(",", ":"))
        elif value == {"process": "launched"}:
            value = str(processes[row["file"], row["id"]])
        if observed != {"label": label, "value": value, "expected": value, "falsified": "failed"}:
            raise ValueError("Wrong product observation")
    if expected:
        raise ValueError("Missing product steps")
    return len(result["steps"])


def needs_engine(actions):
    return any(step.get("call", {}).get("via") == "engine" for step in actions)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--results", type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[3]
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
    invocation = secrets.token_hex(16)
    with tempfile.TemporaryDirectory(prefix="product-window-") as folder:
        work = Path(folder).resolve()
        assurance_run.export(root, head, work, native_inputs=True)
        product = work / "product"
        steps = product / "checks/real-window/steps"
        actions = [step for file in steps.glob("*/*.json") for step in json.loads(file.read_bytes())["steps"]]
        if any(isinstance(step.get("read"), dict) and step["read"].get("list", "").startswith("drawing ")
               for step in actions):
            scene.capture(product, pictures=False)
        app = build(product, verdict.library_target(product, work / "target"), engine=needs_engine(actions))
        built = {"head": head, "invocation": invocation, "app": str(app), "sha256": sha256(app.read_bytes()).hexdigest()}
        command = ["node", "checks/real-window/product-check.mjs", head, invocation, str(work / "results.json")]
        subprocess.run(command, input=json.dumps(built), cwd=product, text=True, check=True)
        result = json.loads((work / "results.json").read_bytes())
        count = verify(result, built, steps)
        subprocess.run(["node", "checks/real-window/minimum-frame.mjs", str(work)],
                       input=json.dumps(built), cwd=product, text=True, check=True)
        if args.results:
            with args.results.open("x", encoding="utf8") as stream:
                json.dump(result, stream, ensure_ascii=False, indent=2)
                stream.write("\n")
        print(json.dumps({"passed": count, "failed": 0, "skipped": 0}))


if __name__ == "__main__":
    main()
