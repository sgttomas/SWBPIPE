# Held status: the classification of a released friction support under the current friction law

Successor to [`../op_mf_held_status/`](../op_mf_held_status/README.md), which stays frozen byte for byte. That
package's generator implemented DEL-04-04's friction law as it then stood: a friction support whose normal bears is
sticking while |T| ≤ μ·N, applied alike to a support held `sticking` and to one held `inactive`. The law has changed
for the second ([DEL-04-04](../../../execution/PKG-04/DEL-04-04/ScopeOfWork.md), "Friction law"): a friction support
released in the iterate held no tangential restraint there, so its tangential reaction is zero by construction and
cannot tell stick from slip. Once its normal bears it is judged on its displacement measured from its ground,
sliding where it has moved and sticking where it has not. Every other path of the classifier is unchanged.

[`core/product_physics/tests/op_mf_held_status.rs`](../../../core/product_physics/tests/op_mf_held_status.rs) reads
each case's classified state and `released` from here and every other value from the frozen package.

## What this package holds

| Field | Content |
|---|---|
| `binds` | the frozen package and the SHA-256 of its `references.json` and generator, each checked against that package's own `SHA256SUMS` |
| `rule` | the rule above, as applied |
| `rule_applies_to` | the cases whose held state is `inactive` on a friction support with a positive normal |
| `classification_moves` | the cases whose classified state or `released` differs from the frozen package's |
| `cases` | for every frozen case: the held state, the frozen classified state and `released`, the successor's, and, where the rule applies, its inputs |

Nothing else is copied: values, states, mutants and standing inputs are the frozen package's.

## Which cases the rule reaches

The held state is `inactive` on a friction support in two cases, H-16a and H-16b.

- **H-16a** (bar, explicit N = 0, μ = 1/4): the normal does not bear, so the support stays `inactive` under either
  law. The rule does not apply.
- **H-16b** (tip-UZ bar, normal derived from the tip's UZ base restraint, μ = 1/4; S: V = 4096 down, F = 512; O: V,
  U = 4096 up, F): held `inactive` from the source, in which the normal is 0. In the target the normal is
  |N| = 4096 N and the held displacement is u = 1/2048 m from a ground at 0, so δ = 1/2048 ≠ 0. The held tangential
  reaction is 0: the held solve leaves the degree of freedom free. The frozen law gives `sticking` (|T| = 0 ≤ μN); the
  current law gives `sliding`. `released` is true under both, because the classified state differs from the held
  `inactive`, so the held-status outcome, its standing and every value are unchanged.

`classification_moves` is H-16b alone. No other case's classified state or `released` moves.

## Independence

`generators/released_friction_reference.py` uses only the Python standard library. It imports, reads and runs no
product code, no product output and no fixture model. It loads the frozen package's generator from its file (also
standard library only, exact rationals), after checking its bytes against that package's `SHA256SUMS`, rebuilds the
frozen document in memory and refuses unless it equals the committed `references.json`. It keeps each case's support
and held solve while rebuilding, and applies the rule above to them. Where the rule applies it refuses a held solve
that restrains the support (a nonzero held tangential reaction): that would be a finding, not a label to move.

Agreement here is evidence, not acceptance (F-PIP-3).

Status: candidate reference, derived by its author TASK; not yet independently reviewed.

## Files

| File | Role |
|---|---|
| `generators/released_friction_reference.py` | the generator |
| `references.json` | the bound digests, the rule, the cases it reaches and moves, and every case's labels |
| `SHA256SUMS` | hashes of every other file of the package, which the generator writes over its whole file set |

Run `python3 -I -B generators/released_friction_reference.py` in this directory to rebuild every output in memory and
compare it byte for byte with the committed files; `--write` rewrites `references.json` and `SHA256SUMS`.
