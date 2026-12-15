//! The wallet confirmation sheet (DESIGN §4, "The wallet confirmation sheet"; F254, F132; 04
//! §12.6, K22): the wallet the session held back, its key rows worked out once when it arrives,
//! its descriptor checksum, the line to compare them by, **Hold to add this wallet** and Cancel.
//! The checksum row is the one rule of every sheet (`docs/WALLETS.md` §3.5): the checksum the
//! setup gave, with "holds", where it gave one that held ([`given_checksum`],
//! [`WalletConfirm::with_given`]); else the wallet's own, labelled "worked out here, none given".
//! A flow declares the wallet it holds (`ShowFlow::confirm_line`); the step-flow fill places the sheet
//! as the flow's dialog, and a page that is no flow places [`dialog`] among its sheets, so no
//! screen builds one of its own.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::{KeyPath, WalletPolicy};
use faraday_kernel::session::Confirm;
use faraday_kernel::{Ctx, Public};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{
    ButtonModel, ButtonsModel, CautionModel, CautionSize, HoldModel, HoldTone, Offered, RowModel,
    Shown, Style,
};
use faraday_port::values::Anchor;
use faraday_strings::Strings;
use faraday_text::Text;

/// The sheet's hold, in the motion store.
const HOLD: Anchor = Anchor {
    scope: "flow confirm",
    n: 0,
};

/// What a key loaded here says of a key of the wallet.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum KeyMark {
    /// A key loaded here, at its path: the wallet's key is its own.
    Yours,
    /// A key loaded here under that fingerprint, whose key at that path is another.
    Wrong,
    /// No key loaded here has that fingerprint.
    Other,
}

/// One key of the wallet as the sheet lists it. Nothing here is a secret.
#[derive(Public, PartialEq, Eq)]
pub struct ConfirmKey {
    /// The key's fingerprint, where its origin names one.
    pub fingerprint: Option<Fingerprint>,
    /// Its path, where its origin names one.
    pub path: Option<Text>,
    /// The extended public key whole.
    pub xpub: Text,
    /// What a key loaded here says of it.
    pub mark: KeyMark,
}

/// The rows of a wallet of several keys as the confirmation sheet lists them, worked out once:
/// each key with what a key loaded here says of it, the checksum, who spends it alone. Check a
/// multisig setup's Result draws the same rows by [`ConfirmRows::rows`], so the two read alike.
#[derive(Public)]
pub struct ConfirmRows {
    keys: Vec<ConfirmKey>,
    checksum: Text,
    /// The checksum is the one the setup gave, and it held.
    given: bool,
    /// A key not of the wallet's own that spends it alone by its key path (F132): its x-only key.
    alone: Option<Text>,
}

/// The wallet the session held back for its sheet, with what the sheet shows worked out once.
#[derive(Public)]
pub struct WalletConfirm {
    confirm: Confirm,
    rows: ConfirmRows,
}

impl ConfirmRows {
    /// Costs a key derivation for each key of the wallet under a fingerprint loaded here. Each
    /// key's fingerprint, path and whole extended key, and whether a key loaded here is it; the
    /// checksum; who spends it alone.
    #[must_use]
    pub fn of(cx: &Ctx<'_>, policy: &WalletPolicy) -> ConfirmRows {
        let held = cx.view.session.keys();
        let keys = policy
            .keys()
            .iter()
            .map(|k| {
                let (fp, path) = (k.fingerprint(), k.path());
                let mark = match (fp, path) {
                    (Some(fp), Some(path)) => match held.position(fp) {
                        None => KeyMark::Other,
                        Some(at) => match held.xpub_at(cx.compute, at, path) {
                            Some(x)
                                if x.public_key == k.xpub().public_key
                                    && x.chain_code == k.xpub().chain_code =>
                            {
                                KeyMark::Yours
                            }
                            _ => KeyMark::Wrong,
                        },
                    },
                    _ => KeyMark::Other,
                };
                ConfirmKey {
                    fingerprint: fp,
                    path: path.map(|p| Text::of(&p.to_string())),
                    xpub: Text::of(&k.xpub().to_string()),
                    mark,
                }
            })
            .collect();
        let alone = match policy.key_path() {
            Some(KeyPath::Other(key)) => Some(key.clone()),
            _ => None,
        };
        ConfirmRows {
            checksum: Text::of(policy.checksum()),
            given: false,
            keys,
            alone,
        }
    }

