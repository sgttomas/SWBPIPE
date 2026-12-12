"""Retain the mechanical and display checks; retire only old workflow and release-document bindings."""


BASE = "validation/references/annular_bend_elasticity/"
GENERATOR = BASE + "generators/annular_reference.py"
README = BASE + "README.md"


def between(data, start, end, replace=""):
    left = data.index(start)
    return data[:left] + replace + data[data.index(end, left):]


def adapt(path, original):
    if path == GENERATOR:
        text = original.decode()
        text = between(text, "MODELS_GLOB names", "It imports no product code.",
                       "MODELS_GLOB names, now relative to the reference root. ")
        text = between(text, "- a figure stated in LIM-021", "- the README states a number")
        text = between(text, "- software-workflow.json", "- SHA256SUMS")
        text = between(text, "PKG_REL =", "MODELS_GLOB =")
        text = between(text, "LIMITATIONS =", "FILES =")
        text = text.replace("    (inputs, fig, lim, compliance, paths, read), perturbed = build_all()",
                            """    declared = json.loads((PKG / "figures.json").read_bytes())["inputs"]["models"]
    if sorted(p.name for p in ROOT.glob(MODELS_GLOB)) != declared:
        raise ValueError("model documents differ from the committed input list")
    (inputs, fig, lim, compliance, paths, read), perturbed = build_all()""")
        text = between(text, "def lim021_problems(", "def table(")
        text = between(text, "def registry_problems(", "def compliance_problems(")
        text = between(text, "    problems += registry_problems()", "    block = render_block")
        return text.encode()
    if path == README:
        text = original.decode()
        text = between(text, "The evidence for LIM-021", "This package compares")
        text = between(text, "**Not part of the required result.", "## Files",
                       "LIM-021 identifies the historical source of the displayed figures. "
                       "The reference check retains the figures and their keys.\n\n")
        text = between(text, "the\nLIM-021 figures with their keys", "## Generated figures",
                       "and checks the `SHA256SUMS` entries. It reads the model inputs relative to "
                       "the reference root and compares their names with the committed list.\n\n")
        return text.encode()
    return original
