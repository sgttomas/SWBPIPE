# Model records

Use `model::Model::open` on the original text of an editable model.
`Model::from_records` checks a typed `Draft`. A draft may lack engineering
inputs. A validated record can still need an answer before a solve.
`changed` and `changed_text` return a new validated state and check the
project identity and the original attributes on surviving records.
These ordinary edits reject kept attributes on newly added records.
`changed_after_pipe_split` first applies those same checks. It requires
the two pipes to join at a fresh interior point of the original straight
span, between the same outer nodes. It recovers the fraction from the
largest coordinate difference and checks all three coordinates. Each
coordinate allows 64 machine epsilons times the larger endpoint magnitude
on that axis, plus the rounding allowance on the reference axis scaled
by the absolute slope. A fixed coordinate has no slope contribution.
An equivalent representation of either outer endpoint cannot serve as
an interior join. The model and editor allow four machine epsilons of
relative conversion error across units and compare same-unit coordinates
exactly.
It then derives the second segment's original attributes from the first,
changing only their model identities, and validates the complete state.
The editor checks the geometry and the positions of attachments.
Import and restoration require their own checks on the complete proposed
state. The operations that make a change own its author, request and source.

For the straight static solve a constant-effort hanger needs exactly one
translational restraint, no additional restraints and a finite positive
force in newtons. A variable hanger can name its acting spring axis in
the restraint list. Any other restraint needs its own support.
`Record::constant_effort_load` checks those inputs without changing the
entered unit. A saved draft with an ambiguous axis cannot produce a
successful solve that leaves out the hanger force.

Read `Record::entered` for an answer. An offer can remain beside an
entered value and never supplies one. The source of an applied library
value identifies its file, version, content digest and entry. A reference
the engineer gives for a component modifier is a separate entered value.
It can have a source and note of its own.

`Record::pressure_basis` says what a pressure is measured from. An
operating pressure, a test pressure and a pressure load's own pressure
are gauge. A pressure region states gauge or absolute in its own
`pressure_basis`. Wind acts on a surface, so the pressures of a wind
level and a wind load are neither. `schemas/records.json` states this
for every pressure field, and the definition is refused if one is
silent. The answer never depends on whether a pressure is entered.
Today only a pressure region's pressure acts in a solve, and a solve
refuses a case that uses a region that is not gauge. An operating
pressure is stored and has no effect on a result, and a solve refuses a
case that selects one. It also refuses a model that holds test values
or a pressure load. This holds until DEL-03-03 connects the operating
and test pressures.

The static solve takes pressure lengthening from each case's entered
`pressure_elongation` choice. Only cases with an explicit yes go on the
solver's list of operating cases for this effect. Choosing no or leaving
the choice unanswered keeps it off. Including it requires the model
to declare its pressure treatment.

A case can select either a named material basis or an interpolation
temperature, independently of the temperature load. Each point in a
named basis belongs to one material. The joint axes use row-major
entries with the three axes as columns. For an expansion joint the
21 work coefficients follow the upper triangle in the order
`tx ty tz rx ry rz`. For example, `work_tx_rz` couples translation
along x and rotation about z. The original joint input uses N·m,
with length and angle scales recorded separately.

`Model::stored` gives the canonical model text. `Model::state_id` is the
SHA-256 of those UTF-8 bytes. Both use `binary64::engineering::Canonical`.
`open` and `from_records` write that text at once. A state from `changed` or
`changed_after_pipe_split` writes it when it is first read, so read it before
that state replaces the present one. `is_written` says whether it exists.
The model preserves signed zero and accepts finite binary64 quantities
and factors beyond the safe integer range. It checks original attribute
bytes as integers from 0 through 255 before rounding. A caller that parses
the text into floating-point values first has already lost this evidence.
For an integer field the exact decimal value decides. Thus `2.5e2` is
250, while `255.0000000000000000001` is refused. A byte has no sign
on zero. Strings preserve Unicode scalar values, including those that
the earlier receipt profile excluded. The model never normalises them.
Records, fields, sources and quantities use JSON objects with named
members. Positional arrays cannot replace them. Empty lists of kept
attributes may be omitted.

Use `document_validator::validation_report` for a decoded model snapshot.
It checks the same shape as opening. The earlier slot diagnostics are
available through `validate_historical_slots` for comparison. A clean
slot check gives no permission to open a historical solve request.

`schemas/records.json` defines the record fields. The `project-model`
binary generates the window types and the assistant schema from that
catalogue and the Rust types. The same `model-types` command writes
`references.ts` alongside `model.d.ts`. It identifies scalar and list
references by record kind and field and marks those that can also be
offered. The window reads this through the application client.
Before a model is open,
`Domain::accepts_literal` checks an example value, including the spelling
of any reference. Opening or changing a model also checks that each
target exists, has the right kind and satisfies the relations across
records. To regenerate both projections from the product directory, run

```sh
cargo run --locked -p open_pipe_stress_canonical_json --bin project-model -- model-types app/generated/model
cargo run --locked -p open_pipe_stress_canonical_json --bin project-model -- tool-schemas crates/assistant-tools/generated/model
```

[The earlier profile guide](README.md) is kept with the original
comparison inputs. Its receipt restrictions apply to those comparisons.
