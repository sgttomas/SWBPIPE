"""Observe the historic recovery and displacement hooks in temporary test copies."""

import json
import os
import shutil
import subprocess
import tomllib
from pathlib import Path

from product.reference.archive import encode, inventory

from ..live import agreed, bins, builds, roots

HERE = Path(__file__).resolve().parent
NL = "w16_nonlinear_motion"
DISPLAY = """    #[cfg(observe_recovery)]
    println!("{}",serde_json::to_string(&("displacements", &load_case.id, displacements.to_vec(), &published_displacements)).unwrap());
"""
GROUP = """    #[cfg(observe_recovery)]
    for record in &recovery_records {
        for g in &record.groups {
            println!("{}",serde_json::to_string(&("group", &load_case.id, &record.member, &g.location, &g.kind, g.q)).unwrap());
        }
    }
"""
ENTRY = """
#[cfg(observe_recovery)]
fn main(){
    let raw:serde_json::Value=serde_json::from_reader(std::io::stdin()).unwrap();
    let check=LinearStaticPreviewRequest::solve_input_checks_value(raw.clone()).map(|c|(c.before_formation,c.load_generation));
    let solved=run_linear_static_preview_value_with_mode(raw,PreviewSolverMode::SparseInteractive);
    serde_json::to_writer(std::io::stdout(),&(check,solved)).unwrap();
}
"""


def build(tmp, origin, release, folder, *, historical=False):
    lib = "open_pipe_stress_product_physics"
    dest = tmp / folder
    source = origin / folder
    manifest = tomllib.loads((source / "Cargo.toml").read_text())["package"]
    assert manifest["name"] == lib and manifest["version"] == "0.2.0"
    shutil.copytree(source / "src", dest / "src")
    for file in (
        "fixtures/diagnostics/solve_input_missing_codes.json",
        "fixtures/model_document/friction_normal_source_kinds.json",
    ):
        (tmp / file).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(origin / file, tmp / file)
    entry = dest / "src/lib.rs"
    text = entry.read_text()
    for marker, extra in [
        ("corrected_displacement_tests::DISPLACEMENT_PUBLICATION_PROBE.with(", DISPLAY),
        ("tests::KD5_RECOVERY_PROBE.with(", GROUP),
    ]:
        hook = "    #[cfg(test)]\n    " + marker
        assert text.count(hook) == 1
        text = text.replace(hook, extra + hook)
    entry.write_text(text + ENTRY)
    (rlib,) = (release / "deps").glob(f"lib{lib}-*.rlib")
    fingerprint = release / ".fingerprint" / rlib.stem[3:] / f"lib-{lib}.json"
    output = tmp / "observed"
    args = [
        "rustc",
        "--crate-name",
        lib,
        "--edition=" + manifest["edition"],
        "-C",
        "opt-level=3",
        "--cfg",
        "observe_recovery",
        entry,
        "-L",
        "dependency=" + str(release / "deps"),
        "-o",
        output,
    ]
    if historical:
        args.extend(["--cfg", "swbpipe_replay"])
    for _, name, *_ in json.loads(fingerprint.read_bytes())["deps"]:
        (path,) = (release / "deps").glob(f"lib{name}-*.rlib")
        args.extend(["--extern", name + "=" + str(path)])
    env = dict(
        os.environ, CARGO_PKG_NAME=lib, CARGO_PKG_VERSION=manifest["version"], CARGO_MANIFEST_DIR=str(dest)
    )
    subprocess.run(args, env=env, cwd=dest, check=True)
    return output


def probe(tmp):
    folders = ["core/product_physics" if t.earlier else "product/crates/case-solving" for t in builds]
    observations = []
    for i, (origin, release, folder) in enumerate(zip(roots, bins, folders, strict=True)):
        work = tmp / str(i)
        executable = build(work, origin, release, folder)
        driver = getattr(builds[i], "replay", None)
        replay = build(work / "historical", origin, driver.bin, folder, historical=True) if driver else None
        side = {}
        for item in inventory():
            if NL not in item["packages"] or not item.get("group"):
                continue
            data = encode(item["request"])
            expected = builds[i].invoke("value", data=data)
            caller = replay if driver and builds[i].historical(item["request"]) else executable
            rows = subprocess.check_output([caller], input=data, cwd=work).splitlines()
            key = item["id"]
            if expected != rows[-1]:
                raise ValueError((key, "observer changed envelope"))
            side[key] = [json.loads(row) for row in rows[:-1]]
        print("unaltered", folder, len(side), "observations", sum(map(len, side.values())), flush=True)
        observations.append(side)
    if not agreed(observations):
        raise ValueError("old/new internal readings differ")
    return observations
