use faraday_kernel::{AtLock, Flow};

use faraday_text::secret::SecretText;

use crate::{CheckFlow, Page, SignFlow};

impl State {
    /// The Guide's section of the card Sign a message stands at.
    #[must_use]
    pub fn sign_guide_part(&self) -> Option<&'static str> {
        self.sign.guide_part()
    }

    /// The Guide's section of the card Check a message stands at.
    #[must_use]
    pub fn check_guide_part(&self) -> Option<&'static str> {
        self.check.guide_part()
    }

    /// Whether Sign a message is in progress: a card done or a message typed.
    #[must_use]
    pub fn sign_begun(&self) -> bool {
        self.sign.begun()
    }

    /// Whether Sign a message can begin afresh with `text` and lose nothing: no message typed
    /// waits for its signature, and the field holds this one whole.
    ///
    /// # Errors
    /// Why it cannot.
    pub fn takes_text(&self, text: &SecretText) -> Result<(), crate::SignRefusal> {
        self.sign.inner().takes_text(text)
    }
}

/// What a lock drops: a message to sign and its signature are public, and a typed message that
/// is itself a secret is emptied (`main`'s `MessageArea::clear`).
#[derive(AtLock)]
pub struct State {
    /// The page on show.
    #[lock(public)]
    pub(crate) page: Page,
    #[lock(session)]
    pub(crate) sign: Flow<SignFlow>,
    #[lock(session)]
    pub(crate) check: Flow<CheckFlow>,
}
