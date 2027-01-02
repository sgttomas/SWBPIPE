"""Observe ordinary loop and confirmation inputs in disposable copies, cross-checking standard output."""

import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from ..admission.probes import PHYSICS, compile_rust, library, replace_once
from ..expected.population import require
from ..prepare import export

SOURCE = Path(__file__).resolve().parents[1]
KERNEL = Path("product/crates/solver-kernel/src")
SOLVE = Path("product/crates/case-solving/src/lib.rs")


def insert(path, marker, text):
    path.write_text(replace_once(path.read_text(), marker, text + marker))


def instrument(root):
    insert(
        root / SOLVE,
        "    let result = if solver_mode == PreviewSolverMode::DenseScrutiny\n"
        "        && pressure_runtime::is_exact(model)",
        """
    eprintln!("CASE {}", load_case.id);
    eprintln!("ROUTE {:?} exact={} primitive={}", solver_mode, pressure_runtime::is_exact(model),
        load_case.primitive_loads.iter().any(imposed_motion::is_support_target));
    for f in &input.elements {
        eprintln!("ELEMENT {} {} {:016x} {:016x} {:016x}", f.node_i.index, f.node_j.index,
            f.section.elastic_modulus.to_bits(), f.section.second_moment_y.to_bits(), f.section.second_moment_z.to_bits());
    }
""",
    )
    insert(
        root / SOLVE,
        "    match result {\n        Ok(solve) => {\n            let mut confirmation = None;",
        """
    if let Ok(solution) = &result {
        for pass in &solution.iterations {
            eprintln!("PASS {} {:?} {:?} {:?} {} {} {:?}", pass.iteration, pass.active_restrained_dofs,
                pass.displacements, pass.reactions, pass.structural_report.refinement_attempts,
                pass.product_equilibrium.passed, pass.active_set.states);
        }
        eprintln!("END {} {:?}", solution.converged, solution.final_states);
        if let Some(pass) = solution.iterations.last() {
            eprintln!("STRUCTURAL {:?}", pass.structural_report);
            eprintln!("EQUILIBRIUM {:?}", pass.product_equilibrium);
        }
    }
""",
    )
    insert(
        root / KERNEL / "structural/certified_recovery.rs",
        "    pub fn lower_exceeds(&self, x: f64) -> bool {",
        """
    pub(crate) fn observe_decision(&self, active: bool, threshold: f64, holds: bool) {
        let words = self.value.m.split_binary64().unwrap();
        assert!(!words.truncated_below_min_subnormal());
        eprintln!("MARGIN {} {} {:016x} {:016x} {:016x} {:016x} {:016x} {:016x} {:?}", active, holds,
            threshold.to_bits(), self.radius.to_bits(), self.remainder.to_bits(), self.decision_radius().to_bits(),
            self.rounding_gap.to_bits(), self.published.to_bits(),
            words.terms().iter().map(|x| x.to_bits()).collect::<Vec<_>>());
    }
""",
    )
    insert(
        root / KERNEL / "nonlinear_integration/confirmation.rs",
        "            (!holds).then_some(if active {",
        "            ball.observe_decision(active, threshold, holds);\n",
    )


def compile_entry(source, target, name):
    subprocess.run(
        ["cargo", "build", "--locked", "--offline", "-j1", "--lib", "-p", PHYSICS, "--target-dir", target],
        cwd=source / "product",
        check=True,
    )
    profile = target / "debug"
    binary = target / name
    crates = {PHYSICS: profile / f"lib{PHYSICS}.rlib", "serde_json": library(profile, "serde_json")}
    compile_rust(profile, SOURCE / "value.rs", binary, crates)
    return binary


def observe(repo, revision, calls):
    """Build from the exact revision. Instrumentation may change stderr only."""
    with TemporaryDirectory(prefix="motion-check-") as directory:
        root = Path(directory) / "src"
        export(repo, revision, root)
        instrument(root)
        binary = compile_entry(root, root.parent / "build", "observed")
        result = {}
        for slot, (data, expected) in calls.items():
            key, mode = slot
            run = subprocess.run([binary, mode], input=data, capture_output=True, check=True)
            require(run.stdout == expected, f"{key} {mode} observer changed the value reply")
            result[slot] = run.stderr.decode()
        return result
