//! Update the ordered membership when a component or pipe is removed.
pub(crate) fn remove_member<T: PartialEq<str>>(members: &mut Vec<T>, id: &str) -> bool {
    let count = members.len();
    members.retain(|item| item != id);
    members.len() != count
}
