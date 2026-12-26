"""Bind each ordinary reader job and its planner to the same selected work and comparison."""
import json
import os
from pathlib import Path
import re


PARTS = ("checks", "native", "reference", "window", "panels")
DECLARATION_PARTS = ("native", "reference", "window", "panels")
COMMIT = re.compile("[0-9a-f]{40}")
DIGEST = re.compile("[0-9a-f]{64}")
NUMBER = re.compile("[1-9][0-9]*")


def _parts_csv(active):
    active = tuple(active)
    ordered = tuple(part for part in DECLARATION_PARTS if part in active)
    if active != ordered:
        raise ValueError("Invalid declaration parts selection")
    return ",".join(active) if active else "none"


def publish(part, base, head, digest, *, numerical, target=None, active=None):
    target = base if target is None else target
    parts_csv = _parts_csv(DECLARATION_PARTS if active is None else active)
    if (type(numerical) is not bool or part not in PARTS
            or not all(isinstance(sha, str) and COMMIT.fullmatch(sha) for sha in (base, head, target))
            or base == head or not isinstance(digest, str) or not DIGEST.fullmatch(digest)):
        raise ValueError("Invalid reader job, revisions or selection fingerprint")
    destination = os.environ.get("GITHUB_OUTPUT")
    if not destination:
        raise ValueError("A hosted reader part requires GITHUB_OUTPUT")
    with Path(destination).open("a", encoding="utf-8") as output:
        selection = "selected" if numerical else "not-selected"
        output.write(f"{part}={part}:{base}:{head}:{target}:{selection}:{parts_csv}:{digest}\n")


def plan_outputs(env, base, head, digest, *, numerical, active, target=None):
    """Build the hosted reader-plan outputs bound to the exact event, revisions, attempt and selection."""
    event = env.get("GITHUB_EVENT_NAME")
    run, attempt = env.get("GITHUB_RUN_ID"), env.get("GITHUB_RUN_ATTEMPT")
    target = base if target is None else target
    active = tuple(active)
    ordered = tuple(part for part in DECLARATION_PARTS if part in active)
    if (event not in ("pull_request", "merge_group", "push", "workflow_dispatch")
            or type(numerical) is not bool
            or active != ordered
            or not all(isinstance(sha, str) and COMMIT.fullmatch(sha) and sha != "0" * 40
                       for sha in (base, head, target))
            or not all(isinstance(v, str) and NUMBER.fullmatch(v) for v in (run, attempt))
            or base == head or head != env.get("HEAD_SHA")
            or not isinstance(digest, str) or not DIGEST.fullmatch(digest)):
        raise ValueError("Invalid reader plan coordinates or selection")
    supplied = env.get("BASE_SHA")
    if event in ("pull_request", "merge_group") and target != supplied:
        raise ValueError("Candidate reader plan target differs from BASE_SHA")
    if event == "push" and (base != supplied or target != base):
        raise ValueError("Push reader plan base differs from BASE_SHA")
    if event == "workflow_dispatch":
        if target != base or (supplied and base != supplied):
            raise ValueError("Dispatch reader plan base mismatch")
        if not numerical or active != DECLARATION_PARTS:
            raise ValueError("The full reader selection requires numerical and all declaration parts")
    selection = "selected" if numerical else "not-selected"
    parts_csv = ",".join(active) if active else "none"
    return {
        "plan": f"plan:{event}:{base}:{head}:{target}:{run}:{attempt}:{selection}:{parts_csv}:{digest}",
        "declarations": json.dumps(list(active), separators=(",", ":")),
        "numerical": selection,
        **{part: ("selected" if part in active else "none") for part in DECLARATION_PARTS},
    }


def publish_plan(destination, outputs):
    if not destination:
        raise ValueError("Hosted reader plan requires GITHUB_OUTPUT")
    with Path(destination).open("a", encoding="utf-8") as stream:
        for key, value in outputs.items():
            stream.write(f"{key}={value}\n")


