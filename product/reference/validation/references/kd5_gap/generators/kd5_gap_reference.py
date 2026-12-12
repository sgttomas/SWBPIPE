#!/usr/bin/env python3
"""Independent exact references for gap supports beside other nonlinear supports.

Two sets, each on W-16's member constants:

  G-2    a 4 m cantilever along +X with two gaps on UZ (mid-span M, tip T);
  G-MIX  an L-frame (riser h = 4 m, run a = 2 m) with a one-way rest on UZ at
         S, a friction shoe on UX at S whose normal is derived from that
         rest, and a gap on UX at the riser top B.

Standard-library Python 3 only. This generator imports, reads and runs no
product code, product output, fixture or schema, and reads no file other than
the ones it writes. All inputs are invented. Every value is exact rational
arithmetic; `value` is the nearest binary64.

Every case is solved by two formulations written separately:

  A  the force method: the closed-form flexibility of the support degrees of
     freedom (unit-load integrals, written out by hand below), with each
     nonlinear support's force as a redundant;
  B  direct stiffness: Euler-Bernoulli 12x12 space-frame elements formed in
     exact rationals from the binary64 section leaves, assembled, with each
     state imposed as a prescribed value or a (derived-normal) sliding force,
     solved by exact Gauss-Jordan elimination.

In both, every combination of the nonlinear supports' states is solved and
judged against DEL-04-04's state law with strict inequalities. Each case
asserts exactly one strictly admissible combination, or, for a case on an
exact boundary, none, naming the support on the boundary.

Modes:
  python3 -I -B kd5_gap_reference.py          rebuild in memory and compare byte
                                               for byte with the committed files
  python3 -I -B kd5_gap_reference.py --write  write the outputs (intentional changes only)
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
HASHED = ("README.md", "generators/kd5_gap_reference.py", REFERENCES)
DOFS = ("UX", "UY", "UZ", "RX", "RY", "RZ")
RNAME = {"UX": "FX", "UY": "FY", "UZ": "FZ", "RX": "MX", "RY": "MY", "RZ": "MZ"}
CHECKS = []


def check(label, condition):
    CHECKS.append(label)
    if not condition:
        raise SystemExit(f"CHECK FAILED: {label}")


# ----------------------------------------------------------------------------- constants (W-16)
# W-16's member constants (validation/references/w16_nonlinear_motion): the
# normalized binary64 section leaves of OD 0.206 m, wall 0.011 m, and the
# invented E = 5*2^35 Pa, G = 2^36 Pa.
OD_M, WALL_M = 0.206, 0.011
LEAF_A, LEAF_I, LEAF_J = 0.0067387162419501045, 3.213188372067858e-05, 6.426376744135716e-05
E_PA, G_PA = float(5 * 2 ** 35), float(2 ** 36)
A, I, J = F(LEAF_A), F(LEAF_I), F(LEAF_J)
E, G = F(E_PA), F(G_PA)
EI, EA = E * I, E * A
check("J = 2I exactly (W-16 leaves)", J == 2 * I)


def b64(x):
    """The binary64 value of x, asserting that it is exact."""
    v = float(x)
    check(f"input {x} is exact in binary64", F(v) == F(x))
    return v


# ----------------------------------------------------------------------------- formulation B: direct stiffness
def local_frame_stiffness(length):
    """Euler-Bernoulli space-frame element in its local axes (x along the member)."""
    L = F(length)
    k = [[F(0)] * 12 for _ in range(12)]

    def put(i, j, v):
        k[i][j] += v
        if i != j:
            k[j][i] += v

    ea, gj = EA / L, G * J / L
    for a_, b_, v in ((0, 6, ea), (3, 9, gj)):
        put(a_, a_, v)
        put(b_, b_, v)
        put(a_, b_, -v)
    # Bending in the local x-y plane: v (index 1, 7) with rotation about z (5, 11).
    # Bending in the local x-z plane: w (2, 8) with rotation about y (4, 10);
    # a positive rotation about y gives dw/dx = -theta_y.
    for (v1, r1, v2, r2), sgn in (((1, 5, 7, 11), 1), ((2, 4, 8, 10), -1)):
        c12, c6, c4, c2 = 12 * EI / L ** 3, 6 * EI / L ** 2, 4 * EI / L, 2 * EI / L
        put(v1, v1, c12)
        put(v2, v2, c12)
        put(v1, v2, -c12)
        put(r1, r1, c4)
        put(r2, r2, c4)
        put(r1, r2, c2)
        put(v1, r1, sgn * c6)
        put(v1, r2, sgn * c6)
        put(v2, r1, -sgn * c6)
        put(v2, r2, -sgn * c6)
    return k


def member_axes(xi, xj):
    d = [b - a for a, b in zip(xi, xj)]
    nz = [i for i in range(3) if d[i] != 0]
    assert len(nz) == 1, "members are axis-aligned"
    length = abs(d[nz[0]])
    ex = [F(v) / length for v in d]
    # Local y: global Y unless the member runs along Y (not used here).
    ey = [F(0), F(1), F(0)]
    assert ex[1] == 0
    ez = [ex[1] * ey[2] - ex[2] * ey[1], ex[2] * ey[0] - ex[0] * ey[2], ex[0] * ey[1] - ex[1] * ey[0]]
    return [ex, ey, ez], length


def assemble(nodes, members):
    names = list(nodes)
    index = {n: i for i, n in enumerate(names)}
    n = 6 * len(names)
    K = [[F(0)] * n for _ in range(n)]
    for a_, b_ in members:
        R, length = member_axes(nodes[a_], nodes[b_])
        kl = local_frame_stiffness(length)
        T = [[F(0)] * 12 for _ in range(12)]
        for blk in range(4):
            for i in range(3):
                for j in range(3):
                    T[3 * blk + i][3 * blk + j] = R[i][j]
        # k_global = T^T k_local T
        kt = [[sum(kl[i][m] * T[m][j] for m in range(12) if T[m][j] != 0) for j in range(12)] for i in range(12)]
        kg = [[sum(T[m][i] * kt[m][j] for m in range(12) if T[m][i] != 0) for j in range(12)] for i in range(12)]
        dofs = [6 * index[a_] + d for d in range(6)] + [6 * index[b_] + d for d in range(6)]
        for i in range(12):
            for j in range(12):
                K[dofs[i]][dofs[j]] += kg[i][j]
    return K, index


def gauss_solve(M, b):
    n = len(M)
    aug = [list(row) + [rhs] for row, rhs in zip(M, b)]
    for col in range(n):
        piv = next((r for r in range(col, n) if aug[r][col] != 0), None)
        if piv is None:
            return None
        aug[col], aug[piv] = aug[piv], aug[col]
        pv = aug[col][col]
        aug[col] = [v / pv for v in aug[col]]
        for r in range(n):
            if r != col and aug[r][col] != 0:
                fct = aug[r][col]
                aug[r] = [x - fct * y for x, y in zip(aug[r], aug[col])]
    return [row[n] for row in aug]


class FrameModel:
    def __init__(self, nodes, members, anchors, supports):
        self.nodes = nodes
        self.K, self.index = assemble(nodes, members)
        self.n = len(self.K)
        self.anchors = anchors
        self.supports = supports  # list of dicts, in model order

    def dof(self, node, name):
        return 6 * self.index[node] + DOFS.index(name)

    def load_vector(self, loads):
        f = [F(0)] * self.n
        for (node, comp), v in loads.items():
            f[self.dof(node, {"FX": "UX", "FY": "UY", "FZ": "UZ"}[comp])] += F(v)
        return f

    def solve(self, loads, combo):
        """Formulation B: solve one combination of states exactly; (u, r) over every DOF."""
        f = self.load_vector(loads)
        fixed = {}
        for a_ in self.anchors:
            for d in DOFS:
                fixed[self.dof(a_, d)] = F(0)
        sliding = {}
        by_id = {s["id"]: s for s in self.supports}
        for s, st in zip(self.supports, combo):
            d = self.dof(s["node"], s["dof"])
            if s["kind"] == "gap" and st == "closed":
                fixed[d] = s["sigma"] * s["clearance"]
            elif s["kind"] in ("one_way", "lift_off") and st == "active":
                fixed[d] = F(0)
            elif s["kind"] == "friction" and st == "stick":
                fixed[d] = F(0)
            elif s["kind"] == "friction" and st in ("slide+", "slide-"):
                src = by_id[s["source"]]
                sliding[d] = (1 if st == "slide+" else -1, s["mu"], src["s"], self.dof(src["node"], src["dof"]))
        free = [i for i in range(self.n) if i not in fixed]
        M, b = [], []
        for i in free:
            row = [self.K[i][j] for j in free]
            rhs = f[i] - sum(self.K[i][j] * v for j, v in fixed.items())
            if i in sliding:
                # (K u - f)_i = phi = -d*mu*s*R_src, R_src = (K u - f)_src, coupled exactly.
                dsign, mu, s, src = sliding[i]
                c = -dsign * mu * s
                row = [x - c * self.K[src][j] for x, j in zip(row, free)]
                rhs = rhs + c * (-f[src] + sum(self.K[src][j] * v for j, v in fixed.items()))
            M.append(row)
            b.append(rhs)
        x = gauss_solve(M, b)
        if x is None:
            return None
        u = [F(0)] * self.n
        for d, v in fixed.items():
            u[d] = v
        for i, v in zip(free, x):
            u[i] = v
        r = [sum(self.K[i][j] * u[j] for j in range(self.n)) - f[i] for i in range(self.n)]
        return u, r


# ----------------------------------------------------------------------------- states and the strict law
def states_for(kind):
    return {"gap": ("open", "closed"), "one_way": ("inactive", "active"), "lift_off": ("inactive", "active"),
            "friction": ("inactive", "stick", "slide+", "slide-")}[kind]


TRIAL_N = "signed trial source reaction s*R_source (not > 0, so the physical N is +0)"
TRIAL_MARGIN = "signed trial stick margin mu*(s*R_source) - |T| (the physical N is +0)"


def n_label(v, text="normal N = s*R_source"):
    """DEL-04-04: N = s*R while the source is active and s*R > 0, else +0. A trial whose
    signed source reaction is not positive reports it under a name that is not N."""
    return text if v > 0 else TRIAL_N


def judge(supports, combo, uR):
    """Formulation-A predicate: every deciding quantity of every support, and its verdict.

    uR maps support id -> (u, R): the displacement and the support-on-pipe
    reaction at its degree of freedom. Returns (verdict, rows): verdict is
    'strict', 'weak' or 'inadmissible'; each row names the support, the
    quantity, its exact value, the side it must lie on and what it shows."""
    rows = []
    state = {s["id"]: st for s, st in zip(supports, combo)}
    by_id = {s["id"]: s for s in supports}
    for s, st in zip(supports, combo):
        u, R = uR[s["id"]]
        if s["kind"] == "gap":
            if st == "closed":
                rows.append((s["id"], "contact force -sigma*R", -s["sigma"] * R, "> 0"))
            else:
                rows.append((s["id"], "open margin c - sigma*u", s["clearance"] - s["sigma"] * u, "> 0"))
        elif s["kind"] in ("one_way", "lift_off"):
            if st == "active":
                rows.append((s["id"], "contact reaction s*R", s["s"] * R, "> 0"))
            else:
                rows.append((s["id"], "separation s*u", s["s"] * u, "> 0"))
        else:
            src = by_id[s["source"]]
            src_active = state[src["id"]] == "active"
            normal = src["s"] * uR[src["id"]][1] if src_active else F(0)
            if st == "inactive":
                if src_active:
                    # The normal's source is active, so the normal bears and the support cannot be inactive
                    # (at a zero contact the source's own row is weak, and so is this one).
                    rows.append((s["id"], n_label(normal, "normal N = s*R_source (the source is active)"), normal,
                                 "weak" if normal == 0 else "inconsistent: an inactive friction support needs its source released"))
                else:
                    rows.append((s["id"], "normal N (source released)", normal, "= 0"))
            elif not src_active:
                rows.append((s["id"], "normal N (source released)", normal,
                             "inconsistent: with its source released the normal is 0, so it cannot stick or slide"))
            elif st == "stick":
                rows.append((s["id"], n_label(normal), normal, "> 0"))
                rows.append((s["id"], "stick margin mu*N - |T|" if normal > 0 else TRIAL_MARGIN, s["mu"] * normal - abs(R), "> 0"))
            else:
                d = 1 if st == "slide+" else -1
                rows.append((s["id"], n_label(normal), normal, "> 0"))
                rows.append((s["id"], f"slip d*u (d = {d:+d})", d * u, "> 0"))
                check(f"slide force T = -d*mu*N ({s['id']}, {combo})", R == -d * s["mu"] * normal)
    verdict = "strict"
    for _, _, v, side in rows:
        if side.startswith("inconsistent"):
            return "inadmissible", rows
        if side == "weak":
            verdict = "weak"
        elif side.startswith("> 0"):
            if v < 0:
                return "inadmissible", rows
            if v == 0:
                verdict = "weak"
        elif side.startswith(">= 0"):
            if v < 0:
                return "inadmissible", rows
        elif side == "= 0":
            assert v == 0
    return verdict, rows


def b_establishes(supports, combo, uR):
    """Formulation-B predicate, written separately: establish each stop first, then
    each friction support from its established source. True only when every
    support's state is established strictly."""
    established = {}
    for s, st in zip(supports, combo):
        if s["kind"] == "friction":
            continue
        u, R = uR[s["id"]]
        if s["kind"] == "gap":
            closed_ok = st == "closed" and u == s["sigma"] * s["clearance"] and s["sigma"] * R < 0
            open_ok = st == "open" and R == 0 and s["sigma"] * u < s["clearance"]
            if not (closed_ok or open_ok):
                return False
        else:
            act_ok = st == "active" and u == 0 and s["s"] * R > 0
            rel_ok = st == "inactive" and R == 0 and s["s"] * u > 0
            if not (act_ok or rel_ok):
                return False
        established[s["id"]] = st
    for s, st in zip(supports, combo):
        if s["kind"] != "friction":
            continue
        u, T = uR[s["id"]]
        src = next(x for x in supports if x["id"] == s["source"])
        if established[src["id"]] == "inactive":
            if not (st == "inactive" and T == 0):
                return False
            continue
        N = src["s"] * uR[src["id"]][1]
        if st == "stick":
            if not (u == 0 and abs(T) < s["mu"] * N):
                return False
        elif st in ("slide+", "slide-"):
            d = 1 if st == "slide+" else -1
            if not (T == -d * s["mu"] * N and d * u > 0):
                return False
        else:
            return False
    return True


