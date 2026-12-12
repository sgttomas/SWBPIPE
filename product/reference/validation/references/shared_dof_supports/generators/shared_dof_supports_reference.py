#!/usr/bin/env python3
"""Nonlinear supports that share a node and degree of freedom: each support judged and published on its own force.

Independent analytical references for two or more nonlinear supports (gap, one-way, lift-off, friction) acting on
one node and one degree of freedom, frozen before the product is repaired so that the repair is measured against
values derived without it.

Independence. Python 3 standard library only (fractions, decimal, itertools, json, hashlib, argparse, pathlib).
Reads, imports and runs no product code, product output, fixture or schema. Every value is derived from mechanics
and the support laws as DEL-04-04 states them; the README quotes the sentences used. All model data are invented;
case E's inputs are those of an invented model of the earlier independent admissibility sweep, reused as data.
The models carry no pressure and no self-weight.

Two formulations, sharing only the input data, the section formula and the support laws (which define the problem):
  A. Closed form. For each family of cases, the state and every force written out as the formula the README
     derives by hand (regimes of the load against the capacities and clearances).
  B. Enumeration. Every combination of states of every nonlinear support on the shared degree of freedom (and of
     the rest that supplies a derived normal) is solved exactly, each support is tested against its own law on its
     own force, and the set of admissible combinations is collected under four readings of the law's boundary
     words. Where several rigid restraints coincide, the split of their total is solved as an interval problem.
A and B must agree exactly on every published value; every case declared unique must have exactly one admissible
combination under every reading, and every case declared not unique must have the stated set; every equilibrium
and robustness check must hold, or nothing is written and the exit status is 1.

Exact arithmetic. Inputs are exact decimals (Fractions). A pipe's stiffness is a rational multiple of pi (both its
area and its second moment are), so values are carried exactly as rational functions of pi with rational
coefficients, n(pi)/d(pi) in lowest terms (most reduce to a + b*pi + c/pi; a spring beside the pipe, F-GS-OPEN, gives
1000/(1000000 + (1953125/8)*pi)), signs are decided on a rigorous rational enclosure of pi (Machin), and decimals are
printed to 40 significant digits. The mirror checks are the exception: they compare the binary64 'value' fields of
five reflected pairs, the forces as sorted lists (in a mirror the loaded gap changes identity).

Usage:  python3 -I -B shared_dof_supports_reference.py [--check]  # default: rebuild in memory, compare frozen bytes
        python3 -I -B shared_dof_supports_reference.py --write    # rewrite references.json and SHA256SUMS
"""

from decimal import Decimal, localcontext
from fractions import Fraction as Fr
import argparse
import hashlib
import itertools
import json
import sys
from pathlib import Path


class CheckFailure(Exception):
    pass


class Checks:
    def __init__(self):
        self.items = []

    def true(self, kind, name, cond):
        if not cond:
            raise CheckFailure(f"{kind}: {name}")
        self.items.append(kind)

    def eq(self, kind, name, x, y):
        if x != y:
            raise CheckFailure(f"{kind}: {name}: {x!r} != {y!r}")
        self.items.append(kind)


CHK = Checks()

# ---------------------------------------------------------------------------------------------------------------
# pi: a rigorous rational enclosure (Machin: pi = 16 atan(1/5) - 4 atan(1/239)), and exact numbers in pi
# ---------------------------------------------------------------------------------------------------------------


def _atan_inv(x, terms):
    s = Fr(0)
    for n in range(terms):
        s += Fr((-1) ** n, (2 * n + 1) * x ** (2 * n + 1))
    nxt = Fr((-1) ** terms, (2 * terms + 1) * x ** (2 * terms + 1))
    return (s, s + nxt) if nxt > 0 else (s + nxt, s)


_A5 = _atan_inv(5, 70)
_A239 = _atan_inv(239, 30)
PI_LO = 16 * _A5[0] - 4 * _A239[1]
PI_HI = 16 * _A5[1] - 4 * _A239[0]
assert 0 < PI_HI - PI_LO < Fr(1, 10 ** 90)


def _ptrim(p):
    p = list(p)
    while p and p[-1] == 0:
        p.pop()
    return p


def _padd(a, b):
    n = max(len(a), len(b))
    return _ptrim([(a[i] if i < len(a) else 0) + (b[i] if i < len(b) else 0) for i in range(n)])


def _pmul(a, b):
    if not a or not b:
        return []
    out = [Fr(0)] * (len(a) + len(b) - 1)
    for i, x in enumerate(a):
        for j, y in enumerate(b):
            out[i + j] += x * y
    return _ptrim(out)


def _pdivmod(a, b):
    a, q = list(a), [Fr(0)] * max(len(a) - len(b) + 1, 1)
    while len(a) >= len(b) and a:
        f = a[-1] / b[-1]
        sh = len(a) - len(b)
        q[sh] = f
        for i, y in enumerate(b):
            a[sh + i] -= f * y
        a = _ptrim(a)
    return _ptrim(q), a


def _pgcd(a, b):
    while b:
        a, b = b, _pdivmod(a, b)[1]
    return [x / a[-1] for x in a]


def _peval_bounds(p):
    lo = hi = Fr(0)
    for e, v in enumerate(p):
        x, y = v * PI_LO ** e, v * PI_HI ** e
        lo += min(x, y)
        hi += max(x, y)
    return lo, hi


class Q:
    """An exact number n(pi)/d(pi): polynomials in pi with rational coefficients, in lowest terms with d monic.
    pi is transcendental, so this form is canonical and equality is exact."""

    __slots__ = ("n", "d")

    def __init__(self, n=(), d=(Fr(1),)):
        n, d = _ptrim([Fr(x) for x in n]), _ptrim([Fr(x) for x in d])
        if not d:
            raise CheckFailure("zero denominator")
        if not n:
            self.n, self.d = (), (Fr(1),)
            return
        g = _pgcd(n, d)
        if len(g) > 1:
            n, d = _pdivmod(n, g)[0], _pdivmod(d, g)[0]
        lead = d[-1]
        self.n, self.d = tuple(x / lead for x in n), tuple(x / lead for x in d)

    @staticmethod
    def lift(x):
        return x if isinstance(x, Q) else Q([Fr(x)])

    @staticmethod
    def pi(c=1):
        return Q([0, Fr(c)])

    def __add__(self, o):
        o = Q.lift(o)
        return Q(_padd(_pmul(self.n, o.d), _pmul(o.n, self.d)), _pmul(self.d, o.d))

    __radd__ = __add__

    def __neg__(self):
        return Q([-x for x in self.n], self.d)

    def __sub__(self, o):
        return self + (-Q.lift(o))

    def __rsub__(self, o):
        return Q.lift(o) - self

    def __mul__(self, o):
        o = Q.lift(o)
        return Q(_pmul(self.n, o.n), _pmul(self.d, o.d))

    __rmul__ = __mul__

    def __truediv__(self, o):
        o = Q.lift(o)
        if o.is_zero():
            raise CheckFailure("division by zero")
        return Q(_pmul(self.n, o.d), _pmul(self.d, o.n))

    def __rtruediv__(self, o):
        return Q.lift(o) / self

    def __eq__(self, o):
        return isinstance(o, (Q, int, Fr)) and (self.n, self.d) == ((lambda q: (q.n, q.d))(Q.lift(o)))

    def __hash__(self):
        return hash((self.n, self.d))

    def __repr__(self):
        return self.text()

    def is_zero(self):
        return not self.n

    def has_pi(self):
        return len(self.n) > 1 or len(self.d) > 1 or (self.n and self.n[0] == 0)

    def bounds(self):
        nl, nh = _peval_bounds(self.n)
        dl, dh = _peval_bounds(self.d)
        if dl <= 0 <= dh:
            raise CheckFailure("denominator not separated from zero on the pi enclosure")
        c = [nl / dl, nl / dh, nh / dl, nh / dh]
        return min(c), max(c)

    def sign(self):
        if self.is_zero():
            return 0
        lo, hi = self.bounds()
        if lo > 0:
            return 1
        if hi < 0:
            return -1
        raise CheckFailure(f"sign not decided on the pi enclosure: {self.text()}")

    def approx(self):
        lo, hi = self.bounds()
        return (lo + hi) / 2

    @staticmethod
    def _terms(p, shift=0):
        """Text of sum p[e] pi^(e - shift), constant first, then pi, then 1/pi."""
        items = [(e - shift, v) for e, v in enumerate(p) if v != 0]
        items.sort(key=lambda t: (t[0] != 0, -t[0]))
        parts = []
        for e, v in items:
            mag = abs(v)
            if e == 0:
                body = str(mag)
            elif e > 0:
                body = ("" if mag == 1 else f"({mag})*") + ("pi" if e == 1 else f"pi^{e}")
            else:
                body = ("1" if mag == 1 else f"({mag})") + ("/pi" if e == -1 else f"/pi^{-e}")
            parts.append(("-" if v < 0 else "+", body))
        out = ("-" if parts[0][0] == "-" else "") + parts[0][1]
        for s, b in parts[1:]:
            out += f" {s} {b}"
        return out

    def text(self):
        if not self.n:
            return "0"
        if all(x == 0 for x in self.d[:-1]):        # the denominator is pi^m (monic)
            return Q._terms(self.n, len(self.d) - 1)
        return f"({Q._terms(self.n)})/({Q._terms(self.d)})"

    def decimal(self, digits=40):
        with localcontext() as ctx:
            ctx.prec = digits + 20
            v = self.approx()
            d = Decimal(v.numerator) / Decimal(v.denominator)
            ctx.prec = digits
            return str(+d)


