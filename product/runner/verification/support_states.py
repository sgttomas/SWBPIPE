"""List every support whose final state differs between two builds, whatever a reference allows.

A reference can permit two states at an exact contact boundary, so agreement with it hides a change
of state. Read each state from the replies themselves.
"""
from product.reference.records.kinds import STATE, STATE_NAMES
from .expected.population import require


def states(envelope):
    """The state of each support that can change it, by case and support."""
    found = {}
    for row in envelope["results"]:
        if row["kind"] != STATE[0]:
            continue
        key = row["basis_ref"]["ref_id"], row["entity_ref"]
        require(row["basis_ref"]["ref_type"] == "load_case" and key not in found, f"second state for {key}")
        require(row["value"] in STATE_NAMES, f"unknown state {row['value']} for {key}")
        found[key] = STATE_NAMES[row["value"]]
    return found


def solved(value):
    """The solved envelope of one reply, or None where the solver gave no result."""
    envelope = value.get("Ok")
    return envelope if envelope and envelope["status"]["mechanics"] == "MECHANICS_SOLVED" else None


def changes(before, after, label):
    """Each support whose state differs. A lost solve or support is a failure, not a change."""
    one, other = solved(before), solved(after)
    require((one is None) == (other is None), label + " solves in only one build")
    if one is None:
        return []
    old, new = states(one), states(other)
    require(old.keys() == new.keys(), label + " gives different supports a state")
    return [dict(model=label, case=case, support=support, before=old[case, support], after=new[case, support])
            for case, support in old if old[case, support] != new[case, support]]
