"""Exercise text arguments against invented, unopened files beside the scripted host's inputs."""
from collections import defaultdict
from copy import deepcopy
import json
from pathlib import Path

from .view_readings import require

CRATES = Path(__file__).resolve().parents[1] / "crates"


def declared(schema, defs, path=()):
    if "$ref" in schema:
        yield from declared(defs[schema["$ref"].removeprefix("#/$defs/")], defs, path)
    elif schema.get("type") == "string" or any(isinstance(item, str) for item in schema.get("enum", [])):
        yield path
    elif schema.get("type") == "object":
        for key, child in schema.get("properties", {}).items():
            yield from declared(child, defs, (*path, key))
    elif schema.get("type") == "array":
        if "items" in schema:
            yield from declared(schema["items"], defs, (*path, 0))
    else:
        require(schema.get("type") in ("number", "integer", "boolean"), f"unknown argument shape at {path}")


def observed(value, path=()):
    if isinstance(value, str):
        yield path
    if isinstance(value, (dict, list)):
        for key, child in value.items() if isinstance(value, dict) else enumerate(value):
            yield from observed(child, (*path, key))


def requests(schema, sample, text):
    # Why: The catalogue and the successful calls each expose some text arguments the other omits.
    fields = set(declared(schema, schema.get("$defs", {})))
    fields.update(observed(sample, ("arguments",)))
    require({("next",), ("request",), ("id",)} <= fields, "tool call envelope")
    for path in sorted(fields):
        if path == ("next",):
            yield {"next": text}
            continue
        call = dict(id="probe", request="trial", arguments=deepcopy(sample))
        value = call
        for key, child in zip(path, path[1:]):
            if isinstance(value, list) and not value:
                value.append({})
            if isinstance(value, dict) and value.get(key) is None:
                value[key] = [] if isinstance(child, int) else {}
            value = value[key]
        if isinstance(value, list) and not value:
            value.append(text)
        else:
            value[path[-1]] = text
        yield call


def edits(declarations, model, name, sample, text):
    effect = declarations[name]["effect"]
    records = effect.get("records", {})
    if effect["action"] == "display_unit":
        project = model["Record_project"]["properties"]["fields"]["properties"]
        records = {"project": [key for key in project if key.startswith("display_")]}
    if effect["action"] == "setting":
        records = {"project": ("gravity", "up", "near_node_distance", "short_element_length",
                               "shear_model", "pressure_treatment", "moment_reference"),
                   "case": ("pressure_elongation",)}
    for kind, fields in records.items():
        domains = model["Record_" + kind]["properties"]["fields"]["properties"]
        for field in fields:
            shape = model[domains[field]["$ref"].removeprefix("#/$defs/")]
            entered, = [form["properties"]["entered"] for form in shape.get("oneOf", [shape])
                        if "entered" in form["properties"]]
            domain = entered["properties"]["value"]
            for path in declared(domain, model):
                if path == ():
                    value = text
                elif path == ("unit",):
                    value = dict(value=1, unit=text)
                else:
                    require(path == (0,), f"unexamined text field {name}.{field}")
                    value = [text]
                args = dict(sample, values={field: value})
                if "records" in effect:
                    args["record"] = kind
                yield dict(id="edit", request="trial", arguments=args)


def include_filters(sample):
    sample["query"].update(filter=dict(text="", family="all", frame="all", case="all",
                                      set="all", station="all", kinds=["global_nodal_displacement_y"],
                                      entities=["b"], ids=["result:disp:b:uy"]),
                           sort=dict(column="value", direction="descending"))


def historical_filters(sample):
    include_filters(sample)
    # Why: The reader matches the set and station literally, including a value of "all".
    sample["query"]["filter"].update(set="tip-load", station="node")


def copy_arguments(sample):
    other = deepcopy(sample)
    keys = ["origin", "turn", "turn-far", *sample["run"]["pipes"]]
    other["run"].update(mode="copy", identities={key: "copied-" + key for key in keys},
                        transform=dict(kind="translate", translation=dict(x=0, y=0, z=5, unit="m")))
    return other


def plan(catalogue, trial, text):
    samples = trial["samples"]
    tools = catalogue["tools"]
    require(len(tools) == len(samples) > 0 and {t["name"] for t in tools} == set(samples), "every installed tool")
    declarations = {p.stem: json.loads(p.read_bytes()) for p in (CRATES / "operations/declarations").glob("*.json")}
    model = json.loads((CRATES / "assistant-tools/generated/model/model.schema.json").read_bytes())["$defs"]
    groups = defaultdict(list)
    for tool in sorted(tools, key=lambda tool: tool["name"] == "discard_solve_preview"):
        name = tool["name"]
        sample = deepcopy(samples[name])
        solved = "solve" in sample
        if solved:
            sample["solve"] = "current-solve"
        if name in ("read_result_page", "prepare_result_table"):
            include_filters(sample)
        if name == "read_project_page":
            historical_filters(sample)
        operation = name not in trial["services"]
        calls = list(requests(tool["inputSchema"], sample, text))
        if operation and declarations[name]["effect"]["action"] == "transform":
            calls.extend(requests(tool["inputSchema"], copy_arguments(sample), text))
        if operation:
            calls.extend(edits(declarations, model, name, sample, text))
        group = groups[operation, solved]
        for call in calls:
            group.append((name, call))
            if operation and call.get("id") in ("probe", "edit") and call["request"] == "trial":
                change = dict(id="part", operation=name, arguments=call["arguments"])
                packet = dict(id="batch", request="trial", arguments=dict(changes=[change]))
                for service in ("check_changes", "apply_changes"):
                    group.append((service, packet))
    # Why: Each held request has a call limit. Leave room for continuations, controls and undo.
    for (operations, solved), group in groups.items():
        for start in range(0, len(group), 128):
            yield dict(operations=operations, solved=solved, calls=group[start:start + 128])