def sgn(x):
    return Q.lift(x).sign()


def num(x, unit):
    x = Q.lift(x)
    out = {"exact": x.text()}
    if x.has_pi():
        out["decimal"] = x.decimal()
    out["value"] = float(x.approx())
    out["unit"] = unit
    return out


# ---------------------------------------------------------------------------------------------------------------
# Intervals (for the force of a rigid restraint, and for the split among coincident rigid restraints)
# ---------------------------------------------------------------------------------------------------------------


class Iv:
    """An interval of forces; None is an infinite end; the flags say whether each finite end is included."""

    def __init__(self, lo, lo_c, hi, hi_c):
        self.lo, self.lo_c, self.hi, self.hi_c = (None if lo is None else Q.lift(lo)), lo_c, \
            (None if hi is None else Q.lift(hi)), hi_c

    def contains(self, x):
        x = Q.lift(x)
        if self.lo is not None:
            s = sgn(x - self.lo)
            if s < 0 or (s == 0 and not self.lo_c):
                return False
        if self.hi is not None:
            s = sgn(self.hi - x)
            if s < 0 or (s == 0 and not self.hi_c):
                return False
        return True

    def __add__(self, o):
        lo = None if self.lo is None or o.lo is None else self.lo + o.lo
        hi = None if self.hi is None or o.hi is None else self.hi + o.hi
        return Iv(lo, self.lo_c and o.lo_c, hi, self.hi_c and o.hi_c)

    def reflect_from(self, s):
        """{s - y : y in self}"""
        return Iv(None if self.hi is None else s - self.hi, self.hi_c, None if self.lo is None else s - self.lo,
                  self.lo_c)

    def meet(self, o):
        def pick_lo(a, ac, b, bc):
            if a is None:
                return b, bc
            if b is None:
                return a, ac
            s = sgn(a - b)
            return (a, ac) if s > 0 else (b, bc) if s < 0 else (a, ac and bc)

        def pick_hi(a, ac, b, bc):
            if a is None:
                return b, bc
            if b is None:
                return a, ac
            s = sgn(a - b)
            return (a, ac) if s < 0 else (b, bc) if s > 0 else (a, ac and bc)

        lo, lc = pick_lo(self.lo, self.lo_c, o.lo, o.lo_c)
        hi, hc = pick_hi(self.hi, self.hi_c, o.hi, o.hi_c)
        return Iv(lo, lc, hi, hc)

    def point(self):
        if self.lo is not None and self.hi is not None and self.lo == self.hi and self.lo_c and self.hi_c:
            return self.lo
        return None

    def record(self, unit="N"):
        p = self.point()
        if p is not None:
            return num(p, unit)
        return {"interval": ("[" if self.lo_c and self.lo is not None else "(")
                + ("-inf" if self.lo is None else self.lo.text()) + ", "
                + ("+inf" if self.hi is None else self.hi.text())
                + ("]" if self.hi_c and self.hi is not None else ")"),
                "lower": None if self.lo is None else num(self.lo, unit),
                "upper": None if self.hi is None else num(self.hi, unit)}


# ---------------------------------------------------------------------------------------------------------------
# The support laws, each on its own force (DEL-04-04), and formulation B: enumeration of every state combination
# ---------------------------------------------------------------------------------------------------------------

STATES = {"gap": ("inactive", "active"), "one_way": ("active", "inactive"), "lift_off": ("active", "inactive"),
          "friction": ("inactive", "stick", "slide+", "slide-")}
START_TOKENS = {"gap": ("inactive", "active"), "one_way": ("active", "inactive"),
                "lift_off": ("active", "inactive"), "friction": ("sticking", "sliding", "inactive")}


class Reading:
    def __init__(self, name, zero_bears, zero_slip, strict):
        self.name, self.zero_bears, self.zero_slip, self.strict = name, zero_bears, zero_slip, strict


READINGS = (
    Reading("as written; a zero reaction does not bear", False, False, False),
    Reading("as written; a zero reaction bears", True, False, False),
    Reading("lax: a zero reaction bears and a zero slip may slide", True, True, False),
    Reading("strict confirmation (every deciding quantity strictly on its state's side)", False, False, True),
)


def le(a, b, strict):
    s = sgn(Q.lift(b) - Q.lift(a))
    return s > 0 or (s == 0 and not strict)


def solve_dof(F, k, sups, st, rd, normal):
    """One state combination on one degree of freedom. F applied force, k the structure's stiffness at the DOF,
    sups the supports there (dicts), st their trial states, normal(sup) the friction normal. Returns
    (None, reason) when the combination breaks some support's own law, else (result, None)."""
    k_tot = Q.lift(k)
    for s in sups:
        if s["kind"] == "spring":
            k_tot = k_tot + s["ks"]
    fixed, rigid = {}, []
    for s in sups:
        kind, sid = s["kind"], s["id"]
        if kind == "spring":
            continue
        x = st[sid]
        if kind == "gap":
            if x == "active":   # closed: held at sense*g; bears with sense*R <= 0
                if s["sense"] > 0:
                    iv = Iv(None, False, 0, rd.zero_bears and not rd.strict)
                else:
                    iv = Iv(0, rd.zero_bears and not rd.strict, None, False)
                rigid.append((sid, s["sense"] * s["g"], iv))
            else:
                fixed[sid] = Q()
        elif kind in ("one_way", "lift_off"):
            if x == "active":   # held at its ground 0; bears with sense*R >= 0
                if s["sense"] > 0:
                    iv = Iv(0, rd.zero_bears and not rd.strict, None, False)
                else:
                    iv = Iv(None, False, 0, rd.zero_bears and not rd.strict)
                rigid.append((sid, Fr(0), iv))
            else:
                fixed[sid] = Q()
        elif kind == "friction":
            N = Q.lift(normal(s))
            bears = sgn(N) > 0
            if not bears:
                if x != "inactive":
                    return None, f"{sid}: its normal does not bear, so it is inactive and not {x}"
                fixed[sid] = Q()
                continue
            if x == "inactive":
                return None, f"{sid}: its normal bears ({N.text()} N), so it is not inactive"
            cap = s["mu"] * N
            if x == "stick":
                rigid.append((sid, Fr(0), Iv(-cap, not rd.strict, cap, not rd.strict)))
            else:
                d = 1 if x == "slide+" else -1
                fixed[sid] = -d * cap
    sum_fixed = sum((v for v in fixed.values()), Q())
    ranges = {}
    if rigid:
        pos = {Q.lift(p) for _, p, _ in rigid}
        if len(pos) > 1:
            return None, "rigid restraints held at different positions: " + ", ".join(
                f"{sid} at {Q.lift(p).text()} m" for sid, p, _ in rigid)
        u = Q.lift(rigid[0][1])
        S = k_tot * u - F - sum_fixed
        total = rigid[0][2]
        for _, _, iv in rigid[1:]:
            total = total + iv
        if not total.contains(S):
            names = ", ".join(sid for sid, _, _ in rigid)
            if len(rigid) == 1:
                return None, f"{names}: the force it must carry, {S.text()} N, is outside what its law admits"
            return None, f"{names}: the force they must carry together, {S.text()} N, is outside what their laws admit"
        for i, (sid, _, iv) in enumerate(rigid):
            others = None
            for j, (_, _, jv) in enumerate(rigid):
                if j != i:
                    others = jv if others is None else others + jv
            ranges[sid] = Iv(S, True, S, True) if others is None else iv.meet(others.reflect_from(S))
    else:
        u = (Q.lift(F) + sum_fixed) / k_tot
    for s in sups:
        kind, sid = s["kind"], s["id"]
        if kind == "spring":
            continue
        x = st[sid]
        if kind == "gap" and x == "inactive" and not le(s["sense"] * u, s["g"], rd.strict):
            return None, f"{sid}: open, but the node at {u.text()} m passes its clearance"
        if kind in ("one_way", "lift_off") and x == "inactive" and not le(0, s["sense"] * u, rd.strict):
            return None, f"{sid}: released, but the node at {u.text()} m penetrates its ground"
        if kind == "friction" and x in ("slide+", "slide-"):
            d = 1 if x == "slide+" else -1
            s_ = sgn(d * u)
            if not (s_ > 0 or (s_ == 0 and rd.zero_slip and not rd.strict)):
                return None, f"{sid}: {x}, but the node does not move in that direction (u = {u.text()} m)"
    forces = {sid: v for sid, v in fixed.items()}
    for s in sups:
        if s["kind"] == "spring":
            forces[s["id"]] = -s["ks"] * u
    return {"u": u, "forces": forces, "ranges": ranges, "rigid_total": None if not rigid else k_tot * u - F
            - sum_fixed}, None


