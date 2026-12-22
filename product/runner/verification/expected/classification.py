"""Read the carried scope and original criteria from the accepted reference register."""
import csv

from product.reference.direct.inventory import REFERENCE


def register_rows():
    path = REFERENCE.parents[1] / "execution/_Decomposition/ReferenceClassification.csv"
    with path.open(encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def carried():
    rows = [
        dict(
            line=i, location=r["Location"], scope=r["CON02"],
            basis=r["Reason"], requirements=r["BearsOn"], undeclared=r["Undeclared"],
        )
        for i, r in enumerate(register_rows(), 2)
        if r["CON02"].startswith("carries")
    ]
    if len({r["location"] for r in rows}) != 69 or len(rows) != 69:
        raise ValueError("carried locations differ")
    return rows
