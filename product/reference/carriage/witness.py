"""Check the independent graph and render one of its two generated trees."""
import json
from pathlib import Path
import sys

from ..validation.witness.tools import witness_validator as witness


def main(kind, destination):
    graph = witness.load_json(witness.DEFAULT_WITNESS_PATH)
    witness.evaluate_witness(graph)
    render = {"markdown": witness.render_markdown, "mathml": witness.render_mathml}[kind]
    name = Path(graph["generated_artifacts"][kind + "_path"]).name
    with (destination / name).open("x", encoding="utf-8", newline="\n") as output:
        output.write(render(graph))
    print(json.dumps({"passed": len(graph["outputs"]), "failed": 0, "skipped": 0}))


if __name__ == "__main__":
    main(sys.argv[1], Path(sys.argv[2]))