# ----------------------------------------------------------------------------- formulation A: force method
def solve_flex(supports, flex, dof_of, loads_at, combo):
    """Formulation A. flex[i][j] is the closed-form flexibility between support
    DOFs i and j of the anchored structure; loads_at[i] the applied force at DOF
    i. Unknowns: each support's force. Returns id -> (u, R)."""
    ids = [s["id"] for s in supports]
    n = len(ids)
    k = {sid: dof_of[sid] for sid in ids}
    by_id = {s["id"]: s for s in supports}
    M, b = [], []
    for s, st in zip(supports, combo):
        i = k[s["id"]]
        row = [F(0)] * n
        rhs = F(0)
        # u_i = sum_j flex[i][j]*(P_j + R_j)
        disp_row = [flex[i][k[t]] for t in ids]
        disp_rhs = -sum(flex[i][j] * loads_at[j] for j in range(len(loads_at)))
        if s["kind"] == "gap" and st == "closed":
            row, rhs = disp_row, disp_rhs + s["sigma"] * s["clearance"]
        elif s["kind"] in ("one_way", "lift_off") and st == "active":
            row, rhs = disp_row, disp_rhs
        elif s["kind"] == "friction" and st == "stick":
            row, rhs = disp_row, disp_rhs
        elif s["kind"] == "friction" and st in ("slide+", "slide-"):
            d = 1 if st == "slide+" else -1
            src = by_id[s["source"]]
            row[ids.index(s["id"])] = F(1)
            row[ids.index(src["id"])] = d * s["mu"] * src["s"]
        else:
            row[ids.index(s["id"])] = F(1)
        M.append(row)
        b.append(rhs)
    Rv = gauss_solve(M, b)
    if Rv is None:
        return None
    out = {}
    for s in supports:
        i = k[s["id"]]
        u = sum(flex[i][k[t]] * Rv[ids.index(t)] for t in ids) + sum(flex[i][j] * loads_at[j] for j in range(len(loads_at)))
        out[s["id"]] = (u, Rv[ids.index(s["id"])])
    return out


