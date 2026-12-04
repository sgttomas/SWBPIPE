#!/usr/bin/env python3
"""Independent reference generator: the directed hanger (DEL-04-03 REQ-014; DEL-04-11 REQ-014).

Writes preload_directed.json: closed-form cases for a hanger whose record carries a
direction. A directed variable spring hanger is a spring of rate k along the unit
vector n of its record's direction plus its cold load as a constant force F_cold n on
the pipe at its node, in every load case; it carries F_cold - k n.(u - g), its
published force, which acts on the pipe along n. n is the direction in which the
hanger pushes the pipe. A directed constant-effort hanger is its force F n with no
stiffness. Four cases: (a) a spring hanger along n = (1, 0, 1)/sqrt(2); (b) an
axis-aligned spring hanger along n = (0, 0, -1); (c) a constant-effort hanger along
n = (3, 0, 4)/5; (d) the hanger of (a) whose node is loaded only across n, so that
the node moves across n and only the component of its motion along n loads the
spring.

Independence: written from the owner's reversal as Agent 0 approved it (the law
above), execution/PKG-04/DEL-04-03/ScopeOfWork.md and
execution/PKG-04/DEL-04-11/ScopeOfWork.md (REQ-014), and the brief only. It reads,
searches and imports no product code and no other generator, and shares no code with
any. Standard library only. Every value is invented.

Method: every case is one span of horizontal Euler-Bernoulli beam elements along +X
in the X-Z plane (axial deformation, shear neglected, small displacements). Each
expected value comes from a closed form written below (the axial flexibility of the
run from its axial restraint, the bending flexibility of the simply supported span,
the hanger's one equation along n, and statics) and is checked exactly against an
exact stiffness solve written here, whose spring is the 2x2 block k n n^T on the
node's (ux, uz) and whose cold load is the vector F_cold n. Equilibrium of every
solve is asserted. Arithmetic is exact in Q(sqrt 2) over rationals; pi enters through
E A and E I only and is bounded by Machin's formula; every emitted binary64 must agree
at both bounds of pi and of sqrt 2.

Usage:
    python3 generate_preload_directed.py          # write preload_directed.json
    python3 generate_preload_directed.py --check  # exit 1 if the frozen JSON differs
"""

import argparse
import json
import math
import sys
from fractions import Fraction
from pathlib import Path

SCHEMA = "swbpipe.hanger_sizing_reference.preload_directed/1"
OUT = Path(__file__).resolve().parent / "preload_directed.json"
DIGITS = 120


# ---------------------------------------------------------------- numbers


class R2:
    """a + b sqrt(2), a and b rational: exact arithmetic for the components of n."""

    __slots__ = ("a", "b")

    def __init__(self, a, b=0):
        self.a, self.b = Fraction(a), Fraction(b)

    @staticmethod
    def of(x):
        return x if isinstance(x, R2) else R2(x)

    def __add__(self, o):
        o = R2.of(o)
        return R2(self.a + o.a, self.b + o.b)

    __radd__ = __add__

    def __neg__(self):
        return R2(-self.a, -self.b)

    def __sub__(self, o):
        return self + (-R2.of(o))

    def __rsub__(self, o):
        return R2.of(o) - self

    def __mul__(self, o):
        o = R2.of(o)
        return R2(self.a * o.a + 2 * self.b * o.b, self.a * o.b + self.b * o.a)

    __rmul__ = __mul__

    def __truediv__(self, o):
        o = R2.of(o)
        norm = o.a * o.a - 2 * o.b * o.b
        assert norm != 0
        return self * R2(o.a / norm, -o.b / norm)

    def __rtruediv__(self, o):
        return R2.of(o) / self

    def __eq__(self, o):
        o = R2.of(o)
        return self.a == o.a and self.b == o.b

    def __hash__(self):
        return hash((self.a, self.b))

    def __bool__(self):
        return bool(self.a) or bool(self.b)

    def at(self, s):
        """The value with sqrt 2 replaced by the rational s."""
        return self.a + self.b * s


