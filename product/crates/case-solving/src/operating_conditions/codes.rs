//! Operating-condition diagnostics shared with hydrostatics and authoring.
/// The case uses a quantity and a pipe carries no set.
pub const OPERATING_CONDITION_SET_MISSING: &str = "OPERATING_CONDITION_SET_MISSING";
/// The pipe's set has no condition of the used key.
pub const OPERATING_CONDITION_KEY_MISSING: &str = "OPERATING_CONDITION_KEY_MISSING";
/// The used condition lacks the used quantity.
pub const OPERATING_CONDITION_VALUE_MISSING: &str = "OPERATING_CONDITION_VALUE_MISSING";
/// PF temperature use on a pipe whose set has no `installation_temperature`.
pub const OPERATING_CONDITION_INSTALLATION_TEMPERATURE_MISSING: &str =
    "OPERATING_CONDITION_INSTALLATION_TEMPERATURE_MISSING";
/// The case uses `temperature` and carries a `thermal` primitive (§1.7).
pub const LOAD_CASE_CONDITION_TEMPERATURE_CONFLICT: &str = "LOAD_CASE_CONDITION_TEMPERATURE_CONFLICT";
/// The case uses `wind_exposure` and authors `exposed_pipe_refs` or `exposed_spans`.
pub const LOAD_CASE_CONDITION_WIND_EXPOSURE_CONFLICT: &str = "LOAD_CASE_CONDITION_WIND_EXPOSURE_CONFLICT";
/// The case uses `wind_exposure` and has no `equivalent_static.wind`.
pub const LOAD_CASE_CONDITION_WIND_INPUT_MISSING: &str = "LOAD_CASE_CONDITION_WIND_INPUT_MISSING";
/// A `pressure` use on a pressure-free document, which has no pressure carrier.
pub const LOAD_CASE_CONDITION_PRESSURE_WITHOUT_PRESSURE_CONTRACT: &str =
    "LOAD_CASE_CONDITION_PRESSURE_WITHOUT_PRESSURE_CONTRACT";
/// Interim (§1.6, OC-7): a `contents_density` use; its consumer is not designed.
pub const LOAD_CASE_CONDITION_CONTENTS_UNSUPPORTED: &str = "LOAD_CASE_CONDITION_CONTENTS_UNSUPPORTED";
