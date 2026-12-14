//! W1's retained-precision structural method (`FK/structural/retained/`).
//!
//! `wide::Wide<2>` is the arithmetic of the D-5 formation check (K-D5,
//! `structural/formation_check.rs`): correctly rounded + − × ÷ √ at a runtime
//! precision p ≤ 128, the exact lift from binary64, the exact split into at most
//! three binary64 terms for `ExactAccumulator::add_product`, the included-angle
//! arctangent, and the work counter.
//!
//! `wide/multi.rs` adds `Wide<L>` at L = 4, 8 and 16 with correctly rounded
//! + − × ÷ √ at a runtime precision p ≤ 64L (`WideContext<L>`), the rounded
//! conversion to binary64 with its outcome at every width (L = 2 included), exact
//! widening, rounded narrowing, TwoSum and TwoProduct, the integer constructor, and
//! per-width work counts (`AttemptWork`).

// Items with no caller outside tests (accessors and test entries the tests use to
// reach the arithmetic's internals) are `#[cfg(test)]`.
//
// The retained-precision method that was the main caller of `Wide<L>` at L > 2,
// the exact wide sum and the work stream left the build (R-1); the arithmetic
// keeps its whole surface, which its own tests exercise, so the parts with no
// remaining caller are allowed to be dead rather than removed.
#[allow(dead_code)]
pub(crate) mod wide;

// The correctly rounded exact multi-term sum (the certified recovery's tests use it).
#[allow(dead_code)]
pub(crate) mod wide_sum;

// The exact work total: retained-source recovery's exact boundary (`WorkTotal`).
#[allow(dead_code)]
pub(crate) mod work;
