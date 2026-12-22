# Independent engineering references

Run `python3 -I -B product/reference/engineering/check.py` from the project
root. Append a directory name to reproduce just one package. Each generator
states its own models and computes its own responses from mechanics. The
empty-directory check supplies only that script, with isolated Python, no
site packages and no inherited Python search path. It also checks that an
injected product import and a changed numerical leaf would fail. Source
review still has to follow every derivation and check the inputs.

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
