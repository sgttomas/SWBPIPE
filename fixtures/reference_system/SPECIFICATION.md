# The reference system

This document specifies one invented piping system on which the release target
[`docs/RELEASE_TARGET_v1.0.md`](../../docs/RELEASE_TARGET_v1.0.md) examines exit
criteria 1, 2, 6, 7 and 17. DEL-09-01 owns it, with the fixture, the run sheet and the
references.

**Basis.** Model document 0.9.0, as the generator
[`generate_reference_system.py`](generate_reference_system.py) writes it beside this
document: the model [`reference_system.json`](reference_system.json), its authoring record
[`authoring.json`](authoring.json) and the named results
[`key_results.json`](key_results.json). The fixture is a first tranche of the system. This
document states the whole system; where the fixture does not yet hold a part of it, §10
says so, and that part keeps its place and identities here. The run sheet that enters the
fixture from a blank project is [`RUN_SHEET.md`](RUN_SHEET.md).

Every value here is invented for this fixture: geometry, sections, material, loads,
supports and spectra. Section sizes are deliberately non-standard. Nothing is taken from a
standard, a supplier catalogue, a commercial example or a project
([`docs/IP_AND_DATA_BOUNDARY.md`](../../docs/IP_AND_DATA_BOUNDARY.md)). The system is a
test object, not a design; no value is offered as suitable for any real service. SWBPIPE
computes mechanics; it does not determine code compliance (F-PIP-2). Meeting a criterion on
this system is evidence for the owner's release decision, not the decision (F-PIP-3).

## 1. Consumers

| Criterion | What it reads here | Where |
|---|---|---|
| 1. One model, every required analysis | The whole system (§2–§8) solved on EX in the desktop with no admitted family refused | §9, §10 |
| 2. Benchmarks | The independent references of the reference checks | §9.2 |
| 6. MBF round trip | The model saved as MBF and imported back, with its identity set | §11.1 |
| 7. Authoring time | The run sheet that enters the system from blank, and its solve | §11.2, the run sheet |
| 17. Embedded agent | The operation families the agent needs to build the system, and the key results it reports | §11.3 |

**Expected values.** A key result gets an expected value only from (a) a closed-form or
hand-calculation reference with an independent generator, (b) an exact identity between
published quantities, or (c) a verified solve, frozen in a reference-system package under
`validation/references/` (§9.2) with its basis recorded. No expected value is entered otherwise, and none is changed to
silence a failure. §9 names the results and their basis; it gives no values.

## 2. Conventions

- **Units.** SI. Lengths in m for coordinates and mm for section dimensions; N, N·m, kPa,
  °C, kg/m³. The project's units are m, N, N\*m, rad, Pa, Pa and degC.
- **Axes.** Global Z is vertical, positive up. This is the fixture's stated choice: the
  solver has no fixed vertical axis. Gravity is entered on each weight case as
  `global_z`, value −9.80665 m/s² (standard gravity, a definitional constant). The static
  seismic cases enter gravity as a positive magnitude with a signed factor per axis (§8.1).
  Wind and seismic directions are named global axes.
- **Identities.** Stable ids, so criterion 6 can compare them, for example
  `node:RS-010`, `pipe:RS-P010`, `component:RS-B1`, `support:RS-A`, `load:RS-SUS`,
  `combination:RS-EXP`, `region:RS-SUS-RG-1`, `material:RS-M1` and `section:RS-S270`.
  Node numbers step by 10, leaving room to insert.
- **Route.** `pressure_contract` `{version: "3.0.0", mode: "exact_pressure_v3",
  shear_model: "euler_bernoulli"}`.
- **Provenance.** Every authored record carries the provenance
  `invented reference-system fixture input (DEL-09-01); not standard, supplier, commercial or project data`.
  Every user value that needs a source (bend k and SIFs, tee SIFs, stiffness scales,
  component geometry, the joint's stiffness, rods and pressure area, the spring's hanger
  data) cites `invented user value, DEL-09-01`.
- **Desktop document.** The generated fixture satisfies the desktop's open profile
  (`schemas/model.schema.yaml` `$defs/DesktopDocument`), so the desktop's open checks admit it
  as it is. Its
  `data_boundary` states that its data are an invented test object of DEL-09-01 committed in the
  public repository, with no provenance review disposition recorded; that no standard, supplier
  catalogue, commercial example or project content is copied into it; that no private project,
  material, rule-pack or owner data is bundled; and that it is a test object, not a design, needing
  human review, with no code compliance or professional approval. Its `diagnostics` list is empty:
  it authors no diagnostic, and the solver's diagnostics remain solve output.

## 3. Geometry

The system runs from equipment nozzle A to equipment nozzle B, with a branch to equipment
nozzle C. It contains three realized bends, a tee, an eccentric reducer, a flanged valve
and a tied expansion joint. It has 27 nodes (corner points are not nodes; each realized bend
has two tangent nodes) and 26 members: 22 straight, three arcs and the span the expansion
joint replaces.

### 3.1 Nodes

Each node's label is its tag followed by its role, for example `RS-010 Anchor A (nozzle A)`.

| Node | X, Y, Z (m) | Role |
|---|---|---|
| RS-010 | 0, 0, 1.000 | Anchor A (nozzle A) |
| RS-020 | 0.400, 0, 1.000 | Flange F1 start |
| RS-030 | 0.550, 0, 1.000 | Valve V1 start |
| RS-040 | 1.150, 0, 1.000 | Flange F2 start |
| RS-050 | 1.300, 0, 1.000 | Flange F2 end |
| RS-060 | 3.500, 0, 1.000 | Resting support FR1V with friction FR1; guide G3 |
| RS-070 | 5.600, 0, 1.000 | Bend B1 near tangent |
| RS-075 | 6.000, 0, 1.400 | Bend B1 far tangent |
| RS-080 | 6.000, 0, 4.000 | Variable spring VS1 (riser) |
| RS-090 | 6.000, 0, 6.600 | Bend B2 near tangent |
| RS-095 | 6.000, 0.400, 7.000 | Bend B2 far tangent |
| RS-100 | 6.000, 3.000, 7.000 | Lift-off support LO1 |
| RS-110 | 6.000, 7.000, 7.000 | Snubber SN1 |
| RS-120 | 6.000, 11.000, 7.000 | Constant-effort support CE1; gap stop G1 |
| RS-130 | 6.000, 15.000, 7.000 | Tee T1 |
| RS-140 | 6.000, 18.000, 7.000 | Variable spring VS2 |
| RS-150 | 6.000, 20.000, 7.000 | Reducer R1, large end |
| RS-160 | 6.000, 20.400, 6.975 | Reducer R1, small end (eccentric, flat on bottom) |
| RS-170 | 6.000, 23.000, 6.975 | Guide G2 |
| RS-180 | 6.000, 25.000, 6.975 | Expansion joint EJ1, face i |
| RS-190 | 6.000, 25.600, 6.975 | Expansion joint EJ1, face j |
| RS-200 | 6.000, 28.000, 6.975 | Vertical support V200 |
| RS-210 | 6.000, 30.000, 6.975 | Anchor B (nozzle B) |
| RS-215 | 6.000, 15.000, 4.500 | Branch drop |
| RS-220 | 6.000, 15.000, 2.250 | Bend B3 near tangent |
| RS-225 | 6.250, 15.000, 2.000 | Bend B3 far tangent |
| RS-230 | 8.000, 15.000, 2.000 | Anchor C (nozzle C; seismic anchor movement) |

