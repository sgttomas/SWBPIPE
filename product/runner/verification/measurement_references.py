"""Run the independent readers on one side of the pre-removal comparison."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from product.reference.archive import identity
from product.reference.comparison import compare_expected
from . import engineering, measurement, measurement_inventory, programs
from .expected import annular
from .expected.__main__ import FAMILIES, dispatch, run
from .measurement_readers import disabled
from .expected.current import CurrentReport, largest
from .expected.population import freeze, require
from .expected.runtime import Build
from .expected.support import contact


def ordinary(data, pkg, key, case, env, formed):
    if pkg != "stress":
        return engineering.publication(data, pkg, key, case, env, formed)
    rows = engineering.Published(env, case)
    rows.bend_ends(data[pkg])
    evidence, = env["contract_evidence"]["exact_cases"]
    for label in ("pipe_stress_extrema", "intensified_measures"):
        require(not any("station_fraction" in row for row in evidence[label]), "surviving certified peak")
    return rows.group, 32


def additional(build):
    records = []
    read = ordinary if "c" in os.environ["SWBPIPE_OFF"] else engineering.publication
    data = engineering.references(build.root)
    requests = [*engineering.models.requests(data), *engineering.models.support_requests(data)]
    require(identity([requests, list(engineering.models.hanger_requests(data, None))]) == engineering.REQUESTS
            and identity(engineering.direct.inputs(data, requests, None)) == engineering.DIRECT,
            "changed engineering input population")
    stops = {}
    with TemporaryDirectory() as folder:
        binary = engineering.direct.link(build, Path(folder) / "direct")
        for mode in engineering.MODES:
            results, stopped = engineering.observe(build, binary, data, requests, mode, True, read=read)
            stops[mode] = {"/".join(k): v for k, v in stopped.items()}
            for (pkg, key, entry), (case, group, count) in results.items():
                address = dict(reference="engineering/" + pkg, request=key, case=case,
                               combination=pkg == "combinations" and entry == "direct")
                target = dict(**address, values=list(group.expected.values()), states=group.expected_states)
                actual = dict(**address, values=list(group.actual.values()), states=group.states, solved=True)
                decision = compare_expected(target, actual)
                require(len(decision.measurements) == count, f"missing engineering result {address}: {decision.issues}")
                lost = []
                if pkg == "stress" and entry in ("value", "typed") and read == ordinary:
                    lost = [section + "/" + label + suffix for section in ("nominal", "reduced")
                            for label in ("pipe_stress_extrema", "intensified_measures") for suffix in ("", "/place")]
                records.append(dict(**address, entry=entry, mode=mode, states=group.states,
                                    missing=lost, measurements=count, largest=largest(decision.measurements),
                                    above_tenth=[dict(**largest([m]), **group.evidence(m.result))
                                                 for m in decision.measurements if m.error * 10 > m.allowance]))
    return dict(records=records, stops=stops)


def original_routes(build, inputs):
    """Record the replay observations otherwise only asserted inside the product comparison."""
    report = CurrentReport()
    for name in (contact.LIFT, contact.GAP):
        fixture = contact.read(name)
        for case in fixture["cases"]:
            body = contact.request(name, fixture, case, False)
            for mode in annular.MODES:
                rows = contact.answers(body, mode, False, builds=(build,))
                target, (actual,) = contact.measurements(name, case, body, rows)
                report.compare("replay contact " + mode, target, actual)
    frames = annular._check(inputs["obligations"]["annular"], (build,), False)
    return dict(report.result(), frames=frames)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", type=Path, help="release directory of the measurement build")
    parser.add_argument("output", type=Path)
    parser.add_argument("--off", choices=("", *measurement.TRIALS), required=True)
    parser.add_argument("--prepared", type=Path, help="optional verified RF generator output")
    args = parser.parse_args()
    os.environ["SWBPIPE_OFF"] = args.off
    programs.product(Path.cwd(), args.profile)
    inputs = freeze()
    build = Build(Path.cwd(), args.profile, False)
    with ThreadPoolExecutor(max_workers=2) as pool:
        result = run(inputs, (build,), FAMILIES, prepared=args.prepared, reader_pool=pool,
                     reader=disabled if "c" in args.off else dispatch)
    from .measurement_controls import wind
    result["wind_trace"] = wind(build.bin, args.off)
    result["off"] = args.off
    result["build"] = measurement.build_identity(args.profile)
    for name, reader, args_ in (
        ("engineering", additional, (build,)),
        ("original", original_routes, (Build(build.root, build.bin.parent / "historical/release", False), inputs)),
    ):
        try:
            result[name] = reader(*args_)
        except (ValueError, LookupError, TypeError, ArithmeticError, OSError, subprocess.SubprocessError) as exc:
            result["coverage_gaps"].append(dict(source=name, reason=str(exc)[:450]))
    result = json.loads(json.dumps(result, default=str, allow_nan=False))
    result["evidence"] = measurement_inventory.inventory(result)
    with args.output.open("x") as output:
        json.dump(result, output, allow_nan=False)
    require(not result["coverage_gaps"], str(result["coverage_gaps"][:3]))


if __name__ == "__main__":
    main()
