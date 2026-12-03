# A result recorded before the spring preload law

`connector_demo_001_sparse.envelope.json` is the exact-route result of the connector reader corpus's
case `U3-SYS-DEMO-CONNECTOR-001 sparse_interactive` as `main` held it at `12ddb9755c`, before PR #688
(`fixtures/results/pressure_v3_connector_reader_corpus.json`, `/cases/0/envelope`, written here as
that value with one-space indentation). Its model carries a variable spring hanger, and the result
publishes no spring applied-load row and carries the warning `SPRING_HANGER_LOAD_NOT_APPLIED_AS_PRELOAD`,
which the preload law retired (DEL-04-11 REQ-014). The model is the corpus case's, which PR #688 does
not change; the tests read it from the current corpus (`/cases/0/document`).

The reader refuses it, read with its model, as `SOURCE_SPRING_PRELOAD_RETIRED` with the words "This
result was solved before spring hangers carried their preload and is no longer read. Solve the model
again." (`core/reporting/result_export/tests/spring_preload_retired.rs`;
`tests/test_exact_combination_verifier.py` for the Python mirror). Do not regenerate it: it is the
recorded result, not the output of a current writer.
