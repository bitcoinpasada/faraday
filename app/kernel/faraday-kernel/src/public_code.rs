//! A public text a feature offers as a code on the QR sheet with words of its own (`main`'s
//! `QrView::public`): a wallet's file, an account key. A value the sheet words itself is a
//! [`crate::CodeOf`].

use faraday_text::Text;

use crate::WalletId;

/// A public text to show as a code: its title, what the code holds and the picture the sheet
/// offers of it. Its maker has checked that the text is public; a secret goes as
/// [`crate::SecretOut`].
pub struct PublicCode {
    /// The title over the code, and over the picture's lines.
    pub title: Text,
    /// What the code holds.
    pub text: Text,
    /// The text is an account key, with its `ur:crypto-account` form where it has one, which is
    /// the code shown first.
    pub key: Option<Option<Text>>,
    /// The codes start as numbered parts, as Specter DIY scans its command.
    pub parts: bool,
    /// The text is shown whole under its code.
    pub whole: bool,
    /// A caution under the title: a silent payments address no loaded key has checked.
    pub caution: Option<Text>,
    /// The wallet the text describes: while one of its keys waits for its backup, the sheet says
    /// to back up before receiving.
    pub wallet: Option<WalletId>,
    /// The picture's file name.
    pub name: Text,
    /// The lines under the code in the picture.
    pub lines: Vec<Text>,
}
