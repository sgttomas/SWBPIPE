"""Additional P-66 replay against the historical generator, outside the product."""
from pathlib import Path
import json
import subprocess
from tempfile import TemporaryDirectory

from ..archive import DATA, encode, identity, inventory
from ..capture.suites import export
from .weight import materialize


def verify(runner):
    def generate(model, request):
        return json.loads(subprocess.check_output([runner], input=encode([model, request])))

    expected = {item["id"] for item in inventory() if item["request"]["model"]["project"]["id"] == "project:RS"}
    cases = 0
    for file in (DATA.parent / "models/generated").rglob("*.jsonl"):
        for line in file.read_bytes().splitlines():
            row = json.loads(line)
            if "self_weight" not in row["input"]:
                continue
            key = row["id"]
            actual = materialize(row["input"], generate)
            if key not in expected or identity(actual) != key:
                raise ValueError(f"changed generation for {key}")
            expected.remove(key)
            cases += len(actual["model"]["load_cases"])
    if expected or not cases:
        raise ValueError(f"missing reference-system models {sorted(expected)}")
    return cases


def main():
    with TemporaryDirectory() as folder:
        root = Path(folder)
        checkout = root / "original"
        export(checkout)
        crate = checkout / "core/product_physics"
        target = root / "target"
        subprocess.run(["cargo", "build", "--release", "--locked", "--lib", "--manifest-path",
                        crate / "Cargo.toml", "--target-dir", target], cwd=checkout, check=True)
        deps = target / "release/deps"
        binary = root / "weight-generator"
        args = ["rustc", "--edition=2021", Path(__file__).with_name("weight.rs"),
                "-L", f"dependency={deps}", "-o", binary]
        for name in ("open_pipe_stress_product_physics", "serde_json"):
            lib, = deps.glob(f"lib{name}-*.rlib")
            args.extend(["--extern", f"{name}={lib}"])
        subprocess.run(args, check=True)
        print(json.dumps({"passed": verify(binary), "failed": 0, "skipped": 0}))


if __name__ == "__main__":
    main()
