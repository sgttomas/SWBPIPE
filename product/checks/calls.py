"""Check D-8 calls in source, with concrete generic uses from Cargo consumers."""

from collections import Counter, defaultdict
import json
import os
from pathlib import Path
import subprocess
import tempfile

from . import order


def _run(args, cwd, env):
    result = subprocess.run(args, cwd=cwd, env=env, text=True, capture_output=True)
    if result.returncode:
        errors = [line for line in result.stdout.splitlines() if '"compiler-message"' in line]
        raise ValueError(f"D-8 {args[0]} failed\n{result.stderr}\n" + "\n".join(errors))
    return result.stdout


def _compile(directory, env):
    version = _run(["rustc", "--version"], directory, env).strip()
    if version != "rustc 1.97.1 (8bab26f4f 2026-07-14)":
        raise ValueError(f"D-8 requires rustc 1.97.1 with rustc-dev, found {version}")
    wrapper = directory / "rust_calls"
    # rustc_private only for the checker. Never pass this variable to Cargo.
    _run(["rustc", "--edition=2024", "--crate-name", "rust_calls",
          "-C", "rpath=yes", Path(__file__).with_name("rust_calls.rs").resolve(),
          "-o", wrapper], directory, dict(env, RUSTC_BOOTSTRAP="rust_calls"))
    return wrapper


def _providers(parts, packages):
    # Cargo's package identity survives dependency aliases. Only packages
    # whose provenance is a registry are known non-product dependencies.
    result = dict(parts)
    for package in packages:
        root = Path(package["manifest_path"]).resolve().parent
        if order.is_engine(package["name"], package.get("source")):
            result[root] = order.ENGINE
        elif (package["source"] or "").startswith(("registry+", "sparse+")):
            result.setdefault(root, None)
    return result


def _workspace(product, unit, parts, env):
    data = json.loads(_run(["cargo", "metadata", "--locked", "--format-version=1",
                            "--all-features"], product, env))
    packages = {p["id"]: p for p in data["packages"]}
    roots = {k: Path(p["manifest_path"]).resolve().parent for k, p in packages.items()}
    selected = {k for k in data["workspace_members"] if roots[k] == unit}
    if len(selected) != 1:
        raise ValueError(f"D-8 expected a single workspace member at {unit}")
    # A public generic in the joint crate may be instantiated only by an
    # integration test, a direct user or a user of a re-export.
    while True:
        more = {n["id"] for n in data["resolve"]["nodes"]
                if selected.intersection(n["dependencies"])} - selected
        if not more:
            break
        if not more.issubset(data["workspace_members"]):
            raise ValueError("D-8 consumer outside the product workspace")
        selected.update(more)
    return [packages[k] for k in sorted(selected)], _providers(parts, packages.values())


def _check_build(product, unit, parts, owns, dependencies, paths, restricted, env, options, targets):
    with tempfile.TemporaryDirectory() as directory:
        reports = Path(directory).resolve()
        env = dict(env, CALL_REPORTS=str(reports), CARGO_TARGET_DIR=str(reports / "target"))
        args = ["cargo", "build", "--quiet", "--locked", "--all-targets",
                "--message-format=json", *options]
        for package in targets:
            args.extend(("-p", package["name"]))
        messages = _run(args, product, env).splitlines()
        return _audit(messages, reports, product, unit, parts, owns, dependencies, paths,
                      restricted, Path(env["CALL_SYSROOT"]), targets)


