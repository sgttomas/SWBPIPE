"""Independent exact references for operating-case slice 1b (DEL-05-02 Work
operating-case.md section 1.5, V-1 and V-2).

Standard library only; reads, imports and runs no product code. Values are exact
rationals (fractions.Fraction); each published expectation is written as the
binary64 nearest to it (every one here is a dyadic rational, so exactly
representable) in float.hex() form.

Run ``python3 -I generators/op1b_reference.py`` from this directory to compare the
outputs with the committed files; ``--write`` rewrites them.
"""
from __future__ import annotations

import hashlib
import json
import sys
from fractions import Fraction as F
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent

# V-1: an axial bar along X anchored at x = 0, L = 4 m, k = EA/L = 2^20 N/m,
# alpha = 2^-16 /K, a tip gap on UX closing in +X at clearance c. The operating case
# adds dT = 16 K, so its free growth is d_T = alpha dT L = 2^-10 m.
K = F(2) ** 20
D_T = F(1, 2 ** 16) * 16 * 4


def bar(c: F, force: F, thermal: bool) -> dict:
    """Tip displacement u (m), axial force N (N, tension +) and the stop's Fx on the pipe."""
    growth = D_T if thermal else F(0)
    free = growth + force / K
    if free <= c:  # the gap stays open (the weak boundary u = c is open-equivalent: R = 0)
        return {"u": free, "N": force, "stop_fx": F(0)}
    n = K * (c - growth)
    return {"u": c, "N": n, "stop_fx": n - force}


def v1_cases() -> list[dict]:
    out = []
    for name, c, force in [("closing", F(1, 2 ** 9), F(1536)), ("both_open", F(1, 2 ** 8), F(1536)), ("both_active", F(1, 2 ** 9), F(2560))]:
        s, o = bar(c, force, False), bar(c, force, True)
        out.append({"name": name, "c": c, "F": force, "sustained": s, "operating": o,
                    "difference": {k: o[k] - s[k] for k in s}})
    return out


def v2_cases() -> list[dict]:
    """V-2: the W-16 A-1 propped cantilever (P at midspan, one-way prop at the tip),
    in units of P, PL and s* = 5PL^3/(48EI) = 2^-10 m: the declared difference of an
    anchor rise s and the sustained case (prop active, R = 5P/16, M_A = -3PL/16)."""
    s_star = F(1, 2 ** 10)
    return [
        {"name": "lift", "rise": 2 * s_star, "operating": {"u_tip": s_star, "R_over_P": F(0), "My_over_PL": F(-1, 2)},
         "difference": {"u_tip": s_star, "R_over_P": F(-5, 16), "My_over_PL": F(-5, 16)}},
        {"name": "active", "rise": s_star / 2, "operating": {"u_tip": F(0), "R_over_P": F(5, 32), "My_over_PL": F(-11, 32)},
         "difference": {"u_tip": F(0), "R_over_P": F(-5, 32), "My_over_PL": F(-5, 32)}},
    ]


def hexed(value):
    if isinstance(value, F):
        f = float(value)
        assert F(f) == value, f"{value} is not a binary64"
        return f.hex()
    if isinstance(value, dict):
        return {k: hexed(v) for k, v in value.items()}
    if isinstance(value, list):
        return [hexed(v) for v in value]
    return value


def build() -> dict[str, bytes]:
    references = {"v1": hexed(v1_cases()), "v2": hexed(v2_cases())}
    text = (json.dumps(references, indent=2, sort_keys=True) + "\n").encode()
    sums = "".join(f"{hashlib.sha256(data).hexdigest()}  {name}\n" for name, data in [
        ("generators/op1b_reference.py", (HERE / "generators" / "op1b_reference.py").read_bytes()),
        ("references.json", text)])
    return {"references.json": text, "SHA256SUMS": sums.encode()}


def main() -> int:
    outputs = build()
    if "--write" in sys.argv[1:]:
        for name, data in outputs.items():
            (HERE / name).write_bytes(data)
        return 0
    stale = [name for name, data in outputs.items() if not (HERE / name).exists() or (HERE / name).read_bytes() != data]
    print("stale: " + ", ".join(stale) if stale else "references are current")
    return 1 if stale else 0


if __name__ == "__main__":
    raise SystemExit(main())
