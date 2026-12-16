"""Build and drive the checked revision in a private, disposable product installation."""
import argparse
from collections import defaultdict
from hashlib import sha256
import json
import os
from pathlib import Path
import secrets
import subprocess
import tempfile

from product.checks import assurance_run, verdict, workspace


def executable(output: str, target: Path) -> Path:
    programs = []
    for line in output.splitlines():
        message = json.loads(line)
        if (message.get("reason") == "compiler-artifact" and message.get("executable")
                and message["target"]["name"] == "swbpipe-app" and "bin" in message["target"]["kind"]
                and "native-smoke" in message["features"]):
            programs.append(Path(message["executable"]).resolve())
    if len(programs) != 1 or not programs[0].is_relative_to(target.resolve()):
        raise ValueError("Expected one new product executable built with the window hook")
    return programs[0]


def build(product: Path, target: Path) -> Path:
    workspace.install_window(product)
    subprocess.run(["node", "node_modules/typescript/bin/tsc", "--build", "window/shell"], cwd=product, check=True)
    subprocess.run(["node", "window/shell/scripts/window.mjs", "app/bootstrap"], cwd=product, check=True)
    env = verdict.isolate_cargo(dict(os.environ, CARGO_TARGET_DIR=str(target)))
    output = subprocess.check_output(
        ["cargo", "build", "--locked", "-p", "swbpipe-app", "--features", "native-smoke",
         "--config", "profile.dev.debug=false", "--message-format=json-render-diagnostics"],
        cwd=product, env=env, text=True)
    return executable(output, target)


def verify(result, built, steps: Path) -> int:
    files = {}
    for path in steps.glob("*/*.json"):
        document = json.loads(path.read_bytes())
        if document.get("window") == "product":
            files[path.relative_to(steps.parent).as_posix()] = document["steps"]
    first = "steps/DEL-10-06/opening.json"
    if first not in files:
        raise ValueError("Missing the first product step")
    if (result["window"] != "product" or result["head"] != built["head"] or result["invocation"] != built["invocation"]
            or not result["launches"] or not result["steps"] or result["launches"][0]["file"] != first
            or result["steps"][0]["file"] != first):
        raise ValueError("Product-window evidence does not match this build and invocation")
    launches = defaultdict(list)
    for file, sequence in files.items():
        ids = []
        for step in sequence:
            if "restart" in step:
                launches[file].append((ids, step["restart"]))
                ids = []
            else:
                ids.append(step["id"])
        launches[file].append((ids, "quit"))
    observed_files = defaultdict(list)
    processes = {}
    for index, launch in enumerate(result["launches"], 1):
        if (launch["executable"] != built["sha256"] or launch["failures"]
                or launch["identity"]["title"] != "SWBPIPE" or "read_capabilities" not in launch["identity"]["capabilities"]):
            raise ValueError("Wrong or failed product launch")
        if launch["launch"] != index or type(launch["pid"]) is not int or launch["pid"] < 1:
            raise ValueError("Invalid process or launch identity")
        status = (None, "SIGKILL") if launch["ending"] == "kill" else (0, None)
        if (launch["status"], launch["signal"]) != status:
            raise ValueError("Wrong product exit")
        file = launch["file"]
        action_ids = [row["id"] for row in launch["actions"]]
        observed_files[file].append((action_ids, launch["ending"]))
        for row in launch["actions"]:
            processes[file, row["id"]] = launch["pid"]
            if "solve" in row and row["solve"]["native"]["worker"] == launch["pid"]:
                raise ValueError("The solve did not use a separate process")
    if observed_files != launches:
        raise ValueError("Missing or unexpected product launches")
    expected = {(file, step["id"]): step for file, steps in files.items() for step in steps if "restart" not in step}
    for row in result["steps"]:
        step = expected.pop((row["file"], row["id"]))
        if (row["status"] != "passed" or row["falsified"] != "failed" or row["piece"] != row["file"].split("/")[1]
                or row["requirements"] != step["requirements"] or row["items"] != step["items"]):
            raise ValueError("Unproved or misattributed product step")
        observed, = row["observed"]
        label, value = step["read"], step["expect"]
        if isinstance(label, dict):
            label = "Window " + label["list"]
            value = json.dumps(value, ensure_ascii=False, separators=(",", ":"))
        elif value == {"process": "launched"}:
            value = str(processes[row["file"], row["id"]])
        if observed != {"label": label, "value": value, "expected": value, "falsified": "failed"}:
            raise ValueError("Wrong product observation")
    if expected:
        raise ValueError("Missing product steps")
    return len(result["steps"])


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--results", type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[3]
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
    invocation = secrets.token_hex(16)
    with tempfile.TemporaryDirectory(prefix="product-window-") as folder:
        work = Path(folder).resolve()
        assurance_run.export(root, head, work, native_inputs=True)
        product = work / "product"
        app = build(product, work / "target")
        built = {"head": head, "invocation": invocation, "app": str(app), "sha256": sha256(app.read_bytes()).hexdigest()}
        command = ["node", "checks/real-window/product-check.mjs", head, invocation, str(work / "results.json")]
        subprocess.run(command, input=json.dumps(built), cwd=product, text=True, check=True)
        result = json.loads((work / "results.json").read_bytes())
        count = verify(result, built, product / "checks/real-window/steps")
        if args.results:
            with args.results.open("x", encoding="utf8") as stream:
                json.dump(result, stream, ensure_ascii=False, indent=2)
                stream.write("\n")
        print(json.dumps({"passed": count, "failed": 0, "skipped": 0}))


if __name__ == "__main__":
    main()
