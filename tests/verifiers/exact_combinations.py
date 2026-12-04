"""The combination pass of pressure-2 (W-16 slice b): an independent test-only verifier.

Mirror of the Rust reader ``core/reporting/result_export/src/exact_combination_evidence.rs``
(DEL-05-02 Design ``exact-combinations.md`` section 6), the only product reader. The direct-case
checks run on a view without the combination rows and the ``exact_combinations`` record
(``direct_view``); this pass then re-derives every combination of the received document from its
record's complete expression, the operand rows and the case evidence, and compares complete
coverage: the published combination rows in order (every field and value bit), the operand
sources and the ``pressure_free_operand_recovery`` witnesses, the gate, the operands' standing,
the missing sources and withheld rows, and the diagnostics that state them. ``model_checks``
binds each record to the captured model (G2) and binds gate 4's input (RT-A3 increment 3: a consuming
constant-effort support) to the model's DEC-049 conditions, each case's applied-load rows the producer's whole rows
for the model's consuming supports (their nodes and acting DOFs included).

Independence: standard-library imports only, and its sibling ``section_basis`` (bit equality).
Its algebra is its own and exact: a linear combination is the exact rational sum of the
represented factors times the operand values (``fractions.Fraction``), rounded once to nearest
by integer division (an exact zero is +0.0); a subtraction is one binary64 difference; a range
envelope selects by mode, ties to the smallest operand id; a recomputed magnitude is the
correctly rounded square root of the exact sum of squares; gate 3's unit factor-sum rule is
decided on the exact rational sum. Internal source consistency only: never producer origin,
solver accuracy or numerical eligibility (combination rows never enter it).

RT-A4 (DEL-05-02 ``absolute-sum-srss-combinations.md`` sections 2-6): absolute sums and SRSS, combination operands
(a combination's own published rows), the records in evaluation order, kappa for gate 3 and the withheld-operand
rule, all re-derived independently in ``combination_graph``.
"""
from __future__ import annotations

from collections.abc import Mapping
from copy import deepcopy
from fractions import Fraction
import math
import sys
from typing import Any

from . import combination_graph as graph
from . import spring_preload
from .section_basis import bit_equal
from .units import to_canonical

STANDING = "derived_from_case_results"
RECOVERY_METHOD = "pressure_free_operand_recovery"
SOURCE_RECOVERY_EXCLUSION = ("excluded: a document with a load combination attempts no retained-source recovery for any of its "
                             "cases, primitive cases included; every case publishes ordinary structural recovery")
MODULUS_BASIS_MIXED = "COMBINATION_MODULUS_BASIS_MIXED"
RESOLVED_STIFFNESS_MIXED = "COMBINATION_RESOLVED_STIFFNESS_MIXED"
INSTALLED_REFERENCE = "COMBINATION_INSTALLED_REFERENCE_REQUIRES_SOLVE"
# Gate 4 (RT-A3 increment 3), after gate 3: PF's reason on EX.
CONSTANT_EFFORT = "CONSTANT_EFFORT_COMBINATION_REQUIRES_SOLVE"
APPLIED_LOAD = "constant_effort_support_applied_load"
DERIVED = "EXACT_COMBINATION_DERIVED_FROM_CASE_RESULTS"
SOURCE_RECOVERY_EXCLUDED = "EXACT_COMBINATION_SOURCE_RECOVERY_EXCLUDED"
SOURCE_MISSING = "LOAD_COMBINATION_SOURCE_RESULT_MISSING"
ROW_WITHHELD = "LOAD_COMBINATION_ROW_WITHHELD"
MAXIMUM_UNAVAILABLE = "COMBINATION_STRESS_MAXIMUM_UNAVAILABLE"
INTENSIFIED_UNAVAILABLE = "COMBINATION_INTENSIFIED_STRESS_UNAVAILABLE"
PREFIX = "diagnostic:exact-combination:"
EXCLUDED_ID = "diagnostic:exact-combination:source-recovery-excluded"
DIAGNOSTIC_SOURCE = "core/product_physics"
# The producer's diagnostic texts (PP `exact_combinations.rs` `append`), re-derived whole.
GATE_MESSAGES = {
    "COMBINATION_MODULUS_BASIS_MIXED": "Combination withheld: its load cases were solved on different modulus bases.",
    "COMBINATION_RESOLVED_STIFFNESS_MIXED": ("Combination withheld: a member's resolved stiffness (its selected E/nu, property-temperature "
                                             "selection, section bases or shear model) differs between its load cases, so superposing their "
                                             "states is not a state of one system."),
    "COMBINATION_INSTALLED_REFERENCE_REQUIRES_SOLVE": ("Combination withheld: a connector or tie rod has a nonzero installed reference, which "
                                                       "superposition counts by the sum of the factors instead of once, and the factors do not "
                                                       "sum to 1 within 64 epsilon."),
    "INSTALLED_REFERENCE_UNSIGNED_COMBINATION_OPERAND": ("Combination withheld: a connector or tie rod has a nonzero installed reference, which "
                                                         "acts in every case state; an absolute sum or SRSS of operands whose fixed-load count "
                                                         "is not exactly 0 would count it once per term with its sign discarded."),
    "CONSTANT_EFFORT_COMBINATION_REQUIRES_SOLVE": "Combination withheld: a constant-effort support would be counted by the sum of factors instead of once.",
    "CONSTANT_EFFORT_UNSIGNED_COMBINATION_OPERAND": ("Combination withheld: a constant-effort support's force acts in every case state; an "
                                                     "absolute sum or SRSS of operands whose fixed-load count is not exactly 0 would count it "
                                                     "once per term with its sign discarded."),
    "CONSTANT_EFFORT_COMBINATION_OPERAND_MIXED": ("Combination withheld: an operand's fixed-load count is undefined, so the number of "
                                                  "times this combination counts a constant-effort support's force cannot be decided."),
}
INSTALLED_REFERENCE_UNSIGNED = "INSTALLED_REFERENCE_UNSIGNED_COMBINATION_OPERAND"
CONSTANT_EFFORT_UNSIGNED = "CONSTANT_EFFORT_UNSIGNED_COMBINATION_OPERAND"
# absolute-sum-srss section 5.1: gate 4 on a mechanics combination naming an operand whose kappa is undefined (PF's code).
CONSTANT_EFFORT_OPERAND_MIXED = "CONSTANT_EFFORT_COMBINATION_OPERAND_MIXED"
NONLINEAR = "NONLINEAR_COMBINATION_REQUIRES_SOLVE"
GATE_MESSAGES[NONLINEAR] = "Combination withheld: the model has nonlinear supports, so superposing case states is not a solved state."
STATE_CODE = "nonlinear_support_active_set_state_code"
DERIVED_TEXT = ("publishes rows derived from case results: they never count towards numerical eligibility, and only the derived row "
                "groups that contract_evidence.combination_certificate establishes carry a stated bound; each operand's standing and "
                "numerical findings are stated in contract_evidence.exact_combinations, and the headlines and stress maxima cover the load "
                "cases only")
MAXIMUM_TEXT = "stress maxima and section stress extremes are not combined; combine the signed stress component rows instead"
INTENSIFIED_TEXT = "intensified measures are never combined (their ranges and combinations follow the owner's rule in T6)"
EXCLUDED_TEXT = ("this exact-route document has load combinations, so retained-source recovery is not attempted for any of its cases, "
                 "primitive cases included; every case publishes ordinary structural recovery")


def _diagnostic(did: str, code: str, severity: str, message: str, combination: str) -> dict:
    return {"id": did, "code": code, "severity": severity, "message": message, "source": DIAGNOSTIC_SOURCE, "affected_refs": [combination]}
RECORD_KEYS = {"combination_id", "basis", "expression", "operands", "gate", "rows", "recoveries", "missing_sources",
               "withheld", "standing", "source_recovery"}
OPERAND_KEYS = {"load_case_id", "modulus_basis_ref", "modulus_basis_temperature", "numerical_quality"}
SEPARATOR = "; section_basis="
BASES = {"mechanics": "explicit_user_linear_combination", "result_state_subtraction": "explicit_user_result_state_subtraction",
         "range_envelope": "explicit_user_range_envelope", "absolute_sum": graph.ABSOLUTE_SUM_BASIS, "srss": graph.SRSS_BASIS}
LINEAR_SIGN = "positive value follows explicit user linear combination of matching source result sign conventions"
SUBTRACTION_SIGN = ("positive value follows explicit user result-state subtraction (minuend minus subtrahend) of matching source "
                    "result sign conventions; a signed difference of solved states, not an equilibrium state")
