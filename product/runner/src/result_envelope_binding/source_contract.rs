use super::{export, Value};

pub(super) fn validate(
    source: &Value,
    requested: &[Value],
    invocation: &Value,
) -> Result<(), String> {
    export::semantic_contract::for_source(source)?;
    if source["status"]["mechanics"] != "MECHANICS_SOLVED" {
        return Err("SOURCE_NOT_SOLVED".into());
    }
    if requested.is_empty() {
        return Err("REQUESTED_NUMERICAL_BASIS_UNAVAILABLE".into());
    }
    if export::semantic_contract::carries_inspection_only(source) {
        return Err("SOLVED_SOURCE_HAS_INSPECTION_ONLY_DIAGNOSTIC".into());
    }
    let receipt = match source["producer"]["semantic_contract_id"].as_str() {
        Some(export::semantic_contract::PRESSURE_SOURCE_ID) => {
            export::physics_source::validate(source, Some(invocation))?;
            Some(&source["source_block_recovery"]["body"]["cases"])
        }
        Some(
            export::semantic_contract::PREVIEW_PHYSICS_RETAINED_ID
            | export::semantic_contract::PHYSICS_RETAINED_ID,
        ) => {
            export::retained_precision::validate(source, Some(invocation))
                .map_err(|error| error.code)?;
            Some(&source["retained_precision"]["body"]["cases"])
        }
        _ => {
            let rows = source["numerical_quality"]["cases"]
                .as_array()
                .ok_or("REQUESTED_NUMERICAL_BASIS_UNAVAILABLE")?;
            if requested.len() != rows.len()
                || requested.iter().enumerate().any(|(index, basis)| {
                    requested[..index].contains(basis)
                        || rows.iter().filter(|row| &row["basis_ref"] == basis).count() != 1
                })
            {
                return Err("SOLVED_SOURCE_BINDING_MISMATCH".into());
            }
            None
        }
    };
    if let Some(rows) = receipt {
        let cases = rows
            .as_array()
            .ok_or("REQUESTED_NUMERICAL_BASIS_UNAVAILABLE")?;
        if cases
            .iter()
            .map(|row| &row["basis_ref"])
            .ne(requested.iter())
        {
            return Err("SOLVED_SOURCE_BINDING_MISMATCH".into());
        }
    }

    Ok(())
}
