use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_present::Present;

use crate::{CheckRefusal, Messages, Model, Refusal, SignRefusal, State};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for Refusal {}

impl Worded for SignRefusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match self {
            SignRefusal::NoSuchWallet => s.wallet_no_such_wallet,
            SignRefusal::NotSingleKey => s.message_single_key_only,
            SignRefusal::KeyNotHeld => s.message_key_not_held,
            SignRefusal::WaitsBackup => s.message_waits_backup,
            SignRefusal::NoKey => s.wallet_the_wallet_has,
            SignRefusal::NoOrigin => s.wallet_the_wallet_s_xpub,
            SignRefusal::NoPath => s.wallet_the_wallet_s,
            SignRefusal::NoneChosen => s.message_none_chosen,
            SignRefusal::NotWritten => s.message_not_written,
            SignRefusal::FormatNotAllowed => s.message_error_unsupported_format,
            SignRefusal::Unavailable => s.wallet_signing_unavailable,
        })
    }
}

impl Refused for SignRefusal {}

impl Worded for CheckRefusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            CheckRefusal::NoWallet => Line::Fixed(show.strings().check_not_an_address),
        }
    }
}

impl Refused for CheckRefusal {}

impl Present for Messages {
    type Model<'s> = Model<'s>;

    /// The screens are not built.
    fn present<'s>(_state: &'s State, _view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        todo!()
    }
}
