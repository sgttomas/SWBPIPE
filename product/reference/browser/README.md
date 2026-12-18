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
seven compressed files byte for byte. To retain the comparison, supply
`--scratch` and the path of a new directory outside this repository.
The command never rewrites the tracked answers.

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

The result trial supplies each earlier publication to a test-only,
read-only session. Its state key is the archived request digest, or
the source digest for an embedded witness with no request. It retains
the source identity, takes a result reservation and uses the normal
window page command. No solve runs in this trial. The test rejects a
wrong revision and checks each page's identity, row order, location,
metadata, references and exact binary64 values.

After reading the page, the test applies the source's pinned vocabulary
to its returned rows and compares the answers with both live and recorded
readings. For the two producer-less witnesses, the check retrieves the
original headers from Git. The native metadata reader must reject each
as a retired mechanics result. Only that reason maps to the earlier
browser's unsupported-contract response, checked on all 1,644 rows.
A request with no source is
accounted for separately. Neither the adapter nor the historical answers
are available to the installed product. Use the numerical comparison
to check what the solver itself produces through the replacement reader.

The second command checks earlier file histories and operation ownership.
The last command checks the selected macOS Cargo graph, declared browser
bindings, build targets and the actual window assets. Once the shell is
present it also bundles a fresh window. The check looks for the
WebAssembly header in bytes, base64 strings and data URLs. An unidentified
module fails the check. Every reported supplier still needs someone to
examine what its module does.