def enumerate_case(case, rd):
    """Every combination of states of the case's nonlinear supports (with the rest, where one supplies a normal)."""
    sups = case["dof_supports"]
    rest = case.get("rest")
    nl = [s for s in sups if s["kind"] != "spring"]
    rest_states = STATES[rest["kind"]] if rest and rest["kind"] != "rigid" else (None,)
    out = []
    for rs in rest_states:
        rest_res = None
        if rest and rest["kind"] == "rigid":
            # a rigid restraint on the rest DOF carries that DOF's load whatever the structure: its own force on
            # the pipe is +W against the weight -W (statics); it has no state
            rest_res = {"u": Q(), "forces": {rest["id"]: Q.lift(case["W"])}, "ranges": {}, "rigid_total": None}
        elif rest:
            r, why = solve_dof(-case["W"], case["k_rest"], [rest], {rest["id"]: rs}, rd, None)
            if r is None:
                out.append(({rest["id"]: rs}, None, "rest: " + why))
                continue
            rest_res = r
        if rest and rest["kind"] == "rigid":
            N_rest = rest_res["forces"][rest["id"]]
        else:
            R_rest = None if rest is None else rest_res["ranges"].get(rest["id"])
            N_rest = None if R_rest is None else R_rest.point()

        def normal(s):
            if "N" in s:
                return s["N"]
            return Q() if N_rest is None else N_rest
        for combo in itertools.product(*(STATES[s["kind"]] for s in nl)):
            st = {s["id"]: x for s, x in zip(nl, combo)}
            key = dict(st)
            if rest and rest["kind"] != "rigid":
                key = {rest["id"]: rs, **st}
            r, why = solve_dof(case["F"], case["k"], sups, st, rd, normal)
            if r is not None and rest:
                r["rest"] = rest_res
            out.append((key, r, why))
    return out


def admissible(case, rd):
    return [(k, r) for k, r, _ in enumerate_case(case, rd) if r is not None]


# ---------------------------------------------------------------------------------------------------------------
# Inputs (invented) and the models
# ---------------------------------------------------------------------------------------------------------------

D = Fr("0.25")
T = Fr("0.015625")


def annulus(D_, t_):
    d = D_ - 2 * t_
    return Q.pi((D_ ** 2 - d ** 2) / 4), Q.pi((D_ ** 4 - d ** 4) / 64)   # A, I (each a multiple of pi)


def model_ax(inp):
    """AX: one straight member A -> S along +X, anchored at A, free at S; the shared DOF is S's UX (axial)."""
    A, I = annulus(inp["D"], inp["t"])
    k = inp["E"] * A / inp["L"]
    kz_eb = 3 * inp["E"] * I / inp["L"] ** 3
    return {"k": k, "k_rest": kz_eb, "A": A, "I": I}


def model_tr(inp):
    """TR: one straight member A -> S along +X; the shared DOF is S's UY (lateral); the rest is on UZ."""
    A, I = annulus(inp["D"], inp["t"])
    k_eb = 3 * inp["E"] * I / inp["L"] ** 3
    return {"k": k_eb, "k_rest": k_eb, "A": A, "I": I}


def model_e(inp):
    """E: the sweep's cantilever A -> B -> C along +X (two 3 m members); the shared DOF is C's UZ."""
    A, I = annulus(inp["D"], inp["t"])
    k_eb = 3 * inp["E"] * I / inp["L"] ** 3
    return {"k": k_eb, "A": A, "I": I}


INPUTS = {
    "AX": {"E": Fr(10 ** 9), "nu": Fr(1, 4), "D": D, "t": T, "L": Fr(15)},
    "TR": {"E": Fr(2 * 10 ** 11), "nu": Fr(1, 4), "D": D, "t": T, "L": Fr(12)},
    "E": {"E": Fr(2 * 10 ** 11), "nu": Fr("0.3"), "D": Fr("0.1683"), "t": Fr("0.00711"), "L": Fr(6)},
}
MODELS = {"AX": model_ax, "TR": model_tr, "E": model_e}


def gap(sid, sense, g):
    return {"id": sid, "kind": "gap", "sense": sense, "g": Fr(g)}


def one_way(sid, sense, kind="one_way"):
    return {"id": sid, "kind": kind, "sense": sense}


def friction(sid, mu, N=None, source=None):
    s = {"id": sid, "kind": "friction", "mu": Fr(mu)}
    if N is not None:
        s["N"] = Fr(N)
    else:
        s["source"] = source
    return s


def rigid(sid):
    """A rigid restraint on the rest DOF (family guide, restraint UZ), the source of a derived normal."""
    return {"id": sid, "kind": "rigid"}


def spring(sid, ks):
    return {"id": sid, "kind": "spring", "ks": Fr(ks)}


G1 = "0.001"
MU = "0.3"


