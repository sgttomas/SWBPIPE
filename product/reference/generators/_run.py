"""Run one generator under -I, retaining its argv and script location."""

from pathlib import Path
import runpy
import sys


def main():
    _, reference, script, *arguments = sys.argv
    # No repository imports except the generators, fixture and shared helper.
    # Capture interpreter paths before the script can extend sys.path. Check
    # executed files too, including modules loaded directly with importlib.
    roots = [Path(entry).resolve() for entry in sys.path]
    roots.extend(Path(reference) / path for path in (
        "validation/references", "fixtures/reference_system",
        "tools/validation/pressure_elongation.py",
    ))
    roots.append(Path(__file__).resolve().with_name("_curved.py"))

    def audit(event, args):
        if event == "import" and args[0].split(".")[0] == "product":
            raise SystemExit(f"product import: {args[0]}")
        if event == "exec":
            filename = args[0].co_filename
            if not filename.startswith("<"):
                path = Path(filename).resolve()
                if not any(path.is_relative_to(root) for root in roots):
                    raise SystemExit(f"code outside reference generators: {path}")

    sys.addaudithook(audit)
    sys.argv = [script, *arguments]
    runpy.run_path(script, run_name="__main__")


if __name__ == "__main__":
    main()
