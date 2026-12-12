"""Reproduce K4's independent case files from R1 with no product adapter."""
import json
from pathlib import Path
import subprocess
import sys


def main():
    script = (Path(__file__).resolve().parents[1] /
              "validation/benchmarks/numerical_robustness/cases/gen_vk_cases.py")
    run = subprocess.run([sys.executable, "-I", "-B", script, "--check"], text=True, stdout=subprocess.PIPE)
    found = {line.removeprefix("OK ") for line in run.stdout.splitlines() if line.startswith("OK ")}
    files = {p.name for p in script.parent.iterdir() if p.is_file() and p != script}
    if run.returncode or not files or found != files:
        raise SystemExit(f"independent model regeneration failed for {files ^ found}\n{run.stdout}")
    print(json.dumps({"passed": len(found), "failed": 0, "skipped": 0}))


if __name__ == "__main__":
    main()
