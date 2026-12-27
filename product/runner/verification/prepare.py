"""Build two fresh numerical reference runners without shared targets or test features."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tomllib

from product.checks import changeset
from product.reference.capture.suites import REVISION, ROOT
from . import programs
from .admission.probes import PHYSICS, compile_rust, inputs, library

HERE = Path(__file__).resolve().parent
REFERENCE = ROOT / "product/reference"
FIRST_PRODUCT = "4fb5dfe376ca6f7349e9b274016225e30ce38912"


def export(root, revision, destination):
    destination.mkdir()
    with subprocess.Popen(["git", "--no-replace-objects", "archive", revision, "--", ".",
                           ":(exclude)core/", ":(exclude)validation/benchmarks/"],
                          cwd=root, stdout=subprocess.PIPE) as archive:
        subprocess.run(["tar", "-xf", "-", "-C", destination], stdin=archive.stdout, check=True)
        if archive.wait():
            raise ValueError("could not export the moved tree")
    if any((destination / path).exists() for path in ("core", "validation/benchmarks")):
        raise ValueError("earlier sources in product checkout")


def compile_runner(root, target, path="product/runner", *, original=REFERENCE, jobs=None):
    if path == "product/runner":
        check_bindings(original, root / "product", None)
    target.mkdir()
    command = ["cargo", "build", "--locked", "--release", "--manifest-path",
               root / path / "Cargo.toml", "--target-dir", target]
    if jobs is not None:
        command.extend(["--jobs", str(jobs)])
    subprocess.run(command, cwd=root, check=True)
    if path == "product/runner":
        check_bindings(original, root / "product", target / "release")
    probes(target / "release")
    from .route_bindings import isolated

    if path == "product/runner" and isolated(root):
        compile_replay(root, target / "historical", jobs)
    programs.record(root, target)
    return target / "release"


def compile_replay(root, target, jobs=None, *, setting="swbpipe_replay"):
    """Build the original callers without enabling a switch on a product binary."""
    target.mkdir()
    cmd = ["cargo", "build", "--locked", "--release", "--manifest-path", root / "product/runner/Cargo.toml",
           "--target-dir", target]
    if jobs is not None:
        cmd.extend(["--jobs", str(jobs)])
    env = os.environ.copy()
    for flag in setting.split():
        if "CARGO_ENCODED_RUSTFLAGS" in env:
            env["CARGO_ENCODED_RUSTFLAGS"] += f"\x1f--cfg\x1f{flag}"
        else:
            env["RUSTFLAGS"] = env.get("RUSTFLAGS", "") + f" --cfg {flag}"
    subprocess.run(cmd, cwd=root, check=True, env=env)
    check_bindings(REFERENCE, root / "product", target / "release")
    probes(target / "release")
    return target / "release"


def compile_measure(root, target, jobs=None):
    """Build the callers with a switch for each certifying step, read from `SWBPIPE_OFF`."""
    compile_replay(root, target, jobs, setting="swbpipe_measure")
    compile_replay(root, target / "historical", jobs, setting="swbpipe_measure swbpipe_replay")
    programs.record(root, target)
    return target / "release"


def prepare(folder, *, first_product=False):
    if folder.is_relative_to(ROOT):
        raise ValueError("choose a new directory outside the repository")
    folder.mkdir()
    head = changeset.commit(ROOT, FIRST_PRODUCT if first_product else "HEAD")
    print(f"Earlier {REVISION}, moved {head}", flush=True)
    earlier, moved = folder / "earlier", folder / "moved"
    subprocess.run(["git", "clone", "--local", "--no-checkout", ROOT, earlier], check=True)
    subprocess.run(["git", "checkout", "--detach", REVISION], cwd=earlier, check=True)
    export(ROOT, head, moved)
    inputs(earlier, moved)
    for root, path in ((earlier, "core/runner/headless"), (moved, "product/runner")):
        compile_runner(root, folder / f"{root.name}-build", path, original=earlier)
    check_locks(earlier, moved)


def check_bindings(original, product, profile):
    """Validate the targets before building and inspect the compiler inputs afterwards."""
    product = product.resolve()
    bindings = product / "runner/bindings"
    names = {"mechanics", "stress", "nonlinear", "user_loads"}
    manifests = set(bindings.rglob("Cargo.toml"))
    if manifests != {bindings / name / "Cargo.toml" for name in names}:
        raise ValueError("expected exactly four binding packages")
    # Why: Cargo cache-lock notices can split the test runner's progress line.
    process = subprocess.run(["cargo", "metadata", "--locked", "--all-features", "--format-version=1"],
                             cwd=product, capture_output=True)
    if process.returncode:
        raise ValueError(f"binding metadata failed: {process.stderr.decode(errors='replace')[-800:]}")
    metadata = json.loads(process.stdout)
    packages = {p["id"]: p for p in metadata["packages"] if p["source"] is None}
    local = {key: Path(p["manifest_path"]).resolve().parent.relative_to(product).as_posix()
             for key, p in packages.items()}
    nodes = {local[p["id"]]: p for p in metadata["resolve"]["nodes"] if p["id"] in local}
    graph = {unit: {local[d] for d in node["dependencies"] if d in local} for unit, node in nodes.items()}
    for name in sorted(names):
        consumer = "runner/bindings/mechanics" if name == "user_loads" else "runner"
        binding = f"runner/bindings/{name}"
        edges = [(unit, dep) for unit, node in nodes.items() for dep in node["deps"]
                 if local.get(dep["pkg"]) == binding]
        if (len(edges) != 1 or edges[0][0] != consumer
                or edges[0][1]["dep_kinds"] != [dict(kind=None, target=None)]):
            raise ValueError(f"expected a single runtime edge from {consumer} to {binding}")
        package = packages[edges[0][1]["pkg"]]
        origin = Path("core/loads" if name == "user_loads" else "validation/benchmarks") / name
        manifest = tomllib.loads((original / origin / "Cargo.toml").read_text())
        crate = manifest["package"]["name"]
        if package["name"] != crate:
            raise ValueError(f"changed benchmark identity {crate}")
        root = product / binding / "src/lib.rs"
        targets = package["targets"]
        if (len(targets) != 1 or targets[0]["kind"] != ["lib"] or targets[0]["crate_types"] != ["lib"]
                or targets[0]["name"] != crate or Path(targets[0]["src_path"]).resolve() != root):
            raise ValueError(f"unexpected target or build script in {binding}")
        source = product / "reference" / origin / "src/lib.rs"
        if source.resolve() != source or source.read_bytes() != (original / origin / "src/lib.rs").read_bytes():
            raise ValueError(f"changed reference source {name}")
        expected = {source, root}
        if name == "mechanics":
            for path in (origin / "README.md", Path("validation/hand_calcs/mechanics/README.md"),
                         origin / "fixtures/tp_phys_014_canonical_analytical_payload.json"):
                data = product / "reference" / path
                if data.resolve() != data or not data.is_file() or data.read_bytes() != (original / path).read_bytes():
                    raise ValueError(f"changed reference input {path}")
                expected.add(data)
        if profile is None:
            continue
        artifact = library(profile, crate)
        report = artifact.with_name(artifact.stem[3:] + ".d")
        sources = {(product / line[:-1].replace("\\ ", " ")).resolve()
                   for line in report.read_text().splitlines() if line.endswith(":") and not line.startswith("#")}
        if sources != expected:
            raise ValueError(f"unexpected compiled benchmark sources {sources}")
    pending = ["runner/bindings/mechanics"]
    visited = set()
    while pending:
        unit = pending.pop()
        if unit == "crates/case-solving":
            raise ValueError("mechanics benchmark depends on case solving")
        if unit not in visited:
            visited.add(unit)
            pending.extend(graph[unit])


def check_locks(earlier, moved):
    def packages(file):
        return {(p["name"], p["version"], p["checksum"])
                for p in tomllib.loads(file.read_text())["package"] if "source" in p}
    old = packages(earlier / "core/runner/headless/Cargo.lock")
    new = packages(moved / "product/Cargo.lock")
    for name, version, _ in sorted(old - new):
        resolved = [v for n, v, _ in new if n == name]
        print(f"{name} {version} -> {resolved}")


def features(profile, crate):
    """Cargo names the directory for the package and the file for its library."""
    rlib = library(profile, crate)
    digest = rlib.stem.removeprefix(f"lib{crate}-")
    paths = list((profile / ".fingerprint").glob(f"*-{digest}/lib-{crate}.json"))
    if len(paths) != 1:
        raise ValueError(f"expected one fingerprint for {rlib}, got {paths}")
    return json.loads(json.loads(paths[0].read_bytes())["features"])


def probes(profile):
    for crate in ("open_pipe_stress_frame_kernel", PHYSICS):
        if features(profile, crate):
            raise ValueError(f"non-default features in the reference build of {crate}")
    for source, extra in (
        (HERE / "value.rs", ()),
        (REFERENCE / "translator/weight.rs", ()),
        (REFERENCE / "capture/typed.rs", ("serde",)),
        (HERE / "documents.rs", ("open_pipe_stress_headless_runner", "open_pipe_stress_result_export", "sha2")),
    ):
        crates = {c: library(profile, c) for c in (PHYSICS, "serde_json", *extra)}
        compile_rust(profile, source, profile / source.stem, crates)
    crates = {c: library(profile, c) for c in ("open_pipe_stress_units", "serde_json")}
    compile_rust(profile, HERE / "units.rs", profile / "units", crates)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--first-product", action="store_true",
                        help="verify the first moved solver used by the initial hosted comparison")
    args = parser.parse_args()
    prepare(args.directory.resolve(), first_product=args.first_product)
