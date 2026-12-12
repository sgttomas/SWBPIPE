//! VP-ROBUST (T3 D1 §4.10): R1's frozen references (`T3/REFERENCES`,
//! `references.json` 7b176dbb…), as committed case files, with the exact predicate,
//! the floor check and the binary64 gate's sparse–dense parity. The W1a kernel
//! method that the kernel lane (slice V-K) checked left the build with the
//! retained-precision route (R-1); its records stay in `observations/`.
//!
//! - `cases`: the committed case files and their models (`cases/gen_vk_cases.py`
//!   writes them).
//! - `exact`: the predicate and the floor comparison, decided exactly
//!   (retained-source recovery's J7 census includes this file).
//! - `floor`: S\* and the zero-scale floor check.
//! - `compare`: verdicts, tallies and the report.
//! - `controls`: the discrimination check of the value controls (plan §8).
//! - `parity`: the binary64 gate's sparse–dense parity on RF-MECH and RF-LARGE.
//!
//! No CI test reads R1's files, which the CI checkout omits (it skips the
//! project's run-evidence tree); the case files are generated from R1 and
//! committed here.
pub mod cases;
pub mod compare;
pub mod controls;
pub mod exact;
pub mod floor;
pub mod parity;
pub mod sha256;
