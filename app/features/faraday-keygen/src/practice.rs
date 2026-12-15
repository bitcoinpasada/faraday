//! New key in Practice (`docs/MODES.md` §7): every source still runs and shows its words, and
//! Lock in adds the next sample of the word count made in place of them (the first not loaded,
//! with or without `faraday`), because Practice takes only the public set. The Key card's line
//! says so, handed to the host strip and never drawn in the card.

use faraday_kernel::session::{AddKey, KeyInput};
use faraday_kernel::{Handout, View};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::KeyGen;

impl KeyGen {
    /// The sample Lock in adds in Practice: the first of the word count made that is not loaded.
    /// A lookup against the keys held.
    pub(crate) fn handout(&self, view: &View<'_>) -> Option<Handout> {
        // No sample stands in for a dealt set of shares (MODES §7).
        if !view.mode.practice || self.making.shares() {
            return None;
        }
        let n = self.making.words();
        let keys = view.session.keys();
        view.mode
            .samples?
            .handouts
            .iter()
            .find(|h| {
                usize::from(h.words) == n
                    && keys.position_of(h.plain).is_none()
                    && keys.position_of(h.with_passphrase).is_none()
            })
            .copied()
    }

    /// The change that adds `handout`: its word repeated, no passphrase.
    pub(crate) fn handout_key(handout: &Handout) -> AddKey {
        let mut words = SecretText::new();
        for i in 0..handout.words {
            if i > 0 {
                words.push(' ');
            }
            words.push_str(handout.name);
        }
        AddKey {
            key: KeyInput::Words(words),
            passphrase: None,
        }
    }

    /// The sample as the lines name it: "ocean ×12" and its fingerprint.
    pub(crate) fn handout_names(handout: &Handout, s: &faraday_strings::Strings) -> (Text, Text) {
        (
            Text::fill(
                s.sample_words,
                &[
                    &Text::of(handout.name),
                    &Text::num(u64::from(handout.words)),
                ],
            ),
            faraday_organisms::fp_text(handout.plain),
        )
    }
}
