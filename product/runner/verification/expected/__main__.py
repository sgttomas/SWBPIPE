"""Run independent comparisons against one fixed pre-move population."""

import argparse
import json
import subprocess
import sys
from contextlib import redirect_stdout
from pathlib import Path
from tempfile import TemporaryDirectory

from product.reference.archive import identity

from . import live
from .current import CurrentReport, PackageControls
from .population import FIRST, freeze, require
from .report import Report
from .runtime import Build, builds

FAMILIES = (
    "suites",
    "curved",
    "robustness",
    "integrity",
    "physics",
    "components",
    "loads",
    "hanger",
    "fittings",
    "support",
    "contact",
    "annular",
    "systems",
    "combination",
    "operands",
    "supplemental",
    "alternate",
)


def dispatch(name, report, tools, inputs, work, prepared):
    if name == "robustness":
        from .robustness import check

        return check(report, tools, inputs["direct"], work, prepared)
    if name == "suites":
        from .suites import check

        return check(report, tools, work)
    if name == "curved":
        from .curved import check

        return check(report, tools, work)
    if name == "integrity":
        from .integrity import check_all

        return check_all()
    if name == "physics":
        from .physics import check_all

        return check_all()
    if name == "components":
        from .components import check_all

        return check_all()
    if name == "loads":
        from .loads import check_all

        return check_all()
    if name == "hanger":
        from .hanger import check

        return check(list(live.all_pairs({"hanger_sizing"})), adverse=True)
    if name == "fittings":
        from .fittings.check import check_all

        return check_all()
    if name == "support":
        from .support.check import execute

        return execute()
    if name == "annular":
        from .annular import check

        return check(inputs["obligations"]["annular"])
    if name == "contact":
        from .support.contact import check

        return check()
    if name == "systems":
        from .systems.check import check

        return check()
    if name == "combination":
        from .combination.check import check
        from .combination.observe import probe

        result = check(probe(work), pairs=live.pairs)
        require(not result.failures, "combination comparison failures")
        return dict(counts=result.stats, uses=result.exercised, shared_actions=result.additional)
    if name == "operands":
        from .combination.operands import check

        return check()
    if name == "supplemental":
        from .supplemental import check

        return check()
    if name == "alternate":
        from .alternate import check

        return check()
    raise ValueError(name)


def run(inputs, tools, selected, *, prepared=None, reader_pool=None, observer=None):
    from ..route_bindings import Routes, isolated

    tools = tuple(Routes(tool) if isinstance(tool, Build) and not tool.earlier and isolated(tool.root) else tool
                  for tool in tools)
    report = CurrentReport() if len(tools) == 1 else Report()
    if len(tools) == 1 and isinstance(tools[0], Routes):
        from ..route_bindings import deferred

        restored_packages = {p for row in inputs["requests"] if row["id"] in deferred() for p in row["packages"]}
        report = PackageControls(restored_packages)
    if observer is not None:
        require(len(tools) == 1, "observers are per build")
        report = observer
    details = {}
    with TemporaryDirectory(prefix="expected-") as tmp, redirect_stdout(sys.stderr):
        work = Path(tmp)
        live.start(tools, report, work, probes=reader_pool)
        for name in selected:
            for tool in tools:
                if isinstance(tool, Routes):
                    tool.family = name
            print("checking", name, flush=True)
            try:
                details[name] = dispatch(name, report, tools, inputs, work, prepared)
            except (
                ValueError,
                TypeError,
                RuntimeError,
                OSError,
                AssertionError,
                LookupError,
                ImportError,
                ArithmeticError,
                subprocess.SubprocessError,
            ) as exc:
                report.gap(name, str(exc)[:450], error=type(exc).__name__)
                print("unavailable", name, type(exc).__name__, str(exc)[:200], flush=True)
    if set(selected) != set(FAMILIES):
        report.gap("selection", "partial run", omitted=sorted(set(FAMILIES) - set(selected)))
    else:
        for row in inputs["requests"]:
            if row.get("group") and row["id"] not in live.observed:
                report.gap(
                    "requests",
                    "no solver response" if len(tools) == 1 else "no paired solver response",
                    request=row["id"],
                    packages=row["packages"],
                )
    return dict(
        **report.result(),
        observed_requests=len(live.observed),
        response_digest=identity(sorted(live.observed.items())),
        details=details,
        obligations=inputs["obligations"],
        criteria=inputs["criteria"],
        first_applicable=FIRST,
        population=dict(
            direct=len(inputs["direct"]),
            requests=len(inputs["requests"]),
            affiliations=inputs["affiliations"],
            locations=inputs["locations"],
        ),
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--inventory", action="store_true", help="list the frozen population without executing solver code"
    )
    for flag in ["earlier", "moved", "earlier-bin", "moved-bin"]:
        parser.add_argument("--" + flag, type=Path)
    parser.add_argument("--only", choices=FAMILIES, nargs="+", help="diagnostic subset, always incomplete")
    parser.add_argument("--current", type=Path, help="current checkout, no historical build")
    parser.add_argument("--current-bin", type=Path, help="release directory of this checkout")
    args = parser.parse_args()
    if not __debug__:
        parser.error("Python assertions must be enabled")
    paths = [args.earlier, args.moved, args.earlier_bin, args.moved_bin]
    single = args.current is not None or args.current_bin is not None
    if single and (any(paths) or not args.current or not args.current_bin):
        parser.error("use --current and --current-bin together, without paired arguments")
    if args.inventory and (single or any(paths) or args.only):
        parser.error("inventory takes no build arguments")
    if not args.inventory and not single and not all(paths):
        parser.error("both roots and both release directories are required")
    try:
        if single:
            root = args.current.resolve(strict=True)
            require(root == Path.cwd().resolve(), "run from the current repository root")
            tool = Build(root, args.current_bin.resolve(strict=True), False)
            for name in ("value", "typed", "weight", "openpipestress-runner"):
                require((tool.bin / name).is_file(), f"missing probe {name}")
        inputs = freeze()
        if args.inventory:
            print(json.dumps(inputs, allow_nan=False))
            return 0
        result = run(inputs, (tool,) if single else builds(*paths), args.only or FAMILIES)
        print(json.dumps(result, default=str, allow_nan=False))
        if result["coverage_gaps"]:
            return 2
        return int(not result["passed"])
    except (ValueError, TypeError, OSError, AssertionError, LookupError, subprocess.SubprocessError) as exc:
        print(json.dumps(dict(passed=False, unavailable=type(exc).__name__, reason=str(exc)[:450])))
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
