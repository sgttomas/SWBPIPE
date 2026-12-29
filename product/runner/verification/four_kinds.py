"""Compare the four restored input kinds on independent numerical builds."""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import tempfile

from product.checks import changeset, hygiene
from product.checks.changeset import commit, git
from product.checks.lineage import BASELINE
from product.reference.raw.sources import MODES
from . import condition_trials, four_direct, four_entries, prepare, refusal_trials, route_history, route_inventory
from . import contact_change, gap_arm, notice_transition, restored_controls, route_bindings
from .expected.combination.check import NL, OP
from .expected.population import require
from .history import SECOND, SOLVER, tree
from .preservation import group, index, miss
from .product_source import ProductBuild


def condition_statements(path, data):
    """Find statement starts in the three functions carried with the solver."""
    functions = {}
    for node in hygiene.parse_source(path, data).root_node.named_children:
        if node.type != "function_item":
            continue
        name = node.child_by_field_name("name").text.decode()
        if name in ("judge", "lower", "preview_operating_conditions"):
            require(name not in functions, "ambiguous condition solver history for " + name)
            body = node.child_by_field_name("body")
            functions[name] = {part.start_point.row + 1 for part in body.named_children
                               if part.type not in ("line_comment", "block_comment", "attribute_item")}
    return functions


def condition_split(root, head, source, solver, records):
    """Trace both outputs of the split that moved the shared records out of case solving."""
    past = changeset.history(root, BASELINE, head)
    first, move = route_history.follow(root, head, source, solver, records, past.first[source])
    # Why: A merge editing the solver looks like an addition against any parent that lacks it.
    added = {oid for _, oid in past.added.get(solver, ()) if oid != first
             and all(changeset.status(past.steps[parent, oid], solver) == "A" for parent in past.parents[oid])}
    require(len(added) <= 1, "broken history of the condition solver " + solver)
    require(added, "missing extraction or wrong record parent in condition solver history " + solver)
    split, = added
    require(past.parents[split] == [move], "wrong record parent in condition solver history")
    extracted_solver = changeset.history(root, split, head)
    changeset.strict_moves(extracted_solver, split, head, (solver,), past.steps[move, split][solver].new)
    original = git(root, "show", f"{BASELINE}:{source}")
    require(git(root, "show", f"{move}:{records}") == original, "changed condition source before the split")

    extracted = route_history.helper_origins(root, move, split, solver, records)
    # Why: At the split itself only lines already traced to the records can be their own retained witnesses.
    if split == head:
        retained = {line: line for line in extracted.values()}
    else:
        # Why: Backward blame can choose a parent with the original file but no extracted solver.
        retained = route_history.helper_origins(root, split, head, solver, solver, reverse=True)
    direct = route_history.helper_origins(root, BASELINE, head, solver, source)
    surviving = {old: new for old, new in direct.items() if retained.get(extracted.get(old)) == new}
    # Why: A shared header or a statement kept in an unrelated function cannot establish the solver's origin.
    before = condition_statements(source, original)
    separated = condition_statements(solver, git(root, "show", f"{split}:{solver}"))
    after = condition_statements(solver, git(root, "show", f"{head}:{solver}"))
    require(len(before) == 3, "missing original condition functions")
    witnesses = {}
    for name, starts in before.items():
        witnesses[name] = [[n, surviving[n]] for n in sorted(starts)
                           if extracted.get(n) in separated.get(name, ()) and surviving.get(n) in after.get(name, ())]
        require(witnesses[name], "lost condition solver history for " + name)
    return dict(solver=solver, records=records, move=move, split=split, lines=len(surviving), statements=witnesses)


def history(root, head):
    head = commit(root, head)
    git(root, "merge-base", "--is-ancestor", BASELINE, head)
    original = tree(root, BASELINE)
    conditions = "core/product_physics/src/operating_conditions.rs"
    first = SOLVER + "src/operating_conditions.rs"
    paths = {conditions: SECOND[first], "core/product_physics/src/skew.rs": SOLVER + "src/skew.rs",
             "core/solver/frame_kernel/src/restraint_basis.rs": "product/crates/solver-kernel/src/restraint_basis.rs"}
    split = condition_split(root, head, conditions, first, paths[conditions])
    for source, target in paths.items():
        if source != conditions:
            route_history.follow(root, head, source, target, target, original[source][2])
    return dict(files=paths, condition_split=split)


