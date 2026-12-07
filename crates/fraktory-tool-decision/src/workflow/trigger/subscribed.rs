//! Whether a workflow subscribes to an event.

/// Whether a workflow subscribes to an event, as GitHub decides from the `on:` of the workflow.
///
/// `listed` is whether the event name is under `on:`. `types` and `branches` are the `types:` and `branches:` lists of
/// the event (`None` when the workflow does not write the list), as numbers of exact strings. `action` is the action
/// of the event and `base` the base branch of its pull request (`None` when the event has none). An event is
/// subscribed when it is listed, the types are absent or hold the action, and the branches are absent or hold the
/// base branch.
#[must_use]
pub const fn subscribed(
  listed: bool,
  types: Option<&[u32]>,
  action: Option<u32>,
  branches: Option<&[u32]>,
  base: Option<u32>,
) -> bool {
  listed && admits(types, action) && admits(branches, base)
}

/// Whether the list is absent or holds the name.
const fn admits(list: Option<&[u32]>, name: Option<u32>) -> bool {
  match list {
    | None => true,
    | Some(list) => match name {
      | None => false,
      | Some(name) => contains(list, name),
    },
  }
}

const fn contains(list: &[u32], name: u32) -> bool {
  let mut index = 0;
  while index < list.len() {
    if list[index] == name {
      return true;
    }
    index += 1;
  }
  false
}
