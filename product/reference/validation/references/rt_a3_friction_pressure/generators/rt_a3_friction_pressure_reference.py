#!/usr/bin/env python3
"""F-2b: a friction shoe on a one-way rest under pressure, on the exact route.

The model is RT-A3's O-1 (`validation/references/rt_a3_nonlinear`): a riser, a
realized 90-degree bend (k = 2), a run with a one-way rest on UZ at S and a
capped end C, pressurized with both terminals transferring to the wall. This
set adds a friction shoe on UX at S, mu = 3/10, whose normal is derived from
that rest (DEL-04-04, friction normal source). Three cases:

  O1-VAC with a small lateral load    rest active, shoe sticking;
  O1-VAC with a large lateral load    rest active, shoe sliding;
  O1-LIFT                             rest lifted by pressure growth, shoe inactive.

Standard-library Python 3 only. This generator imports, reads and runs no
product code, product output, fixture or schema, and reads no file other than
the ones it writes. All inputs are invented (O-1's, and mu and the lateral
loads here).

Every value is exact in Q(pi): a quotient of polynomials in pi with rational
coefficients. pi is transcendental, so a nonzero such quotient is nonzero at
pi; its sign is decided by a rational enclosure of pi (Machin's formula with
alternating-series remainders). `value` is the binary64 nearest, emitted only
when both ends of the enclosure round to the same double.

Pressure. Both terminals transfer to the wall, so on the closed line the
pressure loads (caps and the bend's wall load) are self-equilibrated and the
pressure acts on the pipe only through the axial eigenstrain
eps_p = (1 - 2 nu) p A_i / (E A_n) in every member, straight or curved. Its
stress-free field is the homothetic expansion about the anchor,
u_free(P) = eps_p (P - A), with no rotation (O-1's design, rt_a3_nonlinear).

Two formulations, written separately, solve every combination of states:

  A  the force method: the flexibility at S of the line rooted at A, by
     unit-load integrals along the riser, the arc (Wallis integrals of
     cos^a sin^b over the quarter circle) and the run, integrated generically;
     u(S) = u_free(S) + f (P + R), with the support forces R as redundants;
  B  direct stiffness: a planar frame over A, B1, B2, S, C with standard
     Euler-Bernoulli straight elements and an arc element whose stiffness is
     the inverse of the arc's closed-form cantilever flexibility, written out
     by hand, mapped by equilibrium; pressure enters as the eigenstrain's
     equivalent nodal loads K_e u_free,e; solved by exact Gauss-Jordan.

Each state is judged against DEL-04-04's state law with strict inequalities.
Formulation B's enumeration covers derived normals in both signs beta (as
rt_a3_nonlinear's does): a sliding force -d*mu*beta*R_source.

Modes:
  python3 -I -B rt_a3_friction_pressure_reference.py          check frozen bytes
  python3 -I -B rt_a3_friction_pressure_reference.py --write  rewrite on purpose
"""
import argparse
import hashlib
import json
import sys
from fractions import Fraction as F
from itertools import product
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE.parent
REFERENCES = "references.json"
HASHED = ("README.md", "generators/rt_a3_friction_pressure_reference.py", REFERENCES)
CHECKS = []


def check(label, condition):
    CHECKS.append(label)
    if not condition:
        raise SystemExit(f"CHECK FAILED: {label}")


# ----------------------------------------------------------------------------- pi enclosure
def _atan_inv_bounds(x, terms):
    s, sign = F(0), 1
    for k in range(terms):
        s += sign * F(1, (2 * k + 1) * x ** (2 * k + 1))
        sign = -sign
    nxt = F(1, (2 * terms + 1) * x ** (2 * terms + 1))
    return (s, s + nxt) if terms % 2 == 0 else (s - nxt, s)


_a5, _a239 = _atan_inv_bounds(5, 80), _atan_inv_bounds(239, 40)
PI_LO = 16 * _a5[0] - 4 * _a239[1]
PI_HI = 16 * _a5[1] - 4 * _a239[0]
check("pi enclosure narrower than 1e-100 and about 3.14159", PI_HI - PI_LO < F(1, 10 ** 100) and F(314159, 100000) < PI_LO < PI_HI < F(314160, 100000))


# ----------------------------------------------------------------------------- Q(pi)
def p_trim(a):
    a = list(a)
    while a and a[-1] == 0:
        a.pop()
    return tuple(a)


def p_add(a, b):
    n = max(len(a), len(b))
    return p_trim([(a[i] if i < len(a) else 0) + (b[i] if i < len(b) else 0) for i in range(n)])


def p_neg(a):
    return tuple(-x for x in a)


def p_mul(a, b):
    if not a or not b:
        return ()
    out = [F(0)] * (len(a) + len(b) - 1)
    for i, x in enumerate(a):
        if x:
            for j, y in enumerate(b):
                out[i + j] += x * y
    return p_trim(out)


def p_divmod(a, b):
    a = list(a)
    qt = [F(0)] * max(len(a) - len(b) + 1, 1)
    while len(a) >= len(b) and a:
        c = a[-1] / b[-1]
        k = len(a) - len(b)
        qt[k] = c
        for i, y in enumerate(b):
            a[i + k] -= c * y
        a = list(p_trim(a))
    return p_trim(qt), tuple(a)


def p_gcd(a, b):
    while b:
        a, b = b, p_divmod(a, b)[1]
    return tuple(x / a[-1] for x in a) if a else (F(1),)


def p_interval(a, lo, hi):
    """Interval enclosure of a(pi) for pi in [lo, hi] (lo > 0), by Horner."""
    rlo = rhi = F(0)
    for c in reversed(a):
        cands = [rlo * lo, rlo * hi, rhi * lo, rhi * hi]
        rlo, rhi = min(cands) + c, max(cands) + c
    return rlo, rhi


