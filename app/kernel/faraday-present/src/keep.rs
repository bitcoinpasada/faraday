//! What a seed's vault record keeps beside its words (`docs/VAULT.md` §7): **Keep its codex32 set**
//! and **Keep its BIP-85 origin**, asked before a session seed that has one is saved. [`fields_of`]
//! says which a seed has, [`rows`] draws the ticks and [`dialog`] the sheet, so no screen builds
//! either; a step flow declares the sheet as `ShowFlow::keep_line`. A flow's answers stand for the
//! whole flow ([`KeepLeft`]): it asks once about each seed, and what was left out is left out of
//! every save the flow makes. The seed's own set and origin are never changed by a choice.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::{Public, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{ButtonModel, ButtonsModel, Offered, RowModel, Shown, Style};
use faraday_port::values::Anchor;
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_vault::records::field;

/// Where the sheet's scroll stands.
pub const SCROLL: Anchor = Anchor {
    scope: "keep in a vault",
    n: 0,
};

/// A lookup. The fields a vault record of the session key `fp` may leave out, in the order the
/// sheet lists them; none: nothing is asked.
#[must_use]
pub fn fields_of(view: &View<'_>, fp: Fingerprint) -> Vec<u8> {
    let keys = view.session.keys();
    let Some(info) = keys.position(fp).and_then(|k| keys.info(k)) else {
        return Vec::new();
    };
    [
        (field::KEY_CODEX32, info.codex32.is_some()),
        (field::KEY_CHILD, info.child_of.is_some()),
    ]
    .into_iter()
    .filter(|f| f.1)
    .map(|f| f.0)
    .collect()
}

/// A seed the sheet asks about, and each field with whether it is kept.
#[derive(Public, PartialEq, Eq)]
pub struct KeepAsk {
    /// The seed's fingerprint.
    pub fp: Fingerprint,
    /// Its label.
    pub label: Text,
    /// The fields it has, each kept until it is unticked.
    pub keeps: Vec<(u8, bool)>,
}

/// What the person left out in one flow, and the seeds its sheet asked about. It lives and goes
/// with the flow.
#[derive(Public, Default)]
pub struct KeepLeft {
    left: Vec<(Fingerprint, u8)>,
    asked: Vec<Fingerprint>,
}

impl KeepLeft {
    /// The seeds of `fps` to ask about: each that has a set or an origin, once, and none this
    /// flow asked about before.
    #[must_use]
    pub fn asks(&self, view: &View<'_>, fps: &[Fingerprint]) -> Vec<KeepAsk> {
        let mut asks: Vec<KeepAsk> = Vec::new();
        for &fp in fps {
            if self.asked.contains(&fp) || asks.iter().any(|a| a.fp == fp) {
                continue;
            }
            let keeps: Vec<_> = fields_of(view, fp).into_iter().map(|n| (n, true)).collect();
            let keys = view.session.keys();
            if let Some(info) = keys.position(fp).and_then(|k| keys.info(k))
                && !keeps.is_empty()
            {
                asks.push(KeepAsk {
                    fp,
                    label: Text::of(info.label.as_str()),
                    keeps,
                });
            }
        }
        asks
    }

    /// The sheet's Save: its choices stand for the rest of the flow.
    pub fn answered(&mut self, asks: &[KeepAsk]) {
        for a in asks {
            self.asked.push(a.fp);
            self.left
                .extend(a.keeps.iter().filter(|k| !k.1).map(|k| (a.fp, k.0)));
        }
    }

    /// Each seed asked about, with the fields left out of its record.
    #[must_use]
    pub fn answers(&self) -> Vec<(Fingerprint, Vec<u8>)> {
        let asked = self.asked.iter();
        asked.map(|&fp| (fp, self.left_out(fp))).collect()
    }

    /// The fields left out of the record of seed `fp`.
    #[must_use]
    pub fn left_out(&self, fp: Fingerprint) -> Vec<u8> {
        self.left
            .iter()
            .filter(|l| l.0 == fp)
            .map(|l| l.1)
            .collect()
    }
}

/// What a seed's record can leave out, each ticked while it is kept.
pub fn rows<'s, A>(
    s: &'static Strings,
    keeps: &[(u8, bool)],
    press: impl Fn(usize) -> Offered<A>,
) -> Block<'s, A> {
    Block::Rows(
        keeps
            .iter()
            .enumerate()
            .map(|(k, &(number, kept))| {
                let name = if number == field::KEY_CODEX32 {
                    s.vault_copy_keep_codex32
                } else {
                    s.vault_copy_keep_child
                };
                let row = RowModel::pick(Shown::plain(name), Shown::made(Text::new()), press(k));
                row.chosen(kept)
            })
            .collect(),
    )
}

/// The sheet asked before the seeds `asks` (each its label and its fields) are saved into the
/// vault `into`: the fields each record keeps, with **Save** and **Cancel**. A heading names a seed
/// only where the sheet lists more than one. `tick` is the press of seed `i`'s field `k`.
pub fn dialog<'s, 'a, A: Clone>(
    asks: impl ExactSizeIterator<Item = (&'a Text, &'a [(u8, bool)])>,
    into: &Text,
    s: &'static Strings,
    tick: impl Fn(usize, usize) -> Offered<A>,
    (save, cancel): (Offered<A>, A),
) -> DialogModel<'s, A> {
    let heads = asks.len() > 1;
    let mut body = vec![Block::Headline(Shown::made(Text::fill(
        s.secret_out_save_into,
        &[into],
    )))];
    for (i, (label, keeps)) in asks.enumerate() {
        if heads {
            body.push(Block::Heading(Shown::made(label.clone())));
        }
        body.push(rows(s, keeps, |k| tick(i, k)));
    }
    let button = |label, style, offered| ButtonModel::new(Shown::plain(label), style, offered);
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(body),
            foot: ButtonsModel::row(vec![
                button(
                    s.vault_copy_cancel,
                    Style::Tonal,
                    Offered::Yes(cancel.clone()),
                ),
                button(s.vault_save, Style::Filled, save),
            ]),
            beside: Some(cancel.clone()),
            close: faraday_organisms::Close::Press(cancel),
            scroll: SCROLL,
        },
        want: 0.0,
    }
}