def case_defs():
    """(id, family, title, model, supports at the DOF, rest or None, W, F, expectation)."""
    cs = []

    def add(cid, fam, title, model, sups, F, rest=None, W=None, unique=True, note=None):
        cs.append({"id": cid, "family": fam, "title": title, "model": model, "dof_supports": sups,
                   "rest": rest, "W": None if W is None else Fr(W), "F": Fr(F), "unique": unique, "note": note})

    guide = lambda gp=G1, gm=G1: [gap("gap+", +1, gp), gap("gap-", -1, gm)]
    # A. two opposed gaps alone (a two-sided clearance); the single-gap control; same-sense gaps of unequal clearance
    add("A-CLOSE-POS", "A", "Two opposed gaps, load toward + closes gap+", "AX", guide(), 50000)
    add("A-CLOSE-NEG", "A", "Two opposed gaps, load toward - closes gap-", "AX", guide(), -50000)
    add("A-OPEN-POS", "A", "Two opposed gaps, load too small to close either", "AX", guide(), 500)
    add("A-OPEN-NEG", "A", "Two opposed gaps, load too small to close either (other sense)", "AX", guide(), -500)
    add("A-SINGLE-CLOSE", "A", "Single gap control: one gap closing +, closed", "AX", [gap("gap+", +1, G1)], 50000)
    add("A-SINGLE-OPEN", "A", "Single gap control: one gap closing +, open", "AX", [gap("gap+", +1, G1)], 500)
    add("A-SINGLE-AWAY", "A", "Single gap control: one gap closing +, load away from it", "AX",
        [gap("gap+", +1, G1)], -5000)
    add("A-SAME-UNEQUAL", "A", "Two gaps closing + with clearances 1 mm and 2 mm: only the nearer closes", "AX",
        [gap("gap+1", +1, G1), gap("gap+2", +1, "0.002")], 50000)
    # B. a guide of unequal clearances, closed on each side in turn by reversing the load (two load cases)
    add("B-POS", "B", "Guide (+1 mm, -2 mm), load case 1 toward +", "AX", guide(G1, "0.002"), 20000)
    add("B-NEG", "B", "Guide (+1 mm, -2 mm), load case 2 toward - (the load reversed)", "AX", guide(G1, "0.002"),
        -20000)
    # C. one-way (or lift-off) with a gap on one DOF
    ow_opp = lambda kind="one_way": [one_way("rest", +1, kind), gap("stop+", +1, G1)]
    add("C-OPP-NEG", "C", "One-way + with a gap closing + (stop above): load -, the one-way bears", "AX", ow_opp(),
        -20000)
    add("C-OPP-POS-OPEN", "C", "One-way + with a gap closing +: small load +, both free", "AX", ow_opp(), 500)
    add("C-OPP-POS", "C", "One-way + with a gap closing +: load +, the gap closes", "AX", ow_opp(), 20000)
    add("C-SAME-NEG", "C", "One-way + with a gap closing - (stop behind the rest): load -, the one-way bears first",
        "AX", [one_way("rest", +1), gap("stop-", -1, G1)], -20000)
    add("C-SAME-POS-OPEN", "C", "One-way + with a gap closing - (stop behind the rest): load +, both free", "AX",
        [one_way("rest", +1), gap("stop-", -1, G1)], 500)
    add("C-LO-NEG", "C", "Lift-off + with a gap closing +: load -, the lift-off bears", "AX", ow_opp("lift_off"),
        -20000)
    add("C-LO-POS-OPEN", "C", "Lift-off + with a gap closing +: small load +, both free", "AX", ow_opp("lift_off"),
        500)
    add("C-LO-POS", "C", "Lift-off + with a gap closing +: load +, the lift-off lifts and the gap closes", "AX",
        ow_opp("lift_off"), 20000)
    # D. a shoe with friction beside a stop (the central case), entered normal and derived normal
    shoe_n = lambda mu=MU, N=10000: [friction("friction", mu, N=N)] + guide()
    shoe_w = lambda mu=MU: [friction("friction", mu, source="rest")] + guide()
    rest = one_way("rest", +1)
    for F, reg in ((1000, "I"), (3500, "II"), (5000, "III")):
        for sgn_, tag in ((1, "POS"), (-1, "NEG")):
            add(f"D-N-{reg}-{tag}", "D", f"Shoe, entered normal 10000 N, mu 0.3, guide +/-1 mm: regime ({reg.lower()}),"
                f" load {sgn_ * F:+d} N", "AX", shoe_n(), sgn_ * F)
            add(f"D-W-{reg}-{tag}", "D", f"Shoe on a rest carrying 10000 N, mu 0.3, guide +/-1 mm: regime ({reg.lower()}),"
                f" load {sgn_ * F:+d} N", "AX", shoe_w(), sgn_ * F, rest=rest, W=10000)
    add("D-BND1-POS", "D", "Boundary |F| = mu N exactly (mu 3/8, entered normal 8000 N): load +3000 N", "AX",
        shoe_n("0.375", 8000), 3000, unique=False)
    add("D-BND1-NEG", "D", "Boundary |F| = mu N exactly (mu 3/8, entered normal 8000 N): load -3000 N", "AX",
        shoe_n("0.375", 8000), -3000, unique=False)
    add("D-W-BND1-POS", "D", "Boundary |F| = mu N exactly (mu 3/8, rest carrying 8000 N): load +3000 N", "AX",
        shoe_w("0.375"), 3000, rest=rest, W=8000, unique=False)
    # LIM-048's own arrangement: lateral friction and guide on the rest's member (transverse; closed form in k)
    for F, reg in ((1000, "I"), (5000, "III"), (-5000, "III")):
        add(f"D-LIM-T-{reg}-{'POS' if F > 0 else 'NEG'}", "D", f"LIM-048's arrangement, lateral: rest 10000 N, mu 0.3,"
            f" guide +/-1 mm on UY; load {F:+d} N across", "TR", shoe_w(), F, rest=rest, W=10000)
    # E. the smallest failing model from the independent sweep (transverse; the result does not depend on k)
    add("E", "E", "Sweep's smallest failing model: gap closing + (2 mm) and friction (mu 0.3, N 10000 N) at C on UZ,"
        " 500 N +Z", "E", [gap("g0p", +1, "0.002"), friction("f1", MU, N=10000)], 500)
    add("E-GUIDE", "E", "The same with the guide's other gap (closing -, 2 mm) added", "E",
        [gap("g0p", +1, "0.002"), gap("g1n", -1, "0.002"), friction("f2", MU, N=10000)], 500)
    # F. pairs of other kinds
    ff = lambda: [friction("friction-1", MU, N=5000), friction("friction-2", MU, N=10000)]
    add("F-FF-ABOVE-POS", "F", "Two friction supports (capacities 1500 N and 3000 N), load +6000 N above their sum",
        "AX", ff(), 6000)
    add("F-FF-ABOVE-NEG", "F", "Two friction supports (capacities 1500 N and 3000 N), load -6000 N above their sum",
        "AX", ff(), -6000)
    add("F-FF-BETWEEN-LOW", "F", "Two friction supports (1500 N, 3000 N), load +2500 N: between the smaller capacity "
        "and the sum, below the larger", "AX", ff(), 2500, unique=False)
    add("F-FF-BETWEEN-HIGH", "F", "Two friction supports (1500 N, 3000 N), load +4000 N: above either capacity, below"
        " the sum", "AX", ff(), 4000, unique=False)
    gf = lambda: [gap("gap+", +1, G1), friction("friction", MU, N=10000)]
    add("F-GF-SLIDE-OPEN", "F", "A gap closing + with a sliding friction support: load +3500 N, gap open", "AX", gf(),
        3500)
    add("F-GF-SLIDE-CLOSED", "F", "A gap closing + with a sliding friction support: load +5000 N, gap closed", "AX",
        gf(), 5000)
    add("F-GF-SLIDE-AWAY", "F", "A gap closing + with a sliding friction support: load -5000 N, away from the gap",
        "AX", gf(), -5000)
    gs = lambda: [gap("gap+", +1, G1), spring("spring", 1000000)]
    add("F-GS-CLOSED", "F", "Control: a gap closing + sharing its DOF with a linear spring only (1e6 N/m), closed",
        "AX", gs(), 50000)
    add("F-GS-OPEN", "F", "Control: a gap closing + sharing its DOF with a linear spring only, open", "AX", gs(), 1000)
    # G. not unique
    add("G-FF-STICK", "G", "Two friction supports (1500 N, 3000 N) both able to stick: load +1000 N below either",
        "AX", ff(), 1000, unique=False)
    add("G-OW-OW", "G", "Two one-way supports of the same sense on one DOF: load -20000 N", "AX",
        [one_way("rest-1", +1), one_way("rest-2", +1)], -20000, unique=False)
    add("G-OW-OW-AWAY", "G", "Two one-way supports of the same sense: load +500 N away from them (a unique control)",
        "AX", [one_way("rest-1", +1), one_way("rest-2", +1)], 500)
    add("G-OW-LO", "G", "A one-way and a lift-off of the same sense on one DOF: load -20000 N", "AX",
        [one_way("rest", +1), one_way("lift", +1, "lift_off")], -20000, unique=False)
    add("G-GG-SAME", "G", "Two gaps closing + with the same clearance (1 mm): load +50000 N", "AX",
        [gap("gap+1", +1, G1), gap("gap+2", +1, G1)], 50000, unique=False)
    add("G-STOP0-BELOW", "G", "A shoe (capacity 3000 N) against a stop of zero clearance closing +: load +1000 N, below "
        "capacity", "AX", [friction("friction", MU, N=10000), gap("stop+", +1, 0)], 1000, unique=False)
    add("G-STOP0-ABOVE", "G", "A shoe (capacity 3000 N) against a stop of zero clearance closing +: load +5000 N, above "
        "capacity", "AX", [friction("friction", MU, N=10000), gap("stop+", +1, 0)], 5000, unique=False)
    # H. added after the repair (by its implementer, derived here without product code): opposed stops at one
    # position, and a shoe whose normal is a rigid restraint's reaction
    opp = lambda: [one_way("rest", +1), one_way("hold", -1, "lift_off")]
    add("H-OPP-NEG", "H", "A rest (one-way +) and a hold-down (lift-off -) at one position: load -20000 N", "AX", opp(),
        -20000, unique=False)
    add("H-OPP-POS", "H", "A rest (one-way +) and a hold-down (lift-off -) at one position: load +20000 N", "AX", opp(),
        20000, unique=False)
    shoe_r = lambda: [friction("shoe", MU, source="guide-z"), gap("gap+", +1, G1)]
    add("H-RIGID-POS", "H", "A shoe (mu 0.3) on a rigid guide's normal (10000 N) beside a gap closing + (1 mm): load "
        "+10000 N, the shoe slides and the gap closes", "AX", shoe_r(), 10000, rest=rigid("guide-z"), W=10000)
    add("H-RIGID-NEG", "H", "The same: load -10000 N, away from the gap, the shoe slides with the gap open", "AX",
        shoe_r(), -10000, rest=rigid("guide-z"), W=10000)
    return cs


def build_case(c, inp_override=None):
    inp = dict(INPUTS[c["model"]])
    if inp_override:
        inp.update(inp_override)
    m = MODELS[c["model"]](inp)
    case = dict(c)
    case["k"] = m["k"]
    case["k_rest"] = m.get("k_rest")
    case["inp"] = inp
    case["m"] = m
    return case


