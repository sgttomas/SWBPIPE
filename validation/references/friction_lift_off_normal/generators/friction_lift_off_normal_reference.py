#!/usr/bin/env python3
"""Lift-off twins of three friction_one_way_normal cases.

`validation/references/friction_one_way_normal` publishes a friction shoe whose
normal is the reaction of a one-way rest. This generator solves three of its
cases (STICK, SLIDE-POS-B, LIFT-0) with the rest a lift-off support instead
(contact on a positive reaction). DEL-04-04 gives a one-way and a lift-off
support the same state law, the same system and the same normal source rule,
so every value is identical by construction. The generator solves both models
and asserts that identity value by value, and also asserts the exact values
that the one-way package's README prints for those cases.

Standard-library Python 3 only. This generator imports, reads and runs no
product code, product output, fixture or schema, and reads no file other than
the ones it writes. All inputs are invented (the one-way package's).

Two formulations, written separately, solve every combination of states:
  A  the force method on the closed-form flexibility at S and B;
  B  direct stiffness with Euler-Bernoulli 12x12 elements in exact rationals.

The section's A and I carry a factor pi. Both formulations work with the
pi-free parts A/pi and I/pi, so reactions come out exact rationals and every
displacement and rotation is an exact rational divided by pi.

Modes:
  python3 -I -B friction_lift_off_normal_reference.py          check frozen bytes
  python3 -I -B friction_lift_off_normal_reference.py --write  rewrite on purpose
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
HASHED = ("README.md", "generators/friction_lift_off_normal_reference.py", REFERENCES)
DOFS = ("UX", "UY", "UZ", "RX", "RY", "RZ")
RNAME = {"UX": "FX", "UY": "FY", "UZ": "FZ", "RX": "MX", "RY": "MY", "RZ": "MZ"}
CHECKS = []


def check(label, condition):
    CHECKS.append(label)
    if not condition:
        raise SystemExit(f"CHECK FAILED: {label}")


# ----------------------------------------------------------------------------- constants (friction_one_way_normal)
# Annulus D = 1/4 m, t = 1/64 m: A = 15*pi/4096 m^2, I = 1695*pi/67108864 m^4,
# J = 2I; E = 2e11 Pa, nu = 1/4 (G = E/(2(1+nu)); nothing twists). Only the
# pi-free parts enter the solves (see the module docstring).
D_M, T_M = F(1, 4), F(1, 64)
A_OVER_PI = (D_M ** 2 - (D_M - 2 * T_M) ** 2) / 4
I_OVER_PI = (D_M ** 4 - (D_M - 2 * T_M) ** 4) / 64
check("A/pi = 15/4096 (annulus D = 1/4, t = 1/64)", A_OVER_PI == F(15, 4096))
check("I/pi = 1695/67108864", I_OVER_PI == F(1695, 67108864))
A, I, J = A_OVER_PI, I_OVER_PI, 2 * I_OVER_PI
E = F(2 * 10 ** 11)
NU = F(1, 4)
G = E / (2 * (1 + NU))
EI, EA = E * I, E * A  # each divided by pi
check("EI/pi = 82763671875/16384 N*m^2", EI == F(82763671875, 16384))
check("EA/pi = 732421875 N", EA == F(732421875))


def b64(x):
    """The binary64 value of x, asserting that it is exact."""
    v = float(x)
    check(f"input {x} is exact in binary64", F(v) == F(x))
    return v


# pi enclosed between rationals by Machin's formula with alternating-series
# remainders: pi = 16 atan(1/5) - 4 atan(1/239).
def _atan_inv_bounds(x, terms):
    s, sign = F(0), 1
    for k in range(terms):
        s += sign * F(1, (2 * k + 1) * x ** (2 * k + 1))
        sign = -sign
    nxt = F(1, (2 * terms + 1) * x ** (2 * terms + 1))
    return (s, s + nxt) if terms % 2 == 0 else (s - nxt, s)


_a5, _a239 = _atan_inv_bounds(5, 60), _atan_inv_bounds(239, 30)
PI_LO = 16 * _a5[0] - 4 * _a239[1]
PI_HI = 16 * _a5[1] - 4 * _a239[0]
check("pi enclosure is narrower than 1e-60", PI_HI - PI_LO < F(1, 10 ** 60) and PI_LO < F(355, 113) < PI_HI + 1)


def over_pi_value(x):
    """The binary64 nearest x/pi, when the enclosure decides it."""
    x = F(x)
    if x == 0:
        return 0.0
    a, b = float(x / PI_HI), float(x / PI_LO)
    check(f"binary64 of ({x})/pi is decided by the pi enclosure", a == b)
    return a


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
    """A length, rotation or flexibility is printed as (x)/pi; anything else as x."""
    x = F(x)
    if unit in ("m", "rad", "m/N"):
        return {"exact": "0" if x == 0 else f"({x})/pi", "value": over_pi_value(x), "unit": unit}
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



# ----------------------------------------------------------------------------- the L-frame and its supports
H_L, A_L = F(3), F(2)
MU = F(3, 8)
NODES = {"A": (0, 0, 0), "B": (0, 0, 3), "S": (2, 0, 3)}
MEMBERS = [("A", "B"), ("B", "S")]


def supports_with(rest_kind):
    return [
        {"id": "rest S", "kind": rest_kind, "node": "S", "dof": "UZ", "s": 1},
        {"id": "shoe S", "kind": "friction", "node": "S", "dof": "UX", "mu": MU, "source": "rest S"},
    ]


def flex():
    """L-frame rooted at A, DOFs (B_x, S_x, S_z), all over pi; unit-load integrals by hand."""
    h, a = H_L, A_L
    fbb = h ** 3 / (3 * EI)
    fbs = h ** 3 / (3 * EI)
    fbz = -a * h ** 2 / (2 * EI)
    fss = h ** 3 / (3 * EI) + a / EA
    fsz = -a * h ** 2 / (2 * EI)
    fzz = (a ** 3 / 3 + a ** 2 * h) / EI + h / EA
    return [[fbb, fbs, fbz], [fbs, fss, fsz], [fbz, fsz, fzz]]


# The one-way package README's printed flexibilities at S (times pi).
FLEX = flex()
check("f_xx = 147682/(82763671875 pi) (one-way package README)", FLEX[1][1] == F(147682, 82763671875))
check("f_xz = -49152/(27587890625 pi) (one-way package README)", FLEX[1][2] == F(-49152, 27587890625))
check("f_zz = 721913/(248291015625 pi) (one-way package README)", FLEX[2][2] == F(721913, 248291015625))

# support id -> index into (B_x, S_x, S_z); the load vector is (Gx, Px, Pz).
DOF_OF = {"shoe S": 1, "rest S": 2}

# Three twins: id, Gx at B, Px at S, Pz at S, expected states, the one-way README's printed exact values.
TWINS = [
    ("STICK", F(2000), F(0), F(-10000), {"rest S": "active", "shoe S": "stick"},
     "Weight on the shoe and a moderate lateral load at the riser top: the lift-off rest bears and the shoe sticks.",
     {"N": F(207018674458000, 20691869929), "T": F(-41220587520000, 20691869929)}),
    ("SLIDE-POS-B", F(8000), F(0), F(-10000), {"rest S": "active", "shoe S": "slide+"},
     "A large +X load at the riser top presses S down (N above the weight) and the shoe slides +X.",
     {"N": F(10758074000, 887801), "T": F(-4034277750, 887801), "u_x(S)*pi": F(464735333836, 195940455078125)}),
    ("LIFT-0", F(0), F(0), F(2000), {"rest S": "inactive", "shoe S": "inactive"},
     "An uplift at S lifts the lift-off rest; the shoe's normal is 0 and it is inactive.", {}),
]


def twin_case(cid, gx, px, pz, expected, description, printed):
    loads = {("B", "FX"): gx, ("S", "FX"): px, ("S", "FZ"): pz}
    loads_at = [gx, px, pz]
    for x in (gx, px, pz):
        b64(x)
    recs = {}
    for kind in ("lift_off", "one_way"):
        sup = supports_with(kind)
        model = FrameModel(NODES, MEMBERS, ["A"], sup)
        table = enumerate_case(f"{cid} ({kind})", model, sup, loads, FLEX, DOF_OF, loads_at)
        strict = [t for t in table if t[1] == "strict"]
        weak = [t for t in table if t[1] == "weak"]
        recs[kind] = (common_case_record(f"{cid} ({kind})", model, sup, table, strict, weak, expected, loads), strict[0])
    lift, one = recs["lift_off"][0], recs["one_way"][0]
    check(f"{cid}: the lift-off twin's record equals the one-way record, value for value", lift == one)
    combo, _, rows, u, r = recs["lift_off"][1]
    model = FrameModel(NODES, MEMBERS, ["A"], supports_with("lift_off"))
    N = r[model.dof("S", "UZ")] if expected["rest S"] == "active" else F(0)
    T = r[model.dof("S", "UX")]
    if "N" in printed:
        check(f"{cid}: N equals the one-way README's printed value", N == printed["N"])
        check(f"{cid}: T equals the one-way README's printed value", T == printed["T"])
    if "u_x(S)*pi" in printed:
        check(f"{cid}: u_x(S) equals the one-way README's printed value", u[model.dof("S", "UX")] == printed["u_x(S)*pi"])
    if expected["rest S"] == "inactive":
        # Closed form: the free cantilever, u = flex * P.
        for name, k_ in (("UX", 1), ("UZ", 2)):
            check(f"{cid}: u_{name}(S) is the free cantilever's", u[model.dof("S", name)] == sum(FLEX[k_][j] * loads_at[j] for j in range(3)))
    rec = {"id": f"{cid}-LIFT-OFF", "twin of": f"friction_one_way_normal {cid}", "description": description,
           "inputs": {"Gx at B": q(gx, "N"), "Px at S": q(px, "N"), "Pz at S": q(pz, "N"), "mu": str(MU)},
           "primitive_loads": [{"node": n_, "component": c_, **q(v, "N")} for (n_, c_), v in loads.items() if v != 0],
           "identity": "every value below equals the one-way model's, solved by this generator (asserted), and the "
                       "printed exact values of the one-way package's README (asserted)",
           "normal N": q(N, "N"), "tangential T": q(T, "N")}
    rec.update(lift)
    return rec


# ----------------------------------------------------------------------------- build
def build():
    cases = [twin_case(*t) for t in TWINS]
    for j, (node, comp) in enumerate((("B", "FX"), ("S", "FX"), ("S", "FZ"))):
        free = FrameModel(NODES, MEMBERS, ["A"], [])
        u, _ = free.solve({(node, comp): F(1)}, ())
        col = [u[free.dof("B", "UX")], u[free.dof("S", "UX")], u[free.dof("S", "UZ")]]
        check(f"flexibility column {node} {comp}: closed form equals stiffness", col == [r_[j] for r_ in FLEX])
    return {
        "schema": "swbpipe.validation_reference.friction_lift_off_normal.v1",
        "status": "candidate frozen references, derived by their author; survived an independent refutation (no mechanical solution refuted); the relabelling of rejected trials made after it survived a bounded refutation and changes no value",
        "independence": "Standard-library Python; reads, imports and runs no product code, output, fixture or schema. "
                        "Two formulations (force method, direct stiffness) agree exactly on every support DOF of every state.",
        "governing_text": ["execution/PKG-04/DEL-04-04/ScopeOfWork.md (state law, friction law, friction normal source, admissibility confirmation)",
                           "execution/PKG-04/DEL-04-01/ScopeOfWork.md REQ-016"],
        "constants": {"section": {"D": {"exact": "1/4", "value": 0.25, "unit": "m"},
                                  "t": {"exact": "1/64", "value": 0.015625, "unit": "m"},
                                  "A": {"exact": "15*pi/4096", "unit": "m^2"}, "I": {"exact": "1695*pi/67108864", "unit": "m^4"},
                                  "corrosion allowance and mill tolerance": "0"},
                      "E": q(E, "Pa"), "nu": "1/4", "shear model": "euler_bernoulli",
                      "EI": {"exact": f"{EI}*pi", "unit": "N*m^2"}, "EA": {"exact": f"{EA}*pi", "unit": "N"}},
        "model": {"nodes": {k: list(v) for k, v in NODES.items()}, "members": MEMBERS, "anchor": "A",
                  "supports": [{k: (str(v) if isinstance(v, F) else v) for k, v in s.items()} for s in supports_with("lift_off")],
                  "flexibility (B_x, S_x, S_z)": [[q(x, "m/N") for x in r_] for r_ in FLEX]},
        "conventions": {
            "reaction": "support-on-pipe force (K u - f) at the DOF, global axes",
            "lift-off": "contact on a positive reaction (s = +1); active: u = 0 and s*R > 0; inactive: R = 0 and s*u > 0",
            "friction": "N = s*R of its source while the source is active, else 0; stick: u = 0 and mu*N - |T| > 0; slide d: T = -d*mu*N and d*u > 0; inactive: source released and T = 0",
            "trial normal": "N = s*R_source while the source is active and s*R_source > 0, else +0 (DEL-04-04). A rejected trial whose signed source reaction is not positive reports it as 'signed trial source reaction', not as N",
            "established": "every deciding quantity strictly on its state's side; a zero margin is weak and not established",
            "pi": "lengths, rotations and flexibilities are printed as (rational)/pi; value is the binary64 nearest, decided by a rational enclosure of pi"},
        "cases": cases,
        "checks": {"count": len(CHECKS), "all pass": True},
    }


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
