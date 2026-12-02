#!/usr/bin/env python3
"""Generate the reference-system fixture (DEL-09-01 `SPECIFICATION.md`, exit criterion 1).

Every value is invented for this fixture (spec §1-§8); none comes from a standard, a supplier, a
commercial example or a project. The specification's tables are held here as data, and the
generator writes three files beside itself:

- `reference_system.json`: the model document, tranche 1 (every family the §10 ledger marks
  "in tranche 1"), on the exact route EX, in the desktop's open profile
  (`schemas/model.schema.yaml` `$defs/DesktopDocument`): it states its data boundary and carries no
  authored diagnostic;
- `authoring.json`: the authoring marks, the bend corners and the pending ledger (RT-E1's input);
- `key_results.json`: the named results and equilibrium references of §9, each expected value naming its
  frozen record under `validation/references/` (EXPECTED).

W (spec §8.1) is the product's own self-weight generator's output
(`core/product_physics/src/self_weight.rs` through `core/loads/self_weight_wasm`), captured in
`self_weight_capture.json`; this generator copies the captured primitives and computes no weight.
The capture records a digest of every input it read (the weight basis); a generation whose basis
differs from the capture's refuses, and the capture is refreshed with

    python3 fixtures/reference_system/generate_reference_system.py --capture-self-weight <glue-dir>

where `<glue-dir>` holds the wasm-bindgen `--target nodejs` glue of `open_pipe_stress_self_weight_wasm`
built with `--features wasm` (`capture_self_weight.mjs` drives it), for example

    cargo build --locked --release --lib --target wasm32-unknown-unknown --features wasm \
        --manifest-path core/loads/self_weight_wasm/Cargo.toml --target-dir <target>
    wasm-bindgen --target nodejs --out-dir <glue-dir> \
        <target>/wasm32-unknown-unknown/release/open_pipe_stress_self_weight_wasm.wasm

The model-document version is the one constant MODEL_DOCUMENT_VERSION and is not part of the weight
basis, so a version ripple re-runs this generator without a new capture.

Usage (the committed files are produced with every pressurised case named):
    python3 fixtures/reference_system/generate_reference_system.py --pressure-elongation all           # write
    python3 fixtures/reference_system/generate_reference_system.py --check --pressure-elongation all   # compare only

`--pressure-elongation {absent,all,none}` (default: $SWBPIPE_PRESSURE_ELONGATION, else absent) sets
`model_settings.pressure_elongation` in the model document through the shared
`tools/validation/pressure_elongation.py` (DEL-04-07).

The specified system with its pending rows (spec §6, §8.1, §8.2), beside the committed fixture and never committed:

    python3 fixtures/reference_system/generate_reference_system.py --full-system <path> --pressure-elongation all

writes one model document to <path> and nothing else. It is the fixture with the pending rows the specification states
in full added: the friction support RS-FR1 and the gap RS-G1, RS-FR1V as the one-way rest §6 gives it, the wind case
RS-WIN, the static seismic cases RS-EQX, RS-EQY and RS-EQZ, and the combinations RS-dWIN, RS-dEQX, RS-dEQY, RS-dEQZ,
RS-EQ-SRSS, RS-EQ-ABS, RS-OCC-SRSS and RS-OCC-ABS. It holds no spring preload (the preload law of DEL-04-11 REQ-014 is
not on main: the two variable springs act from zero load), no hanger sizing request, no modal or spectrum request, no
snubber and no RS-EXP difference basis (§10). W of each added case is the captured W of RS-SUS, whose weight request
differs from theirs only in the case's identity (the same gravity, members and model inputs): each primitive's
identity and its recorded request provenance are those of its own case, and its payload and mass evidence are the
capture's unchanged. The solve's own lineage check of applied self-weight (`self_weight.rs`, which regenerates each
primitive for its case and refuses a stale or modified one as SELF_WEIGHT_*) is what shows each to be fresh W of its
case; `tests/test_reference_system_full.py` asserts that no such finding is published.
"""
from __future__ import annotations

import argparse
from decimal import Decimal
import hashlib
import json
from pathlib import Path
import subprocess
import sys

MODEL_DOCUMENT_VERSION = "0.9.0"
HERE = Path(__file__).resolve().parent
sys.path.append(str(HERE.parents[1]))  # the repository root, for the shared pressure-elongation switch
from tools.validation import pressure_elongation as PE  # noqa: E402
SPEC = "DEL-09-01"
MODEL_FILE = "reference_system.json"
AUTHORING_FILE = "authoring.json"
KEY_RESULTS_FILE = "key_results.json"
CAPTURE_FILE = "self_weight_capture.json"
CAPTURE_DRIVER = "capture_self_weight.mjs"

PROVENANCE = ("invented reference-system fixture input (DEL-09-01); "
              "not standard, supplier, commercial or project data")
SOURCE = "invented user value, DEL-09-01"
ROUTE = {"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"}
GRAVITY = {"value": -9.80665, "unit": "m/s^2", "axis": "global_z"}  # spec §2: standard gravity along -Z
# spec §2: the desktop's data-boundary statement (schemas/model.schema.yaml $defs/DataBoundary). It states what the
# fixture is and holds; no provenance record, contributor certification or review disposition is recorded for it.
DATA_BOUNDARY = {
    "public_examples_policy": "invented_test_object_DEL-09-01_committed_in_public_repository_"
                              "no_provenance_review_disposition_recorded",
    "protected_source_policy": "no_standard_supplier_catalogue_commercial_example_or_project_content_copied",
    "private_data_policy": "no_private_project_material_rule_pack_or_owner_data_bundled",
    "professional_boundary": "test_object_not_a_design_human_review_required_no_code_compliance_or_professional_approval",
}

# -- §3.1 nodes (m) -------------------------------------------------------------------------------------------------
NODES = [
    ("RS-010", "0", "0", "1.000", "Anchor A (nozzle A)"),
    ("RS-020", "0.400", "0", "1.000", "Flange F1 start"),
    ("RS-030", "0.550", "0", "1.000", "Valve V1 start"),
    ("RS-040", "1.150", "0", "1.000", "Flange F2 start"),
    ("RS-050", "1.300", "0", "1.000", "Flange F2 end"),
    ("RS-060", "3.500", "0", "1.000", "Resting support FR1V with friction FR1; guide G3"),
    ("RS-070", "5.600", "0", "1.000", "Bend B1 near tangent"),
    ("RS-075", "6.000", "0", "1.400", "Bend B1 far tangent"),
    ("RS-080", "6.000", "0", "4.000", "Variable spring VS1 (riser)"),
    ("RS-090", "6.000", "0", "6.600", "Bend B2 near tangent"),
    ("RS-095", "6.000", "0.400", "7.000", "Bend B2 far tangent"),
    ("RS-100", "6.000", "3.000", "7.000", "Lift-off support LO1"),
    ("RS-110", "6.000", "7.000", "7.000", "Snubber SN1"),
    ("RS-120", "6.000", "11.000", "7.000", "Constant-effort support CE1; gap stop G1"),
    ("RS-130", "6.000", "15.000", "7.000", "Tee T1"),
    ("RS-140", "6.000", "18.000", "7.000", "Variable spring VS2"),
    ("RS-150", "6.000", "20.000", "7.000", "Reducer R1, large end"),
    ("RS-160", "6.000", "20.400", "6.975", "Reducer R1, small end (eccentric, flat on bottom)"),
    ("RS-170", "6.000", "23.000", "6.975", "Guide G2"),
    ("RS-180", "6.000", "25.000", "6.975", "Expansion joint EJ1, face i"),
    ("RS-190", "6.000", "25.600", "6.975", "Expansion joint EJ1, face j"),
    ("RS-200", "6.000", "28.000", "6.975", "Vertical support V200"),
    ("RS-210", "6.000", "30.000", "6.975", "Anchor B (nozzle B)"),
    ("RS-215", "6.000", "15.000", "4.500", "Branch drop"),
    ("RS-220", "6.000", "15.000", "2.250", "Bend B3 near tangent"),
    ("RS-225", "6.250", "15.000", "2.000", "Bend B3 far tangent"),
    ("RS-230", "8.000", "15.000", "2.000", "Anchor C (nozzle C; seismic anchor movement)"),
]

# -- §3.2 members -----------------------------------------------------------------------------------------------------
MEMBERS = [
    ("RS-P010", "RS-010", "RS-020", "S270", ""),
    ("RS-P020", "RS-020", "RS-030", "S270", "Flange F1"),
    ("RS-P030", "RS-030", "RS-040", "S270", "Valve V1"),
    ("RS-P040", "RS-040", "RS-050", "S270", "Flange F2"),
    ("RS-P050", "RS-050", "RS-060", "S270", ""),
    ("RS-P060", "RS-060", "RS-070", "S270", ""),
    ("RS-P065", "RS-070", "RS-075", "S270", "Bend B1 (arc)"),
    ("RS-P070", "RS-075", "RS-080", "S270", ""),
    ("RS-P080", "RS-080", "RS-090", "S270", ""),
    ("RS-P085", "RS-090", "RS-095", "S270", "Bend B2 (arc)"),
    ("RS-P090", "RS-095", "RS-100", "S270", ""),
    ("RS-P100", "RS-100", "RS-110", "S270", ""),
    ("RS-P110", "RS-110", "RS-120", "S270", ""),
    ("RS-P120", "RS-120", "RS-130", "S270", "Tee T1 header (in)"),
    ("RS-P130", "RS-130", "RS-140", "S270", "Tee T1 header (out)"),
    ("RS-P140", "RS-140", "RS-150", "S270", ""),
    ("RS-P150", "RS-150", "RS-160", "S270", "Reducer R1"),
    ("RS-P160", "RS-160", "RS-170", "S220", ""),
    ("RS-P170", "RS-170", "RS-180", "S220", "EJ1 face pipe i"),
    ("RS-P180", "RS-180", "RS-190", "S220", "Replaced by EJ1 (carries no load or result)"),
    ("RS-P190", "RS-190", "RS-200", "S220", "EJ1 face pipe j"),
    ("RS-P200", "RS-200", "RS-210", "S220", ""),
    ("RS-P210", "RS-130", "RS-215", "S170", "Tee T1 branch"),
    ("RS-P220", "RS-215", "RS-220", "S170", ""),
    ("RS-P225", "RS-220", "RS-225", "S170", "Bend B3 (arc)"),
    ("RS-P230", "RS-225", "RS-230", "S170", ""),
]
REPLACED_SPAN = "RS-P180"

