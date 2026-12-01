use core::marker::PhantomData;

use crate::entries::Entry;

/// What `present` works out for the screen (04 §2): every wallet known, and the one shown.
pub struct Model<'s> {
    pub entries: Vec<Entry>,
    /// The wallet shown, as an index into `entries`, held to the list.
    pub at: usize,
    pub(crate) held: PhantomData<&'s ()>,
}
