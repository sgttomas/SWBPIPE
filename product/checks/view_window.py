"""Observe a private build at the result reader and at completed scene submissions."""
from base64 import b64decode
from hashlib import sha256
from importlib import import_module
import json
from pathlib import Path
import subprocess
import tempfile

from product.checks import assurance_run, changeset

ROOT = Path(__file__).resolve().parents[2]
WINDOW = import_module("product.checks.real-window.product_window")
SCENE = import_module("product.checks.real-window.scene")
BASELINE = "a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1"
EARLIER = "apps/desktop/src/features/viewport"
LOCATION = "product/window/view3d/src"


def history(head):
    def git(*args):
        return changeset.git(ROOT, *args).decode().strip()

    paths = git("ls-tree", "-r", "--name-only", f"{BASELINE}:{EARLIER}").splitlines()
    if len(paths) != 72 or git("ls-tree", head, "--", EARLIER):
        raise ValueError("Wrong earlier viewport population or old path still present")
    move, = git("log", "--format=%H", f"{BASELINE}..{head}", "--", EARLIER).splitlines()
    before = git("rev-parse", f"{BASELINE}:{EARLIER}")
    after = git("rev-parse", f"{move}:{LOCATION}")
    if before != after:
        files = git("diff", "--no-ext-diff", "--no-renames", "--name-only", before, after, "--")
        raise ValueError(f"Viewport files changed during the move: {files}")
    for name in paths:
        path = f"{LOCATION}/{name}"
        trail = git("log", "--follow", "--name-only", "--format=", head, "--", path)
        if f"{EARLIER}/{name}" not in trail.splitlines():
            raise ValueError(f"The move of {name} lost its history")
    print(f"Followed {len(paths)} earlier viewport files through {move}")


def instrument(product):
    from .view_revisions import install as install_revisions
    from .view_sample import install as install_sample

    install_sample(product, SCENE.after)
    install_revisions(product, SCENE.after)
    # Why: A completed worker can return diagnostics and zero rows. Read the held frame's own context.
    SCENE.after(product / "app/src/publication.rs", "let data = table.page(&query)?;", """
            let path = std::path::PathBuf::from(std::env::var_os("SWBPIPE_NATIVE_SMOKE_REPORT").unwrap());
            if path.file_name() == Some(std::ffi::OsStr::new("guide.json")) {
                let context: Value = serde_json::from_str(saved.context()).unwrap();
                let event = serde_json::json!({"identity":data.identity, "context":context});
                std::fs::write(path.with_extension("diagnostics"), event.to_string()).unwrap();
            }""")
    # Why: IPC text loses the pre-serialization binary64 representation.
    publish = "let mut array = crate::wire::value(data);"
    SCENE.replace(product / "app/src/services/read_view_array.rs", publish, """
            {
                use std::io::Write;
                let target = std::path::PathBuf::from(std::env::var_os("SWBPIPE_NATIVE_SMOKE_REPORT").unwrap())
                    .with_extension("readings");
                let mut stream = std::fs::OpenOptions::new().create(true).append(true).open(target).unwrap();
                let bits: Vec<_> = data.entries.iter().map(|item| (
                    item.source.ordinal, item.source.row.value.map(f64::to_be_bytes),
                    item.si_value.map(f64::to_be_bytes)
                )).collect();
                let event = serde_json::json!({"current": current, "kind": kind, "array": &data, "bits": bits});
                writeln!(stream, "{event}").unwrap();
            }
            """ + publish)
    SCENE.after(product / "window/view3d/src/display.ts", "const colours = overlays.colours;", """
    const movement = overlays.deformation;
    Object.assign(r.renderer.domElement, {drawingDeformation:movement && {
      factor:movement.factor, phase:movement.phase,
      offsets:Object.fromEntries(movement.offsets),
      positions:Object.fromEntries(movement.nodePositions),
      sources:Object.fromEntries([...movement.readings].map(([node,components])=>
        [node,components.map(component=>component.reading.row.id)]))
    }});""")
    SCENE.capture(product, pictures=True)
    # Why: The colour key can change even when the renderer omitted the fitting.
    SCENE.after(product / "window/view3d/src/display.ts", "Object.assign(canvas,{drawingObservation:scene});", """
        if (Reflect.get(window,"inspectStations")) {
          const contours: object[] = [];
          resource.resultLayer.traverseVisible(object=>{
            if (!(object instanceof THREE.Mesh) || object.name!=="viewport-result-contour") return;
            const paint=object.material;
            if (Array.isArray(paint) || !paint.visible || !paint.vertexColors || !paint.colorWrite || !(paint.opacity>0)) return;
            const colour=object.geometry.getAttribute("color");
            const faces=object.geometry.getIndex();
            if (!colour || !faces || !(object.geometry.drawRange.count>0)) return;
            const shades=new Set<string>();
            for (let i=0;i<faces.count;i++) {
              const j=faces.getX(i);
              shades.add([colour.getX(j),colour.getY(j),colour.getZ(j)].join(","));
            }
            contours.push({members:object.userData.viewportContourMembers,shades:shades.size});
          });
          Object.assign(canvas,{drawingContours:{sequence,contours}});
        }""")