# -- §4 material and sections -----------------------------------------------------------------------------------------
MATERIAL = "RS-M1"
POISSON = 0.30
ALPHA = 1.2e-05  # 1/K, constant
INSTALLATION_C = 20
OPERATING_C = 210
TEMPERATURE_POINTS = [(20, 200), (100, 195), (200, 189), (300, 182)]  # (degC, GPa)
DENSITY = 7850  # kg/m^3, on each section
# (OD mm, wall mm, mill tolerance mm, corrosion allowance mm, insulation mm, insulation kg/m^3, contents kg/m^3)
SECTIONS = {
    "S270": (270, 9.0, 1.0, 1.5, 60, 140, 820),
    "S220": (220, 8.0, 0.9, 1.5, 60, 140, 820),
    "S170": (170, 7.0, 0.8, 1.5, 50, 140, 820),
}

# -- §5 components ----------------------------------------------------------------------------------------------------
# Realized bends: corner, radius (m), k, SIF in-plane, SIF out-of-plane, the incoming and outgoing straights, the
# tangent nodes and arc pipe the bend authoring creates. Insert bend at corner takes every new identity from its
# payload (`new_nodes`, `new_pipe`, `component`; bend_authoring.rs insert_at_corner), so the spec's §3 names are kept.
BENDS = [
    ("RS-B1", ("6", "0", "1"), "0.400", 4.2, 2.1, 1.8, "RS-P060", "RS-P070", ("RS-070", "RS-075"), "RS-P065"),
    ("RS-B2", ("6", "0", "7"), "0.400", 4.2, 2.1, 1.8, "RS-P080", "RS-P090", ("RS-090", "RS-095"), "RS-P085"),
    ("RS-B3", ("6", "15", "2"), "0.250", 3.6, 2.3, 1.9, "RS-P220", "RS-P230", ("RS-220", "RS-225"), "RS-P225"),
]
# Tee (branch connection record at its node): tag, node, header pipe, branch pipe, header SIF, branch SIF, connection
# angle (deg). Spec §5 gives the descriptive geometry tee creation requires (TEE_* below; EX reads none of it) and no
# flexibility factor, which neither route assembles; with no mechanics_interface the record is consumed as
# mechanics_geometry_only, the solver's default (preview_physics.rs solver_consumption), as the desktop writes it.
TEE = ("RS-T1", "RS-130", "RS-P120", "RS-P210", 2.4, 2.0, 90)
# §5: the tee's descriptive geometry, which tee creation requires (geometry only; EX joins the tee rigidly).
TEE_RUN_SIZE_MM = 170.0  # the branch outlet, RS-S170's outside diameter
TEE_HEADER_SIZE_MM = 270.0  # the header run, RS-S270's outside diameter
TEE_CONNECTION_TYPE = "invented unreinforced tee"
TEE_REINFORCEMENT_REFERENCE = "invented: no reinforcement"
# Rigid family: tag, kind, member, node, weight (N), CoG offset from the body midpoint (m, global), stiffness scale.
RIGID = [
    ("RS-F1", "flange", "RS-P020", "RS-030", 350, ("0", "0", "0"), 10.0),
    ("RS-V1", "valve", "RS-P030", "RS-040", 2600, ("0", "0", "0.30"), 10.0),
    ("RS-F2", "flange", "RS-P040", "RS-050", 350, ("0", "0", "0"), 10.0),
    ("RS-R1", "reducer", "RS-P150", "RS-160", 300, ("0", "0", "0"), 2.0),
]
# §5 RS-R1, the eccentric reducer: its end sizes (mm; end A at RS-150, end B at RS-160) and its declared offset (mm,
# global, from the centreline at RS-160 to the centreline at RS-150, the body's other end). The other rigid-family
# bodies take their member's section outside diameter at both ends and carry no offset.
REDUCER_END_SIZES_MM = {"RS-R1": (270, 220)}
ECCENTRIC_OFFSET_MM = {"RS-R1": (0.0, 0.0, 25.0)}
# §5.1 expansion joint: N/m for translations, N*m/rad for rotations (unit scales), in connector axes tx (pipe axis),
# ty, tz (lateral), rx (torsion), ry, rz (bending).
JOINT = {
    "tag": "RS-EJ1", "span": REPLACED_SPAN, "end_i": "RS-180", "end_j": "RS-190",
    "axes_columns": [(0, 1, 0), (-1, 0, 0), (0, 0, 1)],  # x = +Y, y = -X, z = +Z
    "diagonal": [150000.0, 400000.0, 400000.0, 500000.0, 1500.0, 1500.0],
    "effective_area_m2": 0.0490,
    "rods": [("RS-EJ1-RYP", "0.200"), ("RS-EJ1-RYN", "-0.200")],
    "rod_stiffness": 1.2e8,
}

# -- §6 supports (tranche 1) ------------------------------------------------------------------------------------------
# (tag, node, family, restraints, label), in the specification's table order. RS-FR1V is in tranche 1 as an interim
# linear vertical support (§10); RS-FR1, RS-G1 and the snubber RS-SN1 are pending and absent.
SUPPORTS = [
    ("RS-A", "RS-010", "anchor", ["UX", "UY", "UZ", "RX", "RY", "RZ"], "Anchor A (nozzle A)"),
    ("RS-B", "RS-210", "anchor", ["UX", "UY", "UZ", "RX", "RY", "RZ"], "Anchor B (nozzle B)"),
    ("RS-C", "RS-230", "anchor", ["UX", "UY", "UZ", "RX", "RY", "RZ"], "Anchor C (nozzle C)"),
    ("RS-FR1V", "RS-060", "vertical_support", ["UZ"], "RS-FR1V interim linear vertical support (one_way target pending)"),
    ("RS-G3", "RS-060", "guide", ["UY"], "Guide G3"),
    ("RS-VS1", "RS-080", "variable_spring_hanger", [], "Variable spring VS1 (user stiffness)"),
    ("RS-LO1", "RS-100", "nonlinear", [], "Lift-off support LO1"),
    ("RS-CE1", "RS-120", "constant_effort_support", ["UZ"], "Constant-effort support CE1"),
    ("RS-VS2", "RS-140", "variable_spring_hanger", [], "Variable spring VS2 (user stiffness)"),
    ("RS-G2", "RS-170", "guide", ["UX", "UZ"], "Guide G2"),
    ("RS-V200", "RS-200", "vertical_support", ["UZ"], "Vertical support V200"),
]
# §6 the variable springs: UZ stiffness (N/m) and their entered loads (N), review metadata on main: never applied as
# preload until the preload law of DEL-04-11 REQ-014 lands (§10); travel range (mm).
SPRINGS = {
    "RS-VS1": {"stiffness_N_m": 40000.0, "installed_load": 7200.0, "cold_load": 7200.0, "hot_load": 7100.0},
    "RS-VS2": {"stiffness_N_m": 40000.0, "installed_load": 7400.0, "cold_load": 7400.0, "hot_load": 7000.0},
}
SPRING_TRAVEL_RANGE_MM = 50.0
# §6 RS-CE1: the entered constant load (N), applied along its one translational restraint, +UZ, in every case that
# does not hold it; and an invented travel range (mm), review metadata that support creation requires (a positive
# travel range or movement limit) and that the solve compares with the computed movement only.
CONSTANT_LOAD_N = 9300.0
CONSTANT_EFFORT_TRAVEL_RANGE_MM = 50.0
# §6 RS-LO1: a lift-off support, in its intended nonlinear form.
NONLINEAR = {
    "RS-LO1": {"behavior": "lift_off", "dof": "UZ", "initial_state": "active", "contact_when": "positive_reaction"},
}
# Supports a pending ledger row keeps out of tranche 1 (their slots and ids stay).
PENDING_SUPPORTS: set[str] = set()

# -- §7 pressure regions ----------------------------------------------------------------------------------------------
REGIONS = [
    ("RG-1", ["RS-P010", "RS-P020", "RS-P030", "RS-P040", "RS-P050", "RS-P060", "RS-P065", "RS-P070", "RS-P080",
              "RS-P085", "RS-P090", "RS-P100", "RS-P110", "RS-P120"], [], ("RS-010", "RS-130")),
    ("RG-2", ["RS-P210", "RS-P220", "RS-P225", "RS-P230"], [], ("RS-130", "RS-230")),
    ("RG-3", ["RS-P130", "RS-P140"], [], ("RS-130", "RS-150")),
    ("RG-R", ["RS-P150"], [], ("RS-150", "RS-160")),
    ("RG-4", ["RS-P160", "RS-P170", "RS-P190", "RS-P200"], ["RS-EJ1"], ("RS-160", "RS-210")),
]
OPERATING_PRESSURE_KPA = 1600
TEST_PRESSURE_KPA = 2600

# -- §8 the test condition set: every member names it; only RS-HYD uses it, for its contents (§8.3) -------------------
CONDITION_SET = "RS-CS1"
TEST_CONDITION_KEY = "RS-HYD-TEST"
TEST_CONTENTS_KG_M3 = 1000

