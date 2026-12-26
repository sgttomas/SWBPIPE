"""Compare the planned workspace commands with the Mac jobs that completed them."""
from hashlib import sha256
import json
from pathlib import Path
import re


SINGLE = "single"
SPLIT = "split"
NONE = "none"


def digest(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def coordinates(env, base, head):
    event = env.get("GITHUB_EVENT_NAME")
    target = env.get("BASE_SHA") if event in ("pull_request", "merge_group") else base
    run, attempt = env.get("GITHUB_RUN_ID"), env.get("GITHUB_RUN_ATTEMPT")
    if (event not in ("pull_request", "merge_group", "push", "schedule", "workflow_dispatch")
            or not all(isinstance(v, str) and re.fullmatch("[0-9a-f]{40}", v) and v != "0" * 40
                       for v in (base, head, target))
            or not all(isinstance(v, str) and re.fullmatch("[1-9][0-9]*", v) for v in (run, attempt))
            or base == head or head != env.get("HEAD_SHA") or (event == "push" and base != env.get("BASE_SHA"))):
        raise ValueError("Invalid workspace comparison or run attempt")
    return f"{event}:{base}:{head}:{target}:{run}:{attempt}"


def summary(commands):
    return f"{len(commands)}:{digest(commands)}"


def expected(env, base, head, rows):
    key = coordinates(env, base, head)
    mode = SPLIT if rows["cases"] else SINGLE
    if env["GITHUB_EVENT_NAME"] in ("schedule", "workflow_dispatch") and not all(rows.values()):
        raise ValueError("The full workspace requires both Mac assignments")
    groups = {role: summary(commands) for role, commands in rows.items()}
    plan = digest(groups)
    return {role: NONE if role == "cases" and mode == SINGLE else f"{role}:{mode}:{key}:{plan}:{value}"
            for role, value in groups.items()}


def publish(destination, outputs):
    if not destination:
        raise ValueError("Hosted workspace requires GITHUB_OUTPUT")
    with Path(destination).open("a", encoding="utf-8") as stream:
        for key, value in outputs.items():
            stream.write(f"{key}={value}\n")


def matched(jobs, env, *, pair=None):
    """Compare the workspace outputs against the established comparison pair."""
    try:
        if pair is None:
            _, base, head, _ = jobs["numerical"]["outputs"]["clean_base"].split(":")
        else:
            base, head = pair
        key = coordinates(env, base, head)
        if jobs["workspace-plan"]["result"] != "success":
            return False
        planned = jobs["workspace-plan"]["outputs"]
        if not isinstance(planned, dict) or set(planned) != {"primary", "cases"}:
            return False
        split = planned["cases"] != NONE
        if not split and env["GITHUB_EVENT_NAME"] in ("schedule", "workflow_dispatch"):
            return False
        mode = SPLIT if split else SINGLE
        plans, groups = set(), {}
        for role, name in (("primary", "workspace"), ("cases", "workspace-cases")):
            job = jobs[name]
            if role == "cases" and not split:
                if job["result"] != "skipped" or job.get("outputs", {}) != {}:
                    return False
                groups[role] = summary([])
                continue
            value = planned[role]
            if job["result"] != "success" or job.get("outputs") != {role: value}:
                return False
            match = re.fullmatch(f"{role}:{mode}:{key}:" + r"([0-9a-f]{64}):(0|[1-9][0-9]*):([0-9a-f]{64})", value)
            if not match:
                return False
            if (split and match[2] == "0") or (match[2] == "0") != (match[3] == digest([])):
                return False
            plans.add(match[1])
            groups[role] = f"{match[2]}:{match[3]}"
        return plans == {digest(groups)} and (not split or groups["primary"] != groups["cases"])
    except (KeyError, TypeError, ValueError, AttributeError):
        return False