def side(tool, transition_base):
    tool = ProductBuild(tool)
    return dict(conditions=condition_trials.check(tool, base=transition_base),
                refusals=refusal_trials.check(tool, base=transition_base),
                lifted={} if transition_base else restored_controls.verify(tool),
                direct=four_direct.check(tool))


def start(pool, root, tools, base, head):
    transition = not route_bindings.restored(tools[0].root)
    population = route_inventory.report()
    paths = history(root, head)
    return dict(history=paths, transition=transition,
                trials=pool.submit(four_entries.compare, tools, population, transition,
                                   notice_transition.crossing(root, base, head), contact_change.crossing(root, base, head),
                                   contact_change.introduces(root, base, head, gap_arm.INTRODUCTION)),
                base=pool.submit(side, tools[0], transition), head=pool.submit(side, tools[1], False))


def anchor_readings(key, trial, groups):
    """Count the V-2 measurements once, including those already scored in the declared request."""
    cases = set(trial["cases"])
    differences = {"comb:act", "comb:lift"}
    for mode in MODES.values():
        answer = trial["modes"][mode]
        study = answer.get("anchor_rise")
        require(study and (study["request"], study["mode"]) == (key, mode), f"{key} {mode} missing V-2 study")
        by_case = index(study["cases"], lambda r: r["case"])
        by_difference = index(study["differences"], lambda r: r["case"])
        require(by_case.keys() == cases and by_difference.keys() == differences and study["prescriptions"] == 2,
                f"{key} {mode} incomplete V-2 study")
        for name, result in (by_case | by_difference).items():
            states = answer["support_states"][name] if name in cases else {}
            require(result["reference"] == OP and result["values"] == result["measurements"] == 3
                    and result["states"] == states, f"{key} {mode} incomplete V-2 reading for {name}")
    scored = index(groups, lambda r: r["case"])
    overlap = (differences | (cases - {"case:S"})) if "difference" in trial["kinds"] else set()
    require(scored.keys() == overlap, key + " changed V-2 coverage")
    for name, row in scored.items():
        require(row["reference"] == OP and row["current_passed"] and row["combination"] == (name in differences)
                and row["current_count"] == row["expected_values"] == 3, key + " incomplete V-2 package reading")
    trial["separate_checks"] = ["V-2 support states and signed responses", "two prescribed anchor rises"]
    additional = 3 * len((cases | differences) - overlap)
    trial["measurements"] += additional
    trial["expected_values"] += additional + 2
    trial["retained"] += 2
    trial["states"] += len(cases - overlap)


def readings(trials, report):
    cases = defaultdict(list)
    for case in report["cases"]:
        cases[case["request"]].append(case)
    shared = defaultdict(list)
    for action in report["details"].get("combination", {}).get("shared_actions", []):
        shared[action["request"]].append(action)
    gap_checks = {r["id"] for r in report["details"].get("loads", {}).get("solved", [])
                  if r["purpose"] == "gap state and prescribed motion"}
    for key, trial in trials.items():
        groups = cases[key]
        trial["comparisons"] = groups
        trial["new_shared_reactions"] = sum(g["measurements"] for g in shared[key])
        trial["measurements"] = sum(g["current_count"] for g in groups) + trial["new_shared_reactions"]
        trial["expected_values"] = sum(g["expected_values"] for g in groups) + trial["new_shared_reactions"]
        trial["retained"] = sum(sum(g["retained_criteria"].values()) for g in groups)
        trial["states"] = sum(len(g["states"]) for g in groups)
        if key in restored_controls.ANCHOR_RISE:
            anchor_readings(key, trial, groups)
        if key in gap_checks:
            trial["separate_checks"] = ["inactive gap", "prescribed displacement"]
            trial["retained"] += 1
            trial["expected_values"] += 1
            trial["states"] += 1
        trial["no_expected_value"] = not trial["expected_values"]
        trial["state_only"] = trial["no_expected_value"] and bool(trial["states"])
        for name, difference in trial["modes"]["sparse_interactive"].get("formed", {}).items():
            difference["expected_values"] = sum(
                g["expected_values"] for g in groups if g["reference"] == "op1b_difference_basis"
                and g["combination"] and g["case"] == name
            )
            require(not difference["held"] or not difference["expected_values"], key + " held credit")
    return [k for k, t in trials.items() if t["no_expected_value"]]


