//! What a press on a row of the session pane names. The pane is the session owner's and a page
//! shows it in its own press, which carries this one (`Press::Session`); the pane's model is
//! generic over its press, so the page's press holds what the owner built.

use faraday_kernel::{KeyId, WalletId};
use faraday_organisms::Pressed;

/// What a press on the session pane sends. The session answers none of them: the frame routes
/// each to the feature that opens what it names (the key's, the wallet's, Files).
#[derive(Clone, PartialEq, Pressed)]
pub enum SessionPress {
    /// A key's row: open the key.
    Key(KeyId),
    /// A wallet's row: open the wallet.
    Wallet(WalletId),
    /// The Files row of the Waiting band.
    Files,
}
