# Validation programme references

Two research reports the owner supplied on 25 September 2026. An external
agent wrote them; both date their research to 24 September 2026 and say that
no application repository was supplied or inspected. They catalogue published problem sets, open test cases, vendor verification
material and methods that a piping stress solver can be compared with, and
propose how to organise that work.

| Reference | File | SHA-256 |
| --- | --- | --- |
| VAL-REF-01 | [piping_stress_solver_research_and_agent_plan.md](piping_stress_solver_research_and_agent_plan.md) | `7c1944fa56b1350008d553e6873ed019ab30b0de1cc3bda74d87796ce5d09774` |
| VAL-REF-02 | [piping_solver_benchmark_research_and_agent_plan.md](piping_solver_benchmark_research_and_agent_plan.md) | `3c455c627dbbcd08717a1bfcff5d4951cbb0ea00e70e4e6e59daf2e519fa4d3e` |

The two files are kept byte for byte and are not edited. Their hashes are the
ones `validation/qualification/capability_inventory.json` records for its
sources VAL-REF-01 and VAL-REF-02. That inventory cites them where they were
first kept: `projects/chirality-piping/docs/references/validation-programme/`
at commit `d90e4ee0e5abe7ace05dec4e856ca45051893915` of the private
`sgttomas/chirality` repository.

They are references, not instructions. Their assignments, commands, file
layouts, thresholds, profile names and statements of completion are
proposals, and nothing in them overrides a scope or a criterion of this
repository. Listing a source here admits nothing from it, and a number the
reports quote has not been checked by being kept here. The two reports
overlap substantially; they are not two independent sources for one claim.

Which of the listed sources may be used, and where material taken from one is
kept, is in [VALIDATION_STRATEGY.md](../../VALIDATION_STRATEGY.md), section 5.