def machin_pi():
    one = 10 ** DIGITS

    def series(n):
        acc, p, j = 0, one // n, 0
        while p:
            acc += (p // (2 * j + 1)) * (-1 if j & 1 else 1)
            p //= n * n
            j += 1
        return acc, j

    s5, j5 = series(5)
    s239, j239 = series(239)
    mid = 16 * s5 - 4 * s239
    slack = 16 * (2 * j5 + 1) + 4 * (2 * j239 + 1)
    out = Fraction(mid - slack, one), Fraction(mid, one), Fraction(mid + slack, one)
    assert out[0] < out[1] < out[2] and float(out[1]) == math.pi
    return out


def sqrt2_bounds():
    """Rational lower and upper bounds of sqrt 2 within 10^-DIGITS."""
    one = 10 ** DIGITS
    r = math.isqrt(2 * one * one)
    lo, hi = Fraction(r, one), Fraction(r + 1, one)
    assert lo * lo < 2 < hi * hi
    return lo, hi


PI = machin_pi()
S2 = sqrt2_bounds()
ROOT2 = R2(0, 1)


def emit_float(x):
    """The binary64 nearest to x, which must be the same at both bounds of sqrt 2."""
    x = R2.of(x)
    lo, hi = float(x.at(S2[0])), float(x.at(S2[1]))
    assert lo == hi, ("a value differs between sqrt 2 bounds", lo, hi)
    return lo


# ---------------------------------------------------------------- the solve


def solve_linear(m, r):
    n = len(r)
    a = [list(m[i]) + [r[i]] for i in range(n)]
    for i in range(n):
        piv = next(j for j in range(i, n) if a[j][i])
        a[i], a[piv] = a[piv], a[i]
        inv = 1 / a[i][i]
        a[i] = [v * inv for v in a[i]]
        for j in range(n):
            if j != i and a[j][i]:
                fac = a[j][i]
                a[j] = [x - fac * y for x, y in zip(a[j], a[i])]
    return [a[i][n] for i in range(n)]


def frame_solve(xs, EA, EI, fixed, hangers, loads):
    """Horizontal beam along X through nodes at xs, DOFs ux, uz, ry per node.

    fixed: {(node, dof): 0}; hangers: [(name, node, k, (nx, nz), g, force)], each a
    spring k n n^T on the node's (ux, uz) whose base moves g along n, and the force
    n * force on the pipe (k = 0 for a constant-effort hanger); loads: [(node, dof,
    value)]. Returns ux and uz per node, the force on the pipe at each fixed DOF and
    each hanger's force along n on the pipe, force - k n.(u - g n).
    """
    n = 3 * len(xs)
    K = [[R2(0)] * n for _ in range(n)]
    P = [R2(0)] * n
    for e in range(len(xs) - 1):
        L = xs[e + 1] - xs[e]
        ka = EA / L
        c1, c2, c3, c4 = 12 * EI / L ** 3, 6 * EI / L ** 2, 4 * EI / L, 2 * EI / L
        d = [3 * e + i for i in range(6)]
        ke = [[ka, 0, 0, -ka, 0, 0], [0, c1, c2, 0, -c1, c2], [0, c2, c3, 0, -c2, c4],
              [-ka, 0, 0, ka, 0, 0], [0, -c1, -c2, 0, c1, -c2], [0, c2, c4, 0, -c2, c3]]
        for i in range(6):
            for j in range(6):
                K[d[i]][d[j]] = K[d[i]][d[j]] + ke[i][j]
    col = {"ux": 0, "uz": 1, "ry": 2}
    for node, dof, v in loads:
        P[3 * node + col[dof]] = P[3 * node + col[dof]] + v
    for _, node, k, nv, g, force in hangers:
        idx = (3 * node, 3 * node + 1)
        for i in range(2):
            for j in range(2):
                K[idx[i]][idx[j]] = K[idx[i]][idx[j]] + k * nv[i] * nv[j]
            # The cold load and the spring's moved base, both along n.
            P[idx[i]] = P[idx[i]] + nv[i] * (force + k * g)
    pres = {3 * nd + col[dof]: R2(v) for (nd, dof), v in fixed.items()}
    free = [i for i in range(n) if i not in pres]
    sol = solve_linear([[K[i][j] for j in free] for i in free],
                       [P[i] - sum((K[i][j] * v for j, v in pres.items()), R2(0)) for i in free])
    u = dict(pres)
    u.update(zip(free, sol))
    reac = {key: sum((K[3 * key[0] + col[key[1]]][j] * u[j] for j in range(n)), R2(0))
            - P[3 * key[0] + col[key[1]]] for key in fixed}
    # The spring rows of K were assembled with K; the reaction at a fixed DOF counts only
    # the beam and the supports there: no hanger shares a node with a fixed DOF here.
    for (nd, _), _ in fixed.items():
        assert all(nd != h[1] for h in hangers)
    hf = {name: force - k * (nv[0] * u[3 * node] + nv[1] * u[3 * node + 1] - g)
          for name, node, k, nv, g, force in hangers}
    for comp, c in (("ux", 0), ("uz", 1)):
        tot = (sum((v for _, dof, v in loads if dof == comp), R2(0))
               + sum((v for key, v in reac.items() if key[1] == comp), R2(0))
               + sum((hf[h[0]] * h[3][c] for h in hangers), R2(0)))
        assert tot == 0, (comp, tot)
    return ([u[3 * i] for i in range(len(xs))], [u[3 * i + 1] for i in range(len(xs))], reac, hf)


# ---------------------------------------------------------------- inputs

SEC = {"D": "0.25", "t": "0.01", "E": "200000000000", "nu": "0.3"}
XS = ["0", "2", "4", "6", "8"]
HANGER_NODE = 2  # N3

# id, description, hanger kind, authored direction, unit n (as R2 pairs), k, force,
# base movement along n, loads [(id, node index, dof, value)]
CASES = [
    ("DA-INCLINED", "(a) A variable spring hanger at N3 along n = (1, 0, 1)/sqrt(2): it pushes the pipe "
     "up and toward +X. Weight: F-A -5000 N at N2 and F-B -7000 N at N4, both along Z. Its cold load "
     "acts along n; X is restrained at N1 only, so its X component is carried axially by M1 and M2.",
     "variable_spring_hanger", [1, 0, 1], (1 / ROOT2, 1 / ROOT2), "150000", "6000", "0",
     [("F-A", 1, "uz", "-5000"), ("F-B", 3, "uz", "-7000")]),
    ("DA-DOWN", "(b) A variable spring hanger at N3 whose record's direction is {0, 0, -1}: it pushes "
     "the pipe along -Z. Uplift: F-A +5000 N at N2 and F-B +7000 N at N4 along Z. Its cold load acts "
     "along -Z, and its published force is F_cold - k n.u with n.u = -u_z.",
     "variable_spring_hanger", [0, 0, -1], (R2(0), R2(-1)), "150000", "6000", "0",
     [("F-A", 1, "uz", "5000"), ("F-B", 3, "uz", "7000")]),
    ("DA-CE", "(c) A constant-effort hanger at N3 along n = (3, 0, 4)/5, of force 6000 N and no "
     "stiffness. Weight: F-A -5000 N at N2 and F-B -7000 N at N4.",
     "constant_effort_support", [3, 0, 4], (R2(Fraction(3, 5)), R2(Fraction(4, 5))), "0", "6000", "0",
     [("F-A", 1, "uz", "-5000"), ("F-B", 3, "uz", "-7000")]),
    ("DA-ACROSS", "(d) The hanger of (a) with no other load but Q = 20000 N at N3 along "
     "m = (1, 0, -1)/sqrt(2), across n: F-QX +10000 sqrt(2) N along X and F-QZ -10000 sqrt(2) N along "
     "Z. The node moves across n (m.u is not zero); only n.u loads the spring.",
     "variable_spring_hanger", [1, 0, 1], (1 / ROOT2, 1 / ROOT2), "150000", "6000", "0",
     [("F-QX", 2, "ux", 10000 * ROOT2), ("F-QZ", 2, "uz", -10000 * ROOT2)]),
]


def props(pi):
    D, t, E = Fraction(SEC["D"]), Fraction(SEC["t"]), Fraction(SEC["E"])
    d = D - 2 * t
    return E * pi * (D * D - d * d) / 4, E * pi * (D ** 4 - d ** 4) / 64


def val(v):
    return R2.of(v) if isinstance(v, R2) else R2(Fraction(v))


def evaluate(pi):
    EA, EI = props(pi)
    xs = [Fraction(s) for s in XS]
    L = xs[-1] - xs[0]
    xh = xs[HANGER_NODE]

    def bend(xa, xb):
        """Simply supported span: deflection at xa per unit upward force at xb."""
        lo, hi = min(xa, xb), max(xa, xb)
        b = L - hi
        return b * lo * (L ** 2 - b ** 2 - lo ** 2) / (6 * EI * L)

    def axial(xa, xb):
        """X restrained at x = 0 only: X displacement at xa per unit X force at xb."""
        return min(xa, xb) / EA

    out = {}
    for cid, _, kind, _, nv, ks, fs, gs, loads in CASES:
        k, F, g = val(ks), val(fs), val(gs)
        nx, nz = nv
        assert nx * nx + nz * nz == 1
        fl = [(nd, dof, val(v)) for _, nd, dof, v in loads]
        fixed = {(0, "uz"): 0, (4, "uz"): 0, (0, "ux"): 0}
        ux, uz, reac, hf = frame_solve(xs, EA, EI, fixed, [("H", HANGER_NODE, k, nv, g, F)], fl)
        # Closed form. The node's motion under the loads alone (ux0, uz0), then the
        # hanger's one equation along n: Fs = F - k (n.u - g), with
        # n.u = n.u0 + Fs (nx^2 a_hh + nz^2 f_hh).
        ux0 = sum((v * axial(xh, xs[nd]) for nd, dof, v in fl if dof == "ux"), R2(0))
        uz0 = sum((v * bend(xh, xs[nd]) for nd, dof, v in fl if dof == "uz"), R2(0))
        ahh, fhh = axial(xh, xh), bend(xh, xh)
        Fs = (F - k * (nx * ux0 + nz * uz0) + k * g) / (1 + k * (nx * nx * ahh + nz * nz * fhh))
        assert hf["H"] == Fs
        # Every node from the flexibilities, the hanger's force entering as Fs n.
        for i, x in enumerate(xs):
            cx = sum((v * axial(x, xs[nd]) for nd, dof, v in fl if dof == "ux"), R2(0)) + Fs * nx * axial(x, xh)
            cz = sum((v * bend(x, xs[nd]) for nd, dof, v in fl if dof == "uz"), R2(0)) + Fs * nz * bend(x, xh)
            assert ux[i] == cx and uz[i] == cz, (cid, i)
        # Statics: the vertical end forces by moments, the axial force at N1.
        vz = [(xs[nd], v) for nd, dof, v in fl if dof == "uz"] + [(xh, Fs * nz)]
        R5 = -sum((v * x for x, v in vz), R2(0)) / L
        R1 = -sum((v for _, v in vz), R2(0)) - R5
        RX = -sum((v for _, dof, v in fl if dof == "ux"), R2(0)) - Fs * nx
        assert reac[(0, "uz")] == R1 and reac[(4, "uz")] == R5 and reac[(0, "ux")] == RX
        # The cold load counts once along n: a plain spring of rate k along n and a
        # separately applied force F n solve the same.
        ux_t, uz_t, reac_t, hf_t = frame_solve(
            xs, EA, EI, fixed, [("H", HANGER_NODE, k, nv, g, R2(0))],
            fl + [(HANGER_NODE, "ux", F * nx), (HANGER_NODE, "uz", F * nz)])
        assert ux_t == ux and uz_t == uz and reac_t == reac and hf_t["H"] + F == Fs
        nu = nx * ux[HANGER_NODE] + nz * uz[HANGER_NODE]
        mu = nz * ux[HANGER_NODE] - nx * uz[HANGER_NODE]  # m = (nz, -nx): across n in X-Z
        out[cid] = {"ux": ux, "uz": uz, "Fs": Fs, "n": (nx, nz), "R": {"S-1": R1, "S-5": R5, "G-1": RX},
                    "n_dot_u": nu, "m_dot_u": mu, "F": F, "k": k}
    return out


def stated_checks(res):
    # (b) is (a)'s weight case mirrored about the X axis with no X component: a hanger
    # pushing along -Z carries F_cold - k n.u with n.u = -u_z, positive here.
    b = res["DA-DOWN"]
    assert b["n_dot_u"] == -b["uz"][HANGER_NODE] and b["Fs"].b == 0 and b["Fs"].a > 0
    # (c) has no stiffness: its force is exactly F n.
    assert res["DA-CE"]["Fs"] == res["DA-CE"]["F"]
    # (d): the node moves across n, and the spring sees n.u only.
    d = res["DA-ACROSS"]
    assert d["m_dot_u"] != 0
    assert d["Fs"] == d["F"] - d["k"] * d["n_dot_u"]


# ---------------------------------------------------------------- emit

NULL_RULE = ("In an expected block, a null or an absent member means that this reference supplies no "
             "expectation for that quantity; a product comparison must not assert that the product "
             "publishes nothing there.")

BASIS = (
    "Independent reference for the directed hanger (DEL-04-03 REQ-014; DEL-04-11 REQ-014), the law as "
    "the owner's reversal requires it: a hanger record may carry a direction, and n, its unit vector, "
    "is the direction in which the hanger pushes the pipe. A variable spring hanger is a spring of rate "
    "k along n plus its cold load F_cold as a constant force F_cold n on the pipe at its node, in every "
    "load case; it carries Fs = F_cold - k n.(u - g n), where u is the node's displacement from the "
    "drawn geometry and g the displacement of the spring's base along n (zero here), and Fs is its "
    "published force, acting on the pipe along n (its global components Fs n). A constant-effort "
    "hanger is its force F n with no stiffness. With no direction, n is the positive axis of the "
    "hanger's stiffness DOF (preload.json). Straight horizontal Euler-Bernoulli beams along +X in the "
    "X-Z plane with axial deformation, shear neglected, small displacements, one circular tube "
    "section: d = D - 2t, A = pi (D^2 - d^2)/4, I = pi (D^4 - d^4)/64. Z is vertical, positive up; SI "
    "units (m, N, Pa, N/m). Every load is a stored nodal force; no self-weight is generated. Every "
    "published support force is the force the support exerts on the pipe, by global component. "
    "Arithmetic is exact in Q(sqrt 2); values containing E A or E I contain pi, and every value is "
    "computed at rational lower and upper bounds of pi (Machin's formula) and of sqrt 2 (120 digits) "
    "and emitted rounded to the nearest binary64, which agrees at every bound. Each closed form agrees "
    "exactly with a stiffness solve written in the generator. Every value is invented. See README.md "
    "for the derivations. " + NULL_RULE)

MODEL_DESC = (
    "One 8 m span. Nodes N1..N5 at x = 0, 2, 4, 6, 8 m; members M1..M4; S-1 (N1) and S-5 (N5) rigid "
    "UZ; G-1 (N1: UX, UY, RX) and G-5 (N5: UY) restrain the out-of-plane and axial motion, UX at N1 "
    "only. The hanger is at N3 (x = 4). Closed forms: the bending flexibility of the simply supported "
    "span, f(x, a) = b x (L^2 - b^2 - x^2) / (6 E I L) with b = L - a and x <= a (symmetric); the axial "
    "flexibility from the restraint at N1, a(x, a) = min(x, a) / (E A); the hanger's equation along n, "
    "Fs (1 + k (n_x^2 a(4, 4) + n_z^2 f(4, 4))) = F_cold - k (n_x u_x0 + n_z u_z0) + k g, with (u_x0, "
    "u_z0) the node's motion under the loads alone; every node then from the flexibilities with the "
    "hanger's force Fs n added; S-1 and S-5 by moments, G-1's X force by the X sum.")


def emit(res):
    cases = []
    for cid, desc, kind, authored, nv, ks, fs, gs, loads in CASES:
        r = res[cid]
        nx, nz = r["n"]
        entry = {
            "id": cid, "description": desc,
            "hanger": {"id": "H-3", "node": "N3", "kind": kind,
                       "authored_direction": {"x": authored[0], "y": authored[1], "z": authored[2]},
                       "unit_direction": [emit_float(nx), 0.0, emit_float(nz)],
                       "stiffness_n_per_m": float(Fraction(ks)) if kind == "variable_spring_hanger" else None,
                       "cold_load_n" if kind == "variable_spring_hanger" else "constant_load_n": float(Fraction(fs))},
            "loads": [{"id": lid, "node": "N%d" % (nd + 1), "direction": "+X" if dof == "ux" else "+Z",
                       "value_n": emit_float(val(v))} for lid, nd, dof, v in loads],
            "expected": {
                "u_nodes_m": {"N%d" % (i + 1): {"ux": emit_float(r["ux"][i]), "uz": emit_float(r["uz"][i])}
                              for i in range(len(XS))},
                "hanger_force_along_n_n": emit_float(r["Fs"]),
                "hanger_force_components_n": {"Fx": emit_float(r["Fs"] * nx), "Fy": 0.0, "Fz": emit_float(r["Fs"] * nz)},
                "applied_force_along_n_n": float(Fraction(fs)),
                "n_dot_u_m": emit_float(r["n_dot_u"]),
                "across_n_dot_u_m": emit_float(r["m_dot_u"]),
                "support_force_n": {"S-1": {"Fz": emit_float(r["R"]["S-1"])},
                                    "S-5": {"Fz": emit_float(r["R"]["S-5"])},
                                    "G-1": {"Fx": emit_float(r["R"]["G-1"])}},
            },
        }
        cases.append(entry)
    return {
        "schema": SCHEMA, "basis": BASIS,
        "model": {
            "id": "D-A", "description": MODEL_DESC,
            "section": {"outside_diameter_m": float(Fraction(SEC["D"])), "wall_thickness_m": float(Fraction(SEC["t"])),
                        "elastic_modulus_pa": float(Fraction(SEC["E"])), "poisson_ratio": float(Fraction(SEC["nu"]))},
            "nodes": {"N%d" % (i + 1): [float(Fraction(x)), 0.0, 0.0] for i, x in enumerate(XS)},
            "members": [{"id": "M%d" % (i + 1), "end_nodes": ["N%d" % (i + 1), "N%d" % (i + 2)]} for i in range(len(XS) - 1)],
            "supports": [{"id": "S-1", "node": "N1", "kind": "rigid", "dofs": ["UZ"]},
                         {"id": "S-5", "node": "N5", "kind": "rigid", "dofs": ["UZ"]},
                         {"id": "G-1", "node": "N1", "kind": "rigid", "dofs": ["UX", "UY", "RX"]},
                         {"id": "G-5", "node": "N5", "kind": "rigid", "dofs": ["UY"]}],
        },
        "cases": cases,
    }


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--check", action="store_true", help="exit 1 if the frozen JSON differs from a fresh generation")
    args = ap.parse_args()
    res = evaluate(PI[1])
    stated_checks(res)
    doc = emit(res)
    for p in (PI[0], PI[2]):
        bound = evaluate(p)
        stated_checks(bound)
        assert emit(bound) == doc, "a value differs between pi bounds"
    text = json.dumps(doc, indent=2, ensure_ascii=False) + "\n"
    if args.check:
        if not OUT.exists() or OUT.read_text(encoding="utf-8") != text:
            print("preload_directed.json differs from a fresh generation", file=sys.stderr)
            return 1
        print("preload_directed.json matches")
        return 0
    OUT.write_text(text, encoding="utf-8")
    print("wrote", OUT.name)
    return 0


if __name__ == "__main__":
    sys.exit(main())
