"""Separate expected quantity identities from values produced by any solver."""
from product.reference.archive import identity
from .binding import publication
from . import deferred


def quantities(rows):
    """Identify each input obligation, including both named ends of a range."""
    return sorted(
        (row["id"], row["kind"], row["unit"], row.get("origin", "solved"),
         row.get("required", True), "criterion" in row,
         [value is not None for value in row["range"]] if "range" in row else [])
        for row in rows
    )


def obligation(expected):
    alternatives = sorted(identity(quantities(r["values"])) for r in expected.get("readings", []))
    return identity([quantities(expected["values"]), alternatives, expected.get("no_accuracy")])


def measured(reading):
    """Identify each comparison actually made, separately from its answer."""
    return identity(sorted((m.result, m.criterion) for m in reading.measurements))


def answers(observation):
    """Bind all observed SI values and their original publications for the initial transfer."""
    return identity(
        sorted(
            (row["id"], row["kind"], row["unit"], row.get("value"), publication(row))
            for row in observation["values"]
        )
    )


def population(cases, unavailable):
    """No value, support state, tolerance or outcome is stored in the input census."""
    groups = [(c["entry"], c["reference"], c["request"], c["case"], c["combination"], c["obligation"])
              for c in cases]
    missing = []
    for row in unavailable:
        address = (row["reference"], row["request"], row["case"])
        if address[0] == deferred.HELD[0]:
            deferred.check_held(row)
            # Why: The frozen census identifies obligations, even when no product result can be measured.
            groups.append(("hanger", *address, True, obligation(dict(values=row["expected"]))))
        else:
            missing.append((*address, quantities(row["expected"])))
    return identity([sorted(groups), sorted(missing)])
