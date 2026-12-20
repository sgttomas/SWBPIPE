"""Bind each ordinary reader job to the same selected work and comparison."""
import os
from pathlib import Path
import re


PARTS = ("checks", "native", "reference", "window", "panels")
COMMIT = re.compile("[0-9a-f]{40}")
DIGEST = re.compile("[0-9a-f]{64}")


def publish(part, base, head, digest, *, numerical, target=None):
    target = base if target is None else target
    if (type(numerical) is not bool or part not in PARTS
            or not all(isinstance(sha, str) and COMMIT.fullmatch(sha) for sha in (base, head, target))
            or base == head or not isinstance(digest, str) or not DIGEST.fullmatch(digest)):
        raise ValueError("Invalid reader job, revisions or selection fingerprint")
    destination = os.environ.get("GITHUB_OUTPUT")
    if not destination:
        raise ValueError("A hosted reader part requires GITHUB_OUTPUT")
    with Path(destination).open("a", encoding="utf-8") as output:
        selection = "selected" if numerical else "not-selected"
        output.write(f"{part}={part}:{base}:{head}:{target}:{selection}:{digest}\n")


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
    digest = first.rsplit(":", 1)[-1]
    return bool(DIGEST.fullmatch(digest)) and all(
        outputs[part] == f"{part}:{base}:{head}:{target}:{selection}:{digest}" for part in PARTS)