def references(report):
    details = report["details"]
    return dict(measurements=report["measurements"], missing=report["unpublished"],
                issues=report["issues"], gaps=report["coverage_gaps"], omitted=report["omitted_fields"],
                perturbations=report.get("perturbed", {}), first=report["first_applicable"],
                **{name: details.get(name) for name in ("robustness", "contact", "operands", "annular", "supplemental", "hanger", "support")})


def weak_boundaries(trials, before, after, transition):
    """Record each first product choice separately from the other mode and from replay."""
    prior = index(before["cases"], group)
    cases = {}
    for row in after["cases"]:
        key, case = row["request"], row["case"]
        if key not in trials or row["combination"] or not (row["states"] or row["alternatives"]):
            continue
        if row["reference"] == NL and row["alternatives"]:
            require((key, case) not in cases, f"{key} {case} duplicate weak reading")
            cases[key, case] = row
            continue
        for mode in MODES.values():
            observed = trials[key]["modes"][mode].get("support_states", {}).get(case)
            require(row["current_passed"] and observed == row["states"],
                    f"{key} {mode} {case} support states disagree with the checked package")
    gaps = {("project:w16nl-" + model, "load:EQUAL") for model in ("b2", "b2_positive", "b2_translated")}
    allowed = {
        "sparse_interactive": gaps | {("project:w16nl-b1_translated", "load:BOUNDARY")},
        "dense_scrutiny": gaps | {("project:w16nl-" + model, "load:BOUNDARY")
                                  for model in ("b1", "d1", "d1_translated")},
    }
    observations = {mode: [] for mode in MODES.values()}
    for mode in MODES.values():
        contacts = {(key, case): facts for key, t in trials.items()
                    for case, facts in t["modes"][mode].get("weak_contacts", {}).items()}
        require(contacts.keys() == cases.keys(), f"{mode} unmatched weak contacts {contacts.keys() ^ cases.keys()}")
        for (key, case), facts in sorted(contacts.items()):
            row = cases[key, case]
            label = f"{key} {mode} {case}"
            choices = [a["states"] for a in row["alternatives"] if not a["values"]]
            require(facts["product"] in choices and facts["replay"] in choices, label + " unrecognized weak states")
            if mode == "sparse_interactive":
                require(facts["product"] == row["states"], label + " product disagrees with package")
                if transition:
                    require(facts["replay"] == prior[group(row)]["states"], label + " changed replay state")
            if not transition or facts["product"] == facts["replay"]:
                continue
            require(trials[key]["modes"][mode]["before"]["solve"], label + " already solved at base")
            require((trials[key]["project"], case) in allowed[mode], label + " unexplained support state change")
            observations[mode].append(dict(request=key, case=case, alternatives=row["alternatives"], **facts))
    return observations


def checked_reversals(controls, lifted, trials):
    """Require an independent reading for each valid case behind a former refusal."""
    def physical(record):
        # Why: An exact prescribed value can be copied correctly even when every reaction is wrong.
        count = record.get("measurements")
        return record["reference"] and type(count) is int and 0 < count <= record["values"]

    remaining = {(key, mode) for key, modes in lifted.items() for mode in modes}
    checked = 0
    for control in controls:
        if not control["solved"]:
            continue
        key, mode = control["request"], MODES[control["mode"]]
        cases = control["exact_cases"]
        direct = control.get("direct_check")
        require(direct and (direct["input"], direct["request"], direct["mode"]) == (control["input"], key, mode)
                and control["entry"] == "value", key + " missing independent measurement of original input")
        measured = [c["case"] for c in direct["cases"] if physical(c)]
        require(cases and sorted(measured) == sorted(cases), key + " missing independent case at original entry")
        if control["assignment"] == "intact input of injected law failure":
            trial = trials[key]
            require(control["original_faults"] and mode in trial["modes"], key + " missing support-law control")
            require(all(c["reference"] == NL for c in direct["cases"]), key + " wrong independent reference")
            # Why: The package comparison alone cannot establish a dense response on the translated study.
            translated = trial["modes"][mode].get("law_check")
            require(translated == dict(direct, input=key), f"{key} {mode} missing independent translated response")
            verified = [c["case"] for c in trial["comparisons"] if c["reference"] == NL and
                        c["current_passed"] and c["current_count"] and not c["combination"]]
        else:
            require((key, mode) in remaining, f"{key} {mode} missing independent control")
            remaining.remove((key, mode))
            result = lifted[key][mode]
            verified = [c["case"] for c in result.get("operands", [result]) if physical(c)]
        require(sorted(cases) == sorted(verified), f"{key} {mode} missing independent case")
        checked += 1
    require(not remaining, f"unmatched independent controls {remaining}")
    return checked


