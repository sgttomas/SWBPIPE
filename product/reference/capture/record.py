"""One historical production or verification run. No product dependencies."""
from concurrent.futures import ThreadPoolExecutor
import json

from . import groups, population, storage
from .counts import report
from .replay import Runner
from .. import raw, records, provenance
from ..raw.links import paired_inputs, check_links
from ..archive import encode, identity, lines, recorded_cases
from ..comparison import compare_recorded


def produce(original, checkout, logs, output):
    output.mkdir()
    records.check_vocabulary(original)
    storage.verify_log(logs)
    groups.index(checkout)
    attempts = raw.inventory(checkout, logs)
    items, calls = population.collect(attempts)
    population.prepare(items, calls)
    print(f"{len(calls)} original calls, {len(items)} distinct captures", flush=True)
    storage.write(output / "sources.jsonl.gz", [raw.frozen(original)])
    runner = Runner(original)
    runner.controls()

    ordered = sorted(items)
    with ThreadPoolExecutor(5) as workers:
        results = workers.map(lambda key: population.solve(runner, items[key]), ordered)
        cases, changes = [], {}
        for index, (key, (rows, delta)) in enumerate(zip(ordered, results, strict=True), 1):
            cases.extend(rows)
            if delta:
                changes[key] = delta
            if index % 250 == 0:
                print(f"{index} inputs, {len(cases)} bound cases", flush=True)
    storage.store_inputs(output, items, calls)
    provenance.generate(output)
    serializer = checkout / "core/runner/headless/target/release/serialize-requests"
    links = paired_inputs(output, serializer)
    check_links(links, output)
    (output / "refusal-links.json").write_text(json.dumps(links, indent=2, sort_keys=True) + "\n")
    storage.store_cases(output / "cases", cases)
    (output / "entries.json").write_text(json.dumps(changes, indent=2, sort_keys=True) + "\n")
    (output / "differences.json").write_text(json.dumps(report(output), indent=2, sort_keys=True) + "\n")
    print(f"{len(cases)} cases, {sum(len(c['values']) for c in cases)} values")


def verify(data, candidate):
    """Compare logical bytes, independent of the platform's gzip implementation."""
    expected = {p.relative_to(data) for p in data.rglob("*") if p.is_file()}
    fresh = {p.relative_to(candidate) for p in candidate.rglob("*") if p.is_file()}
    if expected != fresh:
        raise ValueError(f"missing or extra data: {expected ^ fresh}")
    for path in sorted(expected):
        if path.parts[0] == "cases":
            continue
        if path.suffix == ".gz":
            for old, new in zip(lines(data / path), lines(candidate / path), strict=True):
                if encode(old) != encode(new):
                    raise ValueError(f"changed {path}: {old.get('id') or identity(old)}")
        elif (data / path).read_bytes() != (candidate / path).read_bytes():
            raise ValueError(f"changed {path}")

    count = 0
    for old, new in zip(recorded_cases(data=data), recorded_cases(data=candidate), strict=True):
        verdict = compare_recorded(old, new)
        if not verdict.passed or encode(old) != encode(new):
            raise ValueError(f"{old['request']} {old['case']} changed: {verdict.failures}")
        count += 1
    if not count:
        raise ValueError("no cases compared")
    print(f"Exact records and CON-01 agree for {count} cases.")
