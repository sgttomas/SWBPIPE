# Independent refutation of the G-2 and G-MIX gap references

The mechanical results survive refutation for all eleven cases at `39dc4e63d15e81a21388cfa662f31536aaa4ed3e`. The boundary at M is exact. Both near-closure observations are on the reported side. The confirmation reported for MIX-CLOSED-LIFTED requires the frozen one-way package’s source-first reading. Five rejected trials in that case label a negative signed trial reaction as a friction normal.

## Candidate bytes and independence

| File at the reviewed commit | SHA-256 |
| --- | --- |
| `README.md` | `941f5dc903a3f27d38b581903fbefbbad2008beb2725db97ee033cbdd56eaae6` |
| `generators/kd5_gap_reference.py` | `181c636b3c4f7a1f2256fec0d141cdf0527781992ab6c618b093496403e9d898` |
| `references.json` | `ebb00bb24266c8f36ab933f618c2504e8b593f5ded02d640818fb58d93699c32` |

I read the reference claims, the support law in DEL-04-04, DEL-04-01 REQ-016, and the relevant frozen W-16 and one-way references. I neither read nor used product code, product output or generator source. I ran the candidate generator once with `--write` in a detached checkout at the stated commit. The SHA256SUMS checks passed before and after, and the regenerated files matched the commit byte for byte.

## Independent calculation

My standard-library scratch program ran with `python3 -I -B`. For each trial set of support forces it carried axial force and bending moment from the free end back to the anchor by cut equilibrium. It then propagated rotations and translations from the anchor by integrating axial strain and curvature on each member. For length L and endpoint moments M₀, M₁, the change in rotation is L(M₀ + M₁)/(2EI). The integral of rotation along the member is Lθ₀ + L²(2M₀ + M₁)/(6EI). Positive RY turns +Z toward +X. I solved the remaining support equations by determinants. This uses neither published flexibility as input nor an assembled stiffness matrix.

The W-16 binary64 section leaves, E and G matched its frozen JSON. I used those exact dyadic leaves. The two 2 m collinear spans, the 4 m riser and 2 m run, nodal loads, clearances, closing senses, rest direction, shoe axis and μ = 3/8 agree with the candidate description. The mixed model reuses the one-way frame’s arrangement with its stated change in riser height and constants. Each force acts on the pipe. A closed gap’s positive contact magnitude is −σR. The −10,000 N at S is a nodal load.

I enumerated four states per G-2 case and sixteen per G-MIX case, 104 trials in total. Exact rational comparison covered the two model flexibilities, every trial verdict and deciding row, the published nodal translations and rotations, anchor force and moment, individual signed support forces and G-2 closed forms. All 736 numeric leaves carrying both `exact` and `value` rounded to their published binary64. Table decimals below are rounded for display.

## Case verdicts

| Case | Mechanical verdict | Independent deciding quantities |
| --- | --- | --- |
| G2-T-CLOSED-M-OPEN | Not refuted. M open, T closed | M clearance remaining 3/16384 m, T contact 259.304584 N |
| G2-BOTH-OPEN | Not refuted. Both open | Clearances remaining 0.0003336979154 m at M and 0.0004818958294 m at T |
| G2-M-CLOSED-T-OPEN | Not refuted. M closed, T open | M contact 1027.304584 N, T clearance remaining 0.0002385533820 m |
| G2-BOTH-CLOSED | Not refuted. Both closed | Contact 1732.768565 N at M and 229.814408 N at T |
| G2-M-TOUCH-BOUNDARY | Not refuted. No strict state | With T closed, open M has zero clearance remaining and closed M has zero contact. Both trials give identical displacements and reactions, including T contact 259.304584 N. The two other trials fail. |
| G2-MIRROR-M-CLOSED-T-OPEN | Not refuted. M closed, T open | M signed reaction −1027.304584 N. Every displacement and reaction reverses sign from G2-M-CLOSED-T-OPEN. Both margins agree. |
| MIX-CLOSED-ACTIVE-SLIDE | Not refuted. Closed, active, slide +X | Gap contact 11700.973355 N, N = 10604.738870 N, T = −3976.777076 N, slip 0.000969692382 m |
| MIX-OPEN-ACTIVE-STICK | Not refuted. Open, active, stick | Gap clearance remaining 0.000973111693 m, N = 10002.136921 N, T = −2997.504378 N, stick margin 753.296968 N |
| MIX-CLOSED-LIFTED | Not refuted mechanically. Closed, released, inactive. Confirmation is conditional. | Gap contact 13059.304584 N, rest separation 0.004228396997 m, N = T = 0 |
| MIX-NEAR-OPEN | Not refuted as an observation. Open, active, slide +X | Gap clearance remaining 3.356918435 × 10⁻⁹ m, N = 10604.736791 N |
| MIX-NEAR-CLOSED | Not refuted as an observation. Closed, active, slide +X | Gap contact 0.0006989853914 N, N = 10604.738870 N |

Each interior state in the table is the only admissible combination for its specified loads. For G-2 the first tip contact occurs at 555683095876455/2199023255552 N. With M’s clearance 1/8192 m, the transition to both closed occurs at 22/7 of that tip load. The boundary clearance 5/16384 m is exactly representable.

The G-MIX loads selected during derivation produce the three intended interiors. They persist for all four independent corners of ±10⁻⁹ relative changes to EA and EI. Solving the open-gap, active-rest, slide-positive branch for the load at which B reaches its clearance gives Gx* = 401184444350933705107070886231165/85667768898867574973243850752 N. The two adjacent multiples of 1/256 N are precisely 599427/128 and 1198855/256 N. Those loads are binary64-exact. The threshold itself is non-dyadic. Both records are observations and supply no required consumer verdict.

## Limits for use

DEL-04-04’s state and source laws give MIX-CLOSED-LIFTED a released rest and an inactive shoe. The frozen `friction_one_way_normal/README.md`, “Decided reading”, establishes the source first. The literal confirmation parenthesis at `execution/PKG-04/DEL-04-04/ScopeOfWork.md:32` still requires a derived normal to be established as nonzero. Under that wording the zero normal leaves the case unconfirmed. The JSON’s unqualified standing needs this condition.

In five rejected active-rest trials for MIX-CLOSED-LIFTED the quantity labelled `normal N = s*R_source` takes a negative value. With the gap open and the shoe assumed stuck the signed reaction is −4078.494340 N. DEL-04-04 line 29 defines N as +0 when sR ≤ 0. These signed trial terms correctly expose a failed branch. A consumer comparing physical normal or capacity must first reject that branch.

Geometry, load, support data and state margins suffice for this calculation. Consumers need the W-16 normalized A and I to reproduce the exact boundary. The review establishes neither product convergence nor a product comparison tolerance. DEL-04-01 REQ-016 gives the standing of a case with a gap at the reviewed revision.