Corner points: B1 (6, 0, 1), B2 (6, 0, 7), B3 (6, 15, 2). Bend authoring realizes each
corner into its two tangent nodes and its arc (§11.2). The eccentric drop of 25 mm at
RS-160 is half the outside-diameter difference (270 − 220 mm)/2, so the bottom of pipe stays
at Z = 6.865 m.

### 3.2 Members

| Member | From → to | Section | Carries |
|---|---|---|---|
| RS-P010 | 010 → 020 | S270 | |
| RS-P020 | 020 → 030 | S270 | Flange F1 |
| RS-P030 | 030 → 040 | S270 | Valve V1 |
| RS-P040 | 040 → 050 | S270 | Flange F2 |
| RS-P050 | 050 → 060 | S270 | |
| RS-P060 | 060 → 070 | S270 | |
| RS-P065 | 070 → 075 | S270 | Bend B1 (arc) |
| RS-P070 | 075 → 080 | S270 | |
| RS-P080 | 080 → 090 | S270 | |
| RS-P085 | 090 → 095 | S270 | Bend B2 (arc) |
| RS-P090 | 095 → 100 | S270 | |
| RS-P100 | 100 → 110 | S270 | |
| RS-P110 | 110 → 120 | S270 | |
| RS-P120 | 120 → 130 | S270 | Tee T1 header (in) |
| RS-P130 | 130 → 140 | S270 | Tee T1 header (out) |
| RS-P140 | 140 → 150 | S270 | |
| RS-P150 | 150 → 160 | S270 | Reducer R1 |
| RS-P160 | 160 → 170 | S220 | |
| RS-P170 | 170 → 180 | S220 | EJ1 face pipe i |
| RS-P180 | 180 → 190 | S220 | Replaced by EJ1 (carries no load or result) |
| RS-P190 | 190 → 200 | S220 | EJ1 face pipe j |
| RS-P200 | 200 → 210 | S220 | |
| RS-P210 | 130 → 215 | S170 | Tee T1 branch |
| RS-P220 | 215 → 220 | S170 | |
| RS-P225 | 220 → 225 | S170 | Bend B3 (arc) |
| RS-P230 | 225 → 230 | S170 | |

Each member's label is its tag, followed by what it carries in parentheses when it carries
something.

Pipe `y_reference` (orientation): horizontal straights take global +Z and vertical straights
global +X. Each bend arc takes the direction of its incoming straight toward the corner, as
`insert_bend_at_corner` sets it: +X for B1, +Z for B2 and −Z for B3.

## 4. Material and sections

### 4.1 Material RS-M1 (invented, carbon-steel-like)

- `constitutive_basis` `homogeneous_isotropic_E_nu_v1`; elastic modulus 200 GPa;
  `poisson_ratio` 0.30; `thermal_expansion_coefficient` 12.0 × 10⁻⁶ 1/K, constant;
  density 7850 kg/m³ (on each member's section as `material_density`).
- `temperature_points` (elastic modulus, invented): `point:RS-M1-T020` 20 °C 200 GPa;
  `point:RS-M1-T100` 100 °C 195 GPa; `point:RS-M1-T200` 200 °C 189 GPa;
  `point:RS-M1-T300` 300 °C 182 GPa. Each point repeats ν and α.
- One expansion law, `law:RS-M1-SECANT`: `engineering_secant`, datum 20 °C, constant
  coefficient 12.0 × 10⁻⁶ 1/K.
- The operating case RS-OPE selects each member's modulus at the operating temperature through its
  element state's `material_selection` (`temperature_interpolation`, 210 °C,
  `piecewise_linear`, extrapolation `forbidden`). The other cases, RS-OPE-REF among them, select
  the 20 °C point (`exact_point`). The case-level `modulus_basis_ref` and `modulus_basis_temperature` are
  not used: on a load/reference-state document they are refused
  (`LOAD_STATE_CASE_MODULUS_BASIS_UNSUPPORTED`). The temperature table stays in the system
  even though the MBF writer refuses it (§11.1).

### 4.2 Sections (invented, non-standard)

| Section | OD × wall (mm) | Mill tolerance (mm) | Corrosion allowance (mm) | Insulation (mm @ kg/m³) | Contents (kg/m³) |
|---|---|---|---|---|---|
| RS-S270 | 270 × 9.0 | 1.0 | 1.5 | 60 @ 140 | 820 |
| RS-S220 | 220 × 8.0 | 0.9 | 1.5 | 60 @ 140 | 820 |
| RS-S170 | 170 × 7.0 | 0.8 | 1.5 | 50 @ 140 | 820 |

Each section record (`section:RS-S270`, named `RS-S270`, and so on) holds the outside
diameter and wall. Each member references its section and carries the full section data in
its own `section`: the outside diameter and wall again, mill tolerance, corrosion
allowance, material density 7850 kg/m³, insulation and contents. Every member declares its
corrosion allowance (EX requires it). Under EX, stiffness and pipe metal mass use the
nominal wall; contents mass and pressure end-cap areas use the reduced bore (nominal wall
less mill tolerance and corrosion allowance). The hydrotest's test contents are
1000 kg/m³ (§8.3).

## 5. Components

All modifier and stiffness values are user inputs, invented here; SWBPIPE supplies no
default k, SIF or stiffness.

| Component | Kind | Maps / node | Data |
|---|---|---|---|
| RS-B1 | `bend`, realized (`curved_bend_macro_element`), at RS-070 | arc RS-P065 | R 0.400 m, 90°; k 4.2; SIF in-plane 2.1, out-of-plane 1.8 |
| RS-B2 | `bend`, realized, at RS-090 | arc RS-P085 | R 0.400 m, 90°; k 4.2; SIF 2.1 / 1.8 |
| RS-B3 | `bend`, realized, at RS-220 | arc RS-P225 | R 0.250 m, 90°; k 3.6; SIF 2.3 / 1.9 |
| RS-T1 | `tee` at RS-130 | header `RS-P120`, branch `RS-P210` | `branch_header_sif_user_value` 2.4; `branch_branch_sif_user_value` 2.0; connection angle 90°; run size 170 mm (the branch outlet) and header size 270 mm; connection type `invented unreinforced tee`; reinforcement reference `invented: no reinforcement`. The sizes, type and reference are descriptive geometry that tee creation requires; EX joins the tee rigidly and reads none of them. No flexibility factor: branch flexibility is assembled on neither route. No `mechanics_interface`, which the solver reads as `mechanics_geometry_only` |
| RS-R1 | `reducer`, eccentric | RS-P150, node RS-160 | end sizes 270 / 220 mm; `eccentric_offset` (0, 0, +25) mm (from the centreline at RS-160 to the centreline at RS-150, the body's other end); weight 300 N, CoG at the body midpoint; stiffness scale 2.0 |
| RS-F1 | `flange` | RS-P020, node RS-030 | weight 350 N; CoG at the body midpoint; stiffness scale 10.0 |
| RS-V1 | `valve` | RS-P030, node RS-040 | weight 2600 N; CoG offset (0, 0, +0.30) m from the body midpoint (actuator above); stiffness scale 10.0 |
| RS-F2 | `flange` | RS-P040, node RS-050 | weight 350 N; CoG at the body midpoint; stiffness scale 10.0 |
| RS-EJ1 | `expansion_joint`, objective connector 1.0.0 | replaces RS-P180, faces RS-180 / RS-190 | §5.1 |

The bend and tee labels are `Bend B1`, `Bend B2`, `Bend B3` and `Tee T1`; the valve, flanges
and reducer are `Valve V1`, `Flange F1`, `Flange F2` and `Reducer R1`. The bends' k and SIFs, and the tee's
SIFs, are the person's entries with their source (§11.3).

The member under the eccentric reducer RS-R1, RS-P150, carries section S270, the larger
end's. The reducer's weight and its centre of gravity are those its row gives.

The valve, flanges and reducer are rigid-family components (`mechanics_geometry_only`).
Each body is its mapped member: body length the member's length (√257/40 m for RS-R1's
inclined RS-P150), end sizes 270 mm at both ends for the valve and flanges and RS-R1's
270 mm at RS-150 and 220 mm at RS-160, end references `node:<start> (body end on <member>)`
and `node:<end> (body end on <member>)`. The stiffness scales are user values with a
non-blank source reference, and each component's stiffness behaviour reference reads
`rigid body, user stiffness scale <scale> (DEC-045); invented user value, DEL-09-01`, with
its row's scale: 10.0 for the valve and flanges, 2.0 for RS-R1. The centre of gravity is
entered from the component's node, in global axes; "body midpoint" therefore becomes
(−0.075, 0, 0) m for RS-F1 and RS-F2, (−0.3, 0, 0.3) m for RS-V1 and (0, −0.2, 0.0125) m
for RS-R1. RS-R1's `eccentric_offset` is entered in mm, in global axes, as its row gives it.

