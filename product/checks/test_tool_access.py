"""A refusal, an omitted field and an old result must not mask an unopened file reading."""
from copy import deepcopy
import json

import pytest

from product.checks import tool_access as access


def test_unanswered_support_choice_is_probed_as_a_text_argument():
    operation = json.loads((access.CRATES / "operations/declarations/create_support_choice.json").read_bytes())
    catalogue = json.loads((access.CRATES / "assistant-tools/generated/catalogue/agent-capability-catalog.json").read_bytes())
    tools = catalogue["tools"]
    if hasattr(access, "expanded"):
        tools = access.expanded(tools)
    tool, = [entry for entry in tools if entry["name"] == operation["name"]]
    sample = operation["example"]
    assert "unanswered" not in sample
    text = "invented-text"
    probes = list(access.requests(tool["inputSchema"], sample, text))
    assert sum(call.get("arguments") == dict(sample, unanswered=text) for call in probes) == 1
    marker = tool["inputSchema"]["properties"]["arguments"]["properties"]["unanswered"]
    assert marker == {"type": "string", "const": "behaviour"}


def test_each_text_slot_is_exercised_alone_including_optional_fields_and_actual_arrays():
    key = "Closed study.json"
    schema = {"type": "object", "$defs": {"reference": {"type": "string"}}, "properties": {
        "id": {"type": "string"}, "request": {"type": "string"}, "next": {"type": "string"},
        "arguments": {"type": "object", "properties": {
            "items": {"type": "array"},
            "carried": {"type": "array", "items": {"$ref": "#/$defs/reference"}},
            "values": {"type": "object", "properties": {"kind": {"enum": ["x", "y"]}}}}}}}
    sample = {"items": [{"id": "a", "value": 1}, {"id": "b", "value": 2}]}
    calls = list(access.requests(schema, sample, key))
    assert len(calls) == 7
    assert all(json.dumps(c).count(key) == 1 for c in calls)
    assert {"next": key} in calls
    assert any(c.get("id") == key for c in calls)
    assert any(c.get("request") == key for c in calls)
    arguments = [c["arguments"] for c in calls if "arguments" in c]
    assert dict(sample, carried=[key]) in arguments
    assert dict(sample, values=dict(kind=key)) in arguments
    for index in (0, 1):
        expected = deepcopy(sample)
        expected["items"][index]["id"] = key
        assert expected in arguments


def test_input_matrix_follows_the_installed_list_and_the_generic_edit_domains():
    field = json.loads((access.CRATES / "operations/declarations/set_field.json").read_bytes())["name"]
    catalogue = {"tools": [{"name": field, "inputSchema": {"type": "object", "properties": {
        key: {"type": "string"} for key in ("id", "request", "next")}}}]}
    sample = dict(record="section", target="section", values={"wall_thickness": {"value": 9, "unit": "mm"}})
    trial = dict(services=[], samples={field: sample})
    calls = [call for batch in access.plan(catalogue, trial, "Note.txt") for call in batch["calls"]]
    arguments = dict(record="section", target="section", values=dict(tags=["Note.txt"]))
    assert any(name == field and call.get("arguments") == arguments for name, call in calls)
    for service in ("apply_changes", "check_changes"):
        assert any(name == service and call["arguments"]["changes"][0]["arguments"] == arguments
                   for name, call in calls)
    catalogue["tools"].append(dict(name="new"))
    with pytest.raises(ValueError, match="every installed"):
        list(access.plan(catalogue, trial, "Note.txt"))


@pytest.mark.parametrize("fault", ["success", "escaped", "refusal", "control", "transport", "absent", "listing"])
def test_unopened_checker_rejects_content_or_an_unmentioned_file_and_requires_a_reply(fault):
    calls = [("read_model", {})]
    result = dict(before={"state": "first"}, after={"state": "second"}, replies=[{"ok": '"Note.txt"'}])
    access.check_replies(calls, result, "Note.txt")
    entry = result["replies"][0]
    if fault == "success":
        entry["ok"] = json.dumps({"record": access.CONTENT[1]})
    elif fault == "escaped":
        entry["ok"] = json.dumps(access.CASE).replace("u", r"\u0075")
    elif fault == "refusal":
        result["replies"] = [dict(error=access.CONTENT[2], refused=True)]
    elif fault == "control":
        result["after"]["note"] = access.CONTENT[3]
    elif fault == "transport":
        result["replies"] = [dict(error="client disconnected", refused=False)]
    elif fault == "listing":
        entry["ok"] = json.dumps([access.SIBLING])
    else:
        result["replies"] = []
    with pytest.raises(ValueError):
        access.check_replies(calls, result, "Note.txt")


@pytest.mark.parametrize("fault", ["name", "view", "identity", "case", "record", "stale"])
def test_open_control_needs_the_case_in_the_persons_model_solve_and_reading(fault):
    case = dict(kind="case", id=access.CASE, fields=dict(name=dict(entered=dict(value=access.CASE))))
    model = dict(document={"records": [case]}, state="model", revision=2)
    key = dict(state=model["state"], revision=2, solve="completed")
    reading = dict(basis_ref=dict(ref_id=access.CASE, ref_type="load_case"), entity_ref="b", value=1)
    view = dict(**deepcopy(model), current=True, solve=key["solve"])
    page = dict(identity=key, current=True, rows=[dict(row=reading)])
    result = dict(model=model, solve="completed", view=view, results=page)
    access.check_opened(result)
    if fault == "name":
        case["fields"]["name"]["entered"]["value"] = "older"
        view["document"] = deepcopy(model["document"])
    elif fault == "view":
        view["document"]["records"] = []
    elif fault == "identity":
        key["revision"] = 1
    elif fault == "case":
        reading["basis_ref"]["ref_id"] = "other"
    elif fault == "record":
        reading["entity_ref"] = "a"
    else:
        view["current"] = False
    with pytest.raises(ValueError):
        access.check_opened(result)
