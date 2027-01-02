"""Follow the carried files and inspect the committed runner and its window dependencies."""
import ast
import json
from pathlib import Path
import re
import sys
from tempfile import TemporaryDirectory

from product.checks import changeset, safeguards, selection
from product.checks.lineage import BASELINE
from product.runner.verification.history import tree
from . import build

ROOT = Path(__file__).resolve().parents[3]
HERE = "product/checks/performance/"
SHARED = "product/checks/real-window/"
OLD = "apps/desktop/native-smoke/"
CARRIED = ("perf.mjs", "perf-driver.js", "perf-sampler.py")


def references(path, text):
    """Local JS modules and script operands, including the driver and both Swift inputs."""
    directory = (ROOT / path).parent
    if path.endswith((".js", ".mjs")):
        if re.search(r"\b(?:import|require)\s*\(", text):
            raise ValueError("Dynamic runner dependency")
        modules = re.findall(r'''^import\s+(?:[^;\n]+?\s+from\s+)?["']([^"']+)["']''', text, re.MULTILINE)
        scripts = re.findall(r'''["']([^"'\n ]+\.(?:js|mjs|py|swift|c))["']''', text)
        for name in set(modules + scripts):
            if name.startswith("node:") or name == ".test.mjs":
                continue
            file = ROOT / name if name.startswith("product/") else directory / name
            target = file.resolve().relative_to(ROOT).as_posix()
            if target != "product/checks/node-reporter.mjs" and not target.startswith((HERE, SHARED)):
                raise ValueError("Unexpected runner dependency " + target)
            yield target
    if path.endswith(".py"):
        for node in ast.walk(ast.parse(text)):
            modules = []
            if isinstance(node, ast.ImportFrom):
                modules = [node.module or ""]
            if isinstance(node, ast.Import):
                modules = [alias.name for alias in node.names]
            for module in modules:
                if module.partition(".")[0] in sys.stdlib_module_names:
                    continue
                if path == HERE + "build.py" and module == "product.checks":
                    continue
                if not module.isidentifier():
                    raise ValueError("Unexpected Python dependency " + module)
                yield HERE + module + ".py"
            if isinstance(node, ast.Constant) and isinstance(node.value, str) and node.value.endswith((".py", ".c")):
                if "/" in node.value:
                    raise ValueError("Unexpected tool path")
                yield HERE + node.value


def trace(root, base, head, earlier, inputs):
    """Read the exact moves and every candidate predecessor on all parent edges."""
    moves = {}
    for name in CARRIED:
        source, target = OLD + name, HERE + name
        initial = earlier[source][2]
        found = changeset.moves_made(root, base, head, source, target, initial)
        if len(found) != 1 or list(found.values()) != [initial]:
            raise ValueError("No unique intact P-56 move for " + name)
        moves[name] = next(iter(found))
    origins = {}
    for name in sorted(inputs):
        names = changeset.earlier_names(root, base, head, name)
        origins[name] = sorted(path for path in names if path.startswith(OLD))
    for name in CARRIED:
        if origins[HERE + name] != [OLD + name]:
            raise ValueError("Broken history for " + name)
    return moves, origins


def inspect():
    head = changeset.commit(ROOT, "HEAD")
    current, earlier = tree(ROOT, head), tree(ROOT, BASELINE)
    pending = {name for name in current if name.startswith((HERE, "product/crates/results/kinds/"))}
    pending.add("product/reference/rack/generated/rack.json")
    # Why: Loading the builder also loads its current window assembler and native launch dependencies.
    shared = {Path(module.__file__).relative_to(ROOT).as_posix()
              for key, module in tuple(sys.modules.items())
              if key.startswith(("product.", "tools.")) and getattr(module, "__file__", None)}
    shared.update(("product/window/shell/scripts/window.mjs", "product/app/tauri.conf.json",
                   "product/package-lock.json", "product/checks/window.mjs"))
    if build.ROOT != ROOT or not shared <= current.keys():
        raise ValueError("Missing committed build dependency")
    pending.update(shared)
    inputs = {}
    while pending:
        name = pending.pop()
        if name in inputs:
            continue
        file = ROOT / name
        if name not in current or current[name][0] not in ("100644", "100755") or file.resolve() != file:
            raise ValueError("Uncommitted or linked input " + name)
        data = changeset.git(ROOT, "show", head + ":" + name)
        if file.read_bytes() != data or list(safeguards.leaks.credential_hits(data)):
            raise ValueError("Changed input or credential in runner dependency")
        inputs[name] = data.decode()
        if name.startswith(HERE) and name != HERE + "history.py" or (
                name.startswith(SHARED) and name.endswith((".js", ".mjs"))):
            pending.update(references(name, inputs[name]))
    if f'const instrument = "{HERE}perf.mjs"' not in inputs[HERE + "perf.mjs"]:
        raise ValueError("Wrong instrument")

    if any(OLD + name in current for name in CARRIED):
        raise ValueError("A moved instrument source is still at its old path")
    # Why: A new input can work in this run but silently miss its next change.
    path = HERE + selection.DECLARATION
    reader, = (entry for entry in selection.parse(path, inputs[path]) if entry.id == "p56-controls")
    if reader.argv != ("node", HERE + "controls.mjs") or reader.output or reader.requirements:
        raise ValueError("Expected the offline instrument controls")
    sources = {name for name in current if name.startswith("product/checks/protected_content_linter/")}
    sources.update(OLD + name for name in CARRIED)
    if missing := sorted(name for name in sources.union(inputs) if not reader.matches(name)):
        raise ValueError("Unregistered instrument input " + missing[0])

    moves, origins = trace(ROOT, BASELINE, head, earlier, inputs)
    with TemporaryDirectory() as scratch:
        binary = safeguards.build_linter(Path(scratch))
        checks = safeguards.lint(binary, inputs)
        for name, text in inputs.items():
            if safeguards._content(binary, text, name, checks[name]):
                raise ValueError("Repository scan failed on " + name)
    print(json.dumps(dict(head=head, moves=moves, checked=len(inputs), origins=origins)))


if __name__ == "__main__":
    inspect()
