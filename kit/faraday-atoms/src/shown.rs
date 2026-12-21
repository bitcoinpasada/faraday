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

    /// Invariant: A copy of a text the frame keeps past the model's borrow holds a plain text as it was and a secret as nothing.
    /// Regression: The kept copy of a secret carries its text into the record the screen template reads after the page, so it outlives the screen that showed it.
    /// Owner: kit
    #[test]
    fn a_kept_copy_holds_plain_text_and_never_a_secret() {
        assert_eq!(Shown::plain("Back").kept().as_str(), "Back");
        let made = Shown::made(faraday_text::text!("Step {} of {}", 2, 3));
        assert_eq!(made.kept().as_str(), "Step 2 of 3");
        let kept = Shown::secret("abandon").kept();
        assert_eq!(kept.as_str(), "");
        assert!(!kept.is_secret());
    }

    /// Invariant: A long address or txid is shortened to its first two groups of four, an ellipsis and its last four characters, and a short one is shown whole in groups of four.
    /// Regression: The shortened form drops or repeats a character at the join, or cuts a short one that fits.
    /// Owner: kit
    #[test]
    fn a_long_text_is_shortened_to_its_start_and_its_end_and_a_short_one_is_whole() {
        assert_eq!(short("bc1qar0srrr7xfkv").as_str(), "bc1q ar0s rrr7 xfkv");
        assert_eq!(short("bc1qar0srrr7xfkvy").as_str(), "bc1q ar0s … fkvy");
        let address = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
        assert_eq!(short(address).as_str(), "bc1q ar0s … 5mdq");
    }

    /// Invariant: A whole number is shown with a comma before each group of three digits from the right, and none before the first group.
    /// Regression: A comma leads a number whose digits fill whole groups, or the groups are counted from the left.
    /// Owner: kit
    #[test]
    fn a_whole_number_has_a_comma_before_each_group_of_three_from_the_right() {
        for (n, shown) in [
            (0, "0"),
            (999, "999"),
            (1_000, "1,000"),
            (12_345, "12,345"),
            (123_456, "123,456"),
            (1_234_567, "1,234,567"),
        ] {
            assert_eq!(thousands(n).as_str(), shown);
        }
    }
}
