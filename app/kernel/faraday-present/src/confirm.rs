//! The wallet confirmation sheet (DESIGN §4, "The wallet confirmation sheet"; F254, F132; 04
//! §12.6, K22): the wallet the session held back, its key rows worked out once when it arrives,
//! its descriptor checksum, the line to compare them by, **Hold to add this wallet** and Cancel.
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

    /// The descriptor checksum worked out.
    #[must_use]
    pub fn checksum(&self) -> &str {
        self.checksum.as_str()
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
        s.mscheck_checksum_worked_out,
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
