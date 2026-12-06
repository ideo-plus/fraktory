//! Comments and reviews made after the re-evaluation run was created.

use super::ActivitySource;

/// Comments and reviews created or edited after the re-evaluation run was created. The run cannot have seen them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
  /// One of the sources could not be read.
  Unreadable(ActivitySource),
  /// The number of comments and reviews, summed over every source.
  Count(u64),
}
