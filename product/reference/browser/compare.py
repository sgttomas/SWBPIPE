"""Compare native window replies with immutable earlier browser readings."""
from collections import Counter
from contextlib import contextmanager
from decimal import Decimal
from hashlib import sha256
from itertools import batched
import json
import math
import os
from pathlib import Path
import re
import struct
import subprocess

from product.reference.archive import lines
from .preview import current

HERE = Path(__file__).resolve().parent
DATA = HERE / "answers"
TOKEN = re.compile(r'"(?:[^"\\]++|\\.)*+"|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?')


def require(test, message):
    if not test:
        raise ValueError(message)


def number(raw):
    return struct.unpack(">d", bytes.fromhex(raw))[0]


def bits(value):
    return struct.pack(">d", value).hex()


def digest(text):
    return sha256(text.encode()).hexdigest()


def encode(item):
    return json.dumps(item, separators=(",", ":"), ensure_ascii=False, allow_nan=False)


@contextmanager
def window(binary):
    command = [binary, "native_readings_tests::compare_window_answers", "--exact",
               "--nocapture", "--test-threads=1", "--quiet"]
    env = dict(os.environ, SWBPIPE_COMPARE_READINGS="1")
    with subprocess.Popen(command, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        try:
            for row in child.stdout:
                if row.strip() == b"SWBPIPE-READINGS":
                    break
            else:
                raise ValueError("no native comparison driver")

            def invoke(name, **args):
                request = encode(dict(id="read", request="comparison", arguments=args))
                frame = encode([name, request])
                child.stdin.write(frame.encode() + b"\n")
                child.stdin.flush()
                line = child.stdout.readline()
                require(line, f"missing response from {name}")
                response = json.loads(line)
                require(set(response) in ({"Ok"}, {"Err"}), f"invalid response from {name}")
                return response

            yield invoke
            child.stdin.close()
            tail = child.stdout.read()
            require(child.wait() == 0 and b"1 passed; 0 failed; 0 ignored" in tail,
                    "native comparison did not finish")
        finally:
            if child.poll() is None:
                child.kill()


def ordered_numbers(value):
    if isinstance(value, float):
        yield value
    if isinstance(value, list):
        for member in value:
            yield from ordered_numbers(member)
    if isinstance(value, dict):
        for key in sorted(value, key=lambda k: k.encode("utf-16-be")):
            yield from ordered_numbers(value[key])


def engineering_form(raw, old, refused):
    """Account for all non-shared tokens independently, keeping every other byte."""
    if not refused and "-0" not in raw:
        return old, Counter()
    numbers = iter(ordered_numbers(json.loads(raw, parse_int=float)))
    reasons = Counter()

    def replace(match):
        token = match[0]
        if token.startswith('"'):
            return token
        actual = next(numbers)
        require(float(token) == actual, f"original value mismatch at {match.start()}")
        if token == "0" and math.copysign(1, actual) < 0:
            reasons["signed_zero"] += 1
            return "-0.0"
        if refused and token.lstrip("-").isdigit() and abs(actual) >= 2 ** 53:
            # Why: The raw integer reader retained i64 and u64 digits beyond exact binary64 precision.
            rounded = format(Decimal(repr(actual)), "f").split(".")[0]
            if rounded != token:
                reasons["integer_rounding"] += 1
                return rounded
        return token

    form = TOKEN.sub(replace, old)
    require(next(numbers, None) is None, "lost a number from the original value")
    return form, reasons


def profile(texts, frozen):
    if "refusal" in frozen:
        return frozen
    return {"canonical": texts[frozen["bytes"]], "sha256": frozen["sha256"]}


def compare_document(invoke, texts, row):
    label = (row["kind"], row["path"], row["pointer"])
    raw = texts[row["text"]]
    result = invoke("canonical_value", text=raw)
    require("Ok" in result, f"{label}: unexpected native refusal {result.get('Err')}")
    actual = result["Ok"]
    for key in ("old", "checked"):
        require(actual[key] == profile(texts, row[key]), f"{label}: {key} hash or form changed")
    expected, reasons = engineering_form(raw, texts[row["old"]["bytes"]], "refusal" in row["checked"])
    require(actual["canonical"] == expected and actual["sha256"] == digest(expected),
            f"{label}: current canonical bytes or hash changed")
    if row["kind"] != "hash":
        answer = invoke("check_document", scope="earlier_fields", text=raw)
        require(answer == {"Ok": {"scope": "earlier_fields", "report": row["check"]}},
                f"{label}: document report changed")
        preview = invoke("preview_condition_source", text=raw)
        require(preview == {"Ok": current(row)}, f"{label}: condition preview changed")
    return reasons


def compare_numbers(invoke, rows):
    count = 0
    for batch in batched(rows, 1024):
        values = [number(row["input"]) for row in batch]
        expected = [row["text"] for row in batch]
        answer = invoke("display_numbers", numbers=values)
        require(answer == {"Ok": expected}, f"display mismatch in batch starting at {count}")
        count += len(batch)
    return count


def compare_shear(invoke, rows):
    count = 0
    for row in rows:
        answer = invoke("derive_shear_modulus", unit=row["unit"], elastic_modulus=number(row["modulus"]),
                        poisson_ratio=number(row["ratio"]))
        expected = row["answer"]
        if "error" in expected:
            correct = answer == {"Err": expected["error"]}
        else:
            correct = (answer == {"Ok": {"unit": "Pa", "value": expected["value"]}} and
                       bits(answer["Ok"]["value"]) == expected["bits"])
        require(correct, f"shear modulus mismatch at {row['path']} {row['pointer']}")
        count += 1
    return count


def text_index(folder):
    values = {}
    for row in lines(folder / "texts.jsonl.gz"):
        key = row["id"]
        require(key not in values and digest(row["text"]) == key, "changed or repeated input text")
        values[key] = row["text"]
    return values


def replay(binary, folder=DATA):
    texts = text_index(folder)
    report = Counter()
    with window(binary) as invoke:
        for row in lines(folder / "documents.jsonl.gz"):
            reasons = compare_document(invoke, texts, row)
            report[row["kind"]] += 1
            report.update(reasons)
            if reasons or "refusal" in row["checked"]:
                print(row["path"], row["kind"], row["pointer"], dict(reasons),
                      row["checked"].get("refusal", ""), flush=True)
        report["displays"] = compare_numbers(invoke, lines(folder / "display.jsonl.gz"))
        report["shear"] = compare_shear(invoke, lines(folder / "shear.jsonl.gz"))
        report["shear"] += compare_shear(invoke, lines(folder / "material-shear.jsonl.gz"))
    return report
