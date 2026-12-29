# Editing a range

Both edits take a target and a single `run` object. Use the first selected
record’s identity as the target. Check the change before applying it to see
the ordered records, matches or shared numbers. A refusal leaves the whole
batch and history unchanged. Undo and redo work on one step and replay the
recorded operations, even if the same search would now find other records.

## Renumber nodes

Give the node identities in the order of the run or selection.

```json
{"target":"node","run":{"range":["node","end"],"first":"020","step":"-10"}}
```

This gives the nodes the labels `020` and `010`. Give `first` and `step` as
decimal strings with optional sign. Each input and each result must fit in
a signed 128-bit integer, from −2¹²⁷ through 2¹²⁷ − 1. No rounding is used.
The first label sets the minimum digit width. An explicit plus sign is kept
on nonnegative results. A zero step repeats the first label exactly. The
preview lists every number that will be shared, including nodes outside
the range. Overlaps and swaps are allowed. Record identities stay fixed.

## Find and change

Give a field, its entered value to find and a replacement. For example,
to replace the force on one load, use the following arguments.

```json
{"target":"load","run":{"range":["load"],"field":"force_y","find":{"value":1,"unit":"kN"},"replace":{"value":1250,"unit":"N"}}}
```

For a list, give distinct record identities in order. To choose by a kept
attribute, use a range such as `{"kept":{"name":"TAG","text":"07 A"}}`.
The name and text must match exactly, including spaces and case. Matching
records appear in model order. History stores the resolved identities.
Kept attributes cannot be changed.

An absent field or an offer awaiting entry contributes no match. Text,
choices and lists must match exactly. In the same unit the numbers must
be equal, including when one Celsius value uses the legacy symbol
`C` and the other uses `degC`. Across units both quantities are converted
to the field’s canonical unit and compared within four times binary64
epsilon times the larger magnitude. The replacement keeps its entered unit.

A pressure search compares the entered numbers and units. It keeps each
record’s pressure basis. If you want to change gauge pressures alone,
include only gauge records in the range.

Every match appears in the preview. A match already stored as requested
keeps its source and has no write in the step. If every match already holds
the replacement, the edit is refused and history stays unchanged.

The edit requires at least one match and an installed direct operation
for each matching field. A project’s moment reference is a reporting
setting and can be changed here. Use a connection edit to change a joint.
If the direct operation would change another stored field, including
a weight on a linked record, the refusal identifies the affected field
and the direct operation to use.
