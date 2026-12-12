"""Reproduce the whole capture and compare it with the frozen baseline."""
import argparse
from pathlib import Path
import tempfile

from . import record, suites
from .replay import Runner
from ..archive import DATA


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", type=Path, help="also retain a new candidate outside the repository")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="swb-reference-") as tmp:
        root = Path(tmp)
        candidate = args.candidate or root / "candidate"
        if candidate.resolve().is_relative_to(suites.ROOT) or candidate.exists():
            parser.error("candidate must be a new directory outside the repository")
        clean, probe, logs = root / "original", root / "probe", root / "calls"
        suites.export(clean)
        Runner(clean).build()
        suites.instrumented(probe)
        suites.capture(probe, logs)
        record.produce(clean, probe, logs, candidate)
        record.verify(DATA, candidate)


if __name__ == "__main__":
    main()