class QPi:
    __slots__ = ("n", "d")

    def __init__(self, n, d=(F(1),)):
        n, d = p_trim(F(x) for x in n), p_trim(F(x) for x in d)
        assert d, "zero denominator"
        if not n:
            self.n, self.d = (), (F(1),)
            return
        g = p_gcd(n, d)
        if len(g) > 1:
            n, d = p_divmod(n, g)[0], p_divmod(d, g)[0]
        lc = d[-1]
        self.n, self.d = tuple(x / lc for x in n), tuple(x / lc for x in d)

    @staticmethod
    def of(x):
        return x if isinstance(x, QPi) else QPi((F(x),))

    def __add__(self, o):
        o = QPi.of(o)
        return QPi(p_add(p_mul(self.n, o.d), p_mul(o.n, self.d)), p_mul(self.d, o.d))

    __radd__ = __add__

    def __neg__(self):
        return QPi(p_neg(self.n), self.d)

    def __sub__(self, o):
        return self + (-QPi.of(o))

    def __rsub__(self, o):
        return QPi.of(o) - self

    def __mul__(self, o):
        o = QPi.of(o)
        return QPi(p_mul(self.n, o.n), p_mul(self.d, o.d))

    __rmul__ = __mul__

    def __truediv__(self, o):
        o = QPi.of(o)
        assert o.n, "division by zero"
        return QPi(p_mul(self.n, o.d), p_mul(self.d, o.n))

    def __rtruediv__(self, o):
        return QPi.of(o) / self

    def __eq__(self, o):
        o = QPi.of(o)
        return self.n == o.n and self.d == o.d

    def __hash__(self):
        return hash((self.n, self.d))

    def is_zero(self):
        return not self.n

    def sign(self):
        if not self.n:
            return 0
        lo, hi = PI_LO, PI_HI
        for _ in range(4):
            a = p_interval(self.n, lo, hi)
            b = p_interval(self.d, lo, hi)
            if (a[0] > 0 or a[1] < 0) and (b[0] > 0 or b[1] < 0):
                return (1 if a[0] > 0 else -1) * (1 if b[0] > 0 else -1)
            raise SystemExit("sign of a nonzero Q(pi) value not decided by the enclosure; widen the series")
        return None

    def __lt__(self, o):
        return (self - o).sign() < 0

    def __gt__(self, o):
        return (self - o).sign() > 0

    def __le__(self, o):
        return (self - o).sign() <= 0

    def __ge__(self, o):
        return (self - o).sign() >= 0

    def __abs__(self):
        return -self if self.sign() < 0 else self

    def enclosure(self):
        a = p_interval(self.n, PI_LO, PI_HI)
        b = p_interval(self.d, PI_LO, PI_HI)
        cands = [x / y for x in a for y in b]
        return min(cands), max(cands)

    def value(self):
        lo, hi = self.enclosure()
        a, b = float(lo), float(hi)
        return a if a == b else None

    def text(self):
        """Integer-coefficient form, e.g. (a*pi + b)/(c*pi + d), highest power first."""
        from math import gcd

        if not self.n:
            return "0"
        lcm = 1
        for c in self.n + self.d:
            lcm = lcm * c.denominator // gcd(lcm, c.denominator)
        ni = [int(c * lcm) for c in self.n]
        di = [int(c * lcm) for c in self.d]
        g = 0
        for c in ni + di:
            g = gcd(g, abs(c))
        ni, di = [c // g for c in ni], [c // g for c in di]

        def ptxt(a):
            terms = []
            for k in range(len(a) - 1, -1, -1):
                c = a[k]
                if c == 0:
                    continue
                mag = abs(c)
                body = str(mag) if k == 0 else ((f"{mag}*" if mag != 1 else "") + ("pi" if k == 1 else f"pi^{k}"))
                terms.append(("- " if c < 0 else "+ ") + body)
            out = " ".join(terms)
            return out[2:] if out.startswith("+ ") else "-" + out[2:]

        if di == [1]:
            return ptxt(ni)
        if len(ni) == 1 and len(di) == 1:
            return f"{ni[0]}/{di[0]}"
        return f"({ptxt(ni)})/({ptxt(di)})"


PI = QPi((F(0), F(1)))
Z = QPi(())
ONE = QPi((F(1),))


def gauss_solve(M, b):
    n = len(M)
    aug = [list(row) + [rhs] for row, rhs in zip(M, b)]
    for col in range(n):
        piv = next((r for r in range(col, n) if not aug[r][col].is_zero()), None)
        if piv is None:
            return None
        aug[col], aug[piv] = aug[piv], aug[col]
        pv = aug[col][col]
        aug[col] = [v / pv for v in aug[col]]
        for r in range(n):
            if r != col and not aug[r][col].is_zero():
                fct = aug[r][col]
                aug[r] = [x - fct * y for x, y in zip(aug[r], aug[col])]
    return [row[n] for row in aug]


# ----------------------------------------------------------------------------- O-1 inputs (rt_a3_nonlinear)
E = F(2 * 10 ** 11)
NU = F(3, 10)
D_OUT, WALL = F(1, 5), F(1, 100)
R_IN = D_OUT / 2 - WALL
A_N = QPi((0, (D_OUT ** 2 - (2 * R_IN) ** 2) / 4))      # 19*pi/10^4
I_S = QPi((0, (D_OUT ** 4 - (2 * R_IN) ** 4) / 64))     # 3439*pi/(4*10^8)
A_I = QPi((0, R_IN ** 2))                                # 81*pi/10^4
check("A_n = 19*pi/10^4", A_N == QPi((0, F(19, 10 ** 4))))
check("I = 3439*pi/(4*10^8)", I_S == QPi((0, F(3439, 4 * 10 ** 8))))
check("A_i = 81*pi/10^4", A_I == QPi((0, F(81, 10 ** 4))))
EI = E * I_S
EA = E * A_N
H, RB, A_RUN, C_RUN = F(1), F(3, 10), F(1), F(1, 2)   # riser, bend radius, run to S, run S to C
K_BEND = F(2)
MU = F(3, 10)
NODES = {"A": (F(0), F(0)), "B1": (F(0), H), "B2": (RB, H + RB), "S": (RB + A_RUN, H + RB), "C": (RB + A_RUN + C_RUN, H + RB)}
ARC_CENTER = (RB, H)


def eps_p(p):
    v = (1 - 2 * NU) * p * A_I / (E * A_N)
    check(f"eps_p at p = {p} Pa is rational ({v.text()})", len(v.n) == 1 and v.d == (F(1),))
    return v.n[0]


check("eps_p at 10 MPa = 81/950000 (O-1)", eps_p(F(10 ** 7)) == F(81, 950000))


# ----------------------------------------------------------------------------- formulation A: unit-load integrals
def wallis(a, b):
    """Integral over [0, pi/2] of cos^a sin^b, as a QPi."""
    if a >= 2:
        return F(a - 1, a + b) * wallis(a - 2, b)
    if b >= 2:
        return F(b - 1, a + b) * wallis(a, b - 2)
    return {(0, 0): QPi((0, F(1, 2))), (1, 0): ONE, (0, 1): ONE, (1, 1): QPi((F(1, 2),))}[(a, b)]


def flex_at(target):
    """Flexibility at `target` (a point on the line) of the line rooted at A, for
    generalized forces (Fx, Fz, My) there; the path is riser, arc, run.
    Internal moment about +Y at Q: M = (T - Q)_z Fx - (T - Q)_x Fz + My;
    axial force N = F . t (tension positive)."""
    tx, tz = target
    f = [[Z] * 3 for _ in range(3)]

    def straight(p0, p1, kfac):
        # Q = p0 + s*e, s in [0, Ls]; integrand terms are polynomials in s.
        Ls = abs(p1[0] - p0[0]) + abs(p1[1] - p0[1])
        e = ((p1[0] - p0[0]) / Ls, (p1[1] - p0[1]) / Ls)
        # m_i(s) = c0 + c1 s; n_i constant.
        ms = [((tz - p0[1]), -e[1]), (-(tx - p0[0]), e[0]), (F(1), F(0))]
        ns = [e[0], e[1], F(0)]
        for i in range(3):
            for j in range(3):
                a0, a1 = ms[i]
                b0, b1 = ms[j]
                # integral of (a0 + a1 s)(b0 + b1 s) ds over [0, Ls]
                im = a0 * b0 * Ls + (a0 * b1 + a1 * b0) * Ls ** 2 / 2 + a1 * b1 * Ls ** 3 / 3
                f[i][j] = f[i][j] + kfac * im / EI + ns[i] * ns[j] * Ls / EA

    def arc(kfac):
        # Q(t) = center + R(-cos t, sin t), t in [0, pi/2]; tangent (sin t, cos t); ds = R dt.
        cx, cz = ARC_CENTER
        # m_i = c + cc*cos + cs*sin; n_i = nc*cos + ns*sin
        ms = [((tz - cz), F(0), -RB), (-(tx - cx), -RB, F(0)), (F(1), F(0), F(0))]
        ns = [(F(0), F(1)), (F(1), F(0)), (F(0), F(0))]

        def integ(p, q_):
            # p, q_: dicts {(a, b): coeff} of cos^a sin^b
            tot = Z
            for (a1, b1), c1 in p.items():
                for (a2, b2), c2 in q_.items():
                    if c1 and c2:
                        tot = tot + c1 * c2 * wallis(a1 + a2, b1 + b2)
            return tot

        for i in range(3):
            for j in range(3):
                mi = {(0, 0): ms[i][0], (1, 0): ms[i][1], (0, 1): ms[i][2]}
                mj = {(0, 0): ms[j][0], (1, 0): ms[j][1], (0, 1): ms[j][2]}
                ni = {(1, 0): ns[i][0], (0, 1): ns[i][1]}
                nj = {(1, 0): ns[j][0], (0, 1): ns[j][1]}
                f[i][j] = f[i][j] + RB * (kfac * integ(mi, mj) / EI + integ(ni, nj) / EA)

    straight(NODES["A"], NODES["B1"], 1)
    arc(K_BEND)
    if target != NODES["B2"]:
        straight(NODES["B2"], target, 1)
    return f


F_S = flex_at(NODES["S"])
# O-1's printed vertical flexibility at S.
F_SS_O1 = (F(A_RUN) ** 3 / 3 + K_BEND * RB * (A_RUN ** 2 * PI / 2 + 2 * A_RUN * RB + RB ** 2 * PI / 4) + H * (A_RUN + RB) ** 2) / EI + (RB * PI / 4 + H) / EA
check("f_SS (formulation A) equals O-1's printed closed form", F_S[1][1] == F_SS_O1)
for i in range(3):
    for j in range(3):
        check(f"formulation A flexibility symmetric ({i},{j})", F_S[i][j] == F_S[j][i])


# ----------------------------------------------------------------------------- formulation B: planar direct stiffness
DOF = ("UX", "UZ", "RY")
NAMES = list(NODES)


def gdof(node, d):
    return 3 * NAMES.index(node) + DOF.index(d)


def straight_stiffness(p0, p1):
    """Standard Euler-Bernoulli planar element (axial + bending in X-Z, rotation about +Y),
    in global axes. Local x along the member, local z = x cross Y; a positive
    rotation about Y gives dw/dx = -theta."""
    Ls = abs(p1[0] - p0[0]) + abs(p1[1] - p0[1])
    cx, cz = (p1[0] - p0[0]) / Ls, (p1[1] - p0[1]) / Ls
    # local z = x cross Y = (cx,0,cz) x (0,1,0) = (-cz, 0, cx)
    ea, c12, c6, c4, c2 = EA / Ls, 12 * EI / Ls ** 3, 6 * EI / Ls ** 2, 4 * EI / Ls, 2 * EI / Ls
    # local order (u1, w1, th1, u2, w2, th2)
    kl = [[Z] * 6 for _ in range(6)]
    kl[0][0] = kl[3][3] = ea
    kl[0][3] = kl[3][0] = -ea
    blk = [[c12, -c6, -c12, -c6], [-c6, c4, c6, c2], [-c12, c6, c12, c6], [-c6, c2, c6, c4]]
    ids = [1, 2, 4, 5]
    for a in range(4):
        for b in range(4):
            kl[ids[a]][ids[b]] = blk[a][b]
    # global (UX, UZ, RY) -> local (u, w, th): u = cx UX + cz UZ; w = -cz UX + cx UZ; th = RY
    T3 = [[cx, cz, F(0)], [-cz, cx, F(0)], [F(0), F(0), F(1)]]
    T = [[F(0)] * 6 for _ in range(6)]
    for blk_ in (0, 3):
        for i in range(3):
            for j in range(3):
                T[blk_ + i][blk_ + j] = T3[i][j]
    kt = [[sum((kl[i][m] * T[m][j] for m in range(6) if T[m][j] != 0), Z) for j in range(6)] for i in range(6)]
    return [[sum((T[m][i] * kt[m][j] for m in range(6) if T[m][i] != 0), Z) for j in range(6)] for i in range(6)]


def arc_flex_closed_form():
    """The quarter-circle arc B1 -> B2, clamped at B1, generalized forces (Fx, Fz, My)
    at B2: closed form written out by hand (k on bending, axial unmodified, no shear)."""
    R, k = RB, K_BEND
    fxx = k * R ** 3 * (3 * PI / 4 - 2) / EI + R * PI / (4 * EA)
    fxz = -k * R ** 3 / (2 * EI) + R / (2 * EA)
    fxm = k * R ** 2 * (PI / 2 - 1) / EI
    fzz = k * R ** 3 * PI / (4 * EI) + R * PI / (4 * EA)
    fzm = -k * R ** 2 / EI
    fmm = k * R * PI / (2 * EI)
    return [[fxx, fxz, fxm], [fxz, fzz, fzm], [fxm, fzm, fmm]]


def inv3(m):
    sol = []
    for c in range(3):
        e = [ONE if i == c else Z for i in range(3)]
        sol.append(gauss_solve([list(r) for r in m], e))
    return [[sol[c][r] for c in range(3)] for r in range(3)]


def stiffness_from_flex(fl, p0, p1):
    """Element stiffness from the end-j flexibility (clamped at i), by equilibrium:
    F_i = -G F_j, G = [[1,0,0],[0,1,0],[rz,-rx,1]], r = p1 - p0."""
    kjj = inv3(fl)
    rx, rz = p1[0] - p0[0], p1[1] - p0[1]
    Gm = [[ONE, Z, Z], [Z, ONE, Z], [QPi.of(rz), QPi.of(-rx), ONE]]

    def mm(a, b):
        return [[sum((a[i][k] * b[k][j] for k in range(3)), Z) for j in range(3)] for i in range(3)]

    def tr(a):
        return [[a[j][i] for j in range(3)] for i in range(3)]

    kij = [[-x for x in r] for r in mm(Gm, kjj)]
    kii = mm(mm(Gm, kjj), tr(Gm))
    kji = tr(kij)
    K = [[Z] * 6 for _ in range(6)]
    for i in range(3):
        for j in range(3):
            K[i][j], K[i][3 + j], K[3 + i][j], K[3 + i][3 + j] = kii[i][j], kij[i][j], kji[i][j], kjj[i][j]
    return K


def rigid_modes(p0, p1):
    out = []
    for mode in ((1, 0, 0), (0, 1, 0)):
        out.append([QPi.of(mode[0]), QPi.of(mode[1]), Z] * 2)
    # a small rotation theta about +Y moves a point (x, z) by (z*theta, -x*theta)
    out.append([QPi.of(p0[1]), QPi.of(-p0[0]), ONE, QPi.of(p1[1]), QPi.of(-p1[0]), ONE])
    return out


def element_checks():
    # The flexibility-to-stiffness map reproduces the standard straight element.
    p0, p1 = (F(0), F(0)), (F(2), F(0))
    L = F(2)
    fl = [[L / EA, Z, Z], [Z, L ** 3 / (3 * EI), -L ** 2 / (2 * EI)], [Z, -L ** 2 / (2 * EI), L / EI]]
    # Sign of the coupling: a +Z tip force on a +X cantilever turns Z toward -X (RY < 0).
    ks = straight_stiffness(p0, p1)
    kf = stiffness_from_flex(fl, p0, p1)
    check("flexibility-to-stiffness map reproduces the standard straight element", ks == kf)
    arc = stiffness_from_flex(arc_flex_closed_form(), NODES["B1"], NODES["B2"])
    check("arc stiffness symmetric", all(arc[i][j] == arc[j][i] for i in range(6) for j in range(6)))
    for mode in rigid_modes(NODES["B1"], NODES["B2"]):
        check("arc stiffness annihilates a rigid mode", all(sum((arc[i][j] * mode[j] for j in range(6)), Z).is_zero() for i in range(6)))
    # The hand closed form equals formulation A's generic integration at B2.
    fa = flex_at(NODES["B2"])
    # Riser contribution at B2 subtracted: flexibility is additive along the path to B2.
    fr = flex_riser_at_b2()
    for i in range(3):
        for j in range(3):
            check(f"arc closed form ({i},{j}) equals generic integration (riser removed)", arc_flex_closed_form()[i][j] == fa[i][j] - fr[i][j])
    return arc


def flex_riser_at_b2():
    """Riser-only flexibility for forces at B2, transported rigidly through the arc
    (the arc's own deformation excluded): the same unit-load integral over the riser."""
    tx, tz = NODES["B2"]
    f = [[Z] * 3 for _ in range(3)]
    Ls = H
    ms = [(tz - 0, F(-1)), (-(tx - 0), F(0)), (F(1), F(0))]
    ns = [F(0), F(1), F(0)]
    for i in range(3):
        for j in range(3):
            a0, a1 = ms[i]
            b0, b1 = ms[j]
            im = a0 * b0 * Ls + (a0 * b1 + a1 * b0) * Ls ** 2 / 2 + a1 * b1 * Ls ** 3 / 3
            f[i][j] = f[i][j] + im / EI + ns[i] * ns[j] * Ls / EA
    return f


ARC_K = element_checks()


def assemble():
    n = 3 * len(NAMES)
    K = [[Z] * n for _ in range(n)]
    elements = [("A", "B1", straight_stiffness(NODES["A"], NODES["B1"])),
                ("B1", "B2", ARC_K),
                ("B2", "S", straight_stiffness(NODES["B2"], NODES["S"])),
                ("S", "C", straight_stiffness(NODES["S"], NODES["C"]))]
    for a, b, ke in elements:
        ids = [gdof(a, d) for d in DOF] + [gdof(b, d) for d in DOF]
        for i in range(6):
            for j in range(6):
                K[ids[i]][ids[j]] = K[ids[i]][ids[j]] + ke[i][j]
    return K, elements


K_GLOBAL, ELEMENTS = assemble()
N_DOF = len(K_GLOBAL)


def u_free(ep):
    """Homothetic expansion about A: (eps (x - xA), eps (z - zA), 0) at each node."""
    u = [Z] * N_DOF
    for nm, (x, z) in NODES.items():
        u[gdof(nm, "UX")] = QPi.of(ep * x)
        u[gdof(nm, "UZ")] = QPi.of(ep * z)
    return u


def pressure_loads(ep):
    """Equivalent nodal loads of the eigenstrain: sum over elements of K_e u_free,e."""
    uf = u_free(ep)
    f = [Z] * N_DOF
    for a, b, ke in ELEMENTS:
        ids = [gdof(a, d) for d in DOF] + [gdof(b, d) for d in DOF]
        ue = [uf[i] for i in ids]
        for i in range(6):
            f[ids[i]] = f[ids[i]] + sum((ke[i][j] * ue[j] for j in range(6)), Z)
    return f


# ----------------------------------------------------------------------------- supports, states, law
REST = {"id": "rest S", "kind": "one_way", "s": 1}
SHOE = {"id": "shoe S", "kind": "friction", "mu": MU, "source": "rest S"}
REST_STATES = ("inactive", "active")
SHOE_STATES = ("inactive", "stick", "slide+/b+", "slide+/b-", "slide-/b+", "slide-/b-")


def parse_slide(st):
    d = 1 if st.startswith("slide+") else -1
    beta = 1 if st.endswith("b+") else -1
    return d, beta


def solve_b(ep, px, pz, rest_st, shoe_st):
    f = pressure_loads(ep)
    f[gdof("S", "UX")] = f[gdof("S", "UX")] + px
    f[gdof("S", "UZ")] = f[gdof("S", "UZ")] + pz
    fixed = {gdof("A", d): Z for d in DOF}
    ix, iz = gdof("S", "UX"), gdof("S", "UZ")
    if rest_st == "active":
        fixed[iz] = Z
    if shoe_st == "stick":
        fixed[ix] = Z
    free = [i for i in range(N_DOF) if i not in fixed]
    M, b = [], []
    for i in free:
        row = [K_GLOBAL[i][j] for j in free]
        rhs = f[i] - sum((K_GLOBAL[i][j] * v for j, v in fixed.items()), Z)
        if i == ix and shoe_st.startswith("slide"):
            d, beta = parse_slide(shoe_st)
            c = QPi.of(-d * MU * beta)  # phi = c * R_src, R_src = (K u - f)_iz
            row = [x - c * K_GLOBAL[iz][j] for x, j in zip(row, free)]
            rhs = rhs + c * (-f[iz] + sum((K_GLOBAL[iz][j] * v for j, v in fixed.items()), Z))
        M.append(row)
        b.append(rhs)
    x = gauss_solve(M, b)
    if x is None:
        return None
    u = [Z] * N_DOF
    for d_, v in fixed.items():
        u[d_] = v
    for i, v in zip(free, x):
        u[i] = v
    r = [sum((K_GLOBAL[i][j] * u[j] for j in range(N_DOF)), Z) - f[i] for i in range(N_DOF)]
    return u, r


def solve_a(ep, px, pz, rest_st, shoe_st):
    """Force method at S: u = u_free(S) + F_S (P + R), unknowns (Rx, Rz); RY free (no moment)."""
    uf = (QPi.of(ep * NODES["S"][0]), QPi.of(ep * NODES["S"][1]))
    P = (QPi.of(px), QPi.of(pz))
    # rows: unknowns (Rx, Rz)
    def disp_row(k):
        return [F_S[k][0], F_S[k][1]], -(uf[k] + F_S[k][0] * P[0] + F_S[k][1] * P[1])
    rows, rhs = [], []
    # shoe equation
    if shoe_st == "stick":
        r_, b_ = disp_row(0)
    elif shoe_st.startswith("slide"):
        d, beta = parse_slide(shoe_st)
        # Rx = -d mu beta Rz  (Rz is the source's reaction; zero if the source is inactive)
        r_, b_ = [ONE, QPi.of(d * MU * beta)], Z
    else:
        r_, b_ = [ONE, Z], Z
    rows.append(r_)
    rhs.append(b_)
    if rest_st == "active":
        r_, b_ = disp_row(1)
    else:
        r_, b_ = [Z, ONE], Z
    rows.append(r_)
    rhs.append(b_)
    sol = gauss_solve(rows, rhs)
    if sol is None:
        return None
    Rx, Rz = sol
    ux = uf[0] + F_S[0][0] * (P[0] + Rx) + F_S[0][1] * (P[1] + Rz)
    uz = uf[1] + F_S[1][0] * (P[0] + Rx) + F_S[1][1] * (P[1] + Rz)
    ry = F_S[2][0] * (P[0] + Rx) + F_S[2][1] * (P[1] + Rz)
    return {"ux": ux, "uz": uz, "ry": ry, "Rx": Rx, "Rz": Rz}


TRIAL_N = "signed trial source reaction s*R_source (not > 0, so the physical N is +0)"
TRIAL_MARGIN = "signed trial stick margin mu*(s*R_source) - |T| (the physical N is +0)"


def n_label(v, text="normal N = s*R_source"):
    """DEL-04-04: N = s*R while the source is active and s*R > 0, else +0. A trial whose
    signed source reaction is not positive reports it under a name that is not N."""
    return text if v > 0 else TRIAL_N


def judge(rest_st, shoe_st, s, sense=1):
    """Formulation-A predicate. s: dict with ux, uz, Rx, Rz; sense: the rest's bearing sense.
    Returns (verdict, rows)."""
    rows = []
    if rest_st == "active":
        rows.append(("rest S", "contact reaction s*R", sense * s["Rz"], "> 0"))
        N = sense * s["Rz"]
    else:
        rows.append(("rest S", "separation s*u", sense * s["uz"], "> 0"))
        N = Z
    T, u = s["Rx"], s["ux"]
    if shoe_st == "inactive":
        if rest_st == "active":
            rows.append(("shoe S", n_label(N, "normal N = s*R_source (the source is active)"), N,
                         "weak" if N.is_zero() else "inconsistent: an inactive friction support needs its source released"))
        else:
            rows.append(("shoe S", "normal N (source released)", N, "= 0"))
    elif rest_st != "active":
        rows.append(("shoe S", "normal N (source released)", N,
                     "inconsistent: with its source released the normal is 0, so it cannot stick or slide"))
    elif shoe_st == "stick":
        rows.append(("shoe S", n_label(N), N, "> 0"))
        rows.append(("shoe S", "stick margin mu*N - |T|" if N > 0 else TRIAL_MARGIN, MU * N - abs(T), "> 0"))
    else:
        d, beta = parse_slide(shoe_st)
        check(f"slide force T = -d*mu*beta*R_source ({shoe_st})", T == -d * MU * beta * s["Rz"])
        rows.append(("shoe S", n_label(N), N, "> 0"))
        rows.append(("shoe S", f"derived-normal sign beta*R_source (beta = {beta:+d})", beta * s["Rz"], "> 0"))
        rows.append(("shoe S", f"slip d*u (d = {d:+d})", d * u, "> 0"))
    verdict = "strict"
    for _, _, v, side in rows:
        if side.startswith("inconsistent"):
            return "inadmissible", rows
        if side == "weak":
            verdict = "weak"
        elif side == "> 0":
            sg = v.sign()
            if sg < 0:
                return "inadmissible", rows
            if sg == 0:
                verdict = "weak"
        elif side == "= 0":
            assert v.is_zero()
    return verdict, rows


def b_establishes(rest_st, shoe_st, u, r, sense=1):
    """Formulation-B predicate, written separately: the rest first, then the shoe."""
    ix, iz = gdof("S", "UX"), gdof("S", "UZ")
    if rest_st == "active":
        if not (u[iz].is_zero() and sense * r[iz] > 0):
            return False
    else:
        if not (r[iz].is_zero() and sense * u[iz] > 0):
            return False
        return shoe_st == "inactive" and r[ix].is_zero()
    N = sense * r[iz]
    if shoe_st == "stick":
        return u[ix].is_zero() and abs(r[ix]) < MU * N
    if shoe_st.startswith("slide"):
        d, beta = parse_slide(shoe_st)
        return beta * r[iz] > 0 and r[ix] == -d * MU * beta * r[iz] and (d * u[ix]) > 0
    return False


# ----------------------------------------------------------------------------- output helpers
def qp(x, unit):
    x = QPi.of(x)
    return {"exact": x.text(), "value": x.value(), "unit": unit}


def statics_anchor(px, pz, Rx, Rz):
    """Anchor support force by global balance: pressure loads are self-equilibrated."""
    sx, sz = NODES["S"]
    FX = -(px + Rx)
    FZ = -(pz + Rz)
    # moment about +Y of a force (Fx, Fz) at (x, z) about A: z*Fx - x*Fz
    MY = -(sz * (px + Rx) - sx * (pz + Rz))
    return FX, FZ, MY


CASES = [
    ("F2B-VAC-STICK", F(-10 ** 6), F(240), F(0), ("active", "stick"),
     "O1-VAC (p = -1 MPa, W = 0) with a +X lateral load at S of 240 N, inside the stick interval: the vacuum holds S on the rest, "
     "the lateral load nearly balances the line's axial contraction at S, and the shoe sticks."),
    ("F2B-VAC-SLIDE", F(-10 ** 6), F(512), F(0), ("active", "slide+/b+"),
     "O1-VAC with a +X lateral load at S of 512 N, beyond the stick interval: the shoe slides +X on the rest's normal."),
    ("F2B-LIFT", F(10 ** 7), F(0), F(-100), ("inactive", "inactive"),
     "O1-LIFT (p = 10 MPa, W = 100 N): pressure growth through the riser and bend lifts S off the rest; the shoe's normal is 0 and it is inactive."),
    ("F2B-VAC-SLIDE-NEG", F(-10 ** 6), F(0), F(0), ("active", "slide-/b+"),
     "O1-VAC with no lateral load (added beyond the brief's three): the vacuum's axial contraction alone drives S toward the anchor, "
     "and the shoe slides -X on the normal the vacuum makes."),
    ("F2B-VAC-LIFT", F(-10 ** 6), F(0), F(0), ("inactive", "inactive"),
     "O-1 with the rest bearing in -Z (it bears on a negative reaction, s = -1), the shoe still taking its normal from it, and no nodal "
     "load, at p = -1 MPa: the vacuum's contraction draws S down and away from the rest, which lifts off; the shoe's normal is 0 and it "
     "is inactive. F-2b's lift-off under vacuum.", -1),
]


def run_case(cid, p, px, pz, expected, description, sense=1):
    ep = eps_p(p)
    for x in (p, px, pz):
        check(f"{cid}: input {x} exact in binary64", F(float(x)) == x)
    enum, strict, weak = [], [], []
    for rest_st in REST_STATES:
        for shoe_st in SHOE_STATES:
            sa = solve_a(ep, px, pz, rest_st, shoe_st)
            sb = solve_b(ep, px, pz, rest_st, shoe_st)
            check(f"{cid} ({rest_st}, {shoe_st}): A and B both solvable or both singular", (sa is None) == (sb is None))
            if sa is None:
                enum.append({"states": {"rest S": rest_st, "shoe S": shoe_st}, "solvable": False})
                continue
            u, r = sb
            ix, iz, iry = gdof("S", "UX"), gdof("S", "UZ"), gdof("S", "RY")
            check(f"{cid} ({rest_st}, {shoe_st}): A equals B at S (UX, UZ, RY, FX, FZ)",
                  (sa["ux"], sa["uz"], sa["ry"], sa["Rx"], sa["Rz"]) == (u[ix], u[iz], u[iry], r[ix], r[iz]))
            FX, FZ, MY = statics_anchor(px, pz, sa["Rx"], sa["Rz"])
            check(f"{cid} ({rest_st}, {shoe_st}): anchor reaction (B) equals statics",
                  (r[gdof("A", "UX")], r[gdof("A", "UZ")], r[gdof("A", "RY")]) == (FX, FZ, MY))
            others = [i for i in range(N_DOF) if i not in (gdof("A", "UX"), gdof("A", "UZ"), gdof("A", "RY"), ix, iz)]
            check(f"{cid} ({rest_st}, {shoe_st}): zero residual at every other DOF", all(r[i].is_zero() for i in others))
            verdict, rows = judge(rest_st, shoe_st, sa, sense)
            check(f"{cid} ({rest_st}, {shoe_st}): the two predicates agree", (verdict == "strict") == b_establishes(rest_st, shoe_st, u, r, sense))
            e = {"states": {"rest S": rest_st, "shoe S": shoe_st}, "verdict": verdict,
                 "deciding quantities": [{"support": a, "quantity": qn, "required": side, **qp(v, "m" if ("separation" in qn or "slip" in qn) else "N")}
                                         for a, qn, v, side in rows]}
            enum.append(e)
            if verdict == "strict":
                strict.append((rest_st, shoe_st, sa, u, r, rows))
            elif verdict == "weak":
                weak.append((rest_st, shoe_st))
    check(f"{cid}: exactly one strictly admissible combination", len(strict) == 1)
    check(f"{cid}: it is the expected one {expected}", (strict[0][0], strict[0][1]) == expected)
    check(f"{cid}: no weakly admissible combination", not weak)
    rest_st, shoe_st, sa, u, r, rows = strict[0]
    disp = {nm: {d: qp(u[gdof(nm, d)], "rad" if d == "RY" else "m") for d in DOF} for nm in NAMES}
    FX, FZ, MY = statics_anchor(px, pz, sa["Rx"], sa["Rz"])
    rec = {
        "id": cid, "set": "F-2b", "description": description,
        "inputs": {"p": {"exact": str(p), "value": float(p), "unit": "Pa"}, "eps_p": {"exact": str(ep), "value": float(ep), "unit": "1"},
                   "Px at S": {"exact": str(px), "value": float(px), "unit": "N"},
                   "Pz at S": {"exact": str(pz), "value": float(pz), "unit": "N"}, "mu": str(MU)},
        "primitive_loads": [{"node": "S", "component": c_, "exact": str(v), "value": float(v), "unit": "N"}
                            for c_, v in (("FX", px), ("FZ", pz)) if v != 0],
        "rest S bearing sense s": sense,
        "states": {"rest S": rest_st, "shoe S": shoe_st.split("/")[0]},
        "derived-normal sign beta": None if shoe_st in ("inactive", "stick") else shoe_st.split("/")[1],
        "assertion": "asserted",
        "standing": "established on the exact values: every deciding quantity lies strictly on its state's side",
        "deciding quantities": [{"support": a, "quantity": qn, "required": side, **qp(v, "m" if ("separation" in qn or "slip" in qn) else "N")}
                                for a, qn, v, side in rows],
        "normal N": qp(sense * sa["Rz"] if rest_st == "active" else Z, "N"),
        "tangential T": qp(sa["Rx"], "N"),
        "displacements": disp,
        "reactions": {"anchor A": {"FX": qp(FX, "N"), "FZ": qp(FZ, "N"), "MY": qp(MY, "N*m")},
                      "rest S": {"component": "FZ", **qp(sa["Rz"], "N")},
                      "shoe S": {"component": "FX", **qp(sa["Rx"], "N")}},
        "pressure-free part": {"u_free(S) = eps_p (x_S, z_S)": [qp(ep * NODES["S"][0], "m"), qp(ep * NODES["S"][1], "m")]},
        "enumeration": enum,
    }
    return rec, sa, ep


def rest_only(ep, pz):
    """O-1 itself (no shoe): rest active, Rz = -(uf_z + f_zz Pz)/f_zz; or inactive, u_z = uf_z + f_zz Pz."""
    ufz = ep * NODES["S"][1]
    Rz = -(ufz + F_S[1][1] * pz) / F_S[1][1]
    uz = ufz + F_S[1][1] * pz
    return Rz, uz


def build():
    cases = []
    sols = {}
    for c in CASES:
        rec, sa, ep = run_case(*c)
        cases.append(rec)
        sols[c[0]] = (sa, ep)
    # O-1's printed values, reproduced.
    ep10, epm1 = eps_p(F(10 ** 7)), eps_p(F(-10 ** 6))
    _, uz_lift = rest_only(ep10, F(-100))
    o1_lift_uz = QPi((F(509469, 5502400000),)) - QPi((F(286543, 2063400000),)) / PI
    check("O1-LIFT u_Z(S) equals O-1's printed value", uz_lift == o1_lift_uz)
    check("F2B-LIFT: u_Z(S) equals O1-LIFT's (the inactive shoe changes nothing vertical)", sols["F2B-LIFT"][0]["uz"] == o1_lift_uz)
    # F2B-VAC-LIFT: with no nodal load and both supports free, S moves by the free field alone.
    sv = sols["F2B-VAC-LIFT"][0]
    check("F2B-VAC-LIFT: u(S) is the free vacuum contraction eps_p (1.3, 1.3), no rotation",
          (sv["ux"], sv["uz"], sv["ry"]) == (QPi.of(epm1 * NODES["S"][0]), QPi.of(epm1 * NODES["S"][1]), Z))
    check("F2B-VAC-LIFT: separation s*u_z(S) = 1053/95000000 m (s = -1)", -sv["uz"] == QPi.of(F(1053, 95000000)))
    check("F2B-LIFT: u_X(S) is the free expansion plus the weight's coupling",
          sols["F2B-LIFT"][0]["ux"] == ep10 * NODES["S"][0] + F_S[0][1] * F(-100))
    rz_vac, _ = rest_only(epm1, F(0))
    o1_vac = QPi((0, F(91484640)), (F(11461720), F(1506429)))
    check("O1-VAC rest reaction equals O-1's printed value", rz_vac == o1_vac)
    check("O1-LIFT free pressure lift eps_p (h + R) = 1053/9500000", ep10 * (H + RB) == F(1053, 9500000))
    # The lateral thresholds of O1-VAC (rest active): stick demand and slide onset.
    # Stick state: (Rx, Rz) solve F_S [Px + Rx, Rz] = -u_free; both affine in Px.
    thresholds = {}
    ufx, ufz = QPi.of(epm1 * NODES["S"][0]), QPi.of(epm1 * NODES["S"][1])

    def stick_at(px):
        s_ = solve_a(epm1, F(px), F(0), "active", "stick")
        return s_["Rx"], s_["Rz"]

    rx0, rz0 = stick_at(0)
    rx1, rz1 = stick_at(1)
    # T(Px) = rx0 + (rx1 - rx0) Px; N(Px) = rz0 + (rz1 - rz0) Px
    dT, dN = rx1 - rx0, rz1 - rz0
    # Stick holds while |T| < mu N: the two ends of the interval are T = +mu N and T = -mu N.
    p_lo = (MU * rz0 - rx0) / (dT - MU * dN)   # T = mu N
    p_hi = (-MU * rz0 - rx0) / (dT + MU * dN)  # T = -mu N
    lo, hi = (p_lo, p_hi) if p_lo < p_hi else (p_hi, p_lo)
    check("F2B-VAC-STICK lateral load lies strictly inside the stick interval", lo < QPi.of(F(240)) < hi)
    check("F2B-VAC-SLIDE lateral load lies beyond the stick interval", QPi.of(F(512)) > hi)
    check("F2B-VAC-SLIDE-NEG: with no lateral load the vacuum alone slides the shoe (below the stick interval)", Z < lo)
    check("stick state: N does not depend on Px (S is held in X and Z)", dN.is_zero())
    check("stick state: T = T(0) - Px", dT == QPi.of(-1))
    thresholds["O1-VAC stick interval in Px (rest active)"] = {"from": qp(lo, "N"), "to": qp(hi, "N")}
    thresholds["O1-VAC stick state at Px = 0: T and N"] = {"T": qp(rx0, "N"), "N": qp(rz0, "N")}
    thresholds["O1-VAC stick state: dT/dPx and dN/dPx"] = {"dT/dPx": qp(dT, "1"), "dN/dPx": qp(dN, "1")}
    doc = {
        "schema": "swbpipe.validation_reference.rt_a3_friction_pressure.v1",
        "status": "candidate frozen references, derived by their author; the first four cases survived an independent refutation (no mechanical solution refuted); F2B-VAC-LIFT and the relabelling of rejected trials, added after it, survived a bounded refutation (no value refuted)",
        "independence": "Standard-library Python; reads, imports and runs no product code, output, fixture or schema. "
                        "Two formulations (force method by generic unit-load integration; planar direct stiffness with a hand closed-form arc) agree exactly.",
        "governing_text": ["execution/PKG-04/DEL-04-04/ScopeOfWork.md (state law, friction law, friction normal source, admissibility confirmation)",
                           "execution/PKG-04/DEL-04-01/ScopeOfWork.md REQ-016"],
        "model": {
            "base": "rt_a3_nonlinear O-1, unchanged, with a friction shoe added at S",
            "nodes (x, z) in m": {k: [str(v[0]), str(v[1])] for k, v in NODES.items()},
            "members": ["A->B1 riser (straight)", "B1->B2 realized 90-degree bend, center (0.3, 1), R = 0.3 m, k = 2",
                        "B2->S run (straight)", "S->C run to the cap (straight)"],
            "anchor": "A, all DOF",
            "supports": [{"id": "rest S", "node": "S", "dof": "UZ", "kind": "one_way",
                          "bears": "on a positive reaction (s = +1), except in F2B-VAC-LIFT, where it bears on a negative reaction (s = -1)"},
                         {"id": "shoe S", "node": "S", "dof": "UX", "kind": "friction", "mu": str(MU), "normal source": "rest S"}],
            "pressure": "one region over every member, transfers_to_wall at A and at C",
            "section": {"D": "1/5 m", "t": "1/100 m", "A_n": A_N.text() + " m^2", "I": I_S.text() + " m^4", "A_i": A_I.text() + " m^2",
                        "corrosion allowance and mill tolerance": "0"},
            "material": {"E": str(E) + " Pa", "nu": str(NU)},
            "shear model": "euler_bernoulli (straights); realized arcs Euler-Bernoulli with k on bending only",
            "flexibility at S (Fx, Fz, My) of the line rooted at A": [[qp(x, "m/N" if (i < 2 and j < 2) else ("1/N" if (i == 2) != (j == 2) else "1/(N*m)")) for j, x in enumerate(r_)] for i, r_ in enumerate(F_S)],
        },
        "conventions": {
            "reaction": "support-on-pipe force at the DOF, global axes; the anchor's follows from global balance, the pressure loads being self-equilibrated",
            "one-way": "bearing sense s (+1, or -1 in F2B-VAC-LIFT); active: u = 0 and s*R > 0; inactive: R = 0 and s*u > 0",
            "trial normal": "N = s*R_source while the source is active and s*R_source > 0, else +0 (DEL-04-04). A rejected trial whose signed source reaction is not positive reports it as 'signed trial source reaction', not as N",
            "friction": "N = s*R of the rest while it is active, else 0; stick: u = 0 and mu*N - |T| > 0; slide d with sign beta: T = -d*mu*beta*R_rest, beta*R_rest > 0, d*u > 0; inactive: rest released and T = 0",
            "established": "every deciding quantity strictly on its state's side; a zero margin is weak and not established",
            "rotation": "RY positive turns Z toward X",
        },
        "O-1 values reproduced": {"f_SS": qp(F_SS_O1, "m/N"), "O1-LIFT u_Z(S) (no shoe)": qp(o1_lift_uz, "m"),
                                  "O1-VAC rest reaction (no shoe)": qp(o1_vac, "N")},
        "thresholds": thresholds,
        "cases": cases,
        "checks": {"count": len(CHECKS), "all pass": True},
    }
    return doc


def render(doc):
    return json.dumps(doc, indent=1, ensure_ascii=False) + "\n"


def sums(files):
    return "".join(f"{hashlib.sha256(files[p]).hexdigest()}  {p}\n" for p in HASHED)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--write", action="store_true")
    ap.add_argument("--summary", action="store_true")
    args = ap.parse_args()
    doc = build()
    text = render(doc).encode()
    files = {REFERENCES: text}
    for p in HASHED:
        if p != REFERENCES:
            files[p] = (OUT / p).read_bytes()
    sha = sums(files).encode()
    if args.summary:
        for c in doc["cases"]:
            print(c["id"], c["states"], c["derived-normal sign beta"])
            for row in c["deciding quantities"]:
                print("   ", row["support"], row["quantity"], row["exact"], f"({row['value']} {row['unit']})")
        print(json.dumps(doc["thresholds"], indent=1))
        print(len(CHECKS), "checks pass")
        return 0
    if args.write:
        (OUT / REFERENCES).write_bytes(text)
        (OUT / "SHA256SUMS").write_bytes(sha)
        print(f"wrote {REFERENCES} and SHA256SUMS; {len(CHECKS)} checks pass")
        return 0
    ok = (OUT / REFERENCES).read_bytes() == text and (OUT / "SHA256SUMS").read_bytes() == sha
    print(("frozen bytes match" if ok else "MISMATCH with the frozen bytes") + f"; {len(CHECKS)} checks pass")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
