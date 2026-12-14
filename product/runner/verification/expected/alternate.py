"""Replay requests that only a typed or dense entry can solve."""

import json
import subprocess
from hashlib import sha256

from product.reference.archive import encode, inventory
from product.reference.capture.replay import Runner

from . import live
from .population import require


def replay(item, tool, mode, metadata):
    request = item["request"]
    if item["reason"] == "runner refusal":
        return tool.invoke("typed", mode, data=encode(request))
    args = [tool.bin / "openpipestress-runner", "solve", "--input", "-", "--solver-mode", mode]
    if tool.earlier:
        args.append("--explicit-local-private-intent")
    raw = subprocess.check_output(
        args,
        cwd=tool.root,
        timeout=300,
        input=encode(dict(request=metadata, solve={"preview_model": request})),
    )
    result = json.loads(raw)
    return encode((result["payload"] if tool.earlier else result)["mechanics_envelope"])


def check():
    from .combination import supplement as combination
    from .fittings import supplement as fittings
    from .systems import supplement as systems

    metadata = Runner(live.roots[0]).metadata
    manifest = []
    answers = {}
    for item in inventory():
        if item.get("reason") not in ("runner refusal", "dense only"):
            continue
        dense = item["reason"] == "dense only"
        mode = "dense_scrutiny" if dense else "sparse_interactive"
        raw = [replay(item, tool, mode, metadata) for tool in live.builds]
        require(raw[0] == raw[1], item["id"] + " alternate entry changed")
        env = json.loads(raw[0])
        status = env["status"]["mechanics"]
        require(status == item["dense" if dense else "typed"], item["id"] + " alternate outcome changed")
        row = dict(
            request=item["id"],
            packages="|".join(item["packages"]),
            supplement_mode=mode,
            supplement_outcome=status,
            rows=len(env["results"]),
            paired_sha256=sha256(raw[0]).hexdigest(),
        )
        if status != "MECHANICS_SOLVED":
            row["blocking"] = [d["code"] for d in env["diagnostics"] if d["severity"] == "blocking"]
            require(row["blocking"] and not env["results"], "missing typed refusal")
        else:
            answers[item["id"]] = [json.loads(value) for value in raw]
        manifest.append(row)
    require(len(manifest) == 36 and len(answers) == 31, "different alternate-entry population")
    systems.check(answers)
    fittings.check(manifest, answers)
    return dict(entries=manifest, arithmetic=combination.run(manifest))