# ---------------------------------------------------------------------------------------------------------------
# Formulation A: the closed forms of the README, by family
# ---------------------------------------------------------------------------------------------------------------


def closed_form(case):
    """Returns (u, {support: (state, force)}) or None where the case is not unique."""
    F, k = Q.lift(case["F"]), case["k"]
    sups = case["dof_supports"]
    kinds = [s["kind"] for s in sups]
    s_F = sgn(F)

    def gaps_only(gs, Fv, kk):
        # gaps alone (any number, each a sense and clearance): the nearest gap in the load's sense closes if
        # |F| exceeds kk times its clearance
        u0 = Fv / kk
        cand = [g for g in gs if g["sense"] == s_F]
        res = {g["id"]: ("inactive", Q()) for g in gs}
        if cand:
            gmin = min(cand, key=lambda g: g["g"])
            if sgn(s_F * u0 - gmin["g"]) > 0:
                u = Q.lift(s_F * gmin["g"])
                res[gmin["id"]] = ("active", kk * u - Fv)
                return u, res
        return u0, res

    if all(x == "gap" for x in kinds):
        return gaps_only(sups, F, k)
    if sorted(kinds) == ["gap", "spring"]:
        sp = next(s for s in sups if s["kind"] == "spring")
        g = [s for s in sups if s["kind"] == "gap"]
        u, res = gaps_only(g, F, k + sp["ks"])
        res[sp["id"]] = ("linear", -sp["ks"] * u)
        return u, res
    if sorted(kinds) in (["gap", "one_way"], ["gap", "lift_off"]):
        ow = next(s for s in sups if s["kind"] != "gap")
        g = next(s for s in sups if s["kind"] == "gap")
        if s_F == -ow["sense"]:   # load toward the support's ground: it bears at u = 0
            return Q(), {ow["id"]: ("active", -F), g["id"]: ("inactive", Q())}
        u, res = gaps_only([g], F, k)
        res[ow["id"]] = ("inactive", Q())
        return u, res
    if kinds == ["one_way", "one_way"] and s_F == sups[0]["sense"] == sups[1]["sense"]:
        return F / k, {sups[0]["id"]: ("inactive", Q()), sups[1]["id"]: ("inactive", Q())}
    if kinds.count("friction") == 1 and set(kinds) <= {"friction", "gap"}:
        fr = next(s for s in sups if s["kind"] == "friction")
        gs = [s for s in sups if s["kind"] == "gap"]
        N = fr["N"] if "N" in fr else case["W"]
        cap = fr["mu"] * N
        res = {g["id"]: ("inactive", Q()) for g in gs}
        if sgn(abs_q(F) - cap) < 0:                                # (i) stick
            res[fr["id"]] = ("stick", -F)
            return Q(), res
        if sgn(abs_q(F) - cap) == 0:
            return None
        u0 = (F - s_F * cap) / k                                   # sliding with the gaps open
        res[fr["id"]] = ("slide+" if s_F > 0 else "slide-", Q.lift(-s_F * cap))
        cand = [g for g in gs if g["sense"] == s_F]
        if cand:
            gmin = min(cand, key=lambda g: g["g"])
            if sgn(s_F * u0 - gmin["g"]) > 0:                      # (iii) the stop closes
                u = Q.lift(s_F * gmin["g"])
                res[gmin["id"]] = ("active", k * u - F + s_F * cap)
                return u, res
            if sgn(s_F * u0 - gmin["g"]) == 0:
                return None
        return u0, res                                             # (ii) sliding, gaps open
    if kinds == ["friction", "friction"]:
        caps = [s["mu"] * s["N"] for s in sups]
        if sgn(abs_q(F) - sum(caps)) > 0:
            u = (F - s_F * sum(caps)) / k
            return u, {s["id"]: ("slide+" if s_F > 0 else "slide-", Q.lift(-s_F * c)) for s, c in zip(sups, caps)}
        return None
    return None


def abs_q(x):
    return x if sgn(x) >= 0 else -x


# ---------------------------------------------------------------------------------------------------------------
# Records
# ---------------------------------------------------------------------------------------------------------------

DOF_OF = {"AX": "UX", "TR": "UY", "E": "UZ"}
NODE_OF = {"AX": "S", "TR": "S", "E": "C"}


def support_record(s, model):
    dof = DOF_OF[model]
    if s["kind"] == "rigid":
        return {"id": s["id"], "family": "guide", "node": NODE_OF[model], "restraints": ["UZ"]}
    if s["kind"] == "gap":
        return {"id": s["id"], "behavior": "gap", "node": NODE_OF[model], "dof": dof,
                "closes_when": "positive_displacement" if s["sense"] > 0 else "negative_displacement",
                "gap": num(s["g"], "m")}
    if s["kind"] in ("one_way", "lift_off"):
        key = "active_when" if s["kind"] == "one_way" else "contact_when"
        return {"id": s["id"], "behavior": s["kind"], "node": NODE_OF[model], "dof": dof,
                key: "positive_reaction" if s["sense"] > 0 else "negative_reaction",
                "ground": "at the undisplaced position (no imposed support movement)"}
    if s["kind"] == "friction":
        r = {"id": s["id"], "behavior": "friction", "node": NODE_OF[model], "dof": dof,
             "friction_coefficient": num(s["mu"], "1")}
        if "N" in s:
            r["normal_reaction"] = num(s["N"], "N")
        else:
            r["normal_reaction_source"] = {"support_ref": s["source"], "dof": "UZ"}
        return r
    return {"id": s["id"], "family": "spring", "node": NODE_OF[model], "stiffness": {"dof": dof,
                                                                                    "value": num(s["ks"], "N/m")}}


def starts_of(case):
    nl = [s for s in case["dof_supports"] if s["kind"] != "spring"]
    if case["rest"] and case["rest"]["kind"] != "rigid":
        nl = [case["rest"]] + nl
    return [dict(zip([s["id"] for s in nl], combo))
            for combo in itertools.product(*(START_TOKENS[s["kind"]] for s in nl))]


def anchor_record(case, u):
    """Anchor A's reactions (support-on-pipe, global). AX: the bar's axial force only. TR: the cantilever's shear and
    moment. E: zero (the shared DOF is held at zero)."""
    k, L = case["k"], case["inp"]["L"]
    out = {c: Q() for c in ("FX", "FY", "FZ", "MX", "MY", "MZ")}
    if case["model"] == "AX":
        out["FX"] = -k * u
    elif case["model"] == "TR":
        out["FY"] = -k * u
        out["MZ"] = -L * k * u
    elif case["model"] == "E":
        CHK.true("E: the shared DOF is held at zero, so the structure is unloaded", case["id"], u.is_zero())
    return out


def states_key(st):
    return json.dumps(st, sort_keys=True)


def margins(case, u, res, rest_N):
    m = {}
    F = Q.lift(case["F"])
    for s in case["dof_supports"]:
        sid = s["id"]
        if s["kind"] == "spring":
            continue
        state, force = res[sid]
        if s["kind"] == "gap":
            if state == "active":
                m[sid] = {"bearing force (-sense x force), > 0": num(-s["sense"] * force, "N")}
            else:
                m[sid] = {"remaining clearance (g - sense x u), > 0": num(s["g"] - s["sense"] * u, "m")}
        elif s["kind"] in ("one_way", "lift_off"):
            if state == "active":
                m[sid] = {"bearing force (sense x force), > 0": num(s["sense"] * force, "N")}
            else:
                m[sid] = {"separation (sense x u), > 0": num(s["sense"] * u, "m")}
        elif s["kind"] == "friction":
            N = s.get("N", rest_N)
            if state == "stick":
                m[sid] = {"stick margin (mu N - |T|), > 0": num(s["mu"] * N - abs_q(force), "N")}
            else:
                d = 1 if state == "slide+" else -1
                m[sid] = {"slip in the sliding direction (d x u), > 0": num(d * u, "m")}
    return m