    /// The keys listed, in the wallet's order.
    #[must_use]
    pub fn keys(&self) -> &[ConfirmKey] {
        &self.keys
    }

    /// The rows with `checksum` for the wallet's own: the checksum of the descriptor as it was
    /// given (Check a multisig setup shows Core's, of the text it read).
    #[must_use]
    pub fn with_checksum(self, checksum: Text) -> ConfirmRows {
        ConfirmRows { checksum, ..self }
    }

    /// The rows with the checksum the setup gave (`given`, as [`given_checksum`] finds it) in
    /// place of the wallet's own, shown with "holds"; with none given, the rows as they were.
    #[must_use]
    pub fn with_given(self, given: Option<Text>) -> ConfirmRows {
        match given {
            Some(checksum) => ConfirmRows {
                checksum,
                given: true,
                ..self
            },
            None => self,
        }
    }

    /// The descriptor checksum the rows show.
    #[must_use]
    pub fn checksum(&self) -> &str {
        self.checksum.as_str()
    }

    /// A lookup. The checksum row's template (`docs/WALLETS.md` §3.5): "holds" where the
    /// checksum is the one the setup gave, else "worked out here, none given".
    #[must_use]
    pub fn checksum_template(&self, s: &'static Strings) -> &'static str {
        if self.given {
            s.mscheck_checksum_holds
        } else {
            s.mscheck_checksum_worked_out
        }
    }

    /// Whether a key not of the wallet's own spends it alone (F132).
    #[must_use]
    pub fn alone(&self) -> bool {
        self.alone.is_some()
    }

    /// A lookup. The rows as the sheet draws them: the wallet's `name` where it has one, the
    /// line of a key that spends it alone, each key with what a key loaded here says of it ("This
    /// seed" in the good tone at the places of `this_seed`, a key given to a check), then the
    /// checksum, its value `checksum` (the template it is filled in, "holds" or "worked out").
    #[must_use]
    pub fn rows<'s, A>(
        &self,
        s: &'static Strings,
        name: Option<&Text>,
        this_seed: &[usize],
        checksum: &'static str,
    ) -> Vec<Block<'s, A>> {
        let lost = |text: Text| {
            Block::Lost(CautionModel {
                text: Shown::made(text),
                size: CautionSize::Body,
            })
        };
        let good = |text: &'static str| {
            Block::Good(CautionModel {
                text: Shown::plain(text),
                size: CautionSize::Body,
            })
        };
        let mut body = Vec::new();
        if let Some(name) = name {
            body.push(Block::Fact {
                label: Shown::plain(s.wallet_confirm_name),
                value: Shown::made(name.clone()),
                mono: false,
            });
        }
        if let Some(key) = self.alone.as_ref() {
            body.push(lost(Text::fill(
                s.wallet_key_path_other,
                &[faraday_organisms::grouped(key.as_str()).as_str()],
            )));
        }
        for (i, key) in self.keys.iter().enumerate() {
            let mut head = Text::fill(s.mscheck_key, &[Text::num(i as u64 + 1).as_str()]);
            if let Some(fp) = key.fingerprint {
                head.push_str(" · ");
                head.push_str(faraday_organisms::fp_text(fp.0).as_str());
            }
            if let Some(path) = key.path.as_ref() {
                head.push_str(" · ");
                head.push_str(path.as_str());
            }
            body.push(Block::Rows(vec![RowModel {
                headline: Shown::made(head),
                supporting: Shown::made(faraday_organisms::grouped(key.xpub.as_str())),
                trailing: None,
                offered: Offered::No,
                chosen: false,
                whole: false,
                chevron: false,
            }]));
            match (key.mark, key.fingerprint, key.path.as_ref()) {
                (KeyMark::Yours, ..) => body.push(good(s.mscheck_yours)),
                (KeyMark::Wrong, Some(fp), Some(path)) => body.push(lost(Text::fill(
                    s.mscheck_wrong_key,
                    &[faraday_organisms::fp_text(fp.0).as_str(), path.as_str()],
                ))),
                _ => {}
            }
            if this_seed.contains(&i) {
                body.push(good(s.mscheck_this_seed));
            }
        }
        body.push(Block::Fact {
            label: Shown::plain(s.mscheck_checksum),
            value: Shown::made(Text::fill(checksum, &[self.checksum.as_str()])),
            mono: true,
        });
        body
    }
}