def parse_plan(job, env):
    """Validate and parse the Ubuntu reader-plan job outputs against the run environment."""
    try:
        if not isinstance(job, dict) or job.get("result") != "success":
            return None
        outputs = job.get("outputs")
        if not isinstance(outputs, dict) or set(outputs) != {"plan", "declarations", "numerical", *DECLARATION_PARTS}:
            return None
        record = outputs["plan"]
        if not isinstance(record, str):
            return None
        fields = record.split(":")
        if len(fields) != 10 or fields[0] != "plan":
            return None
        _, event, base, head, target, run, attempt, selection, parts_csv, digest = fields
        if (event != env.get("GITHUB_EVENT_NAME") or run != env.get("GITHUB_RUN_ID")
                or attempt != env.get("GITHUB_RUN_ATTEMPT") or selection not in ("selected", "not-selected")):
            return None
        active = () if parts_csv == "none" else tuple(parts_csv.split(","))
        if parts_csv != "none" and not all(part in DECLARATION_PARTS for part in active):
            return None
        expected = plan_outputs(env, base, head, digest, numerical=selection == "selected",
                                active=active, target=target)
        if outputs != expected:
            return None
        return {"base": base, "head": head, "target": target, "selection": selection,
                "numerical": selection == "selected", "active": active, "digest": digest}
    except (KeyError, TypeError, ValueError, AttributeError):
        return None


def matched_planned(plan_job, regressions, declarations, numerical_job, env):
    """Verify readers, selected declaration shards and numerical jobs against the Ubuntu plan."""
    if __package__:
        from . import numerical_outputs
    else:
        import numerical_outputs

    planned = parse_plan(plan_job, env)
    if planned is None:
        return None
    base, head, target = planned["base"], planned["head"], planned["target"]
    selection, active, digest = planned["selection"], planned["active"], planned["digest"]
    parts_csv = _parts_csv(active)
    if not isinstance(regressions, dict) or regressions.get("result") != "success":
        return None
    if regressions.get("outputs") != {"checks": f"checks:{base}:{head}:{target}:{selection}:{parts_csv}:{digest}"}:
        return None
    if not isinstance(declarations, dict):
        return None
    if not active:
        if declarations.get("result") != "skipped" or declarations.get("outputs", {}) != {}:
            return None
    else:
        decl_outputs = declarations.get("outputs")
        if (declarations.get("result") != "success" or not isinstance(decl_outputs, dict)
                or not set(decl_outputs) <= set(DECLARATION_PARTS)):
            return None
        for part in DECLARATION_PARTS:
            expected_value = f"{part}:{base}:{head}:{target}:{selection}:{parts_csv}:{digest}" if part in active else ""
            if decl_outputs.get(part, "") != expected_value:
                return None
    if not isinstance(numerical_job, dict):
        return None
    if planned["numerical"]:
        if numerical_job.get("result") != "success":
            return None
        if not numerical_outputs.consistent(numerical_job, env, nightly=False):
            return None
        _, num_base, num_head, num_value = numerical_job["outputs"]["clean_base"].split(":")
        if (num_base, num_head) != (base, head) or num_value == numerical_outputs.UNSELECTED:
            return None
    else:
        if numerical_job.get("result") != "skipped" or numerical_job.get("outputs", {}) != {}:
            return None
    return base, head


def matched(regressions, declarations, numerical, *, target=None):
    """Check both sources against the validated numerical pair, even on an empty selection."""
    checks = regressions.get("outputs") if isinstance(regressions, dict) else None
    if not isinstance(checks, dict) or set(checks) != {"checks"}:
        return False
    readers = declarations.get("outputs") if isinstance(declarations, dict) else None
    if not isinstance(readers, dict) or set(readers) != set(PARTS) - {"checks"}:
        return False
    outputs = {**checks, **readers}
    _, base, head, value = numerical["outputs"]["clean_base"].split(":")
    target = base if target is None else target
    selection = "not-selected" if value == "not-selected" else "selected"
    first = outputs["checks"]
    if not isinstance(first, str):
        return False
    fields = first.split(":")
    if len(fields) != 7:
        return False
    parts_csv, digest = fields[5], fields[6]
    active = () if parts_csv == "none" else tuple(parts_csv.split(","))
    try:
        if _parts_csv(active) != parts_csv:
            return False
    except ValueError:
        return False
    return bool(DIGEST.fullmatch(digest)) and all(
        outputs[part] == f"{part}:{base}:{head}:{target}:{selection}:{parts_csv}:{digest}" for part in PARTS)
