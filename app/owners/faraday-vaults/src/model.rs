use core::marker::PhantomData;

/// What `present` works out for the screen (04 §2): the list's page, which Create is part of;
/// the other children's pages come with their tickets.
pub struct Model<'s>(pub faraday_vault_list::Model<'s>);

/// The vault area's sheets over a page, as 06 §4.2's `Over::Vaults` holds them.
pub struct SheetModel<'s>(PhantomData<&'s ()>);
