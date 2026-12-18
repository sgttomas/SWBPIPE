"""Rebuild the earlier browser and compare its answers without writing to the tracked capture."""
import argparse
import filecmp
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from product.reference.capture.suites import REVISION, ROOT
from product.runner.verification.prepare import compile_runner
from .compare import DATA, HERE, require
from .solves import produce


def run(folder):
    original = folder / "earlier"
    subprocess.run(["git", "clone", "--quiet", "--local", "--no-checkout", ROOT, original], check=True)
    subprocess.run(["git", "--no-replace-objects", "checkout", "--quiet", "--detach", REVISION],
                   cwd=original, check=True)
    subprocess.run(["npm", "run", "build:wasm", "--workspace", "apps/desktop"], cwd=original, check=True)
    output = folder / "answers"
    subprocess.run(["node", HERE / "capture.mjs", original, output], check=True)
    profile = compile_runner(original, folder / "runner", path="core/runner/headless")
    responses = folder / "responses.jsonl.gz"
    produce(original, profile, responses)
    rows = folder / "results"
    subprocess.run(["node", "--max-old-space-size=4096", HERE / "rows.mjs", original, responses, rows], check=True)
    for file in rows.iterdir():
        shutil.move(file, output / file.name)
    require(not subprocess.check_output(["git", "status", "--porcelain"], cwd=original),
            "earlier build changed the source checkout")
    require({p.name for p in output.iterdir()} == {p.name for p in DATA.iterdir()}, "capture members changed")
    for file in sorted(output.iterdir()):
        require(filecmp.cmp(file, DATA / file.name, shallow=False), f"changed capture {file.name}")
        print("Identical", file.name)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--scratch", type=Path, help="keep the fresh comparison in this new external directory")
    args = p.parse_args()
    os.environ["CARGO_NET_OFFLINE"] = "true"
    if args.scratch:
        folder = args.scratch.resolve()
        require(not folder.is_relative_to(ROOT), "choose a directory outside the repository")
        folder.mkdir()
        run(folder)
    else:
        with tempfile.TemporaryDirectory() as work:
            run(Path(work).resolve())


if __name__ == "__main__":
    main()
