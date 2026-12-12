"""Run the historical sparse entries without any capture hooks."""
import ast
import json
from pathlib import Path
import subprocess


HERE = Path(__file__).parent
SOLVED = "MECHANICS_SOLVED"


def rows(envelope):
    return {
        (r["id"], r["kind"], r["unit"], r["entity_ref"]): r["value"]
        for r in envelope["results"]
        if r.get("basis_ref", {}).get("ref_type") != "combination"
    }


def differences(value, typed):
    """Compare the published rows, outside the selected CON-01 subset too."""
    result = {}
    states = [e["status"]["mechanics"] for e in (value, typed)]
    if states[0] != states[1]:
        result["outcome"] = states
    left, right = rows(value), rows(typed)
    if left.keys() != right.keys():
        result["rows"] = [sorted(left.keys() - right.keys()), sorted(right.keys() - left.keys())]
    changed = [k for k in sorted(left.keys() & right.keys()) if left[k] != right[k]]
    if changed:
        result["values"] = changed
    return result


class Runner:
    def __init__(self, checkout):
        self.root = checkout
        self.bin = checkout / "core/runner/headless/target/release"
        # Use the historical Python caller's metadata contract; the model and
        # all request-level materials go into solve.preview_model unchanged.
        source = ast.parse((checkout / "tests/test_rt_a3_nonlinear_reader.py").read_text())
        fn = next(n for n in source.body if getattr(n, "name", None) == "runner_request")
        self.metadata = ast.literal_eval(fn.body[0].value)
        self.metadata["request_id"] = "reference-replay"
        self.metadata["provenance"].update(source_name="Invented solver reference",
                                           source_location="maintained tests")

    def build(self):
        subprocess.run(["cargo", "build", "--locked", "--release", "--manifest-path",
                        "core/runner/headless/Cargo.toml", "--bin", "openpipestress-runner"],
                       cwd=self.root, check=True)
        deps = self.bin / "deps"
        args = ["rustc", "--edition=2021", "-O", HERE / "typed.rs",
                "-L", f"dependency={deps}", "-o", self.bin / "typed"]
        for crate in ("open_pipe_stress_product_physics", "serde_json", "serde"):
            lib, = deps.glob(f"lib{crate}-*.rlib")
            args.extend(["--extern", f"{crate}={lib}"])
        subprocess.run(args, check=True)

    def value(self, request, dense=False):
        command = [self.bin / "openpipestress-runner", "solve",
                   "--explicit-local-private-intent", "--input", "-"]
        if dense:
            command.extend(["--solver-mode", "dense_scrutiny"])
        body = {"request": self.metadata, "solve": {"preview_model": request}}
        result = subprocess.run(command, input=json.dumps(body).encode(), stdout=subprocess.PIPE)
        if result.returncode not in (0, 1, 2):
            result.check_returncode()
        # Do not materialize the very large per-field export audit. Read the
        # complete payload, retaining only the original solve or refusal.
        data = result.stdout.partition(b'\n  "decisions":')[0].rstrip()
        payload = json.loads(data.removesuffix(b",") + b"}")["payload"]
        if not payload:
            raise ValueError("Missing runner payload")
        env = payload.get("mechanics_envelope")
        if env is None:
            return {"status": {"mechanics": "refused"}, "results": [],
                    "diagnostics": payload["diagnostics"]}
        return env

    def typed(self, request, mode="sparse_interactive", extra=()):
        return json.loads(subprocess.check_output([self.bin / "typed", mode, *extra], input=json.dumps(request).encode()))

    def controls(self):
        folder = self.root / "fixtures/product_preview/pressure_source/load_reference_source"
        for name, fields in (("n05", {"values", "rows"}), ("n06", {"outcome"})):
            request = json.loads((folder / f"{name}.request.json").read_bytes())
            delta = differences(self.value(request), self.typed(request))
            if not fields <= delta.keys():
                raise ValueError(f"{name} failed to distinguish {fields}: {delta.keys()}")
