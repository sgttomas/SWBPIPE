#!/usr/bin/env python3
"""Reference system, the full specified document: the weight and moment reference of its nine cases, the wind and
static seismic loads, EQ-1, EQ-2, EQ-5, EQ-6 and RS-CE1's action (DEL-09-01).

Successor of ../reference_system_arrangement/ (frozen), for the document
`fixtures/reference_system/generate_reference_system.py --full-system` writes: the fixture's arrangement with RS-FR1,
RS-G1 and RS-FR1V one-way (spec §6), and the cases RS-WIN, RS-EQX, RS-EQY and RS-EQZ (spec §8.1). This file is the
frozen package's generator with its derivation unchanged and these additions: the four cases (each the operating weight,
the operating pressure and RS-CE1's force, and its generated wind or seismic load), each case's full reaction resultant,
and EQ-6's differences.

Standard-library Python 3 only. This generator imports, reads and runs no product code and reads no fixture model
file, no product output and no file outside this package. Its inputs are the reference-system specification's own
statements (`fixtures/reference_system/SPECIFICATION.md` §3.1, §3.2, §4.2, §5, §5.1, §6, §7, §8, §8.1 and §8.3),
transcribed below. Values recorded in three frozen sibling packages are transcribed too (SIBLINGS, with each file's
SHA-256); the quantities recomputed here are compared with them exactly, and nothing is taken from them. The maintained
test checks the transcription against the sibling files.

What it derives, every value an exact sum of q * pi^k * sqrt(n) terms with q rational:

  total weight     W = sum over weighted members of mu * g * length, plus each rigid-family component's weight;
                   mu with the sections' contents (820 kg/m^3) in every case but RS-HYD, and with the test contents
                   (1000 kg/m^3) in place of them in RS-HYD (spec §8.3), entering once
  first moment     S = sum of W_i * r_i (members at their centroids; components at node + centre of gravity)
  weight moment    sum of r x (0, 0, -W_i) = (-S_y, S_x, 0); EQ-2's reaction moment resultant is its negative
  wind (RS-WIN)    p * C_s * (D + 2 t_i) per length along +X on the exposed members RS-P070 ... RS-P200 but RS-P180
                   (spec §8.1: 0.9 kPa, 0.7, global_x); a member's force is that times its length, its moment about
                   the origin (integral of r ds) x that times e_x
  seismic          per axis, factor a (0.30 X, 0.30 Y, 0.20 Z; spec §8.1) at the entered gravity 9.80665 m/s^2, along
                   the positive axis: a * g * mu per length on every weighted member, and a * W at the centre of
                   gravity of each of RS-F1, RS-V1, RS-F2 and RS-R1 in place of its member's load (spec §9.2 EQ-6)
  case resultant   the support actions of a case sum to minus its applied loads: force (0, 0, W) - F_occ and moment
                   about the origin -(M_weight + M_occ); pressure is self-equilibrated in every region (every
                   terminal transfers to the wall) and temperature applies no load
  EQ-6             RS-dWIN, RS-dEQX, RS-dEQY, RS-dEQZ: the reaction resultant is minus the generated occasional load
  RS-CE1           at RS-120, its 9300 N constant force acts on the pipe along +Z in every case that does not hold it
                   (spec §6; DEC-049): one support action, counted once among all supports; it adds no weight. RS-HYD
                   holds RS-VS1, RS-VS2 and RS-CE1 (spec §8.3)
  EQ-5             no load differs between RS-SAM and RS-SUS, RS-CE1's force included: RS-dSAM is self-equilibrated
  joint pressure   RS-EJ1's joint pressure force pAe (spec §5.1, effective area 0.0490 m^2) in each case, with the
                   case's region pressure: 1600 kPa (spec §8) in every case but RS-HYD, 2600 kPa (spec §8.3) in RS-HYD
  member weight    each weighted member's generated line load along Z, -(mass per length) * g, with the sections'
                   contents and with the test contents, and each rigid-family component's force and moment
  region pressure  §7's five regions, their members (RS-P180 in none) and terminals; in each case every member in a
                   region has the bore radial stress -p and the outer radial stress 0

Mass bases (EX's stated ones; the frozen tranche-1 package's README, "Mass bases"):

  pipe metal       rho_m * pi * (R^2 - (R - t)^2)                  nominal wall
  contents         rho_c * pi * (R - ((t - c_m) - c_a))^2          reduced (pressure) bore
  insulation       rho_i * pi * ((R + t_i)^2 - R^2)                OD to OD + 2 t_i
  realized arc     length R * pi/2; first moment R * [(pi/2) C + e1 + e2], C the arc centre, e1, e2 the
                   radius vectors to its tangent nodes
  replaced span    RS-P180 carries no weight, wind or seismic load (spec §5.1)

pi is bounded by Machin's formula in integer arithmetic and sqrt(n) by the integer square root, each to 100
decimal places; a printed decimal (40 significant digits) and a binary64 value are emitted only when both ends of
the bounding interval give the same one.

Modes:
  python3 -I rs_full_reference.py           check: rebuild every output in memory and compare byte for byte with the
                                            committed files, SHA256SUMS included
  python3 -I rs_full_reference.py --write   write references.json and SHA256SUMS (intentional changes only)
"""
import argparse
import hashlib
import json
import re
import sys
from decimal import Decimal, getcontext
from fractions import Fraction as F
from math import isqrt
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE.parent
R1CE_REL = "validation/references/reference_system_r1_ce/references.json"
PENDING_REL = "validation/references/reference_system_pending_cases/references.json"
ARRANGEMENT_REL = "validation/references/reference_system_arrangement/references.json"
WRITTEN = ("references.json", "SHA256SUMS")

# ============================================================================ controlled evaluation of pi and sqrt
DIGITS = 100
_GUARD = 10
_SCALE = 10 ** (DIGITS + _GUARD)