def expected_record(case, u, res, rest_res):
    model = case["model"]
    F = Q.lift(case["F"])
    node, dof = NODE_OF[model], DOF_OF[model]
    rec = {"displacement": {f"{dof}({node})": num(u, "m")},
           "states": {}, "support_forces": {}}
    rest_N = None
    if case["rest"]:
        rid = case["rest"]["id"]
        R = rest_res["forces"][rid] if case["rest"]["kind"] == "rigid" else rest_res["ranges"][rid].point()
        rest_N = R
        rec["displacement"][f"UZ({node})"] = num(Q(), "m")
        if case["rest"]["kind"] != "rigid":
            rec["states"][rid] = "active"
        rec["support_forces"][rid] = {"dof": "UZ", **num(R, "N")}
    for s in case["dof_supports"]:
        state, force = res[s["id"]]
        rec["states"][s["id"]] = state
        rec["support_forces"][s["id"]] = {"dof": dof, **num(force, "N")}
    anc = anchor_record(case, u)
    rec["anchor_A"] = {c: num(v, "N" if c[0] == "F" else "N*m") for c, v in anc.items()}
    sum_sup = sum((f for _, f in res.values()), Q())
    resid = F + sum_sup + anc[{"AX": "FX", "TR": "FY", "E": "FX"}[model]] if model != "E" else F + sum_sup
    CHK.true("equilibrium along the shared DOF (applied + supports + anchor = 0)", case["id"], resid.is_zero())
    eq = {"applied": num(F, "N"), "sum of the supports' own forces on the DOF": num(sum_sup, "N"),
          "anchor on the DOF": num(anc[{"AX": "FX", "TR": "FY"}[model]] if model != "E" else Q(), "N"),
          "residual": num(resid, "N")}
    if case["rest"]:
        rz = -case["W"] + rest_N + anc["FZ"]
        CHK.true("vertical equilibrium (weight + rest + anchor = 0)", case["id"], Q.lift(rz).is_zero())
        eq["vertical: weight + rest + anchor FZ"] = num(rz, "N")
    rec["equilibrium"] = eq
    rec["margins"] = margins(case, u, res, rest_N)
    if case["rest"] and case["rest"]["kind"] != "rigid":
        rec["margins"]["rest"] = {"bearing force (sense x force), > 0": num(rest_N, "N")}
    if model == "E":
        rec["every displacement and rotation of the model"] = "0: the shared DOF is held at zero with the load on it, " \
            "so no member is loaded"
    return rec


def rest_force(case, r):
    """The rest's own force in a combination that includes it (it supplies the derived normal), else None."""
    if not case["rest"] or r.get("rest") is None:
        return None
    rid, rr = case["rest"]["id"], r["rest"]
    f = rr["forces"].get(rid)
    if f is None:
        f = rr["ranges"][rid].point()
    CHK.true("the rest's force is determined in every combination that includes it", case["id"], f is not None)
    return f


def combo_record(key, r, case):
    model = case["model"]
    out = {"states": key, "displacement": num(r["u"], "m"), "forces": {}}
    f_rest = rest_force(case, r)
    if f_rest is not None:
        out["forces"][case["rest"]["id"]] = num(f_rest, "N")
    for sid, f in r["forces"].items():
        out["forces"][sid] = num(f, "N")
    for sid, iv in r["ranges"].items():
        out["forces"][sid] = iv.record()
    if r["ranges"]:
        out["sum of the rigid restraints' forces"] = num(r["rigid_total"], "N")
    return out


# ---------------------------------------------------------------------------------------------------------------
# Build
# ---------------------------------------------------------------------------------------------------------------


def build_one(c):
    case = build_case(c)
    per_reading = {}
    for rd in READINGS:
        per_reading[rd.name] = admissible(case, rd)
    written = per_reading[READINGS[0].name]
    rec = {"id": case["id"], "family": case["family"], "title": case["title"], "model": case["model"],
           "shared_dof": f"{DOF_OF[case['model']]} at node {NODE_OF[case['model']]}",
           "supports": ([support_record(case["rest"], "AX") | {"dof": "UZ"}] if case["rest"] else [])
           + [support_record(s, case["model"]) for s in case["dof_supports"]],
           "loads": [{"node": NODE_OF[case["model"]], "component": "F" + DOF_OF[case["model"]][1],
                      **num(case["F"], "N")}]
           + ([{"node": NODE_OF[case["model"]], "component": "FZ", **num(-case["W"], "N")}] if case["rest"] else []),
           "unique": case["unique"]}
    if case["note"]:
        rec["note"] = case["note"]
    starts = starts_of(case)
    rec["starts"] = {"count": len(starts), "each": starts,
                     "expected": "the same result from every start" if case["unique"] else
                     "the determined quantities below from every start"}
    # the two counts: the complete final-state tuples, and the records the enumeration visits (one record of a
    # released rest stands for every tuple beneath it, which it rejects at once)
    allc = enumerate_case(case, READINGS[0])
    tuples = 1
    for sup in ([case["rest"]] if case["rest"] and case["rest"]["kind"] != "rigid" else []) + [x for x in case["dof_supports"] if x["kind"] != "spring"]:
        tuples *= len(STATES[sup["kind"]])
    rec["complete_final_state_tuples"] = tuples
    rec["enumeration_records_visited"] = len(allc)
    CHK.true("the records visited cover every complete tuple", case["id"], len(allc) <= tuples)
    if case["unique"]:
        for rd in READINGS:
            adm = per_reading[rd.name]
            CHK.eq("unique: exactly one admissible combination under every reading", f"{case['id']} / {rd.name}",
                   len(adm), 1)
            CHK.eq("unique: the same combination under every reading", f"{case['id']} / {rd.name}",
                   states_key(adm[0][0]), states_key(written[0][0]))
            CHK.true("unique: the combination's forces are determined", f"{case['id']} / {rd.name}",
                     all(iv.point() is not None for iv in adm[0][1]["ranges"].values()))
        key, r = written[0]
        res = {}
        for s in case["dof_supports"]:
            sid = s["id"]
            f = r["forces"].get(sid)
            if f is None:
                f = r["ranges"][sid].point()
            res[sid] = (key[sid] if s["kind"] != "spring" else "linear", f)
        a = closed_form(case)
        CHK.true("A gives a closed form for every unique case", case["id"], a is not None)
        ua, resa = a
        CHK.eq("A = B: displacement", case["id"], ua, r["u"])
        for sid in res:
            CHK.eq("A = B: state", f"{case['id']} {sid}", resa[sid][0], res[sid][0])
            CHK.eq("A = B: own force", f"{case['id']} {sid}", Q.lift(resa[sid][1]), Q.lift(res[sid][1]))
        rec["expected"] = expected_record(case, r["u"], res, r.get("rest"))
        rec["why_other_combinations_fail"] = {states_key(k): why for k, rr, why in allc if rr is None}
        # robustness: the same state when every input is replaced by its binary64 value
        b64 = {kk: Fr(float(v)) for kk, v in case["inp"].items()}
        c64 = dict(c)
        c64["F"] = Fr(float(c["F"]))
        if c["W"] is not None:
            c64["W"] = Fr(float(c["W"]))
        c64["dof_supports"] = [{kk: (Fr(float(v)) if kk in ("g", "mu", "N", "ks") else v) for kk, v in s.items()}
                               for s in c["dof_supports"]]
        adm64 = admissible(build_case(c64, b64), READINGS[3])
        CHK.true("robust: the state is unchanged with every input rounded to binary64 (strict reading)",
                 case["id"], len(adm64) == 1 and states_key(adm64[0][0]) == states_key(key))
        # robustness: the state does not depend on the stiffness within a factor of 1000 below and 2 above
        # (a check on the margins only where the state is stiffness independent: regime (i) and frictionless
        # bearing at the ground position)
        if case["model"] in ("TR", "E"):
            for fac in (Fr(1, 1000), Fr(1, 4)):
                cc = build_case(c)
                cc["k"] = cc["k"] * fac
                cc["k_rest"] = cc["k_rest"] * fac if cc["k_rest"] is not None else None
                adm_f = admissible(cc, READINGS[3])
                CHK.true("transverse: the state is the same for any tip stiffness up to the Euler-Bernoulli value "
                         "(checked at 1/4 and 1/1000 of it)", f"{case['id']} x{fac}",
                         len(adm_f) == 1 and states_key(adm_f[0][0]) == states_key(key))
    else:
        rec["admissible"] = {rd.name: [combo_record(k, r, case) for k, r in per_reading[rd.name]]
                             for rd in READINGS}
        rec["determined"] = determined(case, per_reading)
    return rec, case


