//! The wallet confirmation sheet (DESIGN §4, "The wallet confirmation sheet"; F254, F132; 04
//! §12.6, K22): the wallet the session held back, its key rows worked out once when it arrives,
//! its descriptor checksum, the line to compare them by, **Hold to add this wallet** and Cancel.
//! The checksum row is the one rule of every sheet (`docs/WALLETS.md` §3.5): the checksum the
//! setup gave, with "holds", where it gave one that held ([`given_checksum`],
//! [`WalletConfirm::with_given`]); else the wallet's own, labelled "worked out here, none given".
//! A flow declares the wallet it holds (`ShowFlow::confirm_line`); the step-flow fill places the sheet
//! as the flow's dialog, and a page that is no flow places [`dialog`] among its sheets, so no
//! screen builds one of its own.

use crate::key_block::{KeyEntry, KeyState};
use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::{KeyPath, WalletPolicy};
use faraday_kernel::session::{Confirm, WaitingItem, kind_line};
use faraday_kernel::{Ctx, Public, View};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, Head, HeadTone, SheetModel};
use faraday_organisms::{
    ButtonModel, ButtonsModel, CautionModel, CautionSize, HoldModel, HoldTone, Icon, Offered,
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
    /// Its path is a single-key account's (BIP 44, 49, 84, 86): "Yours" is then "· your
    /// single-key account".
    pub single: bool,
}

/// Who spends a `tr()` wallet with a script tree by its key path, where it is no danger
/// (`docs/WALLETS.md` §3.4).
#[derive(Public, PartialEq, Eq)]
enum KeyPathLine {
    /// Nobody: the tree is the only way to spend.
    Unspendable,
    /// This holder alone.
    Alone(Holder),
}

/// Who a key path is named by.
#[derive(Public, PartialEq, Eq)]
enum Holder {
    /// A key by its fingerprint, with the label of the key loaded here that has it.
    Key(Fingerprint, Option<Text>),
    /// The wallet's key at this place (from 0), whose origin names no fingerprint.
    Place(usize),
}

/// The rows of a wallet of several keys as the confirmation sheet lists them, worked out once:
/// each key with what a key loaded here says of it, the checksum, who spends it alone. Check a
/// multisig setup's Result draws the same rows ([`ConfirmRows::lead`], [`ConfirmRows::key_block`],
/// [`ConfirmRows::foot`]), so the two read alike.
#[derive(Public)]
pub struct ConfirmRows {
    keys: Vec<ConfirmKey>,
    checksum: Text,
    /// The checksum is the one the setup gave, and it held.
    given: bool,
    /// A key not of the wallet's own that spends it alone by its key path (F132): its x-only key.
    alone: Option<Text>,
    /// The keys the descriptor uses twice, as `(first, later)` places counted from 0.
    repeats: Vec<(usize, usize)>,
    /// The key path line of a `tr()` wallet with a script tree, where it is no danger.
    key_path: Option<KeyPathLine>,
}

/// Whether `path` is a single-key account's: three steps, the first hardened 44, 49, 84 or 86.
fn is_single_account(path: &faraday_bip::bitcoin::bip32::DerivationPath) -> bool {
    use faraday_bip::bitcoin::bip32::ChildNumber;
    let steps: Vec<&ChildNumber> = path.into_iter().collect();
    steps.len() == 3
        && matches!(
            steps[0],
            ChildNumber::Hardened {
                index: 44 | 49 | 84 | 86
            }
        )
}

/// The wallet the session held back for its sheet, with what the sheet shows worked out once.
#[derive(Public)]
pub struct WalletConfirm {
    confirm: Confirm,
    rows: ConfirmRows,
    /// The loaded keys whose backup was not done as the sheet's rows were worked out.
    waits: Vec<Fingerprint>,
}

