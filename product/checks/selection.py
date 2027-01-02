"""Find affected build units and the other checks that read a change."""
from __future__ import annotations

from dataclasses import dataclass
from functools import lru_cache
import glob
import json
from pathlib import Path, PurePosixPath
import re
import subprocess

from . import changeset, model_projections, structure

DECLARATION = "swbpipe-checks.json"
NUMERICAL = "numerical-comparison"
SHARED = {"product/Cargo.toml", "product/Cargo.lock", "product/package.json",
          "product/package-lock.json", "product/tsconfig.json"}
# Why: Only the safety job of every run and the repository regressions read the accepted definition's checksum.
PRD_PIN = "docs/PRD.sha256"
FIXTURES = ("fixtures/", "product/reference/core/", "product/reference/fixtures/", "product/reference/supports/",
            "product/reference/validation/")
# CLM-003's future checks are visible until their first real declaration.
# This inventory is for reporting only. Selection uses actual inputs.
KINDS = {
    "numerical-comparison": "CON-01 and CON-02 through the rebuilt solver and numerical readers",
    "presentation": "presentation versus result reader",
    "pdf": "independent PDF reading",
    "reopen": "solve from reopened inputs",
    "installed-solve": "packaging and notices",
    "condition-preview": "condition preview and refusal replay",
    "combinations": "combination and envelope expected values",
    "rack-performance": "rack solve time and memory",
    "real-window": "real-window steps",
    "reference-baseline": "frozen reference data and comparison tests",
    "reference-census": "inventory versus the accepted classification",
    "reference-values": "expected-value reproduction",
    "reference-models": "translated reference models",
    "model-types": "generated window model types",
    "tool-schemas": "generated tool schemas",
    "capability-client": "generated application client",
    "rack": "generated rack",
    "examples": "example opening and MBF and PCF imports",
    "extensions": "extension examples",
}


@lru_cache(maxsize=1024)
def patterns(inputs: tuple[str, ...]):
    return tuple(re.compile(glob.translate(pattern, recursive=True, include_hidden=True, seps="/"))
                 for pattern in inputs)


@dataclass(frozen=True)
class Check:
    id: str
    declaration: str
    argv: tuple[str, ...]
    inputs: tuple[str, ...]
    output: str | None = None
    requirements: str | None = None

    def matches(self, path: str) -> bool:
        return (path in (self.declaration, self.requirements) or path in self.argv
                or bool(self.output and path.startswith(self.output + "/"))
                or any(pattern.fullmatch(path) for pattern in patterns(self.inputs)))


@dataclass(frozen=True)
class Plan:
    units: set[str]
    checks: tuple[Check, ...]
    regressions: bool
    fallback: tuple[str, ...]
    workspace_target: str | None = None
    register_targets: tuple[str, ...] = ()


def register_tests(paths, readers=()):
    """Run each register check when a document it reads changes."""
    tests = []
    prefix = "tools/deliverables/test_cli.py::test_"
    decomposition = "execution/_Decomposition/DECOMPOSITION.md" in paths
    if decomposition or PRD_PIN in paths:
        tests.append(prefix + "decisions_and_product_definition_in_the_decomposition")
    if paths & {"docs/PRD.md", PRD_PIN}:
        tests.append("tools/software_workflow/test_repository_checks.py::test_the_live_prd_matches_its_pin")
    if decomposition or paths & {
        "execution/PRODUCT_STRUCTURE.md", "execution/PKG-10/DEL-10-09/deliverable.yaml",
        "execution/PKG-10/DEL-10-08/deliverable.yaml", "execution/PKG-12/DEL-12-01/deliverable.yaml",
    }:
        tests.append(prefix + "application_core_order_is_readable_and_has_direct_needs")
    if decomposition or "execution/_Decomposition/Deliverables.csv" in paths:
        tests.append(prefix + "objectives_and_deliverables_agree_in_both_directions")
    if decomposition or "execution/_Decomposition/EarlierVersionAccount.csv" in paths:
        tests.append(prefix + "mechanics_and_total_dispositions_match_the_earlier_version_account")
    if decomposition or any(re.fullmatch(r"execution/PKG-\d+/DEL-\d+-\d+/(?:ScopeOfWork\.md|deliverable\.yaml)", path)
                            for path in paths):
        tests.append(prefix + "solver_kernel_order_in_scopes_and_needs_matches_structure")
    if paths & {"execution/_Decomposition/Deliverables.csv", "execution/_Decomposition/EarlierVersionAccount.csv",
                "execution/_Decomposition/ScopeLedger.csv", "execution/PKG-03/DEL-03-02/ScopeOfWork.md",
                "execution/PKG-03/DEL-03-02/deliverable.yaml"}:
        tests.append(prefix + "ordinary_kernel_corrections_precede_the_number_gate_change")
    if decomposition or paths & {
        "execution/PKG-03/DEL-03-02/ScopeOfWork.md", "execution/PKG-03/DEL-03-15/ScopeOfWork.md",
        "execution/PKG-03/DEL-03-09/deliverable.yaml", "execution/PKG-03/DEL-03-12/deliverable.yaml",
        "execution/PKG-03/DEL-03-15/deliverable.yaml",
    }:
        tests.append(prefix + "direct_input_handoffs_agree_with_the_solver_order")
    if any(c.id in model_projections.OUTPUTS for c in readers):
        tests.append("product/checks/test_model_projections.py")
    return tuple(tests)


