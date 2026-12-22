"""Eccentric forces and free couples transported to a common point."""
import json

O = (0, 0, 0)
P = (-2, 4, 1)
NODES = {"A": (1, 1, 2), "B": (3, 1, 2), "C": (5, 1, 2), "D": (5, 2, 2)}
PIPE = dict(OD_m=.2, wall_m=.02, E_Pa=200e9, nu=.25, pressure_Pa=0,
            bending="Euler-Bernoulli", members=["AB", "BC", "CD"])
MODEL = dict(nodes_m=NODES, fixed="A", pipe=PIPE, up="+Y", route="exact")
# Deliberately equal resultants with different application points and sources.
CASES = {
    "offset": [("tip", "D", (60, -250, 130), O), ("point", "B", (-30, 40, 15), O),
               ("couple", "C", O, (12, 37, -53))],
    "transported": [("central", "C", (60, -250, 130), O), ("other", "B", (-30, 40, 15), O),
                    ("adjusted", "C", O, (142, 37, -113))],
    "edited": [("tip", "D", (60, -200, 130), O), ("point", "B", (-30, 40, 15), O),
               ("couple", "C", O, (12, 37, -53))],
}


def arm(node, point, force):
    x, y, z = [a-b for a, b in zip(NODES[node], point)]
    u, v, w = force
    return (y*w-z*v, z*u-x*w, x*v-y*u)


def add(*terms):
    return tuple(map(sum, zip(*terms, strict=True)))


def scale(factor, row):
    return tuple(factor*x for x in row)


def resultant(actions, point):
    force = add(*(f for _, _, f, _ in actions))
    moment = add(*(add(arm(n, point, f), m) for _, n, f, m in actions))
    return force, moment


def distinguish(value, wrong):
    return any(abs(x-y) > 1e-4 + max(1e-6*abs(x), 1e-8*max(map(abs, value)))
               for x, y in zip(value, wrong, strict=True))


def solve(actions):
    force, moment = resultant(actions, P)
    # Cut at the clamp, independently take moments about A and transport R.
    reaction = scale(-1, force)
    couple = scale(-1, resultant(actions, NODES["A"])[1])
    support_moment = add(couple, arm("A", P, reaction))
    assert add(moment, support_moment) == O
    assert distinguish(moment, resultant(actions, O)[1])
    rows = {}
    for source, node, f, m in actions:
        applied = add(arm(node, P, f), m)
        rows[source] = dict(node=node, XYZ_m=NODES[node], F_N=f, couple_Nm=m, M_P_Nm=applied)
        assert distinguish(applied, O)
        for multiple in (-1, 0, 2):
            assert distinguish(moment, add(moment, scale(multiple-1, applied)))
    assert len(rows) == len(actions)
    return dict(model="elbow", sources=rows, applied=dict(F_N=force, M_P_Nm=moment),
                support_A=dict(F_N=reaction, couple_Nm=couple, M_P_Nm=support_moment))


answers = {name: solve(actions) for name, actions in CASES.items()}
offset, moved, edited = (answers[key] for key in ("offset", "transported", "edited"))
assert offset["applied"] == moved["applied"] and offset["support_A"] == moved["support_A"]
assert offset["sources"].keys().isdisjoint(moved["sources"])
assert distinguish(offset["applied"]["F_N"], edited["applied"]["F_N"])
assert distinguish(offset["applied"]["M_P_Nm"], edited["applied"]["M_P_Nm"])
assert distinguish(offset["sources"]["tip"]["M_P_Nm"], moved["sources"]["central"]["M_P_Nm"])
assert distinguish(offset["sources"]["couple"]["couple_Nm"], moved["sources"]["adjusted"]["couple_Nm"])
with open("expected.json", "w", encoding="utf-8") as stream:
    json.dump(dict(models={"elbow": MODEL}, point_P_m=P, cases=answers), stream, indent=2)
    stream.write("\n")
