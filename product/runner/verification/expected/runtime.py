"""Bind verification probes to the two independent release builds."""

import json
import os
import subprocess
from dataclasses import dataclass
from pathlib import Path

from product.reference.archive import encode
from product.reference.carriage.manifests import BASE

# Why: Importing it also makes each process that reads a build check the programs it starts.
from .. import programs  # noqa: F401
from .population import require

HERE = Path(__file__).resolve().parent


@dataclass(frozen=True)
class Build:
    root: Path
    bin: Path
    earlier: bool

    def probe(self, source, crates, target, manifest=None, *, test=False):
        deps = self.bin / "deps"
        cmd = ["rustc", "--edition=2021", "-O", source, "-o", target, "-L", f"dependency={deps}"]
        if test:
            cmd.append("--test")
        if not self.earlier:
            cmd.extend(["--cfg", "moved"])
        for name in crates:
            links = list(deps.glob(f"lib{name}-*.rlib"))
            require(len(links) == 1, f"{name}: expected one release library in {deps}")
            cmd += ["--extern", f"{name}={links[0]}"]
        env = os.environ.copy()
        if manifest:
            env["CARGO_MANIFEST_DIR"] = str(manifest)
        compile_result = subprocess.run(cmd, env=env, cwd=target.parent, stderr=subprocess.PIPE, timeout=240)
        if compile_result.returncode:
            raise ValueError(
                f"{source.name} observer failed to build: {compile_result.stderr.decode(errors='replace')[-320:]}"
            )
        return target

    def invoke(self, command, *args, data=None, timeout=600):
        return subprocess.check_output([self.bin / command, *args], input=data, cwd=self.root, timeout=timeout)

    def runner_solve(self, request, mode, metadata):
        args = [self.bin / "openpipestress-runner", "solve", "--input", "-", "--solver-mode", mode]
        if self.earlier:
            args.append("--explicit-local-private-intent")
        raw = subprocess.check_output(
            args,
            cwd=self.root,
            timeout=300,
            input=encode(dict(request=metadata, solve={"preview_model": request})),
        )
        result = json.loads(raw)
        return (result["payload"] if self.earlier else result)["mechanics_envelope"]

    def suite(self, suite, metadata):
        command = "run-regression" if suite == "nonlinear" else "run-benchmark"
        op = command.replace("-", "_")
        request = dict(metadata, operation=op, operation_ref={"ref_type": "api_operation", "ref_id": op})
        body = {"request": request, command[4:]: {"suite": suite}}
        args = [self.bin / "openpipestress-runner", command, "--input", "-"]
        if self.earlier:
            args.append("--explicit-local-private-intent")
        result = subprocess.run(args, input=encode(body), cwd=self.root, stdout=subprocess.PIPE, timeout=300)
        data = json.loads(result.stdout)
        payload = data["payload"] if self.earlier else data
        return result.returncode, payload["suite_run"]


def builds(earlier, moved, earlier_bin, moved_bin):
    old, new, left, right = [Path(p).resolve(strict=True) for p in (earlier, moved, earlier_bin, moved_bin)]
    require(old != new and left != right, "separate builds and checkouts required")
    require(
        not any(os.path.lexists(new / path) for path in ("core", "validation/benchmarks")),
        "moved trial still contains historical sources",
    )

    def git(*args):
        return subprocess.check_output(["git", "--no-replace-objects", *args], cwd=old, text=True).strip()

    require(
        git("rev-parse", "HEAD") == BASE and not git("status", "--porcelain"),
        "unclean or wrong historical clone",
    )
    for tool in ("value", "weight", "typed", "openpipestress-runner"):
        require(not (left / tool).samefile(right / tool), f"shared binary {tool}")
    return Build(old, left, True), Build(new, right, False)
