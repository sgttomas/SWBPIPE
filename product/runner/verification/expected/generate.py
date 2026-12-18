"""Run the maintained generator in temporary storage and check the entire output."""

import hashlib
import json
import subprocess
import sys
from pathlib import Path
from shutil import copyfile, copytree

from product.reference.direct.inventory import REFERENCE as REF

RELPATH = Path("validation/benchmarks/numerical_robustness/cases")
PINNED = Path("validation/references/t3_r1")


def generate(dest):
    root = dest / "regen"
    for p in [
        RELPATH / "gen_vk_cases.py",
        PINNED / "REFERENCES/references.py",
        PINNED / "REFERENCES/references.json",
        PINNED / "floor_kinds.json",
    ]:
        (root / p).parent.mkdir(exist_ok=True, parents=True)
        copyfile(REF / p, root / p)
    large = dest / "large"
    subprocess.run(
        [sys.executable, "-I", "-B", root / RELPATH / "gen_vk_cases.py", "--large", large],
        cwd=root,
        check=True,
        timeout=900,
        stdout=subprocess.PIPE,
    )
    return verify(dest)


def private_models(dest, prepared):
    """Read the generated inputs into this observer's own working directory."""
    if prepared is None:
        return generate(dest)
    copytree(prepared.parent / "regen" / RELPATH, dest / "regen" / RELPATH)
    copytree(prepared, dest / "large")
    return verify(dest)


def verify(dest):
    root = dest / "regen"
    large = dest / "large"
    all_files = {p.name: p.read_bytes() for p in (REF / RELPATH).iterdir() if p.is_file()}
    if all_files != {p.name: p.read_bytes() for p in (root / RELPATH).iterdir() if p.is_file()}:
        raise ValueError("unexpected or changed generated data")
    pairs = {
        name: (model, source)
        for model, source, name in (
            line.split() for line in all_files["large_models.sha256"].decode().splitlines()
        )
    }
    if len(pairs) != 12 or {p.name for p in large.iterdir()} != {name + ".json" for name in pairs}:
        raise ValueError("wrong generated population")
    for row in map(json.loads, all_files["rf_large.jsonl"].splitlines()):
        if row["model"] is not None:
            continue
        name = row["id"]
        digest = hashlib.sha256((large / (name + ".json")).read_bytes()).hexdigest()
        if pairs.pop(name) != (digest, row["k4src_sha256"]) or digest != row["model_sha256"]:
            raise ValueError("wrong generated model " + name)
    if pairs:
        raise ValueError("unmatched generated models")

    return large