# ----------------------------------------------------------------------------- output helpers
def q(x, unit):
    x = F(x)
    return {"exact": str(x), "value": float(x), "unit": unit}


def unit_of(dof):
    return "rad" if dof.startswith("R") else "m"


def runit_of(dof):
    return {"UX": "N", "UY": "N", "UZ": "N", "RX": "N*m", "RY": "N*m", "RZ": "N*m"}[dof]


def combo_name(supports, combo):
    return {s["id"]: st for s, st in zip(supports, combo)}


def enumerate_case(name, model, supports, loads, flex, dof_of, loads_at, perturb_ok=True):
    """Solve every combination by A and B; check agreement; return the enumeration."""
    combos = list(product(*(states_for(s["kind"]) for s in supports)))
    table = []
    for combo in combos:
        sol_b = model.solve(loads, combo)
        sol_a = solve_flex(supports, flex, dof_of, loads_at, combo)
        check(f"{name} {combo}: A and B both solvable or both singular", (sol_a is None) == (sol_b is None))
        if sol_b is None:
            table.append((combo, None, None, None, None))
            continue
        u, r = sol_b
        uR = {s["id"]: (u[model.dof(s["node"], s["dof"])], r[model.dof(s["node"], s["dof"])]) for s in supports}
        check(f"{name} {combo}: A equals B at every support DOF (displacement and reaction)", uR == sol_a)
        verdict, rows = judge(supports, combo, uR)
        check(f"{name} {combo}: the two predicates agree on strict establishment",
              (verdict == "strict") == b_establishes(supports, combo, uR))
        table.append((combo, verdict, rows, u, r))
    return table


