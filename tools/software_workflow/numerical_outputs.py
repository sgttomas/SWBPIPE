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
    if set(reports) != set(expected) or not COMMIT.fullmatch(base) or not COMMIT.fullmatch(head) or base == head:
        raise ValueError("Incomplete numerical job or invalid comparison")
    entries = []
    for side in expected:
        value = reports[side]
        if value not in (NO_WORKER, UNSELECTED) and not DIGEST.fullmatch(value):
            raise ValueError("Invalid numerical fingerprint")
        name = "clean_" + side if part == "comparison" else "worker_" + side
        entries.append(f"{name}={side}:{base}:{head}:{value}\n")
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
        output.writelines(entries)


def matched(job, head):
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
        if not COMMIT.fullmatch(fields[1]) or fields[1] == head or base not in (None, fields[1]):
            return False
        base = fields[1]
        values.append(fields[3])
    if UNSELECTED in values:
        return values == [UNSELECTED, UNSELECTED]
    if values[1] == NO_WORKER:
        return values[0] == NO_WORKER
    return bool(DIGEST.fullmatch(values[1]) and (values[0] == NO_WORKER or DIGEST.fullmatch(values[0])))
