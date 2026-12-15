# Native model operations

The editor in this crate still takes the earlier 0.9.0 input. It checks
an operation, calculates a preview, and returns a changed document only
when the edit succeeds. The batch entry uses a private working copy.
Its version check rejects engineering records at both entries, including
during a preview. The application and assistant have no editor caller
here yet.

Use the earlier entry only to compare behavior during the transfer.
Its approval fields and actor restrictions belong to the old contract.
The shared operation list for the open engineering model, direct edits
by both actors, and the history of those edits are still to come.
A built crate does not establish that those features are available.

## Where the checks live

- Model records own validation. The earlier editor calls
  `validate_historical_slots` for the old document. An engineering
  document enters through [Model](../model-records/MODEL.md).
- Result reading and on-demand model checks have no entry in this crate.
  The support test asks the case solver for its own input findings.
- The original library apply code and its tests remain together under
  [D-7](../../../execution/PRODUCT_STRUCTURE.md). The browser feature
  retains the non-reader calls until the window changes over.
- Tests compare the original fixtures without rewriting them. Generated
  documents still identify their original generator paths. The two tests
  of the historical assistant arguments use only the admission rows,
  limits and restraint clause that they exercised. The transfer check
  extracts those facts independently from the original Git object.

From the repository root, run the native tests and check the history,
exclusions, library paths and resolved build graph with the project
Python environment and a full Git history.

```sh
cargo test --locked --manifest-path product/Cargo.toml -p swbpipe-operations
cargo test --locked --manifest-path product/Cargo.toml -p swbpipe-operations --all-features --all-targets
python3 -B -m unittest product.checks.operation_transfer
```
