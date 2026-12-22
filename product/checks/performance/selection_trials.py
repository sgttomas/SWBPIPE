"""Exercise the rack regression selection without building or launching the application."""
import argparse
from dataclasses import replace
import json
from pathlib import Path

from product.checks import changeset, selection, structure

ROOT = Path(__file__).resolve().parents[3]
READER = "rack-performance"
MODULES = (*range(2, 9), 13, 14, 18, 19, 23)


def population(parts, tracked, checks):
    def files(prefix):
        found = {name for name in tracked if name.startswith(prefix + "/")}
        if not found:
            raise ValueError("No committed inputs under " + prefix)
        return found

    groups = {}
    for number in MODULES:
        module = f"MOD-{number:02}"
        groups[module] = files("product/" + parts[module].path)
    features = "product/" + parts["MOD-25"].path + "/src/features/"
    for name in ("results", "result-export"):
        groups[name] = files(features + name)
    if features + "results/panel.json" not in groups["results"]:
        raise ValueError("Missing results panel")
    generator, = [check for check in checks if check.id == "rack" and check.output]
    groups["model"] = files(generator.output)
    groups["generator"] = {name for name in generator.inputs if name in tracked
                           and name.startswith("product/reference/rack/") and name.endswith(".py")}
    if not groups["generator"] or not groups["generator"].intersection(generator.argv):
        raise ValueError("Missing committed rack generator")
    return groups


def exercise(groups, graph, checks, locations):
    reader, = [check for check in checks if check.id == READER]
    without = [check for check in checks if check.id != READER]
    for path in sorted(set.union(*groups.values())):
        # Why: An unrelated sibling in a supplier unit can mask an omitted declaration input.
        def selected(entries):
            return selection.select(graph, entries, {path}, {path}, locations=locations)

        plan = selected(checks)
        if plan.fallback or reader not in plan.checks:
            raise ValueError(f"{path} did not select {READER} through its declaration")
        if any(check.id == READER or check.argv == reader.argv for check in selected(without).checks):
            raise ValueError(f"{path} still selects the regression after removing its declaration")


def controls(groups, graph, checks, locations):
    fixture = selection.Check(READER, "product/checks/performance/swbpipe-checks.json",
                              ("stand-in",), ("product/**",))
    others = [check for check in checks if check.id != READER]
    exercise(groups, graph, [*others, fixture], locations)
    panel = next(path for path in groups["results"] if path.endswith("/panel.json"))
    addition = panel.removesuffix("panel.json") + "nested/new-table.tsx"
    future = {"results": {addition}}
    exercise(future, graph, [*others, fixture], locations)
    for path in [addition, *[min(files) for files in groups.values()]]:
        for candidates in ([replace(fixture, inputs=("product/elsewhere/**",))],
                           [fixture, replace(fixture, id="second-registration")]):
            try:
                exercise({"missing": {path}}, graph, [*others, *candidates], locations)
            except ValueError as error:
                if path not in str(error):
                    raise
            else:
                raise ValueError("Missed a broken declaration for " + path)


def check(*, stand_in=False):
    head = changeset.commit(ROOT, "HEAD")
    parts, locations = structure.parse(structure.source(ROOT, head))
    graph = {p.path: {parts[key].path for key in p.dependencies} for p in parts.values()}
    names = changeset.git(ROOT, "ls-tree", "--name-only", "-rz", head, "--", "product")
    tracked = set(names.decode().split("\0")) - {""}
    checks = []
    for path in sorted(tracked):
        if path.endswith("/" + selection.DECLARATION):
            checks.extend(selection.parse(path, changeset.git(ROOT, "show", head + ":" + path).decode()))
    groups = population(parts, tracked, checks)
    if stand_in:
        controls(groups, graph, checks, locations)
    else:
        if not any(check.id == READER for check in checks):
            raise ValueError("Missing rack-performance registration")
        exercise(groups, graph, checks, locations)
    return {name: len(files) for name, files in groups.items()}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--controls", action="store_true", help="exercise only the stand-in declaration")
    args = parser.parse_args()
    print(json.dumps({"stand_in": args.controls, "paths": check(stand_in=args.controls)}))
