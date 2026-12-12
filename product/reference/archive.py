"""Read the immutable reference inputs and case records without the old product."""
import gzip
from hashlib import sha256
import json
from pathlib import Path

DATA = Path(__file__).with_name("baseline")
BOUND = {"G1", "G2", "G3"}


def encode(obj):
    return json.dumps(obj, ensure_ascii=False, sort_keys=True, separators=(",", ":"),
                      allow_nan=False).encode()


def identity(obj):
    return sha256(encode(obj)).hexdigest()


def lines(path):
    with gzip.open(path, "rb") as stream:
        for line in stream:
            yield json.loads(line)


def inventory(data=DATA):
    """Each typed input once, including refusal controls and both routes."""
    yield from lines(data / "requests.jsonl.gz")


def recorded_cases(package=None, data=DATA):
    """Read one case at a time. Cases of one request are consecutive."""
    for file in sorted((data / "cases").glob("*.jsonl.gz")):
        for case in lines(file):
            if package is None or package in case["packages"]:
                yield case


def attempts(data=DATA):
    """One entry per call. Resolve input IDs without depending on the old tree."""
    inputs = {i["id"]: i["request"] for i in inventory(data)}
    for row in lines(data / "inputs.jsonl.gz"):
        if row["id"] != identity(row["input"]) or row["id"] in inputs:
            raise ValueError(f"invalid raw input {row['id']}")
        inputs[row["id"]] = row["input"]
    for row in lines(data / "calls.jsonl.gz"):
        row["input"] = inputs[row["input"]]
        if row["request"] is not None:
            row["request"] = inputs[row["request"]]
        yield row
