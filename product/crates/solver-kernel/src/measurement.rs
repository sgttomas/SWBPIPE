//! Turn a step of the certifying machinery off, to measure what it supplies before it is removed.
//! Only a build with `--cfg swbpipe_measure` can. In every other build each step is on, as a constant.

/// The steps in the order of their removal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The load-row finding and the combination certificate.
    Evidence,
    /// A whole case solved again from its unrounded sources.
    SourceRecovery,
    /// Certified rows, maxima, corrected displacement and the formation check.
    CertifiedPublication,
    /// The confirmed support state and the exact comparison of a gap.
    ConfirmedState,
    /// Trial only. Assembly and intended-action refusals after model admission.
    Refusals,
}

#[cfg(not(swbpipe_measure))]
pub const fn off(_: Step) -> bool {
    false
}

/// `SWBPIPE_OFF` lists the letters a to e. Every thread of the process reads the same list.
#[cfg(swbpipe_measure)]
pub fn off(step: Step) -> bool {
    static LETTERS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let letters = LETTERS.get_or_init(|| {
        let letters = std::env::var("SWBPIPE_OFF").expect("SWBPIPE_OFF names the steps to turn off, or is empty");
        assert!(letters.chars().all(|letter| ('a'..='e').contains(&letter)), "unknown step in SWBPIPE_OFF: {letters}");
        letters
    });
    letters.contains(match step {
        Step::Evidence => 'a',
        Step::SourceRecovery => 'b',
        Step::CertifiedPublication => 'c',
        Step::ConfirmedState => 'd',
        Step::Refusals => 'e',
    })
}
