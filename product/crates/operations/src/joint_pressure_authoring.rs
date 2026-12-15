//! Check the pressure input belonging to one expansion joint.
use super::component::present;
use super::creation::{check_quantity, required, Range};
use open_pipe_stress_canonical_json::model::Record;
use open_pipe_stress_units::Dimension;

pub(super) fn check(row:&Record) -> Result<(),String> {
    let pressure_fields = [
        "effective_area",
        "thrust_basis",
        "pressure_thrust_reference",
    ];
    if required(row, "pressure_model")? == "unpressurized" {
        if pressure_fields.iter().any(|key| row.entered(key).is_some()) {
            return Err(format!(
                "{} is unpressurized but contains pressure thrust data",
                row.id
            ));
        }
    } else {
        present(row, &pressure_fields)?;
        check_quantity(row, "effective_area", Dimension::Area, Range::Positive)?;
    }
    Ok(())
}