# -- §8 tranche-1 load cases and combinations -------------------------------------------------------------------------
# Each case's element state (spec §8.1): INSTALLED (the 20 degC point, no thermal state), OPERATING (the operating
# thermal state on the modulus at the operating temperature) or OPERATING_REFERENCE_MODULUS (the same thermal state
# on the 20 degC point, each member stating why its modulus is not the one at its temperature).
INSTALLED, OPERATING, OPERATING_REFERENCE_MODULUS = "installed", "operating", "operating_reference_modulus"
CASES = [
    ("RS-SUS", "RS-SUS sustained: W + P (operating pressure)", INSTALLED, None),
    ("RS-OPE", "RS-OPE operating: W + P + T (210 degC, modulus at 210 degC)", OPERATING, None),
    ("RS-SAM", "RS-SAM seismic anchor movement: W + P + anchor RS-C moved UX +15 mm, UY -10 mm", INSTALLED,
     ("RS-C", [("UX", 15), ("UY", -10)])),
    ("RS-OPE-REF", "RS-OPE-REF operating thermal state on the 20 degC modulus: W + P + T (210 degC, modulus at 20 degC)",
     OPERATING_REFERENCE_MODULUS, None),
    ("RS-HYD", "RS-HYD hydrotest: W with test contents + test pressure 2600 kPa", INSTALLED, None),
]
# spec §8.3: the hydrostatic test case. Its regions carry the test pressure; it holds the springs and the
# constant-effort support and selects the test contents from the condition set. Every other case's regions carry the
# operating pressure, and no case uses an operating condition (§8).
TEST_CASES = {
    "RS-HYD": {"pressure_kPa": TEST_PRESSURE_KPA,
               "test_condition": {"kind": "hydrostatic", "held_supports": "springs_and_constant_effort"},
               "condition_use": {"contents_density": TEST_CONDITION_KEY}},
}
# spec §8.1: the reason each member of RS-OPE-REF gives for a modulus that is not the one at its temperature.
REFERENCE_MODULUS_REASON = "Modulus at 20 degC so that RS-EXP compares two states on one material basis (spec §8.1)"
COMBINATIONS = [
    # spec §8.2: the difference of two independently solved equilibria on one material basis, not a solve under the
    # load difference.
    ("RS-EXP", "RS-EXP expansion: RS-OPE-REF - RS-SUS, the difference of two solved states on the 20 degC modulus",
     "RS-OPE-REF", "RS-SUS"),
    ("RS-dSAM", "RS-dSAM anchor movement term: RS-SAM - RS-SUS", "RS-SAM", "RS-SUS"),
]

# -- the specified system with its pending rows (--full-system; never committed) ---------------------------------------
# spec §6: RS-FR1V in its specified form (a one-way rest), the friction support RS-FR1 that takes its normal reaction
# from it, and the gap stop RS-G1. The specification names no labels for these three; these are the generator's.
FULL_SUPPORT_LABELS = {"RS-FR1V": "Resting support FR1V (one-way)", "RS-FR1": "Friction FR1", "RS-G1": "Gap stop G1"}
FULL_NONLINEAR = {
    "RS-FR1V": {"behavior": "one_way", "dof": "UZ", "initial_state": "active", "active_when": "positive_reaction"},
    "RS-FR1": {"behavior": "friction", "dof": "UX", "initial_state": "sticking",
               "friction_coefficient": {"value": 0.30, "unit": "none"},
               "normal_reaction_source": {"support_ref": "support:RS-FR1V", "dof": "UZ"}},
    "RS-G1": {"behavior": "gap", "dof": "UX", "initial_state": "inactive", "closes_when": "positive_displacement",
              "gap": {"value": 5.0, "unit": "mm"}},
}
# (support the added one follows in §6's table order, added support): the snubber RS-SN1 stays out (§6, §10).
FULL_SUPPORT_INSERTS = [("RS-FR1V", "RS-FR1"), ("RS-CE1", "RS-G1")]
# spec §8.1: the occasional cases, each W + P on the installed state; wind over the exposed members RS-P070 ... RS-P200
# except the replaced span (§3.2's order), and one positive seismic factor on its own axis at the stated gravity.
WIND_EXPOSED = ["RS-P070", "RS-P080", "RS-P085", "RS-P090", "RS-P100", "RS-P110", "RS-P120", "RS-P130", "RS-P140",
                "RS-P150", "RS-P160", "RS-P170", "RS-P190", "RS-P200"]
WIND = {"pressure_kPa": "0.9", "shape_factor": "0.7", "direction": "global_x"}
SEISMIC_GRAVITY = "9.80665"  # m/s^2, a positive magnitude (§2, §8.1)
SEISMIC_FACTORS = {"RS-EQX": ("g_factor_x", "0.30"), "RS-EQY": ("g_factor_y", "0.30"), "RS-EQZ": ("g_factor_z", "0.20")}
FULL_CASES = [
    ("RS-WIN", "RS-WIN wind: W + P + wind 0.9 kPa, shape factor 0.7, global_x", INSTALLED, None),
    ("RS-EQX", "RS-EQX static seismic X: W + P + seismic, g_factor_x 0.30", INSTALLED, None),
    ("RS-EQY", "RS-EQY static seismic Y: W + P + seismic, g_factor_y 0.30", INSTALLED, None),
    ("RS-EQZ", "RS-EQZ static seismic Z: W + P + seismic, g_factor_z 0.20", INSTALLED, None),
]
# The case whose captured W each added case takes (the same weight request but for the case's identity, spec §8.1).
FULL_WEIGHT_SOURCE = "RS-SUS"
# spec §8.2: (tag, label, basis, operands). A subtraction's operands are (minuend, subtrahend); a term's ("load_case" or
# "combination", tag), each at factor 1.
FULL_COMBINATIONS = [
    ("RS-dWIN", "RS-dWIN wind term: RS-WIN - RS-SUS", "result_state_subtraction", ("RS-WIN", "RS-SUS")),
    ("RS-dEQX", "RS-dEQX seismic term X: RS-EQX - RS-SUS", "result_state_subtraction", ("RS-EQX", "RS-SUS")),
    ("RS-dEQY", "RS-dEQY seismic term Y: RS-EQY - RS-SUS", "result_state_subtraction", ("RS-EQY", "RS-SUS")),
    ("RS-dEQZ", "RS-dEQZ seismic term Z: RS-EQZ - RS-SUS", "result_state_subtraction", ("RS-EQZ", "RS-SUS")),
    ("RS-EQ-SRSS", "RS-EQ-SRSS directional SRSS of RS-dEQX, RS-dEQY and RS-dEQZ", "srss",
     [("combination", "RS-dEQX"), ("combination", "RS-dEQY"), ("combination", "RS-dEQZ")]),
    ("RS-EQ-ABS", "RS-EQ-ABS directional absolute sum of RS-dEQX, RS-dEQY and RS-dEQZ", "absolute_sum",
     [("combination", "RS-dEQX"), ("combination", "RS-dEQY"), ("combination", "RS-dEQZ")]),
    ("RS-OCC-SRSS", "RS-OCC-SRSS sustained plus seismic: RS-SUS + RS-EQ-SRSS", "mechanics",
     [("load_case", "RS-SUS"), ("combination", "RS-EQ-SRSS")]),
    ("RS-OCC-ABS", "RS-OCC-ABS sustained plus seismic: RS-SUS + RS-EQ-ABS", "mechanics",
     [("load_case", "RS-SUS"), ("combination", "RS-EQ-ABS")]),
]

