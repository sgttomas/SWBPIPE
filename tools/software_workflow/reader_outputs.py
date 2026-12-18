"""Bind each ordinary reader job to the same selected work and comparison."""
import os
from pathlib import Path
import re


PARTS = ("checks", "native", "reference", "window", "panels")
COMMIT = re.compile("[0-9a-f]{40}")
DIGEST = re.compile("[0-9a-f]{64}")


def publish(part, base, head, digest):
    if (part not in PARTS or not all(isinstance(sha, str) and COMMIT.fullmatch(sha) for sha in (base, head))
            or base == head or not isinstance(digest, str) or not DIGEST.fullmatch(digest)):
        raise ValueError("Invalid reader job, revisions or selection fingerprint")
    with Path(os.environ["GITHUB_OUTPUT"]).open("a", encoding="utf-8") as output:
        output.write(f"{part}={part}:{base}:{head}:{digest}\n")


def matched(job, numerical):
    """Check every matrix member against the validated numerical pair, even on an empty selection."""
    outputs = job.get("outputs") if isinstance(job, dict) else None
    if not isinstance(outputs, dict) or set(outputs) != set(PARTS):
        return False
    _, base, head, _ = numerical["outputs"]["clean_base"].split(":")
    first = outputs["checks"]
    if not isinstance(first, str):
        return False
    digest = first.rsplit(":", 1)[-1]
    return bool(DIGEST.fullmatch(digest)) and all(
        outputs[part] == f"{part}:{base}:{head}:{digest}" for part in PARTS)
