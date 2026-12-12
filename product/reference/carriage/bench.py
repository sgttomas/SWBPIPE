"""DEL-02-02 exclusions at a47e75ffc9, relative to the historical root."""

from fnmatch import fnmatchcase


BENCH = "validation/benchmarks/"
HAND = "validation/hand_calcs/"
WITNESS = "validation/witness/"
# The OpenMath graph compares to this invented envelope. Its six quantities
# are the transport specimen, independent expectations come from the graph.
TRANSPORT = "fixtures/results/invented/tp_phys_015_section_property_stress_evidence_envelope.json"


def excluded(path: str) -> str | None:
    """Return the basis for leaving a whole file behind, or None to carry it."""
    if fnmatchcase(path, BENCH + "sparse_*.dec05[03].json"):
        return "ReferenceClassification sparse files, product observations and policy"
    if fnmatchcase(path, BENCH + "nonlinear/*.dec046*.json"):
        return "ReferenceClassification nonlinear, observation and policy files"
    if path.startswith(BENCH + "numerical_robustness/observations/"):
        return "ReferenceClassification numerical_robustness, observations and their manifests"
    if path == HAND + "nonlinear/convergence_observations.md":
        # DEL-03-09 REQ-010 needs assembled_multi_support_multi_dof.md.
        # All 28 fixture notes contain the inputs and expected states.
        return "ReferenceClassification nonlinear hand calculations, measured iterations"
    if path.startswith((WITNESS + "generated/del1005_", WITNESS + "generated/tp_runner_")):
        return "P-65, CLI observations and export policy decisions"
    if path.startswith(tuple(WITNESS + "inputs/" + prefix for prefix in
                             ("del1005_", "tp_runner_", "generate_del1005_", "generate_tp_runner_"))):
        return "P-65, inputs and generators only for CLI and export policy observations"
    return None


# Each span starts at the first marker and stops before the second marker.
# The generator, committed output and dedicated check name the same NP-B
# certificate counterexample. Keep the engineering and mechanism controls,
# including wrong-load residuals, soft springs, contact and internal slip.
_INTEGRITY = BENCH + "numerical_integrity/"
_THRUST = (b"The fixture's former closed-end pressure-thrust half", b"## Provenance")
_CUTS = {
    _INTEGRITY + "README.md": [(b"NP-B is C=", b"NP-C is explicitly")],
    _INTEGRITY + "COVERAGE.md": [(b"| NP-B |", b"| NP-C |")],
    _INTEGRITY + "generate.py": [(b"        out['NP']['B']=[]", b"        out['NP']['C']=")],
    _INTEGRITY + "fixtures.json": [(b'    "B": [\n', b'    "C": {\n')],
    _INTEGRITY + "test_reference.py": [
        (b"    def test_banded_controls(", b"    def test_precision_loss_control("),
    ],
    HAND + "mechanics/tp_phys_008_thermal_pressure_axial_effects.md": [_THRUST],
    HAND + "mechanics/tp_phys_009_combined_load_axial_effects.md": [_THRUST],
    HAND + "nonlinear/README.md": [(b"\n## Observation Notes", None)],
    # Remove only the links to the files above. Fixture-local limits,
    # comparison predicates and source notes stay with their fixtures.
    BENCH + "nonlinear/README.md": [
        (b"The companion note is\n`validation/hand_calcs/nonlinear/convergence_", b"## Multi-Support Acceptance Inventory"),
        (b"The machine-readable policy records are\n", b"\n## Multi-Support Depth Observation Inventory"),
    ],
    BENCH + "numerical_robustness/README.md": [
        (b", and their committed\nrecords stay in `observations/`", b".\n\n## What it checks"),
        (b"- `observations/` holds", b"\n## Running"),
    ],
    BENCH + "numerical_robustness/src/lib.rs": [
        (b"; its records stay in `observations/`", b".\n//!\n//! - `cases`"),
    ],
}


def adapt(path: str, original: bytes) -> bytes:
    """Remove only the classified spans, failing on missing or ambiguous boundaries."""
    data = original
    for start, stop in _CUTS.get(path, ()):
        if data.count(start) != 1 or (stop is not None and data.count(stop) != 1):
            raise ValueError(f"{path}: missing or ambiguous exclusion boundary")
        first = data.index(start)
        last = len(data) if stop is None else data.index(stop, first)
        data = data[:first] + data[last:]
    return data