def _audit(messages, reports, product, unit, parts, owns, dependencies, paths, restricted, sysroot, targets):
    selected = {p["id"] for p in targets}
    artifacts = {}
    expected = Counter()
    sources = {}
    modes = set()
    for msg in map(json.loads, messages):
        if msg["reason"] != "compiler-artifact":
            continue
        root = Path(msg["manifest_path"]).resolve().parent
        for name in msg["filenames"]:
            artifacts[Path(name).resolve()] = root
        if msg["package_id"] in selected:
            source = Path(msg["target"]["src_path"]).resolve()
            sources[source] = root
            expected[source, msg["profile"]["test"]] += 1
            if root == unit and "lib" in msg["target"]["kind"]:
                modes.add((msg["profile"]["test"], "exact-operation-count" in msg["features"]))
    for p in targets:
        for target in p["targets"]:
            if Path(target["src_path"]).resolve() not in sources:
                raise ValueError(f"D-8 target not built: {target['src_path']}")

    def owner(file):
        if not file or (path := (product / file).resolve(strict=True)) not in owns:
            raise ValueError(f"D-8 unassigned source {file!r}")
        return owns[path]

    generic = defaultdict(set)
    instances = []
    conditions = set()
    actual = Counter()
    observed, needs, resolved = set(), set(), set()
    for report in reports.glob("[0-9]*"):
        rows = [line.split("\t") for line in report.read_text(encoding="utf-8").splitlines()]
        kind, source, mode = rows[0]
        if kind != "unit" or mode not in ("normal", "test"):
            raise ValueError(f"D-8 malformed analysis for {source}")
        source = (product / source).resolve()
        actual[source, mode == "test"] += 1
        if rows[-1] != ["complete"]:
            raise ValueError(f"D-8 partial compiler report for {source}")
        for kind, *fields in rows[1:-1]:
            if kind == "file":
                file, = fields
                owner(file)
                observed.add((product / file).resolve())
            elif kind == "cfg":
                file, text = fields
                conditions.add(text)
                if text not in {
                    'cfg(test)', 'cfg(not(test))', 'cfg_attr(rustfmt,rustfmt::skip)',
                    'cfg(any(test,feature="exact-operation-count"))',
                    'cfg(not(any(test,feature="exact-operation-count")))',
                }:
                    raise ValueError(f"D-8 unsupported conditional in {file}: {text}")
            elif kind == "generic":
                name, at, file, pos = fields
                generic[name, at].add(f"{file}:{pos}")
            elif kind == "instance":
                name, at, *sites = fields
                instances.append(((name, at), set(sites)))
            elif kind == "needs":
                file, pos = fields
                needs.add((file, pos))
            elif kind in ("call", "incoming"):
                file, pos, artifact, dest = fields
                if kind == "call":
                    caller = owner(file)
                resolved.add((file, pos))
                if not artifact:
                    root = sources[source]
                elif Path(artifact).is_relative_to(sysroot):
                    continue
                else:
                    # Cargo may report the top-level .rlib and its hashed
                    # .rmeta while rustc names the corresponding hashed .rlib.
                    path = Path(artifact)
                    root = artifacts.get(path) or artifacts[path.with_suffix(".rmeta")]
                if kind == "incoming":
                    caller = parts.get(root)
                    if caller is None:  # Non-product test driver
                        continue
                    target = owner(dest)
                else:
                    target = owner(dest) if root == unit else parts[root]
                    if target is None:
                        continue
                if (caller, target) == restricted:
                    allowed = (product / file).resolve() in paths
                else:
                    allowed = caller == target or target in dependencies[caller]
                if not allowed:
                    raise ValueError(f"D-8 {file}:{pos} {caller} -> {target} forbidden")
            else:
                raise ValueError(f"D-8 cannot resolve call {fields}")
    if actual != expected or not expected:
        raise ValueError(f"D-8 missing or unexpected analysis: {expected - actual} {actual - expected}")
    if owns.keys() != observed:
        raise ValueError(f"D-8 source not analyzed: {owns.keys() - observed}")
    if needs - resolved:
        raise ValueError(f"D-8 unresolved generic calls: {sorted(needs - resolved)}")
    for body, seen in instances:
        if generic[body] - seen:
            raise ValueError(f"D-8 unobserved downstream call: {generic[body] - seen}")
    return modes, conditions


def check(product: Path, unit: Path, parts: dict[Path, str], owns: dict[Path, str],
          dependencies: dict[str, set[str]], paths: set[Path], restricted: tuple[str, str]):
    """Only for the live joint unit or a planted D-8 fixture."""
    files = set(unit.rglob("*.rs"))
    if files != owns.keys() or set(owns.values()) != set(restricted):
        raise ValueError(f"D-8 incomplete source assignments: {files ^ owns.keys()}")
    env = os.environ.copy()
    for name in ("RUSTC_BOOTSTRAP", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER"):
        env.pop(name, None)
    try:
        with tempfile.TemporaryDirectory() as temp:
            env["RUSTUP_TOOLCHAIN"] = "1.97.1"
            wrapper = _compile(Path(temp).resolve(), env)
            sysroot = _run(["rustc", "--print", "sysroot"], product, env).strip()
            targets, parts = _workspace(product, unit, parts, env)
            roots = [str(Path(p["manifest_path"]).resolve().parent) for p in targets]
            env.update(RUSTC_WORKSPACE_WRAPPER=str(wrapper), CALL_UNIT=str(unit),
                       CALL_TARGETS=os.pathsep.join(roots), CALL_SYSROOT=str(Path(sysroot).resolve()))
            options = [[]]
            if any(p["features"] for p in targets):
                options.append(["--all-features"])
            if any("default" in p["features"] for p in targets):
                options.append(["--no-default-features"])
            modes, conditions = set(), set()
            for flags in options:
                compiled, found = _check_build(product, unit, parts, owns, dependencies,
                                               paths, restricted, env, flags, targets)
                modes.update(compiled)
                conditions.update(found)
            if any("test" in c for c in conditions) and {t for t, _ in modes} != {True, False}:
                raise ValueError("D-8 missing normal or test cfg coverage")
            if any("feature=" in c for c in conditions):
                if not {(False, False), (False, True)} <= modes:
                    raise ValueError("D-8 cannot prove exact-operation-count cfg coverage")
    except (OSError, IndexError, KeyError, TypeError) as exc:
        raise ValueError(f"D-8 analysis unavailable or incomplete: {exc}") from exc