### 5.1 Expansion joint RS-EJ1

- Label `Expansion joint EJ1 (tied)`, at node RS-190. Topology `replaces_span` RS-P180
  (0.600 m). Connector axes, a right-handed triad: x along global +Y (the pipe axis), y
  along global −X, z along global +Z. Both end node axes global; attachment offsets zero
  (required for a pressurized joint).
- Work matrix (diagonal, invented): axial 150 kN/m; lateral 400 kN/m in each lateral
  direction; torsion 500 kN·m/rad; bending 1.5 kN·m/rad about each lateral axis.
- `reference_state` `stress_free`; `q_ref` zero; installed reference temperature 20 °C
  with `temperature_applicability` `fixed_installed_parameters_v1`: the connector has no
  temperature law, so the operating temperature does not change its parameters.
- The replaced span RS-P180 carries no load, member result or self-weight. It is excluded
  from weight generation and from every primitive load, and its element state in each case
  has zero eigenstrain (`thermal_state` `unchanged_reference`). A load on the replaced span
  is refused (`JOINT_REPLACED_SPAN_LOAD_UNOWNED`).
- `pressure_model` `constant_effective_area_reference_v1`, effective area 0.0490 m², basis
  `internal_differential_zero_external_v1`.
- `hardware` `explicit_axial_rods_v1`: two bilateral linear rods, `rod:RS-EJ1-RYP` at
  connector y = +0.200 m and `rod:RS-EJ1-RYN` at y = −0.200 m (z = 0, at both ends), each
  1.2 × 10⁸ N/m, reference extension zero.
