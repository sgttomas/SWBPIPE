"""Shared §4 origin records keyed by immutable inputs and observed sources."""
from functools import lru_cache
from hashlib import sha256
import json
import subprocess

from ..archive import DATA, identity, inventory, lines
from .evidence import EVIDENCE, FOUR_SPAN, PIN, RAW_EVIDENCE
from .four_span import verify_four_span
from .outside import OUTSIDE

FIELDS = ("source_name", "source_location", "source_license", "contributor",
          "contributor_certification", "redistribution_status", "review_status")


def evidence():
    yield from EVIDENCE.values()
    yield from OUTSIDE.values()
    yield from RAW_EVIDENCE.values()
    yield FOUR_SPAN


def origins(call, four_span):
    """Raw input → original caller(s) → applicable declarations. Never read simulated licences."""
    if call["input"] in four_span:
        yield FOUR_SPAN
    if call["input"] in RAW_EVIDENCE:
        yield RAW_EVIDENCE[call["input"]]
    if call["packages"]:
        for package in call["packages"]:
            yield EVIDENCE[package]
    else:
        yield OUTSIDE[call["excluded"]]


def validate(data=DATA):
    origin = json.loads((data / "origins.json").read_bytes())
    if origin["source_commit"] != PIN:
        raise ValueError("wrong source revision")
    for record in evidence():
        if (not all(record.get(k) and record[k] != "TBD" for k in FIELDS)
                or record["redistribution_status"] != "public_permissive"
                or record["review_status"] != "pending" or not record["evidence"]):
            raise ValueError(f"incomplete provenance {record}")
        for path, _, _ in record["evidence"]:
            if len(origin["sources"][path]) != 64:
                raise ValueError(f"missing provenance source {path}")
    named, four = set(), set()
    for call in lines(data / "calls.jsonl.gz"):
        if not list(origins(call, origin["four_span"])):
            raise ValueError(f"unmapped call {call['site']}")
        if call["binary"] == "applied_agreement":
            four.add(call["input"])
        named.add(call["input"])
        named.add(call["request"])
    if four != origin["four_span"].keys() or len(four) != 6:
        raise ValueError("four-span provenance differs")
    if not RAW_EVIDENCE.keys() <= named:
        raise ValueError("missing raw source")
    for item in inventory(data):
        if item["id"] not in named:
            raise ValueError(f"no caller for {item['id']}")
    sources, = lines(data / "sources.jsonl.gz")
    for path, digest in sources["sha256"].items():
        if origin["sources"][path] != digest:
            raise ValueError(f"incorrect supplementary source {path}")


def generate(data):
    @lru_cache(maxsize=None)
    def read(path):
        return subprocess.check_output(["git", "show", f"{PIN}:{path}"])

    four = verify_four_span(read, identity, lines(data / "calls.jsonl.gz"), lines(data / "inputs.jsonl.gz"))
    for record in evidence():
        for path, start, end in record["evidence"]:
            if not 0 < start <= end <= len(read(path).splitlines()):
                raise ValueError(f"missing evidence {path}:{start}–{end}")
    sources, = lines(data / "sources.jsonl.gz")
    files = set(sources["sha256"])
    for record in evidence():
        files.update(path for path, _, _ in record["evidence"])
    digests = {path: sha256(read(path)).hexdigest() for path in files}
    table = {"source_commit": PIN, "sources": digests, "four_span": four}
    (data / "origins.json").write_text(json.dumps(table, sort_keys=True, indent=2) + "\n")
    validate(data)