def deciding_rows_json(rows):
    out = []
    for sid, quantity, v, side in rows:
        unit = "N" if ("contact" in quantity or "normal" in quantity or "margin mu" in quantity or "source reaction" in quantity) else "m"
        out.append({"support": sid, "quantity": quantity, "required": side, **q(v, unit)})
    return out


def full_rows(model, u, r, supports):
    disp = {}
    for node in model.index:
        disp[node] = {d: q(u[model.dof(node, d)], unit_of(d)) for d in DOFS}
    reac = {}
    for a_ in model.anchors:
        reac[f"anchor {a_}"] = {RNAME[d]: q(r[model.dof(a_, d)], runit_of(d)) for d in DOFS}
    for s in supports:
        d = s["dof"]
        reac[s["id"]] = {"component": RNAME[d], **q(r[model.dof(s["node"], d)], runit_of(d))}
    return disp, reac


def residual_check(name, model, u, r, supports, combo, anchors):
    """Every free DOF has zero residual; every nonzero residual is at an anchor or a
    support DOF that carries force in its state."""
    allowed = {model.dof(a_, d) for a_ in anchors for d in DOFS}
    for s, st in zip(supports, combo):
        if st in ("closed", "active", "stick", "slide+", "slide-"):
            allowed.add(model.dof(s["node"], s["dof"]))
    check(f"{name}: zero residual at every free DOF", all(r[i] == 0 for i in range(model.n) if i not in allowed))


def global_balance(name, model, loads, r):
    """Sum of applied forces and every reaction is zero, in force and moment about the origin."""
    tot = [F(0)] * 6
    f = model.load_vector(loads)
    for node, i in model.index.items():
        x = [F(c) for c in model.nodes[node]]
        for k_ in range(3):
            fk = f[6 * i + k_] + r[6 * i + k_]
            tot[k_] += fk
        Fv = [f[6 * i + k_] + r[6 * i + k_] for k_ in range(3)]
        mom = [x[1] * Fv[2] - x[2] * Fv[1], x[2] * Fv[0] - x[0] * Fv[2], x[0] * Fv[1] - x[1] * Fv[0]]
        for k_ in range(3):
            tot[3 + k_] += mom[k_] + f[6 * i + 3 + k_] + r[6 * i + 3 + k_]
    check(f"{name}: global balance of loads and reactions", all(t == 0 for t in tot))


# ----------------------------------------------------------------------------- G-2: two gaps on a cantilever
L_G2 = F(4)
C_T = F(1, 1024)  # 2^-10 m
G2_NODES = {"A": (0, 0, 0), "M": (2, 0, 0), "T": (4, 0, 0)}
G2_MEMBERS = [("A", "M"), ("M", "T")]


def g2_supports(c_m, sense):
    sigma = -1 if sense == "negative" else 1
    return [
        {"id": "gap M", "kind": "gap", "node": "M", "dof": "UZ", "sigma": sigma, "clearance": F(c_m)},
        {"id": "gap T", "kind": "gap", "node": "T", "dof": "UZ", "sigma": sigma, "clearance": C_T},
    ]


