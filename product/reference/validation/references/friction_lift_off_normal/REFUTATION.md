# Independent refutation of the lift-off friction-normal twins

All three mechanical twins survive refutation at `39dc4e63d15e81a21388cfa662f31536aaa4ed3e`. LIFT-0-LIFT-OFF has strictly positive separation and zero shoe force. Its confirmation follows the frozen one-way package’s decided reading. The literal confirmation sentence in the governing scope leaves it unconfirmed.

## Candidate bytes and independence

| File at the reviewed commit | SHA-256 |
| --- | --- |
| `README.md` | `c1795c4cb36d0a0ee2069be1c029c4469be2e67a83e8ce6cbae58dc0b1e7bb87` |
| `generators/friction_lift_off_normal_reference.py` | `a5a3d86800c5eee92acb1565d6e8c1b33c6d58505383ae971299edeb4e0fe6f1` |
| `references.json` | `7052ff9ef48f0551392f0e9e92205523897956d7432ba74a61bbc94b9db17b75` |

I read the candidate README and JSON, the frozen one-way README and JSON, the DEL-04-04 support law and DEL-04-01 REQ-016. I neither read nor used product code, product output or generator source. I ran the candidate generator once with `--write` in a detached checkout at the stated commit. SHA256SUMS passed before and after and the regenerated files matched the reviewed bytes.

## Independent calculation

I reconstructed the 3 m riser and 2 m run with A fixed, free rotation at S, the lift-off rest at S on UZ of sense +1, and the shoe on UX taking its normal from that rest. The frozen one-way source has the same frame, loads, E = 200 GPa, ν = 1/4, μ = 3/8 and Euler–Bernoulli members. From D = 1/4 m and t = 1/64 m, the annulus gives A = 15π/4096 m² and I = 1695π/67108864 m⁴.

For each trial I transported the nodal force and moment resultants back along the members by cut equilibrium, then integrated M/EI and N_axial/EA forward from the anchor to recover the rotation and both translations at B and S. I solved the support equilibrium and compatibility equations by determinants. I independently changed a held DOF to a zero-force condition on release and coupled the slide force to the trial rest reaction for each sliding direction.

My standard-library scripts ran with `python3 -I -B` in scratch. They used exact rational functions of π. An independent rational interval from the positive-tail Bailey–Borwein–Plouffe series established signs and binary64 rounding. All 175 leaves carrying both `exact` and `value` agreed to the bit. Exact comparisons covered the model flexibility, all 24 trial verdicts and deciding rows, all published nodal DOFs and reactions, and the common displacements, support and anchor reactions, normal and tangential forces and strict verdicts in the frozen twins.

## Case verdicts

| Case | Mechanical verdict | Independent deciding quantities |
| --- | --- | --- |
| STICK-LIFT-OFF | Not refuted. Active rest, sticking shoe | N = 207018674458000/20691869929 N, T = −41220587520000/20691869929 N, μN − abs(T) = 36411415401750/20691869929 N (1759.696708 N) |
| SLIDE-POS-B-LIFT-OFF | Not refuted. Active rest, slide +X | N = 10758074000/887801 N, T = −4034277750/887801 N, uₓ(S) = 464735333836/(195940455078125π) m (0.0007549735003 m) |
| LIFT-0-LIFT-OFF | Not refuted mechanically. Both supports inactive. Confirmation is conditional. | With +2000 N on UZ, separation is 11550608/(1986328125π) m (0.001850989608 m). N = T = 0. |

Under the source-first reading, each case has one strictly admissible pair, seven inadmissible pairs and no weak pair. The active stick and slide cases satisfy either reading of the confirmation text.

## Limits for use

DEL-04-04 calls a shoe inactive while its normal does not bear and gives N = +0 on release. DEL-04-01 REQ-016 calls for establishing the unilateral source’s state first. Positive separation in LIFT-0 proves that release without a sign test on a rounded zero. This supports the reading in the frozen one-way README, “Decided reading”. Its replacement parenthesis is explicitly pending at the reviewed commit. The confirmation definition in `execution/PKG-04/DEL-04-04/ScopeOfWork.md:32` still says “a friction normal derived from a reaction, which must be established as nonzero”. Under the literal sentence there is no confirmed pair for LIFT-0. The candidate README discloses this alternative. The case’s JSON `standing` and `strict` enumeration flag carry only the primary reading.

In all four LIFT-0 trials that assume an active rest, the JSON labels a negative signed reaction as the shoe normal. In the active/stick trial sR = −2000 N and the listed trial margin is −750 N. The physical normal defined in DEL-04-04 line 29 is +0 for sR ≤ 0. Read those signed entries as algebraic trials rejected at the rest.

The specified dimensions, material inputs, coefficient and loads can be authored exactly in binary64. The ideal annular rigidities involve π. Reactions are global support-on-pipe forces, translations use metres and rotations use radians. A consumer has sufficient data for the model and needs the named standing interpretation for LIFT-0. This review supplies no product comparison, confirmation enclosure or tolerance.