- Calibration `constant_structural_elasticity_v1`, installed geometry `authored model
  geometry`. The connector's provenance: measurement restraints `invented; no measurement`,
  basis transform reference `none`, validity statement `invented test object; no
  applicability claim`. The stiffness's own provenance: measurement restraints `invented
  diagonal work matrix; no measurement`, basis transform reference `none (authored directly
  in the connector basis)`.
- Regions: EJ1 is a coaxial connector inside region RG-4 (§7), with straight face pipes
  RS-P170 and RS-P190 in that region; neither face is a region terminal; no arc or other
  connector sits at a face.

## 6. Supports

All supports are axis-aligned and carry no authored direction. A nonlinear support and a variable
spring hold no linear restraint: each acts on the one degree of freedom its data name.

| Support | Node | Family | Data | Why here |
|---|---|---|---|---|
| RS-A | RS-010 | `anchor` | all six DOF | Nozzle A |
| RS-B | RS-210 | `anchor` | all six DOF | Nozzle B |
| RS-C | RS-230 | `anchor` | all six DOF | Nozzle C; seismic anchor movement point |
| RS-FR1V | RS-060 | `nonlinear` | no restraint; `one_way`, UZ, initial state active, active on positive reaction (a resting support); in the fixture an interim linear `vertical_support` UZ (§10) | The first rest after nozzle A. It carries the valve run, stays loaded when hot, and is the normal-force source for RS-FR1 |
| RS-FR1 | RS-060 | `nonlinear` | no restraint; `friction`, UX (axial), μ 0.30 (invented), `initial_state` `sticking`, normal reaction from RS-FR1V UZ | Friction at a rest that stays loaded when hot resists the first run's thermal growth, and that resistance shows at nozzle A |
| RS-G3 | RS-060 | `guide` | UY | Takes the header's lateral thrust off nozzle A: the header grows about 67 mm toward the riser, and the riser carries that movement into the first run as sideways bending |
| RS-VS1 | RS-080 | `variable_spring_hanger` | no restraint; hanger stiffness UZ 40 kN/m; installed and cold load 7.2 kN, hot load 7.1 kN, travel range 50 mm (all invented); `mechanics_consumption` `linear_spring_primitive_user_stiffness` | The riser grows upward, which rules out a rigid support; the spring carries the riser |
| RS-LO1 | RS-100 | `nonlinear` | no restraint; `lift_off`, UZ, initial state active, contact on positive reaction | A rack rest 3 m from the riser top. The riser's growth can lift the pipe off it when hot; whether it lifts is a solve result, not claimed |
| RS-SN1 | RS-110 | `snubber` | UX, rigid | Dynamic-only lateral restraint on the rack, where no lateral restraint exists |
| RS-CE1 | RS-120 | `constant_effort_support` | UZ; `constant_load` 9.3 kN (invented input); travel range 50 mm (invented) | Mid-rack between the riser and the tee, where both the riser's and the branch's growth lift the header. A rigid rest here would shed load as the header rises; a constant force carries the header through its travel |
| RS-G1 | RS-120 | `nonlinear` | no restraint; `gap`, UX, initial state inactive, closes on positive displacement, gap 5 mm | A one-sided lateral stop, 5 mm clear on the +X side. It limits sway under wind and X seismic and leaves the header free to move axially. It acts on one side only, because two gap records on one degree of freedom are not usable today |
| RS-VS2 | RS-140 | `variable_spring_hanger` | no restraint; hanger stiffness UZ 40 kN/m; installed and cold load 7.4 kN, hot load 7.0 kN, travel range 50 mm (all invented); `mechanics_consumption` `linear_spring_primitive_user_stiffness` | The branch is a rigid strut from nozzle C to the header, and its growth lifts the tee. A rigid rest here would either lift off and hand its load to nozzle C or hold the header down; the spring carries the header as it rises |
| RS-G2 | RS-170 | `guide` | UX, UZ | Guides the reduced run ahead of EJ1 |
| RS-V200 | RS-200 | `vertical_support` | UZ | Carries the run beyond EJ1. The tied joint beside nozzle B isolates the nozzle from lateral movement and carries its own pressure thrust |

The system has no axial line stop. The first run, the header and the branch's horizontal leg
each end at a nozzle anchor, and the header's tied expansion joint is axially stiff, so an
axial stop on any of them would hold a straight run at both ends and lock its thermal growth.
On the two vertical legs an axial restraint is a vertical support, and the riser carries a
spring there because it must grow.

The support labels are: `Anchor A (nozzle A)`, `Anchor B (nozzle B)`, `Anchor C (nozzle C)`,
`RS-FR1V interim linear vertical support (one_way target pending)`, `Guide G3`,
`Variable spring VS1 (user stiffness)`, `Lift-off support LO1`, `Constant-effort support CE1`,
`Variable spring VS2 (user stiffness)`, `Guide G2` and `Vertical support V200`.

The constant-effort force acts along the positive UZ axis, its single translational
restraint, in every case that does not hold it (§8.3). Support creation requires a
constant-effort support's hanger to carry a hanger type, a source reference and a positive
travel range or movement limit, so RS-CE1 carries an invented travel range of 50 mm: review
metadata, which the solve compares with the computed movement and does not otherwise consume.
Each hanger's `hanger_type` is its support's family, and, as §2 states, its `source_reference`
cites `invented user value, DEL-09-01`.
A `variable_spring_hanger` must carry entered installed, cold and hot loads and a travel range
or movement limit (`SPRING_HANGER_LOAD_MISSING`, `SPRING_HANGER_TRAVEL_MISSING`). The
solve applies each spring's entered cold load as a constant force on the pipe along +Z, its
stiffness axis, in every case that does not hold it (RS-HYD holds both), and publishes it as
its own applied-load row; the spring's support force is that cold load less its rate times its
upward displacement (DEL-04-03 and DEL-04-11 REQ-014). The installed and hot loads are review
data. The springs' `mechanics_consumption` text is published as authored; the solve does not
read it.

The entered loads and rates of RS-VS1, RS-VS2 and RS-CE1 are entered inputs. The loads are
taken from a sizing run of the product on this arrangement (§8.8) and rounded to 0.1 kN; each
spring's rate is the stiffness of the record the sizing selects (RSV-05B, 40 kN/m). Each
selects a record of the committed invented catalogue: RSV-05B for each spring and RSC-06 for
RS-CE1. Hanger sizing reports its own sized loads and travel as results and never
overwrites these entries.

Every static solve currently refuses a model with a snubber
(`SNUBBER_DYNAMIC_ONLY_UNSUPPORTED`). In the intended system, RS-SN1 is omitted from static
solves and enters the shared modal and response-spectrum dynamic basis (§§8.4–8.5); its
fixture entry remains pending (§10).

## 7. Pressure regions

Every terminal is `transfers_to_wall`. A shared terminal that is
`separately_supported_or_compensated` is refused
(`EXACT_PRESSURE_SHARED_TERMINAL_JUNCTION_UNSUPPORTED`), and treating each nozzle as a
capped closure keeps one rule throughout. Regions are case-scoped: each pressurized case
(§8) carries the same five regions with its own pressure, with ids `region:<case>-<region>`
(for example `region:RS-SUS-RG-1`) and basis `internal_differential_zero_external_v1`.

| Region | Members | Terminals, in order |
|---|---|---|
| RG-1 | RS-P010 … RS-P120 (14 members: valve and flange members and arcs RS-P065, RS-P085 included) | RS-010, RS-130 |
| RG-2 | RS-P210, RS-P220, RS-P225, RS-P230 | RS-130, RS-230 |
| RG-3 | RS-P130, RS-P140 | RS-130, RS-150 |
| RG-R | RS-P150 (the reducer body) | RS-150, RS-160 |
| RG-4 | RS-P160, RS-P170, RS-P190, RS-P200; connector `component:RS-EJ1` | RS-160, RS-210 |

Regions split at the tee node with every terminal there `transfers_to_wall`, and the reducer
body is its own region joined to its neighbours at its end nodes.

## 8. Load cases, combinations and analyses

Operating pressure 1600 kPa; test pressure 2600 kPa; installation temperature 20 °C;
operating temperature 210 °C on every member except the replaced span RS-P180 (§5.1). All
are invented. No operating condition is authored: each case states its temperature in its
element states and its pressure in its regions. The exact route refuses a case that uses an
operating condition (`LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED`, LIM-046 in
[`docs/RELEASE_LIMITATIONS_v1.0.md`](../../docs/RELEASE_LIMITATIONS_v1.0.md)). The system has
one condition set, `condition_set:RS-CS1`, the test condition set, which every member names
(`pipe_segments[].condition_set_ref`). It holds one condition, key `RS-HYD-TEST`: pressure
2600 kPa and `contents_density` 1000 kg/m³. Only RS-HYD uses it, and only for its contents
(`condition_use.contents_density`, §8.3); RS-HYD's regions carry the test pressure. The
operating contents are the sections' `contents_density` (§4.2), and no case carries
condition `added_weight`. Component weights are rigid-component `weight` at a centre of
gravity, not added weight.

Pressure elongation is included in every pressurised case: `model_settings.pressure_elongation`
names `load:RS-SUS`, `load:RS-OPE`, `load:RS-SAM`, `load:RS-OPE-REF` and `load:RS-HYD` as its
operating load cases, and the fixture is generated with `--pressure-elongation all`.

With nonlinear supports in the model, every static case is a nonlinear solve with its own
support status. Occasional effects are therefore cases that include the sustained loads,
and each occasional term is a difference from RS-SUS. With a constant-effort support, SRSS
and absolute-sum operands must count the constant-effort force zero times, so they are
differences, not the plain occasional cases.

All cases share one reference configuration, `reference:RS-INSTALLED` (`Installed
reference (20 degC)`, authored model geometry), whose 26 members each take the
`temperature_reference` basis at 20 °C with fit `none`. Each case's analysis state
(`openpipestress.load_reference_state/1.0.0`, history `independent_equilibrium`) holds one
element state per member, one support state per support (`active_model_device`) and its
self-weight primitives as load sources at factor 1.

### 8.1 Load cases

| Case | Content | Analysis (criterion 1) |
|---|---|---|
| RS-SUS | W + P (operating pressure) | Sustained |
| RS-OPE | W + P + T (operating temperature, modulus at 210 °C) | Operating |
| RS-OPE-REF | W + P + T (operating temperature, modulus at 20 °C, each member stating that basis) | Operating thermal state on the installation-temperature modulus, the minuend of the expansion comparison (§8.2) |
| RS-HYD | W with test contents + test pressure (2600 kPa); `test_condition` `{kind: hydrostatic, held_supports: springs_and_constant_effort}` | Hydrotest |
| RS-WIN | W + P + wind: 0.9 kPa, shape factor 0.7, `global_x`, exposed members RS-P070 … RS-P200 except the replaced span RS-P180 | Wind |
| RS-EQX | W + P + seismic, `g_factor_x` 0.30 | Static seismic, X |
| RS-EQY | W + P + seismic, `g_factor_y` 0.30 | Static seismic, Y |
| RS-EQZ | W + P + seismic, `g_factor_z` 0.20 | Static seismic, Z |
| RS-SAM | W + P + anchor RS-C moved UX +15 mm, UY −10 mm | Seismic anchor movement |

The case labels in the fixture are `RS-SUS sustained: W + P (operating pressure)`,
`RS-OPE operating: W + P + T (210 degC, modulus at 210 degC)`,
`RS-SAM seismic anchor movement: W + P + anchor RS-C moved UX +15 mm, UY -10 mm`,
`RS-OPE-REF operating thermal state on the 20 degC modulus: W + P + T (210 degC, modulus at 20 degC)` and
`RS-HYD hydrotest: W with test contents + test pressure 2600 kPa`.

RS-OPE examines the operating loads on the stiffness the material has at the operating
temperature. A difference of two solved states compares them on one material basis only when
both states select the same modulus on every member. The expansion comparison RS-EXP (§8.2)
therefore takes RS-OPE-REF, which carries RS-OPE's thermal state on the installation-temperature
modulus, and RS-SUS, which uses that modulus too. A common material modulus does not make the
two systems' stiffness the same: a support whose state depends on its load can still respond
differently in the two states. RS-OPE-REF's members with an operating temperature select
`point:RS-M1-T020` (`exact_point`), take the free-length state of `law:RS-M1-SECANT` at 210 °C,
and each records the basis of that choice in its element state's `analysis_basis_override`: the
reason `Modulus at 20 degC so that RS-EXP compares two states on one material basis (spec §8.1)`
with the record provenance (§2). RS-P180 takes the 20 °C point, no operating temperature and zero
eigenstrain (§5.1). RS-OPE is unchanged and is the operating case of record; it is in no
combination. Agent 0 decided this on 18 November 2026.

W is generated self-weight of every member except RS-P180 (gravity as §2), with component
weights at their centres of gravity in place of their members' distributed weight: 21 line
loads on the straight and arc members other than RS-P020, RS-P030, RS-P040 and RS-P150, and a
force and a moment for each of RS-F1, RS-V1, RS-F2 and RS-R1, 29 primitives per case. The fixture's W is
the product's self-weight generator's output for each case (`core/product_physics/src/self_weight.rs`, through
`core/loads/self_weight_wasm`), captured in
[`self_weight_capture.json`](self_weight_capture.json); the fixture generator copies it and
computes no weight. Each case's provenance, and its request's, is the record provenance
(§2) followed by `; W of <case>: self-weight of every member except RS-P180, component
weights at their centres of gravity (spec §8.1)`.

Each static seismic case, RS-EQX, RS-EQY and RS-EQZ, enters a gravity acceleration of
9.80665 m/s² as a positive magnitude and one factor on its own axis: `g_factor_x` 0.30,
`g_factor_y` 0.30 and `g_factor_z` 0.20 respectively, each positive. The factor's sign is the
direction's sign.

Each self-weight primitive's id is derived from its case and its target:
`load:self-weight:<n>:<case id>:<m>:<pipe id>` for a member's line load, and
`load:self-weight:<n>:<case id>:component:<m>:<component id>:force:z` or
`…:moment:<axis>` for a component's weight, where `<n>` and `<m>` are the character counts
of the id that follows each. For example `load:self-weight:11:load:RS-SUS:12:pipe:RS-P010`.

Wind is uniform pressure over the marked members (wind on a replaced span is refused). On
EX, the anchor movement is `analysis_state.support_states[].boundary_motion` with meaning
`absolute_reference_displacement`; the support-targeted primitive is refused on EX.

### 8.2 Combinations

| Combination | Basis | Operands | Analysis |
|---|---|---|---|
| RS-EXP | `result_state_subtraction` with a required `difference_basis`, pending in the fixture (§10); on the exact route the declared basis follows after v1.0 (LIM-038) | RS-OPE-REF − RS-SUS | Expansion with its basis |
| RS-dWIN | `result_state_subtraction` | RS-WIN − RS-SUS | Wind term |
| RS-dEQX, RS-dEQY, RS-dEQZ | `result_state_subtraction` | RS-EQX, RS-EQY, RS-EQZ, each − RS-SUS | Seismic terms |
| RS-dSAM | `result_state_subtraction` | RS-SAM − RS-SUS | Anchor movement term |
| RS-EQ-SRSS | `srss` | RS-dEQX, RS-dEQY, RS-dEQZ | Directional SRSS |
| RS-EQ-ABS | `absolute_sum` | RS-dEQX, RS-dEQY, RS-dEQZ | Directional absolute sum |
| RS-OCC-SRSS | `mechanics` with combination operands | RS-SUS + RS-EQ-SRSS | Sustained plus seismic |
| RS-OCC-ABS | `mechanics` with combination operands | RS-SUS + RS-EQ-ABS | Sustained plus seismic |

The labels of the two in the fixture are
`RS-EXP expansion: RS-OPE-REF - RS-SUS, the difference of two solved states on the 20 degC modulus`
and `RS-dSAM anchor movement term: RS-SAM - RS-SUS`. RS-EXP is the difference of two
equilibria, each solved on its own, on one material basis (§8.1). It is not the solution of the
system under the difference of their loads: with supports whose response depends on the state,
the two need not agree, and nothing here assumes that they do. Sustained taking the operating support
status (`subtrahend_support_state`) is an option the system does not use.

### 8.3 Hydrotest

RS-HYD has RS-SUS's case shape: every member at the 20 °C point with no temperature, every
support `active_model_device`, and the five regions of §7 (`region:RS-HYD-RG-1` and the
others, as §7 names them) at the test pressure 2600 kPa. Its `test_condition` is `{kind: hydrostatic, held_supports:
springs_and_constant_effort}`, which holds RS-VS1, RS-VS2 and RS-CE1: each is replaced on
the degree of freedom it acts on by a rigid restraint at zero displacement from the authored
geometry, with neither its stiffness nor its force acting. Its `condition_use`
is `{contents_density: "RS-HYD-TEST"}`: the solve takes the test contents, 1000 kg/m³, into
the case's own generated W in place of the sections' contents, once. RS-HYD's W is generated
for it like every case's (§8.1).

### 8.4 Modal

Modal analysis is a request beside the model, not a model member. It uses the complete
intended reference system on EX (`exact_pressure_v3`, version `3.0.0`) with
`euler_bernoulli`, names `load:RS-OPE` as its required state case, and supplies no
request-level modulus override. Stiffness, member moduli, support states and contents
mass come from RS-OPE's resolved state; nonlinear supports are linearized at its
same-run confirmed state, and `boundary_motion` degrees of freedom stay restrained.
The request explicitly supplies `weight_to_mass_acceleration` as 9.80665 m/s² for
the component bodies. This is separate from the spectrum's authored g value.

The standalone modal request includes the dynamic-only restraint RS-SN1. Section 8.5
uses this same modal request, so KR-08 and KR-09 describe one dynamic basis. RS-SN1
is omitted from the static RS-OPE state solve and included in the modal stiffness.

The requested coverage is every mode through 60 Hz inclusive, at least the first ten
modes, and complete boundary clusters. The final request uses a count only, n*, with
no frequency cut-off. Preparatory complete counts determine n* large enough to satisfy
both coverage requirements and the rigid-frequency premise of §8.5. Their derivation
is recorded with the request. The preparatory counts and final n* are bound to the
same model, confirmed state, snubber choice, mass basis and numerical parameters.
The final basis comes from one bound solve, which itself establishes the requested
coverage and complete clusters; vectors from preparatory runs are not stitched into it.
Any extension above 60 Hz is disclosed. A model with fewer than ten finite modes or
an unresolved endpoint returns to Agent 0 for disposition; the count or coverage is
not reduced to evade a refusal.

### 8.5 Response spectrum

One invented spectrum, `spectrum:RS-SP1` in `spectra[]`: abscissa frequency (Hz), ordinate
`g_multiple` with `g_value` 9.80665 m/s², damping ratio 0.05, log–log interpolation.
Points: (0.5, 0.12), (2.0, 0.75), (9.0, 0.75), (40.0, 0.30), (100.0, 0.30).

The spectrum request, beside the model, applies RS-SP1 to uniform support motion in
X, Y and Z with scale factors 1.0, 1.0 and 0.67. It uses the modal request of §8.4,
including RS-SN1. Its authored choices are CQC modal combination, SRSS directional
combination, missing-mass correction on, rigid frequency 40 Hz, and SRSS combination
of the periodic and rigid responses before directional combination.

Agent 0 fixed these choices on 15 November 2026, before any response-spectrum
comparison of this system. They are not defaults and will not be adjusted to improve
agreement with a comparator. RS-SP1's 5 percent damping supports CQC and its treatment
of correlation between close modes. The constant tail from 40 to 100 Hz supplies the
basis for choosing 40 Hz. Directional SRSS is the conventional orthogonal rule and is
also used by the benchmark dynamics runs. These choices do not prove that the modes
classified as rigid respond in phase. Grouping, ten percent, absolute sum and 100-40-40
are verified on the smaller independent references rather than through this system.

The final modal set must satisfy DEL-04-10's rigid premise: the highest completed
cluster's lowest frequency reaches the rigid frequency, or the whole finite spectrum
is present. Every periodic mode's own frequency, including all members of a cluster
that straddles the rigid frequency, and the rigid frequency itself must be within
RS-SP1's [0.5, 100] Hz table. In particular, the lowest periodic mode is checked against
0.5 Hz. A low mode outside the table cannot be cured by extracting more modes: it is
refused and returns to Agent 0 as an authored-spectrum question. Nothing is
extrapolated or silently omitted.

The end tangents of this system's three arcs are aligned with the global axes, so the
tangent frame at each arc end is a signed permutation of the global axes. On this
geometry, combining signed contributions in each arc end's frame gives the same magnitudes
as combining in global axes and then permuting the magnitudes. V-ARC-OBL in
`validation/references/f2_spectrum/recovery_w2` supplies the reference that distinguishes
these operations.

### 8.6 Equilibrium checks need no extra case

Each check in §9.2 reads cases that already exist, so the model carries no auxiliary
weight-only or pressure-only case.

### 8.7 Every case on one document

The exact route solves temperature, boundary motion, wind and seismic on one
load/reference-state document, so every case of §8.1 belongs to the one model document.

### 8.8 Hanger sizing

Hanger sizing is a request beside the model; the procedure, its load cases and its record
selection rule belong to DEL-04-11. The request:

- candidates RS-VS1 `variable`, RS-VS2 `variable` and RS-CE1 `constant`;
- weight case RS-SUS, with `weight_support_state` `own_solve`; design operating case RS-OPE;
  no check cases;
- method `load_design` `hot`, `selection_rule` `least_variation`, `variation_limit` 0.25
  with `variation_reference` `design_load`, and `travel_allowance_m` 0.003;
- library [`invented_hanger_catalogue.json`](invented_hanger_catalogue.json), the committed
  invented catalogue (invented records only).

It produces a hanger table. Sizing never overwrites the entered inputs of RS-VS1, RS-VS2 and
RS-CE1 (§6).

## 9. Key results

### 9.1 Named results

| Id | Result | Cases | Basis |
|---|---|---|---|
| KR-01 | Reactions at anchors A, B and C (three forces, three moments) | every case and combination | verified solve |
| KR-02 | Largest translation and its node | RS-SUS, RS-OPE, RS-EXP, RS-HYD, RS-OCC-SRSS, RS-OCC-ABS | verified solve |
| KR-03 | Spring RS-VS1 and RS-VS2 and constant-effort RS-CE1 loads | RS-SUS, RS-OPE | verified solve |
| KR-04 | Nonlinear support status: RS-LO1 in contact or lifted, RS-G1 open or closed, RS-FR1 sticking or sliding, with RS-FR1's force | RS-OPE, RS-SUS | verified solve; status must match exactly |
| KR-05 | Tee intensified stress rows at the header (RS-P120) and branch (RS-P210) ends at RS-130, on both section bases | RS-SUS, RS-OPE, RS-EXP | presence: identity; values: verified solve |
| KR-06 | RS-EJ1 tie-rod forces, joint pressure force pAe and effective axial force | RS-SUS, RS-OPE, RS-HYD | pAe: identity with the entered inputs (§5.1, §8, §8.3); tie-rod forces and effective axial force: verified solve |
| KR-07 | Hydrotest marked as a test case, with RS-VS1, RS-VS2 and RS-CE1 held | RS-HYD | identity (the published test-condition record) |
| KR-08 | Frequencies up to 60 Hz, mass participation per direction | modal | verified solve |
| KR-09 | Spectrum reactions at A, B, C and displacements, per direction and combined | spectrum | verified solve |
| KR-10 | Hanger table: per hanger, the sized load, travel and selected invented record | hanger sizing | verified solve |

### 9.2 References that need no invented values

| Id | Check | Basis |
|---|---|---|
| EQ-1 | The sum of vertical reactions over all supports, the springs and the constant-effort support included, equals the total weight, in RS-SUS, RS-OPE, RS-OPE-REF and RS-SAM, and in RS-HYD with the test contents | closed form: the total weight recomputed independently from the inputs (§4, §5) on EX's stated mass bases |
| EQ-2 | In RS-SUS, RS-OPE, RS-OPE-REF, RS-SAM and RS-HYD, the horizontal reaction resultant is zero, and the reaction moment resultant about the origin equals minus the moment of the weight. Every closure transfers to the wall, so each region, the tee junction and the pressurized joint are self-equilibrated under pressure, and temperature adds no load | closed form from the inputs |
| EQ-3 | On every published signed component row (support force and moment components, translation and rotation components, element end-force components), RS-EXP equals RS-OPE-REF − RS-SUS. Magnitude rows (resultant displacement, reaction magnitude) are checked by recomputing them from the combined components, not by subtracting magnitudes. Rows the combination withholds, such as tie-rod forces, are excluded. The identity establishes the combination's algebra and nothing about either solve | exact identity |
| EQ-4 | On the same signed component rows, RS-EQ-SRSS equals √(Σ dEQ²) and RS-EQ-ABS equals Σ \|dEQ\| over the operand rows, so SRSS ≤ ABS on each. Magnitude rows follow the combination's own recomputation rule, as for EQ-3; withheld rows are excluded | exact identity |
| EQ-5 | The RS-dSAM reactions are self-equilibrated (resultant force and moment zero) | exact identity: no load differs between RS-SAM and RS-SUS |
| EQ-6 | The reaction resultant of RS-dWIN, force and moment about the origin, equals minus the resultant of the generated wind load. That of each of RS-dEQX, RS-dEQY and RS-dEQZ equals minus the resultant of the corresponding generated seismic load from RS-EQX, RS-EQY or RS-EQZ: on each member that carries a line load of self-weight (§8.1), the factor times the seismic case's entered gravity times the member's mass per length on the generator's stated mass basis; and, in place of that load on the body of each of RS-F1, RS-V1, RS-F2 and RS-R1, the factor times the component's entered weight at its centre of gravity. Take generated force moments at their points of action about the global origin. For the reaction moment, sum the moments of the reaction forces about that origin and the support couples | closed form from the inputs |
| EQ-7 | For each response quantity, recompute the periodic magnitude in each direction, the rigid magnitude when applied, their combination and the magnitude over directions from the published signed contributions under the recorded rules. Sum each periodic cluster's contributions with their signs first. Each published magnitude must be within 1e-9 relative of the exact value on the represented operands: the published signed contributions and, where the rule uses them, each periodic cluster's published standing frequency and the published damping ratio. A published zero requires an exact value of zero | identity checked by recomputation from the published result (DEL-04-10 REQ-006). The 1e-9 relative comparison over directions is specified for this system. The magnitude accuracy and exact-zero rule govern publication |

Each closed-form reference is computed by an independent generator, not by the solver under
test. EQ-1 and EQ-2 for the cases the fixture holds, and RS-CE1's action, are frozen in
[`validation/references/reference_system_arrangement/`](../../validation/references/reference_system_arrangement/),
recomputed from §3–§6 and §8.3 without the captured self-weight. RS-SUS, RS-OPE, RS-SAM and
RS-OPE-REF carry one weight, with RS-R1's 300 N at its centre of gravity in place of RS-P150's
distributed weight; temperature adds no load; and RS-CE1's 9.3 kN at RS-120 is counted once,
as one support's action. RS-HYD's weight takes the test contents in place of the sections'
contents. RS-CE1 is held there, so it carries no constant force and its reaction is one
support's among all. The package binds RS-HYD's weight and moment to the full-system hydrotest
values of
[`validation/references/reference_system_pending_cases/`](../../validation/references/reference_system_pending_cases/),
and the other cases' to
[`validation/references/reference_system_r1_ce/`](../../validation/references/reference_system_r1_ce/),
whose weight does not move. The packages `reference_system`, `reference_system_pending_cases`,
`reference_system_r1_ce` and `reference_system_ope_ref` stay frozen as the references of
earlier fixtures. `reference_system_r1_ce` records RS-CE1 at RS-100 with 9.0 kN, and the
earlier packages' records of RS-EXP as RS-OPE − RS-SUS are history.
[`validation/references/reference_system_ope_ref/`](../../validation/references/reference_system_ope_ref/)
still states EQ-3 on RS-EXP's operands RS-OPE-REF and RS-SUS and derives from §4.1 the
modulus, shear modulus and thermal strain each member of RS-OPE and RS-OPE-REF consumes. EQ-5
is an identity recorded in the README of
[`validation/references/reference_system/`](../../validation/references/reference_system/).
[`tests/test_reference_system_fixture.py`](../../tests/test_reference_system_fixture.py)
checks all four in both solver modes, each member state RS-OPE and RS-OPE-REF publish, and
that RS-CE1's applied load and its published support action are its entered 9.3 kN in RS-SUS,
RS-OPE, RS-SAM and RS-OPE-REF, against `reference_system_arrangement`. The same test checks
KR-07, an identity: RS-HYD's published test-condition record names the hydrostatic test and
holds RS-VS1, RS-VS2 and RS-CE1. It also checks KR-05's presence, an identity: the tee's rows
at the RS-130 ends of RS-P120 and RS-P210 on both section bases in RS-SUS and RS-OPE (RS-EXP
withholds intensified rows); KR-05's values wait for a verified solve.

## 10. Pending-family ledger

The fixture contains every row marked "in tranche 1", and its cases RS-SUS, RS-OPE, RS-SAM,
RS-OPE-REF and RS-HYD solve on EX with no blocking diagnostic
([`tests/test_reference_system_fixture.py`](../../tests/test_reference_system_fixture.py)).
A pending row keeps its place and identities in this document; when it is authored, the
generator adds its entities without moving a node. The generator holds the same rows, by
family, with one pending flag each, and writes them to `authoring.json` (`pending`); the
first column is the key the two share, and
[`tests/test_reference_system_records.py`](../../tests/test_reference_system_records.py)
checks that the families, the flags and the identities agree. "What the fixture shows" is
what a solve of the fixture shows today; a family the fixture does not contain is absent
from it. Whether the exact route admits a pending family is a matter for the deliverable
that owns it under exit criterion 1.

**The fixture is interim.** It holds the arrangement of §6 without RS-FR1 and RS-G1, with
RS-FR1V linear, and without wind, seismic and the hanger sizing request. Until the preload
law applies each spring's cold load, RS-VS1 and RS-VS2 act as linear springs from zero load
and carry almost nothing in the cases that do not hold them. RS-SUS and RS-OPE therefore load
nozzle C and the valve-run rest RS-FR1V far more than the system as specified does. The
fixture's results are evidence about the product's solve of the fixture; they are not the
system's design values. The last regeneration adopts the remaining rows together: wind,
seismic and their combinations, RS-FR1 and RS-G1 with RS-FR1V one-way, the springs' cold load
and the sizing request.

| Family or analysis | State | Identities | What the fixture shows |
|---|---|---|---|
| Straight members, sections, temperature-dependent material | in tranche 1 | — | solved |
| Realized bends with user k and SIFs | in tranche 1 | — | solved |
| Valve and flanges, weight at CoG, stiffness scale | in tranche 1 | — | solved |
| Expansion joint with tie rods, pressurized | in tranche 1 | — | solved |
| Pressure (five regions, shared terminals `transfers_to_wall`) | in tranche 1 | — | solved |
| Anchors, guides, vertical supports | in tranche 1 | — | solved |
| Variable springs RS-VS1 and RS-VS2 as user-stiffness springs | in tranche 1 | `support:RS-VS1`, `support:RS-VS2` | solved as linear springs from zero load |
| The variable springs' cold load (preload) | pending: the preload law of DEL-04-11 REQ-014 (draft pull request 464) | — | absent: each entered load warns `SPRING_HANGER_LOAD_NOT_APPLIED_AS_PRELOAD` |
| Tee RS-T1 with user SIFs | in tranche 1 | `component:RS-T1` | solved, with KR-05's rows present |
| Eccentric reducer RS-R1 in region RG-R | in tranche 1 | `component:RS-R1` | solved; RS-P150 is its body, in its own region RG-R |
| Constant-effort support RS-CE1 | in tranche 1 | `support:RS-CE1` | solved; its 9.3 kN applied and published in every case that does not hold it |
| Lift-off support RS-LO1 | in tranche 1 | `support:RS-LO1` | solved; its state published in every case |
| Friction and gap (RS-FR1, RS-G1) | pending: adopted with the last regeneration, with the other pending rows | `support:RS-FR1`, `support:RS-G1` | absent |
| RS-FR1 with RS-FR1V: a friction shoe on a one-way rest | pending, with RS-FR1 (adopted with the last regeneration); RS-FR1V is in tranche 1 as an interim linear `vertical_support` UZ | `support:RS-FR1V` | RS-FR1V solved as a linear vertical support; no one-way support and no friction |
| RS-SUS, RS-OPE and RS-OPE-REF (thermal; modulus by temperature, or the 20 °C modulus with its stated basis) | in tranche 1 (load/reference-state group); with RS-LO1 in the model each is a nonlinear solve with its own support status (§8) | — | solved |
| RS-EXP | in tranche 1 as a subtraction, RS-OPE-REF - RS-SUS; `difference_basis` pending; on the exact route the declared basis follows after v1.0 (LIM-038) | — | solved as a subtraction of RS-OPE-REF and RS-SUS, with no `difference_basis` |
| RS-SAM (`boundary_motion` on rigid anchor RS-C) | in tranche 1, on the load/reference-state document beside the temperature state | — | solved |
| RS-HYD with the test condition set RS-CS1 | in tranche 1 | `load:RS-HYD`, `condition_set:RS-CS1` | solved, with RS-VS1, RS-VS2 and RS-CE1 held |
| RS-WIN, RS-EQX, RS-EQY, RS-EQZ and their difference combinations | pending: the desktop's full-result limit (LIM-010) | `load:RS-WIN`, `load:RS-EQX`, `load:RS-EQY`, `load:RS-EQZ`, `combination:RS-dWIN`, `combination:RS-dEQX`, `combination:RS-dEQY`, `combination:RS-dEQZ` | absent; the exact route solves them on this document (§8.7), and with them the result is about 81 MiB against the desktop's 64 MiB |
| RS-EQ-SRSS, RS-EQ-ABS, RS-OCC-SRSS, RS-OCC-ABS | pending, with the cases above (LIM-010) | `combination:RS-EQ-SRSS`, `combination:RS-EQ-ABS`, `combination:RS-OCC-SRSS`, `combination:RS-OCC-ABS` | absent |
| Modal (RS-OPE linearization) | pending: after v1.0 (LIM-035) | — | absent: no modal request |
| Response spectrum, RS-SP1 | pending: after v1.0 (LIM-035) | `spectrum:RS-SP1` | absent: no spectrum and no spectrum request |
| Hanger sizing and table | pending: stated in §8.8, adopted with the last regeneration | — | absent: no sizing request |
| Snubber RS-SN1 (RS-110, UX, rigid) | pending: after v1.0 (LIM-035) | `support:RS-SN1` | absent; on any static solve it would be refused (§6) |

[`core/product_physics/tests/rt_a3_reducer_2b_reference_system.rs`](../../core/product_physics/tests/rt_a3_reducer_2b_reference_system.rs)
examines the fixture's own RS-R1 and RS-CE1 on the connecting path. With the pending
supports RS-FR1 and RS-G1 overlaid on the fixture at their nodes of §6, in tests only
([`core/product_physics/tests/rt_a3_s6_reference_system.rs`](../../core/product_physics/tests/rt_a3_s6_reference_system.rs)),
the exact route admits them: the combined test overlay solves with no blocking finding in either solver mode. In
RS-SUS, RS-OPE and RS-SAM that overlay is published unqualified, numerical quality `unresolved` with
`NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED`, because a published case of a solve with a gap support is never
qualified or confirmed, and its rendered report, its report package and its user release state its standing (LIM-017 in
[`docs/RELEASE_LIMITATIONS_v1.0.md`](../../docs/RELEASE_LIMITATIONS_v1.0.md)). Removing
RS-G1 does not restore eligibility: the same overlay without RS-G1 publishes RS-SUS, RS-OPE and RS-SAM
`NUMERICAL_INTEGRITY_SENSITIVE`, and its rendered report, its report package and its user release state that standing too (LIM-017). Both overlays use
the interim linear RS-FR1V. With RS-FR1's intended one-way normal source, they solve and are
not confirmed: the confirmation admits only a base restraint as a derived normal's source, so
without RS-G1 RS-SUS, RS-OPE and RS-SAM are each `NUMERICAL_INTEGRITY_SENSITIVE` with that named reason.
RS-OPE-REF and RS-HYD are solved in these overlays. Where RS-EXP is published in the overlay with RS-G1, RS-OPE-REF's
published translation and support-reaction rows are read as its minuend. No support-state, equilibrium or
standing check is made on RS-OPE-REF or RS-HYD in any of the overlays, and no standing is stated for either. The
published support states are reported, not verified (KR-04). Neither RS-FR1 nor RS-G1 is in the fixture until this
specification adopts it.

**RS-P180 under MBF export (a coverage note, not a ledger row).** RS-OPE selects RS-P180's
modulus at 210 °C (`material_selection` `temperature_interpolation`) while its
`thermal_state` is `unchanged_reference`. When the MBF writer exports load/reference-state
thermal cases, a member exported at a temperature that is not its reference temperature
needs a rule for RS-P180; whether RS-EJ1's MBF representation removes RS-P180 from the
exported members is DEL-17-04's to establish. The fixture keeps RS-P180 as it is.

## 11. Consumer views

### 11.1 Criterion 6 (MBF)

The identity set is DEL-17-04's: nodes, pipes, components, supports, load cases, primitive
loads, materials, pressure regions and sections. Exit criterion 6 requires that the desktop
save this system as MBF with no family of criterion 1's system omitted or unsupported in
the loss report, and import it back with the same identities; DEL-17-04 AC-003 judges it,
with every Must family marked covered or carrying its named refusal.

What an export of the 0.9.0 fixture can show follows the ledger (§10). The fixture holds the
temperature-dependent modulus table (§4.1), the realized bends, the tee, the valve and
flanges, the eccentric reducer, the expansion joint and its rods, the two variable springs,
the constant-effort support, the lift-off support, the linear supports, the test condition
set, the cases RS-SUS, RS-OPE, RS-SAM, RS-OPE-REF and RS-HYD and the combinations RS-EXP and
RS-dSAM. The writer refuses the temperature table today
(`MBF-SI-TEMPERATURE-DEPENDENT-MATERIAL-UNSUPPORTED`); it stays in the system, and no family
is dropped to make criterion 6 pass. Which of the other families the fixture holds the loss
report lists is DEL-17-04's to state from an export of the fixture. The friction and gap
supports, the one-way rest, the snubber, the other cases and combinations, the spectrum and
the modal and hanger-sizing requests are pending (§10): the fixture does not hold them, so no
export of it reports them.

Each family moves to "covered" as a coverage tranche lands. Any family with no admitted
public MBF source is listed in the release limitations and declared acceptable by Agent 0,
and the limitations are shown to the owner with the request for the verdict (exit criterion
3). Declaring it acceptable does not demonstrate the refused capability and does not make
criterion 6 met.

### 11.2 Criterion 7 (authoring time)

Under criterion 7 a person enters the system from blank by run sheet and solves it, once,
after the interface gate, and the time is reported; thirty minutes is its aim, not a
threshold. The run sheet enters nodes, members, realized bends, the valve and
flanges and seven of the eleven supports through the desktop's run sheet, and everything else
the desktop can enter today through its forms and load manager; the run sheet's §4 lists what
it cannot yet enter. [`RUN_SHEET.md`](RUN_SHEET.md) gives the
steps for the fixture as it is, their entry counts and an estimate of the time, and lists
every difference between the model it yields and the fixture. When a pending row of §10 is
authored, the run sheet gains the steps that enter it.

### 11.3 Criterion 17 (embedded agent)

The agent builds the system through the catalog's operation route. The operation families
it needs, by the applier's vocabulary
([`core/model_operations/operation_applier/src/`](../../core/model_operations/operation_applier/src/)):

| Need | Applier family |
|---|---|
| Project units | `set_project_unit` |
| Material with temperature points and expansion law | `create_material` (`rich_authoring.rs`, `load_state_authoring.rs`) |
| Sections | `create_section`, `assign_section` |
| Nodes and members | `create_node`, `connect_pipe_run` |
| Realized bends | `insert_bend_at_corner`, `bend_realization` (`bend_authoring.rs`) |
| Tee, reducer, valve, flanges | `insert_component_symbol`, `set_field` on component members |
| Expansion joint and rods; pressure contract and regions | `joint_pressure_authoring.rs`, `pressure_authoring.rs` |
| Supports, nonlinear members, hanger data | `create_support`, `update_support` (`rich_authoring.rs`, `boundary_association.rs`) |
| Self-weight and primitive loads | `create_load_case`, `create_primitive_load`, the self-weight generator |
| Wind and seismic | `equivalent_static` on the case |
| Temperature states and anchor movement | `load_state_authoring.rs` (`reference_configurations`, `analysis_state`) |
| Combinations | `create_combination`, `create_combination_term` |
| Condition set | `create_condition_set` (`condition_set_authoring.rs`) |
| Solve and analysis requests | the catalog's solve and read tools; the modal, spectrum and hanger-sizing requests |

The key results the agent reports are §9.1's.

**Bend k is user entry.** The applier refuses a flexibility factor k without a user entry
and its source (`OP-BEND-FLEXIBILITY-USER-ENTRY-REQUIRED`, `bend_authoring.rs`), and the
host refuses an agent-written k. Catalog admission alone cannot let the agent realize
B1–B3: criterion 17 needs a route in which the person enters k and its source (here, §5's
values) and the operation records the person as that value's author, without relabelling
agent authorship. `authoring.json` marks these inputs, and the bend and tee SIFs with their
sources, as the person's.

## 12. Maintaining this document

- Geometry, ids and invented inputs change here first, then in the generator, so that every
  consumer's target moves together.
- When a pending row is authored, the same change flips its flag in the generator,
  regenerates the fixture, updates §10 and the run sheet, and adds any verified expected
  value with its basis.
- At release, every row still pending here has an entry in
  [`docs/RELEASE_LIMITATIONS_v1.0.md`](../../docs/RELEASE_LIMITATIONS_v1.0.md), the
  criterion 3 list.
