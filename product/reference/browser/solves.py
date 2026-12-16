"""Feed the earlier preview entries every applicable archived call and each embedded evidence model."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import gzip
import json
from pathlib import Path
import subprocess

from product.reference.archive import attempts, encode, identity
from product.reference.capture.suites import REVISION
from product.reference.raw.sources import MODES
from product.reference.translator import typed_only
from product.runner.verification.expected.population import requests
from product.runner.verification.prepare import compile_runner

ROOTS = ("validation/references", "validation/benchmarks", "validation/hand_calcs",
         "validation/witness", "fixtures/reference_system", "examples/models/invented")


def issued():
    """Determine the calls before observing any new result."""
    population = {row["id"]: row for row in requests() if row["packages"]}
    visits = set()
    rejected = {}
    for call in attempts():
        if not call["packages"]:
            continue
        mode = call["mode"]
        entry = call["entry"]
        if call["request"] is None:
            source = call["input"]
            rejected[identity(source), entry, mode] = source
        else:
            key = identity(call["request"])
            if key not in population:
                raise ValueError(f"unlisted request {key}")
            visits.add((key, entry, mode))
    for key, item in population.items():
        if item.get("group") or item.get("reason") != "typed only":
            visits.add((key, "value", "SparseInteractive"))
        if item.get("reason") == "runner refusal":
            visits.add((key, "typed", "SparseInteractive"))
        if item.get("reason") == "dense only":
            visits.add((key, "value", "DenseScrutiny"))
    for key, entry, mode in sorted(visits):
        row = population[key]
        yield ("archive", key), entry, mode, row["request"], row.get("reason") == "typed only"
    for (key, entry, mode), source in sorted(rejected.items()):
        yield ("refusal", key), entry, mode, source, False


def embedded(obj, pointer="", parent=None):
    if isinstance(obj, dict):
        if obj.get("document_kind") == "openpipestress.product_preview.model":
            materials = parent.get("materials", []) if isinstance(parent, dict) and parent.get("model") is obj else []
            yield pointer, {"model": obj, "materials": materials}
        for key, value in obj.items():
            token = key.replace("~", "~0").replace("/", "~1")
            yield from embedded(value, pointer + "/" + token, obj)
    if isinstance(obj, list):
        for i, value in enumerate(obj):
            yield from embedded(value, pointer + f"/{i}", obj)


def evidence(root):
    files = subprocess.check_output(["git", "--no-replace-objects", "ls-tree", "-r", "--name-only",
                                     "-z", REVISION, "--", *ROOTS], cwd=root)
    for name in files.decode().split("\0"):
        if name.endswith(".json"):
            for pointer, request in embedded(json.loads((root / name).read_bytes())):
                yield (name, pointer), "value", "SparseInteractive", request, False


def produce(root, profile, output):
    def run(job):
        origin, entry, mode, request, special = job
        command = [profile / entry, MODES[mode]]
        if special:
            tag, bits = typed_only.marker(request)
            command.extend((bits, tag))
        response = subprocess.check_output(command, input=encode(request), cwd=root, timeout=180)
        answer = json.loads(response)
        if entry == "value":
            answer = answer[1]
        else:
            answer = {"Ok": answer}
        row = {"origin": origin, "request": identity(request), "entry": entry, "mode": MODES[mode]}
        if set(answer) == {"Ok"}:
            source = answer["Ok"]
            row["source"] = source
            status = source["status"]["mechanics"]
            count = len(source["results"])
        elif set(answer) == {"Err"}:
            row["refusal"] = answer["Err"]
            status, count = "refused", 0
        else:
            raise ValueError(f"unexpected response for {row}")
        return status, count, encode(row)

    counts = Counter()
    jobs = [*issued(), *evidence(root)]
    print(f"Running {len(jobs)} original inputs", flush=True)
    with gzip.open(output, "xb", compresslevel=2) as stream, ThreadPoolExecutor(2) as workers:
        for i in range(0, len(jobs), 12):
            for status, rows, data in workers.map(run, jobs[i:i + 12]):
                stream.write(data + b"\n")
                counts[status] += 1
                counts["rows"] += rows
            if not i % 600:
                print(i, counts, flush=True)
    print(counts, flush=True)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("earlier", type=Path)
    p.add_argument("scratch", type=Path)
    args = p.parse_args()
    root, scratch = args.earlier.resolve(), args.scratch.resolve()
    git = ["git", "--no-replace-objects"]
    revision = subprocess.check_output([*git, "rev-parse", "HEAD"], cwd=root).decode().strip()
    if revision != REVISION or subprocess.check_output([*git, "status", "--porcelain"], cwd=root):
        raise ValueError(f"need a clean clone at {REVISION}")
    scratch.mkdir()
    profile = compile_runner(root, scratch / "build", path="core/runner/headless")
    produce(root, profile, scratch / "responses.jsonl.gz")


if __name__ == "__main__":
    main()
