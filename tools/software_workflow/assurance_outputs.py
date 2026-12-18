"""Bind the mutation work of isolated runners to one complete committed comparison."""
from hashlib import sha256
import json
import os
from pathlib import Path
import re


PARTS = ("first", "second", "third", "fourth")
CANDIDATES = ("pull_request", "merge_group")
FULL = ("push", "workflow_dispatch", "schedule")
COMMIT = re.compile("[0-9a-f]{40}")
DIGEST = re.compile("[0-9a-f]{64}")


def parts(event):
    if event in CANDIDATES:
        return ("whole",)
    if event in FULL:
        return PARTS
    raise ValueError("Unknown hosted assurance event")


def fingerprint(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def counts(results):
    ordinary = sum(row["outcome"] == "killed" for row in results)
    interrupted = sum(row["outcome"] == "interrupted" for row in results)
    if ordinary + interrupted != len(results):
        raise ValueError("Incomplete assurance detections")
    return [ordinary, interrupted, fingerprint(results)]


class Assignment:
    """Each runner enumerates all sites before attempting any of its own."""

    def __init__(self, event, part):
        self.event = event
        self.part = part
        self.names = parts(event)
        if part not in self.names:
            raise ValueError("Wrong assurance part for this event")
        self.expected = {name: [] for name in self.names}
        self.total = 0
        self.selected = set()

    def assign(self, path, index, site, change, interruption):
        name = self.names[self.total % len(self.names)]
        self.total += 1
        outcome = "interrupted" if interruption else "killed"
        self.expected[name].append(dict(site=site, change=change, outcome=outcome))
        if name != self.part:
            return False
        self.selected.add((path, index))
        return True

    def publish(self, summary):
        if summary["event"] != self.event or summary["results"] != self.expected[self.part]:
            raise ValueError("Assurance results differ from the assigned sites")
        actual = counts(summary["results"])
        if (actual[:2] != [summary["mutants"], summary["interruptions"]]
                or actual[:2] != [summary["killed"], summary["interrupted"]]):
            raise ValueError("Mismatched assurance counts")
        plan = {name: counts(rows) for name, rows in self.expected.items()}
        measured = {key: summary[key] for key in
                    ("coverage", "lineage", "files", "lines", "branches", "inherited")}
        entry = dict(event=self.event, head=summary["head"], base=summary["base"], target=summary["target"],
                     mode=summary["mode"], coverage=fingerprint(measured), plan=plan, part=self.part, actual=actual)
        line = json.dumps(entry, separators=(",", ":"))
        with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
            output.write(f"{self.part}={line}\n")


def _unique(items):
    result = dict(items)
    if len(result) != len(items):
        raise ValueError("Repeated field in assurance evidence")
    return result


def matched(job, event, base, head, target):
    """Require all parts to agree on coverage, the complete plan and each ordered result."""
    try:
        names = parts(event)
        outputs = job["outputs"]
        if not isinstance(outputs, dict) or set(outputs) != set(names):
            return False
        if not all(COMMIT.fullmatch(value) for value in (base, head)) or base == head:
            return False
        if event in CANDIDATES:
            if not COMMIT.fullmatch(target):
                return False
        elif target is not None:
            return False
        agreement = None
        for name in names:
            item = json.loads(outputs[name], object_pairs_hook=_unique)
            if item.pop("part") != name or item.pop("actual") != item["plan"][name]:
                return False
            if agreement is None:
                agreement = item
            if (item != agreement or (item["event"], item["base"], item["head"], item["target"])
                    != (event, base, head, target) or not DIGEST.fullmatch(item["coverage"])):
                return False
        plan = agreement["plan"]
        if not isinstance(plan, dict) or set(plan) != set(names):
            return False
        sizes = []
        for name in names:
            ordinary, interrupted, digest = plan[name]
            if not all(type(n) is int and n >= 0 for n in (ordinary, interrupted)) or not DIGEST.fullmatch(digest):
                return False
            sizes.append(ordinary + interrupted)
            if (sizes[-1] == 0) != (digest == fingerprint([])):
                return False
        total = sum(sizes)
        if sizes != [len(range(i, total, len(names))) for i in range(len(names))]:
            return False
        if total:
            return agreement["mode"] == "coverage+mutation"
        return agreement["mode"] == "not-applicable" or (event in CANDIDATES and agreement["mode"] == "coverage")
    except (KeyError, TypeError, ValueError, AttributeError, OverflowError, RecursionError):
        return False
