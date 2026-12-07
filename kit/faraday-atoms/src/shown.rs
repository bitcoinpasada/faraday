//! Every text a kit model holds, and whether it is a secret (04 §11).

use faraday_text::Text;

/// Every text a kit model holds. Its variants are private.
#[derive(Clone)]
pub struct Shown<'s>(Kind<'s>);

#[derive(Clone)]
enum Kind<'s> {
    Plain(&'s str),
    Made(Text),
    Secret(&'s str),
}

/// A text that is no secret: a `Text` the app holds or a fixed string.
#[derive(Clone, Copy)]
pub struct PlainRef<'s>(Plain<'s>);

#[derive(Clone, Copy)]
enum Plain<'s> {
    Text(&'s Text),
    Fixed(&'static str),
}

impl<'s> From<&'s Text> for PlainRef<'s> {
    fn from(text: &'s Text) -> Self {
        PlainRef(Plain::Text(text))
    }
}

impl From<&'static str> for PlainRef<'_> {
    fn from(text: &'static str) -> Self {
        PlainRef(Plain::Fixed(text))
    }
}

impl<'s> Shown<'s> {
    /// Text that is no secret: a `Text` the app holds, or a fixed string.
    pub fn plain(text: impl Into<PlainRef<'s>>) -> Self {
        Shown(Kind::Plain(match text.into().0 {
            Plain::Text(t) => t.as_str(),
            Plain::Fixed(s) => s,
        }))
    }

    /// A secret on show: a `SecretText`, a reveal's text or the passphrase part's view.
    pub fn secret(text: &'s str) -> Self {
        Shown(Kind::Secret(text))
    }

    /// The plain text `present` made, held by the model for the frame (04 §11). Never a secret:
    /// no secret constructor takes owned text.
    pub fn made(text: Text) -> Shown<'static> {
        Shown(Kind::Made(text))
    }

    /// The text, to draw.
    pub fn as_str(&self) -> &str {
        match &self.0 {
            Kind::Plain(s) | Kind::Secret(s) => s,
            Kind::Made(t) => t.as_str(),
        }
    }

    /// A copy the frame may keep past the model's borrow, for a record the screen template
    /// reads after the page (`crate::FlowWay`). A secret is never copied: it keeps nothing.
    pub fn kept(&self) -> Shown<'static> {
        match &self.0 {
            Kind::Secret(_) => Shown::made(Text::of("")),
            Kind::Plain(s) => Shown::made(Text::of(s)),
            Kind::Made(t) => Shown::made(t.clone()),
        }
    }

    /// Whether it is a secret on show: drawing it sets the frame's `secret` flag (04 §11).
    pub fn is_secret(&self) -> bool {
        matches!(self.0, Kind::Secret(_))
    }
}

/// An address or a txid in groups of four.
pub fn grouped(s: &str) -> Text {
    let mut out = Text::with_room(s.len() + s.len() / 4);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// The first two groups of four, an ellipsis and the last four
/// characters.
pub fn short(s: &str) -> Text {
    let count = s.chars().count();
    if count <= 16 {
        return grouped(s);
    }
    let head_end = s.char_indices().nth(8).map_or(s.len(), |(i, _)| i);
    let tail_start = s.char_indices().nth(count - 4).map_or(s.len(), |(i, _)| i);
    let mut out = grouped(&s[..head_end]);
    out.push_str(" … ");
    out.push_str(&s[tail_start..]);
    out
}

/// A key fingerprint: eight lower-case hex digits, never split (DESIGN §4.4).
pub fn fp_text(fp: [u8; 4]) -> Text {
    faraday_text::text!("{:02x}{:02x}{:02x}{:02x}", fp[0], fp[1], fp[2], fp[3])
}

/// An amount in BTC with eight decimals.
pub fn btc(sat: u64) -> Text {
    faraday_text::text!("{}.{:08}", sat / 100_000_000, sat % 100_000_000)
}

/// A whole number with thousands separators.
pub fn thousands(n: u64) -> Text {
    let s = Text::num(n);
    let mut out = Text::with_room(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::testing::*;

    fn drawn(label: Shown<'_>) -> bool {
        let mut c = canvas(160);
        frame(&mut c, &at_rest(None), |ui| {
            crate::button::draw(
                &crate::button::ButtonModel {
                    label,
                    style: crate::Style::Filled,
                    offered: crate::offered::Offered::Yes(P(1)),
                    chosen: false,
                    icon: None,
                },
                ui,
                (10.0, 10.0, None, 40.0),
            );
        })
        .secret
    }

    /// Invariant: Text `present` made is held as plain text: it is never a secret and drawing it leaves the frame's secret flag unset.
    /// Regression: The owned form is marked secret, or a secret is made from owned text, so the frame's flag and the ink's mark disagree with what is on show.
    /// Owner: kit
    #[test]
    fn made_text_is_never_secret_and_does_not_flag_the_frame() {
        let made = Shown::made(faraday_text::text!("Step {} of {}", 2, 3));
        assert!(!made.is_secret());
        assert_eq!(made.as_str(), "Step 2 of 3");
        assert!(!drawn(made));
        assert!(drawn(Shown::secret("abandon")));
    }

    /// Invariant: A fingerprint is eight lower-case hex digits and an amount is BTC with eight places, whichever screen shows it.
    /// Regression: A screen keeps its own copy and shows a fingerprint in upper case or an amount as "0.0006".
    /// Owner: kit
    #[test]
    fn a_fingerprint_and_an_amount_have_one_spelling() {
        assert_eq!(fp_text([0x73, 0xc5, 0xda, 0x0a]).as_str(), "73c5da0a");
        assert_eq!(btc(60_000).as_str(), "0.00060000");
        assert_eq!(btc(2_100_000_000_000_000).as_str(), "21000000.00000000");
    }
}