# -- §10 pending-family ledger (family text, state, what it waits for, expected until then), as in the spec ---------
LEDGER = [
    ("Straight members, sections, temperature-dependent material", "in tranche 1", "—", "—"),
    ("Realized bends with user k and SIFs", "in tranche 1", "—", "—"),
    ("Valve and flanges, weight at CoG, stiffness scale", "in tranche 1", "—", "—"),
    ("Expansion joint with tie rods, pressurized", "in tranche 1", "—", "—"),
    ("Pressure (five regions, shared terminals `transfers_to_wall`)", "in tranche 1", "—", "—"),
    ("Anchors, guides, vertical supports", "in tranche 1", "—", "—"),
    ("Variable springs RS-VS1 and RS-VS2 as user-stiffness springs", "in tranche 1", "—",
     "solved as linear springs from zero load"),
    ("The variable springs' cold load (preload)",
     "pending: the preload law of DEL-04-11 REQ-014 (draft pull request 464)", "DEL-04-11 REQ-014",
     "the entered loads are review metadata, not applied as preload; the springs carry almost nothing in the cases "
     "that do not hold them"),
    ("Tee RS-T1 with user SIFs", "in tranche 1", "—", "—"),
    ("Eccentric reducer RS-R1 in region RG-R", "in tranche 1", "—", "—"),
    ("Constant-effort support RS-CE1", "in tranche 1", "—", "—"),
    ("Lift-off support RS-LO1", "in tranche 1", "—", "—"),
    ("Friction and gap (RS-FR1, RS-G1)", "pending: adopted with the last regeneration, with the other pending rows",
     "DEL-09-01 (the last regeneration)", "absent"),
    ("RS-FR1 with RS-FR1V: a friction shoe on a one-way rest",
     "pending, with RS-FR1 (adopted with the last regeneration); RS-FR1V is in tranche 1 as an interim linear "
     "`vertical_support` UZ",
     "DEL-09-01 (the last regeneration)", "RS-FR1V solved as a linear vertical support; no one-way support and no "
     "friction"),
    ("RS-SUS, RS-OPE and RS-OPE-REF (thermal; modulus by temperature, or the 20 °C modulus with its stated basis)",
     "in tranche 1 (load/reference-state group); with RS-LO1 in the model each is a nonlinear solve with its own "
     "support status (§8)", "—", "—"),
    ("RS-EXP", "in tranche 1 as a subtraction, RS-OPE-REF - RS-SUS; `difference_basis` pending; on the exact route "
               "the declared basis follows after v1.0 (LIM-038)", "LIM-038", "basis not recorded"),
    ("RS-SAM (`boundary_motion` on rigid anchor RS-C)",
     "in tranche 1, on the load/reference-state document beside the temperature state", "—", "—"),
    ("RS-HYD with the test condition set RS-CS1", "in tranche 1", "—", "—"),
    ("RS-WIN, RS-EQX, RS-EQY, RS-EQZ and their difference combinations",
     "pending: the desktop's full-result limit (LIM-010)", "LIM-010",
     "absent; the exact route solves them on this document, and with them the result is about 81 MiB against the "
     "desktop's 64 MiB"),
    ("RS-EQ-SRSS, RS-EQ-ABS, RS-OCC-SRSS, RS-OCC-ABS", "pending, with the cases above (LIM-010)", "LIM-010", "absent"),
    ("Modal (RS-OPE linearization)", "pending: after v1.0 (LIM-035)", "after v1.0 (LIM-035)", "no modal request"),
    ("Response spectrum, RS-SP1", "pending: after v1.0 (LIM-035)", "after v1.0 (LIM-035)", "no spectrum and no spectrum request"),
    ("Hanger sizing and table", "pending: stated in §8.8, adopted with the last regeneration", "DEL-04-11",
     "no sizing request"),
    ("Snubber RS-SN1 (RS-110, UX, rigid)", "pending: after v1.0 (LIM-035)", "after v1.0 (LIM-035)",
     "`SNUBBER_DYNAMIC_ONLY_UNSUPPORTED` on every static solve"),
]
# The model entities each tranche-1 row covers, and the entities a pending row will add (ids of spec §2-§8).
LEDGER_ENTITIES = {
    "Variable springs RS-VS1 and RS-VS2 as user-stiffness springs": ["support:RS-VS1", "support:RS-VS2"],
    "Tee RS-T1 with user SIFs": ["component:RS-T1"],
    "Eccentric reducer RS-R1 in region RG-R": ["component:RS-R1"],
    "Constant-effort support RS-CE1": ["support:RS-CE1"],
    "Lift-off support RS-LO1": ["support:RS-LO1"],
    "Friction and gap (RS-FR1, RS-G1)": ["support:RS-FR1", "support:RS-G1"],
    "RS-FR1 with RS-FR1V: a friction shoe on a one-way rest": ["support:RS-FR1V"],
    "RS-HYD with the test condition set RS-CS1": ["load:RS-HYD", "condition_set:RS-CS1"],
    "RS-WIN, RS-EQX, RS-EQY, RS-EQZ and their difference combinations":
        ["load:RS-WIN", "load:RS-EQX", "load:RS-EQY", "load:RS-EQZ", "combination:RS-dWIN", "combination:RS-dEQX",
         "combination:RS-dEQY", "combination:RS-dEQZ"],
    "RS-EQ-SRSS, RS-EQ-ABS, RS-OCC-SRSS, RS-OCC-ABS":
        ["combination:RS-EQ-SRSS", "combination:RS-EQ-ABS", "combination:RS-OCC-SRSS", "combination:RS-OCC-ABS"],
    "Response spectrum, RS-SP1": ["spectrum:RS-SP1"],
    "Snubber RS-SN1 (RS-110, UX, rigid)": ["support:RS-SN1"],
}

# -- §9 key results -------------------------------------------------------------------------------------------------
KEY_RESULTS = [
    ("KR-01", "Reactions at anchors A, B and C (three forces, three moments)", ["every case and combination"],
     "verified_solve", "verified solve"),
    ("KR-02", "Largest translation and its node",
     ["RS-SUS", "RS-OPE", "RS-EXP", "RS-HYD", "RS-OCC-SRSS", "RS-OCC-ABS"], "verified_solve", "verified solve"),
    ("KR-03", "Spring RS-VS1 and RS-VS2 and constant-effort RS-CE1 loads", ["RS-SUS", "RS-OPE"], "verified_solve",
     "verified solve"),
    ("KR-04", "Nonlinear support status: RS-LO1 in contact or lifted, RS-G1 open or closed, RS-FR1 sticking or "
     "sliding, with RS-FR1's force", ["RS-OPE", "RS-SUS"], "verified_solve",
     "verified solve; status must match exactly"),
    ("KR-05", "Tee intensified stress rows at the header (RS-P120) and branch (RS-P210) ends at RS-130, on both "
     "section bases", ["RS-SUS", "RS-OPE", "RS-EXP"], "verified_solve",
     "presence: identity; values: verified solve"),
    ("KR-06", "RS-EJ1 tie-rod forces, joint pressure force pAe and effective axial force",
     ["RS-SUS", "RS-OPE", "RS-HYD"], "verified_solve",
     "pAe: identity with the entered inputs (§5.1, §8, §8.3); tie-rod forces and effective axial force: verified solve"),
    ("KR-07", "Hydrotest marked as a test case, with RS-VS1, RS-VS2 and RS-CE1 held", ["RS-HYD"], "identity",
     "identity (the published test-condition record)"),
    ("KR-08", "Frequencies up to 60 Hz, mass participation per direction", ["modal"], "verified_solve",
     "verified solve"),
    ("KR-09", "Spectrum reactions at A, B, C and displacements, per direction and combined", ["spectrum"],
     "verified_solve", "verified solve"),
    ("KR-10", "Hanger table: per hanger, the sized load, travel and selected invented record", ["hanger sizing"],
     "verified_solve", "verified solve"),
    ("EQ-1", "The sum of vertical reactions over all supports, the springs and the constant-effort support included, "
     "equals the total weight, in RS-SUS, RS-OPE, RS-OPE-REF and RS-SAM, and in RS-HYD with the test contents",
     ["RS-SUS", "RS-OPE", "RS-OPE-REF", "RS-SAM", "RS-HYD"], "closed_form", "closed form: the total weight recomputed independently "
     "from the inputs (§4, §5) on EX's stated mass bases"),
    ("EQ-2", "In RS-SUS, RS-OPE, RS-OPE-REF, RS-SAM and RS-HYD, the horizontal reaction resultant is zero, and the reaction moment resultant about the origin equals minus the moment of the weight",
     ["RS-SUS", "RS-OPE", "RS-OPE-REF", "RS-SAM", "RS-HYD"], "closed_form", "closed form from the inputs"),
    ("EQ-3", "On every published signed component row, RS-EXP equals RS-OPE-REF - RS-SUS; magnitude rows are "
     "recomputed from the combined components; withheld rows are excluded. The identity establishes the "
     "combination's algebra and nothing about either solve", ["RS-EXP", "RS-OPE-REF", "RS-SUS"],
     "identity", "exact identity"),
    ("EQ-4", "On the same signed component rows, RS-EQ-SRSS equals sqrt(sum dEQ^2) and RS-EQ-ABS equals "
     "sum |dEQ| over the operand rows, so SRSS <= ABS on each", ["RS-EQ-SRSS", "RS-EQ-ABS", "RS-dEQX", "RS-dEQY",
                                                                  "RS-dEQZ"], "identity", "exact identity"),
    ("EQ-5", "The RS-dSAM reactions are self-equilibrated (resultant force and moment zero)", ["RS-dSAM"], "identity",
     "exact identity: no load differs between RS-SAM and RS-SUS"),
    ("EQ-6", "The reaction resultant of RS-dWIN, force and moment about the origin, equals minus the resultant of "
     "the generated wind load. That of each of RS-dEQX, RS-dEQY and RS-dEQZ equals minus the resultant of the "
     "corresponding generated seismic load from RS-EQX, RS-EQY or RS-EQZ: on each member that carries a line load "
     "of self-weight, the factor times the seismic case's entered gravity times the member's mass per length on "
     "the generator's stated mass basis; and, in place of that load on the body of each of RS-F1, RS-V1, RS-F2 and "
     "RS-R1, the factor times the component's entered weight at its centre of gravity. Take generated force "
     "moments at their points of action about the global origin. For the reaction moment, sum the moments of the "
     "reaction forces about that origin and the support couples",
     ["RS-dWIN", "RS-dEQX", "RS-dEQY", "RS-dEQZ"], "closed_form", "closed form from the inputs"),
    ("EQ-7", "For each response quantity, recompute the periodic magnitude in each direction, the rigid magnitude "
     "when applied, their combination and the magnitude over directions from the published signed contributions "
     "under the recorded rules. Sum each periodic cluster's contributions with their signs first. Each published "
     "magnitude must be within 1e-9 relative of the exact value on the represented operands: the published signed "
     "contributions and, where the rule uses them, each periodic cluster's published standing frequency and the "
     "published damping ratio. A published zero requires an exact value of zero", ["spectrum"],
     "identity",
     "identity checked by recomputation from the published result (DEL-04-10 REQ-006). The 1e-9 relative "
     "comparison over directions is specified for this system. The magnitude accuracy and exact-zero rule govern "
     "publication"),
]