def g2_flex():
    """Cantilever, vertical flexibility for x_i <= x_j: x_i^2 (3 x_j - x_i) / (6 EI)."""
    xs = [F(2), F(4)]  # M, T

    def f(a_, b_):
        lo, hi = min(a_, b_), max(a_, b_)
        return lo * lo * (3 * hi - lo) / (6 * EI)

    return [[f(a_, b_) for b_ in xs] for a_ in xs]


G2_FLEX = g2_flex()
check("G-2 flexibility f_MM = 8/(3EI)", G2_FLEX[0][0] == F(8) / (3 * EI))
check("G-2 flexibility f_MT = 20/(3EI)", G2_FLEX[0][1] == F(20) / (3 * EI))
check("G-2 flexibility f_TT = 64/(3EI) = L^3/(3EI)", G2_FLEX[1][1] == L_G2 ** 3 / (3 * EI))
P_STAR = 3 * EI / 64 * C_T  # the tip load that just closes T with M open

G2_CASES = [
    # id, c_M (m), P (N, magnitude; applied in the closing sense), sense, expected states or None (boundary), description
    ("G2-T-CLOSED-M-OPEN", F(1, 2048), F(512), "negative", {"gap M": "open", "gap T": "closed"},
     "c_M = 2^-11 m > (5/16) c_T: once T closes, M is held at -(5/16) c_T, short of its clearance."),
    ("G2-BOTH-OPEN", F(1, 2048), F(128), "negative", {"gap M": "open", "gap T": "open"},
     "P = 128 N, about half the load that would close T."),
    ("G2-M-CLOSED-T-OPEN", F(1, 8192), F(512), "negative", {"gap M": "closed", "gap T": "open"},
     "c_M = 2^-13 m < (5/16) c_T: M closes first, and 512 N is short of the 22/7 P* that would then close T."),
    ("G2-BOTH-CLOSED", F(1, 8192), F(1024), "negative", {"gap M": "closed", "gap T": "closed"},
     "c_M = 2^-13 m and P = 1024 N, past 22/7 P*: both gaps close and both bear."),
    ("G2-M-TOUCH-BOUNDARY", F(5, 16384), F(512), "negative", None,
     "c_M = (5/16) c_T = 5*2^-14 m exactly: with T closed, M sits exactly at its clearance with zero contact force."),
    ("G2-MIRROR-M-CLOSED-T-OPEN", F(1, 8192), F(512), "positive", {"gap M": "closed", "gap T": "open"},
     "G2-M-CLOSED-T-OPEN mirrored: both gaps close in +Z and the tip load is +512 N."),
]


def g2_case(cid, c_m, P, sense, expected, description):
    supports = g2_supports(c_m, sense)
    sigma = supports[0]["sigma"]
    load = sigma * P  # the load acts in the closing sense
    loads = {("T", "FZ"): load}
    model = FrameModel(G2_NODES, G2_MEMBERS, ["A"], supports)
    dof_of = {"gap M": 0, "gap T": 1}
    loads_at = [F(0), load]
    table = enumerate_case(cid, model, supports, loads, G2_FLEX, dof_of, loads_at)
    strict = [t for t in table if t[1] == "strict"]
    weak = [t for t in table if t[1] == "weak"]
    rec = {"id": cid, "set": "G-2", "description": description,
           "inputs": {"c_M": q(c_m, "m"), "c_T": q(C_T, "m"), "closing sense": sense,
                      "tip load FZ at T": q(load, "N")},
           "primitive_loads": [{"node": "T", "component": "FZ", **q(load, "N")}]}
    for x in (c_m, load):
        b64(x)
    rec.update(common_case_record(cid, model, supports, table, strict, weak, expected, loads))
    # Closed forms (formulation A written out), for the expected state.
    a3 = 3 * EI
    cf = {}
    if expected == {"gap M": "open", "gap T": "closed"}:
        RT = P - a3 * C_T / 64
        check(f"{cid}: closed form R_T contact = P - 3EI c_T/64", strict[0][2] and contact_of(strict[0], "gap T") == RT)
        check(f"{cid}: closed form u_M = sigma*(5/16) c_T", disp_at(model, strict[0], "M") == sigma * F(5, 16) * C_T)
        cf["contact T = P - 3EI c_T/L^3"] = q(RT, "N")
        cf["u_M = sigma*(5/16)*c_T"] = q(sigma * F(5, 16) * C_T, "m")
    if expected == {"gap M": "open", "gap T": "open"}:
        cf["u_T = sigma*P*64/(3EI)"] = q(sigma * P * 64 / a3, "m")
        check(f"{cid}: closed form u_T", disp_at(model, strict[0], "T") == sigma * P * 64 / a3)
    if expected == {"gap M": "closed", "gap T": "open"}:
        RM = (20 * P - a3 * c_m) / 8
        uT = sigma * (14 * P + F(5, 2) * a3 * c_m) / a3
        check(f"{cid}: closed form contact M = (20P - 3EI c_M)/8", contact_of(strict[0], "gap M") == RM)
        check(f"{cid}: closed form u_T = sigma*(14P + 2.5*3EI*c_M)/(3EI)",
              disp_at(model, strict[0], "T") == sigma * (14 * P + F(5, 2) * a3 * c_m) / a3)
        cf["contact M = (20P - 3EI c_M)/8"] = q(RM, "N")
        cf["u_T = sigma*(14P + (5/2)*3EI*c_M)/(3EI)"] = q(uT, "m")
        cf["load that would close T after M, P = 3EI (c_T - (5/2) c_M)/14"] = q(a3 * (C_T - F(5, 2) * c_m) / 14, "N")
    if expected == {"gap M": "closed", "gap T": "closed"}:
        RM = a3 * (20 * C_T - 64 * c_m) / 112
        RT = P + a3 * (20 * c_m - 8 * C_T) / 112
        check(f"{cid}: closed form contact M = 3EI(20c_T - 64c_M)/112", contact_of(strict[0], "gap M") == RM)
        check(f"{cid}: closed form contact T = P + 3EI(20c_M - 8c_T)/112", contact_of(strict[0], "gap T") == RT)
        cf["contact M = 3EI(20 c_T - 64 c_M)/112"] = q(RM, "N")
        cf["contact T = P + 3EI(20 c_M - 8 c_T)/112"] = q(RT, "N")
    if expected is None:
        check(f"{cid}: c_M = (5/16) c_T exactly", c_m == F(5, 16) * C_T)
        cf["contact T = P - 3EI c_T/L^3"] = q(P - a3 * C_T / 64, "N")
    rec["closed form"] = cf
    return rec


