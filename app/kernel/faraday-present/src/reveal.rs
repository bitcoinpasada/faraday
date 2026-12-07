//! The reveal part's drawing (04 §12.6.6): a feature's `Reveal` and the values it lends, mapped
//! to the kit's masked secret, as `pass_model` maps the passphrase field. The feature names
//! neither the mask nor `Shown::secret`.

use faraday_kernel::reveal::Reveal;
use faraday_organisms::content::Block;
use faraday_organisms::{RevealForm, RevealModel, Shown};

/// The masked secret of `part`'s key `k`: each row's label and the value the feature lends, which
/// it lends only while `part.is_open(k)`. Open, a lent value is drawn as the secret it is; shut,
/// or with nothing lent, the row holds nothing and the kit draws its mask.
pub fn block<'s, K: Copy + Eq, A>(
    part: &Reveal<K>,
    k: K,
    rows: Vec<(Shown<'s>, Option<&'s str>)>,
    mono: bool,
    form: RevealForm<'s, A>,
) -> Block<'s, A> {
    let open = part.is_open(k);
    let rows = rows
        .into_iter()
        .map(|(label, value)| {
            let value = match value {
                Some(v) if open => Shown::secret(v),
                Some(_) | None => Shown::plain(""),
            };
            (label, value)
        })
        .collect();
    Block::Reveal(RevealModel::new(rows, open, mono, form))
}

/// A secret typed back to be checked (Convert's Check my copy): one dot for each character typed,
/// never the text, as the passphrase field draws a masked count.
#[must_use]
pub fn typed_mask<'s>(count: usize) -> Shown<'s> {
    Shown::made(faraday_text::Text::of(&"\u{2022}".repeat(count)))
}