def determined(case, per_reading):
    """What every admissible combination under every non-strict reading agrees on."""
    adm = [x for rd in READINGS[:3] for x in per_reading[rd.name]]
    CHK.true("not unique: some combination is admissible", case["id"], len(adm) >= 1)
    us = {r["u"] for _, r in adm}
    CHK.eq("not unique: the displacement is determined", case["id"], len(us), 1)
    u = next(iter(us))
    out = {"displacement": num(u, "m")}
    sup_sum = -(Q.lift(case["F"]) - (case["k"] + sum((s["ks"] for s in case["dof_supports"] if s["kind"] == "spring"),
                                                      Fr(0))) * u)
    out["sum of the nonlinear supports' forces on the DOF"] = num(sup_sum, "N")
    for _, r in adm:
        tot = sum((f for f in r["forces"].values()), Q()) + (r["rigid_total"] or Q())
        springs = sum((f for sid, f in r["forces"].items()
                       if any(s["id"] == sid and s["kind"] == "spring" for s in case["dof_supports"])), Q())
        CHK.true("not unique: the sum of the supports' forces is determined", case["id"],
                 (tot - springs) == sup_sum)
    anc = anchor_record(case, u)
    out["anchor_A"] = {c: num(v, "N" if c[0] == "F" else "N*m") for c, v in anc.items()}
    if case["rest"]:
        out["rest"] = "active, carrying the weight"
    # per support: the union of its force ranges over the admissible combinations (as written)
    per = {}
    for _, r in per_reading[READINGS[1].name]:
        f_rest = rest_force(case, r)
        if f_rest is not None:
            per.setdefault(case["rest"]["id"], []).append(Iv(f_rest, True, f_rest, True))
        for sid, f in r["forces"].items():
            per.setdefault(sid, []).append(Iv(f, True, f, True))
        for sid, iv in r["ranges"].items():
            per.setdefault(sid, []).append(iv)
    out["each support's force over the admissible combinations (as written, a zero reaction bears)"] = {
        sid: [iv.record() for iv in ivs] for sid, ivs in per.items()}
    out["states admitted, by reading"] = {rd.name: [k for k, _ in per_reading[rd.name]] for rd in READINGS}
    if any(r["ranges"] and any(iv.point() is None for iv in r["ranges"].values())
           for rd in READINGS for _, r in per_reading[rd.name]):
        out["strict confirmation, read with care"] = (
            "a combination listed under strict confirmation is one whose determined total lies strictly inside what "
            "its coincident rigid restraints admit together; the split among them stays undetermined, so no single "
            "support's force is established by it")
    return out


def boundary_d(chk_cases):
    """The second boundary of case D, |F| = mu N + k g: not enterable exactly (k g contains pi); stated in closed form,
    with the straddling pair at 1/256 N."""
    inp = INPUTS["AX"]
    m = model_ax(inp)
    k, g, cap = m["k"], Fr(G1), Fr(MU) * 10000
    Fstar = cap + k * g
    lo, hi = Fstar.bounds()
    F_lo = Fr(int(lo * 256), 256)
    F_hi = F_lo + Fr(1, 256)
    CHK.true("the straddling pair brackets mu N + k g", "D-NEAR", sgn(Fstar - F_lo) > 0 and sgn(F_hi - Fstar) > 0)
    return Fstar, F_lo, F_hi


def build():
    defs = case_defs()
    Fstar, F_lo, F_hi = boundary_d(None)
    shoe = lambda: [friction("friction", MU, N=10000), gap("gap+", +1, G1), gap("gap-", -1, G1)]
    defs.append({"id": "D-NEAR-II", "family": "D", "title": "Just below mu N + k g (multiple of 1/256 N): sliding, "
                 "guide open by a hair", "model": "AX", "dof_supports": shoe(), "rest": None, "W": None, "F": F_lo,
                 "unique": True, "note": None})
    defs.append({"id": "D-NEAR-III", "family": "D", "title": "Just above mu N + k g (multiple of 1/256 N): sliding, "
                 "guide closed carrying a hair", "model": "AX", "dof_supports": shoe(), "rest": None, "W": None,
                 "F": F_hi, "unique": True, "note": None})
    out_cases = []
    built = {}
    for c in defs:
        rec, case = build_one(c)
        out_cases.append(rec)
        built[c["id"]] = (rec, case)
    # the stated outcomes of the families, asserted on the records
    exp_states = {
        "A-CLOSE-POS": {"gap+": "active", "gap-": "inactive"}, "A-OPEN-POS": {"gap+": "inactive", "gap-": "inactive"},
        "B-NEG": {"gap+": "inactive", "gap-": "active"}, "C-OPP-NEG": {"rest": "active", "stop+": "inactive"},
        "C-OPP-POS": {"rest": "inactive", "stop+": "active"}, "C-SAME-NEG": {"rest": "active", "stop-": "inactive"},
        "D-N-I-POS": {"friction": "stick", "gap+": "inactive", "gap-": "inactive"},
        "D-N-II-NEG": {"friction": "slide-", "gap+": "inactive", "gap-": "inactive"},
        "D-N-III-POS": {"friction": "slide+", "gap+": "active", "gap-": "inactive"},
        "D-W-III-NEG": {"rest": "active", "friction": "slide-", "gap+": "inactive", "gap-": "active"},
        "D-NEAR-II": {"friction": "slide+", "gap+": "inactive", "gap-": "inactive"},
        "D-NEAR-III": {"friction": "slide+", "gap+": "active", "gap-": "inactive"},
        "D-LIM-T-III-POS": {"rest": "active", "friction": "slide+", "gap+": "active", "gap-": "inactive"},
        "E": {"g0p": "inactive", "f1": "stick"}, "E-GUIDE": {"g0p": "inactive", "g1n": "inactive", "f2": "stick"},
        "F-FF-ABOVE-POS": {"friction-1": "slide+", "friction-2": "slide+"},
        "F-GF-SLIDE-AWAY": {"gap+": "inactive", "friction": "slide-"},
        "F-GS-CLOSED": {"gap+": "active", "spring": "linear"},
    }
    for cid, st in exp_states.items():
        CHK.eq("the family's stated state", cid, built[cid][0]["expected"]["states"], st)
    e = built["E"][0]["expected"]
    CHK.eq("E: friction carries -500 N", "E", e["support_forces"]["f1"]["exact"], "-500")
    CHK.eq("E: no movement", "E", e["displacement"]["UZ(C)"]["exact"], "0")
    # D: the same result for the entered and the derived normal
    for reg in ("I", "II", "III"):
        for tag in ("POS", "NEG"):
            a, b = built[f"D-N-{reg}-{tag}"][0]["expected"], built[f"D-W-{reg}-{tag}"][0]["expected"]
            for sid in ("friction", "gap+", "gap-"):
                CHK.eq("D: entered and derived normal agree", f"{reg}-{tag} {sid}",
                       a["support_forces"][sid]["exact"], b["support_forces"][sid]["exact"])
    # mirror symmetry of the families with a mirrored twin
    for p, n in (("A-CLOSE-POS", "A-CLOSE-NEG"), ("D-N-I-POS", "D-N-I-NEG"), ("D-N-II-POS", "D-N-II-NEG"),
                 ("D-N-III-POS", "D-N-III-NEG"), ("F-FF-ABOVE-POS", "F-FF-ABOVE-NEG")):
        a, b = built[p][0]["expected"], built[n][0]["expected"]
        CHK.true("mirror: the negative load gives the negated displacement and forces", p,
                 list(a["displacement"].values())[0]["value"] == -list(b["displacement"].values())[0]["value"]
                 and sorted(f["value"] for f in a["support_forces"].values())
                 == sorted(-f["value"] for f in b["support_forces"].values()))
    # boundary witnesses: the admitted sets as stated in the README
    b1 = built["D-BND1-POS"][0]["determined"]["states admitted, by reading"]
    CHK.eq("D-BND1: as written (either zero reading): stick only", "D-BND1-POS",
           [x["friction"] for x in b1[READINGS[0].name]], ["stick"])
    CHK.eq("D-BND1: as written, zero bears: stick only", "D-BND1-POS",
           [x["friction"] for x in b1[READINGS[1].name]], ["stick"])
    CHK.eq("D-BND1: lax: stick and slide+", "D-BND1-POS",
           sorted(x["friction"] for x in b1[READINGS[2].name]), ["slide+", "stick"])
    CHK.eq("D-BND1: strict: none", "D-BND1-POS", b1[READINGS[3].name], [])
    for cid in ("F-FF-BETWEEN-LOW", "F-FF-BETWEEN-HIGH", "G-FF-STICK"):
        s = built[cid][0]["determined"]["states admitted, by reading"]
        CHK.eq("two friction supports below the sum: both stick, as written", cid, s[READINGS[0].name],
               [{"friction-1": "stick", "friction-2": "stick"}])
    s = built["G-OW-OW"][0]["determined"]["states admitted, by reading"]
    CHK.eq("G-OW-OW: as written, a zero reaction does not bear: three combinations", "G-OW-OW",
           len(s[READINGS[0].name]), 3)
    out = {
        "schema": "swbpipe.validation_reference/shared_dof_supports/1",
        "status": "frozen analytical reference, derived without product code and before the repair of LIM-048 "
                  "(family H added after it, by its implementer, through this generator and without product code); no "
                  "product comparison, acceptance or release is asserted",
        "independence": "Python standard library only; no product code, product output, fixture or schema read, "
                        "imported or run",
        "provenance": "all model data invented; not engineering data. Case E's geometry, section, material, supports "
                      "and load are the inputs of an invented model of the earlier independent admissibility sweep, "
                      "reused as data (its checker and results were not used); E-GUIDE adds a stop to it. Every other "
                      "model was invented for this package",
        "governing_text": [
            "execution/PKG-04/DEL-04-04/ScopeOfWork.md (state, state-switched test, friction law, REQ-009, REQ-013)",
            # LIM-048 as it stood at main 68ff7e780c; the rule is now stated in DEL-04-04 REQ-014. The
            # string below is frozen in references.json and is kept as written.
            "docs/RELEASE_LIMITATIONS_v1.0.md LIM-048 (the defect, and the repair's rule decided by Agent 0)"],
        "rule": "each support at a shared degree of freedom is judged and published on its own force: each sliding "
                "friction support carries its own force, of magnitude mu*N, opposing its slip; the one support that "
                "bears there (a closed gap, an active one-way or lift-off support, or a sticking friction support) "
                "carries the reaction at the degree of freedom less the sliding forces; every other support carries "
                "exactly zero",
        "conventions": {
            "force": "the force of the support on the pipe, along the global degree of freedom, positive in the "
                     "global axis's sense; the convention of support_reaction_component_v2 ('support-on-pipe') and of "
                     "nonlinear_support_final_reaction ('the global frame DOF reaction sign convention')",
            "states": "gap, one-way, lift-off: active | inactive (a gap is active when closed); friction: inactive | "
                      "stick | slide+ | slide- (the sign is the sign of the slip)",
            "gap": "closes_when positive_displacement: closed at u = +g, bears with a force <= 0; negative: closed at "
                   "u = -g, bears with a force >= 0",
            "one-way, lift-off": "active_when (contact_when) positive_reaction: held at u = 0, bears with a force "
                                 ">= 0, released while u >= 0; negative: the mirror",
            "exact": "a rational function of pi with rational coefficients, n(pi)/d(pi) in lowest terms (most values "
                     "reduce to a + b*pi + c/pi; F-GS-OPEN's do not); 'decimal' is 40 significant digits; 'value' is the "
                     "nearest binary64",
            "inputs": "exact decimals; the binary64 rounding of an entered input changes no state except at the "
                      "boundary witnesses (checked)"},
        "models": models_record(Fstar),
        "readings": {rd.name: {"zero reaction bears": rd.zero_bears, "zero slip may slide": rd.zero_slip,
                               "strict": rd.strict} for rd in READINGS},
        "boundary_D_II_III": {
            "F*": num(Fstar, "N"),
            "statement": "at |F| = mu N + k g the shoe slides and reaches the stop with the stop carrying exactly 0: "
                         "{slide, stop open (touch)} is admitted (touch is not penetration); {slide, stop closed "
                         "carrying 0} is admitted only if a zero reaction bears (the open reading); strict "
                         "confirmation establishes neither; the physical values are the same. F* contains pi and "
                         "cannot be entered exactly, so D-NEAR-II and D-NEAR-III straddle it at 1/256 N."},
        "cases": out_cases,
        "checks": None,
    }
    by_kind = {}
    for kd in CHK.items:
        by_kind[kd] = by_kind.get(kd, 0) + 1
    out["checks"] = {"count": len(CHK.items), "all_pass": True, "by_kind": dict(sorted(by_kind.items()))}
    return out