def check_typed_sources(trials, report):
    """The package's sparse comparison must use this product's published rows."""
    scored = {key: modes["sparse_interactive"] for key, modes in trials.items()
              if "answers" in modes["sparse_interactive"]}
    require(len(scored) == 3, "missing typed inclined-support comparisons")
    for key, result in scored.items():
        rows = [r for r in report["cases"] if r["request"] == key and r["entry"] == "support"]
        require(len(rows) == 1 and rows[0]["current_passed"] and
                all(rows[0][field] == result[field] for field in ("case", "reference", "answers"))
                and rows[0]["current_count"] == result["measurements"],
                key + " typed support comparison did not use the product answer")


def finish(work, old, new, before, after, recorded, path, *, engineering=None):
    results = work["trials"].result()
    trials = results["requests"]
    check_typed_sources(results["typed_controls"], after)
    left, right = work["base"].result(), work["head"].result()
    previous = index(before["misses"], miss)
    current = index(after["misses"], miss)
    weak = weak_boundaries(trials, before, after, work["transition"])
    # Why: Only the sparse list belongs to the package comparison in preservation.assess.
    results.update(weak_boundaries=weak["sparse_interactive"], dense_weak_boundaries=weak["dense_scrutiny"],
                   base=old, head=new, transition=work["transition"], history=work["history"],
                   before=dict(**left, references=references(before)), after=dict(**right, references=references(after)),
                   engineering=engineering, recorded=recorded, criteria=after["criteria"], no_expected_value=readings(trials, after),
                   misses=[dict(before=previous.get(k), after=current.get(k)) for k in sorted(previous.keys() | current.keys())])
    results["checked_reversals"] = checked_reversals(right["refusals"]["controls"], right["lifted"], trials)
    if path:
        with path.open("x") as out:
            json.dump(results, out, allow_nan=False, indent=2, default=str)
    bad = [error for t in trials.values() for error in t.get("errors", [])]
    require(not bad, f"{len(bad)} failed inputs: {bad}")
    require(recorded == dict(requests=1839, cases=2155, values=1194056), f"CON-01 population {recorded}")
    four_direct.reconcile(left["direct"], right["direct"])
    for report in (before, after):
        require(report["perturbed"].keys() == results["by_package"].keys(), "missing package perturbation")
    formed = [d for t in trials.values() for d in t["modes"]["sparse_interactive"].get("formed", {}).values()]
    require(len(formed) == 29 and sum(d["held"] for d in formed) == 2
            and sum(d["expected_values"] for d in formed) == 24, "incomplete differences")
    require(sum(t["new_shared_reactions"] for t in trials.values()) == 60, "missing shared reactions")
    require(results["checked_reversals"] == 19, "missing control comparisons")
    require(not any(m["request"] in trials for m in current.values()), "new input missed a reference")
    extra = {}
    if "notice_preservation" in results:
        extra["notice_preservation"] = results["notice_preservation"]
    if "contact_correction" in results:
        extra["contact_correction"] = {k: v for k, v in results["contact_correction"].items() if k not in ("corrections", "typed_replay")}
    return dict(**extra, weak_boundaries=results["weak_boundaries"], dense_weak_boundaries=results["dense_weak_boundaries"],
                models=results["preserved"], mode_pairs=results["mode_pairs"], restored=len(trials),
                no_expected_value=len(results["no_expected_value"]), differences=len(formed),
                checked_reversals=results["checked_reversals"], controls=len(right["refusals"]["controls"]))


def main():
    from . import numerical

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", required=True)
    parser.add_argument("--head", default="HEAD")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    path = args.output.resolve()
    root = prepare.ROOT
    if path.is_relative_to(root) or path.exists() or not __debug__:
        parser.error("use a new output path outside the repository with assertions enabled")
    old, new = (commit(root, rev) for rev in (args.base, args.head))
    git(root, "merge-base", "--is-ancestor", old, new)
    with tempfile.TemporaryDirectory(prefix="four-kinds-") as tmp:
        result = numerical.verify(root, Path(tmp).resolve(), old, new, False, numerical.CENSUS, four_report=path)
    print(path, result["four_kinds"], result["recorded"], flush=True)


if __name__ == "__main__":
    main()