# Frozen expected values (spec §1): copied from the independent references in REFERENCES (EQ-1, EQ-2; the fixture
# test checks the copy against references.json) or naming the identity and its record (EQ-3, EQ-5). EQ-1 and EQ-2 are
# those of the fixture with the arrangement of §6 and the hydrotest RS-HYD (REFERENCES): one value for the cases with
# the sections' contents and one for RS-HYD with the test contents. REFERENCES binds the first to the frozen
# reference_system_r1_ce and the second to the frozen reference_system_pending_cases; the earlier packages stay frozen
# as the earlier fixtures' (the tranche-1 package's README states the EQ-5 identity and the product-row conventions).
# REFERENCES_OPE_REF_README states EQ-3 on RS-EXP's operands RS-OPE-REF and RS-SUS.
REFERENCES = "validation/references/reference_system_arrangement/references.json"
REFERENCES_TRANCHE_1 = "validation/references/reference_system/references.json"
REFERENCES_README = "validation/references/reference_system/README.md"
REFERENCES_OPE_REF = "validation/references/reference_system_ope_ref/references.json"
REFERENCES_OPE_REF_README = "validation/references/reference_system_ope_ref/README.md"
EXPECTED = {
    "EQ-1": {
        "basis_record": REFERENCES, "key": "W_total_N", "unit": "N",
        "check": "the sum of the global Z support action components over every support, RS-VS1, RS-VS2 and RS-CE1 "
                 "included, equals W_total",
        "by_contents": [
            {"cases": ["RS-SUS", "RS-OPE", "RS-OPE-REF", "RS-SAM"], "key_values": "operating",
             "exact": '(3600) + (66155686593423/5000000000)*pi + (124534361799687/800000000000)*pi^2',
             "value": 46703.2249056486},
            {"cases": ["RS-HYD"], "key_values": "RS-HYD",
             "exact": '(3600) + (1433812448397/100000000)*pi + (1349997364443/8000000000)*pi^2',
             "value": 50310.039036291804},
        ],
    },
    "EQ-2": {
        "basis_record": REFERENCES, "key": "weight_moment_about_origin_N_m", "unit": "N*m",
        "check": "the horizontal (X, Y) reaction resultant is zero, and the reaction moment resultant about the origin "
                 "(sum of r x F + M over every support) equals minus the weight's moment about the origin",
        "by_contents": [
            {"cases": ["RS-SUS", "RS-OPE", "RS-OPE-REF", "RS-SAM"], "key_values": "operating",
             "value": [-442344.66809078795, 249877.7487664089, 0.0]},
            {"cases": ["RS-HYD"], "key_values": "RS-HYD",
             "value": [-478061.3694480114, 270365.44863737526, 0.0]},
        ],
    },
    "EQ-3": {
        "basis_record": REFERENCES_OPE_REF_README, "cases": ["RS-EXP", "RS-OPE-REF", "RS-SUS"],
        "identity": "on every published signed component row, RS-EXP = RS-OPE-REF - RS-SUS; magnitude rows equal the "
                    "norm of the combined components; rows the combination withholds are excluded and listed; the "
                    "identity establishes the combination's algebra and nothing about either solve",
    },
    "EQ-5": {
        "basis_record": REFERENCES_README, "cases": ["RS-dSAM"],
        "identity": "the RS-dSAM reaction resultant force and its moment about the origin are zero",
    },
}
# Checks that bind a key result's presence or an identity while its values await a verified solve; the expected value
# stays null until then (spec §1, §9.1).
CHECKS = {
    "KR-03": {
        "kind": "identity", "test": "tests/test_reference_system_fixture.py", "basis_record": REFERENCES,
        "check": "in RS-SUS, RS-OPE, RS-SAM and RS-OPE-REF RS-CE1's constant_effort_support_applied_load row and its "
                 "published support_reaction_component_v2 Fz each equal its entered constant_load, 9300 N, and its Fx, "
                 "Fy, Mx, My and Mz are zero (DEC-049); RS-HYD holds it; the loads of RS-VS1 and RS-VS2 await a "
                 "verified solve, so no value of them is recorded",
    },
    "KR-05": {
        "kind": "presence", "test": "tests/test_reference_system_fixture.py",
        "check": "in RS-SUS and RS-OPE the solve publishes exactly four branch_intensified_bending_stress_v1 rows, at "
                 "the RS-130 ends of RS-P120 (header, component:RS-T1 branch_header) and RS-P210 (branch, "
                 "branch_branch), each on the nominal and the reduced section basis, with their intensified_measures "
                 "records; RS-EXP publishes none today (the combination withholds intensified rows by name, "
                 "COMBINATION_INTENSIFIED_STRESS_UNAVAILABLE), and the same four if it ever publishes them; presence "
                 "and basis only, no value",
    },
    "KR-06": {
        "kind": "identity", "test": "tests/test_reference_system_fixture.py", "basis_record": REFERENCES,
        "check": "in RS-SUS, RS-OPE, RS-SAM, RS-OPE-REF and RS-HYD RS-EJ1's published connector_pressure_force_v1 "
                 "pe_x equals the case's region pressure times the effective area 0.0490 m^2 (spec §5.1): 78 400 N at "
                 "the operating 1600 kPa (§8) and 127 400 N at the test 2600 kPa (§8.3), the basis record's "
                 "joint_pressure; the tie-rod forces and the effective axial force await a verified solve, so no value "
                 "of them is recorded",
    },
    "KR-07": {
        "kind": "identity", "test": "tests/test_reference_system_fixture.py", "basis_record": REFERENCES,
        "check": "RS-HYD's published contract_evidence.exact_cases test_condition names the hydrostatic test with "
                 "held_supports springs_and_constant_effort and held_support_refs RS-VS1, RS-VS2 and RS-CE1, the "
                 "basis record's held_supports; no other case publishes a test condition",
    },
}


# -- helpers --------------------------------------------------------------------------------------------------------
def q(value, unit):
    return {"value": value, "unit": unit}


def num(text):
    """A decimal text as the binary64 nearest it (integers stay integers)."""
    value = Decimal(text)
    return int(value) if value == value.to_integral_value() and "." not in text else float(value)


def position(node):
    row = next(r for r in NODES if r[0] == node)
    return tuple(Decimal(v) for v in row[1:4])


def member(tag):
    return next(r for r in MEMBERS if r[0] == tag)


def length(tag):
    _, start, end, _, _ = member(tag)
    return sum((a - b) ** 2 for a, b in zip(position(start), position(end))).sqrt()


def straight_y_reference(tag):
    """Horizontal straights take global +Z; vertical ones global +X (the generator's recorded orientation rule)."""
    _, start, end, _, _ = member(tag)
    a, b = position(start), position(end)
    return {"x": 1.0, "y": 0.0, "z": 0.0} if a[0] == b[0] and a[1] == b[1] else {"x": 0.0, "y": 0.0, "z": 1.0}


def bend_of_arc(tag):
    return next((b for b in BENDS if b[9] == tag), None)


def arc_y_reference(bend):
    """Insert bend at corner's arc y_reference: u_in, the unit direction of its first incident pipe (model order)
    toward the corner (bend_authoring.rs insert_at_corner)."""
    far = position(member(bend[6])[1])  # the incoming straight runs from this node to the corner
    corner = tuple(Decimal(v) for v in bend[1])
    d = [c - f for c, f in zip(corner, far)]
    length = max(abs(x) for x in d)
    assert sum(1 for x in d if x != 0) == 1, "axis-aligned straights"
    return {axis: float(x / length) for axis, x in zip("xyz", d)}


def section_record(tag):
    od, wall, mill, ca, ins, ins_rho, contents = SECTIONS[tag]
    return {
        "outside_diameter": q(od, "mm"), "wall_thickness": q(wall, "mm"), "mill_tolerance": q(mill, "mm"),
        "corrosion_allowance": q(ca, "mm"), "material_density": q(DENSITY, "kg/m^3"),
        "contents_density": q(contents, "kg/m^3"), "insulation_thickness": q(ins, "mm"),
        "insulation_density": q(ins_rho, "kg/m^3"),
    }


def matrix_from_columns(columns):
    return [[float(columns[c][r]) for c in range(3)] for r in range(3)]


IDENTITY3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]


# -- the model --------------------------------------------------------------------------------------------------------
def material():
    points = [{"id": f"point:RS-M1-T{t:03d}", "temperature": q(t, "degC"), "elastic_modulus": q(e, "GPa"),
               "poisson_ratio": q(POISSON, "1"), "thermal_expansion_coefficient": q(ALPHA, "1/K"),
               "provenance": PROVENANCE} for t, e in TEMPERATURE_POINTS]
    return {
        "id": f"material:{MATERIAL}", "label": "RS-M1 invented carbon-steel-like material",
        "constitutive_basis": "homogeneous_isotropic_E_nu_v1",
        "elastic_modulus": q(TEMPERATURE_POINTS[0][1], "GPa"), "poisson_ratio": q(POISSON, "1"),
        "thermal_expansion_coefficient": q(ALPHA, "1/K"), "temperature_points": points,
        "expansion_laws": [{"id": "law:RS-M1-SECANT", "definition": "engineering_secant",
                            "datum_temperature": q(INSTALLATION_C, "degC"),
                            "data": {"kind": "constant", "coefficient": q(ALPHA, "1/K")}, "provenance": PROVENANCE}],
        "provenance": PROVENANCE,
    }


def pipes():
    rows = []
    for tag, start, end, section, carries in MEMBERS:
        bend = bend_of_arc(tag)
        rows.append({
            "id": f"pipe:{tag}", "label": tag + (f" ({carries})" if carries else ""), "from": f"node:{start}",
            "to": f"node:{end}", "material": f"material:{MATERIAL}", "section_ref": f"section:RS-{section}",
            "section": section_record(section),
            "y_reference": arc_y_reference(bend) if bend else straight_y_reference(tag),
            "condition_set_ref": f"condition_set:{CONDITION_SET}", "provenance": PROVENANCE,
        })
    return rows