impl WalletConfirm {
    /// Costs what [`ConfirmRows::of`] costs. The sheet's rows of the wallet `confirm` holds.
    #[must_use]
    pub fn of(cx: &Ctx<'_>, confirm: Confirm) -> WalletConfirm {
        WalletConfirm {
            rows: ConfirmRows::of(cx, &confirm.policy),
            confirm,
        }
    }

    /// The sheet with the checksum the setup gave (`given`, as [`given_checksum`] finds it in the
    /// text the wallet was read from) shown with "holds" in place of the wallet's own; with none
    /// given, the sheet as it was. A flow that read the wallet from a text passes it here; one
    /// that made the wallet passes nothing.
    #[must_use]
    pub fn with_given(self, given: Option<Text>) -> WalletConfirm {
        WalletConfirm {
            rows: self.rows.with_given(given),
            confirm: self.confirm,
        }
    }

    /// The wallet held back, as the session gave it.
    #[must_use]
    pub fn confirm(&self) -> &Confirm {
        &self.confirm
    }

    /// The wallet held back, for the session to check again at the hold.
    #[must_use]
    pub fn into_confirm(self) -> Confirm {
        self.confirm
    }

    /// The keys the sheet lists, in the wallet's order.
    #[must_use]
    pub fn keys(&self) -> &[ConfirmKey] {
        self.rows.keys()
    }
}

/// Costs a checksum of the text. The checksum a setup's `text` gave with its descriptor, where
/// the text is one descriptor ending in `#` and its eight characters, and they hold: the sheet
/// shows it, as given, with "holds" (`docs/WALLETS.md` §3.5). Bitcoin Core's checksum of the text
/// as it came, which can differ from the wallet's own (its hardened marks, its keys as written).
/// None for a text of any other form (a setup file, a receive and a change descriptor, a
/// descriptor after a label) or with no checksum; one that fails is refused before any sheet.
#[must_use]
pub fn given_checksum(text: &str) -> Option<Text> {
    let text = text.trim();
    faraday_bip::descriptor::script_type(text)?;
    if !faraday_bip::descriptor::verify_checksum(text) {
        return None;
    }
    let (_, sum) = text.rsplit_once('#')?;
    Some(Text::of(sum))
}

/// The dialog of `sheet`: the head, the wallet's name, each key with what a key loaded here
/// says of it, the checksum, the compare line, then the hold, which `hold` offers; Cancel is the
/// dialog's action and its close, `cancel`. In the error tone where a key not of the wallet's
/// own spends it alone (F132). A lookup. The step-flow fill places it as a flow's dialog; a page
/// that is no flow (Files, where the Inbox's loader holds a wallet back) places the same dialog
/// among its sheets, so the sheet has one maker.
#[must_use]
pub fn dialog<'s, A: Clone>(
    sheet: &WalletConfirm,
    s: &'static Strings,
    hold: Offered<A>,
    cancel: A,
) -> DialogModel<'s, A> {
    let lost = |text: Text| {
        Block::Lost(CautionModel {
            text: Shown::made(text),
            size: CautionSize::Body,
        })
    };
    let mut body = vec![Block::Headline(Shown::plain(s.wallet_confirm_head))];
    body.extend(sheet.rows.rows(
        s,
        sheet.confirm.name.as_ref(),
        &[],
        sheet.rows.checksum_template(s),
    ));
    body.push(if sheet.rows.alone() {
        lost(Text::of(s.wallet_confirm_compare))
    } else {
        Block::Heading(Shown::plain(s.wallet_confirm_compare))
    });
    body.push(Block::Hold(HoldModel {
        label: Shown::plain(s.wallet_confirm_hold),
        tone: if sheet.rows.alone() {
            HoldTone::Error
        } else {
            HoldTone::Primary
        },
        id: HOLD,
        offered: hold,
    }));
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(body),
            foot: ButtonsModel::row(vec![ButtonModel {
                label: Shown::plain(s.wallet_confirm_cancel),
                style: Style::Text,
                offered: Offered::Yes(cancel.clone()),
                chosen: false,
                icon: None,
            }]),
            beside: Some(cancel.clone()),
            close: faraday_organisms::Close::Press(cancel),
            scroll: Anchor {
                scope: "flow confirm",
                n: 0,
            },
        },
        want: 0.0,
    }
}

