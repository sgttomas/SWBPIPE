"""Run with python3 -m product.reference.generators at the project root."""

from concurrent.futures import ThreadPoolExecutor, as_completed
import json
import sys

from .check import ROOT, check_fixture, check_package, packages


def main():
    names = packages(ROOT)
    # Start the long exact-rational and quadrature checks first.
    names.sort(key=lambda name: name not in ("t3_r1", "t4_i9", "annular_bend_elasticity"))
    failures = 0
    with ThreadPoolExecutor(max_workers=4) as pool:
        jobs = {pool.submit(check_package, name): name for name in names}
        for job in as_completed(jobs):
            try:
                job.result()
            except ValueError as error:
                print(error, file=sys.stderr, flush=True)
                failures += 1
            else:
                print(f"{jobs[job]} reproduced", flush=True)
    print(f"{len(names) - failures}/{len(names)} carried packages reproduced")
    try:
        check_fixture()
    except (ValueError, OSError) as error:
        print(f"P-66 reference system: {error}", file=sys.stderr)
        failures += 1
    else:
        print("P-66 reference system source reproduced")
    print(json.dumps({"passed": len(names) + 1 - failures, "failed": failures, "skipped": 0}))
    return int(bool(failures))


if __name__ == "__main__":
    sys.exit(main())
