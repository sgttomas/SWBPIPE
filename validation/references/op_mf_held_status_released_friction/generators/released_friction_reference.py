"""Successor to `op_mf_held_status`: the held classification of a released friction support under the current law.

DEL-04-04's friction law (as changed with the released-friction classification): a friction support released in the
iterate (inactive in it) held no tangential restraint there, so its tangential reaction is zero by construction and
cannot tell stick from slip; once its normal bears it is judged on its displacement measured from its ground, sliding
where it has moved and sticking where it has not. Every other path of the classifier is unchanged.

The frozen package `../op_mf_held_status/` stays byte for byte. This generator binds it by digest: it checks that
package's `references.json` and generator against that package's own `SHA256SUMS`, loads the frozen generator (Python
standard library only, exact rationals, no product code) from its file, rebuilds its document in memory and checks it
equals the committed `references.json`. While rebuilding, it keeps each case's support and held solve, and applies the
rule above to every case whose held state is `inactive` on a friction support with a positive normal. It records, for
every case, the frozen classified state and `released`, and the successor's, and which cases the rule applies to.
Everything else (values, states, mutants, standing inputs) is the frozen package's and is not copied here.

Python standard library only. Imports, reads and runs no product code, no product output and no fixture model.

Run in this directory's parent: `python3 -I generators/released_friction_reference.py` rebuilds every output in memory
and compares it byte for byte with the committed `references.json` and `SHA256SUMS`; `--write` rewrites them.
"""
import argparse
import hashlib
import importlib.util
import json
import sys
from fractions import Fraction as Fr
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE.parent
FROZEN_DIR = OUT.parent / "op_mf_held_status"
FROZEN_REL = "validation/references/op_mf_held_status"
WRITTEN = ("references.json", "SHA256SUMS")
RULE = ("A held friction support whose held state is inactive and whose normal is positive (|N| > 0, N as the frozen "
        "generator's classifier reads it: the explicit value, or the derived source's reaction) classifies on its held "
        "displacement measured from its ground, delta = u - g: delta != 0 is sliding, delta = 0 is sticking. Its held "
        "tangential reaction is zero by construction, because the held solve leaves that degree of freedom free "
        "(checked per case). Every other case keeps the frozen classifier's result.")


def frozen_sums():
    sums = {}
    for line in (FROZEN_DIR / "SHA256SUMS").read_text().splitlines():
        if line:
            digest, path = line.split("  ", 1)
            sums[path] = digest
    return sums


def load_frozen():
    """The frozen generator as a module, after checking both of its files against its own SHA256SUMS."""
    sums = frozen_sums()
    bound = {}
    for path in ("references.json", "generators/held_status_reference.py"):
        digest = hashlib.sha256((FROZEN_DIR / path).read_bytes()).hexdigest()
        if sums.get(path) != digest:
            raise SystemExit(f"{FROZEN_REL}/{path} does not match its package's SHA256SUMS")
        bound[path] = digest
    spec = importlib.util.spec_from_file_location("held_status_reference_frozen",
                                                  FROZEN_DIR / "generators" / "held_status_reference.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module, bound


def rebuild(frozen):
    """The frozen document rebuilt, with each case's (support, held solve) kept by name."""
    kept = {}
    original = frozen.case_record

    def keeping(model, sup, name, description, o, s, sh, oc, sc, outcome_note, mutants=None):
        kept[name] = (sup, sh)
        return original(model, sup, name, description, o, s, sh, oc, sc, outcome_note, mutants)

    frozen.case_record = keeping
    try:
        document = frozen.build()
    finally:
        frozen.case_record = original
    text = json.dumps(document, indent=1, sort_keys=True) + "\n"
    if text != (FROZEN_DIR / "references.json").read_text():
        raise SystemExit(f"the frozen generator no longer reproduces {FROZEN_REL}/references.json")
    if set(kept) != set(document["cases"]):
        raise SystemExit("a frozen case was built without its support and held solve")
    return document, kept


def exact(x):
    x = Fr(x)
    return f"{x.numerator}/{x.denominator}" if x.denominator != 1 else str(x.numerator)


def successor_case(frozen, name, record, sup, sh):
    held = record["target_held"]
    out = {
        "held_state": held["state"],
        "frozen": {"classified_state": held["classified_state"], "released": held["released"]},
    }
    applies = sup.kind == "friction" and sh["state"] == "inactive"
    if applies:
        n_abs, _ = frozen.normal_of(sup, sh["R"])
        applies = n_abs > 0
    if not applies:
        out["rule_applies"] = False
        out["successor"] = dict(out["frozen"])
        return out
    d = sup.dof
    delta = sh["u"][d] - sh["ground"]
    if sh["R"][d] != 0:
        raise SystemExit(f"{name}: the held solve restrains the released friction support (R = {exact(sh['R'][d])}); "
                         "a finding, not a label to move")
    classified = "sliding" if delta != 0 else "sticking"
    released = classified != sh["state"] or not sh["branch_ok"]
    out["rule_applies"] = True
    out["inputs"] = {"normal_abs": exact(n_abs), "u": exact(sh["u"][d]), "ground": exact(sh["ground"]),
                     "delta": exact(delta), "held_tangential_reaction": exact(sh["R"][d]),
                     "derived_branch_admissible": sh["branch_ok"]}
    out["successor"] = {"classified_state": classified, "released": released}
    return out


def build():
    frozen, bound = load_frozen()
    document, kept = rebuild(frozen)
    cases = {name: successor_case(frozen, name, record, *kept[name]) for name, record in document["cases"].items()}
    applied = sorted(n for n, c in cases.items() if c["rule_applies"])
    moved = sorted(n for n, c in cases.items() if c["successor"] != c["frozen"])
    return {
        "document_kind": "openpipestress.op_mf_held_status.released_friction.references",
        "binds": {"package": FROZEN_REL, "bound_sha256": bound},
        "rule": RULE,
        "rule_applies_to": applied,
        "classification_moves": moved,
        "cases": cases,
    }


def package_files():
    return {str(p.relative_to(OUT)): p.read_bytes() for p in sorted(OUT.rglob("*"))
            if p.is_file() and "__pycache__" not in p.parts and str(p.relative_to(OUT)) not in WRITTEN}


def build_files():
    result = build()
    files = {"references.json": (json.dumps(result, indent=1, sort_keys=True) + "\n").encode(), **package_files()}
    lines = [f"{hashlib.sha256(data).hexdigest()}  {path}" for path, data in sorted(files.items())]
    files["SHA256SUMS"] = ("\n".join(lines) + "\n").encode()
    return files, result


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    files, result = build_files()
    print(f"rule applies to: {', '.join(result['rule_applies_to']) or 'none'}; "
          f"classification moves: {', '.join(result['classification_moves']) or 'none'}")
    if args.write:
        for path in WRITTEN:
            (OUT / path).write_bytes(files[path])
        print(f"wrote {', '.join(WRITTEN)}")
        return 0
    failures = [p for p, d in files.items() if not (OUT / p).is_file() or (OUT / p).read_bytes() != d]
    if failures:
        print("MISMATCH: " + ", ".join(failures))
        return 1
    print(f"verified {len(files)} files byte for byte (SHA256SUMS included)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