def git(root: Path, *args: str) -> str:
    return subprocess.check_output(["git", *args], cwd=root).decode("utf-8")


def candidate(root: Path, event: str, base: str, head: str) -> tuple[str | None, set[str] | None]:
    """Compare the whole push to its before commit and candidates to their unique merge base."""
    if event not in {"pull_request", "merge_group", "push"}:
        if changeset.commit(root, head) != changeset.commit(root, "HEAD"):
            raise ValueError("The requested head is not checked out")
        return None, None
    previous, actual = changeset.revisions(root, event, base, head)
    names = changeset.git(root, "diff", "--name-only", "--no-renames", "--no-ext-diff", "-z",
                          previous, actual, "--").decode("utf-8")
    return previous, set(names.split("\0")) - {""}


def unique(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise ValueError("Duplicate declaration key")
    return result


def path_field(value, *, pattern=False):
    if (not isinstance(value, str) or not value or value in (".", "..")
            or PurePosixPath(value).is_absolute() or "\\" in value or ".." in value.split("/")
            or str(PurePosixPath(value)) != value or ":" in value
            or (not pattern and glob.has_magic(value))):
        raise ValueError(f"Invalid repository path {value!r}")
    return value


def parse(path: str, text: str) -> list[Check]:
    data = json.loads(text, object_pairs_hook=unique)
    if not isinstance(data, dict) or data.keys() != {"checks"} or not isinstance(data["checks"], list) or not data["checks"]:
        raise ValueError(f"{path}: expected a nonempty checks list")
    checks = []
    for entry in data["checks"]:
        if (not isinstance(entry, dict) or not {"id", "argv", "inputs"} <= entry.keys()
                or entry.keys() - {"id", "argv", "inputs", "output", "requirements"}):
            raise ValueError(f"{path}: malformed check declaration")
        name, argv, inputs = entry["id"], entry["argv"], entry["inputs"]
        if not isinstance(name, str) or not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*", name):
            raise ValueError(f"{path}: invalid check id")
        if not isinstance(argv, list) or not argv or not all(isinstance(arg, str) and arg for arg in argv):
            raise ValueError(f"{path}: {name} needs a command argument list")
        if not isinstance(inputs, list) or not inputs:
            raise ValueError(f"{path}: {name} has no inputs")
        output = path_field(entry["output"]) if "output" in entry else None
        requirements = path_field(entry["requirements"]) if "requirements" in entry else None
        if (argv.count("{output}") != int(output is not None)
                or (output and not output.startswith("product/"))
                or (requirements and (argv[0] != "python3" or not requirements.startswith("product/")))):
            raise ValueError(f"{path}: {name} has invalid output or requirements")
        checks.append(Check(name, path, tuple(argv), tuple(path_field(p, pattern=True) for p in inputs),
                            output, requirements))
    return checks


def inventory(root: Path, base: str | None, changed: set[str] | None, *,
              preview_issues: list[str] | None = None) -> tuple[list[Check], set[str]]:
    tracked = set(git(root, "ls-files", "-z", "--", "product").split("\0")) - {""}
    if preview_issues is not None:
        # Why: Only a local preview reads unstaged removals and new files outside the index.
        tracked -= set(git(root, "ls-files", "--deleted", "-z", "--", "product").split("\0"))
        tracked |= set(git(root, "ls-files", "--others", "--exclude-standard", "-z", "--", "product").split("\0")) - {""}
    checks = []
    for path in sorted(tracked):
        if path.endswith("/" + DECLARATION):
            if (root / path).is_symlink():
                raise ValueError(f"Linked declaration: {path}")
            checks.extend(parse(path, (root / path).read_text(encoding="utf-8")))
    if len({check.id for check in checks}) != len(checks):
        raise ValueError("Duplicate check id")
    model_projections.validate(checks, tracked)
    outputs = [c.output for c in checks if c.output]
    for path in outputs:
        if any(path != other and path.startswith(other + "/") for other in outputs) or outputs.count(path) > 1:
            raise ValueError(f"Overlapping generated directories at {path}")
    previous = set()
    if base:
        for path in changed or ():
            if path.startswith("product/") and path.endswith("/" + DECLARATION):
                source = f"{base}:{path}"
                if git(root, "ls-tree", "--name-only", base, "--", ":(literal)" + path):
                    previous.update(c.output for c in parse(path, git(root, "show", source)) if c.output)
    for path in tracked:
        if "/generated/" in path or any(path.startswith(p + "/") for p in previous):
            if not any(path.startswith(p + "/") for p in outputs):
                if preview_issues is None:
                    raise ValueError(f"No generator for {path}")
                preview_issues.append(f"No generator for {path}")
    return checks, tracked


def dependents(graph: dict[str, set[str]], changed: set[str]) -> set[str]:
    """Close over direct readers, including the app's two build surfaces."""
    affected = set(changed)
    while additions := {unit for unit, deps in graph.items() if deps & affected} - affected:
        affected.update(additions)
    return affected


def documents_only(root, base, head, paths, *, report=True):
    """Decide from ownership and the declared readers, without installing or building the product."""
    from tools.software_workflow.hosted_ci import BUILD_INPUT_DOCUMENTS, document_roots
    from . import gate_trials

    roots = document_roots(root, head)
    if not paths or paths.intersection(BUILD_INPUT_DOCUMENTS) or gate_trials.selected(paths) or any(
            path not in roots and not ("docs/" in roots and path.startswith("docs/") and path.endswith(".md"))
            for path in paths):
        return False
    checks, tracked = inventory(root, base, paths)
    if not checks:
        return False
    plan = select({}, checks, tracked, paths, locations=set(), documents=roots)
    for path in sorted(paths):
        consumers = [c.id for c in checks if c.matches(path)]
        if report:
            print("Document", path, "read by", ", ".join(consumers) or "repository safety only", flush=True)
        if consumers:
            return False
    return plan == Plan(set(), (), False, ())


def explain(graph, paths, checks, selected, native_inputs):
    """Show why direct inputs, downstream units and declared readers were selected."""
    if paths is None:
        print("Full verification requested.")
        return
    units = sorted(graph, key=len, reverse=True)
    for path in sorted(paths):
        owner = next((u for u in units if path.startswith(f"product/{u}/")), None)
        reasons = []
        if path in selected.fallback:
            reasons.append("shared or unresolved input, full selection")
        if owner:
            reasons.append(f"unit {owner} and its dependents")
        if path in native_inputs:
            reasons.append("native data readers " + ", ".join(sorted(native_inputs[path])))
        matches = [check.id for check in checks if check.matches(path)]
        if matches:
            reasons.append("declared readers " + ", ".join(matches))
        if not reasons and selected.regressions and not selected.workspace_target:
            reasons.append("repository checks")
        print("Input", path, "→", " | ".join(reasons) or "document and repository safeguards")


def select(graph: dict[str, set[str]], checks: list[Check], tracked: set[str], paths: set[str] | None,
           *, locations: set[str] | None = None, same_tables=False, documents=frozenset()) -> Plan:
    """`same_tables` states that the structure record's parsed tables are unchanged, so only its prose differs."""
    # Unit paths in both build graphs are relative to product/.
    units = sorted(graph, key=len, reverse=True)

    def owner(path):
        return next((unit for unit in units if path.startswith(f"product/{unit}/")), None)

    if paths is None:
        return Plan(set(graph), tuple(checks), True, ())
    touched = set()
    regressions = False
    changed = paths
    if same_tables and structure.RECORD in paths:
        # Why: Every declared reader takes the record through its parsers. The regressions also read its text.
        paths = {path for path in paths if path != structure.RECORD}
        regressions = True
    unknown = set()
    # A dedicated runner or criteria folder is not covered by ordinary
    # repository pytest discovery. Its declared reader must account for it.
    if locations is None:
        _, locations = structure.read(Path(__file__).resolve().parents[2])
    special = tuple(f"product/{p}/" for p in locations if p.startswith("checks/"))
    for path in paths:
        unit = owner(path)
        if path == structure.RECORD or path in SHARED or path.startswith(FIXTURES):
            # Why: A registered reader cannot identify all consumers of a shared build file or fixture.
            unknown.add(path)
        elif path.startswith(special) and not any(c.matches(path) for c in checks):
            unknown.add(path)
        elif path.endswith("/" + DECLARATION) and path not in tracked:
            unknown.add(path)  # Include surviving readers when a declaration moves or disappears.
        elif unit:
            touched.add(unit)
        elif path == PRD_PIN:
            regressions = True
        elif path.startswith((".github/", "tools/ci/", "tools/software_workflow/", "tools/deliverables/",
                              "tools/validation/", "product/checks/")) or path == "software-workflow.json":
            regressions = True
        elif (path in documents or path.startswith("execution/")
              or (path.endswith(".md") and ("/" not in path or path.startswith("docs/")))):
            continue  # Still eligible for explicitly declared readers below.
        elif not any(c.matches(path) for c in checks):
            unknown.add(path)
    if unknown:
        return Plan(set(graph), tuple(checks), True, tuple(sorted(unknown)))

    affected = dependents(graph, touched)
    # A declaration colocated with a supplier, or an output consumed
    # there, is not evidence that the check reads the supplier's code.
    suppliers = {path for path in tracked if owner(path) in affected} if affected else set()
    selected = tuple(c for c in checks if any(c.matches(path) for path in paths)
                     or any(p.fullmatch(path) for p in patterns(c.inputs) for path in suppliers))
    # The audit reads every unit's actual files. The discovery and lock
    # trials additionally consume the live workspace build configuration.
    workspace_target = None
    if touched and not regressions:
        workspace_target = "tools/software_workflow/test_crate_check.py"
        if not any(PurePosixPath(p).name in {"Cargo.toml", "package.json", "tsconfig.json"} for p in paths):
            workspace_target += "::test_audit_uses_the_record_and_resolved_graphs"
    registers = () if regressions else register_tests(changed, selected)
    return Plan(affected, selected, regressions or bool(touched), (), workspace_target, registers)


def report(plan: Plan, checks: list[Check], *, numerical_reopens: bool = False) -> None:
    if plan.fallback:
        print("Unclassified paths, all tests selected:", *plan.fallback)
    print("Test units:", *sorted(plan.units))
    print("External checks:", *(c.id for c in plan.checks))
    print("The hosted safety job requires publication safeguards on both routes.")
    print("Repository regressions:", plan.workspace_target or plan.regressions)
    if plan.register_targets:
        print("Register checks:", *plan.register_targets)
    declared = {c.id for c in checks}
    if any(c.id == "native-client" and c.output for c in checks):
        declared.add("capability-client")
    if numerical_reopens and NUMERICAL in declared:
        declared.add("reopen")
        if any(c.id == NUMERICAL for c in plan.checks):
            print("Solve from reopened inputs is included in", NUMERICAL)
    for key, kind in KINDS.items():
        if not any(name == key or (key != NUMERICAL and name.startswith(key + ".")) for name in declared):
            print(f"No check yet for {kind} ({key})")
