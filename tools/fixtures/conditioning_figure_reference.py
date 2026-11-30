#!/usr/bin/env python3
"""Write the reference table for the desktop's printed conditioning figure.

The numerical health detail prints d = -log10(rcond) for the solver's reciprocal
condition estimate 0 < rcond <= 1 (DEL-07-05 REQ-023): "below 0.1" when d < 0.05;
d to two decimals when 7.7 <= d <= 7.9; otherwise d to one decimal. The desktop
decides each digit by exact integer comparisons on rcond's binary value
(``apps/desktop/src/features/results/numericalHealth.ts``,
``formatConditioningFigure``). This script shares no code with that rule: it takes
the exact value of each binary64 rcond as a ``Decimal``, its base-ten logarithm
correctly rounded at PRECISION significant digits by Python's ``decimal`` module,
and the stated rule, and refuses any row whose d lies within 10^-(PRECISION - 20)
of a rounding boundary (none does: an exact tie needs 5^k to divide 1).

Rows (one per line, the rcond's binary64 bits in hex, a tab, the printed figure):
- rcond = 1;
- every rounding boundary b of the display: 0.05, each x.x5 outside [7.7, 7.9],
  7.7, 7.9 and each x.xx5 inside, requested up to 324.25; for each, the binary64
  nearest 10^-b and its neighbours one unit in the last place either side (rows
  outside 0 < rcond <= 1 dropped). The largest d of any binary64 rcond is
  323.306... (the least subnormal), so the boundaries a value can reach on either
  side end at 323.25;
- RANDOM rcond with uniformly drawn binary64 bits in (0, 1) (subnormals included),
  from SEED.
The seed is fixed, so ``--check`` reports whether the committed file is current.
Read by ``apps/desktop/src/features/results/conditioningFigure.reference.test.ts``.

    python3 tools/fixtures/conditioning_figure_reference.py --write
    python3 tools/fixtures/conditioning_figure_reference.py --check
"""
import bisect
import math
import random
import struct
import sys
from decimal import ROUND_HALF_EVEN, Decimal, localcontext
from pathlib import Path

OUT = Path(__file__).resolve().parents[2] / "fixtures/results/conditioning_figure_reference.txt"
PRECISION = 80
SEED = 20261130
RANDOM = 4000
BELOW = "below 0.1"
LOW, BAND_LO, BAND_HI = Decimal("0.05"), Decimal("7.7"), Decimal("7.9")


def bits(x):
    return struct.pack(">d", x).hex()


def from_bits(b):
    return struct.unpack(">d", b.to_bytes(8, "big"))[0]


def digits(rcond):
    """-log10(rcond) of the exact binary64 value, correctly rounded at PRECISION digits."""
    with localcontext() as ctx:
        ctx.prec = PRECISION
        return -Decimal(rcond).log10()


def boundaries(top):
    """Every value of d at which the printed figure changes, up to top."""
    out = [LOW, BAND_LO, BAND_HI]
    n = 0
    while True:
        b = Decimal(2 * n + 1) / 20
        if b > top:
            break
        if not BAND_LO <= b <= BAND_HI:
            out.append(b)
        n += 1
    out += [Decimal(2 * n + 1) / 200 for n in range(770, 790)]
    return sorted(set(out))


def printed(rcond, bounds):
    d = digits(rcond)
    guard = Decimal(10) ** -(PRECISION - 20)
    i = bisect.bisect_left(bounds, d)
    near = min(abs(d - b) for b in bounds[max(0, i - 1):i + 1])
    if rcond != 1.0 and near <= guard:
        raise SystemExit(f"rcond {rcond!r}: d is within {guard} of a boundary")
    if d < LOW:
        return BELOW
    places = 2 if BAND_LO <= d <= BAND_HI else 1
    q = d.quantize(Decimal(1).scaleb(-places), rounding=ROUND_HALF_EVEN)
    return str(q)


def nearest_power(b):
    """The binary64 nearest 10^-b."""
    with localcontext() as ctx:
        ctx.prec = PRECISION
        return float(Decimal(10) ** -b)


def rows():
    top = digits(5e-324) + 1
    bounds = boundaries(top)
    values = {1.0}
    for b in bounds:
        r = nearest_power(b)
        for v in (math.nextafter(r, 0.0), r, math.nextafter(r, 2.0)):
            if 0.0 < v <= 1.0:
                values.add(v)
    rng = random.Random(SEED)
    drawn = 0
    while drawn < RANDOM:
        v = from_bits(rng.getrandbits(62) & ((1 << 62) - 1))
        if 0.0 < v < 1.0:
            values.add(v)
            drawn += 1
    ordered = sorted(values, reverse=True)
    reachable = [b for b in bounds if b <= top - 1]
    return [f"{bits(v)}\t{printed(v, bounds)}" for v in ordered], (len(bounds), max(bounds), len(reachable), max(reachable))


def main():
    mode = sys.argv[1] if len(sys.argv) > 1 else "--check"
    lines, (requested, last, reachable, last_reachable) = rows()
    text = "".join(line + "\n" for line in lines)
    print(f"{len(lines)} rows; {requested} boundaries requested (up to {last}), {reachable} reachable by a binary64 "
          f"rcond (up to {last_reachable}); {RANDOM} random (seed {SEED}); precision {PRECISION}")
    if mode == "--write":
        OUT.write_text(text)
    elif mode == "--check":
        if OUT.read_text() != text:
            raise SystemExit(f"{OUT} is not current; run with --write")
        print("current")
    else:
        raise SystemExit("usage: conditioning_figure_reference.py --write | --check")


if __name__ == "__main__":
    main()