def contact_of(entry, sid):
    for s_, qn, v, _ in entry[2]:
        if s_ == sid and qn.startswith("contact"):
            return v
    raise KeyError(sid)


def disp_at(model, entry, node, d="UZ"):
    return entry[3][model.dof(node, d)]


def common_case_record(cid, model, supports, table, strict, weak, expected, loads, observed=False):
    rec = {}
    enum = []
    for combo, verdict, rows, u, r in table:
        e = {"states": combo_name(supports, combo)}
        if verdict is None:
            e["solvable"] = False
        else:
            e["verdict"] = verdict
            e["deciding quantities"] = deciding_rows_json(rows)
        enum.append(e)
    if expected is not None:
        check(f"{cid}: exactly one strictly admissible combination", len(strict) == 1)
        check(f"{cid}: it is the expected combination", combo_name(supports, strict[0][0]) == expected)
        check(f"{cid}: no weakly admissible combination", len(weak) == 0)
        combo, _, rows, u, r = strict[0]
        residual_check(cid, model, u, r, supports, combo, model.anchors)
        global_balance(cid, model, loads, r)
        disp, reac = full_rows(model, u, r, supports)
        rec["states"] = expected
        rec["assertion"] = "observed" if observed else "asserted"
        rec["standing"] = ("observed: the state is stated, not asserted; a margin this small may lie inside a solver's error"
                           if observed else "established: every deciding quantity lies strictly on its state's side")
        rec["deciding quantities"] = deciding_rows_json(rows)
        rec["displacements"] = disp
        rec["reactions"] = reac
    else:
        check(f"{cid}: no strictly admissible combination (boundary)", len(strict) == 0)
        check(f"{cid}: at least one weakly admissible combination", len(weak) >= 1)
        zero_supports = sorted({sid for w in weak for sid, _, v, side in w[2] if side.startswith("> 0") and v == 0})
        rec["states"] = None
        rec["assertion"] = "asserted not established"
        rec["standing"] = "not established: " + ", ".join(zero_supports) + " lies exactly on its boundary"
        rec["support on the boundary"] = zero_supports
        rec["weakly admissible combinations"] = [combo_name(supports, w[0]) for w in weak]
        # The physical values of the weak combinations are identical.
        u0, r0 = weak[0][3], weak[0][4]
        for w in weak[1:]:
            check(f"{cid}: weak combinations give identical physical values", w[3] == u0 and w[4] == r0)
        disp, reac = full_rows(model, u0, r0, supports)
        rec["deciding quantities by weak combination"] = [
            {"states": combo_name(supports, w[0]), "deciding quantities": deciding_rows_json(w[2])} for w in weak]
        rec["displacements"] = disp
        rec["reactions"] = reac
        global_balance(cid, model, loads, r0)
    rec["enumeration"] = enum
    return rec


# ----------------------------------------------------------------------------- G-MIX: a gap beside a friction shoe on a one-way rest
H_MIX, A_MIX = F(4), F(2)
MU_MIX = F(3, 8)
C_B = F(1, 1024)
MIX_NODES = {"A": (0, 0, 0), "B": (0, 0, 4), "S": (2, 0, 4)}
MIX_MEMBERS = [("A", "B"), ("B", "S")]
MIX_SUPPORTS = [
    {"id": "gap B", "kind": "gap", "node": "B", "dof": "UX", "sigma": 1, "clearance": C_B},
    {"id": "rest S", "kind": "one_way", "node": "S", "dof": "UZ", "s": 1},
    {"id": "shoe S", "kind": "friction", "node": "S", "dof": "UX", "mu": MU_MIX, "source": "rest S"},
]


def mix_flex(ei=EI, ea=EA):
    """L-frame rooted at A, DOFs (B_x, S_x, S_z); unit-load integrals by hand.

    A force X at B or S bends the riser (M = X*(h - z)); a force Fz at S bends
    the run (M = Fz*(a - x)) and the riser (M = a*Fz, constant) and compresses
    the riser; a force Fx at S stretches the run. Rotations are free."""
    h, a = H_MIX, A_MIX
    fbb = h ** 3 / (3 * ei)
    fbs = h ** 3 / (3 * ei)
    fbz = -a * h ** 2 / (2 * ei)
    fss = h ** 3 / (3 * ei) + a / ea
    fsz = -a * h ** 2 / (2 * ei)
    fzz = (a ** 3 / 3 + a ** 2 * h) / ei + h / ea
    return [[fbb, fbs, fbz], [fbs, fss, fsz], [fbz, fsz, fzz]]