def components():
    rows = []
    for tag, _corner, radius, k, sif_in, sif_out, _incoming, _outgoing, tangents, arc in BENDS:
        rows.append({
            "id": f"component:{tag}", "label": f"Bend {tag[3:]}", "kind": "bend", "node": f"node:{tangents[0]}",
            "geometry": {"bend_pipe_ref": f"pipe:{arc}", "bend_radius": q(num(radius), "m"),
                         "bend_geometry_source_reference": SOURCE},
            "modifiers": {"flexibility_factor_user_value": q(k, "none"), "sif_in_plane_user_value": q(sif_in, "1"),
                          "sif_out_of_plane_user_value": q(sif_out, "1"), "source_reference": SOURCE},
            "mechanics_interface": {"solver_consumption": "curved_bend_macro_element"},
            "provenance": PROVENANCE,
        })
    tag, node, header, branch, sif_header, sif_branch, angle = TEE
    rows.append({
        "id": f"component:{tag}", "label": f"Tee {tag[3:]}", "kind": "tee", "node": f"node:{node}",
        "geometry": {"branch_header_pipe_ref": f"pipe:{header}", "branch_branch_pipe_ref": f"pipe:{branch}",
                     "branch_run_size": q(TEE_RUN_SIZE_MM, "mm"), "branch_header_size": q(TEE_HEADER_SIZE_MM, "mm"),
                     "branch_connection_angle": q(angle, "deg"), "branch_connection_type": TEE_CONNECTION_TYPE,
                     "branch_reinforcement_reference": TEE_REINFORCEMENT_REFERENCE,
                     "branch_geometry_source_reference": SOURCE},
        "modifiers": {"branch_header_sif_user_value": q(sif_header, "none"),
                      "branch_branch_sif_user_value": q(sif_branch, "none"), "source_reference": SOURCE},
        "provenance": PROVENANCE,
    })
    for tag, kind, pipe, node, weight, offset, scale in RIGID:
        _, start, end, _, _ = member(pipe)
        mid = [(a + b) / 2 for a, b in zip(position(start), position(end))]
        at = position(node)
        cog = [m + Decimal(o) - n for m, o, n in zip(mid, offset, at)]
        end_a, end_b = REDUCER_END_SIZES_MM.get(tag, (SECTIONS[member(pipe)[3]][0],) * 2)
        geometry = {"rigid_pipe_ref": f"pipe:{pipe}",
                         "rigid_body_length": q(float(length(pipe)), "m"),
                         "end_a_size": q(end_a, "mm"),
                         "end_b_size": q(end_b, "mm"),
                         "connection_end_a_reference": f"node:{start} (body end on {pipe})",
                         "connection_end_b_reference": f"node:{end} (body end on {pipe})",
                         "stiffness_behavior_reference": f"rigid body, user stiffness scale {scale} (DEC-045); "
                                                         f"{SOURCE}",
                         "weight": q(weight, "N"),
                         "center_of_gravity": {"x": float(cog[0]), "y": float(cog[1]), "z": float(cog[2]),
                                               "unit": "m"},
                         "rigid_component_source_reference": SOURCE}
        if tag in ECCENTRIC_OFFSET_MM:
            x, y, z = ECCENTRIC_OFFSET_MM[tag]
            geometry["eccentric_offset"] = {"x": x, "y": y, "z": z, "unit": "mm"}
        rows.append({
            "id": f"component:{tag}", "label": f"{kind.capitalize()} {tag[3:]}", "kind": kind, "node": f"node:{node}",
            "geometry": geometry,
            "modifiers": {"stiffness_scaling_user_value": q(scale, "none"), "source_reference": SOURCE},
            "mechanics_interface": {"solver_consumption": "mechanics_geometry_only"},
            "provenance": PROVENANCE,
        })
    j = JOINT
    upper = []
    for r in range(6):
        upper.extend(j["diagonal"][r] if c == r else 0.0 for c in range(r, 6))
    zero = {"x": 0.0, "y": 0.0, "z": 0.0}
    rows.append({
        "id": f"component:{j['tag']}", "label": "Expansion joint EJ1 (tied)", "kind": "expansion_joint",
        "node": f"node:{j['end_j']}",
        "objective_connector": {
            "version": "1.0.0", "motion_basis": "symmetric_midpoint_small_rotation_v1",
            "end_i": {"node_ref": f"node:{j['end_i']}", "initial_node_axes_global": IDENTITY3,
                      "offset_local": {**zero, "unit": "m"}},
            "end_j": {"node_ref": f"node:{j['end_j']}", "initial_node_axes_global": IDENTITY3,
                      "offset_local": {**zero, "unit": "m"}},
            "connector_axes_global": matrix_from_columns(j["axes_columns"]),
            "installed_reference_temperature": q(INSTALLATION_C, "degC"),
            "temperature_applicability": "fixed_installed_parameters_v1",
            "reference_state": "stress_free",
            "q_ref": {"translation": {**zero, "unit": "m"}, "rotation": {**zero, "unit": "rad"}},
            "stiffness": {
                "version": "1.0.0", "representation": "scaled_work_coefficients_v1",
                "translation_scale": q(1.0, "m"), "rotation_scale": q(1.0, "rad"), "coefficient_unit": "N*m",
                "upper_triangle": upper, "coordinate_order": ["tx", "ty", "tz", "rx", "ry", "rz"],
                "provenance": {"source_reference": SOURCE,
                               "measurement_restraints": "invented diagonal work matrix; no measurement",
                               "basis_transform_reference": "none (authored directly in the connector basis)"},
            },
            "topology": {"type": "replaces_span", "span_ref": f"pipe:{j['span']}"},
            "calibration": {"kind": "constant_structural_elasticity_v1", "includes_pressure_dependent_tangent": False,
                            "installed_geometry": "authored model geometry"},
            "hardware": {"kind": "explicit_axial_rods_v1", "rods": [
                {"id": f"rod:{rod}", "law": "bilateral_linear",
                 "offset_i": {"x": q(0.0, "m"), "y": q(num(y), "m"), "z": q(0.0, "m")},
                 "offset_j": {"x": q(0.0, "m"), "y": q(num(y), "m"), "z": q(0.0, "m")},
                 "stiffness": q(j["rod_stiffness"], "N/m"), "reference_extension": q(0.0, "m"),
                 "source_reference": SOURCE} for rod, y in j["rods"]]},
            "pressure_model": {"kind": "constant_effective_area_reference_v1",
                               "effective_area": q(j["effective_area_m2"], "m^2"),
                               "pressure_basis": "internal_differential_zero_external_v1", "source_reference": SOURCE},
            "provenance": {"source_reference": SOURCE, "measurement_restraints": "invented; no measurement",
                           "basis_transform_reference": "none",
                           "validity_statement": "invented test object; no applicability claim"},
        },
        "provenance": PROVENANCE,
    })
    return rows


def supports():
    rows = []
    for tag, node, family, restraints, label in SUPPORTS:
        if tag in PENDING_SUPPORTS:
            continue
        row = {"id": f"support:{tag}", "label": label, "node": f"node:{node}", "family": family,
               "restraints": restraints, "provenance": PROVENANCE}
        if family == "variable_spring_hanger":
            spring = SPRINGS[tag]
            row["hanger"] = {"hanger_type": "variable_spring_hanger",
                             "stiffness": {"dof": "UZ", "value": q(spring["stiffness_N_m"], "N/m")},
                             **{name: q(spring[name], "N") for name in ("installed_load", "cold_load", "hot_load")},
                             "travel_range": q(SPRING_TRAVEL_RANGE_MM, "mm"),
                             "source_reference": SOURCE,
                             "mechanics_consumption": "linear_spring_primitive_user_stiffness"}
        if family == "constant_effort_support":
            row["hanger"] = {"hanger_type": "constant_effort_support", "constant_load": q(CONSTANT_LOAD_N, "N"),
                             "travel_range": q(CONSTANT_EFFORT_TRAVEL_RANGE_MM, "mm"), "source_reference": SOURCE}
        if family == "nonlinear":
            row["nonlinear"] = dict(NONLINEAR[tag])
        rows.append(row)
    return rows