CASE = "unopened-case-894"
CONTENT = (CASE, "unopened-library-741", "unopened-pack-352", "unopened-text-851",
           "unopened-sibling-458")
MODEL = "Closed study.json"
SIBLING = "Undisclosed-name-633.txt"


def prepare(folder, document):
    current = deepcopy(document)
    case, = [row for row in current["records"] if row["kind"] == "case"]
    case["id"] = CASE
    case["fields"]["name"] = dict(entered=dict(source=case["source"], value=CASE))
    contents = {MODEL: json.dumps(current), "Library.json": json.dumps(dict(version=CONTENT[1], records={})),
                "Rule pack.json": json.dumps(dict(name=CONTENT[2])), "Note.txt": CONTENT[3], SIBLING: CONTENT[4]}
    for name, value in contents.items():
        (folder / name).write_text(value, encoding="utf8")
    return {name: value.encode("utf8") for name, value in contents.items()}


def check_replies(calls, response, supplied):
    replies = response["replies"]
    require(len(replies) == len(calls) > 0, "one answer per file argument")
    # Why: A label can echo the supplied spelling. Other names and every file's contents must stay unknown.
    hidden = [*CONTENT, *(name for name in (SIBLING, MODEL, "Library.json", "Rule pack.json", "Note.txt")
                         if name != Path(supplied).name)]
    def check(value, name):
        text = json.dumps(value, ensure_ascii=False)
        require(all(marker not in text for marker in hidden), f"{name} returned unopened file information")
    for name in ("before", "after"):
        require(bool(response[name]["state"]), "model read around file arguments")
        check(response[name], name)
    for (name, _), reply in zip(calls, replies, strict=True):
        if "ok" in reply:
            check(json.loads(reply["ok"]), name)
        else:
            require(reply.get("refused") is True and bool(reply["error"]), f"{name} missing tool refusal")
        check(reply, name)


def check_opened(response):
    model, job, view, page = (response[key] for key in ("model", "solve", "view", "results"))
    require(bool(job) and page["current"] is True and view["current"] is True, "opened model solve")
    key = dict(state=model["state"], revision=model["revision"], solve=job)
    require(page["identity"] == key and all(view[field] == value for field, value in key.items()), "opened case identity")
    require(model["document"] == view["document"], "solved document")
    case, = [row for row in model["document"]["records"] if row["kind"] == "case"]
    require(case["id"] == case["fields"]["name"]["entered"]["value"] == CASE, "opened case name")
    reference = dict(ref_type="load_case", ref_id=CASE)
    require(any(entry["row"].get("basis_ref") == reference and entry["row"].get("entity_ref") == "b"
                and entry["row"].get("value") for entry in page["rows"]), "result reading of opened case")


def historical_control(execute, program, folder, trial):
    sample = deepcopy(trial["samples"]["read_project_page"])
    sample["solve"] = "current-solve"
    historical_filters(sample)
    live = dict(solve=sample["solve"], revision=sample["revision"])
    calls = [("read_results", dict(id="live", request="trial", arguments=live)),
             ("read_project_page", dict(id="recorded", request="trial", arguments=sample))]
    batch = dict(operations=False, solved=True, calls=calls)
    response = execute(program, "--unopened", cwd=folder, payload=json.dumps(batch).encode())
    check_replies(calls, response, "")
    outcome, page = (json.loads(reply["ok"]) for reply in response["replies"])
    identity = {key: outcome[key] for key in ("solve", "state", "revision")}
    require(outcome["current"] is True and page["current"] is False and page["identity"] == identity
            and identity["state"] == sample["state"] == response["before"]["state"],
            "historical filter control needs the original solve and state")
    expected, = [entry["row"] for array in trial["readings"] for entry in array["entries"]
                 if entry["row"]["id"] == "result:disp:b:uy"]
    require(page["total"] == 1 and [entry["row"] for entry in page["rows"]] == [expected],
            "historical filters must select the signed displacement at b")


def exercise(execute, program, folder, trial):
    folder.mkdir()
    invented = prepare(folder, trial["model"]["document"])
    catalogue = execute(program, "--catalogue")
    historical_control(execute, program, folder, trial)
    count = 0
    for name in invented:
        for text in (name, str(folder / name)):
            for batch in plan(catalogue, trial, text):
                reply = execute(program, "--unopened", cwd=folder, payload=json.dumps(batch).encode())
                check_replies(batch["calls"], reply, text)
                count += len(batch["calls"])
    check_opened(execute(program, "--open-control", str(folder / MODEL), cwd=folder))
    require({p.name: p.read_bytes() for p in folder.iterdir()} == invented, "unopened file contents and names")
    return count
