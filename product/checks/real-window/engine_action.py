"""Check a real Engine receipt independently of the renderer and JavaScript judge."""
from copy import deepcopy
import json
import re
from pathlib import Path

DECLARATION = Path(__file__).resolve().parents[2] / "crates/operations/declarations/confirm_value.json"


def is_confirmation(name):
    if name != DECLARATION.stem:
        return False
    entry = json.loads(DECLARATION.read_bytes())
    if entry["name"] != name or entry["effect"] != {"action": "confirm"}:
        raise ValueError("Invalid confirmation declaration")
    return True


def same(a, b):
    # Why: Booleans compare equal to integers in Python. The records must also agree on types.
    return json.dumps(a, sort_keys=True, allow_nan=False) == json.dumps(b, sort_keys=True, allow_nan=False)


def match_fields(value, fields):
    if not isinstance(fields, dict) or not fields:
        raise ValueError("No tool observations")
    for path, expected in fields.items():
        target = value
        for key in path.split("."):
            if isinstance(target, list) and key == "length":
                target = len(target)
            elif isinstance(target, list) and key.isascii() and key.isdecimal() and str(int(key)) == key and int(key) < len(target):
                target = target[int(key)]
            elif isinstance(target, dict) and key in target and re.fullmatch("[A-Za-z0-9_-]+", key):
                target = target[key]
            else:
                raise ValueError("Missing tool reading " + path)
        if isinstance(expected, (list, dict)) or not same(target, expected):
            raise ValueError("Wrong tool reading " + path)


def retained_pending(args, change, event):
    target, field = args["target"], args["field"]
    pair, = change["records"]
    record = pair["before"]["record"]
    entry = record["fields"][field]["entered"]
    source = entry["source"]
    return (args.keys() == {"target", "field"} and target and field and target == change["target"] == record["id"]
            and same(change, event["change"]) and same(pair["before"], pair["after"])
            and source["author"] == "assistant" and source["pending"] is True and "confirmation" not in source
            and "value" in entry and same(change["entries"], {field: entry}))


def check(step, tool, last, sequence, *, solve=None):
    call = step["call"]
    request = deepcopy(call["arguments"])
    if request["arguments"].get("solve") == "@last":
        if not last:
            raise ValueError("Missing prior solve")
        if step.get("read") == "Shown value" and tool.get("tableJob") != last:
            raise ValueError("The displayed table belongs to another solve")
        request["arguments"]["solve"] = last
    key = tool["key"]
    before, after = tool["before"], tool["after"]
    proof = step["toolCheck"]
    events = tool["events"]
    if (tool["route"] != "engine" or tool["name"] != call["tool"] or not same(tool["input"], request)
            or key["session"] != "window" or key["request"] != request["request"]
            or type(key["sequence"]) is not int or key["sequence"] <= sequence
            or not same(tool["started"], key) or not same(tool["ended"], key)
            or not same(tool["visible"], after) or not isinstance(events, list)):
        raise ValueError("Wrong Engine request or response")
    for view in (before, after):
        if (type(view["revision"]) is not int or view["revision"] < 1
                or not re.fullmatch(r"[a-f0-9]{64}", view["state"])):
            raise ValueError("Invalid open model identity")
    expected = request["expected"]["model"]
    if type(expected) is not int or expected < 1:
        raise ValueError("Invalid tool revision")
    unchanged = not events and same(before, after)
    result, refusal = tool["result"], tool["refusal"]
    if proof["effect"] == "refused":
        if (solve is not None or not unchanged or result is not None or not isinstance(refusal, dict)
                or not (refusal.get("reason") == "unknown_tool" and expected == before["revision"]
                        or refusal.get("reason") == "stale" and expected < before["revision"])):
            raise ValueError("Unproved refusal")
        match_fields(refusal, proof["fields"])
        return key["sequence"]
    if refusal is not None or not isinstance(result, dict) or expected != before["revision"]:
        raise ValueError("Missing tool result or wrong model revision")
    match_fields(result, proof["fields"])
    if proof["effect"] == "solve" or solve is not None or call["tool"] == "solve":
        if (proof["effect"] != "solve" or call["tool"] != "solve" or not isinstance(solve, dict)
                or not unchanged or result["state"] != "queued" or result["resource"]["received"] is not False
                or not isinstance(result["job_id"], str) or result["job_id"] in ("", last)
                or result["job_id"] != solve["job"] or not same(result["revision"], after["revision"])
                or not same(result["revision"], solve["native"]["revision"])
                or result["state"] != solve["native"]["progress"][0]["state"]):
            raise ValueError("The Engine started a different solve")
        return key["sequence"]
    if call["tool"] in ("read_model", "read_record"):
        if result["state"] != after["state"] or not same(result["revision"], after["revision"]):
            raise ValueError("Tool read a different model")
    if last and request["arguments"].get("solve") == last:
        source = result.get("identity", result)
        if (result.get("current") is not True or source["solve"] != last or source["state"] != after["state"]
                or not same(source["revision"], after["revision"])
                or not same(source["revision"], request["arguments"]["revision"])):
            raise ValueError("Tool read a different solve")
    if proof["effect"] == "read":
        if not unchanged:
            raise ValueError("Tool read changed the model")
        return key["sequence"]
    confirm = proof["effect"] == "change" and is_confirmation(call["tool"])
    if (len(events) != 1 or type(result.get("model")) is not int or result["model"] != after["revision"]
            or after["revision"] != before["revision"] + 1 or (before["state"] == after["state"]) != confirm):
        raise ValueError("Missing tool mutation")
    event, = events
    if (event["author"] != "assistant" or event["request"] != key["request"]
            or not same(event["model"], result["model"])):
        raise ValueError("Wrong tool attribution")
    if proof["effect"] == "history":
        if (event["event"] != "history" or call["tool"] not in ("undo", "redo")
                or event.get("redo") is not (call["tool"] == "redo") or result["event"] != "history"
                or any(not same(result["movement"][k], event[k]) for k in ("request", "author", "redo"))):
            raise ValueError("Wrong history movement")
    elif proof["effect"] == "change":
        change, = result["changes"]
        if confirm and not retained_pending(request["arguments"], change, event):
            raise ValueError("Assistant confirmation did not retain the pending entry")
        if (event["event"] != "change" or event["operation"] != call["tool"] or change["operation"] != call["tool"]
                or change["request"] != key["request"] or change["author"] != "assistant"):
            raise ValueError("Wrong tool change")
    else:
        raise ValueError("Unknown tool effect")
    return key["sequence"]
