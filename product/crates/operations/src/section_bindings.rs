//! A detachment must still identify the section currently in use.
type BindingResult<T> = Result<T, String>;

pub(super) fn detach_source(current: Option<&str>, requested: &str) -> BindingResult<()> {
    if current != Some(requested) {
        return Err("Detach source does not match the current shared Section".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_unbound_or_changed_pipe_cannot_release_a_different_section() {
        assert!(detach_source(Some("matched"), "matched").is_ok());
        assert!(detach_source(None, "requested").is_err());
        assert!(detach_source(Some("other"), "requested").is_err());
    }
}
