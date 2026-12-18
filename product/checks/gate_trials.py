"""Exercise the checks on controlled changes, including their failure paths."""
import argparse
from pathlib import Path
import subprocess
import sys

from . import selection, verdict


ROOT = Path(__file__).resolve().parents[2]
TRIALS = (
    "product/checks/test_safeguards.py",
    "product/checks/test_safeguards_wording.py",
    "product/checks/test_gate_trials.py",
    "product/checks/test_rust_inputs.py",
    "product/checks/test_policy.py::test_ordinary_requires_one_established_module_and_no_other_change",
    "product/checks/test_lineage.py",
    "product/checks/test_planned_moves.py",
    "product/checks/test_thin_trial.py",
    "product/checks/test_warrants.py",
    "product/checks/test_order.py::test_resolved_reverse_edge_even_if_renamed_or_test_only",
    "product/checks/test_window_graph.py::test_combined_graph_checks_declared_and_undeclared_imports",
    "product/checks/test_selection.py::test_supplier_closure_including_both_surfaces_of_app",
    "product/checks/test_selection.py::test_selected_generator_rejects_stale_changes_without_writing",
    "product/checks/test_selection.py::test_unclassified_changes_do_not_drop_tests",
    "product/checks/test_verdict.py",
    "product/checks/test_inherited.py",
    "product/checks/test_assurance_throughput.py",
    "tools/software_workflow/test_hosted_ci_workflows.py",
    "tools/software_workflow/test_assurance_outputs.py",
    "tools/software_workflow/test_documentation_ci.py::test_aggregate_requires_classification_and_exact_route_job_states",
    "tools/software_workflow/test_documentation_ci.py::test_document_input_runs_exactly_its_reader_and_holds_the_verdict",
    "tools/software_workflow/test_documentation_ci.py::test_the_real_guard_rejects_a_runnable_specification",
    "tools/software_workflow/test_documentation_ci.py::test_a_rename_is_routed_by_both_of_its_paths",
    "tools/software_workflow/test_main_first.py",
    "tools/software_workflow/test_run_record_leaks.py",
    "tools/software_workflow/test_repository_checks.py::test_the_steps_run_in_the_route_s_order_with_their_names_and_output_files",
    "tools/software_workflow/test_repository_checks.py::test_the_regressions_are_one_pytest_run_of_every_target",
    "tools/software_workflow/test_repository_checks.py::test_a_changed_prd_fails_first_on_every_route_and_event",
    "tools/software_workflow/test_nightly_report.py::test_the_verdict_step_fails_the_run_unless_it_passed",
    "tools/software_workflow/test_nightly_report.py::test_mutation_failure_on_first_commit_of_push_reaches_main_report",
)
ASSURANCE = {f"{language}_{kind}" for language in ("rust", "typescript")
             for kind in ("line", "branch", "mutation")}


def selected(paths: set[str] | None) -> bool:
    if not paths:
        return True
    inputs = {
        "execution/PKG-01/DEL-01-02/ScopeOfWork.md", "execution/PKG-01/DEL-01-02/deliverable.yaml",
        "execution/PRODUCT_STRUCTURE.md", "AGENTS.md", "software-workflow.json", "requirements-dev.txt",
        ".gitattributes", ".gitignore", "docs/PRD.md", "docs/PRD.sha256",
    }
    configs = {
        selection.DECLARATION, "Cargo.toml", "Cargo.lock", "package.json", "package-lock.json",
        "tsconfig.json", "pytest.ini", "pyproject.toml", "conftest.py", "rust-toolchain.toml",
        "clippy.toml", ".clippy.toml", ".eslintignore", "ruff.toml", ".ruff.toml", ".flake8",
        "setup.cfg", "tox.ini", ".npmrc", "rust-toolchain", "rustfmt.toml", ".rustfmt.toml",
    }
    for path in paths:
        file = Path(path)
        if (path.startswith((".github/", "tools/", "product/checks/", "_harness/", "workflows/"))
                or path in inputs or file.name in configs or file.name.startswith(("eslint.config.", ".eslintrc"))
                or (file.parent.name == ".cargo" and file.name in {"config", "config.toml"})):
            return True
    return False


def comparison(root, event, base, head):
    from . import changeset

    if event is None and not base:
        head = changeset.commit(root, head)
    else:
        base, head = changeset.revisions(root, "local" if event is None else event, base, head)
    _, paths = selection.candidate(root, event, base, head)
    return head, (base or None, paths)


def plan(root, event, base, head):
    head, (_, paths) = comparison(root, event, base, head)
    return head, selected(paths)


def require_assurance(counts):
    if not isinstance(counts, dict) or not ASSURANCE.issubset(counts):
        raise ValueError("missing coverage or mutation trial")
    for name, count in counts.items():
        if type(count) is not int or count <= 0:
            raise ValueError(f"no passing trial for {name}")


def pytest_collection_finish(session):
    import pytest

    collected = set()
    for item in session.items:
        name = item.nodeid.partition("[")[0]
        collected.update((name, name.partition("::")[0]))
    missing = set(TRIALS) - collected
    if missing:
        raise pytest.UsageError(f"missing gate trials: {sorted(missing)}")


def controls(root: Path) -> None:
    from . import test_assurance_trials

    counts = test_assurance_trials.drill(root)
    require_assurance(counts)
    print("Coverage and mutation controls:", counts)


def drill(root: Path) -> None:
    verdict.run([sys.executable, "-B", "-m", "pytest", "-q", "-p", "no:cacheprovider",
                 "-p", "product.checks.gate_trials", *TRIALS], root, "pytest")
    controls(root)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--event", choices=(
        "pull_request", "merge_group", "push", "local", "schedule", "workflow_dispatch"))
    parser.add_argument("--base", default="")
    parser.add_argument("--head", default="HEAD")
    args = parser.parse_args()
    try:
        head, required = plan(ROOT, args.event, args.base, args.head)
        if not required:
            print(f"No gate inputs changed at {head}")
            return 0
        drill(ROOT)
        print(f"Gate trials passed at {head}")
        return 0
    except (OSError, ImportError, ValueError, subprocess.CalledProcessError) as error:
        print(f"Gate trials failed: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
