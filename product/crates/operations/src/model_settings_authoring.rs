//! The project and its cases own separate settings.
pub(crate) fn owner(key: &str) -> Result<&'static str, String> {
    match key {
        "up"
        | "gravity"
        | "near_node_distance"
        | "short_element_length"
        | "shear_model"
        | "pressure_treatment"
        | "moment_reference" => Ok("project"),
        "pressure_elongation" => Ok("case"),
        _ => Err(format!("Unknown setting {key}")),
    }
}
