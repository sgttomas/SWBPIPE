# Native model operations

Use `editor::Editor` to change the open [engineering model](../model-records/MODEL.md).
The native caller discovers a catalogue from a `declarations` directory
and supplies the validated model once. A second
open document can provide its own write and validation methods through
`Document`. With only a model open, pass `()` for the second document.

An operation supplies a change identity, a name and its arguments.
For example, this request changes the name of an existing node.

```json
{
  "id": "change-1",
  "operation": "rename_node",
  "arguments": {"target": "node", "values": {"name": "Outlet"}}
}
```

The native caller passes the author and request identity separately.
`check` previews the changes without publishing them. `apply` makes
them directly. Either accepts one operation or a nonempty JSON array.
A batch contains JSON objects, one per operation. Quantities use named
`value` and `unit` members. Each step acts on the previous step's state
and validates its result.
A failure at any step leaves both open documents unchanged. Each receipt
identifies the change, request, author, operation and target and records
the affected entries with their origins.

The current declarations cover labels on nodes, lines and supports,
source notes and confirmation of an entered value. Refer to
[the declarations](declarations/) for the names and examples. An edit to
a note leaves the entered value's origin, author and pending mark intact.
A person can clear the mark by changing the value or confirming it.
Re-entering the same stored value leaves its source intact. Changing the
sign of a zero quantity or its unit changes the entry. The receipt identifies
who made the request. A confirmation identifies the change within that
request. Its caller supplies distinct change identities within the batch.

## Adding an operation

A declaration carries one unique operation name, its description,
an effect and an example the test caller can exercise. Install its JSON
file beside the existing declarations. Discovery ignores Finder's
`.DS_Store` metadata. A malformed JSON declaration blocks the catalogue.
Discovery checks the example against the declared fields and their model
domains. The open document supplies the actual reference targets and
checks the relationships between records. The caller cannot supply a
replacement document, set an origin, write a kept attribute, or choose
an asset path. A second document validates its own entries on a private
copy. A provider must keep copies independent and do no file I/O in a
write or validation method.

The example check builds a native test executable in a disposable copy
of the workspace. It adds and removes two sample declarations in both
orders, using clean and incremental Cargo builds. The executable discovers
the files at run time. It runs against a separate copy of the resources
with the source declarations unavailable. The check also exercises a
stale file, a repeated name and a missing example. It does not install
or exercise the desktop application.

## Historical comparison

The earlier editor accepts only 0.9.0 documents. Its old receipt fields,
actor restrictions and geometry refusals support comparisons during the
transfer. Those calls cannot edit engineering records. The remaining
operations, the application and assistant callers, and undo and redo
still require their own implementations.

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
python3 -B -m unittest product.checks.operation_transfer product.checks.operation_examples
```