/// A lookup. The fingerprints of the loaded keys held for their backup: the key block says of one
/// that it signs once its backup is done.
#[must_use]
pub fn held_keys(view: &View<'_>) -> Vec<Fingerprint> {
    view.session
        .waiting()
        .iter()
        .filter_map(|w| match w {
            WaitingItem::Held(id) => view.session.key(*id).filter(|k| k.held),
            WaitingItem::Psbt(_) => None,
        })
        .map(|k| k.fingerprint)
        .collect()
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
                    path: path.map(|p| Text::formatted(format_args!("{p}"))),
                    xpub: Text::formatted(format_args!("{}", k.xpub())),
                    mark,
                    single: mark == KeyMark::Yours && path.is_some_and(is_single_account),
                }
            })
            .collect();
        let alone = match policy.key_path() {
            Some(KeyPath::Other(key)) => Some(key.clone()),
            _ => None,
        };
        let key_path = match policy.key_path() {
            Some(KeyPath::Unspendable) => Some(KeyPathLine::Unspendable),
            Some(KeyPath::WalletKey(i)) => Some(KeyPathLine::Alone(
                match policy.keys().get(*i).and_then(|k| k.fingerprint()) {
                    Some(fp) => Holder::Key(fp, held.key_label(fp).map(|l| Text::of(l.trim()))),
                    None => Holder::Place(*i),
                },
            )),
            _ => None,
        };
        let repeats = faraday_bip::policy::repeated_keys_in(cx.compute, &policy.to_descriptor());
        ConfirmRows {
            checksum: Text::of(policy.checksum()),
            given: false,
            keys,
            alone,
            repeats,
            key_path,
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

    /// A lookup. What stands above the keys: the wallet's `name` where it has one, the line of a
    /// key that spends it alone (F132) and a line for each key the descriptor uses twice.
    #[must_use]
    pub fn lead<'s, A>(&self, s: &'static Strings, name: Option<&Text>) -> Vec<Block<'s, A>> {
        let lost = |text: Text| {
            Block::Lost(CautionModel {
                text: Shown::made(text),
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
        for &(first, later) in &self.repeats {
            let twice = first == later;
            let (first, later) = (Text::num(first as u64 + 1), Text::num(later as u64 + 1));
            body.push(lost(if twice {
                Text::fill(s.tools_key_used_twice, &[later.as_str()])
            } else {
                Text::fill(s.tools_key_same_as, &[later.as_str(), first.as_str()])
            }));
        }
        body
    }

    /// A lookup. What stands under the keys: the checksum, a typing check in the quieter tone,
    /// its value `checksum` (the template it is filled in), then who spends a `tr()` wallet by
    /// its key path where that is no danger (the danger line stands above the keys).
    #[must_use]
    pub fn foot<'s, A>(&self, s: &'static Strings, checksum: &'static str) -> Vec<Block<'s, A>> {
        let mut body = vec![Block::Fact {
            label: Shown::plain(s.mscheck_checksum),
            value: Shown::made(Text::fill(checksum, &[self.checksum.as_str()])),
            mono: true,
        }];
        let line = match self.key_path.as_ref() {
            None => None,
            Some(KeyPathLine::Unspendable) => Some(Text::of(s.wallet_key_path_none)),
            Some(KeyPathLine::Alone(holder)) => {
                let who = match holder {
                    Holder::Key(fp, label) => {
                        let fp = faraday_organisms::fp_text(fp.0);
                        match label.as_ref().filter(|l| {
                            !l.as_str().is_empty() && !l.as_str().eq_ignore_ascii_case(fp.as_str())
                        }) {
                            Some(label) => Text::formatted(format_args!(
                                "{} · {}",
                                fp.as_str(),
                                label.as_str()
                            )),
                            None => fp,
                        }
                    }
                    Holder::Place(i) => {
                        Text::fill(s.wallet_key_n, &[Text::num(*i as u64 + 1).as_str()])
                    }
                };
                Some(Text::fill(s.wallet_key_path_alone, &[who.as_str()]))
            }
        };
        if let Some(line) = line {
            body.push(Block::Heading(Shown::made(line)));
        }
        body
    }

    /// A lookup. The keys as the key block draws them (`key_block`, F286): each key's entry with
    /// its state, a key loaded here "Yours" (it signs after its backup where `waits`, as
    /// [`held_keys`] gives them, has it), a key under a loaded fingerprint that is not that
    /// key's "Wrong", any other "Checked by you" where `ticks` has it ticked and else "Not
    /// checked", the press `tick` gives for a key's place ticking it; "This seed" under the keys
    /// at the places of `this_seed`.
    #[must_use]
    pub fn key_block<'s, A: Clone>(
        &self,
        s: &'static Strings,
        this_seed: &[usize],
        waits: &[Fingerprint],
        ticks: &[bool],
        tick: impl Fn(usize) -> Offered<A>,
    ) -> Vec<Block<'s, A>> {
        let entries = self
            .keys
            .iter()
            .enumerate()
            .map(|(i, k)| KeyEntry {
                number: i + 1,
                fingerprint: k.fingerprint,
                path: k.path.clone(),
                xpub: k.xpub.clone(),
                state: match k.mark {
                    KeyMark::Yours => {
                        let waits = k.fingerprint.is_some_and(|f| waits.contains(&f));
                        match (waits, k.single) {
                            (false, false) => KeyState::Yours,
                            (false, true) => KeyState::YoursSingle,
                            (true, false) => KeyState::YoursWaiting,
                            (true, true) => KeyState::YoursSingleWaiting,
                        }
                    }
                    KeyMark::Wrong => KeyState::Wrong,
                    KeyMark::Other if ticks.get(i).copied().unwrap_or(false) => KeyState::Checked,
                    KeyMark::Other => KeyState::Unchecked,
                },
                tick: tick(i),
            })
            .collect();
        crate::key_block::entries_marked(s, entries, this_seed)
    }

    /// The places of the keys nothing vouches for, as the keys are before any tick: a key
    /// neither loaded here nor under a loaded fingerprint.
    #[must_use]
    pub fn unchecked(&self) -> Vec<usize> {
        self.keys
            .iter()
            .enumerate()
            .filter(|(_, k)| k.mark == KeyMark::Other)
            .map(|(i, _)| i)
            .collect()
    }
}

