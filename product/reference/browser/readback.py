"""Check both native ways to read the rows and values supplied to the earlier window."""
from collections import Counter
from contextlib import contextmanager
import gzip
import json
import os
import shutil
import subprocess

from product.reference.archive import lines
from .compare import DATA, encode, require
from .inventory import evidence_files, git, indices, pinned, pointer


def exact(answer):
    """Keep boolean completeness flags distinct from the integers zero and one."""
    return json.dumps(answer, sort_keys=True, ensure_ascii=False, separators=(",", ":"), allow_nan=False)


def original_header(call, count):
    """Obtain the unbound witness from the pinned tree independently of the browser answer."""
    name, location = call["origin"]
    blob = evidence_files().get(name)
    require(blob and "entry" not in call, "An unbound source needs its original witness")
    original = json.loads(git("cat-file", "blob", blob))
    source = next((item for path, item in pointer(original) if path == location), None)
    require(isinstance(source, dict) and source.get("document_kind") == "openpipestress.product_preview.mechanics_result"
            and source["model_ref"] == call["model"] and source["run_id"] == call["run"]
            and source["status"]["mechanics"] == call["status"] and len(source["results"]) == count,
            "Wrong original result binding")
    return {key: value for key, value in source.items() if key != "results"}


@contextmanager
def window_pages(binary, folder):
    command = [binary, "session::recorded_pages::earlier_publications_through_window_pages",
               "--exact", "--nocapture", "--test-threads=1", "--quiet"]
    env = dict(os.environ, SWBPIPE_COMPARE_PAGES="1")
    with subprocess.Popen(command, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        try:
            for line in child.stdout:
                if line.strip() == b"SWBPIPE-PAGES":
                    break
            else:
                raise ValueError("No native result reader")
            count = sum(1 for _ in indices(folder / "rows.jsonl.gz"))
            child.stdin.write(f"{count}\n".encode())
            with gzip.open(folder / "rows.jsonl.gz") as source:
                shutil.copyfileobj(source, child.stdin)

            def invoke(header, rows):
                # Why: The native process receives input rows only. It never sees the captured answers.
                payload = {"context": header, "values": [(slot, bits) for slot, bits, _ in rows]}
                if header["binding"] is None:
                    payload["unbound"] = original_header(header, len(rows))
                child.stdin.write(encode(payload).encode() + b"\n")
                child.stdin.flush()
                response = child.stdout.readline()
                require(response, f"No native reading for {header['origin']}")
                return json.loads(response)

            yield invoke
            child.stdin.close()
            tail = child.stdout.read()
            require(child.wait() == 0 and b"1 passed; 0 failed; 0 ignored" in tail, "Result reader stopped early")
        finally:
            if child.poll() is None:
                child.kill()


def array_keys(folder=DATA):
    for row in indices(folder / "rows.jsonl.gz"):
        basis = row.get("basis_ref")
        yield (basis["ref_type"], basis["ref_id"], row["kind"]) if basis else None


def check_arrays(source, values, arrays, keys):
    """Group the captured input independently of the native index and its order of traversal."""
    expected = {}
    indexed = 0
    for ordinal, (slot, bits, _) in enumerate(values):
        key = keys[slot]
        if key is not None:
            expected.setdefault(key, []).append([ordinal, bits])
            indexed += 1
    require(isinstance(arrays, list) and len(arrays) == len(expected), f"{source}: wrong array count")
    for ty, name, kind, entries in arrays:
        key = ty, name, kind
        require(key in expected and entries == expected.pop(key)
                and all(type(ordinal) is int for ordinal, _ in entries),
                f"{source}: changed array, ordinal or binary64 value for {key}")
    return Counter(arrays=len(arrays), indexed=indexed, unindexed=len(values) - indexed)


def compare(header, values, revision, response, readings, observed, jobs, keys):
    source = header["origin"]
    require(response.get("context") == header, f"{source}: wrong source or binding")
    if header["binding"] is None:
        require(set(response) == {"context", "count", "refusal", "native_error"}
                and type(response["count"]) is int and response["count"] == len(values),
                f"{source}: an unsupported publication produced a page")
        require(response["native_error"] == "MECHANICS_RESULT_VERSION_RETIRED",
                f"{source}: missing native refusal of the retired mechanics result")
        for _, _, answer in values:
            require(exact(readings[answer]) == exact({"live": response["refusal"]})
                    and response["refusal"]["ok"] is False,
                    f"{source}: changed refusal")
        return Counter(refused_rows=len(values))
    require(set(response) == {"context", "identity", "entries", "definitions", "arrays"},
            f"{source}: unexpected reader output")
    identity = response["identity"]
    job = identity["solve"]
    require(type(identity["revision"]) is int and isinstance(job, str) and job and job not in jobs
            and identity == dict(solve=job, state=header.get("request", header["source"]), revision=revision),
            f"{source}: missing, repeated or misbound solve")
    require(isinstance(response["entries"], list) and len(response["entries"]) == len(values),
            f"{source}: wrong row count")
    require(isinstance(response["definitions"], list), f"{source}: expected a list of definitions")
    added = [exact(answer) for answer in response["definitions"]]
    used = set()
    first = len(observed)
    for ordinal, ((slot, bits, expected), (place, actual, result)) in enumerate(zip(values, response["entries"], strict=True)):
        if type(place) is not int or slot != place or actual != bits:
            raise ValueError(f"{source}: changed place or binary64 value at row {ordinal}")
        if type(result) is not int or not 0 <= result < first + len(added):
            raise ValueError(f"{source}: unknown row vocabulary at row {ordinal}")
        if result < first:
            answer = observed[result]
        else:
            used.add(result)
            answer = added[result - first]
        if readings[expected] != (answer, answer):
            raise ValueError(f"{source}: changed metadata, signature or refusal at row {ordinal}")
    # Why: No unexamined data, including an excluded standing, may enter the vocabulary of later pages.
    require(len(used) == len(added), f"{source}: unused reading definition")
    counts = check_arrays(source, values, response["arrays"], keys)
    observed.extend(added)
    jobs.add(job)
    counts.update(sources=1, rows=len(values))
    return counts


def answers(folder):
    for item in indices(folder / "readings.jsonl.gz"):
        if "recorded" in item:
            require(set(item) == {"live", "recorded"}, "unexpected historical reading")
            yield exact(item["live"]), exact(item["recorded"])
        else:
            yield item


def replay(binary, folder=DATA):
    pinned(folder)
    readings = list(answers(folder))
    keys = list(array_keys(folder))
    observed, jobs, totals = [], set(), Counter()
    with window_pages(binary, folder) as invoke:
        for call in lines(folder / "solves.jsonl.gz"):
            if "refusal" in call:
                require("values" not in call, "A refused source has rows")
                totals["no_source"] += 1
                continue
            values = call.pop("values")
            totals["publications"] += 1
            response = invoke(call, values)
            totals.update(compare(call, values, totals["publications"], response, readings, observed, jobs, keys))
    return totals
