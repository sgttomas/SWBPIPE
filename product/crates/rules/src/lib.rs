//! The engineer's own rules: the language they are written in and their evaluation.
//!
//! An outcome is the outcome of the person's own rule pack and nothing more.

pub mod completeness_checker;
pub mod expression_evaluator;
pub mod rule_check_runner;
pub mod rule_pack_document;
pub mod rule_pack_lifecycle;
mod rule_solver_selection;
pub use rule_pack_document::file as pack_file;