def install(work, head):
    product = assurance_run.export(ROOT, head, work, native_inputs=True)
    instrument(product)
    program = WINDOW.build(product, work / "target")
    built = dict(head=head, app=str(program), sha256=sha256(program.read_bytes()).hexdigest())
    (work / "application.json").write_text(json.dumps(built))


def run(work):
    from .view_readings import check
    from .view_drawing import check_drawing
    from .view_offset import check_offsets
    from .view_spans import check_spans
    from .view_reactions import check_reactions
    from .view_overlays import check_overlays
    from .view_revisions import check_revisions, review_images
    product = work / "product"
    # Why: The disposable export excludes the decomposition documents.
    registers = subprocess.check_output(["python3", "-B", ROOT / "product/checks/real-window/registers.py"])
    subprocess.run(["node", "window/view3d/test/drawing.mjs", "--observe", work],
                   cwd=product, input=registers, check=True)
    docs = []
    cases = []
    for number, tag in enumerate(("built", "reopened"), 1):
        report = json.loads((work / f"launch-{number}.json").read_bytes())
        rows = [json.loads(line) for line in (work / f"launch-{number}.readings").read_bytes().splitlines()]
        image = report["image"]
        if not image.startswith("data:image/png;base64,"):
            raise ValueError(f"{tag} returned no drawing")
        raw = b64decode(image.split(",", 1)[1], validate=True)
        if raw[:8] != b"\x89PNG\r\n\x1a\n":
            raise ValueError(f"{tag} returned an invalid drawing")
        (work / f"{tag}.png").write_bytes(raw)
        cases.append((tag, report, rows))
        docs.append(report["model"]["document"])
    if docs[0] != docs[1]:
        raise ValueError("Records changed after reopening the saved model")
    count = check(work, cases) + check_drawing(work) + check_offsets(work) + check_spans(work)
    count += check_reactions(work) + check_overlays(work)
    spatial = json.loads((work / "spatial.json").read_bytes())
    outcomes = {item["id"]: item for item in spatial["steps"]}
    image = outcomes["show-all"]["image"]
    raw = b64decode(image.removeprefix("data:image/png;base64,"), validate=True)
    if not raw.startswith(b"\x89PNG\r\n\x1a\n"):
        raise ValueError("Missing the submitted station image")
    (work / "bend-stations.png").write_bytes(raw)
    count += len(outcomes)
    review_images(work)
    return count + check_revisions(work)


def main():
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    history(head)
    with tempfile.TemporaryDirectory() as name:
        work = Path(name).resolve()
        install(work, head)
        passed = run(work)
        print(json.dumps(dict(passed=passed, failed=0, skipped=0)))


if __name__ == "__main__":
    main()
