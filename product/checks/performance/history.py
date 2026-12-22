"""Follow the carried files and inspect the committed runner and its window dependencies."""
import ast
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import sys
from tempfile import TemporaryDirectory

from product.checks import changeset, safeguards
from product.checks.lineage import BASELINE
from product.runner.verification.history import history, tree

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
                if path in (HERE + "build.py", HERE + "selection_trials.py") and module == "product.checks":
                    continue
                if not module.isidentifier():
                    raise ValueError("Unexpected Python dependency " + module)
                yield HERE + module + ".py"
            if isinstance(node, ast.Constant) and isinstance(node.value, str) and node.value.endswith((".py", ".c")):
                if "/" in node.value:
                    raise ValueError("Unexpected tool path")
                yield HERE + node.value


def inspect():
    head = changeset.commit(ROOT, "HEAD")
    current, earlier = tree(ROOT, head), tree(ROOT, BASELINE)
    moves = {name: history(ROOT, BASELINE, head, OLD + name, HERE + name, earlier[OLD + name][2])
             for name in CARRIED}
    pending = {name for name in current if name.startswith((HERE, "product/crates/results/kinds/"))}
    pending.add("product/reference/rack/generated/rack.json")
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
        if name != HERE + "history.py":
            pending.update(references(name, inputs[name]))
    if f'const instrument = "{HERE}perf.mjs"' not in inputs[HERE + "perf.mjs"]:
        raise ValueError("Wrong instrument")

    def trace(name):
        log = changeset.git(ROOT, "log", "--follow", "--format=", "--name-status",
                            BASELINE + ".." + head, "--", name).decode().splitlines()
        return name, sorted({part for line in log for part in line.split("\t") if part.startswith(OLD)})

    with ThreadPoolExecutor(max_workers=4) as pool:
        origins = dict(pool.map(trace, sorted(inputs)))
    for name in CARRIED:
        if origins[HERE + name] != [OLD + name]:
            raise ValueError("Broken history for " + name)
    with TemporaryDirectory() as scratch:
        binary = safeguards.build_linter(Path(scratch))
        checks = safeguards.lint(binary, inputs)
        for name, text in inputs.items():
            if safeguards._content(binary, text, name, checks[name]):
                raise ValueError("Repository scan failed on " + name)
    print(json.dumps(dict(head=head, moves=moves, checked=len(inputs), origins=origins)))


if __name__ == "__main__":
    inspect()