MODULUS_SIGN = "presence record; each range operand's solve basis is recorded explicitly"
MODES = ("min", "max", "min_abs", "max_abs")
TIE_ROD = "connector_tie_rod_force_v1"
SUPPORT_COMPONENT = "support_reaction_component_v2"
SUPPORT_FORCE = "support_reaction_force_magnitude_v2"
SUPPORT_MOMENT = "support_reaction_moment_magnitude_v2"
SUPPORT_COMPONENTS = ("Fx", "Fy", "Fz", "Mx", "My", "Mz")
DISPLACEMENT = (("global_nodal_displacement_x", "nodal_displacement_x"), ("global_nodal_displacement_y", "nodal_displacement_y"),
                ("global_nodal_displacement_z", "nodal_displacement_z"))
ZERO_AT_NO_PRESSURE = {"pipe_lame_radial_stress_v2", "pipe_lame_hoop_stress_v2", "pipe_toroidal_membrane_hoop_stress_v1",
                       "pipe_toroidal_radial_surface_stress_v1"}
WALL, EFFECTIVE, END_ACTION, MEMBRANE = ("pipe_wall_axial_force_v2", "pipe_effective_axial_force_v2", "pipe_wall_endpoint_action_v2",
                                         "pipe_axial_membrane_stress_v2")
AXIAL_FORCE = "element_local_axial_force"
TIE_ROD_ROW, MISSING_KEY_FIELDS, DIMENSIONLESS = "tie-rod row", "row missing key fields", "dimensionless row"
ALGEBRA_REFUSED, SUPPORT_SOURCE_MISSING = "load-case algebra refused", "source support row missing in an operand case"
MAXIMUM_KINDS = {"pipe_elastic_normal_stress_maximum_v2", "element_local_normal_stress_extreme", "element_local_transverse_shear_stress_maximum"}
INTENSIFIED_KINDS = {"curved_bend_directional_intensified_bending_stress_v1", "curved_bend_directional_intensified_bending_maximum_v1",
                     "branch_intensified_bending_stress_v1"}
UNITS = {"mm", "rad", "N", "N*m", "MPa", "Pa", "m"}
BOUND = Fraction(1, 2 ** 46)


SOURCE_SPRING_PRELOAD_RETIRED_TEXT = ("SOURCE_SPRING_PRELOAD_RETIRED: This result was solved before spring hangers carried "
                                      "their preload and is no longer read. Solve the model again.")
RETIRED_SPRING_PRELOAD_WARNING = "SPRING_HANGER_LOAD_NOT_APPLIED_AS_PRELOAD"
MODEL_SPRING_PRELOAD_TEXT = ("SOURCE_PHYSICS_COMBINATION_MODEL_SPRING_PRELOAD: The model's variable spring hangers differ from those "
                             "this result was solved with. Solve the model again.")


def _solved_before_preload(source: Mapping[str, Any]) -> bool:
    """No spring applied-load row, and the retired warning among the diagnostics (Rust `solved_before_preload`)."""
    no_rows = not any(isinstance(r, Mapping) and r.get("kind") == spring_preload.APPLIED_LOAD for r in _items(source.get("results")))
    retired = any(isinstance(d, Mapping) and d.get("code") == RETIRED_SPRING_PRELOAD_WARNING for d in _items(source.get("diagnostics")))
    return no_rows and retired


def _fail(code: str) -> ValueError:
    return ValueError(f"SOURCE_PHYSICS_COMBINATION_{code}")


def _require(ok: bool, code: str) -> None:
    if not ok:
        raise _fail(code)


def _keys(value: Any, keys: set[str]) -> bool:
    return isinstance(value, Mapping) and set(value) == keys


def _text(value: Any, code: str) -> str:
    _require(isinstance(value, str) and bool(value), code)
    return value


def _items(value: Any) -> list[Any]:
    return value if isinstance(value, list) else []


def identity(parts: list[str]) -> str:
    """Each part length-prefixed by its UTF-8 byte length (Rust ``str::len``)."""
    return "".join(f"{len(part.encode('utf-8'))}:{part}" for part in parts)


def _stable_suffix(value: str) -> str:
    return value.replace(":", "-")


def _is_combination(row: Any) -> bool:
    return isinstance(row, Mapping) and isinstance(row.get("basis_ref"), Mapping) and row["basis_ref"].get("ref_type") == "combination"


def _case_of(row: Any) -> str | None:
    basis = row.get("basis_ref") if isinstance(row, Mapping) else None
    if isinstance(basis, Mapping) and basis.get("ref_type") == "load_case" and isinstance(basis.get("ref_id"), str):
        return basis["ref_id"]
    return None


def present(source: Mapping[str, Any]) -> bool:
    evidence = source.get("contract_evidence")
    return (isinstance(evidence, Mapping) and "exact_combinations" in evidence) or any(_is_combination(r) for r in _items(source.get("results")))


def direct_view(source: Mapping[str, Any]) -> dict[str, Any]:
    evidence = source.get("contract_evidence")
    _require(isinstance(evidence, Mapping) and "exact_combinations" in evidence, "EVIDENCE_MISSING")
    records = evidence["exact_combinations"]
    _require(isinstance(records, list) and bool(records), "EVIDENCE_SHAPE")
    view = deepcopy(dict(source))
    view["contract_evidence"] = {k: v for k, v in view["contract_evidence"].items() if k != "exact_combinations"}
    view["results"] = [r for r in _items(view.get("results")) if not _is_combination(r)]
    return view


# ----------------------------------------------------------------------------- exact arithmetic

def _round(value: Fraction) -> float | None:
    """The rational rounded once to the nearest double (ties to even); +0.0 for zero; None beyond range."""
    if value == 0:
        return 0.0
    try:
        out = value.numerator / value.denominator  # CPython: correctly rounded integer division
    except OverflowError:
        return None
    return out + 0.0 if out == 0 else out


_MAX = Fraction(sys.float_info.max)
# The midpoint between the largest finite double and 2^1024: a root at or above it rounds to +inf.
_OVERFLOW_MIDPOINT = _MAX + Fraction(2) ** 970


