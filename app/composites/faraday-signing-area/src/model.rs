use core::marker::PhantomData;
use faraday_kernel::Never;

/// The page under the sheets: one variant per page.
pub enum Body<'s> {
    /// The spend page's model.
    Spend(Box<faraday_spend::Model<'s>>),
    /// The decode page's model.
    Decode(faraday_decode::Model<'s>),
    /// The nonce check page's model.
    NonceCheck(faraday_decode::NonceModel<'s>),
    /// The signer check page's model.
    SignerCheck(faraday_decode::SignerModel<'s>),
    /// The message page's model.
    Message(faraday_messages::Model<'s>),
    /// The check message page's model.
    CheckMessage(faraday_messages::Model<'s>),
}

/// The sheets over a page.
pub enum Over<'s> {
    #[doc(hidden)]
    None(Never, PhantomData<&'s ()>),
}
