//! The reveal part's drawing (04 §12.6.6): a feature's `Reveal` and the values it lends, mapped
//! to the kit's masked secret, as `pass_model_keyed` maps the passphrase field. The feature names
//! neither the mask nor `Shown::secret`.

use faraday_kernel::reveal::Reveal;
use faraday_organisms::content::{Block, Organism};
use faraday_organisms::qr_grid::QrGridModel;
use faraday_organisms::{QrModel, RevealForm, RevealModel, Shown};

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

/// A secret on a page whose one eye hides everything it shows (the codex32 worksheet): `masked` is
/// what stands in its place while the page is hidden, none while it shows. A secret shown is
/// drawn as the secret it is.
#[must_use]
pub fn or_masked<'s>(masked: Option<Shown<'s>>, secret: &'s str) -> Shown<'s> {
    masked.unwrap_or_else(|| Shown::secret(secret))
}

/// `n` characters of a page hidden so: a bullet for each.
#[must_use]
pub fn dots(n: usize) -> Shown<'static> {
    Shown::made(faraday_text::Text::of(&"\u{2022}".repeat(n))) // public text: bullets alone
}

/// The masked secret of `part`'s key `k` where the secret is a code (Convert's SeedQR): open, the
/// code the feature lends, which it lends only while `part.is_open(k)`, drawn by the kit's reveal
/// through the QR part; shut, or with nothing lent, the one row `label` holding nothing, which the
/// kit draws as its mask.
pub fn code_block<'s, K: Copy + Eq, A>(
    part: &Reveal<K>,
    k: K,
    label: Shown<'s>,
    code: Option<QrModel<'s>>,
    form: RevealForm<'s, A>,
) -> Block<'s, A> {
    let open = part.is_open(k);
    let model = match code {
        Some(code) if open => RevealModel::new(Vec::new(), true, true, form).with_code(code),
        Some(_) | None => RevealModel::new(vec![(label, Shown::plain(""))], open, true, form),
    };
    Block::Reveal(model)
}

/// The masked secret of `part`'s key `k` where the secret is a code copied by hand square by
/// square (Back up's SeedQR): open, the grid the feature lends, which it lends only while
/// `part.is_open(k)`, drawn by the kit's QR grid, then the reveal's Hide; shut, or with nothing
/// lent, the one row `label` holding nothing, which the kit draws as its mask, with its Show.
pub fn qr_block<'s, K: Copy + Eq, A>(
    part: &Reveal<K>,
    k: K,
    label: Shown<'s>,
    grid: Option<QrGridModel<'s, A>>,
    form: RevealForm<'s, A>,
) -> Vec<Block<'s, A>> {
    let open = part.is_open(k);
    match grid {
        Some(grid) if open => vec![
            Block::Part(Organism::QrGrid(grid)),
            Block::Reveal(RevealModel::new(Vec::new(), true, true, form)),
        ],
        Some(_) | None => vec![Block::Reveal(RevealModel::new(
            vec![(label, Shown::plain(""))],
            open,
            true,
            form,
        ))],
    }
}
