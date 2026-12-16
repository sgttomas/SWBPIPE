//! Stage all operations on a private copy before publishing one result.
pub(crate) fn staged<D: Clone, T, E>(
    initial: &D,
    operations: &[T],
    mut step: impl FnMut(&mut D, usize, &T) -> Result<(), E>,
) -> Result<D, E> {
    let mut current = initial.clone();
    for (index, intent) in operations.iter().enumerate() {
        step(&mut current, index, intent)?;
    }
    Ok(current)
}
