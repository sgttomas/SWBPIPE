"""Build two fresh numerical reference runners without shared targets or test features."""
import argparse
import json
from pathlib import Path
import subprocess
import tomllib

from product.checks import changeset
from product.reference.capture.suites import REVISION, ROOT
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


def compile_runner(root, target, path="product/runner"):
    target.mkdir()
    subprocess.run(["cargo", "build", "--locked", "--release", "--manifest-path",
                    root / path / "Cargo.toml", "--target-dir", target], cwd=root, check=True)
    probes(target / "release")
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
        compile_runner(root, folder / f"{root.name}-build", path)
    check_locks(earlier, moved)
    check_bindings(earlier, moved / "product", folder / "moved-build/release")


def check_bindings(earlier, product, profile):
    """Require the runtime dependency, the compiled source and its original bytes together."""
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--all-features", "--format-version=1"], cwd=product))
    local = {p["id"]: Path(p["manifest_path"]).resolve().parent.relative_to(product).as_posix()
             for p in metadata["packages"] if p["source"] is None}
    graph = {local[p["id"]]: {local[d] for d in p["dependencies"] if d in local}
             for p in metadata["resolve"]["nodes"] if p["id"] in local}
    for name in ("mechanics", "stress", "nonlinear", "user_loads"):
        consumer = "runner/bindings/mechanics" if name == "user_loads" else "runner"
        binding = f"runner/bindings/{name}"
        if binding not in graph[consumer]:
            raise ValueError(f"{consumer} lacks {binding}")
        origin = Path("core/loads" if name == "user_loads" else "validation/benchmarks") / name
        manifest = tomllib.loads((earlier / origin / "Cargo.toml").read_text())
        crate = manifest["package"]["name"]
        binding_name = tomllib.loads((product / binding / "Cargo.toml").read_text())["package"]["name"]
        if binding_name != crate:
            raise ValueError(f"changed benchmark identity {crate}")
        artifact = library(profile, crate)
        report = artifact.with_name(artifact.stem[3:] + ".d")
        sources = {(product / line[:-1].replace("\\ ", " ")).resolve()
                   for line in report.read_text().splitlines() if line.endswith(".rs:")}
        source = product / "reference" / origin / "src/lib.rs"
        if sources != {source, product / binding / "src/lib.rs"}:
            raise ValueError(f"unexpected compiled benchmark sources {sources}")
        if source.read_bytes() != (earlier / origin / "src/lib.rs").read_bytes():
            raise ValueError(f"changed reference source {name}")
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


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--first-product", action="store_true",
                        help="verify the first moved solver used by the initial hosted comparison")
    args = parser.parse_args()
    prepare(args.directory.resolve(), first_product=args.first_product)
