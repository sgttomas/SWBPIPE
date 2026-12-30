"""Check one ordinary, current solve between reads of the empty working pack."""
from copy import deepcopy
import math

from .engine_action import same


def check(actions, readings):
    if [row["id"] for row in readings] != [row["id"] for row in actions]:
        raise ValueError("Mechanics observations are out of order")
    native = [row for row in actions if "tool" in row or "solve" in row]
    if [row["tool"]["name"] if "tool" in row else "solve" for row in native] != [
            "read_pack", "solve", "prepare_result_table", "read_pack"]:
        raise ValueError("Expected one solve and one reading between two pack checks")
    before, solve, reading, after = native
    outcome, = readings[-1]["observed"]
    if (readings[-1]["id"] == after["id"] or outcome["label"] != "Rule outcomes"
            or outcome["value"] != "No rule pack is open. No ratio is shown."):
        raise ValueError("Missing visible confirmation of the empty pack after the reading")
    job = solve["solve"]["native"]
    identity = dict(revision=job["revision"], state=job["modelState"])
    if any(not same(row["tool"]["before"], identity) for row in (before, reading, after)):
        raise ValueError("The pack checks and result must belong to the solved model")
    empty = dict(revision=1, document=dict(content=None, text=None, limits={}))
    if any(not same(row["tool"]["result"], empty) for row in (before, after)):
        raise ValueError("Expected an untouched empty pack before and after mechanics")

    tool = reading["tool"]
    page = tool["result"]
    if tool["tableJob"] != job["id"] or not same(page["identity"], dict(identity, solve=job["id"])):
        raise ValueError("The visible and native tables must show this solve")
    row, = page["rows"]
    # Why: The independent cantilever comparison uses the relative tolerance from the application test.
    inertia = math.pi * (0.2**4 - 0.18**4) / 64
    tip_mm = -800 * 2**3 * 1000 / (3 * 200e9 * inertia)
    value, cells = row["value"], row["cells"]
    shown, = [x["observed"][0] for x in readings if x["id"] == reading["id"]]
    if (type(value) not in (int, float) or not math.isclose(value, tip_mm, rel_tol=1e-10)
            or cells[6:8] != [format(tip_mm, ".6g"), "mm"] or cells[8] != f"{value} mm"
            or shown["label"] != "Shown value" or shown["value"] != " ".join(cells[6:8])):
        raise ValueError("Wrong signed cantilever reading")


def verify(launch, steps):
    actions = launch["actions"]
    readings = [r for r in steps if r["file"] == launch["file"]]
    check(actions, readings)
    # Why: A wrong source or altered number can leave every displayed character unchanged.
    for change in ("before", "after", "sequence", "state", "limits", "value", "source"):
        trial = deepcopy(actions)
        before, solve, reading, after = [a for a in trial if "tool" in a or "solve" in a]
        row = reading["tool"]["result"]["rows"][0]
        if change == "before":
            del before["tool"]
        elif change == "after":
            del after["tool"]
        elif change == "sequence":
            before["id"], after["id"] = after["id"], before["id"]
        elif change == "state":
            solve["solve"]["native"]["modelState"] += "-other"
        elif change == "limits":
            after["tool"]["result"]["document"]["limits"]["limit"] = {}
        elif change == "value":
            row["value"] *= -1
        else:
            row["cells"][8] = "0 mm"
        try:
            check(trial, readings)
        except ValueError:
            continue
        raise ValueError("Unchallenged mechanics evidence: " + change)
