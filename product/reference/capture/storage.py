"""Write new candidates outside the source tree. Never update data in place."""
from collections import Counter
import gzip

from ..archive import BOUND, encode, identity


def write(path, rows):
    with path.open("xb") as file, gzip.GzipFile(filename="", fileobj=file, mode="wb", mtime=0,
                                              compresslevel=6) as stream:
        for row in rows:
            stream.write(encode(row) + b"\n")


def verify_log(logs):
    for name in {p.with_suffix("") for p in logs.rglob("*") if p.suffix in (".typed", ".calls")}:
        from hashlib import sha256
        with name.with_suffix(".typed").open("rb") as f:
            observed = Counter(sha256(line).hexdigest() for line in f)
        if observed != Counter(name.with_suffix(".calls").read_text().splitlines()):
            raise ValueError(f"unmatched solver calls: {name}")


def store_inputs(folder, requests, calls):
    raw = {}
    events = []
    for call in calls:
        key = identity(call["input"])
        if key not in requests:
            raw[key] = call["input"]
        typed = None if call["request"] is None else identity(call["request"])
        if typed is not None and typed not in requests:
            raise ValueError(f"unregistered request: {typed}")
        events.append(dict(call, input=key, request=typed))
    write(folder / "inputs.jsonl.gz", ({"id": i, "input": raw[i]} for i in sorted(raw)))
    write(folder / "calls.jsonl.gz", sorted(events, key=encode))
    write(folder / "requests.jsonl.gz", (requests[i] for i in sorted(requests)))


def store_cases(folder, rows):
    folder.mkdir()
    # Bound each stream's size and retain adjacent cases of each request.
    outputs = {}
    for row in rows:
        if row["group"] not in BOUND:
            raise ValueError(f"unbound record {row['request']}")
        key = row["packages"][0].replace("/", "-")
        outputs.setdefault(key, []).append(row)
    for key, cases in outputs.items():
        write(folder / f"{key}.jsonl.gz", cases)
