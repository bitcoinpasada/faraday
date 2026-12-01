use crate::make::Make;

/// What `present` works out for the screen (04 §2): the flow, read and never changed. The cards
/// are drawn from it by the screens.
pub struct Model<'s> {
    pub make: &'s Make,
}
