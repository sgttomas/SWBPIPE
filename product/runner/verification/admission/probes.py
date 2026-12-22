"""Build external callers and one disposable stage observer for VER-014."""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import shutil
import subprocess
import tomllib

from product.reference.archive import encode
from product.reference.raw.sources import MODES
from product.reference.translator import typed_only

HERE = Path(__file__).resolve().parent
PHYSICS = "open_pipe_stress_product_physics"
CRATE = Path("product/crates/case-solving")
CAPTURE = Path("product/reference/capture")
BASE = "a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1"


def inputs(earlier, moved):
    def git(*args):
        return subprocess.check_output(["git", "--no-optional-locks", "--no-replace-objects", *args], cwd=earlier).strip()

    if git("rev-parse", "HEAD").decode() != BASE or git("status", "--porcelain"):
        raise ValueError(f"need a clean earlier clone at {BASE}")
    if earlier == moved or any(os.path.lexists(moved / p) for p in ("core", "validation/benchmarks")):
        raise ValueError("need an isolated moved tree without core or validation/benchmarks")


def build(root, manifest, target):
    subprocess.run(["cargo", "build", "--locked", "--release", "--jobs", "2",
                    "--manifest-path", manifest, "-p", PHYSICS, "--target-dir", target],
                   cwd=root, check=True)
    return target / "release"


def typed_refusal(row, mode, callers):
    """Use the archive's independent bit check at both ordinary typed entries."""
    request = row["request"]
    tag, bits = typed_only.marker(request)
    data = encode(request)
    left, right = [
        subprocess.check_output([probe, MODES[mode], bits, tag],
                                input=data, cwd=root)
        for root, probe in callers
    ]
    env = json.loads(right)
    recorded = row["replay"][mode]
    if (left != right or env["results"] or env["status"]["mechanics"] != "MODEL_INCOMPLETE"
            or encode(env["diagnostics"]) != encode(recorded["diagnostics"])):
        raise ValueError(f"typed refusal changed for {row['id']} {mode}")
    return right


def library(profile, name):
    matches = list((profile / "deps").glob(f"lib{name}-*.rlib"))
    if len(matches) != 1:
        raise ValueError(f"expected one {name} rlib in {profile}/deps, got {matches}")
    return matches[0]


def compile_rust(profile, source, output, crates, *options, env=None):
    args = ["rustc", "--edition=2021", "-O", source, "-L", f"dependency={profile / 'deps'}",
            "-o", output, *options]
    for name, lib in crates.items():
        args.extend(["--extern", f"{name}={lib}"])
    subprocess.run(args, check=True, env=env)


def replace_once(source, target, replacement):
    if source.count(target) != 1:
        raise ValueError(f"expected one observer site for {target!r}")
    return source.replace(target, replacement)


def copy_physics(root, crate, scratch):
    dest = scratch / crate
    shutil.copytree(root / crate / "src", dest / "src")
    for fixture in ("fixtures/diagnostics/solve_input_missing_codes.json",
                    "fixtures/model_document/friction_normal_source_kinds.json"):
        (scratch / fixture).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(root / fixture, scratch / fixture)

    return dest


def compile_physics(root, crate, profile, scratch, *options):
    dest = scratch / crate
    main = dest / "src/lib.rs"
    # Why: Match the real library feature set without enabling test dependencies.
    lib = library(profile, PHYSICS)
    fingerprint = profile / ".fingerprint" / lib.stem[3:] / f"lib-{PHYSICS}.json"
    crates = {name: library(profile, name)
              for _, name, *_ in json.loads(fingerprint.read_bytes())["deps"]}
    package = tomllib.loads((root / crate / "Cargo.toml").read_text())["package"]
    output = scratch / f"lib{PHYSICS}.rlib"
    compile_rust(profile, main, output, crates, "--crate-type=rlib", "--crate-name", PHYSICS, *options,
                 env=dict(os.environ, CARGO_PKG_NAME=PHYSICS,
                          CARGO_PKG_VERSION=package["version"], CARGO_MANIFEST_DIR=str(dest)))
    return output


def observe(moved, profile, scratch):
    """Wrap the solve's two calls, never the check's calls or load application."""
    dest = copy_physics(moved, CRATE, scratch)
    main = dest / "src/lib.rs"
    call = "pre_formation(model, materials, request_materials_supplied)"
    source = replace_once(main.read_text(), f"match {call} {{", f"match observed_formation({call}) {{")
    generation = "let loads = build_load_case_primitive_loads(model, load_case, diagnostics);"
    source = replace_once(source, generation, generation +
                          '\n    observe_stage("generation", &diagnostics[before_build..]);')
    main.write_text(source + "\n" + (HERE / "observer.rs").read_text())

    # Why: The typed input has no JSON representation and enters immediately after parsing.
    checks = dest / "src/validation/model_checks.rs"
    start = """pub fn solve_input_checks_value(actual_request: serde_json::Value) -> Result<SolveInputChecks, String> {
        let request = checked_request(actual_request)?;"""
    checks.write_text(replace_once(checks.read_text(), start, start + """
        let mut found = Self::after_parse(request)?;
        match std::env::var("VER014_FAULT").as_deref() {
            Ok("skip") => found.load_generation.retain(|d| d.code != "LOAD_INPUT_INVALID"),
            Ok("plant") => found.before_formation.push(diag(
                "diagnostic:control", "NODE_INPUT_MISSING", "blocking", "control", vec![])),
            _ => {}
        }
        Ok(found)
    }
    pub fn after_parse(request: Self) -> Result<SolveInputChecks, String> {"""))

    return compile_physics(moved, CRATE, profile, scratch)


def programs(moved, earlier_bin, moved_bin, scratch):
    if library(earlier_bin, PHYSICS).samefile(library(moved_bin, PHYSICS)):
        raise ValueError("shared case-solving library")
    shutil.copyfile(HERE / "probe.rs", scratch / "probe.rs")
    shutil.copyfile(moved / CAPTURE / "number.rs", scratch / "number.rs")
    for side, profile in (("earlier", earlier_bin), ("moved", moved_bin)):
        crates = {name: library(profile, name) for name in (PHYSICS, "serde", "serde_json")}
        compile_rust(profile, scratch / "probe.rs", scratch / side, crates)
        compile_rust(profile, moved / CAPTURE / "typed.rs", scratch / f"{side}-typed", crates)
    crates = {name: library(moved_bin, name) for name in ("serde", "serde_json")}
    crates[PHYSICS] = observe(moved, moved_bin, scratch)
    compile_rust(moved_bin, scratch / "probe.rs", scratch / "observed", crates, "--cfg", "observe")


@contextmanager
def caller(program, root, fault=""):
    """One response per request, with no reordering or result caching."""
    with subprocess.Popen([program], cwd=root, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          env=dict(os.environ, VER014_FAULT=fault)) as process:
        def run(entry, mode, request):
            process.stdin.write(encode([entry, mode, request]) + b"\n")
            process.stdin.flush()
            count = 1 if entry in ("check", "raw") else 3 if program.name == "observed" else 2
            lines = [process.stdout.readline() for _ in range(count)]
            if not all(lines):
                raise RuntimeError(f"{program} terminated early")
            return lines

        yield run
        process.stdin.close()
        if process.wait():
            raise RuntimeError(f"{program} failed")