def models_record(Fstar):
    ax, tr, e = model_ax(INPUTS["AX"]), model_tr(INPUTS["TR"]), model_e(INPUTS["E"])
    ti = INPUTS["TR"]
    G_tr = ti["E"] / (2 * (1 + ti["nu"]))
    return {
        "AX": {
            "description": "one straight member A(0,0,0) -> S(15,0,0) m; anchor at A on all six DOF; S free; the "
                           "shared DOF is UX at S (along the member's axis). The rest of a derived normal is a one-way "
                           "support at S on UZ (active_when positive_reaction) carrying a nodal force -W on UZ at S.",
            "section": {"outside_diameter": num(INPUTS["AX"]["D"], "m"), "wall_thickness": num(INPUTS["AX"]["t"], "m"),
                        "corrosion_allowance": num(0, "m"), "A": num(ax["A"], "m^2")},
            "material": {"E": num(INPUTS["AX"]["E"], "Pa"), "nu": num(INPUTS["AX"]["nu"], "1")},
            "length": num(INPUTS["AX"]["L"], "m"),
            "k = E A / L (the same with Timoshenko and Euler-Bernoulli members)": num(ax["k"], "N/m"),
            "k g for g = 1 mm": num(ax["k"] * Fr(G1), "N"),
            "why the rest's reaction is W on every route": "S is held on UZ by the active rest and the force -W acts at "
                                                         "S; a straight member's axial and transverse responses are "
                                                         "uncoupled, so the member is not bent and the rest carries W",
        },
        "TR": {
            "description": "LIM-048's arrangement, transverse: one straight member A(0,0,0) -> S(12,0,0) m; anchor at "
                           "A; at S a one-way rest on UZ carrying -W on UZ, friction on UY with the rest's reaction as "
                           "its normal, and a guide of two opposed gaps on UY. The shared DOF is UY at S, whose "
                           "stiffness k is the cantilever's tip stiffness and depends on the beam theory.",
            "section": {"outside_diameter": num(ti["D"], "m"), "wall_thickness": num(ti["t"], "m"),
                        "corrosion_allowance": num(0, "m"), "A": num(tr["A"], "m^2"), "I": num(tr["I"], "m^4")},
            "material": {"E": num(ti["E"], "Pa"), "nu": num(ti["nu"], "1"), "G = E/(2(1+nu))": num(G_tr, "Pa")},
            "length": num(ti["L"], "m"),
            "k_EB = 3 E I / L^3 (Euler-Bernoulli; the tabulated values use it)": num(tr["k"], "N/m"),
            "k_T (Timoshenko)": "1 / (L^3/(3 E I) + L/(kappa G A)), kappa the shear coefficient of the route's "
                                "Timoshenko member, a named input this package does not derive; k_T < k_EB for every "
                                "kappa > 0",
            "closed form in k": "regime (i): u = 0 for any k; regime (iii): u = sign(F) g, closed gap = k g sign(F) "
                                "+ sign(F) mu N - F, anchor FY = -k u, MZ = -L k u",
        },
        "E": {
            "description": "the independent sweep's smallest failing model: members A(0,0,0) -> B(3,0,0) -> C(6,0,0) "
                           "m, anchor at A on all six DOF; at C on UZ a gap and a friction support (entered normal); "
                           "+500 N on UZ at C. Solved on the exact route with Timoshenko members in the sweep; the "
                           "result here does not depend on the tip stiffness or the beam theory.",
            "section": {"outside_diameter": num(INPUTS["E"]["D"], "m"), "wall_thickness": num(INPUTS["E"]["t"], "m"),
                        "corrosion_allowance": num(0, "m")},
            "material": {"E": num(INPUTS["E"]["E"], "Pa"), "nu": num(INPUTS["E"]["nu"], "1")},
            "length": num(INPUTS["E"]["L"], "m"),
            "k_EB = 3 E I / L^3 (used only to show that nothing depends on it)": num(e["k"], "N/m"),
        },
        "common": "no pressure, no self-weight, no temperature; every load is a nodal force listed per case",
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--write", action="store_true", help="rewrite references.json and SHA256SUMS")
    mode.add_argument("--check", action="store_true", help="compare frozen bytes (the default)")
    args = parser.parse_args()
    try:
        out = build()
    except CheckFailure as exc:
        print(f"check failed: {exc}", file=sys.stderr)
        return 1
    root = Path(__file__).resolve().parents[1]
    rendered = (json.dumps(out, indent=1, ensure_ascii=False) + "\n").encode("utf-8")
    files = {
        "README.md": (root / "README.md").read_bytes(),
        "generators/shared_dof_supports_reference.py": Path(__file__).read_bytes(),
        "references.json": rendered,
    }
    sums = "".join(f"{hashlib.sha256(d).hexdigest()}  {n}\n" for n, d in files.items()).encode("ascii")
    outputs = {"references.json": rendered, "SHA256SUMS": sums}
    if args.write:
        for name, data in outputs.items():
            (root / name).write_bytes(data)
    else:
        diff = [n for n, d in outputs.items() if not (root / n).is_file() or (root / n).read_bytes() != d]
        if diff:
            print("reference bytes differ: " + ", ".join(diff), file=sys.stderr)
            return 1
    print(f"{len(out['cases'])} cases, {out['checks']['count']} exact checks, frozen bytes "
          f"{'written' if args.write else 'match'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