def _arctan_inv(x):
    """(floor-truncated sum, number of terms) of the series for arctan(1/x) * _SCALE."""
    total, n, sign, power = 0, 1, 1, _SCALE // x
    terms = 0
    x2 = x * x
    while power:
        total += sign * (power // n)
        terms += 1
        power //= x2
        n += 2
        sign = -sign
    return total, terms


def _pi_bounds():
    a5, n5 = _arctan_inv(5)
    a239, n239 = _arctan_inv(239)
    scaled = 16 * a5 - 4 * a239
    # Each term carries two floor truncations (power, then the division) of less than 1 each, and the first
    # omitted term is below 1: per series an error below 2 * terms + 1 units, times its multiplier.
    err = 16 * (2 * n5 + 1) + 4 * (2 * n239 + 1)
    return F(scaled - err, _SCALE), F(scaled + err, _SCALE)


PI_LO, PI_HI = _pi_bounds()
assert PI_LO < F(314159265358979323847, 10 ** 20) and PI_HI > F(314159265358979323846, 10 ** 20)
assert PI_HI - PI_LO < F(1, 10 ** DIGITS)


def sqrt_bounds(n):
    s = isqrt(n * 10 ** (2 * DIGITS))
    assert s * s <= n * 10 ** (2 * DIGITS) < (s + 1) ** 2
    return F(s, 10 ** DIGITS), F(s + 1, 10 ** DIGITS)


def squarefree(q):
    """sqrt(q) = c * sqrt(n), c rational, n a squarefree positive integer (q a positive rational)."""
    num, den = q.numerator * q.denominator, q.denominator
    c, n, p = 1, num, 2
    while p * p <= n:
        while n % (p * p) == 0:
            n //= p * p
            c *= p
        p += 1
    return F(c, den), n


class X:
    """An exact sum of q * pi^k * sqrt(n), keyed by (k, n)."""

    def __init__(self, terms=None):
        self.t = {key: F(q) for key, q in (terms or {}).items() if q != 0}

    @staticmethod
    def q(value, k=0, n=1):
        return X({(k, n): F(value)})

    def __add__(self, other):
        terms = dict(self.t)
        for key, value in other.t.items():
            terms[key] = terms.get(key, F(0)) + value
        return X(terms)

    def __neg__(self):
        return X({key: -v for key, v in self.t.items()})

    def __sub__(self, other):
        return self + (-other)

    def __mul__(self, other):
        """Products whose sqrt factors combine to one squarefree factor (here at most one is not 1)."""
        terms = {}
        for (k1, n1), a in self.t.items():
            for (k2, n2), b in other.t.items():
                assert n1 == 1 or n2 == 1, "a product of two surds does not arise here"
                key = (k1 + k2, n1 * n2)
                terms[key] = terms.get(key, F(0)) + a * b
        return X(terms)

    def scale(self, value):
        return X({key: F(value) * v for key, v in self.t.items()})

    def __eq__(self, other):
        return self.t == other.t

    def text(self):
        if not self.t:
            return "0"
        parts = []
        for (k, n), value in sorted(self.t.items()):
            factor = (f"*pi^{k}" if k > 1 else "*pi" if k == 1 else "") + (f"*sqrt({n})" if n != 1 else "")
            parts.append(f"({value}){factor}")
        return " + ".join(parts)

    def interval(self):
        lo = hi = F(0)
        for (k, n), value in self.t.items():
            slo, shi = sqrt_bounds(n) if n != 1 else (F(1), F(1))
            a, b = value * PI_LO ** k * slo, value * PI_HI ** k * shi
            lo, hi = lo + min(a, b), hi + max(a, b)
        return lo, hi

    def record(self):
        if not self.t:
            return {"exact": "0", "decimal": "0", "value": 0.0}
        lo, hi = self.interval()
        getcontext().prec = 60
        dlo = format(Decimal(lo.numerator) / Decimal(lo.denominator), ".39e")
        dhi = format(Decimal(hi.numerator) / Decimal(hi.denominator), ".39e")
        if dlo != dhi or float(lo) != float(hi):
            raise SystemExit(f"the bounds of {self.text()} do not decide its printed values")
        return {"exact": self.text(), "decimal": dlo, "value": float(lo)}


TERM = re.compile(r"\((-?\d+(?:/\d+)?)\)(?:\*pi(?:\^(\d+))?)?(?:\*sqrt\((\d+)\))?")


def parse_exact(text):
    """The X a frozen record's `exact` text states (the format both frozen packages print)."""
    if text == "0":
        return X()
    out = X()
    for part in text.split(" + "):
        m = TERM.fullmatch(part)
        assert m, part
        k = 0 if "*pi" not in part else int(m.group(2) or 1)
        out = out + X.q(F(m.group(1)), k, int(m.group(3) or 1))
    return out


def vrec(vector):
    return [x.record() for x in vector]



# ============================================================================ the specification's statements
G = F("9.80665")  # m/s^2, spec §2: gravity entered on each weight case as global_z -9.80665
NODES = {  # §3.1, m
    "RS-010": ("0", "0", "1.000"), "RS-020": ("0.400", "0", "1.000"), "RS-030": ("0.550", "0", "1.000"),
    "RS-040": ("1.150", "0", "1.000"), "RS-050": ("1.300", "0", "1.000"), "RS-060": ("3.500", "0", "1.000"),
    "RS-070": ("5.600", "0", "1.000"), "RS-075": ("6.000", "0", "1.400"), "RS-080": ("6.000", "0", "4.000"),
    "RS-090": ("6.000", "0", "6.600"), "RS-095": ("6.000", "0.400", "7.000"), "RS-100": ("6.000", "3.000", "7.000"),
    "RS-110": ("6.000", "7.000", "7.000"), "RS-120": ("6.000", "11.000", "7.000"),
    "RS-130": ("6.000", "15.000", "7.000"), "RS-140": ("6.000", "18.000", "7.000"),
    "RS-150": ("6.000", "20.000", "7.000"), "RS-160": ("6.000", "20.400", "6.975"),
    "RS-170": ("6.000", "23.000", "6.975"), "RS-180": ("6.000", "25.000", "6.975"),
    "RS-190": ("6.000", "25.600", "6.975"), "RS-200": ("6.000", "28.000", "6.975"),
    "RS-210": ("6.000", "30.000", "6.975"), "RS-215": ("6.000", "15.000", "4.500"),
    "RS-220": ("6.000", "15.000", "2.250"), "RS-225": ("6.250", "15.000", "2.000"),
    "RS-230": ("8.000", "15.000", "2.000"),
}
MEMBERS = [  # §3.2: member, from, to, section
    ("RS-P010", "RS-010", "RS-020", "S270"), ("RS-P020", "RS-020", "RS-030", "S270"),
    ("RS-P030", "RS-030", "RS-040", "S270"), ("RS-P040", "RS-040", "RS-050", "S270"),
    ("RS-P050", "RS-050", "RS-060", "S270"), ("RS-P060", "RS-060", "RS-070", "S270"),
    ("RS-P065", "RS-070", "RS-075", "S270"), ("RS-P070", "RS-075", "RS-080", "S270"),
    ("RS-P080", "RS-080", "RS-090", "S270"), ("RS-P085", "RS-090", "RS-095", "S270"),
    ("RS-P090", "RS-095", "RS-100", "S270"), ("RS-P100", "RS-100", "RS-110", "S270"),
    ("RS-P110", "RS-110", "RS-120", "S270"), ("RS-P120", "RS-120", "RS-130", "S270"),
    ("RS-P130", "RS-130", "RS-140", "S270"), ("RS-P140", "RS-140", "RS-150", "S270"),
    ("RS-P150", "RS-150", "RS-160", "S270"), ("RS-P160", "RS-160", "RS-170", "S220"),
    ("RS-P170", "RS-170", "RS-180", "S220"), ("RS-P180", "RS-180", "RS-190", "S220"),
    ("RS-P190", "RS-190", "RS-200", "S220"), ("RS-P200", "RS-200", "RS-210", "S220"),
    ("RS-P210", "RS-130", "RS-215", "S170"), ("RS-P220", "RS-215", "RS-220", "S170"),
    ("RS-P225", "RS-220", "RS-225", "S170"), ("RS-P230", "RS-225", "RS-230", "S170"),
]
# §4.2: OD, wall, mill tolerance, corrosion allowance, insulation thickness (mm); insulation, contents (kg/m^3)
SECTIONS = {
    "S270": ("270", "9.0", "1.0", "1.5", "60", "140", "820"),
    "S220": ("220", "8.0", "0.9", "1.5", "60", "140", "820"),
    "S170": ("170", "7.0", "0.8", "1.5", "50", "140", "820"),
}
RHO_M = F(7850)  # §4.1, §4.2
TEST_CONTENTS = F(1000)  # §4.2, §8: the condition RS-HYD-TEST's contents_density, which RS-HYD selects (§8.3)
ARCS = {"RS-P065": ("RS-B1", ("6", "0", "1"), "0.400"), "RS-P085": ("RS-B2", ("6", "0", "7"), "0.400"),
        "RS-P225": ("RS-B3", ("6", "15", "2"), "0.250")}  # §3.1 corners, §5 radii, 90 degrees
# §5 rigid family: component, mapped member, node, weight (N), CoG offset from the body midpoint (m, global)
RIGID = {
    "RS-F1": ("RS-P020", "RS-030", "350", ("0", "0", "0")),
    "RS-V1": ("RS-P030", "RS-040", "2600", ("0", "0", "0.30")),
    "RS-F2": ("RS-P040", "RS-050", "350", ("0", "0", "0")),
    "RS-R1": ("RS-P150", "RS-160", "300", ("0", "0", "0")),
}
REPLACED_SPAN = "RS-P180"  # §5.1
# §6 RS-CE1: node, its one translational restraint, the entered constant load (N), acting along +UZ.
CE1 = {"support": "support:RS-CE1", "node": "RS-120", "dof": "UZ", "constant_load_N": F(9300),
       "direction": (F(0), F(0), F(1))}
# §6, as reference_system_r1_ce records it (a negative control): RS-CE1 at RS-100 with 9000 N.
CE1_EARLIER = {"node": "RS-100", "constant_load_N": F(9000)}
# §8.1, §8.3: the nine cases of the full document, by contents; RS-HYD holds the springs and the constant-effort
# support. EQ-1 and EQ-2 (§9.2) name the four operating-contents cases without an occasional load, and RS-HYD.
EQ12_OPERATING_CASES = ("load:RS-SUS", "load:RS-OPE", "load:RS-SAM", "load:RS-OPE-REF")
OCCASIONAL_CASES = ("load:RS-WIN", "load:RS-EQX", "load:RS-EQY", "load:RS-EQZ")
OPERATING_CASES = EQ12_OPERATING_CASES + OCCASIONAL_CASES
TEST_CASE = "load:RS-HYD"
# §8.1: wind on RS-WIN (pressure Pa, shape factor, the exposed members RS-P070 ... RS-P200 in §3.2's order except the
# replaced span), and each static seismic case's one positive factor on its own axis at the entered gravity.
WIND_PRESSURE_PA = F("0.9") * 1000
WIND_SHAPE_FACTOR = F("0.7")
WIND_AXIS = 0  # global_x
WIND_EXPOSED = ["RS-P070", "RS-P080", "RS-P085", "RS-P090", "RS-P100", "RS-P110", "RS-P120", "RS-P130", "RS-P140",
                "RS-P150", "RS-P160", "RS-P170", "RS-P190", "RS-P200"]
SEISMIC_GRAVITY = F("9.80665")  # m/s^2, entered on each seismic case as a positive magnitude (§8.1)
SEISMIC = {"load:RS-EQX": (0, F("0.30")), "load:RS-EQY": (1, F("0.30")), "load:RS-EQZ": (2, F("0.20"))}
# §8.2: the difference combinations whose reaction resultant EQ-6 states, and their minuends (subtrahend RS-SUS).
EQ6 = {"combination:RS-dWIN": "load:RS-WIN", "combination:RS-dEQX": "load:RS-EQX", "combination:RS-dEQY": "load:RS-EQY",
       "combination:RS-dEQZ": "load:RS-EQZ"}
# §6: the supports of the full document (RS-SN1, the snubber, is not in a static solve), their node and family. None
# carries mass; each is one support whose action enters the resultant once.
SUPPORTS = [("RS-A", "RS-010", "anchor"), ("RS-B", "RS-210", "anchor"), ("RS-C", "RS-230", "anchor"),
            ("RS-FR1V", "RS-060", "nonlinear one_way UZ"), ("RS-FR1", "RS-060", "nonlinear friction UX"),
            ("RS-G3", "RS-060", "guide"), ("RS-VS1", "RS-080", "variable_spring_hanger"),
            ("RS-LO1", "RS-100", "nonlinear lift_off UZ"), ("RS-CE1", "RS-120", "constant_effort_support"),
            ("RS-G1", "RS-120", "nonlinear gap UX"), ("RS-VS2", "RS-140", "variable_spring_hanger"),
            ("RS-G2", "RS-170", "guide"), ("RS-V200", "RS-200", "vertical_support")]
# Frozen sibling values, transcribed with the SHA-256 of the file each is read from (the maintained test checks
# each against that file). Compared exactly with the values recomputed here; nothing is taken from them.
SIBLINGS = {
    R1CE_REL: {"sha256": "b6ddbde9f2b34a60c488a71c636290a16dce6980753b0fcb9d7ae3679824bd9e", "values": {
        "key_values.W_total_N": "(3600) + (66155686593423/5000000000)*pi + (124534361799687/800000000000)*pi^2",
        "key_values.weight_first_moment_N_m": [
            "(4605) + (240668557483367167/3200000000000)*pi + (2917059564163647/3200000000000)*pi^2",
            "(6060) + (689381386488375721/5000000000000)*pi + (253997473516297/800000000000)*pi^2",
            "(24705/4) + (1192422469821139207/16000000000000)*pi + (1884196126085903/3200000000000)*pi^2"],
        "key_values.weight_moment_about_origin_N_m": [
            "(-6060) + (-689381386488375721/5000000000000)*pi + (-253997473516297/800000000000)*pi^2",
            "(4605) + (240668557483367167/3200000000000)*pi + (2917059564163647/3200000000000)*pi^2", "0"]}},
    PENDING_REL: {"sha256": "dee54d065250de0b6948934cbec2d01e29f80766fe814716e8e4f7bd44df92bd", "values": {
        "key_values.full.RS-HYD.W_total_N":
            "(3600) + (1433812448397/100000000)*pi + (1349997364443/8000000000)*pi^2",
        "key_values.full.RS-HYD.weight_moment_about_origin_N_m": [
            "(-6060) + (-7458544225740013/50000000000)*pi + (-13646806457417/40000000000)*pi^2",
            "(4605) + (2607679524516451/32000000000)*pi + (158095252138047/160000000000)*pi^2", "0"],
        "context.RS-SUS_full_W_total_N":
            "(3600) + (66155686593423/5000000000)*pi + (124534361799687/800000000000)*pi^2",
        "key_values.full.RS-WIN.generated_force_N": [
            "(200529/25) + (2457/400)*sqrt(257) + (2457/50)*pi", "0", "0"],
        "key_values.full.RS-WIN.generated_moment_about_origin_N_m": [
            "0", "(52306317/1000) + (1373463/32000)*sqrt(257) + (81081/250)*pi",
            "(-4882437/50) + (-248157/2000)*sqrt(257) + (-2457/125)*pi"],
        "key_values.full.RS-EQX.generated_force_N": [
            "(1080) + (198467059780269/50000000000)*pi + (373603085399061/8000000000000)*pi^2", "0", "0"],
        "key_values.full.RS-EQX.generated_moment_about_origin_N_m": [
            "0", "(14823/8) + (3577267409463417621/160000000000000)*pi + (5652588378257709/32000000000000)*pi^2",
            "(-1818) + (-2068144159465127163/50000000000000)*pi + (-761992420548891/8000000000000)*pi^2"],
        "key_values.full.RS-EQY.generated_force_N": [
            "0", "(1080) + (198467059780269/50000000000)*pi + (373603085399061/8000000000000)*pi^2", "0"],
        "key_values.full.RS-EQY.generated_moment_about_origin_N_m": [
            "(-14823/8) + (-3577267409463417621/160000000000000)*pi + (-5652588378257709/32000000000000)*pi^2", "0",
            "(2763/2) + (722005672450101501/32000000000000)*pi + (8751178692490941/32000000000000)*pi^2"],
        "key_values.full.RS-EQZ.generated_force_N": [
            "0", "0", "(720) + (66155686593423/25000000000)*pi + (124534361799687/4000000000000)*pi^2"],
        "key_values.full.RS-EQZ.generated_moment_about_origin_N_m": [
            "(1212) + (689381386488375721/25000000000000)*pi + (253997473516297/4000000000000)*pi^2",
            "(-921) + (-240668557483367167/16000000000000)*pi + (-2917059564163647/16000000000000)*pi^2", "0"]}},
    ARRANGEMENT_REL: {"sha256": "93e0d5d61dee6b515a25f2278a7f833a3be6714a59c81fa3b4496bbb1a21e812", "values": {
        "key_values.operating.W_total_N":
            "(3600) + (66155686593423/5000000000)*pi + (124534361799687/800000000000)*pi^2",
        "key_values.operating.weight_resultant_N":
            ["0", "0", "(-3600) + (-66155686593423/5000000000)*pi + (-124534361799687/800000000000)*pi^2"],
        "key_values.operating.weight_first_moment_N_m":
            ["(4605) + (240668557483367167/3200000000000)*pi + (2917059564163647/3200000000000)*pi^2", "(6060) + (689381386488375721/5000000000000)*pi + (253997473516297/800000000000)*pi^2", "(24705/4) + (1192422469821139207/16000000000000)*pi + (1884196126085903/3200000000000)*pi^2"],
        "key_values.operating.weight_moment_about_origin_N_m":
            ["(-6060) + (-689381386488375721/5000000000000)*pi + (-253997473516297/800000000000)*pi^2", "(4605) + (240668557483367167/3200000000000)*pi + (2917059564163647/3200000000000)*pi^2", "0"],
        "key_values.operating.reaction_moment_about_origin_N_m":
            ["(6060) + (689381386488375721/5000000000000)*pi + (253997473516297/800000000000)*pi^2", "(-4605) + (-240668557483367167/3200000000000)*pi + (-2917059564163647/3200000000000)*pi^2", "0"],
        "key_values.RS-HYD.W_total_N":
            "(3600) + (1433812448397/100000000)*pi + (1349997364443/8000000000)*pi^2",
        "key_values.RS-HYD.weight_resultant_N":
            ["0", "0", "(-3600) + (-1433812448397/100000000)*pi + (-1349997364443/8000000000)*pi^2"],
        "key_values.RS-HYD.weight_first_moment_N_m":
            ["(4605) + (2607679524516451/32000000000)*pi + (158095252138047/160000000000)*pi^2", "(6060) + (7458544225740013/50000000000)*pi + (13646806457417/40000000000)*pi^2", "(24705/4) + (12922499293129531/160000000000)*pi + (20436746160131/32000000000)*pi^2"],
        "key_values.RS-HYD.weight_moment_about_origin_N_m":
            ["(-6060) + (-7458544225740013/50000000000)*pi + (-13646806457417/40000000000)*pi^2", "(4605) + (2607679524516451/32000000000)*pi + (158095252138047/160000000000)*pi^2", "0"],
        "key_values.RS-HYD.reaction_moment_about_origin_N_m":
            ["(6060) + (7458544225740013/50000000000)*pi + (13646806457417/40000000000)*pi^2", "(-4605) + (-2607679524516451/32000000000)*pi + (-158095252138047/160000000000)*pi^2", "0"]}},
}
HELD = {"load:RS-HYD": {"kind": "hydrostatic", "held_supports": "springs_and_constant_effort",
                        "held_support_refs": ["support:RS-VS1", "support:RS-VS2", "support:RS-CE1"]}}
COMPONENTS = ("RS-F1", "RS-V1", "RS-F2", "RS-R1")
# §5.1 RS-EJ1's effective area (m^2); §8 the operating pressure and §8.3 the test pressure (kPa), each case's regions'.
JOINT_EFFECTIVE_AREA_M2 = F("0.0490")
OPERATING_PRESSURE_KPA = F(1600)
TEST_PRESSURE_KPA = F(2600)


def member_run(first, last):
    """The members of §3.2 from `first` to `last`, in its order."""
    order = [m[0] for m in MEMBERS]
    return order[order.index(first):order.index(last) + 1]


# §7: the five regions every pressurised case carries (its members, connectors and terminals, in order). RG-1 is
# "RS-P010 … RS-P120 (14 members)", the run of §3.2 between them. RS-P180, the replaced span (§5.1), is in none; RS-EJ1
# spans RS-180 to RS-190 in its place (§5.1).
REGIONS = {
    "RG-1": (member_run("RS-P010", "RS-P120"), [], ("RS-010", "RS-130")),
    "RG-2": (["RS-P210", "RS-P220", "RS-P225", "RS-P230"], [], ("RS-130", "RS-230")),
    "RG-3": (["RS-P130", "RS-P140"], [], ("RS-130", "RS-150")),
    "RG-R": (["RS-P150"], [], ("RS-150", "RS-160")),
    "RG-4": (["RS-P160", "RS-P170", "RS-P190", "RS-P200"], ["RS-EJ1"], ("RS-160", "RS-210")),
}
CONNECTOR_ENDS = {"RS-EJ1": ("RS-180", "RS-190")}

CROSS = []


def cross_check(label, agrees):
    CROSS.append({"check": label, "agrees": bool(agrees)})


# ============================================================================ geometry and mass
def P(node):
    return tuple(F(v) for v in NODES[node])


def vsub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def vadd(a, b):
    return tuple(x + y for x, y in zip(a, b))


def vmul(q, a):
    return tuple(q * x for x in a)


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


MEMBER = {m[0]: m for m in MEMBERS}


def section_mass(sid, contents=None):
    """Mass per length over pi (kg/m) by constituent, its total and a second factored form; `contents` replaces the
    section's contents density (the test contents)."""
    od, wall, mill, ca, ti, rho_i, rho_c = (F(v) for v in SECTIONS[sid])
    rho_c = rho_c if contents is None else contents
    d, t, cm, ca, ti = od / 1000, wall / 1000, mill / 1000, ca / 1000, ti / 1000
    r = d / 2
    parts = {"metal": RHO_M * (r * r - (r - t) ** 2), "contents": rho_c * (r - ((t - cm) - ca)) ** 2,
             "insulation": rho_i * ((r + ti) ** 2 - r * r)}
    alt = RHO_M * t * (d - t) + rho_c * (d / 2 - t + cm + ca) ** 2 + rho_i * ti * (d + ti)
    return parts, sum(parts.values()), alt


def member_weight(pid, contents=None):
    """(weight, first moment vector, length text, kind) of a weighted member, as X values."""
    _, a_id, b_id, sid = MEMBER[pid]
    a, b = P(a_id), P(b_id)
    q = section_mass(sid, contents)[1] * G  # N/m over pi
    if pid in ARCS:
        _, corner, radius = ARCS[pid]
        c, R = tuple(F(v) for v in corner), F(radius)
        centre = vsub(vadd(a, b), c)
        e1, e2 = vsub(a, centre), vsub(b, centre)
        weight = X.q(q * R / 2, 2)  # q * pi times R * pi / 2
        moment = [X.q(q * R * centre[i] / 2, 2) + X.q(q * R * (e1[i] + e2[i]), 1) for i in range(3)]
        return weight, moment, f"({R})*pi/2", "arc"
    l2 = dot(vsub(b, a), vsub(b, a))
    c, n = squarefree(l2)
    weight = X.q(q * c, 1, n)
    mid = vmul(F(1, 2), vadd(a, b))
    return weight, [weight.scale(mid[i]) for i in range(3)], str(c) if n == 1 else f"({c})*sqrt({n})", "straight"


def component_position(cid):
    pipe, node, _, offset = RIGID[cid]
    _, a, b, _ = MEMBER[pipe]
    midpoint = vmul(F(1, 2), vadd(P(a), P(b)))
    return vadd(midpoint, tuple(F(v) for v in offset)), node


def system_weight(contents=None):
    """(W, S, member rows, component rows) with the sections' contents, or `contents` in their place."""
    mapped = {RIGID[c][0]: c for c in COMPONENTS}
    total, first, members, comps = X(), [X(), X(), X()], [], []
    for pid, *_ in MEMBERS:
        if pid == REPLACED_SPAN:
            members.append({"member": pid, "carries": "no distributed weight",
                            "reason": "replaced span of RS-EJ1 (spec §5.1)"})
            continue
        if pid in mapped:
            members.append({"member": pid, "carries": "no distributed weight", "by": f"component:{mapped[pid]}",
                            "reason": "rigid-family component weight replaces the member's distributed weight"})
            continue
        weight, moment, length_text, kind = member_weight(pid, contents)
        total = total + weight
        first = [first[i] + moment[i] for i in range(3)]
        members.append({"member": pid, "section": f"section:RS-{MEMBER[pid][3]}", "kind": kind,
                        "length_m": length_text, "weight_N": weight.record(), "first_moment_N_m": vrec(moment)})
    for cid in COMPONENTS:
        position, node = component_position(cid)
        w = F(RIGID[cid][2])
        weight = X.q(w)
        total = total + weight
        moment = [X.q(w * position[i]) for i in range(3)]
        first = [first[i] + moment[i] for i in range(3)]
        cog = vsub(position, P(node))
        comps.append({"component": f"component:{cid}", "node": f"node:{node}",
                      "replaces_member": f"pipe:{RIGID[cid][0]}", "weight_N": weight.record(),
                      "position_m": [str(v) for v in position],
                      "center_of_gravity_from_node_m": [str(v) for v in cog],
                      "first_moment_N_m": vrec(moment)})
    return total, first, members, comps


def weight_moment(first):
    """sum of r x (0, 0, -W_i) = (-S_y, S_x, 0)."""
    return [-first[1], first[0], X()]


def key_values(w, first):
    m_w = weight_moment(first)
    return {"W_total_N": w.record(), "weight_resultant_N": vrec([X(), X(), -w]),
            "weight_first_moment_N_m": vrec(first), "weight_moment_about_origin_N_m": vrec(m_w),
            "reaction_moment_about_origin_N_m": vrec([-x for x in m_w])}


def sibling(rel, key):
    """A transcribed sibling value (SIBLINGS) as X, or a list of X."""
    value = SIBLINGS[rel]["values"][key]
    return [parse_exact(v) for v in value] if isinstance(value, list) else parse_exact(value)


def member_geometry(pid):
    """(length, integral of r ds) of a member, as X values: a straight member L and L * midpoint; a 90-degree arc
    R * pi / 2 and R * [(pi/2) C + e1 + e2]."""
    _, a_id, b_id, _ = MEMBER[pid]
    a, b = P(a_id), P(b_id)
    if pid in ARCS:
        _, corner, radius = ARCS[pid]
        c, R = tuple(F(v) for v in corner), F(radius)
        centre = vsub(vadd(a, b), c)
        e1, e2 = vsub(a, centre), vsub(b, centre)
        return X.q(R / 2, 1), [X.q(R * centre[i] / 2, 1) + X.q(R * (e1[i] + e2[i])) for i in range(3)]
    c, n = squarefree(dot(vsub(b, a), vsub(b, a)))
    length = X.q(c, 0, n)
    mid = vmul(F(1, 2), vadd(a, b))
    return length, [length.scale(mid[i]) for i in range(3)]


def wrench(force_axis, per_length, rds, length):
    """Force and moment about the origin of a load per length along the global axis `force_axis` over a member of
    `length` with first moment of length `rds`: F = q L e, M = (integral r ds) x q e."""
    e = [F(0), F(0), F(0)]
    e[force_axis] = F(1)
    force = [length * per_length if e[i] else X() for i in range(3)]
    q_rds = [x * per_length for x in rds]
    moment = [q_rds[1].scale(e[2]) - q_rds[2].scale(e[1]), q_rds[2].scale(e[0]) - q_rds[0].scale(e[2]),
              q_rds[0].scale(e[1]) - q_rds[1].scale(e[0])]
    return force, moment


def add3(a, b):
    return [a[i] + b[i] for i in range(3)]


# ============================================================================ the derivation
def build():
    CROSS.clear()
    # Sections, with the sections' contents and with the test contents.
    section_rows = []
    for sid in SECTIONS:
        parts, total, alt = section_mass(sid)
        tparts, ttotal, talt = section_mass(sid, TEST_CONTENTS)
        cross_check(f"RS-{sid}: mass per length over pi in a second factored form, both contents", total == alt
                    and ttotal == talt)
        cross_check(f"RS-{sid}: the test contents change the contents constituent only, by 1000/820",
                    tparts["metal"] == parts["metal"] and tparts["insulation"] == parts["insulation"]
                    and tparts["contents"] * F(SECTIONS[sid][6]) == parts["contents"] * TEST_CONTENTS)
        section_rows.append({"section": f"section:RS-{sid}",
                             "mass_per_length_kg_m": {**{k: X.q(v, 1).record() for k, v in parts.items()},
                                                      "total": X.q(total, 1).record()},
                             "test_contents_mass_per_length_kg_m": {"contents": X.q(tparts["contents"], 1).record(),
                                                                    "total": X.q(ttotal, 1).record()},
                             "weight_per_length_N_m": X.q(total * G, 1).record(),
                             "test_weight_per_length_N_m": X.q(ttotal * G, 1).record()})

    # The realized bends (§3.1 corners, §5 radii): 90-degree arcs between their tangent nodes.
    for pid, (bend, corner, radius) in ARCS.items():
        a, b = P(MEMBER[pid][1]), P(MEMBER[pid][2])
        c, R = tuple(F(v) for v in corner), F(radius)
        centre = vsub(vadd(a, b), c)
        e1, e2 = vsub(a, centre), vsub(b, centre)
        ok = (dot(vsub(a, c), vsub(a, c)) == R * R and dot(vsub(b, c), vsub(b, c)) == R * R
              and dot(vsub(a, c), vsub(b, c)) == 0 and dot(e1, e1) == R * R and dot(e2, e2) == R * R
              and dot(e1, e2) == 0)
        cross_check(f"{bend} ({pid}): tangent nodes R from the specified corner on perpendicular legs, the arc "
                    "centre R from both", ok)

    # The two weights.
    w_op, s_op, members, comps = system_weight()
    w_hyd, s_hyd, members_hyd, _ = system_weight(TEST_CONTENTS)
    cross_check("the operating weight carries no sqrt(257) term: RS-P150 carries no distributed weight",
                all(n == 1 for (_, n) in w_op.t) and all(n == 1 for (_, n) in w_hyd.t))
    # A second route for each total: per-section length sums times weight per length, plus component weights.
    weighted = {m["member"] for m in members if "weight_N" in m}
    for label, contents, total in (("operating", None, w_op), ("RS-HYD", TEST_CONTENTS, w_hyd)):
        alt = X()
        for sid in SECTIONS:
            lengths = X()
            for pid, a_id, b_id, s in MEMBERS:
                if s == sid and pid in weighted:
                    if pid in ARCS:
                        lengths = lengths + X.q(F(ARCS[pid][2]) / 2, 1)  # R * pi / 2
                    else:
                        d = vsub(P(b_id), P(a_id))
                        c, n = squarefree(dot(d, d))
                        lengths = lengths + X.q(c, 0, n)
            alt = alt + lengths * X.q(section_mass(sid, contents)[1] * G, 1)
        alt = alt + X.q(sum(F(RIGID[c][2]) for c in COMPONENTS))
        cross_check(f"{label} W again as per-section length sums times weight per length, plus component weights",
                    alt == total)
    # RS-HYD's weight exceeds the operating weight by the test contents' increment only: the components are unchanged.
    increment = X()
    for row in members:
        if "weight_N" in row:
            w_test, _, _, _ = member_weight(row["member"], TEST_CONTENTS)
            w_now, _, _, _ = member_weight(row["member"])
            increment = increment + (w_test - w_now)
    cross_check("RS-HYD W equals the operating W plus the contents increment (1000 - 820) kg/m^3 over the weighted "
                "members; the components' weights are unchanged", w_hyd == w_op + increment)

    # The transcribed frozen sibling values, compared exactly.
    cross_check(f"operating W recomputed here equals {R1CE_REL} W_total_N exactly",
                sibling(R1CE_REL, "key_values.W_total_N") == w_op)
    cross_check(f"operating first moment recomputed here equals {R1CE_REL} exactly",
                all(x == s_op[i] for i, x in enumerate(sibling(R1CE_REL, "key_values.weight_first_moment_N_m"))))
    cross_check(f"operating weight moment about the origin equals {R1CE_REL} exactly",
                sibling(R1CE_REL, "key_values.weight_moment_about_origin_N_m") == weight_moment(s_op))
    cross_check(f"RS-HYD W recomputed here equals {PENDING_REL} full-system RS-HYD W_total exactly",
                sibling(PENDING_REL, "key_values.full.RS-HYD.W_total_N") == w_hyd)
    cross_check(f"RS-HYD weight moment about the origin equals {PENDING_REL} full-system value exactly",
                sibling(PENDING_REL, "key_values.full.RS-HYD.weight_moment_about_origin_N_m") == weight_moment(s_hyd))
    cross_check(f"operating W equals {PENDING_REL}'s RS-SUS full-system context W_total exactly",
                sibling(PENDING_REL, "context.RS-SUS_full_W_total_N") == w_op)
    for contents, w, s_ in (("operating", w_op, s_op), ("RS-HYD", w_hyd, s_hyd)):
        mine = key_values(w, s_)
        cross_check(f"every key value with the {contents} contents (W_total, weight resultant, first moment, weight "
                    f"moment and reaction moment about the origin) equals the frozen predecessor {ARRANGEMENT_REL}'s "
                    "exactly: the added supports carry no mass",
                    all((sibling(ARRANGEMENT_REL, f"key_values.{contents}.{k}")
                         == ([parse_exact(r["exact"]) for r in v] if isinstance(v, list) else parse_exact(v["exact"])))
                        for k, v in mine.items()))

    # The generated occasional loads (§8.1) and each case's reaction resultant.
    mapped = {RIGID[c][0] for c in COMPONENTS}
    occasional = {}
    wind_force, wind_moment, wind_rows = [X(), X(), X()], [X(), X(), X()], []
    for pid in WIND_EXPOSED:
        od, _, _, _, ti, _, _ = (F(v) for v in SECTIONS[MEMBER[pid][3]])
        q = WIND_PRESSURE_PA * WIND_SHAPE_FACTOR * (od + 2 * ti) / 1000
        length, rds = member_geometry(pid)
        f, m = wrench(WIND_AXIS, X.q(q), rds, length)
        wind_force, wind_moment = add3(wind_force, f), add3(wind_moment, m)
        wind_rows.append({"member": f"pipe:{pid}", "per_length_N_m": str(q), "force_N": vrec(f)})
    occasional["load:RS-WIN"] = (wind_force, wind_moment, wind_rows)
    for case, (axis, factor) in SEISMIC.items():
        force, moment, rows = [X(), X(), X()], [X(), X(), X()], []
        for pid, *_ in MEMBERS:
            if pid == REPLACED_SPAN or pid in mapped:
                continue
            per_length = X.q(factor * SEISMIC_GRAVITY * section_mass(MEMBER[pid][3])[1], 1)  # mu carries pi
            length, rds = member_geometry(pid)
            f, m = wrench(axis, per_length, rds, length)
            force, moment = add3(force, f), add3(moment, m)
        for cid in COMPONENTS:
            position, _ = component_position(cid)
            value = factor * F(RIGID[cid][2])
            f = [X.q(value) if i == axis else X() for i in range(3)]
            m = [X.q(c) for c in cross(position, tuple(value if i == axis else F(0) for i in range(3)))]
            force, moment = add3(force, f), add3(moment, m)
            rows.append({"component": f"component:{cid}", "force_N": str(value), "at_m": [str(v) for v in position]})
        occasional[case] = (force, moment, rows)
        # A second route: a times the seismic weight along the axis, F = a W e, M = a (S x e) (§9.2 EQ-6 with the
        # seismic gravity equal to the weight case's).
        e = [F(0), F(0), F(0)]
        e[axis] = F(1)
        alt_force = [w_op.scale(factor * e[i]) for i in range(3)]
        sf = [x.scale(factor) for x in s_op]
        alt_moment = [sf[1].scale(e[2]) - sf[2].scale(e[1]), sf[2].scale(e[0]) - sf[0].scale(e[2]),
                      sf[0].scale(e[1]) - sf[1].scale(e[0])]
        cross_check(f"{case}: the seismic load equals a W e and a (S x e), with S the operating first moment",
                    force == alt_force and moment == alt_moment)
    for case, (force, moment, _) in occasional.items():
        name = case.removeprefix("load:")
        cross_check(f"{case}: the generated force equals {PENDING_REL} key_values.full.{name} exactly",
                    sibling(PENDING_REL, f"key_values.full.{name}.generated_force_N") == force)
        cross_check(f"{case}: the generated moment about the origin equals {PENDING_REL} key_values.full.{name} "
                    "exactly", sibling(PENDING_REL, f"key_values.full.{name}.generated_moment_about_origin_N_m")
                    == moment)
    weight_force_op, weight_force_hyd = [X(), X(), -w_op], [X(), X(), -w_hyd]
    resultants, support_x = {}, {}
    for case in (*OPERATING_CASES, TEST_CASE):
        applied_f = weight_force_hyd if case == TEST_CASE else weight_force_op
        applied_m = weight_moment(s_hyd if case == TEST_CASE else s_op)
        if case in occasional:
            applied_f, applied_m = add3(applied_f, occasional[case][0]), add3(applied_m, occasional[case][1])
        support_x[case] = ([-x for x in applied_f], [-x for x in applied_m])
        resultants[case] = {"applied_force_N": vrec(applied_f), "applied_moment_about_origin_N_m": vrec(applied_m),
                            "support_action_force_N": vrec([-x for x in applied_f]),
                            "support_action_moment_about_origin_N_m": vrec([-x for x in applied_m])}
    eq6 = {combination: {"minuend": case, "subtrahend": "load:RS-SUS",
                         "support_action_force_N": vrec([-x for x in occasional[case][0]]),
                         "support_action_moment_about_origin_N_m": vrec([-x for x in occasional[case][1]])}
           for combination, case in EQ6.items()}
    cross_check("each EQ-6 difference, force and moment about the origin, equals the minuend's support action "
                "resultant less RS-SUS's, exactly",
                all(parse_exact(eq6[c][field][i]["exact"])
                    == parse_exact(resultants[k][field][i]["exact"])
                    - parse_exact(resultants["load:RS-SUS"][field][i]["exact"])
                    for c, k in EQ6.items() for i in range(3)
                    for field in ("support_action_force_N", "support_action_moment_about_origin_N_m")))
    cross_check("the wind is normal to every exposed member: each lies in the plane X = 6 m",
                all(P(MEMBER[p][1])[0] == P(MEMBER[p][2])[0] == 6 for p in WIND_EXPOSED))

    # RS-CE1's action and the support bookkeeping.
    ce_force = vmul(CE1["constant_load_N"], CE1["direction"])
    ce_moment = cross(P(CE1["node"]), ce_force)
    cross_check("RS-CE1's moment about the origin: r x F = (102300, -55800, 0) N*m for 9300 N +Z at (6, 11, 7) m",
                ce_moment == (F(102300), F(-55800), F(0)))
    m_op = weight_moment(s_op)
    others_moment = [-m_op[i] - X.q(ce_moment[i]) for i in range(3)]
    # The supports other than RS-CE1, in each case that does not hold it: the case's support action resultant less
    # RS-CE1's action. In the four cases without an occasional load this is W - 9300 N and the predecessor's moment.
    others = {}
    for case in OPERATING_CASES:
        f, m = support_x[case]
        others[case] = ([f[i] - X.q(ce_force[i]) for i in range(3)], [m[i] - X.q(ce_moment[i]) for i in range(3)])
    cross_check("in RS-SUS, RS-OPE, RS-SAM and RS-OPE-REF the other supports carry W - 9300 N along Z, nothing "
                "horizontally, and minus the weight moment less RS-CE1's moment, exactly",
                all(others[c][0] == [X(), X(), w_op - X.q(CE1["constant_load_N"])] and others[c][1] == others_moment
                    for c in EQ12_OPERATING_CASES))
    earlier_force = (F(0), F(0), CE1_EARLIER["constant_load_N"])
    earlier_moment = cross(P(CE1_EARLIER["node"]), earlier_force)

    # Negative controls: the bookkeeping errors in the threat model, each a definite value a correct solve misses.
    p150_w, _, _, _ = member_weight("RS-P150")
    p150_hyd, _, _, _ = member_weight("RS-P150", TEST_CONTENTS)
    negative = {
        "R1_added_and_RS-P150_kept": {"what": "RS-R1's 300 N added without removing RS-P150's distributed weight "
                                              "(double-counted body weight), operating contents",
                                      "W_N": (w_op + p150_w).record()},
        "R1_omitted": {"what": "RS-P150 a plain member with its distributed weight and no RS-R1, operating contents",
                       "W_N": (w_op + p150_w - X.q(300)).record()},
        "CE1_counted_twice": {"what": "RS-CE1's 9300 N counted both as its support action and again as an applied "
                                      "load in the vertical sum", "sum_Fz_N": (w_op + X.q(9300)).record()},
        "CE1_omitted_from_the_sum": {"what": "the vertical sum over every support but RS-CE1 taken as EQ-1's",
                                     "sum_Fz_N": (w_op - X.q(9300)).record()},
        "HYD_with_operating_contents": {"what": "RS-HYD weighed with the sections' contents in place of the test "
                                                "contents", "case": TEST_CASE, "W_N": w_op.record()},
        "HYD_test_contents_added_beside_operating": {"what": "RS-HYD's test contents added beside the sections' "
                                                             "contents rather than in place of them",
                                                     "case": TEST_CASE,
                                                     "W_N": (w_hyd + (w_op - system_weight(F(0))[0])).record()},
        "HYD_CE1_force_kept_although_held": {"what": "RS-CE1's 9300 N counted as an applied load in RS-HYD, where it "
                                                     "is held", "case": TEST_CASE,
                                             "sum_Fz_N": (w_hyd + X.q(9300)).record()},
        "HYD_R1_omitted": {"what": "RS-HYD with RS-P150 a plain member and no RS-R1", "case": TEST_CASE,
                           "W_N": (w_hyd + p150_hyd - X.q(300)).record()},
    }
    for label, value in negative.items():
        v = value.get("W_N") or value["sum_Fz_N"]
        target = w_hyd if value.get("case") == TEST_CASE else w_op
        cross_check(f"negative control {label} differs from its case's W by more than 1e-6 relative",
                    abs(v["value"] - target.record()["value"]) > 1e-6 * target.record()["value"])
    moment_controls = {
        "CE1_at_its_earlier_node_and_load": {
            "what": "RS-CE1 at RS-100 with 9000 N, as reference_system_r1_ce records it: its moment about the origin",
            "moment_about_origin_N_m": [str(v) for v in earlier_moment]},
    }
    cross_check("RS-CE1's moment about the origin differs from its earlier record's (RS-100, 9000 N) in X and Y",
                ce_moment[0] != earlier_moment[0] and ce_moment[1] != earlier_moment[1])

    # RS-EJ1's joint pressure force pAe in each case, from the case's region pressure (Pa) and the effective area.
    pressures = {**{case: OPERATING_PRESSURE_KPA for case in OPERATING_CASES}, TEST_CASE: TEST_PRESSURE_KPA}
    joint = {case: {"pressure_Pa": str(kpa * 1000), "effective_area_m2": str(JOINT_EFFECTIVE_AREA_M2),
                    "joint_pressure_force_N": str(kpa * 1000 * JOINT_EFFECTIVE_AREA_M2)} for case, kpa in pressures.items()}
    cross_check("RS-EJ1's pAe is 78400 N at 1600 kPa and 127400 N at 2600 kPa over 0.0490 m^2",
                F(joint["load:RS-SUS"]["joint_pressure_force_N"]) == 78400
                and F(joint[TEST_CASE]["joint_pressure_force_N"]) == 127400)
    joint_negative = {"HYD_at_the_operating_pressure": {
        "what": "RS-HYD's regions at the operating pressure 1600 kPa in place of the test pressure", "case": TEST_CASE,
        "joint_pressure_force_N": str(OPERATING_PRESSURE_KPA * 1000 * JOINT_EFFECTIVE_AREA_M2)}}
    cross_check("negative control HYD_at_the_operating_pressure differs from RS-HYD's pAe",
                F(joint_negative["HYD_at_the_operating_pressure"]["joint_pressure_force_N"])
                != F(joint[TEST_CASE]["joint_pressure_force_N"]))

    # Each case's pressure on every member §7 puts in a region: the bore radial stress is minus the internal pressure,
    # the outer surface's is zero (internal differential, zero external pressure). RS-P180 is in no region.
    in_regions = [p for members_of, _, _ in REGIONS.values() for p in members_of]
    cross_check("§7's regions are disjoint and, with the replaced span RS-P180, hold every member of §3.2 once",
                len(in_regions) == len(set(in_regions))
                and sorted(in_regions + [REPLACED_SPAN]) == sorted(m[0] for m in MEMBERS))
    cross_check("RG-1 holds 14 members, the arcs RS-P065 and RS-P085 and the flange and valve members among them",
                len(REGIONS["RG-1"][0]) == 14
                and {"RS-P020", "RS-P030", "RS-P040", "RS-P065", "RS-P085"} <= set(REGIONS["RG-1"][0]))

    def chain(members_of, connectors, terminals):
        edges = [MEMBER[p][1:3] for p in members_of] + [CONNECTOR_ENDS[c] for c in connectors]
        degree = {}
        for a, b in edges:
            degree[a] = degree.get(a, 0) + 1
            degree[b] = degree.get(b, 0) + 1
        ends = sorted(n for n, d in degree.items() if d == 1)
        return ends == sorted(terminals) and all(d in (1, 2) for d in degree.values()) and len(degree) == len(edges) + 1

    cross_check("each region's members (RG-4's with RS-EJ1 in RS-P180's place) form one run between its two terminals",
                all(chain(*region) for region in REGIONS.values()))
    region_records = {rg: {"members": [f"pipe:{p}" for p in members_of],
                           "connectors": [f"component:{c}" for c in connectors],
                           "terminals": [f"node:{n}" for n in terminals]}
                      for rg, (members_of, connectors, terminals) in REGIONS.items()}
    arcs_in_regions = sorted(f"pipe:{p}" for p in in_regions if p in ARCS)
    evidence_cases = {case: {"pressure_Pa": str(kpa * 1000), "bore_radial_stress_Pa": str(-kpa * 1000),
                             "outer_radial_stress_Pa": "0"} for case, kpa in pressures.items()}
    truncated = member_run("RS-P010", "RS-P050")
    pressure_evidence = {
        "regions": region_records,
        "outside_regions": [f"pipe:{REPLACED_SPAN}"],
        "published_as": {
            "straight": {"kind": "pipe_lame_radial_stress_v2", "bore": "lame_inner_radial_stress",
                         "outer": "lame_outer_radial_stress"},
            "arc": {"kind": "pipe_toroidal_radial_surface_stress_v1", "bore": "toroidal_inner_radial_stress",
                    "outer": "toroidal_outer_radial_stress", "members": arcs_in_regions},
        },
        "cases": evidence_cases,
        "rule": "in every case each member that §7 puts in a region publishes its radial stress at the bore as minus "
                "the case's region pressure and at the outer surface as zero (internal differential, zero external "
                "pressure: the traction boundary conditions, exact, an input identity); a straight member, the "
                "component-mapped ones included, publishes it as the Lame row, a realized arc as the toroidal row; a "
                "member outside the regions publishes no pressure row",
        "negative_controls": {"RG-1_from_RS-060": {
            "what": "RG-1 starting at RS-060, so that its first five members are in no region",
            "members_without_pressure": [f"pipe:{p}" for p in truncated]}},
    }
    cross_check("negative control RG-1_from_RS-060 leaves five members of RG-1 without pressure",
                len(truncated) == 5 and set(truncated) < set(REGIONS["RG-1"][0]))

    # Each weighted member's generated self-weight per length along global Z (gravity -Z), with the sections' contents
    # and with the test contents, and each rigid-family component's weight force and its moment about its node.
    def applied(pid, contents=None):
        return X.q(-section_mass(MEMBER[pid][3], contents)[1] * G, 1)

    per_member = {f"pipe:{m['member']}": {"kind": m["kind"], "section": m["section"],
                                          "operating_N_per_m": applied(m["member"]).record(),
                                          "test_N_per_m": applied(m["member"], TEST_CONTENTS).record()}
                  for m in members if "weight_N" in m}
    for m in members:
        if "weight_N" in m:
            cross_check_label = f"{m['member']}: weight per length times length is the member's weight, both contents"
            for contents, rows in ((None, members), (TEST_CONTENTS, members_hyd)):
                row = next(r for r in rows if r["member"] == m["member"])
                weight = parse_exact(row["weight_N"]["exact"])
                per_length = applied(m["member"], contents)
                if m["kind"] == "arc":
                    _, _, radius = ARCS[m["member"]]
                    agrees = per_length * X.q(-F(radius) / 2, 1) == weight
                else:
                    a, b = P(MEMBER[m["member"]][1]), P(MEMBER[m["member"]][2])
                    c, n = squarefree(dot(vsub(b, a), vsub(b, a)))
                    agrees = per_length * X.q(-c, 0, n) == weight
                cross_check(cross_check_label + (" (test)" if contents else " (operating)"), agrees)
    component_loads = {}
    for comp in comps:
        weight = F(comp["weight_N"]["exact"].strip("()"))
        cog = [F(v) for v in comp["center_of_gravity_from_node_m"]]
        moment = (-cog[1] * weight, cog[0] * weight, F(0))  # cog x (0, 0, -W)
        component_loads[comp["component"]] = {"node": comp["node"], "force_global_z_N": str(-weight),
                                              "moment_about_node_N_m": [str(v) for v in moment]}
    increment = TEST_CONTENTS - F(SECTIONS["S270"][6])
    swapped = {"pipe:RS-P070": applied("RS-P070", F(SECTIONS["S270"][6])).record(),
               "pipe:RS-P080": applied("RS-P080", TEST_CONTENTS + increment).record()}
    cross_check("negative control RS-HYD_P070_operating_P080_doubled moves neither W nor the weight moment: two "
                "equal-length vertical S270 members on one line of action",
                MEMBER["RS-P070"][3] == MEMBER["RS-P080"][3] == "S270"
                and P("RS-075")[:2] == P("RS-080")[:2] == P("RS-090")[:2]
                and dot(vsub(P("RS-080"), P("RS-075")), vsub(P("RS-080"), P("RS-075")))
                == dot(vsub(P("RS-090"), P("RS-080")), vsub(P("RS-090"), P("RS-080"))))
    self_weight = {
        "members": per_member,
        "components": component_loads,
        "cases": {"operating_N_per_m": list(OPERATING_CASES), "test_N_per_m": [TEST_CASE]},
        "rule": "in every case each weighted member carries one generated line load along global Z, the section's mass "
                "per length (metal, contents over the reduced bore, insulation) times gravity, -9.80665 m/s^2; "
                "operating_N_per_m carries the sections' 820 kg/m^3, the weight of every case but RS-HYD, and "
                "test_N_per_m the test contents, 1000 kg/m^3, which the solve takes into RS-HYD's weight in place of "
                "the sections' contents; each rigid-family "
                "component carries its entered weight along -Z at its node and the moment of that weight at its "
                "centre of gravity about the node; RS-P180 carries none",
        "negative_controls": {"RS-HYD_P070_operating_P080_doubled": {
            "what": "in RS-HYD, RS-P070 with the sections' contents and RS-P080 with twice the test contents' "
                    "increment: W and the weight moment do not move, each member's weight does",
            "case": TEST_CASE, "members_N_per_m": swapped}},
    }

    weighted_lines = sorted(m["member"] for m in members if "weight_N" in m)
    inventory = {
        "per_case": {"line_loads": len(weighted_lines), "component_forces": len(COMPONENTS),
                     "component_moments": 4, "total": len(weighted_lines) + len(COMPONENTS) + 4},
        "cases": [*OPERATING_CASES, TEST_CASE],
        "weighted_members": [f"pipe:{m}" for m in weighted_lines],
        "rule": "one line load per weighted member; per rigid-family component one force along -Z and one moment (the "
                "one nonzero component of r x F, r the entered CoG vector from its node); RS-HYD's generated weight "
                "has the same shape, its contents taken by the solve from the test condition",
    }
    cross_check("each rigid-family component's centre of gravity is off its node in exactly one horizontal axis, so "
                "its weight wrench has one nonzero moment component",
                all(sum(1 for v in c["center_of_gravity_from_node_m"][:2] if F(v) != 0) == 1 for c in comps))
    ce = {
        "support": CE1["support"], "node": f"node:{CE1['node']}", "dof": CE1["dof"],
        "constant_load_N": str(CE1["constant_load_N"]),
        "cases": list(OPERATING_CASES),
        "held_in": [TEST_CASE],
        "applied_load_N": str(CE1["constant_load_N"]),
        "support_action_on_pipe_N": [str(v) for v in ce_force],
        "support_action_moment_about_node_N_m": ["0", "0", "0"],
        "support_action_moment_about_origin_N_m": [str(v) for v in ce_moment],
        "other_supports": {case: {"force_N": vrec(f), "reaction_moment_about_origin_N_m": vrec(m)}
                           for case, (f, m) in others.items()},
        "rule": "RS-CE1 is consumed (DEC-049): in every case that does not hold it, its applied-load row and its "
                "published support action Fz each state the entered 9300 N and its other five components are zero; it "
                "is one support among all, counted once, and adds no load. other_supports[case] is, for each of those "
                "cases, the support action resultant of every other support: the case's resultant (case_resultants) "
                "less RS-CE1's action; in RS-SUS, RS-OPE, RS-SAM and RS-OPE-REF it is W - 9300 N along Z and the "
                "weight moment's negative less RS-CE1's moment. RS-HYD holds it (spec §8.3): no constant force acts, "
                "and its reaction is one support's among all",
    }
    return {"operating": key_values(w_op, s_op), "test": key_values(w_hyd, s_hyd), "ce": ce,
            "joint": {"component": "component:RS-EJ1", "published_as": "connector_pressure_force_v1, component pe_x",
                      "rule": "the joint pressure force pAe: the case's region pressure (internal differential, zero "
                              "external) times the effective area of spec §5.1; exact, an input identity",
                      "cases": joint, "negative_controls": joint_negative},
            "pressure_evidence": pressure_evidence,
            "self_weight": self_weight,
            "inventory": inventory, "negative": negative, "moment_controls": moment_controls,
            "sections": section_rows, "members": members, "members_test": members_hyd, "components": comps,
            "siblings": {rel: {"sha256": entry["sha256"], "compared": sorted(entry["values"])}
                         for rel, entry in SIBLINGS.items()},
            "occasional": {case: {"generated_force_N": vrec(f), "generated_moment_about_origin_N_m": vrec(m),
                                  "parts": rows} for case, (f, m, rows) in occasional.items()},
            "resultants": resultants, "eq6": eq6}


def document(result):
    return {
        "document": "swbpipe.reference_system_full_references",
        "status": "candidate frozen references; derived and cross-checked by the author TASK, not yet independently "
                  "refuted",
        "successor_of": "validation/references/reference_system_arrangement/ (frozen; its values for RS-SUS, RS-OPE, "
                        "RS-SAM, RS-OPE-REF and RS-HYD are reproduced here exactly)",
        "specification": "DEL-09-01 (EQ-1, EQ-2, EQ-5, EQ-6; each case's reaction resultant; KR-03's RS-CE1 identity; "
                         "KR-07's held supports; KR-06's joint pressure force; the pressure of §7's regions; each "
                         "member's self-weight) on the full specified document: the arrangement of §6 with RS-FR1, "
                         "RS-G1 and RS-FR1V one-way, and the cases of §8.1 with RS-WIN, RS-EQX, RS-EQY and RS-EQZ",
        "inputs": "the specification's statements (§3.1, §3.2, §4.2, §5, §5.1, §6, §7, §8, §8.1, §8.3), transcribed in "
                  "the generator; no fixture model file, no product output and no file outside this package is read",
        "units": {"force": "N", "moment": "N*m", "length": "m", "mass_per_length": "kg/m"},
        "gravity": {"value": str(G), "unit": "m/s^2", "direction": "-Z"},
        "cases": {"operating_contents": list(OPERATING_CASES), "test_contents": [TEST_CASE],
                  "eq1_eq2": [*EQ12_OPERATING_CASES, TEST_CASE], "occasional": list(OCCASIONAL_CASES)},
        "supports": [{"support": f"support:{tag}", "node": f"node:{node}", "family": family}
                     for tag, node, family in SUPPORTS],
        "checks": {
            "EQ-1": "in RS-SUS, RS-OPE, RS-SAM and RS-OPE-REF the sum of the global Z support action components over "
                    "every support, RS-VS1, RS-VS2 and RS-CE1 included, equals key_values.operating.W_total_N; in "
                    "RS-HYD it equals key_values.RS-HYD.W_total_N",
            "EQ-2": "in the same cases, the horizontal (X, Y) resultant is zero and the support action moment "
                    "resultant about the origin (sum of r x F + M) equals that case's reaction_moment_about_origin",
            "Case resultant": "in each of the nine cases, the support action resultant force and its moment about the "
                              "origin equal case_resultants[case] (minus the case's applied weight and generated "
                              "occasional load; pressure and temperature apply no net load)",
            "EQ-5": "the RS-dSAM support action resultant force and its moment about the origin are zero; RS-CE1's "
                    "constant force is the same in RS-SAM and RS-SUS",
            "EQ-6": "the support action resultant force and its moment about the origin of RS-dWIN, RS-dEQX, RS-dEQY "
                    "and RS-dEQZ equal EQ-6[combination], minus the generated wind or seismic load",
            "KR-03 (RS-CE1)": "in every case but RS-HYD, RS-CE1's applied-load row and its published support action Fz "
                              "equal its entered constant_load, 9300 N, with Fx, Fy, Mx, My and Mz zero",
            "KR-07": "RS-HYD is a hydrostatic test case that holds the springs and the constant-effort support: "
                     "RS-VS1, RS-VS2 and RS-CE1 (held_supports), each held at zero displacement on UZ",
            "KR-06 (pAe)": "in every case RS-EJ1's published joint pressure force equals joint_pressure.cases[case], "
                           "the case's region pressure times the effective area 0.0490 m^2",
            "Self-weight per member": "each weighted member's self-weight line load equals "
                                      "self_weight_per_member.members[member]: operating_N_per_m in every case but "
                                      "RS-HYD, test_N_per_m in RS-HYD as the solve records it",
            "Pressure regions (§7)": "in every case each member in pressure_evidence.regions publishes its bore radial "
                                     "stress as pressure_evidence.cases[case].bore_radial_stress_Pa and its outer "
                                     "radial stress as zero; RS-P180 publishes no pressure row",
        },
        "criterion": "|observed - expected| <= 1e-9 * |expected|; an exactly zero expectation uses 1e-9 * zero_scale "
                     "of its family (largest nonzero magnitude of that family in the case); the RS-CE1 and KR-07 "
                     "identities are exact",
        "crosscheck": list(CROSS),
        "key_values": {"operating": result["operating"], "RS-HYD": result["test"]},
        "case_resultants": result["resultants"],
        "EQ-6": result["eq6"],
        "occasional_loads": result["occasional"],
        "siblings": result["siblings"],
        "constant_effort": result["ce"],
        "held_supports": HELD,
        "joint_pressure": result["joint"],
        "pressure_evidence": result["pressure_evidence"],
        "self_weight_per_member": result["self_weight"],
        "self_weight_inventory": result["inventory"],
        "negative_controls": result["negative"],
        "moment_controls": result["moment_controls"],
        "sections": result["sections"],
        "members": result["members"],
        "members_with_test_contents": result["members_test"],
        "components": result["components"],
    }


def dumps(obj):
    def inline(o):
        return json.dumps(o, ensure_ascii=False, separators=(", ", ": "))

    def emit(o, level):
        pad = " " * level
        if isinstance(o, dict) and ("exact" in o or "check" in o):
            return inline(o)
        if isinstance(o, dict):
            items = [f'{pad} {json.dumps(k)}: {emit(v, level + 1)}' for k, v in o.items()]
            return "{\n" + ",\n".join(items) + "\n" + pad + "}" if items else "{}"
        if isinstance(o, list) and o and all(isinstance(x, dict) for x in o):
            items = [f"{pad} {emit(v, level + 1)}" for v in o]
            return "[\n" + ",\n".join(items) + "\n" + pad + "]"
        return inline(o)
    return emit(obj, 0) + "\n"


def package_files():
    """Every committed file of the package but the two this generator writes."""
    return {str(p.relative_to(OUT)): p.read_bytes() for p in sorted(OUT.rglob("*"))
            if p.is_file() and "__pycache__" not in p.parts and str(p.relative_to(OUT)) not in WRITTEN}


def build_files():
    result = build()
    text = dumps(document(result))
    assert json.loads(text) == json.loads(json.dumps(document(result)))
    files = {"references.json": text.encode(), **package_files()}
    lines = [f"{hashlib.sha256(data).hexdigest()}  {path}" for path, data in sorted(files.items())]
    files["SHA256SUMS"] = ("\n".join(lines) + "\n").encode()
    return files, result


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    files, result = build_files()
    bad = [c for c in CROSS if not c["agrees"]]
    print(f"cross-checks: {len(CROSS)} recorded, {len(bad)} disagreeing")
    for c in bad:
        print("  DISAGREES:", c["check"])
    for case, row in result["resultants"].items():
        print(f"{case}: support action force", [v["value"] for v in row["support_action_force_N"]], "N; moment",
              [v["value"] for v in row["support_action_moment_about_origin_N_m"]], "N*m")
    if args.write:
        if bad:
            print("not written: a cross-check disagrees")
            return 1
        for path in WRITTEN:
            (OUT / path).write_bytes(files[path])
        print(f"wrote {', '.join(WRITTEN)}")
        return 0
    failures = [p for p, d in files.items() if not (OUT / p).is_file() or (OUT / p).read_bytes() != d]
    if failures or bad:
        print("MISMATCH: " + ", ".join(failures))
        return 1
    print(f"verified {len(files)} files byte for byte (SHA256SUMS included)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
