use faraday_kernel::{AnyChange, ChangeId, Message};
use faraday_present::Pressed;

#[derive(Message)]
#[expect(
    clippy::large_enum_variant,
    reason = "the enum carries the domain's real types, which differ in size; a value is moved once"
)]
pub enum Msg {
    List(faraday_vault_list::Msg),
    Unlock(faraday_vault_unlock::Msg),
    Contents(faraday_vault_contents::Msg),
    Seal(faraday_vault_seal::Msg),
    Totp(faraday_totp::Msg),
    Gpg(faraday_gpg::Msg),
    Press(Press),
    #[withheld]
    Given(ChangeId, AnyChange),
}

impl From<Press> for Msg {
    /// The other children's pages press nothing yet; the ticket that fills one routes its press
    /// here as the list's is.
    fn from(press: Press) -> Msg {
        match press {
            Press::List(p) => Msg::List(p.into()),
            Press::Unlock(p) => match p {},
            Press::Contents(p) => match p {},
            Press::Seal(p) => match p {},
            Press::Totp(p) => match p {},
            Press::Gpg(p) => match p {},
        }
    }
}

pub use faraday_kernel::Top as Out;

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    List(faraday_vault_list::Press),
    Unlock(faraday_vault_unlock::Press),
    Contents(faraday_vault_contents::Press),
    Seal(faraday_vault_seal::Press),
    Totp(faraday_totp::Press),
    Gpg(faraday_gpg::Press),
}