/// The register sheet's hold, in the motion store.
const REGISTER_HOLD: Anchor = Anchor {
    scope: "flow register",
    n: 0,
};

/// The register sheet as the step-flow fill hands it here, every press already the flow's
/// (`crate::flow::RegisterLine`, declared by Spend).
pub(crate) struct RegisterSheet<'s, A> {
    /// The wallet's shape.
    pub(crate) shape: Text,
    /// The reading chosen and the press of each, sorted first, where there are two.
    pub(crate) readings: Option<(usize, [Offered<A>; 2])>,
    /// The name field.
    pub(crate) name: faraday_organisms::FieldModel<'s, A>,
    /// Why the last hold registered nothing.
    pub(crate) refused: Option<Text>,
    /// The keys with their ticks, and the descriptor checksum.
    pub(crate) keys: Option<(Vec<crate::key_block::KeyEntry<A>>, Text)>,
    /// The hold that registers.
    pub(crate) hold: Offered<A>,
    /// Cancel and the sheet's close.
    pub(crate) cancel: A,
}

/// The register sheet (`main`'s `register::sheet`, `docs/SPEND-FROM-BACKUP.md` §8): the wallet
/// confirmation sheet of a wallet the spend's PSBT defines, before the session holds it. Its head,
/// the wallet's shape, the two readings where the spend cannot tell them apart, the name field
/// with the refusal of the last hold under it, each key with what vouches for it and its tick
/// (the key block's entries), the checksum, the line to compare them by and **Hold to register**,
/// which is the wallet's one confirmation; Cancel is the dialog's action and its close. A lookup.
pub(crate) fn register_dialog<'s, A: Clone>(
    sheet: RegisterSheet<'s, A>,
    s: &'static Strings,
) -> DialogModel<'s, A> {
    let mut body = vec![
        Block::Headline(Shown::plain(s.register_head)),
        Block::Heading(Shown::made(sheet.shape)),
    ];
    if let Some((chosen, [sorted, in_order])) = sheet.readings {
        body.push(Block::Heading(Shown::plain(s.register_reading_line)));
        let pick = |label: &'static str, offered: Offered<A>, k: usize| ButtonModel {
            label: Shown::plain(label),
            style: Style::Tonal,
            offered,
            chosen: chosen == k,
            icon: None,
        };
        body.push(Block::Buttons(vec![
            pick(s.register_reading_sorted, sorted, 0),
            pick(s.register_reading_in_order, in_order, 1),
        ]));
    }
    let mut name = sheet.name;
    name.error = sheet.refused.map(Shown::made);
    body.push(Block::Field(name));
    if let Some((keys, checksum)) = sheet.keys {
        body.extend(crate::key_block::entries(s, keys));
        body.push(Block::Fact {
            label: Shown::plain(s.mscheck_checksum),
            value: Shown::made(Text::fill(
                s.mscheck_checksum_worked_out,
                &[checksum.as_str()],
            )),
            mono: true,
        });
        body.push(Block::Heading(Shown::plain(s.wallet_confirm_compare)));
    }
    body.push(Block::Hold(HoldModel {
        label: Shown::plain(s.register_hold),
        tone: HoldTone::Primary,
        id: REGISTER_HOLD,
        offered: sheet.hold,
    }));
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(body),
            foot: ButtonsModel::row(vec![ButtonModel {
                label: Shown::plain(s.register_cancel),
                style: Style::Text,
                offered: Offered::Yes(sheet.cancel.clone()),
                chosen: false,
                icon: None,
            }]),
            beside: Some(sheet.cancel.clone()),
            close: faraday_organisms::Close::Press(sheet.cancel),
            scroll: REGISTER_HOLD,
        },
        want: 0.0,
    }
}
