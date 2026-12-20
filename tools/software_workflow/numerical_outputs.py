"""Match the clean and application observations made on separate hosted runners."""
import os
from pathlib import Path
import re


SIDES = ("base", "head")
PARTS = ("comparison", *SIDES)
NO_WORKER = "no-worker"
UNSELECTED = "not-selected"
COMMIT = re.compile("[0-9a-f]{40}")
DIGEST = re.compile("[0-9a-f]{64}")


def sides(part):
    if part not in PARTS:
        raise ValueError("Unknown numerical job")
    return SIDES if part == "comparison" else (part,)


def publish(part, base, head, reports):
    """Write only the comparison coordinates and fingerprints to GitHub's step output."""
    expected = sides(part)
    if (set(reports) != set(expected) or base == head or
            not all(isinstance(sha, str) and COMMIT.fullmatch(sha) for sha in (base, head))):
        raise ValueError("Incomplete numerical job or invalid comparison")
    entries = []
    for side in expected:
        value = reports[side]
        if not isinstance(value, str) or (value not in (NO_WORKER, UNSELECTED) and not DIGEST.fullmatch(value)):
            raise ValueError("Invalid numerical fingerprint")
        name = "clean_" + side if part == "comparison" else "worker_" + side
        entries.append(f"{name}={side}:{base}:{head}:{value}\n")
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
        output.writelines(entries)


def matched(job, head, *, full):
    """Fail even a successful matrix if reports are missing, stale or inconsistent."""
    outputs = job.get("outputs") if isinstance(job, dict) else None
    if not isinstance(outputs, dict) or not isinstance(head, str) or not COMMIT.fullmatch(head):
        return False
    base = None
    values = []
    for side in SIDES:
        clean = outputs.get("clean_" + side)
        if not isinstance(clean, str) or clean != outputs.get("worker_" + side):
            return False
        fields = clean.split(":")
        if len(fields) != 4 or fields[0] != side or fields[2] != head:
            return False
        if not COMMIT.fullmatch(fields[1]) or fields[1] in (head, "0" * 40) or base not in (None, fields[1]):
            return False
        base = fields[1]
        values.append(fields[3])
    if UNSELECTED in values:
        return not full and values == [UNSELECTED, UNSELECTED]
    if values[1] == NO_WORKER:
        return values[0] == NO_WORKER
    # Why: The fingerprints include different side labels even for identical solver answers.
    return bool(values[0] != values[1] and DIGEST.fullmatch(values[1]) and
                (values[0] == NO_WORKER or DIGEST.fullmatch(values[0])))


def consistent(job, env, *, nightly):
    """The push comparison must begin at the before commit, even across several merges."""
    event = env.get("GITHUB_EVENT_NAME")
    if event not in (("schedule", "workflow_dispatch") if nightly else
                     ("pull_request", "merge_group", "push", "workflow_dispatch")):
        return False
    if not matched(job, env.get("HEAD_SHA"), full=event in ("schedule", "workflow_dispatch")):
        return False
    supplied = env.get("BASE_SHA")
    if event in ("pull_request", "merge_group"):
        return bool(supplied and COMMIT.fullmatch(supplied) and supplied != "0" * 40)
    base = job["outputs"]["clean_base"].split(":")[1]
    return base == supplied if event == "push" or supplied else True


def unique(items):
    result = dict(items)
    if len(result) != len(items):
        raise ValueError("Repeated field in job evidence")
    return result