MIX_DOF_OF = {"gap B": 0, "shoe S": 1, "rest S": 2}

MIX_CASES = [
    ("MIX-CLOSED-ACTIVE-SLIDE", F(16384), F(0), F(-10000), {"gap B": "closed", "rest S": "active", "shoe S": "slide+"},
     "A large +X load at the riser top closes the gap; the weight keeps the rest bearing; the run carries S past its seat, so the shoe slides +X."),
    ("MIX-OPEN-ACTIVE-STICK", F(2000), F(1000), F(-10000), {"gap B": "open", "rest S": "active", "shoe S": "stick"},
     "Moderate +X loads at the riser top and at S, and a weight at S: the gap stays open and the shoe sticks."),
    ("MIX-CLOSED-LIFTED", F(16384), F(0), F(4096), {"gap B": "closed", "rest S": "inactive", "shoe S": "inactive"},
     "The +X load closes the gap and an uplift at S lifts the rest; the shoe's normal is then 0 and it is inactive."),
]


def mix_model():
    return FrameModel(MIX_NODES, MIX_MEMBERS, ["A"], MIX_SUPPORTS)


def mix_case(model, cid, gx, px, pz, expected, description, observed=False, perturb=True):
    loads = {("B", "FX"): gx, ("S", "FX"): px, ("S", "FZ"): pz}
    loads_at = [gx, px, pz]
    flex = mix_flex()
    table = enumerate_case(cid, model, MIX_SUPPORTS, loads, flex, MIX_DOF_OF, loads_at)
    strict = [t for t in table if t[1] == "strict"]
    weak = [t for t in table if t[1] == "weak"]
    for x in (gx, px, pz):
        b64(x)
    rec = {"id": cid, "set": "G-MIX", "description": description,
           "inputs": {"Gx at B": q(gx, "N"), "Px at S": q(px, "N"), "Pz at S": q(pz, "N"), "c_B": q(C_B, "m"),
                      "mu": str(MU_MIX)},
           "primitive_loads": [{"node": n_, "component": c_, **q(v, "N")} for (n_, c_), v in loads.items() if v != 0]}
    rec.update(common_case_record(cid, model, MIX_SUPPORTS, table, strict, weak, expected, loads, observed))
    if perturb and expected is not None:
        # Robustness: the strict state is unchanged with EI and EA each perturbed by +-1e-9 relative (formulation A).
        for fe, fa in product((F(1) - F(1, 10 ** 9), F(1) + F(1, 10 ** 9)), repeat=2):
            fl = mix_flex(EI * fe, EA * fa)
            sols = []
            for combo in product(*(states_for(s["kind"]) for s in MIX_SUPPORTS)):
                sol = solve_flex(MIX_SUPPORTS, fl, MIX_DOF_OF, loads_at, combo)
                if sol is not None and judge(MIX_SUPPORTS, combo, sol)[0] == "strict":
                    sols.append(combo_name(MIX_SUPPORTS, combo))
            check(f"{cid}: strict state unchanged with EI*{float(fe)!r}, EA*{float(fa)!r}", sols == [expected])
    return rec


def mix_threshold(model, pz):
    """Gx* at which u_x(B) reaches c_B with the rest active and the shoe sliding +X.

    u_x(B) is affine in Gx in that state; two solves fix it exactly."""
    combo = ("open", "active", "slide+")
    vals = []
    for gx in (F(0), F(1)):
        sol = solve_flex(MIX_SUPPORTS, mix_flex(), MIX_DOF_OF, [gx, F(0), pz], combo)
        vals.append(sol["gap B"][0])
    slope = vals[1] - vals[0]
    return (C_B - vals[0]) / slope


