//! The words of the removable medium, in every form a sentence takes them: the one table, keyed by
//! the medium. A card says "card or stick"; a stick, and the desktop's own disk, say "stick". A
//! feature asks `Show::medium` (or [`Words::of`] where it has no `Show`) and names no string of
//! its own for it, and a refusal carries the [`Medium`], never a `bool` for which noun.

use faraday_port::values::Medium;
use faraday_strings::Strings;

/// What a medium is called, in each form.
#[derive(Clone, Copy)]
pub struct Words<'a> {
    card: bool,
    s: &'a Strings,
}

impl<'a> Words<'a> {
    /// `medium`'s words in `s`.
    #[must_use]
    pub fn of(s: &'a Strings, medium: Medium) -> Self {
        Words {
            card: medium == Medium::SdCard,
            s,
        }
    }

    /// "stick", "card or stick", mid-sentence.
    #[must_use]
    pub fn noun(self) -> &'static str {
        if self.card {
            self.s.medium_card_or_stick_inline
        } else {
            self.s.medium_stick_inline
        }
    }

    /// "a stick", "a card or stick", mid-sentence.
    #[must_use]
    pub fn a_noun(self) -> &'static str {
        if self.card {
            self.s.medium_a_card_or_stick_inline
        } else {
            self.s.medium_a_stick_inline
        }
    }

    /// "sticks", "cards or sticks", mid-sentence.
    #[must_use]
    pub fn nouns(self) -> &'static str {
        if self.card {
            self.s.medium_cards_or_sticks_inline
        } else {
            self.s.medium_sticks_inline
        }
    }

    /// "Stick", "Card or stick": the start of a label.
    #[must_use]
    pub fn cap(self) -> &'static str {
        if self.card {
            self.s.medium_card_or_stick
        } else {
            self.s.medium_stick
        }
    }

    /// "A stick", "A card or stick": the start of a sentence.
    #[must_use]
    pub fn a_cap(self) -> &'static str {
        if self.card {
            self.s.medium_a_card_or_stick
        } else {
            self.s.medium_a_stick
        }
    }

    /// "for the stick", mid-sentence.
    #[must_use]
    pub fn for_the(self) -> &'static str {
        if self.card {
            self.s.medium_for_the_card_or_stick_inline
        } else {
            self.s.medium_for_the_stick_inline
        }
    }

    /// "For the stick": the start of a label.
    #[must_use]
    pub fn for_the_cap(self) -> &'static str {
        if self.card {
            self.s.medium_for_the_card_or_stick
        } else {
            self.s.medium_for_the_stick
        }
    }

    /// "from the stick", mid-sentence.
    #[must_use]
    pub fn from_the(self) -> &'static str {
        if self.card {
            self.s.medium_from_the_card_or_stick_inline
        } else {
            self.s.medium_from_the_stick_inline
        }
    }

    /// "From the stick": the start of a label.
    #[must_use]
    pub fn from_the_cap(self) -> &'static str {
        if self.card {
            self.s.medium_from_the_card_or_stick
        } else {
            self.s.medium_from_the_stick
        }
    }

    /// "on the stick", mid-sentence.
    #[must_use]
    pub fn on_the(self) -> &'static str {
        if self.card {
            self.s.medium_on_the_card_or_stick
        } else {
            self.s.medium_on_the_stick
        }
    }

    /// "On the stick": the start of a label.
    #[must_use]
    pub fn on_the_cap(self) -> &'static str {
        if self.card {
            self.s.medium_on_box_card_or_stick
        } else {
            self.s.medium_on_box_stick
        }
    }

    /// "On this stick": the start of a label.
    #[must_use]
    pub fn on_this_cap(self) -> &'static str {
        if self.card {
            self.s.medium_on_this_card_or_stick
        } else {
            self.s.medium_on_this_stick
        }
    }

    /// "to write to the stick", mid-sentence.
    #[must_use]
    pub fn to_write_to(self) -> &'static str {
        if self.card {
            self.s.medium_to_write_to_the_card_or_stick_inline
        } else {
            self.s.medium_to_write_to_the_stick_inline
        }
    }

    /// "Stick {}", "Card or stick {}": a numbered place on the backup board, to fill.
    #[must_use]
    pub fn numbered(self) -> &'static str {
        if self.card {
            self.s.board_card_or_stick
        } else {
            self.s.board_stick
        }
    }

    /// What the medium the machine started from is called where the sentence names it whole:
    /// "USB stick", "SD card".
    #[must_use]
    pub fn started_from_full(self) -> &'static str {
        if self.card {
            self.s.medium_started_from_sd_card
        } else {
            self.s.medium_usb_stick
        }
    }

    /// What the medium the machine started from is called where a sentence says it: "stick",
    /// "SD card".
    #[must_use]
    pub fn started_from(self) -> &'static str {
        if self.card {
            self.s.medium_started_from_sd_card
        } else {
            self.s.medium_stick_inline
        }
    }
}

/// The name of the storage that is in the way of keys, when some is: the keys refuse to come in
/// while it is attached.
#[must_use]
pub fn stick_in_the_way(facts: &crate::Facts) -> Option<&'static str> {
    facts
        .stick_in()
        .then(|| Words::of(&faraday_strings::EN, facts.medium).noun())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: A card's words say "card or stick" in every form and a stick's, and the desktop's own disk's, say "stick", so a screen worded from the table reads the same medium whichever feature words it.
    /// Regression: Each feature chose between "card or stick" and "stick" by itself, and a few treated the desktop as a card or as neither.
    /// Owner: app
    #[test]
    fn a_card_says_card_or_stick_and_a_stick_and_the_desktop_say_stick() {
        let words = |m| Words::of(&faraday_strings::EN, m);
        let forms = |w: Words| {
            [
                w.noun(),
                w.a_noun(),
                w.nouns(),
                w.cap(),
                w.for_the(),
                w.for_the_cap(),
                w.from_the(),
                w.from_the_cap(),
                w.on_the(),
                w.on_the_cap(),
                w.on_this_cap(),
                w.to_write_to(),
            ]
        };
        for form in forms(words(Medium::SdCard)) {
            assert!(
                form.to_lowercase().contains("card or stick")
                    || form.to_lowercase().contains("cards or sticks"),
                "{form}"
            );
        }
        for m in [Medium::Stick, Medium::Desktop] {
            for form in forms(words(m)) {
                assert!(!form.to_lowercase().contains("card"), "{form}");
            }
            assert_eq!(words(m).started_from(), "stick");
        }
        assert_eq!(words(Medium::SdCard).started_from(), "SD card");
    }
}
