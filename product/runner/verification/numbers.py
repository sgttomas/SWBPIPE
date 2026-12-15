"""Compare the canonical bytes and hashes of every representable captured input."""
from hashlib import sha256
from itertools import batched
import json
from pathlib import Path

from product.checks import changeset
from product.reference.archive import attempts, encode, identity
from product.reference.translator import translate, typed_only
from . import prepare, replay
from .expected.population import require


def introduced(root, old, new):
    path = "product/crates/model-records/src/binary64/engineering.rs"
    require(changeset.git(root, "ls-tree", new, "--", path), "missing model encoding")
    return not changeset.git(root, "ls-tree", old, "--", path)


def program(build, output, *, engineering):
    crates = {c: prepare.library(build.profile, c) for c in ("open_pipe_stress_canonical_json", "serde_json")}
    flags = ("--cfg", "engineering") if engineering else ()
    prepare.compile_rust(build.profile, Path(__file__).with_suffix(".rs"), output, crates, *flags)


def checked(key, request, earlier, current):
    previous, _ = json.loads(earlier)
    original, (text, digest, transport) = json.loads(current)
    require(previous == original, f"{key}: comparison receipt changed")
    data = text.encode()
    require(digest == sha256(data).hexdigest(), f"{key}: wrong record digest")
    normalized = encode(json.loads(data, parse_int=float))
    require(normalized == encode(json.loads(transport, parse_int=float)), f"{key}: changed transported request")
    if "Ok" in original:
        require(data == original["Ok"].encode(), f"{key}: changed canonical bytes")
        return transport.encode(), True
    require(original == {"Err": "BINARY64-JSON-NEGATIVE-ZERO"}, f"{key}: unexpected original refusal")
    # Why: A zero elsewhere in the document cannot account for the sign at this field.
    received = encode(json.loads(encode(request), parse_int=float))
    require(received == normalized and b"-0.0" in normalized, f"{key}: changed signed input")
    return transport.encode(), False


def inputs(root, rows):
    for row in rows:
        if row.get("reason") != "typed only":
            yield row["id"], row["request"]
    seen = set()
    for row in attempts(root / "product/reference/baseline"):
        if row["request"] is None and not typed_only.marker(row["input"]):
            key = identity(row["input"])
            if key not in seen:
                yield key, row["input"]
                seen.add(key)


def compare(builds, rows):
    old, new = builds
    program(old, old.profile / "numbers", engineering=False)
    program(new, new.profile / "numbers", engineering=True)
    keys = {r["id"] for r in rows if r.get("reason") != "typed only"}
    accepted = {}
    refused = []
    for batch in batched(inputs(new.root, rows), 64):
        data = b"".join(encode(request) + b"\n" for _, request in batch)
        responses = [b.call("numbers", data).splitlines() for b in builds]
        for (key, request), before, after in zip(batch, *responses, strict=True):
            require(key not in accepted, f"{key}: duplicate number trial")
            stored, common = checked(key, request, before, after)
            if key in keys:
                _, (original, _, _) = json.loads(after)
                expected = translate(json.loads(original))
                require(encode(expected) == encode(json.loads(stored)), f"{key}: solver translation differs")
            if not common:
                refused.append(key)
            accepted[key] = stored
    require(keys <= accepted.keys() and len(keys) == 4610 and len(accepted) == 4704, "missing number trials")
    require(len(refused) == 6 and set(refused) <= keys, "changed earlier negative-zero refusals")
    print("Canonical model identities", len(accepted) - len(refused), "common, signed zeros preserved on", *refused)
    return accepted