# ----------------------------------------------------------------------------- build
def build():
    CHECKS.clear()
    cases = []
    for c in G2_CASES:
        cases.append(g2_case(*c))
    model = mix_model()
    # The flexibility written by hand equals formulation B's response to unit loads.
    for j, (node, comp) in enumerate((("B", "FX"), ("S", "FX"), ("S", "FZ"))):
        free = FrameModel(MIX_NODES, MIX_MEMBERS, ["A"], [])
        u, _ = free.solve({(node, comp): F(1)}, ())
        col = [u[free.dof("B", "UX")], u[free.dof("S", "UX")], u[free.dof("S", "UZ")]]
        check(f"G-MIX flexibility column {node} {comp}: closed form equals stiffness", col == [r_[j] for r_ in mix_flex()])
    for j, node in enumerate(("M", "T")):
        free = FrameModel(G2_NODES, G2_MEMBERS, ["A"], [])
        u, _ = free.solve({(node, "FZ"): F(1)}, ())
        col = [u[free.dof("M", "UZ")], u[free.dof("T", "UZ")]]
        check(f"G-2 flexibility column {node}: closed form equals stiffness", col == [r_[j] for r_ in G2_FLEX])
    base = next(c for c in cases if c["id"] == "G2-M-CLOSED-T-OPEN")
    mirror = next(c for c in cases if c["id"] == "G2-MIRROR-M-CLOSED-T-OPEN")

    def negated(rows):
        if isinstance(rows, dict):
            if "exact" in rows:
                return F(rows["exact"])
            return {k: negated(v) for k, v in rows.items() if k != "component"}
        return rows

    nb, nm = negated(base["displacements"]), negated(mirror["displacements"])
    check("G-2 mirror: every displacement is the base case's negated",
          all(nm[n_][d] == -nb[n_][d] for n_ in nb for d in nb[n_]))
    rb, rm = negated(base["reactions"]), negated(mirror["reactions"])
    check("G-2 mirror: every reaction is the base case's negated",
          all((rm[k] == -rb[k]) if isinstance(rb[k], F) else all(rm[k][d] == -rb[k][d] for d in rb[k]) for k in rb))
    check("G-2 mirror: the deciding margins equal the base case's",
          [x["exact"] for x in base["deciding quantities"]] == [x["exact"] for x in mirror["deciding quantities"]])
    for c in MIX_CASES:
        cases.append(mix_case(model, *c))
    pz = F(-10000)
    gstar = mix_threshold(model, pz)
    lo = F((gstar * 256).numerator // (gstar * 256).denominator, 256)
    hi = lo + F(1, 256)
    check("G-MIX threshold lies strictly between the pair", lo < gstar < hi)
    near = [
        ("MIX-NEAR-OPEN", lo, F(0), pz, {"gap B": "open", "rest S": "active", "shoe S": "slide+"},
         "Gx one 1/256 N step below the closure threshold Gx*: the gap is just open."),
        ("MIX-NEAR-CLOSED", hi, F(0), pz, {"gap B": "closed", "rest S": "active", "shoe S": "slide+"},
         "Gx one 1/256 N step above the closure threshold Gx*: the gap is just closed."),
    ]
    for c in near:
        cases.append(mix_case(model, *c, observed=True, perturb=False))
    thresholds = {"G-MIX gap closure, Pz = -10000 N, rest active, shoe sliding +X": {
        "Gx*": q(gstar, "N"), "pair": [q(lo, "N"), q(hi, "N")]},
        "G-2 P* = 3EI c_T / L^3 (T closes with M open)": q(P_STAR, "N"),
        "G-2 c_M boundary (5/16) c_T": q(F(5, 16) * C_T, "m")}
    doc = {
        "schema": "swbpipe.validation_reference.kd5_gap.v1",
        "status": "candidate frozen references, derived by their author; survived an independent refutation (no mechanical solution refuted); the relabelling of rejected trials made after it survived a bounded refutation and changes no value",
        "independence": "Standard-library Python; reads, imports and runs no product code, output, fixture or schema. "
                        "Two formulations (force method, direct stiffness) agree exactly on every support DOF of every state.",
        "governing_text": ["execution/PKG-04/DEL-04-04/ScopeOfWork.md (state law, friction law, friction normal source, admissibility confirmation)",
                           "execution/PKG-04/DEL-04-01/ScopeOfWork.md REQ-016"],
        "constants": {"section": {"outside diameter": q(F(OD_M), "m"), "wall": q(F(WALL_M), "m"),
                                  "A (binary64 leaf)": q(A, "m^2"), "I = Iy = Iz (binary64 leaf)": q(I, "m^4"),
                                  "J = 2I (binary64 leaf)": q(J, "m^4")},
                      "E": q(E, "Pa"), "G": q(G, "Pa"), "EI": q(EI, "N*m^2"), "EA": q(EA, "N"),
                      "shear model": "euler_bernoulli"},
        "models": {
            "G-2": {"nodes": {k: list(v) for k, v in G2_NODES.items()}, "members": G2_MEMBERS, "anchor": "A",
                    "supports": [{"id": "gap M", "node": "M", "dof": "UZ", "clearance": "c_M (per case)"},
                                 {"id": "gap T", "node": "T", "dof": "UZ", "clearance": str(C_T)}],
                    "flexibility (M, T) in m/N": [[q(x, "m/N") for x in r_] for r_ in G2_FLEX]},
            "G-MIX": {"nodes": {k: list(v) for k, v in MIX_NODES.items()}, "members": MIX_MEMBERS, "anchor": "A",
                      "supports": [{k: (str(v) if isinstance(v, F) else v) for k, v in s.items()} for s in MIX_SUPPORTS],
                      "flexibility (B_x, S_x, S_z) in m/N": [[q(x, "m/N") for x in r_] for r_ in mix_flex()]}},
        "conventions": {
            "reaction": "support-on-pipe force (K u - f) at the DOF, global axes",
            "gap": "sigma = -1 closes in the negative sense, +1 in the positive; closed: u = sigma*c and contact -sigma*R > 0; open: R = 0 and c - sigma*u > 0",
            "one-way": "bearing sense s = +1 (bears on a positive reaction); active: u = 0 and s*R > 0; inactive: R = 0 and s*u > 0",
            "friction": "N = s*R of its source while the source is active, else 0; stick: u = 0 and mu*N - |T| > 0; slide d: T = -d*mu*N and d*u > 0; inactive: source released and T = 0",
            "trial normal": "N = s*R_source while the source is active and s*R_source > 0, else +0 (DEL-04-04). A rejected trial whose signed source reaction is not positive reports it as 'signed trial source reaction', not as N",
            "established": "every deciding quantity strictly on its state's side; a zero margin is weak and not established"},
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
            print(c["id"], c["states"], c["assertion"])
            for row in c.get("deciding quantities", []):
                print("   ", row["support"], row["quantity"], row["exact"], f"({row['value']:.6g} {row['unit']})")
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
