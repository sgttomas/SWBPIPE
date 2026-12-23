# Comparing the earlier browser with the native application

Use the committed capture to check the answers the old window received.
The two numerical comparisons still decide whether the solver preserved a
recorded answer and whether it met the independent expectation. Agreement
with an old browser reading alone establishes neither.

## Reproduce the capture

Use a clean checkout with full Git history, Node 24, the workspace Rust
toolchain, its `wasm32-unknown-unknown` target, `wasm-bindgen` 0.2.123 and
the earlier locked Cargo dependencies available offline. From the repository
root run

```sh
python3 -B -m product.reference.browser.reproduce
```

This builds the earlier desktop engines and headless runner in a private
checkout of `a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1`. It checks all
eight compressed files byte for byte. To retain the comparison, supply
`--scratch` and the path of a new directory outside this repository.
The command never rewrites the tracked answers.

The original seven members include 274 material pairs with an explicit
quantity or a file-level unit, plus 45 shear controls. `material-shear`
adds 1,211 pairs from 81 files without changing those bytes. Each record
names both source fields, including a shared ratio for several temperature
points. The inventory reads those fields again from the original JSON
and checks each input's binary64 bits before comparing the browser answer.

The additional inputs include section and reference records, selected
and derived values, and fields named `elastic_modulus_Pa`, `E_pa` or
`E`. The unsuffixed pairs use the SI conventions in the source cases
and the annular bend reference's section grid. The ratio is dimensionless.
For exact text the comparison uses the binary64 input the browser can take.
It never infers a missing ratio from a stored shear modulus.

## Compare native answers

```sh
python3 -B -m unittest product.reference.browser.test_answers
python3 -B -m unittest product.checks.operation_transfer product.checks.native_history
python3 -B -m product.checks.native_build --head "$(git rev-parse HEAD)"
```

The first command identifies original files, solved inputs, refusals and
row bindings. It checks the native number display, shear modulus,
canonical text and hash, historical document diagnostics and condition
preview. The test executable calls the window side of the native session.
Only the test adds both earlier hash profiles to its observations. The
product exposes one engineering form. A refusal under an old profile
remains in the capture. The comparison accounts separately for signed
zero and rounding at the limits of exactly represented integers.

The earlier window inspected the known fields of a JSON value. The
`earlier_fields` scope reproduces that inspection. Empty diagnostics
can mean that no such fields were present. The separate `model` scope
checks a complete current document with the native model reader. Only
the former answers are compared with the historical field inspection.

For condition previews the test observes diagnostics from lowering and
profile validation directly in the admission, sparse and dense paths.
An empty list of generated loads can mean that there was nothing to do
or that resolution failed. The comparison checks that decision, the
diagnostics and the applied loads separately. A later mechanics failure
can follow a successful condition resolution.

### Preview changes on the exact route

The integration target links the ordinary solver library. A separate
unit test exercises the earlier pressure-free route where applicable.
Both report their route and observe the input, admission, generated
actions, exposure and diagnostics for each mode. Both read an explicit
pressure contract through the current exact route. The comparison prints
the original and new answers for each change. The captures stay fixed.

* Row 4 of `preview_parity.json` reaches the missing condition set on
  `independent-member`. Under REQ-012 the exact route can resolve
  temperature, so the former refusal of every such use would be wrong.
  The same input must still fail. Rows 0, 1, 2 and 5 and case 7 of
  `condition_set_contract_corpus.json` once again match their original
  answers. Check the thermal, weight and wind records independently
  against explicitly loaded twins and verify all four live mechanics
  cases in both modes.
* In rows 12 and 13 the retired or invalid pressure contract still blocks
  the model. Under DEL-03-11 REQ-004 the absence of pressure removes the
  corrosion allowance diagnostics. For the same reason case 11 of the
  corpus needs neither those allowances nor empty pressure regions.
* Corpus cases 14 and 19 reach the missing hydrostatic contents selection
  under REQ-012. Neither solves. A separate recorded hydrostatic case
  selects its contents and must still solve in both modes.

### Earlier result-reader exports

The capture uses `reader_dispatch_json` for the binding and the live
and recorded batches `reader_row_semantics_each_json` and
`reader_recorded_row_semantics_each_json` for the readings.
`reader_row_semantics_json` is the single-row form of the live batch.

The other eight exports serve excluded uses in P-37d and P-38f.
`reader_validate_json`, `reader_transport_json` and `reader_recorded_json`
return validation outcomes. `validate_retained_precision_json`,
`validate_retained_precision_transport_json` and
`retained_precision_semantics_json` concern retained precision.
`reader_report_standing_json` and `numerical_health_json` supply the
earlier report and health presentations.

The result trial supplies each earlier publication to a test-only,
read-only session. Its state key is the archived request digest, or
the source digest for an embedded witness with no request. It retains
the source identity, takes a result reservation and uses the normal
window page and array commands. No solve runs in this trial. The test
rejects a wrong revision and checks each reply's identity, row order,
location, metadata, references and exact binary64 values.

The test groups the captured inputs by basis type, case or combination
and result kind independently of the native index. All 3,608,320 rows
must appear in pages. The 285,390 arrays must preserve the 3,605,139
rows with a basis, including the sign of zero. The remaining 3,181
rows have no basis and appear only in pages.

After reading the page, the test applies the source's pinned vocabulary
to its returned rows and compares the answers with both live and recorded
readings. Every new definition must describe a row in this publication.
Only a checked publication can add definitions for later rows to reuse.
For the two producer-less witnesses, the check retrieves the
original headers from Git. The native metadata reader must reject each
as a retired mechanics result. Only that reason maps to the earlier
browser's unsupported-contract response, checked on all 1,644 rows.
A request with no source is
accounted for separately. Neither the adapter nor the historical answers
are available to the installed product. Use the numerical comparison
to check what the solver itself produces through the replacement reader.

The second command checks earlier file histories and operation ownership.
The last command checks the macOS Cargo graph and follows target-specific
dependencies of local units in Cargo's WebAssembly graph. This distinguishes
a product unit selecting a browser binding from a third-party package with
its own support for other platforms. It follows local paths, npm aliases
and TypeScript project references and checks build targets, including
Tauri commands, and the actual window assets. Once the shell is
present it also bundles a fresh window. The check looks for the
WebAssembly header in bytes, base64 strings and data URLs. An unidentified
module fails the check. Every reported supplier still needs someone to
examine what its module does.