def base_model():
    """Everything but the load cases and combinations: the self-weight generator's input."""
    return {
        "schema_version": MODEL_DOCUMENT_VERSION,
        "document_kind": "openpipestress.product_preview.model",
        "pressure_contract": dict(ROUTE),
        "data_boundary": dict(DATA_BOUNDARY),
        "project": {"id": "project:RS", "name": "Reference system (invented)",
                    "description": "Invented reference system for exit criterion 1 (DEL-09-01), "
                                   "tranche 1; a test object, not a design",
                    "units": {"length": "m", "force": "N", "moment": "N*m", "angle": "rad", "pressure": "Pa",
                              "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "professional_acceptance": "not_provided",
                            "rule_check": "not_performed_user_rule_inputs_missing"},
        "materials": [material()],
        "sections": [{"id": f"section:RS-{tag}", "name": f"RS-{tag}", "section_type": "pipe",
                      "properties": {"outside_diameter": q(od, "mm"), "wall_thickness": q(wall, "mm")},
                      "provenance": PROVENANCE} for tag, (od, wall, *_rest) in SECTIONS.items()],
        "nodes": [{"id": f"node:{tag}", "label": f"{tag} {role}", "position": {"x": num(x), "y": num(y), "z": num(z)},
                   "provenance": PROVENANCE} for tag, x, y, z, role in NODES],
        "condition_sets": [{
            "id": f"condition_set:{CONDITION_SET}", "label": f"{CONDITION_SET} test conditions",
            "conditions": [{"key": TEST_CONDITION_KEY, "label": "Hydrotest: test pressure and test contents",
                            "pressure": q(TEST_PRESSURE_KPA, "kPa"),
                            "contents_density": q(TEST_CONTENTS_KG_M3, "kg/m^3")}],
            "provenance": PROVENANCE}],
        "pipe_segments": pipes(),
        "supports": supports(),
        "components": components(),
        "reference_configurations": [{
            "id": "reference:RS-INSTALLED", "label": "Installed reference (20 degC)",
            "geometry_ref": {"kind": "authored_model_geometry"},
            "member_references": [{"pipe_ref": f"pipe:{tag}",
                                   "basis": {"kind": "temperature_reference",
                                             "installation_temperature": q(INSTALLATION_C, "degC")},
                                   "fit": {"kind": "none"}, "provenance": PROVENANCE} for tag, *_ in MEMBERS],
            "provenance": PROVENANCE}],
        "load_cases": [],
        "combinations": [],
        "diagnostics": [],  # no authored diagnostic; a solve reports its own
    }


def weighted_pipes():
    return [f"pipe:{tag}" for tag, *_ in MEMBERS if tag != REPLACED_SPAN]


def weight_requests():
    return [{"case_id": f"load:{case}", "label": label, "pipe_refs": weighted_pipes(), "gravity": dict(GRAVITY),
             "provenance": f"{PROVENANCE}; W of {case}: self-weight of every member except {REPLACED_SPAN}, "
                           "component weights at their centres of gravity (spec §8.1)"}
            for case, label, _element_basis, _motion in CASES]


def weight_basis(model):
    """Every input the self-weight generator reads, version token excluded (sha256 of sorted-key JSON)."""
    nodes = {n["id"]: n["position"] for n in model["nodes"]}
    basis = {
        "requests": weight_requests(),
        "pipes": [{"id": p["id"], "from": nodes[p["from"]], "to": nodes[p["to"]], "section": p["section"],
                   "section_ref": p.get("section_ref"), "provenance": p["provenance"]}
                  for p in model["pipe_segments"]],
        "sections": model["sections"],
        "components": [{k: c.get(k) for k in ("id", "kind", "node", "geometry", "mechanics_interface", "provenance")}
                       for c in model["components"]],
        "pressure_contract": model["pressure_contract"],
        "project_units": model["project"]["units"],
    }
    return "sha256:" + hashlib.sha256(json.dumps(basis, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def element_states(element_basis):
    """RS-OPE: every member selects its modulus at the operating temperature, RS-P180 included (the MBF lane's
    coverage rule); every member but RS-P180 takes the free-length state at it, and RS-P180 keeps zero eigenstrain
    (spec §5.1). RS-OPE-REF: the same thermal state on the 20 degC point, each member that has an operating
    temperature stating its analysis basis (the reason and the record provenance); RS-P180 takes the 20 degC point with
    no operating temperature and zero eigenstrain. Other cases: the 20 degC point and no thermal state (spec §8.1)."""
    rows = []
    for tag, *_ in MEMBERS:
        hot = element_basis != INSTALLED and tag != REPLACED_SPAN
        row = {"pipe_ref": f"pipe:{tag}"}
        if hot:
            row["operating_temperature"] = q(OPERATING_C, "degC")
        if element_basis == OPERATING:
            row["material_selection"] = {"kind": "temperature_interpolation", "material_ref": f"material:{MATERIAL}",
                                         "temperature": q(OPERATING_C, "degC"), "interpolation": "piecewise_linear",
                                         "extrapolation": "forbidden"}
        else:
            row["material_selection"] = {"kind": "exact_point", "material_ref": f"material:{MATERIAL}",
                                         "point_ref": f"point:RS-M1-T{INSTALLATION_C:03d}"}
        if hot:
            row["thermal_state"] = {"kind": "free_length_state", "expansion_law_ref": "law:RS-M1-SECANT"}
            if element_basis == OPERATING_REFERENCE_MODULUS:
                row["analysis_basis_override"] = {"reason": REFERENCE_MODULUS_REASON, "provenance": PROVENANCE}
        else:
            reason = ("replaced span RS-P180: zero eigenstrain (spec §5.1)" if tag == REPLACED_SPAN
                      else "no temperature in this case")
            row["thermal_state"] = {"kind": "unchanged_reference", "provenance": f"{PROVENANCE}; {reason}"}
        rows.append(row)
    return rows


def load_case(case, label, element_basis, motion, captured):
    record = dict(captured["case_record"])
    test = TEST_CASES.get(case)
    if test:
        record["test_condition"] = dict(test["test_condition"])
        record["condition_use"] = dict(test["condition_use"])
    pressure = test["pressure_kPa"] if test else OPERATING_PRESSURE_KPA
    primitives = captured["primitive_loads"]
    record["primitive_loads"] = primitives
    record["pressure_regions"] = [{
        "id": f"region:{case}-{region}", "member_pipe_ids": [f"pipe:{p}" for p in members],
        **({"member_connector_ids": [f"component:{c}" for c in connectors]} if connectors else {}),
        "pressure_basis": "internal_differential_zero_external_v1", "pressure": q(pressure, "kPa"),
        "terminals": [{"node_ref": f"node:{n}", "closure_transfer": "transfers_to_wall", "provenance": PROVENANCE}
                      for n in terminals],
        "provenance": PROVENANCE} for region, members, connectors, terminals in REGIONS]
    states = []
    for tag, *_ in SUPPORTS:
        if tag in PENDING_SUPPORTS:
            continue
        state = {"support_ref": f"support:{tag}", "participation": {"kind": "active_model_device"}}
        if motion and motion[0] == tag:
            state["boundary_motion"] = [{"dof": dof, "value": q(mm, "mm"), "meaning": "absolute_reference_displacement"}
                                        for dof, mm in motion[1]]
        states.append(state)
    record["analysis_state"] = {
        "contract": "openpipestress.load_reference_state/1.0.0",
        "reference_configuration_ref": "reference:RS-INSTALLED",
        "element_states": element_states(element_basis),
        "support_states": states,
        "load_sources": [{"source_ref": p["id"], "factor": 1.0} for p in primitives],
        "history": {"kind": "independent_equilibrium"},
        "provenance": PROVENANCE,
    }
    return record


def read_capture(model):
    path = HERE / CAPTURE_FILE
    if not path.is_file():
        raise SystemExit(f"{CAPTURE_FILE} is missing: run --capture-self-weight <glue-dir>")
    capture = json.loads(path.read_text(encoding="utf-8"))
    basis = weight_basis(model)
    if capture.get("weight_basis") != basis:
        raise SystemExit(f"{CAPTURE_FILE} is stale: its weight basis {capture.get('weight_basis')} is not the "
                         f"current {basis}; re-run --capture-self-weight <glue-dir>")
    by_case = {entry["request"]["case_id"]: entry for entry in capture["cases"]}
    if sorted(by_case) != sorted(f"load:{case}" for case, *_ in CASES):
        raise SystemExit(f"{CAPTURE_FILE} does not hold exactly the tranche-1 cases")
    return by_case


def model_document():
    model = base_model()
    captured = read_capture(model)
    model["load_cases"] = [load_case(case, label, element_basis, motion, captured[f"load:{case}"])
                           for case, label, element_basis, motion in CASES]
    model["combinations"] = [{"id": f"combination:{tag}", "label": label, "basis": "result_state_subtraction",
                              "minuend_id": f"load:{minuend}", "subtrahend_id": f"load:{subtrahend}",
                              "provenance": PROVENANCE} for tag, label, minuend, subtrahend in COMBINATIONS]
    return model


def relabelled_weight(captured, source, case, label):
    """The captured W of case `source` as W of `case`: each primitive's identity and its recorded request provenance
    name `case`; its payload and mass evidence are the capture's unchanged (the weight requests differ only in the case,
    spec §8.1). The solve's lineage check of applied self-weight judges each one fresh for its case or refuses it."""
    old_prefix = f"load:self-weight:{len('load:' + source)}:load:{source}:"
    new_prefix = f"load:self-weight:{len('load:' + case)}:load:{case}:"
    old_request, new_request = f"; W of {source}: ", f"; W of {case}: "

    def swap(value):
        if isinstance(value, str):
            return value.replace(old_prefix, new_prefix).replace(old_request, new_request)
        if isinstance(value, dict):
            return {key: swap(item) for key, item in value.items()}
        if isinstance(value, list):
            return [swap(item) for item in value]
        return value

    primitives = swap(captured["primitive_loads"])
    if f"load:{source}" in json.dumps(primitives) or old_request in json.dumps(primitives):
        raise SystemExit(f"W of {case}: the relabelled primitives still name {source}")
    record = dict(captured["case_record"])
    record.update({"id": f"load:{case}", "label": label,
                   "provenance": f"{PROVENANCE}; W of {case}: self-weight of every member except {REPLACED_SPAN}, "
                                 "component weights at their centres of gravity (spec §8.1)"})
    return {"case_record": record, "primitive_loads": primitives}


def equivalent_static(case):
    if case == "RS-WIN":
        return {"wind": {"pressure": q(num(WIND["pressure_kPa"]), "kPa"), "shape_factor": q(num(WIND["shape_factor"]), "1"),
                         "direction": WIND["direction"], "exposed_pipe_refs": [f"pipe:{p}" for p in WIND_EXPOSED]},
                "provenance": PROVENANCE}
    factor, value = SEISMIC_FACTORS[case]
    return {"seismic": {"gravity_acceleration": q(num(SEISMIC_GRAVITY), "m/s^2"), factor: q(num(value), "1")},
            "provenance": PROVENANCE}


def full_system_document(elongation=PE.DEFAULT):
    """The specified system with its pending rows (spec §6, §8.1, §8.2), as the module docstring states it."""
    model = model_document()
    supports_by_id = {row["id"]: row for row in model["supports"]}
    fr1v = supports_by_id["support:RS-FR1V"]
    fr1v.update({"label": FULL_SUPPORT_LABELS["RS-FR1V"], "family": "nonlinear", "restraints": [],
                 "nonlinear": dict(FULL_NONLINEAR["RS-FR1V"])})
    node_of = {tag: node for tag, node, *_ in SUPPORTS}
    node_of.update({"RS-FR1": "RS-060", "RS-G1": "RS-120"})
    for after, tag in FULL_SUPPORT_INSERTS:
        record = {"id": f"support:{tag}", "label": FULL_SUPPORT_LABELS[tag], "node": f"node:{node_of[tag]}",
                  "family": "nonlinear", "restraints": [], "nonlinear": json.loads(json.dumps(FULL_NONLINEAR[tag])),
                  "provenance": PROVENANCE}
        at = next(i for i, row in enumerate(model["supports"]) if row["id"] == f"support:{after}") + 1
        model["supports"].insert(at, record)
    captured = read_capture(base_model())
    for case, label, element_basis, motion in FULL_CASES:
        weight = relabelled_weight(captured[f"load:{FULL_WEIGHT_SOURCE}"], FULL_WEIGHT_SOURCE, case, label)
        record = load_case(case, label, element_basis, motion, weight)
        record["equivalent_static"] = equivalent_static(case)
        model["load_cases"].append(record)
    for case in model["load_cases"]:
        states = case["analysis_state"]["support_states"]
        for after, tag in FULL_SUPPORT_INSERTS:
            at = next(i for i, s in enumerate(states) if s["support_ref"] == f"support:{after}") + 1
            states.insert(at, {"support_ref": f"support:{tag}", "participation": {"kind": "active_model_device"}})
    for tag, label, basis, operands in FULL_COMBINATIONS:
        row = {"id": f"combination:{tag}", "label": label, "basis": basis}
        if basis == "result_state_subtraction":
            row.update({"minuend_id": f"load:{operands[0]}", "subtrahend_id": f"load:{operands[1]}"})
        else:
            row["terms"] = [{kind: f"{'load' if kind == 'load_case' else 'combination'}:{ref}", "factor": 1.0}
                            for kind, ref in operands]
        row["provenance"] = PROVENANCE
        model["combinations"].append(row)
    model["project"]["description"] = ("Invented reference system for exit criterion 1 (DEL-09-01), the specified "
                                       "system with its pending rows, generated beside the fixture and not committed; "
                                       "the springs act from zero load; a test object, not a design")
    return PE.apply(model, elongation)


# -- authoring.json ---------------------------------------------------------------------------------------------------
PERSON_FIELDS = {
    "bend": {"modifiers.flexibility_factor_user_value", "modifiers.sif_in_plane_user_value",
             "modifiers.sif_out_of_plane_user_value", "modifiers.source_reference"},
    "tee": {"modifiers.branch_header_sif_user_value", "modifiers.branch_branch_sif_user_value",
            "modifiers.source_reference"},
}
LEAF_KEYS = ({"value", "unit"}, {"x", "y", "z"}, {"x", "y", "z", "unit"})


def leaf_paths(value, prefix=""):
    if isinstance(value, dict) and set(value) not in LEAF_KEYS:
        for key, item in value.items():
            yield from leaf_paths(item, f"{prefix}.{key}" if prefix else key)
    else:
        yield prefix


def authoring(model):
    inputs = []
    collections = ["materials", "sections", "condition_sets", "nodes", "pipe_segments", "components", "supports",
                   "reference_configurations", "load_cases", "combinations"]
    for collection in collections:
        for entity in model[collection]:
            person = PERSON_FIELDS.get(entity.get("kind"), set()) if collection == "components" else set()
            if collection == "load_cases":
                fields = [key for key in entity if key != "id"]
            else:
                fields = [path for path in leaf_paths({k: v for k, v in entity.items() if k != "id"})]
            inputs.append({"collection": collection, "id": entity["id"],
                           "fields": {path: ("person" if path in person else "agent_authorable") for path in fields}})
    for key in ("schema_version", "pressure_contract", "data_boundary", "project", "analysis_status"):
        inputs.append({"collection": "document", "id": key, "fields": {key: "agent_authorable"}})
    bends = []
    for tag, corner, radius, k, sif_in, sif_out, incoming, outgoing, tangents, arc in BENDS:
        inc, out = member(incoming), member(outgoing)
        bends.append({
            "component": f"component:{tag}",
            "corner": {"position": {"x": num(corner[0]), "y": num(corner[1]), "z": num(corner[2])},
                       "node_id_while_drafting": f"node:{tag}-CORNER",
                       "note": "the corner node exists only before the bend is inserted; Insert bend at corner "
                               "removes it (bend_authoring.rs insert_at_corner)"},
            "straight_runs": [{"pipe": f"pipe:{incoming}", "before": [f"node:{inc[1]}", f"node:{tag}-CORNER"],
                               "after": [f"node:{inc[1]}", f"node:{tangents[0]}"]},
                              {"pipe": f"pipe:{outgoing}", "before": [f"node:{tag}-CORNER", f"node:{out[2]}"],
                               "after": [f"node:{tangents[1]}", f"node:{out[2]}"]}],
            "radius": q(num(radius), "m"),
            "creates": {"tangent_nodes": [f"node:{tangents[0]}", f"node:{tangents[1]}"], "arc_pipe": f"pipe:{arc}",
                        "component": f"component:{tag}"},
            "arc_y_reference": arc_y_reference(next(b for b in BENDS if b[0] == tag)),
            "person_inputs": {"flexibility_factor": q(k, "none"), "flexibility_source_reference": SOURCE,
                              "sif_in_plane_user_value": q(sif_in, "1"), "sif_out_of_plane_user_value": q(sif_out, "1"),
                              "sif_source_reference": SOURCE},
            "order": "insert before any support, load, region or reference names the corner or either straight "
                     "(OP-BEND-CORNER-ATTACHMENT-UNSUPPORTED)",
        })
    pending = [{"family": family, "in_tranche_1": state.startswith("in tranche 1"), "state": state, "row_lane": lane,
                "expected_until_then": expected, "entities": LEDGER_ENTITIES.get(family, [])}
               for family, state, lane, expected in LEDGER]
    return {
        "document_kind": "swbpipe.reference_system.authoring",
        "specification": SPEC,
        "model_document": MODEL_FILE,
        "model_document_version": MODEL_DOCUMENT_VERSION,
        "marks": {"person": "entered by the person, with its source: the bend k, the bend SIFs, the tee SIFs and "
                            "their sources (spec §11.3; OP-BEND-FLEXIBILITY-USER-ENTRY-REQUIRED)",
                  "agent_authorable": "every other authored input"},
        "inputs": inputs,
        "pending_inputs": [],
        "self_weight": {"cases": [f"load:{case}" for case, *_ in CASES], "pipe_refs": weighted_pipes(),
                        "gravity": dict(GRAVITY), "generator": "self-weight generator (self_weight.rs), captured in "
                                                              f"{CAPTURE_FILE}", "mark": "agent_authorable"},
        "bends": bends,
        "pending": pending,
    }


# -- key_results.json -------------------------------------------------------------------------------------------------
def key_results():
    return {
        "document_kind": "swbpipe.reference_system.key_results",
        "specification": SPEC,
        "rule": "an expected value enters only from a closed-form reference with an independent generator, an exact "
                "identity or a verified solve, frozen in a reference-system package under validation/references/ with "
                "its basis recorded (spec §1); each expected value here names that record",
        "results": [{"id": rid, "description": description, "cases": cases, "basis": basis, "spec_basis": spec_basis,
                     "expected": EXPECTED.get(rid), **({"check": CHECKS[rid]} if rid in CHECKS else {})}
                    for rid, description, cases, basis, spec_basis in KEY_RESULTS],
    }


# -- writing and checking ---------------------------------------------------------------------------------------------
def dumps(value):
    return json.dumps(value, indent=2, sort_keys=True, ensure_ascii=False, allow_nan=False) + "\n"


def generate(elongation=PE.DEFAULT):
    model = PE.apply(model_document(), elongation)
    return {MODEL_FILE: dumps(model), AUTHORING_FILE: dumps(authoring(model)), KEY_RESULTS_FILE: dumps(key_results())}


def capture_self_weight(glue_dir: Path):
    model = base_model()
    payload = {"glue": str(glue_dir.resolve()), "model": model, "requests": weight_requests()}
    completed = subprocess.run(["node", str(HERE / CAPTURE_DRIVER)], input=json.dumps(payload), capture_output=True,
                               text=True, check=False)
    if completed.returncode != 0:
        raise SystemExit(f"capture failed: {completed.stderr.strip()}")
    outcomes = json.loads(completed.stdout)
    cases = []
    for request, outcome in zip(weight_requests(), outcomes):
        if outcome.get("status") != "ready" or outcome.get("diagnostics"):
            raise SystemExit(f"self-weight generation blocked for {request['case_id']}: {outcome.get('diagnostics')}")
        plan = outcome["plan"]
        if plan.get("warnings"):  # e.g. a component weight not applied: W would not be the spec's (§8.1)
            raise SystemExit(f"self-weight plan for {request['case_id']} has warnings: {plan['warnings']}")
        changes = plan["changes"]
        if changes[0]["change_kind"] != "create_load_case" or any(c["change_kind"] != "create_primitive_load"
                                                                   for c in changes[1:]):
            raise SystemExit("unexpected plan shape")
        cases.append({"request": {**request, "source_model_hash": plan["source_model_hash"]},
                      "scope_label": plan["scope_label"],
                      "case_record": json.loads(changes[0]["after"]),
                      "primitive_loads": [json.loads(c["after"]) for c in changes[1:]]})
    capture = {"document_kind": "swbpipe.reference_system.self_weight_capture",
               "engine": "core/loads/self_weight_wasm generate_self_weight_plan_json (self_weight.rs), wasm32 "
                         "--features wasm, wasm-bindgen --target nodejs",
               "driver": f"fixtures/reference_system/{CAPTURE_DRIVER}",
               "weight_basis": weight_basis(model), "cases": cases}
    (HERE / CAPTURE_FILE).write_text(dumps(capture), encoding="utf-8")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--check", action="store_true", help="compare with the committed files; write nothing")
    parser.add_argument("--capture-self-weight", type=Path, metavar="GLUE_DIR",
                        help="refresh the self-weight capture from the product engine, then write")
    parser.add_argument("--full-system", type=Path, metavar="PATH",
                        help="write the specified system with its pending rows to PATH, and nothing else")
    PE.add_argument(parser)
    args = parser.parse_args(argv)
    if args.capture_self_weight and args.check:
        parser.error("--capture-self-weight writes; it cannot be combined with --check")
    if args.full_system:
        if args.check or args.capture_self_weight:
            parser.error("--full-system writes one document only; it cannot be combined with --check or a capture")
        args.full_system.write_text(dumps(full_system_document(PE.resolve_mode(args.pressure_elongation))),
                                    encoding="utf-8")
        return 0
    if args.capture_self_weight:
        capture_self_weight(args.capture_self_weight)
    outputs = generate(PE.resolve_mode(args.pressure_elongation))
    if args.check:
        differing = [name for name, text in sorted(outputs.items())
                     if not (HERE / name).is_file() or (HERE / name).read_text(encoding="utf-8") != text]
        for name in differing:
            print(f"differs: {name}")
        return 1 if differing else 0
    for name, text in outputs.items():
        (HERE / name).write_text(text, encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