def _sqrt_rounded(q: Fraction) -> float:
    """The correctly rounded square root of a nonnegative rational, ties to even, over the whole binary64 range
    (subnormal results included; a root beyond the finite range is +inf, as `correct_norm::norm3`).

    The estimate is formed on the rational scaled by an even power of two into [1, 4), so the float conversion
    neither underflows nor overflows; the exact midpoint comparison then moves it one ulp at a time and must
    establish the rounding, or the derivation fails by name."""
    if q == 0:
        return 0.0
    if q >= _OVERFLOW_MIDPOINT * _OVERFLOW_MIDPOINT:
        return math.inf
    e = q.numerator.bit_length() - q.denominator.bit_length()
    s = e - (e % 2)
    scaled = q / Fraction(2) ** s if s >= 0 else q * Fraction(2) ** -s
    try:
        d = math.ldexp(math.sqrt(float(scaled)), s // 2)
    except OverflowError:
        d = sys.float_info.max
    for _ in range(64):
        up, down = math.nextafter(d, math.inf), math.nextafter(d, 0.0)
        mid_up = _OVERFLOW_MIDPOINT if math.isinf(up) else (Fraction(d) + Fraction(up)) / 2
        mid_down = (Fraction(d) + Fraction(down)) / 2
        if mid_up * mid_up < q or (mid_up * mid_up == q and (struct_bits(up) & 1) == 0):
            d = up
        elif d > 0 and (mid_down * mid_down > q or (mid_down * mid_down == q and (struct_bits(down) & 1) == 0)):
            d = down
        else:
            return d
    raise _fail("MAGNITUDE_ROUNDING_UNESTABLISHED")


def struct_bits(x: float) -> int:
    import struct
    return struct.unpack(">Q", struct.pack(">d", x))[0]


def norm3(x: float, y: float, z: float) -> float:
    return _sqrt_rounded(Fraction(x) ** 2 + Fraction(y) ** 2 + Fraction(z) ** 2)


def unit_factor_sum(factors: list[float]) -> bool:
    if not all(isinstance(f, (int, float)) and math.isfinite(f) for f in factors):
        return False
    return abs(sum((Fraction(f) for f in factors), Fraction(0)) - 1) <= BOUND


class Expression:
    def __init__(self, basis: str, value: Any, cases: set[str] | frozenset[str] = frozenset()):
        self.basis = basis
        if basis in graph.TERM_BASES:
            _require(_keys(value, {"terms"}) and isinstance(value["terms"], list) and value["terms"], "EXPRESSION_SHAPE")
            self.terms = []
            for term in value["terms"]:
                parsed = graph.evidence_term(term)
                if parsed is None:
                    factor = term.get("factor") if isinstance(term, Mapping) else None
                    raise _fail("EXPRESSION_FACTOR" if type(factor) is float and not math.isfinite(factor) else "EXPRESSION_SHAPE")
                _require(all(o != parsed[0] for o, _ in self.terms), "EXPRESSION_DUPLICATE")
                self.terms.append(parsed)
            self.operands = [o for o, _ in self.terms]
            self.factors = [f for _, f in self.terms]
        elif basis == "result_state_subtraction":
            _require(_keys(value, {"minuend_id", "subtrahend_id"}), "EXPRESSION_SHAPE")
            m, s = _text(value["minuend_id"], "EXPRESSION_SHAPE"), _text(value["subtrahend_id"], "EXPRESSION_SHAPE")
            _require(m != s, "EXPRESSION_DUPLICATE")
            self.operands = [graph.resolve(m, cases), graph.resolve(s, cases)]
            self.authored = [m, s]
            self.factors = []
        elif basis == "range_envelope":
            _require(_keys(value, {"operand_ids", "mode"}) and isinstance(value["operand_ids"], list), "EXPRESSION_SHAPE")
            authored: list[str] = []
            for item in value["operand_ids"]:
                item = _text(item, "EXPRESSION_SHAPE")
                _require(item not in authored, "EXPRESSION_DUPLICATE")
                authored.append(item)
            _require(bool(authored), "EXPRESSION_SHAPE")
            _require(value["mode"] in MODES, "EXPRESSION_MODE")
            self.mode = value["mode"]
            self.authored = authored
            self.operands = [graph.resolve(i, cases) for i in sorted(authored)]
            self.factors = []
        else:
            raise _fail("BASIS")
        # Decision OQ-1's admission in a model with nonlinear supports (set by the pass).
        self.oq1 = False

    @property
    def range(self) -> bool:
        return self.basis == "range_envelope"

    def sign(self, solved_state_plus_increments: bool = False) -> str:
        if self.basis == "mechanics":
            return graph.SOLVED_STATE_PLUS_INCREMENTS_SIGN if solved_state_plus_increments else LINEAR_SIGN
        if self.basis == "absolute_sum":
            return graph.ABSOLUTE_SUM_SIGN
        if self.basis == "srss":
            return graph.SRSS_SIGN
        if self.basis == "result_state_subtraction":
            return SUBTRACTION_SIGN
        return (f"value is the {self.mode} mode-selected source result across explicit user range-envelope operands and keeps that "
                "source result sign convention")

    def evaluate(self, values: list[float]) -> float | None:
        if self.basis == "mechanics":
            return _round(sum((Fraction(f) * Fraction(v) for f, v in zip(self.factors, values)), Fraction(0)))
        if self.basis in ("absolute_sum", "srss"):
            return graph.unsigned_value(self.basis == "srss", self.factors, values)
        if self.basis == "result_state_subtraction":
            return values[0] - values[1]
        best = values[0]
        for value in values[1:]:
            better = {"min": value < best, "max": value > best, "min_abs": abs(value) < abs(best),
                      "max_abs": abs(value) > abs(best)}[self.mode]
            if better:
                best = value
        return best


# ----------------------------------------------------------------------------- keys and facts

def key_of(row: Mapping[str, Any]) -> tuple | None:
    metadata = row.get("metadata")
    # A magnitude is keyed by kind, unit and node: a load case's row carries no metadata, and an unsigned or nested
    # combination's states only its derivation (absolute-sum-srss section 4).
    if row.get("kind") == "displacement_magnitude":
        location = component = frame = section = ""
    elif isinstance(metadata, Mapping):
        basis = metadata.get("basis")
        fields = [metadata.get("location"), metadata.get("component"), metadata.get("coordinate_system")]
        if not isinstance(basis, str) or not all(isinstance(f, str) for f in fields):
            return None
        section = basis.split(SEPARATOR, 1)[1] if SEPARATOR in basis else ""
        location, component, frame = fields
    else:
        return None
    if not all(isinstance(row.get(k), str) for k in ("kind", "unit", "entity_ref")):
        return None
    return (row["kind"], row["unit"], row["entity_ref"], location, component, frame, section)


def combined_id(combination: str, key: tuple) -> str:
    return "result:combination:" + identity([combination, *key])


def _case_rows(results: list[Any], operand: tuple[str, str]) -> tuple[dict, list]:
    by_key: dict = {}
    order = [r for r in results if graph.owns(operand, r)]
    for row in order:
        key = key_of(row)
        if key is not None:
            by_key.setdefault(key, []).append(row)
    return by_key, order


def _case_facts(evidence: Mapping[str, Any], case: str) -> dict[str, Any]:
    exact = next((c for c in _items(evidence.get("exact_cases")) if isinstance(c, Mapping) and c.get("load_case_id") == case), None)

    def indexed(key):
        return [(item["pipe_id"], item) for item in _items(exact.get(key) if exact else None) if isinstance(item, Mapping) and isinstance(item.get("pipe_id"), str)]
    materials, sections = indexed("pipe_materials"), indexed("pipe_sections")
    members: list[str] = []
    for pipe, _ in materials + sections:
        if pipe not in members:
            members.append(pipe)
    region_members = {m for r in _items(evidence.get("pressure")) if isinstance(r, Mapping) and r.get("load_case_id") == case
                      for m in _items(r.get("member_pipe_ids")) if isinstance(m, str)}
    record = next((r for r in _items(evidence.get("load_reference_states")) if isinstance(r, Mapping) and r.get("load_case_id") == case), None)
    states = {m["pipe_id"]: m for m in _items(record.get("members") if record else None) if isinstance(m, Mapping) and isinstance(m.get("pipe_id"), str)}
    return {"sections": dict(sections), "materials": dict(materials), "material_basis": exact.get("material_basis") if exact else None,
            "regions": region_members, "states": states, "members": members}


def _value_eq(a: Any, b: Any) -> bool:
    """Structural equality with numbers compared as binary64 values (the producer's gate equality)."""
    numbers = (int, float)
    if type(a) in numbers and type(b) in numbers and not isinstance(a, bool) and not isinstance(b, bool):
        return float(a) == float(b)
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(_value_eq(x, y) for x, y in zip(a, b))
    if isinstance(a, Mapping) and isinstance(b, Mapping):
        return a.keys() == b.keys() and all(_value_eq(a[k], b[k]) for k in a)
    return type(a) is type(b) and a == b


def _stiffness(facts: Mapping[str, Any], pipe: str) -> dict[str, Any]:
    material = facts["materials"].get(pipe) or {}
    state = facts["states"].get(pipe)
    return {"E": material.get("E_pa"), "nu": material.get("nu"), "G": material.get("G_pa"), "material": material.get("material_id"),
            "constitutive": material.get("constitutive_basis"), "selection": material.get("material_selection_kind"),
            "case_basis": facts["material_basis"],
            "state": None if state is None else [state.get(k) for k in ("material_selection_kind", "material_selection_temperature_k",
                                                                         "interpolation_fraction", "selected_E_pa", "selected_nu")],
            "section": facts["sections"].get(pipe)}


def _installed_reference(connector: Any) -> bool:
    for record in _items(connector):
        if not isinstance(record, Mapping):
            continue
        if any(type(v) in (int, float) and v != 0 for v in _items(record.get("q_ref"))):
            return True
        if any(isinstance(rod, Mapping) and type(rod.get("reference_extension_m")) in (int, float) and rod["reference_extension_m"] != 0
               for rod in _items(record.get("tie_rods"))):
            return True
    return False


def _modulus_key(operand: Mapping[str, Any]) -> str | None:
    reference, temperature = operand["modulus_basis_ref"], operand["modulus_basis_temperature"]
    if reference is None and temperature is None:
        return None
    if temperature is None:
        return "exact:" + _text(reference, "OPERAND_SHAPE")
    _require(reference is None and _keys(temperature, {"value", "unit"}), "OPERAND_SHAPE")
    _text(temperature["unit"], "OPERAND_SHAPE")
    value = temperature["value"]
    _require(type(value) in (int, float) and math.isfinite(value), "OPERAND_SHAPE")
    return f"temperature_kelvin_bits:{struct_bits(float(value)):016x}"


# The characters Rust's `str::trim` removes (Unicode White_Space, Rust `char::is_whitespace`); Python's `str.strip()`
# also removes U+001C-U+001F, which Rust keeps. Transcribed from `source_blocks.py` (this module imports no sibling
# but `section_basis` and `units`).
_RUST_WHITESPACE = frozenset(map(chr, [*range(0x09, 0x0E), 0x20, 0x85, 0xA0, 0x1680, *range(0x2000, 0x200B),
                                       0x2028, 0x2029, 0x202F, 0x205F, 0x3000]))
_TRANSLATIONAL = {"UX", "Ux", "ux", "UY", "Uy", "uy", "UZ", "Uz", "uz"}
_ROTATIONAL = {"RX", "Rx", "rx", "RY", "Ry", "ry", "RZ", "Rz", "rz"}


def _rust_trim(value: str) -> str:
    start, end = 0, len(value)
    while start < end and value[start] in _RUST_WHITESPACE:
        start += 1
    while end > start and value[end - 1] in _RUST_WHITESPACE:
        end -= 1
    return value[start:end]


def _constant_effort_support(support: Mapping[str, Any]) -> bool:
    """The solver's `is_constant_effort_support`: the trimmed explicit `hanger.hanger_type` when non-empty, otherwise
    the trimmed family, is `constant_effort_support`."""
    hanger = support.get("hanger")
    explicit = hanger.get("hanger_type") if isinstance(hanger, Mapping) else None
    reading = _rust_trim(explicit) if isinstance(explicit, str) else ""
    if not reading:
        family = support.get("family")
        reading = _rust_trim(family) if isinstance(family, str) else None
    return reading == "constant_effort_support"


# The producer's applied-load sign convention (PP `CONSTANT_EFFORT_APPLIED_SIGN_CONVENTION`), re-derived whole.
APPLIED_LOAD_SIGN_CONVENTION = (
    "positive value is the user-entered constant support force applied along the positive axis of the single declared "
    "translational restraint DOF in every solved load case; the ideal constant-effort element contributes zero stiffness "
    "and adds no solve restraint row; no gravity coupling, catalog/default value, or inferred direction is supplied")
# A directed support's (PP `CONSTANT_EFFORT_DIRECTED_APPLIED_SIGN_CONVENTION`), re-derived whole.
DIRECTED_APPLIED_LOAD_SIGN_CONVENTION = (
    "positive value is the user-entered constant support force applied along its record's direction, the direction in "
    "which it pushes the pipe, in every solved load case; the ideal constant-effort element contributes zero stiffness "
    "and adds no solve restraint row; no gravity coupling, catalog/default value, or inferred direction is supplied")
_ACTING_DOF = {"UX": "UX", "Ux": "UX", "ux": "UX", "UY": "UY", "Uy": "UY", "uy": "UY", "UZ": "UZ", "Uz": "UZ", "uz": "UZ"}


def _hanger_reference(hanger: Mapping[str, Any], field: str, missing: str) -> str | None:
    """The producer's hanger reference as the applied-load row states it: entered text verbatim, or its stated absence
    when missing or blank (Rust `trim`)."""
    value = hanger.get(field)
    if value is None:
        return missing
    if not isinstance(value, str):
        return None
    return missing if not _rust_trim(value) else value


def consuming_constant_effort(model: Mapping[str, Any]) -> list[dict[str, Any]]:
    """Gate 4's model condition (DEC-049), as the producer's `classify_constant_effort_consumption` reads its
    normalized model: a constant-effort support with no `nonlinear` field whose `hanger.constant_load` normalizes to a
    finite positive force, whose every declared restraint is a frame DOF with exactly one translational entry, and whose
    node is a model node. Each consuming support resolved, in model order: its id, node, normalized acting DOF, force in
    newtons and hanger references as the applied-load row states them."""
    nodes = {n.get("id") for n in _items(model.get("nodes")) if isinstance(n, Mapping)}
    consuming = []
    for support in _items(model.get("supports")):
        if not isinstance(support, Mapping) or not _constant_effort_support(support) or support.get("nonlinear") is not None:
            continue
        hanger = support.get("hanger")
        load = hanger.get("constant_load") if isinstance(hanger, Mapping) else None
        if not isinstance(load, Mapping):
            continue
        try:
            force = to_canonical(load.get("value"), load.get("unit"), "force")
        except (ValueError, TypeError, AttributeError):
            continue
        if not (math.isfinite(force) and force > 0):
            continue
        dofs = _items(support.get("restraints"))
        if not all(isinstance(d, str) and (d in _TRANSLATIONAL or d in _ROTATIONAL) for d in dofs):
            continue
        acting = [_ACTING_DOF[d] for d in dofs if d in _TRANSLATIONAL]
        node = support.get("node")
        if len(acting) != 1 or not isinstance(node, str) or node not in nodes or not isinstance(support.get("id"), str):
            continue
        references = [_hanger_reference(hanger, field, f"{field}_missing")
                      for field in ("source_reference", "manufacturer_reference", "load_side_review_reference")]
        if any(r is None for r in references):
            continue
        # DEL-04-03 REQ-014: an exactly axis-aligned direction sets the record's DOF to its axis, as the
        # producer's lowering does; a direction makes the record directed.
        directed, axis = spring_preload.record_direction(support)
        consuming.append({"id": support["id"], "node": node, "dof": axis or acting[0], "force": force, "source": references[0],
                          "manufacturer": references[1], "load_side_review": references[2], "directed": directed})
    return consuming


def applied_load_row(support: Mapping[str, Any], case: str, position: int) -> dict[str, Any]:
    """The producer's applied-load row for a consuming support in the solved case at `position` of `exact_cases` (PP
    `append_constant_effort_support_results`): every field, the id the first case keeps and every later case qualifies
    under `result:loadcase:{case}:` (`qualified_load_case_result_id`)."""
    tail = f"constant-effort-support:{_stable_suffix(support['id'])}:applied-load"
    return {
        "id": f"result:{tail}" if position == 0 else f"result:loadcase:{_stable_suffix(case)}:{tail}",
        "kind": APPLIED_LOAD,
        "value": support["force"],
        "unit": "N",
        "entity_ref": support["id"],
        "basis_ref": {"ref_type": "load_case", "ref_id": case},
        "metadata": {
            "component": APPLIED_LOAD,
            "coordinate_system": "global",
            "location": (f"{support['node']}:direction applied load" if support["directed"]
                         else f"{support['node']}:{support['dof']} applied load"),
            "basis": ((f"support_family=constant_effort_support;consumed_direction=record_direction;source={support['source']};"
                       if support["directed"] else
                       f"support_family=constant_effort_support;consumed_dof={support['dof']};source={support['source']};")
                      + f"manufacturer={support['manufacturer']};load_side_review={support['load_side_review']};"
                      "mechanics_consumption=assembled_solve;dec_ref=DEC-049"),
            "sign_convention": DIRECTED_APPLIED_LOAD_SIGN_CONVENTION if support["directed"] else APPLIED_LOAD_SIGN_CONVENTION,
        },
    }


# The producer's applied-load sign convention for a variable spring (PP `spring_preload::APPLIED_SIGN_CONVENTION`),
# re-derived whole.
SPRING_APPLIED_SIGN_CONVENTION = (
    "positive value is the user-entered cold load of the variable spring hanger, applied as a constant force on the pipe "
    "along the positive axis of its translational stiffness DOF in this load case; the spring keeps its entered rate, and its "
    "published support force is this cold load minus the rate times the displacement relative to its base; no catalog "
    "or default value is supplied")
# A directed spring's (PP `spring_preload::DIRECTED_APPLIED_SIGN_CONVENTION`), re-derived whole.
SPRING_DIRECTED_APPLIED_SIGN_CONVENTION = (
    "positive value is the user-entered cold load of the variable spring hanger, applied as a constant force on the pipe "
    "along its record's direction, the direction in which it pushes the pipe, in this load case; the spring keeps its "
    "entered rate along that direction, and its published support force, along that direction, is this cold load minus "
    "the rate times the displacement along that direction relative to its base; no catalog or default value is supplied")


def _normalized_force(cold: Mapping[str, Any]) -> float | None:
    try:
        return to_canonical(cold.get("value"), cold.get("unit"), "force")
    except (ValueError, TypeError, AttributeError):
        return None


def applying_springs(model: Mapping[str, Any]) -> list[dict[str, Any]]:
    """The model's applying springs (``spring_preload.applying``, the cold load normalized to newtons as a
    constant-effort force is), in model order, with their hanger references as the applied-load row states them; a
    reference that is neither text nor absent is refused."""
    supports = {s.get("id"): s for s in _items(model.get("supports")) if isinstance(s, Mapping)}
    out = []
    for spring in spring_preload.applying(model, _normalized_force):
        hanger = supports[spring["id"]].get("hanger")
        references = [_hanger_reference(hanger, field, f"{field}_missing")
                      for field in ("source_reference", "manufacturer_reference", "load_side_review_reference")]
        _require(all(r is not None for r in references), "MODEL_SPRING_PRELOAD")
        out.append({**spring, "source": references[0], "manufacturer": references[1], "load_side_review": references[2]})
    return out


def spring_applied_load_row(spring: Mapping[str, Any], case: str, position: int) -> dict[str, Any]:
    """The producer's applied-load row for an applying spring in the solved case at `position` (PP
    `spring_preload::append_results`): every field, the first case's id kept and every later case's qualified."""
    tail = f"spring-hanger:{_stable_suffix(spring['id'])}:applied-load"
    return {
        "id": f"result:{tail}" if position == 0 else f"result:loadcase:{_stable_suffix(case)}:{tail}",
        "kind": spring_preload.APPLIED_LOAD,
        "value": spring["force"],
        "unit": "N",
        "entity_ref": spring["id"],
        "basis_ref": {"ref_type": "load_case", "ref_id": case},
        "metadata": {
            "component": spring_preload.APPLIED_LOAD,
            "coordinate_system": "global",
            "location": (f"{spring['node']}:direction applied load" if spring["directed"]
                         else f"{spring['node']}:{spring['dof']} applied load"),
            "basis": ((f"support_family=variable_spring_hanger;consumed_direction=record_direction;source={spring['source']};"
                       if spring["directed"] else
                       f"support_family=variable_spring_hanger;consumed_dof={spring['dof']};source={spring['source']};")
                      + f"manufacturer={spring['manufacturer']};load_side_review={spring['load_side_review']};"
                      "mechanics_consumption=assembled_solve_cold_load;dec_ref=DEC-049"),
            "sign_convention": SPRING_DIRECTED_APPLIED_SIGN_CONVENTION if spring["directed"] else SPRING_APPLIED_SIGN_CONVENTION,
        },
    }


def _gate(cid: str, expression: Expression, g: "graph.Graph", modulus: dict, withheld: list[tuple[str, str]],
          evidence: Mapping[str, Any], nonlinear: bool = False,
          constant_effort: bool = False, springs: bool = False) -> tuple[str, str, list[str]] | None:
    """The gates (section 4; absolute-sum-srss section 5): a withheld operand combination; then, for the term bases,
    gates 1 and 2 over every load case the combination reaches, and gates 3 and 4 on kappa."""
    named: list[tuple[str, str]] = []
    for kind, oid in expression.operands:
        code = next((c for w, c in withheld if w == oid), None) if kind == "combination" else None
        if code is not None and all(n != oid for n, _ in named):
            named.append((oid, code))
    if named:
        return graph.OPERAND_WITHHELD, graph.operand_withheld_message(named), [cid, *[n for n, _ in named]]
    if expression.basis not in graph.TERM_BASES:
        return None
    # absolute-sum-srss section 5.2: with nonlinear supports, a mechanics combination outside decision OQ-1 is withheld.
    if expression.basis == "mechanics" and nonlinear and not g.solved_state_plus_increments(expression.terms):
        return NONLINEAR, GATE_MESSAGES[NONLINEAR], [cid]
    reached = g.reached[cid]
    _require(all(case in modulus for case in reached), "OPERAND_UNRESOLVED")
    gated = lambda code: (code, GATE_MESSAGES[code], [cid])  # noqa: E731
    if len({modulus[case] for case in reached}) > 1:
        return gated(MODULUS_BASIS_MIXED)
    facts = [_case_facts(evidence, case) for case in reached]
    members: list[str] = []
    for f in facts:
        for pipe in f["members"]:
            if pipe not in members:
                members.append(pipe)
    for pipe in members:
        first = _stiffness(facts[0], pipe)
        if any(not _value_eq(_stiffness(f, pipe), first) for f in facts[1:]):
            return gated(RESOLVED_STIFFNESS_MIXED)
    # Gates 3 and 4 (absolute-sum-srss section 5.1): one kappa rule per fixed-load source, each under its own codes,
    # gate 3 first where both sources hold.
    # Gate 3 names an undefined mechanics operand under its own code (section 10); gate 4, as on PF, as
    # CONSTANT_EFFORT_COMBINATION_OPERAND_MIXED.
    def fixed_load_withholding() -> str | None:
        kappas = [g.kappa_of(o) for o in expression.operands]
        if expression.basis == "mechanics":
            return graph.mechanics_gate(g.kappa[cid], kappas)
        return "unsigned" if graph.unsigned_gate(kappas) else None
    mechanics = expression.basis == "mechanics"
    if _installed_reference(evidence.get("connector")) and fixed_load_withholding() is not None:
        return gated(INSTALLED_REFERENCE if mechanics else INSTALLED_REFERENCE_UNSIGNED)
    # DEL-04-11 REQ-014: a variable spring's cold load is gate 4's other fixed-load source; the text names the
    # actual source (PP `spring_preload::fixed_load_gate_message`).
    if (constant_effort or springs) and (withholding := fixed_load_withholding()) is not None:
        code = {"unit": CONSTANT_EFFORT, "operand": CONSTANT_EFFORT_OPERAND_MIXED, "unsigned": CONSTANT_EFFORT_UNSIGNED}[withholding]
        return code, spring_preload.fixed_load_gate_message(code, constant_effort, springs, GATE_MESSAGES[code]), [cid]
    return None


# ----------------------------------------------------------------------------- derivation

def _recover(key: tuple, case: str, by_key: dict, facts: Mapping[str, Any]) -> tuple[float, dict] | None:
    kind, _, pipe, location, component, _, section = key
    if pipe not in facts["sections"] or pipe in facts["regions"]:
        return None

    def witness(source, sign, area, value):
        return {"load_case_id": case, "pipe_id": pipe, "kind": kind, "component": component, "location": location,
                "section_basis": section or None, "method": RECOVERY_METHOD,
                "source_result_id": source["id"] if source is not None else None, "sign": sign, "area_m2": area,
                "rounding": "one_binary64_division" if area is not None else "none", "value": value}
    if kind in ZERO_AT_NO_PRESSURE:
        return 0.0, witness(None, "none", None, 0.0)
    found = by_key.get((AXIAL_FORCE, "N", pipe, location, "axial_force", "element_local", ""))
    if kind not in (END_ACTION, WALL, EFFECTIVE, MEMBRANE) or not found or len(found) != 1:
        return None
    source = found[0]
    value = float(source["value"])
    if kind == END_ACTION:
        return value, witness(source, "unchanged", None, value)
    # 0 - N, as the producer negates: a negated zero is +0.0.
    n, sign = (0.0 - value, "negated") if location == "end_i" else (value, "unchanged")
    if kind == MEMBRANE:
        leaf = facts["sections"][pipe].get(section) if isinstance(facts["sections"][pipe], Mapping) else None
        area = leaf.get("As_m2") if isinstance(leaf, Mapping) else None
        if type(area) not in (int, float):
            return None
        area = float(area)
        value = n / area
        return value, witness(source, sign, area, value)
    return n, witness(source, sign, None, n)


def _combined_row(combination: str, expression: Expression, template: Mapping[str, Any], key: tuple, value: float, refs: list[str]) -> dict:
    row = deepcopy(dict(template))
    row["id"] = combined_id(combination, key)
    row["value"] = value
    row["basis_ref"] = {"ref_type": "combination", "ref_id": combination}
    if refs:
        row["source_result_refs"] = list(refs)
    else:
        row.pop("source_result_refs", None)
    if isinstance(row.get("metadata"), Mapping):
        row["metadata"] = dict(row["metadata"])
        if not key[6]:
            row["metadata"]["basis"] = BASES[expression.basis]
        row["metadata"]["sign_convention"] = expression.sign(expression.oq1)
    return row


def _derive(combination: str, expression: Expression, results: list[Any], evidence: Mapping[str, Any],
            linear: list[str], recomputed: list[str]) -> dict[str, list]:
    operands = expression.operands
    cases = [_case_rows(results, o) for o in operands]
    # Only a load case's pressure-family value is recovered; a combination operand publishes every row it forms.
    facts = [_case_facts(evidence, o[1]) if o[0] == "case" else None for o in operands]
    built: dict[str, list] = {"rows": [], "row_evidence": [], "recoveries": [], "missing": [], "withheld": []}

    def withhold(name: str, reason: str) -> None:
        if not any(w["name"] == name for w in built["withheld"]):
            built["withheld"].append({"name": name, "reason": reason})
    support = {SUPPORT_COMPONENT, SUPPORT_FORCE, SUPPORT_MOMENT}
    order: list[tuple] = []
    seen: set = set()
    for _, rows in cases:
        for row in rows:
            kind = row.get("kind")
            if kind not in linear and kind not in recomputed or kind in support:
                continue
            key = key_of(row)
            if key is None:
                withhold(row["id"], MISSING_KEY_FIELDS)
                continue
            if key not in seen:
                seen.add(key)
                order.append((key, row))
    outcomes: dict = {}
    for key, template in order:
        if key[0] in recomputed and not expression.range:
            continue
        several = next((found for by_key, _ in cases if len(found := by_key.get(key, [])) > 1), None)
        if several is not None:
            reason = TIE_ROD_ROW if key[0] == TIE_ROD else MISSING_KEY_FIELDS
            for row in several:
                withhold(row["id"], reason)
            outcomes[key] = ("withheld",)
            continue
        if key[0] == TIE_ROD:
            withhold(template["id"], TIE_ROD_ROW)
            outcomes[key] = ("withheld",)
            continue
        sources, refs, values, missing, witnesses = [], [], [], [], []
        for (by_key, _), fact, operand in zip(cases, facts, operands):
            case = operand[1]
            found = by_key.get(key)
            if found:
                values.append(float(found[0]["value"]))
                sources.append(graph.row_source(operand, found[0]["id"]))
                refs.append(found[0]["id"])
                continue
            recovered = _recover(key, case, by_key, fact) if fact is not None else None
            if recovered is None:
                missing.append(case)
                continue
            value, witness = recovered
            values.append(value)
            sources.append({"load_case_id": case, "recovery_index": len(built["recoveries"]) + len(witnesses)})
            if witness["source_result_id"] is not None:
                refs.append(witness["source_result_id"])
            witnesses.append(witness)
        if missing:
            outcomes[key] = ("missing", missing)
            continue
        if key[1] not in UNITS:
            withhold(template["id"], DIMENSIONLESS)
            outcomes[key] = ("withheld",)
            continue
        value = expression.evaluate(values)
        if value is None:
            withhold(template["id"], ALGEBRA_REFUSED)
            outcomes[key] = ("withheld",)
            continue
        built["recoveries"].extend(witnesses)
        outcomes[key] = ("row", value, sources, refs)
    for key, template in order:
        if key[0] in recomputed and not expression.range:
            components = [(kind, key[1], key[2], "node", component, "global", "") for kind, component in DISPLACEMENT]
            vector, missing, refused = [0.0, 0.0, 0.0], [], False
            for slot, component in enumerate(components):
                outcome = outcomes.get(component)
                if outcome is not None and outcome[0] == "row":
                    vector[slot] = outcome[1]
                elif outcome is not None and outcome[0] == "withheld":
                    refused = True
                else:
                    for case in (outcome[1] if outcome is not None else [o[1] for o in operands]):
                        if case not in missing:
                            missing.append(case)
            if missing:
                built["missing"].append({"source_result_id": template["id"], "missing_load_case_ids": missing})
                continue
            if refused:
                withhold(template["id"], ALGEBRA_REFUSED)
                continue
            value = norm3(*vector)
            # An unsigned magnitude outside the binary64 range is refused, never an infinity.
            if expression.basis in ("absolute_sum", "srss") and not math.isfinite(value):
                withhold(template["id"], ALGEBRA_REFUSED)
                continue
            row = _combined_row(combination, expression, template, key, value, [combined_id(combination, c) for c in components])
            built["row_evidence"].append({"result_id": row["id"], "sources": []})
            built["rows"].append(row)
            continue
        outcome = outcomes.pop(key, None)
        if outcome is None or outcome[0] == "withheld":
            continue
        if outcome[0] == "missing":
            built["missing"].append({"source_result_id": template["id"], "missing_load_case_ids": outcome[1]})
            continue
        _, value, sources, refs = outcome
        row = _combined_row(combination, expression, template, key, value, refs)
        built["row_evidence"].append({"result_id": row["id"], "sources": sources})
        built["rows"].append(row)
    supports: list[str] = []
    for _, rows in cases:
        for row in rows:
            if row.get("kind") == SUPPORT_COMPONENT and (row.get("metadata") or {}).get("component") == "Fx" and isinstance(row.get("entity_ref"), str):
                if row["entity_ref"] not in supports:
                    supports.append(row["entity_ref"])
    for entity in supports:
        def find(index, kind, component):
            return next((r for r in cases[index][1] if r.get("kind") == kind and r.get("entity_ref") == entity
                         and (r.get("metadata") or {}).get("component") == component), None)
        try:
            group = _support_group(combination, expression, operands, find)
        except _Withheld as reason:
            withhold(f"support-action:{len(entity.encode('utf-8'))}:{entity}", str(reason))
            continue
        for row, row_evidence in group:
            built["rows"].append(row)
            built["row_evidence"].append(row_evidence)
    # A magnitude row of an unsigned or nested combination states its derivation; a flat combination's keeps none.
    if expression.basis in ("absolute_sum", "srss") or any(o[0] == "combination" for o in operands):
        for row in built["rows"]:
            if row.get("kind") == "displacement_magnitude":
                row["metadata"] = graph.derived_magnitude_metadata(BASES[expression.basis], expression.sign(expression.oq1))
    return built


class _Withheld(Exception):
    pass


def _support_group(combination, expression, operands, find):
    out, combined, component_ids = [], [0.0] * 6, []
    for slot, component in enumerate(SUPPORT_COMPONENTS):
        sources = [find(i, SUPPORT_COMPONENT, component) for i in range(len(operands))]
        if any(s is None for s in sources):
            raise _Withheld(SUPPORT_SOURCE_MISSING)
        value = expression.evaluate([float(s["value"]) for s in sources])
        if value is None:
            raise _Withheld(ALGEBRA_REFUSED)
        combined[slot] = value
        key = key_of(sources[0])
        if key is None:
            raise _Withheld(SUPPORT_SOURCE_MISSING)
        refs = [s["id"] for s in sources]
        row = _combined_row(combination, expression, sources[0], key, value, refs)
        component_ids.append(row["id"])
        out.append((row, {"result_id": row["id"], "sources": [graph.row_source(o, r) for o, r in zip(operands, refs)]}))
    for kind, component, slots in ((SUPPORT_FORCE, "force_magnitude", slice(0, 3)), (SUPPORT_MOMENT, "moment_magnitude", slice(3, 6))):
        sources = [s for s in (find(i, kind, component) for i in range(len(operands))) if s is not None]
        if not sources:
            raise _Withheld(SUPPORT_SOURCE_MISSING)
        key = key_of(sources[0])
        if key is None:
            raise _Withheld(SUPPORT_SOURCE_MISSING)
        if expression.range:
            if len(sources) != len(operands):
                raise _Withheld(SUPPORT_SOURCE_MISSING)
            value = expression.evaluate([float(s["value"]) for s in sources])
            if value is None:
                raise _Withheld(ALGEBRA_REFUSED)
            refs = [s["id"] for s in sources]
            row_sources = [graph.row_source(o, r) for o, r in zip(operands, refs)]
        else:
            value, refs, row_sources = norm3(*combined[slots]), component_ids[slots], []
            if expression.basis in ("absolute_sum", "srss") and not math.isfinite(value):
                raise _Withheld(ALGEBRA_REFUSED)
        row = _combined_row(combination, expression, sources[0], key, value, refs)
        out.append((row, {"result_id": row["id"], "sources": row_sources}))
    return out


# ----------------------------------------------------------------------------- the pass

def validate(source: Mapping[str, Any], table: Mapping[str, Any]) -> None:
    evidence = source["contract_evidence"]
    records = evidence.get("exact_combinations")
    _require(isinstance(records, list) and bool(records), "EVIDENCE_SHAPE")
    policy = table.get("combination_policy") or {}
    linear, recomputed = list(policy.get("linear_state_kinds") or []), list(policy.get("recomputed_magnitude_kinds") or [])
    _require(bool(linear) and bool(recomputed), "POLICY")
    results = source["results"]
    _require(isinstance(results, list), "ROWS")
    diagnostics = source["diagnostics"]
    _require(isinstance(diagnostics, list), "DIAGNOSTICS")
    quality = _items((source.get("numerical_quality") or {}).get("cases"))
    case_ids = {c.get("load_case_id") for c in _items(evidence.get("exact_cases")) if isinstance(c, Mapping)}
    has_maximum = any(_case_of(r) is not None and r.get("kind") in MAXIMUM_KINDS for r in results)
    has_intensified = any(_case_of(r) is not None and r.get("kind") in INTENSIFIED_KINDS for r in results)
    # Gate 4's input: a consuming constant-effort support publishes its applied-load row in every solved case;
    # `model_checks` binds those rows case by case to the model's DEC-049 decision.
    constant_effort = any(_case_of(r) is not None and r.get("kind") == APPLIED_LOAD for r in results)
    # DEL-04-11 REQ-014: an applying spring publishes its applied-load row in every solved case; `model_checks`
    # binds those rows to the model's decision.
    springs = any(_case_of(r) is not None and r.get("kind") == spring_preload.APPLIED_LOAD for r in results)
    expected_rows, modulus_rows, expected_diagnostics, ids = [], [], [], []
    # absolute-sum-srss sections 2-5: the records in evaluation order, kappa and the reached load cases of each, the
    # modulus key of every load-case operand stated so far, and the combinations withheld whole with their codes.
    g = graph.Graph()
    nonlinear = any(_case_of(r) is not None and r.get("kind") == STATE_CODE for r in results)
    modulus: dict[str, Any] = {}
    withheld: list[tuple[str, str]] = []
    for record in records:
        _require(_keys(record, RECORD_KEYS), "RECORD_SHAPE")
        cid = _text(record["combination_id"], "RECORD_SHAPE")
        # Ids are unique per entity kind: a combination may share a load case's id.
        _require(cid not in ids, "ID_DUPLICATE")
        ids.append(cid)
        basis = _text(record["basis"], "BASIS")
        expression = Expression(basis, record["expression"], case_ids)
        for kind, oid in expression.operands:
            _require(oid in case_ids if kind == "case" else g.knows(oid), "OPERAND_UNRESOLVED")
        operands = record["operands"]
        _require(isinstance(operands, list) and len(operands) == len(expression.operands), "OPERAND_SHAPE")
        for operand, (kind, case) in zip(operands, expression.operands):
            if kind == "combination":
                _require(bit_equal(operand, {"combination_id": case}), "OPERAND_SHAPE")
                continue
            _require(_keys(operand, OPERAND_KEYS) and operand["load_case_id"] == case, "OPERAND_SHAPE")
            key = _modulus_key(operand)
            _require(case not in modulus or modulus[case] == key, "OPERAND_SHAPE")
            modulus[case] = key
            stated = next((q for q in quality if isinstance(q, Mapping) and q.get("basis_ref") == {"ref_type": "load_case", "ref_id": case}), None)
            _require(stated is not None and bit_equal(stated, operand["numerical_quality"]), "OPERAND_STANDING")
        _require(record["standing"] == STANDING, "STANDING")
        _require(record["source_recovery"] == SOURCE_RECOVERY_EXCLUSION, "SOURCE_RECOVERY")
        kappa = g.add(cid, basis, expression.operands, expression.factors)
        if kappa == graph.UNREPRESENTABLE:
            expected_diagnostics.append({"id": f"{PREFIX}fixed-load-count:{identity([cid])}", "code": graph.FIXED_LOAD_COUNT_UNREPRESENTABLE,
                                         "severity": "info", "message": graph.fixed_load_count_message(cid), "source": DIAGNOSTIC_SOURCE,
                                         "affected_refs": [cid]})
        reason = _gate(cid, expression, g, modulus, withheld, evidence, nonlinear, constant_effort, springs)
        _require(bit_equal(record["gate"], {"withheld": reason is not None, "reason": reason[0] if reason else None}), "GATE")
        if basis not in graph.TERM_BASES:
            # DEC-068 item 1: each load-case operand's solve basis, in authored order (an operand combination records none).
            for case in (c for c in expression.authored if c in case_ids):
                label = next((r["metadata"]["basis"] for r in reversed(results) if r.get("kind") == "modulus_basis_record"
                              and r.get("entity_ref") == case and _case_of(r) is not None), "material_base_values")
                modulus_rows.append({"id": f"result:combination:{_stable_suffix(cid)}:modulus-basis:{_stable_suffix(case)}",
                                     "kind": "combination_modulus_basis_record", "value": 1.0, "unit": "record", "entity_ref": case,
                                     "basis_ref": {"ref_type": "combination", "ref_id": cid},
                                     "metadata": {"component": "material_modulus_basis", "coordinate_system": "not_applicable",
                                                  "location": cid, "basis": label, "sign_convention": MODULUS_SIGN}})
        if reason is not None:
            for member in ("rows", "recoveries", "missing_sources", "withheld"):
                _require(record[member] == [], "GATED_RECORD")
            code, message, refs = reason
            expected_diagnostics.append({"id": f"{PREFIX}gate:{identity([cid])}", "code": code, "severity": "warning", "message": message,
                                         "source": DIAGNOSTIC_SOURCE, "affected_refs": refs})
            withheld.append((cid, code))
            continue
        # Decision OQ-1's rows state their own sign convention (section 5.2).
        expression.oq1 = nonlinear and basis == "mechanics" and g.solved_state_plus_increments(expression.terms)
        built = _derive(cid, expression, results, evidence, linear, recomputed)
        _require(bit_equal(record["rows"], built["row_evidence"]), "ROW_EVIDENCE")
        _require(bit_equal(record["recoveries"], built["recoveries"]), "RECOVERY")
        _require(bit_equal(record["missing_sources"], built["missing"]), "MISSING_SOURCES")
        _require(bit_equal(record["withheld"], built["withheld"]), "WITHHELD")
        for missing in built["missing"]:
            source_id = missing["source_result_id"]
            cases = ", ".join(missing["missing_load_case_ids"])
            expected_diagnostics.append(_diagnostic(f"{PREFIX}source-missing:{identity([cid, source_id])}", SOURCE_MISSING, "warning",
                                                    f"combination {cid} omits {source_id} because a matching source row is missing in operand case {cases}", cid))
        if built["withheld"]:
            named = ", ".join(f"{w['name']} ({w['reason']})" for w in built["withheld"][:8])
            if len(built["withheld"]) > 8:
                named += f", and {len(built['withheld']) - 8} more"
            expected_diagnostics.append(_diagnostic(f"{PREFIX}row-withheld:{identity([cid])}", ROW_WITHHELD, "warning",
                                                    f"combination {cid} withholds {len(built['withheld'])} combined row(s) that could not be formed: {named}", cid))
        expected_diagnostics.append(_diagnostic(f"{PREFIX}derived:{identity([cid])}", DERIVED, "info", f"combination {cid} {DERIVED_TEXT}", cid))
        if has_maximum:
            expected_diagnostics.append(_diagnostic(f"{PREFIX}maximum:{identity([cid])}", MAXIMUM_UNAVAILABLE, "info", MAXIMUM_TEXT, cid))
        if has_intensified:
            expected_diagnostics.append(_diagnostic(f"{PREFIX}intensified:{identity([cid])}", INTENSIFIED_UNAVAILABLE, "info", INTENSIFIED_TEXT, cid))
        expected_rows.extend(built["rows"])
    expected_rows.extend(modulus_rows)
    published = [r for r in results if _is_combination(r)]
    _require(len(published) == len(expected_rows), "ROW_COVERAGE")
    for row, expected in zip(published, expected_rows):
        _require(bit_equal(row, expected), "ROW")
    stated = [d for d in diagnostics if isinstance(d, Mapping) and isinstance(d.get("id"), str) and d["id"].startswith(PREFIX)]
    _require(len(stated) == len(expected_diagnostics) + 1, "DIAGNOSTICS")
    expected_diagnostics.append({"id": EXCLUDED_ID, "code": SOURCE_RECOVERY_EXCLUDED, "severity": "info", "message": EXCLUDED_TEXT,
                                 "source": DIAGNOSTIC_SOURCE, "affected_refs": ids})
    for expected in expected_diagnostics:
        matching = [d for d in stated if d["id"] == expected["id"]]
        _require(len(matching) == 1 and bit_equal(matching[0], expected), "DIAGNOSTICS")


def _held_family(support: Any) -> bool:
    """Rust `reader_verdict::held_family`: a family a hydrostatic test case holds (DEL-05-01 REQ-014, DEL-04-07
    REQ-011), whatever else its record carries: not a snubber, and a spring or a support whose hanger type (the hanger's non-blank hanger_type,
    otherwise its family, trimmed) is variable_spring_hanger, spring_hanger or constant_effort_support."""
    if not isinstance(support, Mapping):
        return False
    family = support.get("family") if isinstance(support.get("family"), str) else None
    hanger = support.get("hanger") if isinstance(support.get("hanger"), Mapping) else {}
    declared = hanger.get("hanger_type")
    hanger_type = declared.strip() if isinstance(declared, str) and declared.strip() else (family.strip() if family is not None else None)
    return (family != "snubber"
            and (family == "spring" or hanger_type in ("variable_spring_hanger", "spring_hanger", "constant_effort_support")))


_FRAME_DOFS = {token: name for name in ("UX", "UY", "UZ", "RX", "RY", "RZ")
               for token in (name, name[0] + name[1].lower(), name.lower())}


def _held_record_carries_another_action(support: Any) -> bool:
    """Rust `reader_verdict::held_record_carries_another_action`: whether a record of a held family carries an action
    its rigid replacement would drop, the two reasons the solve refuses a held record by
    LOAD_CASE_TEST_HELD_SUPPORT_UNFORMED: a nonlinear member, or a restraint on a frame degree of freedom other than
    the one it acts on (for a constant-effort support its one translational restraint, otherwise the stiffness degree
    of freedom, the record's then its hanger's, or else its first restraint). A record whose acted degree of freedom
    the solve cannot determine is refused by the solve for that reason, not this one."""
    if not isinstance(support, Mapping):
        return False
    if support.get("nonlinear") is not None:
        return True
    restraints = support.get("restraints") if isinstance(support.get("restraints"), list) else []
    raw = [token for token in restraints if isinstance(token, str)]
    family = support.get("family") if isinstance(support.get("family"), str) else None
    hanger = support.get("hanger") if isinstance(support.get("hanger"), Mapping) else {}
    declared = hanger.get("hanger_type")
    hanger_type = declared.strip() if isinstance(declared, str) and declared.strip() else (family.strip() if family is not None else None)
    if hanger_type == "constant_effort_support":
        if any(token not in _FRAME_DOFS for token in raw):
            return False
        translational = [_FRAME_DOFS[token] for token in raw if _FRAME_DOFS[token].startswith("U")]
        if len(translational) != 1:
            return False
        acted = translational[0]
    else:
        stiffness = support.get("stiffness") if isinstance(support.get("stiffness"), Mapping) else {}
        hanger_stiffness = hanger.get("stiffness") if isinstance(hanger.get("stiffness"), Mapping) else {}
        token = next((t for t in (stiffness.get("dof"), hanger_stiffness.get("dof")) if isinstance(t, str)), None)
        if token is None and raw:
            token = raw[0]
        if token not in _FRAME_DOFS:
            return False
        acted = _FRAME_DOFS[token]
    return any(_FRAME_DOFS[token] != acted for token in raw if token in _FRAME_DOFS)


def held_supports(model: Mapping[str, Any], case: Any) -> list[str]:
    """Rust `reader_verdict::held_supports`: the supports the model's case holds, sorted, when its test condition chooses
    springs_and_constant_effort; otherwise none. The one statement of the held set for the model-bound readers (the
    constant-effort binding of `model_checks` here and the mark binding of `reader_verdict`, which imports it). It
    lives here, not in `reader_verdict`, so that this module's import closure stays the standard library. It binds the
    model's held set; it does not establish that the model was solvable as held."""
    test = case.get("test_condition") if isinstance(case, Mapping) else None
    if not isinstance(test, Mapping) or test.get("held_supports") != "springs_and_constant_effort":
        return []
    supports = model.get("supports") if isinstance(model.get("supports"), list) else []
    return sorted(s["id"] for s in supports if _held_family(s) and isinstance(s.get("id"), str))


def model_checks(source: Mapping[str, Any], model: Mapping[str, Any]) -> None:
    """G2: one record per model combination, in the model's evaluation order (absolute-sum-srss section 2), with the
    model's expression and operand selections. A supplied model is complete: an absent or null `combinations` is the
    input's default, none, so the document then states no combination record."""
    combinations = model.get("combinations")
    combinations = [] if combinations is None else combinations
    _require(isinstance(combinations, list), "MODEL_COVERAGE")
    records = _items((source.get("contract_evidence") or {}).get("exact_combinations"))
    cases = _items(model.get("load_cases"))
    case_ids = {c.get("id") for c in cases if isinstance(c, Mapping) and isinstance(c.get("id"), str)}
    order = graph.model_order(combinations, case_ids)
    _require(len(records) == len(combinations) == len(order), "MODEL_COVERAGE")
    for record, index in zip(records, order):
        combination = combinations[index]
        _require(record.get("combination_id") == combination.get("id") and record.get("basis") == combination.get("basis"), "MODEL_EXPRESSION")
        _require(bit_equal(record.get("expression"), graph.evidence_expression(combination)), "MODEL_EXPRESSION")
        for operand in _items(record.get("operands")):
            if isinstance(operand, Mapping) and "combination_id" in operand:
                continue
            case = next((c for c in cases if isinstance(c, Mapping) and c.get("id") == operand.get("load_case_id")), None)
            _require(case is not None, "MODEL_OPERAND")
            # The producer records the selection temperature in kelvin, normalized by the units authority; the
            # captured quantity is normalized through the verifier's unit catalog the same way.
            temperature = case.get("modulus_basis_temperature")
            if temperature is not None:
                try:
                    kelvin = to_canonical(temperature.get("value"), temperature.get("unit"), "temperature")
                except (ValueError, TypeError, AttributeError) as exc:
                    raise _fail("MODEL_OPERAND") from exc
                temperature = {"value": kelvin, "unit": "K"}
            _require(bit_equal(operand.get("modulus_basis_ref"), case.get("modulus_basis_ref"))
                     and bit_equal(operand.get("modulus_basis_temperature"), temperature), "MODEL_OPERAND")
    # Gate 4's input decided from the model: every solved case publishes exactly the consuming constant-effort
    # supports' applied-load rows, in model order, each the producer's whole row (id, value bits, unit, entity, basis,
    # location naming the support's node and normalized acting DOF, consumed-DOF basis, hanger references and sign
    # convention), and nothing else of that kind. A row whose node or DOF is not the model's is refused (review of
    # deafe7153).
    # DEL-05-01 REQ-014, DEL-04-07 REQ-011: a hydrostatic test case that holds springs and constant-effort supports
    # applies no held support's force, so its consuming set excludes the supports it holds (Rust
    # `reader_verdict::held_supports`; `held_supports` above, the model-bound readers' one held set); every other
    # case's set is the whole one.
    every = consuming_constant_effort(model)
    results = _items(source.get("results"))
    for position, case in enumerate(_items((source.get("contract_evidence") or {}).get("exact_cases"))):
        cid = case.get("load_case_id") if isinstance(case, Mapping) else None
        _require(isinstance(cid, str), "MODEL_CONSTANT_EFFORT")
        declared = next((c for c in cases if isinstance(c, Mapping) and c.get("id") == cid), None)
        held = held_supports(model, declared) if declared is not None else []
        consuming = [support for support in every if support["id"] not in held]
        published = [r for r in results if isinstance(r, Mapping) and r.get("kind") == APPLIED_LOAD and isinstance(r.get("basis_ref"), Mapping)
                     and r["basis_ref"].get("ref_type") == "load_case" and r["basis_ref"].get("ref_id") == cid]
        _require(len(published) == len(consuming), "MODEL_CONSTANT_EFFORT")
        for row, support in zip(published, consuming):
            _require(bit_equal(row, applied_load_row(support, cid, position)), "MODEL_CONSTANT_EFFORT")
    # DEL-04-11 REQ-014, the same binding for the other fixed-load source: every solved case publishes exactly the
    # model's applying springs' applied-load rows, in model order, each the producer's whole row. A hydrostatic test
    # case that holds springs applies no held spring's cold load, so, as for constant effort, its set excludes the
    # springs it holds (the same held set).
    applying = applying_springs(model)
    # A result solved before the preload law (PR #688) is refused in words that tell the person to solve again, only
    # where the marker holds (Rust `solved_before_preload`): the model has an applying spring, the result publishes no
    # spring applied-load row, and it carries the warning that law retired. Spring applied-load rows that otherwise
    # differ from the model's cold loads are refused below with MODEL_SPRING_PRELOAD_TEXT; the binding compares the
    # applied-load rows only, so a spring's rate edited after the solve is not detected.
    if applying and _solved_before_preload(source):
        raise ValueError(SOURCE_SPRING_PRELOAD_RETIRED_TEXT)
    for position, case in enumerate(_items((source.get("contract_evidence") or {}).get("exact_cases"))):
        cid = case.get("load_case_id") if isinstance(case, Mapping) else None
        _require(isinstance(cid, str), "MODEL_SPRING_PRELOAD")
        declared = next((c for c in cases if isinstance(c, Mapping) and c.get("id") == cid), None)
        held = held_supports(model, declared) if declared is not None else []
        springs = [spring for spring in applying if spring["id"] not in held]
        published = [r for r in results if isinstance(r, Mapping) and r.get("kind") == spring_preload.APPLIED_LOAD
                     and isinstance(r.get("basis_ref"), Mapping) and r["basis_ref"].get("ref_type") == "load_case"
                     and r["basis_ref"].get("ref_id") == cid]
        if len(published) != len(springs):
            raise ValueError(MODEL_SPRING_PRELOAD_TEXT)
        for row, spring in zip(published, springs):
            if not bit_equal(row, spring_applied_load_row(spring, cid, position)):
                raise ValueError(MODEL_SPRING_PRELOAD_TEXT)
