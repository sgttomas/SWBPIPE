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

The inventory checks which live and recorded readings have to be
compared. It cannot establish the values and metadata served by the
native result reader. Those need the native pages and arrays for the
same solve, case and location.

The second command checks earlier file histories and operation ownership.
The last command checks the selected macOS Cargo graph, declared browser
bindings, build targets and the actual window assets. Once the shell is
present it also bundles a fresh window. The check looks for the
WebAssembly header in bytes, base64 strings and data URLs. An unidentified
module fails the check. Every reported supplier still needs someone to
examine what its module does.
