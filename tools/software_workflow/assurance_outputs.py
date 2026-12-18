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
        if (summary["event"] != self.event or summary["part"] != self.part or type(summary["total_sites"]) is not int
                or summary["total_sites"] != self.total or summary["results"] != self.expected[self.part]):
            raise ValueError("Assurance results differ from the assigned sites")
        if (type(summary["files"]) is not int or not isinstance(summary["coverage"], dict)
                or len(summary["coverage"]) != summary["files"]
                or bool(summary["coverage"]) != (summary["mode"] != "not-applicable")):
            raise ValueError("Missing or inconsistent assurance coverage")
        actual = counts(summary["results"])
        if (any(type(summary[k]) is not int for k in ("mutants", "killed", "interruptions", "interrupted"))
                or actual[:2] != [summary["mutants"], summary["interruptions"]]
                or actual[:2] != [summary["killed"], summary["interrupted"]]):
            raise ValueError("Mismatched assurance counts")
        plan = {name: counts(rows) for name, rows in self.expected.items()}
        measured = {key: summary[key] for key in
                    ("coverage", "lineage", "files", "lines", "branches", "inherited")}
        entry = dict(event=self.event, head=summary["head"], base=summary["base"], target=summary["target"],
                     mode=summary["mode"], coverage=fingerprint(measured), plan=plan, part=self.part, actual=actual)
        _check(entry, self.names, self.part)
        line = json.dumps(entry, separators=(",", ":"))
        with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
            output.write(f"{self.part}={line}\n")


def unique(items):
    result = dict(items)
    if len(result) != len(items):
        raise ValueError("Repeated field in assurance evidence")
    return result


def _size(result):
    if not isinstance(result, list) or len(result) != 3:
        raise ValueError("Missing assurance counts or digest")
    ordinary, interrupted, digest = result
    if not all(type(n) is int and n >= 0 for n in (ordinary, interrupted)) or not DIGEST.fullmatch(digest):
        raise ValueError("Invalid assurance count or digest")
    size = ordinary + interrupted
    if (size == 0) != (digest == fingerprint([])):
        raise ValueError("Wrong digest for empty or nonempty assignment")
    return size


def _check(item, names, name):
    fields = {"event", "base", "head", "target", "coverage", "mode", "plan", "part", "actual"}
    if not isinstance(item, dict) or set(item) != fields or item["part"] != name:
        raise ValueError("Invalid assurance assignment")
    plan = item["plan"]
    if not isinstance(plan, dict) or set(plan) != set(names) or not DIGEST.fullmatch(item["coverage"]):
        raise ValueError("Missing assurance plan or coverage")
    sizes = [_size(plan[part]) for part in names]
    if _size(item["actual"]) != sizes[names.index(name)] or item["actual"] != plan[name]:
        raise ValueError("Incomplete assurance assignment")
    total = sum(sizes)
    if sizes != [len(range(i, total, len(names))) for i in range(len(names))]:
        raise ValueError("Wrong distribution of assurance sites")
    if total:
        valid = item["mode"] == "coverage+mutation"
    else:
        valid = item["mode"] == "not-applicable" or (item["event"] in CANDIDATES and item["mode"] == "coverage")
    if not valid:
        raise ValueError("Wrong assurance mode for these sites")


def matched(job, event, base, head, target):
    """Require all parts to agree on coverage, the complete plan and each ordered result."""
    try:
        names = parts(event)
        outputs = job["outputs"]
        if not isinstance(outputs, dict) or not set(names).issubset(outputs):
            return False
        # Why: The workflow declares slots for both routes. An unused slot can arrive empty.
        for unused in outputs.keys() - set(names):
            if unused not in (*PARTS, "whole") or outputs[unused] != "":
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
            if not isinstance(outputs[name], str):
                return False
            item = json.loads(outputs[name], object_pairs_hook=unique)
            _check(item, names, name)
            del item["part"], item["actual"]
            if agreement is None:
                agreement = item
            if (item != agreement or (item["event"], item["base"], item["head"], item["target"])
                    != (event, base, head, target)):
                return False
        return True
    except (KeyError, TypeError, ValueError, AttributeError, OverflowError, RecursionError):
        return False


def complete(results, env):
    """Use the effective base of the already checked numerical comparison, including on dispatch."""
    event = env.get("GITHUB_EVENT_NAME")
    supplied = env.get("BASE_SHA")
    try:
        _, base, _, _ = results["numerical"]["outputs"]["clean_base"].split(":")
        job = results["assurance"]
    except (KeyError, TypeError, ValueError, AttributeError):
        return False
    target = supplied if event in CANDIDATES else None
    if event not in CANDIDATES and (event == "push" or supplied) and supplied != base:
        return False
    return matched(job, event, base, env.get("HEAD_SHA"), target)