impl WalletConfirm {
    /// Costs what [`ConfirmRows::of`] costs. The sheet's rows of the wallet `confirm` holds.
    #[must_use]
    pub fn of(cx: &Ctx<'_>, confirm: Confirm) -> WalletConfirm {
        WalletConfirm {
            rows: ConfirmRows::of(cx, &confirm.policy),
            waits: held_keys(&cx.view),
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
            ..self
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

    /// A lookup. How many keys of the wallet nothing vouches for once the person has ticked the
    /// ones in `ticks`: the count its "added" line says.
    #[must_use]
    pub fn unchecked(&self, ticks: &[bool]) -> usize {
        self.keys()
            .iter()
            .enumerate()
            .filter(|(i, k)| k.mark == KeyMark::Other && !ticks.get(*i).copied().unwrap_or(false))
            .count()
    }

    /// A lookup. Ticks or unticks the key at place `i` in `ticks`, one flag per key, where the key
    /// is the person's to tick: one nothing else vouches for (F286).
    pub fn tick(&self, ticks: &mut [bool], i: usize) {
        if self.keys().get(i).is_some_and(|k| k.mark == KeyMark::Other)
            && let Some(t) = ticks.get_mut(i)
        {
            *t = !*t;
        }
    }
}

/// The sheet as the flow that declares it keeps it while it stands: the wallet held back and the
/// keys the person ticked on it (F286). Make a new wallet's and Restore's.
pub struct Standing {
    sheet: WalletConfirm,
    ticks: Vec<bool>,
}

/// What a hold on the sheet vouched for, kept until the session answers it.
#[derive(Default)]
pub struct Vouched {
    /// How many keys of the wallet nothing vouches for: the count its "added" line says.
    pub unchecked: usize,
    /// The wallet the sheet listed and one flag per key of it, where the person ticked one.
    pub ticked: Option<(Box<WalletPolicy>, Vec<bool>)>,
}

impl Standing {
    /// The sheet as it comes up: nothing ticked.
    #[must_use]
    pub fn of(sheet: WalletConfirm) -> Standing {
        Standing {
            ticks: vec![false; sheet.keys().len()],
            sheet,
        }
    }

    /// A lookup. A press on the key at place `i`, as [`WalletConfirm::tick`] takes it.
    pub fn tick(&mut self, i: usize) {
        self.sheet.tick(&mut self.ticks, i);
    }

    /// A lookup. The sheet as the flow declares it, with the flow's own presses.
    pub fn line<P>(&self, hold: P, cancel: P, press: fn(usize) -> P) -> crate::ConfirmLine<'_, P> {
        crate::ConfirmLine {
            sheet: &self.sheet,
            hold,
            cancel,
            ticks: Some(crate::ConfirmTicks {
                ticked: &self.ticks,
                press,
            }),
        }
    }

    /// The hold: the wallet the sheet listed, for the session to check again, and what vouches
    /// for its keys.
    #[must_use]
    pub fn held(self) -> (Confirm, Vouched) {
        let unchecked = self.sheet.unchecked(&self.ticks);
        let confirm = self.sheet.into_confirm();
        let ticked = self
            .ticks
            .contains(&true)
            .then(|| (Box::new(confirm.policy.clone()), self.ticks));
        (confirm, Vouched { unchecked, ticked })
    }
}

/// What a wallet added through its confirmation sheet's hold is told as: "{name} added", and where
/// keys of it nothing vouches for, how many (`main`'s `toast_added`); a wallet with no name is told
/// under the default one, as the pane shows it. A lookup.
#[must_use]
pub fn added_words(s: &'static Strings, name: &str, unchecked: usize) -> Text {
    let name = crate::pick::name_or_default(name, s);
    match unchecked {
        0 => Text::fill(s.wallet_confirm_added, &[name]),
        1 => Text::fill(s.keycheck_added_one, &[name]),
        n => Text::fill(s.keycheck_added_many, &[name, Text::num(n as u64).as_str()]),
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
    dialog_ticked(
        (sheet, (1, 1)),
        s,
        hold,
        cancel,
        None::<(&[bool], fn(usize) -> Offered<A>)>,
    )
}

/// [`dialog`] where several wallets wait for their sheets, this one's `place` among them ("{i} of
/// {n}", from 1), and where the person ticks the keys on the sheet (F286): each key they have not
/// otherwise vouched for "Not checked" or "Checked by you" by `ticks.0`, a press on it `ticks.1`'s
/// for its place. With no `ticks` such a key reads "Not checked" and takes no press. Where a key
/// not of the wallet spends it alone (F132) the head is in the error tone, as the hold is.
#[must_use]
pub fn dialog_ticked<'s, A: Clone, T: Fn(usize) -> Offered<A>>(
    (sheet, place): (&WalletConfirm, (usize, usize)),
    s: &'static Strings,
    hold: Offered<A>,
    cancel: A,
    ticks: Option<(&[bool], T)>,
) -> DialogModel<'s, A> {
    let lost = |text: Text| {
        Block::Lost(CautionModel {
            text: Shown::made(text),
            size: CautionSize::Body,
        })
    };
    let (icon, tone) = if sheet.rows.alone() {
        (Icon::Error, HeadTone::Error)
    } else {
        (Icon::Keys, HeadTone::Primary)
    };
    let title = match place {
        (at, of) if of > 1 => Shown::made(Text::fill(
            s.wallet_confirm_head_of,
            &[&Text::num(at as u64), &Text::num(of as u64)],
        )),
        _ => Shown::plain(s.wallet_confirm_head),
    };
    let mut body = sheet.rows.lead(s, sheet.confirm.name.as_ref());
    // The wallet's shape, under its name (`main`'s `draw_rows`).
    let shape = Block::Heading(Shown::made(kind_line(&sheet.confirm.policy, s)));
    body.insert(usize::from(sheet.confirm.name.is_some()), shape);
    body.extend(match ticks {
        None => sheet
            .rows
            .key_block(s, &[], &sheet.waits, &[], |_| Offered::No),
        Some((ticked, press)) => sheet.rows.key_block(s, &[], &sheet.waits, ticked, press),
    });
    body.extend(sheet.rows.foot(s, sheet.rows.checksum_template(s)));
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
            head: Some(Head {
                icon: icon.into(),
                tone: tone.paint(),
                title,
            }),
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
    /// The wallet's shape; none while the name is typed over the small panel's keyboard, where
    /// the field comes first (`main`'s `register::sheet`).
    pub(crate) shape: Option<Text>,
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
    let mut body = vec![Block::Headline(Shown::plain(s.register_head))];
    body.extend(sheet.shape.map(|shape| Block::Heading(Shown::made(shape))));
    if let Some((chosen, [sorted, in_order])) = sheet.readings {
        body.push(Block::Heading(Shown::plain(s.register_reading_line)));
        let pick = |label: &'static str, offered: Offered<A>, k: usize| {
            ButtonModel::new(Shown::plain(label), Style::Tonal, offered).chosen(chosen == k)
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
            foot: ButtonsModel::row(vec![ButtonModel::new(
                Shown::plain(s.register_cancel),
                Style::Text,
                Offered::Yes(sheet.cancel.clone()),
            )]),
            beside: Some(sheet.cancel.clone()),
            close: faraday_organisms::Close::Press(sheet.cancel),
            scroll: REGISTER_HOLD,
        },
        want: 0.0,
    }
}
