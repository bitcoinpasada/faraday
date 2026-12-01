use core::marker::PhantomData;

use faraday_entropy::FrameStats;
use faraday_kernel::session::{OwnCounts, OwnSource};

/// What `present` works out for the screen (04 §2): the page's state and the session's counts,
/// read and not worked out again.
pub struct Model<'s> {
    /// A source has been chosen: until then no pad is live.
    pub chosen: bool,
    /// The source shown.
    pub source: OwnSource,
    /// Dice are typed (the box) rather than pressed.
    pub typing: bool,
    /// The rank picked, waiting for its suit.
    pub rank: Option<u8>,
    /// The last camera frame taken's statistics, taken or refused.
    pub last_frame: Option<FrameStats>,
    /// What the last press could not do.
    pub note: Option<&'static str>,
    /// Entries in the shown source's batch.
    pub batch_len: usize,
    /// Add takes the batch.
    pub can_add: bool,
    /// A batch was just added and the page shows it, with Done and Another.
    pub done: bool,
    /// Pointer and keys is offered as a source.
    pub pointer_keys_offered: bool,
    /// What was added in this session, read from the session.
    pub counts: OwnCounts,
    pub(crate) shown: PhantomData<&'s ()>,
}
