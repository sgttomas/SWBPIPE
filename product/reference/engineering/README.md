# Independent engineering references

Run `python3 -I -B product/reference/engineering/check.py` from the project
root. Append a directory name to reproduce just one package. Each generator
states its own models and computes its own responses from mechanics. The
empty-directory check supplies only that script, with isolated Python, no
site packages and no inherited Python search path. It also checks that an
injected product import and a changed numerical leaf would fail. Source
review still has to follow every derivation and check the inputs.

The checker preloads the permitted standard library modules, then audits
imports, file access and process creation while the generator runs. It
permits opening only the new expected file for writing. A control tries to
copy an existing answer from outside the temporary directory. The checker
also alters one numeric leaf in memory and requires the diagnostic to
identify the leaf. These checks complement source review.

Each run independently checks the selected records' identification, state
labels and criteria. Run without arguments to check the full subject and
case inventory, compare shared rows and challenge the checks with damaged
records. Signed and unsigned vector sums use each combination's own scale
for each kind of result.

State labels follow each package's model. A rest that lifts is `lifted`
or `lifted off`. Friction without contact is `out_of_contact` or
`out of contact`. Disabled friction with contact retained is
`disabled in contact` in contact and the pair of contact and friction
flags in conditions. An active spring is `acting` in conditions and
`as designed` in springs. A deliberately omitted support is `left out`
and has no load reading.

The JSON records are independent inputs and responses for constructing
comparisons. Keep the original actions, units, axes, case identities and
support states when building the corresponding models. Apply PRD CON-02
through DEL-02-01 at the consumer. Controls here test the separation of
independent responses, without a product solve. A control variant is a
deliberately different calculation, never a second admissible answer.

## Provenance

These fields apply to every model, control and derived record in this tree.

| Field | Value |
| --- | --- |
| source_name | SWBPIPE invented engineering examples |
| source_location | The corresponding package's generate.py and README.md under product/reference/engineering |
| source_license | MIT |
| contributor | SWBPIPE project |
| contributor_certification | Original invented inputs and independent mechanics, with no data copied from protected sources |
| redistribution_status | public_permissive |
| review_status | pending |

## Which comparisons to run

| Package | Subjects | First consumers |
| --- | --- | --- |
| [Cancellation](cancellation/README.md) | DEL-02-04 (j) | DEL-03-02 before any correction affecting these calculations |
| [Span](span/README.md) | DEL-02-04 (i, g) | DEL-03-12, then DEL-03-09 |
| [Balance](balance/README.md) | DEL-02-04 (g) | DEL-03-09 |
| [Contact and frames](contact/README.md) | DEL-02-03 (a, b, g, h) | DEL-03-09 for available frames, DEL-03-03 for overrides and DEL-03-04 for inclined contact |
| [Springs](springs/README.md) | DEL-02-03 (e, f) | DEL-03-03 |
| [Inclined restraints](restraints/README.md) | DEL-02-03 (i) | DEL-03-04 |
| [Snubbers](snubber/README.md) | DEL-02-03 (c, i), DEL-02-04 (g) | DEL-03-05, DEL-07-02 |
| [Lifted rests](lifted/README.md) | DEL-02-03 (d) | DEL-03-06 |
| [Sizing](sizing/README.md) | DEL-02-03 (j) | DEL-03-10 |
| [Operating and test conditions](conditions/README.md) | DEL-02-04 (c, h, e) | DEL-03-03, DEL-04-01 |
| [Wind](wind/README.md) | DEL-02-04 (a, g) | DEL-03-07 |
| [Weight](weight/README.md) | DEL-02-04 (b, g) | DEL-03-07, DEL-05-05 |
| [Component weight without a corrosion allowance](component_weight/README.md) | DEL-02-04 (b) | DEL-03-02, DEL-03-07 |
| [Stresses](stress/README.md) | DEL-02-04 (d, e, f) | DEL-03-08, DEL-04-01, DEL-04-02 |
| [Vectors and envelopes](combinations/README.md) | DEL-02-04 (e, f) | DEL-04-01, DEL-04-02 |
| [Omitted supports](omissions/README.md) | DEL-02-04 (e, f) using DEL-02-03 (d, e, f) | DEL-04-01, DEL-04-02, DEL-07-02 |

Use the original case and quantity for any actual friction or stress
release. These examples supply no release of a recorded result. Repeat
the applicable comparisons as later live cases become available.
