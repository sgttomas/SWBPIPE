"""Make the disposable P-56 product build, including a main-frame observer."""
from hashlib import sha256
from importlib import import_module
import json
import os
from pathlib import Path
import subprocess
import sys

from product.checks import assurance_run, changeset, window_assets

ROOT = Path(__file__).resolve().parents[3]
window = import_module("product.checks.real-window.product_window")
scene = import_module("product.checks.real-window.scene")


def build(directory):
    head = changeset.commit(ROOT, "HEAD")
    product = assurance_run.export(ROOT, head, directory / "source", native_inputs=True)
    # Why: Keep the actual submission time and sequence, including unchanged drawings.
    # This is the same disposable observation point the window's scene checks use.
    scene.after(product / "window/view3d/src/display.ts",
                "this.binding.afterFrame(resource.contextSnapshot.generation,this.generation,sequence);",
                """Reflect.get(resource.renderer.domElement, "observeSubmission")?.(
          _time, sequence, this.index?.revision, resource.camera.matrixWorldInverse.elements);""")
    window_assets.assemble(product)
    target = directory / "target"
    config = json.loads((product / "app/tauri.conf.json").read_bytes())
    for item in config["app"]["windows"]:
        item.update(incognito=True, backgroundThrottling="disabled")
    settings = json.dumps({"app": {"windows": config["app"]["windows"]}})
    env = dict(os.environ, CARGO_TARGET_DIR=str(target), TAURI_CONFIG=settings)
    for key in list(env):
        if key.startswith(("CARGO_PROFILE_", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER")):
            del env[key]
    command = ["cargo", "build", "--locked", "--release", "--jobs", "4", "-p", "swbpipe-app",
               "--features", "native-smoke,tauri/custom-protocol", "--message-format=json-render-diagnostics"]
    output = subprocess.check_output(command, cwd=product, env=env, text=True)
    app = window.executable(output, target)
    notices = "THIRD_PARTY_NOTICES.md"
    if (app.parent / notices).read_bytes() != (product.parent / "docs" / notices).read_bytes():
        raise ValueError("The product notices differ")
    with (directory / "perf-binding.json").open("x") as stream:
        json.dump(dict(head=head, app=str(app), sha256=sha256(app.read_bytes()).hexdigest(),
                       windows=config["app"]["windows"], command=command), stream)


if __name__ == "__main__":
    build(Path(sys.argv[1]).resolve(strict=True))
