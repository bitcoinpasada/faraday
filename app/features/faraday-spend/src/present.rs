use faraday_bip::keys::Fingerprint;
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::signatures::SignaturesModel;
use faraday_organisms::{
    AddressModel, ButtonModel, CautionModel, CautionSize, HoldModel, HoldTone, Look, Offered, Role,
    RowModel, Shown, Style, TableColumn, TableModel, TableRow,
};
use faraday_organisms::{fp_text, thousands};
use faraday_port::Text;
use faraday_port::values::Anchor;
use faraday_present::fee_bump;
use faraday_present::key_block::{KeyEntry, KeyState, over_addresses};
use faraday_present::{
    AddressLine, ChoiceLine, FlowPress, KeyLine, PickDecl, PickTake, ShowFlow, Take,
};
use faraday_strings::Strings;
use faraday_ways_in::Opening;

use faraday_present::vault_keys::{locked, passphrase_seeds};

use crate::problem::Cause;
use crate::register::{KeyRow, Mark};
use crate::review::{Stop, review_stop};
use crate::vault_keys::NoVaultKey;
use crate::work::Work;
use crate::{Answer, NonceIs, NotAged, Own, Press, Refusal, Said, Spend, Step, TxidSays};

type P = FlowPress<Step, Press>;

/// The hold on Review that holds the holdable dangers.
pub(crate) const HOLD: Anchor = Anchor {
    scope: "spend hold",
    n: 0,
};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            // A press with no spend open: no PSBT is there to act on.
            Refusal::NoSpend => Line::Fixed(show.strings().spend_no_transaction),
            Refusal::Stopped(stop) => Line::Fixed(stop.words(show.strings())),
            // The one wording of the check (`nonce_card`): a nonce used before reads so.
            Refusal::NonceHeld(why) => {
                Line::Filled(faraday_present::nonce_card::not_finished_words(show.strings(), why).0)
            }
            Refusal::ReviewFirst(place) => Line::Filled(Text::fill(
                show.strings().primary_finish_step,
                &[Text::num(*place as u64).as_str()],
            )),
            Refusal::NotAged(why) => Line::Fixed(not_aged_words(show.strings(), *why)),
            Refusal::NoWay => Line::Fixed(show.strings().step_path_choose),
            Refusal::NoKeyOfWay(n) => Line::Filled(Text::fill(
                show.strings().step_path_no_key_here,
                &[Text::num(*n as u64).as_str()],
            )),
            Refusal::SelfTest => Line::Fixed(show.strings().vault_load_after_selftest),
            Refusal::StickIn { medium, sign } => Line::Filled(stick_in(show, *medium, *sign)),
        }
    }
}

/// No key loads while this medium is in, as `main` said it on Sign and on Signers.
fn stick_in(show: &Show<'_>, medium: faraday_port::values::Medium, sign: bool) -> Text {
    let s = show.strings();
    let line = if sign {
        s.inbox_panel_keys_load
    } else {
        s.step_remove_the_first
    };
    Text::fill(line, &[show.medium(medium).noun()])
}

impl Refused for Refusal {}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            // As `main` said it: a wallet whose keys all vouch is "registered", one with keys not
            // checked says how many.
            Said::Registered { name, unchecked } => {
                let s = show.strings();
                Line::Filled(match unchecked {
                    0 => Text::fill(s.register_added, &[name.as_str()]),
                    1 => Text::fill(s.keycheck_registered_one, &[name.as_str()]),
                    n => Text::fill(
                        s.keycheck_registered_many,
                        &[name.as_str(), Text::num(*n as u64).as_str()],
                    ),
                })
            }
            Said::NotOpened(why) => Line::Fixed(why.words(show.strings())),
            Said::NoSuchFile => Line::Fixed(show.strings().decode_file_gone),
            Said::AnotherUnderWay(name) => Line::Filled(Text::fill(
                show.strings().spend_backup_psbt_not_this_spend,
                &[name.as_str()],
            )),
            Said::LoadedFrom(fp, vault) => Line::Filled(Text::fill(
                show.strings().vaults_loaded_note,
                &[fp_text(fp.0).as_str(), vault.as_str()],
            )),
            Said::NoVaultKey(why) => {
                let s = show.strings();
                match why {
                    NoVaultKey::SelfTest => Line::Fixed(s.vault_load_after_selftest),
                    NoVaultKey::Gone => Line::Fixed(s.convert_vault_key_gone),
                    NoVaultKey::Keys(why) => {
                        Line::Filled(faraday_present::refused::refusal_words(s, why))
                    }
                }
            }
        }
    }
}

/// Why a way is refused, as the Path step says it.
fn not_aged_words(s: &'static Strings, why: NotAged) -> &'static str {
    match why {
        NotAged::Sequence => s.step_this_transaction,
        NotAged::Locktime => s.step_this_transaction_locktime,
    }
}

/// A step's title; a MuSig2 spend's rounds by their own names (WALLETS §4: Round 1: nonces,
/// Round 2: sign, Collect partial signatures).
fn title_of(s: &'static Strings, step: Step, musig: bool) -> &'static str {
    match step {
        Step::Nonces if musig => s.app_round_nonces,
        Step::Sign if musig => s.app_round_sign,
        Step::Collect if musig => s.app_collect_partials,
        _ => name(s, step),
    }
}

/// A step's title.
fn name(s: &'static Strings, step: Step) -> &'static str {
    match step {
        Step::Wallet => s.app_wallet,
        Step::Check => s.app_check,
        Step::Transaction => s.app_transaction,
        Step::Txid => s.app_transaction_id,
        Step::Signers => s.app_signers,
        Step::Sign => s.app_sign,
        Step::Collect => s.app_step_signatures,
        Step::Finish => s.app_finish,
        Step::Path => s.app_path,
        Step::Nonces => s.app_nonces,
    }
}

/// The summary of a step in Your choices, as `main`'s `step_summary` says it.
fn summary(s: &'static Strings, w: &Work, step: Step) -> Text {
    let i = &w.inspection;
    match step {
        Step::Wallet => match &w.wallet_name {
            Some(name) => Text::of(name.as_str()),
            None => Text::of(s.step_summary_no_loaded),
        },
        Step::Check => Text::of(s.step_summary_addresses),
        Step::Transaction => {
            let sends = faraday_organisms::btc(i.amount_to_others.to_sat());
            match i.fee_rate_sat_vb {
                Some(rate) => Text::fill(
                    s.step_summary_sends,
                    &[sends.as_str(), &format!("{rate:.1}")],
                ),
                None => Text::fill(s.step_summary_sends_fee_not_known, &[sends.as_str()]),
            }
        }
        Step::Txid => txid_value(s, w.txid),
        Step::Signers => Text::fill(
            s.step_summary_here_needed,
            &[
                Text::num(w.held_here as u64).as_str(),
                Text::num(w.needed as u64).as_str(),
            ],
        ),
        Step::Sign => {
            let signed = w.signed_keys();
            if signed.is_empty() {
                Text::of(s.step_summary_not_signed)
            } else {
                let fps: Vec<String> = signed.iter().map(|f| f.to_string()).collect();
                Text::fill(s.step_summary_signed_keys, &[&fps.join(", ")])
            }
        }
        Step::Collect => Text::fill(
            s.step_summary_count,
            &[
                Text::num(w.signers.len() as u64).as_str(),
                Text::num(w.needed as u64).as_str(),
            ],
        ),
        Step::Path => match w.way {
            Some(k) => Text::fill(s.step_path, &[Text::num(k as u64 + 1).as_str()]),
            None => Text::of(s.step_summary_not_reached),
        },
        Step::Nonces => Text::fill(
            s.step_summary_of_nonces,
            &[
                Text::num(w.nonce_rows.iter().filter(|r| r.is == NonceIs::In).count() as u64)
                    .as_str(),
                Text::num(w.nonce_rows.len() as u64).as_str(),
            ],
        ),
        Step::Finish => Text::of(if w.spend.finished.is_some() {
            s.step_summary_signed
        } else {
            s.step_summary_not_finished
        }),
    }
}

impl Spend {
    /// Whether the flow has reached `step`: it stands at or before the open step, or it or a step
    /// after it is done (a row pressed to go back leaves what was reached reached).
    fn reached(&self, step: Step) -> bool {
        let Some(o) = self.open.as_ref() else {
            return false;
        };
        let w = &o.work;
        let Some(from) = w.steps.iter().position(|&k| k == step) else {
            return false;
        };
        let open = w.steps.iter().position(|&k| k == self.at());
        open.is_some_and(|at| from <= at) || w.steps.iter().skip(from).any(|k| w.done[k.index()])
    }

    /// A press as the card offers it: refused where the one gate refuses it.
    fn offered(&self, view: &View<'_>, press: Press) -> Offered<P> {
        match StepFlow::refuses(self, &Own::from(press.clone()), view) {
            None => Offered::Yes(FlowPress::Own(press)),
            Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
        }
    }

    /// The Sign card, as `main`'s `step_sign`: the keys that signed here and are no longer to
    /// sign, or the keys of this session still to sign on its button, or why none signs here.
    fn sign_blocks<'s>(&self, show: &Show<'_>, view: &View<'_>, w: &Work) -> Vec<Block<'s, P>> {
        let s = show.strings();
        let names = |fps: &[Fingerprint]| {
            let fps: Vec<Text> = fps.iter().map(|f| fp_text(f.0)).collect();
            Text::joined(&fps, ", ")
        };
        let signed = w.signed_keys();
        if !signed.is_empty() {
            return vec![Block::Good(CautionModel {
                text: Shown::made(Text::fill(s.step_signed_keys, &[&names(&signed)])),
                size: CautionSize::Body,
            })];
        }
        let mine: Vec<Fingerprint> = w
            .held_keys
            .iter()
            .copied()
            .filter(|fp| w.to_sign.contains(fp))
            .collect();
        if mine.is_empty() {
            // A key of this session whose partial signature is in the file is not "no key": it
            // signed, and is not signed again.
            let line = if w.held_keys.iter().any(|fp| w.in_file.contains(fp)) {
                s.step_in_file_unconfirmed
            } else {
                s.step_no_signing_key
            };
            let mut blocks = vec![Block::Heading(Shown::plain(line))];
            // A spend of one key has no Signers step: the ways to bring the wallet's key are here.
            if Self::single_key_unloaded(view, w) {
                blocks.extend(self.key_ways(show, view, w, Opening::SpendSign));
            }
            return blocks;
        }
        vec![Block::Buttons(vec![self.button(
            view,
            Shown::made(Text::fill(s.step_sign_with_keys, &[&names(&mine)])),
            Style::Filled,
            Press::SignHere,
        )])]
    }

    fn button<'s>(
        &self,
        view: &View<'_>,
        label: Shown<'s>,
        style: Style,
        press: Press,
    ) -> ButtonModel<'s, P> {
        ButtonModel {
            label,
            style,
            offered: self.offered(view, press),
            chosen: false,
            icon: None,
        }
    }

    /// A row for each key taking part: its fingerprint, its name here or where its signature came
    /// from, and where it stands. On Signers whether it signs here or is not here; on Collect
    /// whether its signature is in (`main`'s `step_keys` and `step_collect`).
    fn key_list<'s>(
        &self,
        s: &'static Strings,
        view: &View<'_>,
        w: &Work,
        at: Step,
    ) -> Block<'s, P> {
        let bare = w.spend.wallet_id.is_some() && !passphrase_seeds(view).is_empty();
        let rows = w
            .listed_keys
            .iter()
            .map(|fp| {
                let held = w.held_keys.contains(fp);
                let name = w
                    .key_names
                    .iter()
                    .find(|(f, _)| f == fp)
                    .map(|(_, n)| n.clone())
                    .filter(|n| !n.as_str().trim().is_empty())
                    .or_else(|| {
                        w.spend
                            .collected
                            .iter()
                            .find(|(f, _)| f == fp)
                            .map(|(_, from)| Text::fill(s.step_from_inline, &[from.as_str()]))
                    })
                    .unwrap_or_default();
                let here = w.spend.signed_here.contains(fp);
                let verified = w.signers.contains(fp);
                let (tag, role) = if at == Step::Collect {
                    if verified && here {
                        (s.step_signed_here, Role::Ok)
                    } else if verified {
                        (s.step_verified, Role::Ok)
                    } else if w.complete {
                        (s.step_not_needed, Role::OnSurfaceVariant)
                    } else if w.failed.contains(fp) {
                        (s.step_does_not_verify, Role::Warning)
                    } else if w.in_file.contains(fp) {
                        (s.step_in_file_unconfirmed, Role::OnSurfaceVariant)
                    } else {
                        (s.step_waiting, Role::OnSurfaceVariant)
                    }
                } else if here && !w.to_sign.contains(fp) {
                    (s.step_signed_here, Role::Ok)
                } else if held && w.to_sign.contains(fp) {
                    (s.step_signs_here, Role::Ok)
                } else if held && w.in_file.contains(fp) {
                    (s.step_in_file_unconfirmed, Role::OnSurfaceVariant)
                } else if held {
                    ("", Role::OnSurfaceVariant)
                } else {
                    (s.step_not_here, Role::OnSurfaceVariant)
                };
                // A key an open vault keeps loads from it; any other not here says so.
                let from_vault =
                    at == Step::Signers && !held && Self::in_vault(w, view, *fp).is_some();
                // Else a seed an open vault keeps with no passphrase may be it with one (F62).
                let with_pass = at == Step::Signers && !held && !from_vault && bare;
                // A key made here signs nothing until its backup is done: its row leads there.
                let owed = at == Step::Signers
                    && held
                    && w.backup_owed.contains(fp)
                    && w.spend.wallet_id.is_some();
                let name = match (owed, name.is_empty()) {
                    (false, _) => name,
                    (true, true) => Text::of(s.glance_waiting_backup),
                    (true, false) => {
                        Text::joined(&[name, Text::of(s.glance_waiting_backup)], " · ")
                    }
                };
                let (tag, role) = if owed {
                    (s.spend_backup_finish_backup_button, Role::OnSurface)
                } else if from_vault {
                    (s.step_load_from_vault, Role::OnSurface)
                } else if with_pass {
                    (s.vault_load_with_a_passphrase, Role::OnSurface)
                } else {
                    (tag, role)
                };
                RowModel {
                    headline: Shown::made(fp_text(fp.0)),
                    supporting: Shown::made(name),
                    trailing: (!tag.is_empty()).then(|| (Shown::plain(tag), role.paint())),
                    offered: if from_vault {
                        self.offered(view, Press::LoadFromVault(*fp))
                    } else if with_pass {
                        self.offered(view, Press::LoadWithPassphrase)
                    } else if owed {
                        self.offered(view, Press::FinishBackup)
                    } else {
                        Offered::No
                    },
                    chosen: false,
                    whole: false,
                    chevron: false,
                }
            })
            .collect();
        Block::Rows(rows)
    }

    /// The count of signatures under Signers' keys, as `main`'s `signers_count`: in the warning
    /// tone while short, with what the file holds where this device cannot confirm it; once
    /// enough sign here, the count and Can spend.
    fn signers_count<'s>(s: &'static Strings, w: &Work) -> Vec<Block<'s, P>> {
        let (here, needed) = (w.held_here, w.needed);
        let n = |k: usize| Text::num(k as u64);
        if here >= needed {
            return vec![
                Block::Heading(Shown::made(Text::fill(
                    s.signers_count_of_signatures_here,
                    &[n(here).as_str(), n(needed).as_str()],
                ))),
                Block::Good(CautionModel {
                    text: Shown::plain(s.signers_count_can_spend),
                    size: CautionSize::Body,
                }),
            ];
        }
        let in_file = if w.in_file.is_empty() {
            0
        } else {
            w.signers.len() + w.in_file.len()
        };
        let line = if in_file > 0 {
            Text::fill(
                s.signers_count_in_the_file,
                &[
                    n(in_file).as_str(),
                    n(needed).as_str(),
                    n(needed.saturating_sub(in_file)).as_str(),
                ],
            )
        } else {
            Text::fill(
                s.signers_count_of_signatures,
                &[
                    n(here).as_str(),
                    n(needed).as_str(),
                    n(needed - here).as_str(),
                ],
            )
        };
        vec![Block::Caution(CautionModel {
            text: Shown::made(line),
            size: CautionSize::Body,
        })]
    }

    /// Whether this is a spend of one key of a loaded wallet, and that key is not here (`main`'s
    /// `single_key_unloaded`).
    fn single_key_unloaded(view: &View<'_>, w: &Work) -> bool {
        let keys = view.session.keys();
        !w.steps.contains(&Step::Collect)
            && !w.steps.contains(&Step::Signers)
            && w.spend
                .wallet_id
                .and_then(|id| view.session.wallet(id))
                .is_some_and(|wallet| {
                    !Self::only_key(&wallet.policy).is_some_and(|fp| keys.find(fp).is_some())
                })
    }

    /// The one key of a wallet of one: a silent payments wallet's is the seed of its two halves.
    fn only_key(policy: &faraday_bip::policy::WalletPolicy) -> Option<Fingerprint> {
        match policy.silent() {
            Some(silent) => Some(silent.fingerprint),
            None => policy.keys().first().and_then(|k| k.fingerprint()),
        }
    }

    /// The ways to bring a key of the spend's wallet, drawn by the ways-in component: the first
    /// leads, and while a stick is in they are drawn refused over the line that says so.
    fn key_ways<'s>(
        &self,
        show: &Show<'_>,
        view: &View<'_>,
        w: &Work,
        opening: Opening,
    ) -> Vec<Block<'s, P>> {
        let s = show.strings();
        let ways = faraday_present::ways_model(&faraday_present::Ways {
            opening,
            to: |p| FlowPress::Own(Press::Ways(p)),
            drawn: |_| true,
            chosen: None,
            open: w.forms_open,
            look: Look::Tonal,
        })
        .led();
        let sign = opening == Opening::SpendSign;
        let vaults = self.vault_ways(s, view, w, sign);
        let vaults = (!vaults.is_empty()).then_some(Block::Buttons(vaults));
        let Some(why) = self.keys_wait(view) else {
            let mut blocks = vec![Block::Part(Organism::WaysIn(ways))];
            blocks.extend(vaults);
            return blocks;
        };
        let ways = ways.refused(faraday_present::refused(&why));
        let mut blocks = vec![Block::Part(Organism::WaysIn(ways))];
        blocks.extend(vaults);
        blocks.push(Block::Caution(CautionModel {
            text: match why.words(show) {
                Line::Fixed(line) => Shown::plain(line),
                Line::Filled(line) => Shown::made(line),
            },
            size: CautionSize::Body,
        }));
        blocks
    }

    /// The vaults' ways to a key not here: each locked vault's Unlock, and on a single key's Sign
    /// the key an open vault keeps, then Open by the vault's name, or Open a vault with none held.
    fn vault_ways<'s>(
        &self,
        s: &'static Strings,
        view: &View<'_>,
        w: &Work,
        sign: bool,
    ) -> Vec<ButtonModel<'s, P>> {
        let button = |label, press| self.button(view, label, Style::Tonal, press);
        let (any, locked) = locked(view);
        let mut buttons = Vec::new();
        if sign {
            let wallet = w.spend.wallet_id.and_then(|id| view.session.wallet(id));
            let of = wallet.and_then(|wallet| Self::only_key(&wallet.policy));
            if let Some(fp) = of.filter(|fp| Self::in_vault(w, view, *fp).is_some()) {
                buttons.push(button(
                    Shown::plain(s.step_load_from_vault),
                    Press::LoadFromVault(fp),
                ));
            }
        }
        let by_name = if sign {
            s.step_open_vault
        } else {
            s.step_unlock
        };
        buttons.extend(locked.into_iter().map(|v| {
            button(
                Shown::made(Text::fill(by_name, &[v.name.as_str()])),
                Press::Unlock(v.file),
            )
        }));
        if sign && !any {
            buttons.push(button(Shown::plain(s.step_open_a_vault), Press::OpenVaults));
        }
        buttons
    }

    /// The Signers card: a row per key, and while short of signers the ways to bring a missing
    /// key and the way to the other signatures (Collect a signature, which opens Collect), then
    /// the count. A wallet whose ways differ keeps them until the spend is signed (`main`'s
    /// `step_keys`).
    fn signers_blocks<'s>(&self, show: &Show<'_>, view: &View<'_>, w: &Work) -> Vec<Block<'s, P>> {
        let s = show.strings();
        let mut blocks = vec![self.key_list(s, view, w, Step::Signers)];
        let short = w.held_here < w.needed || (w.steps.contains(&Step::Path) && !w.complete);
        if short && w.spend.wallet_id.is_some() {
            blocks.extend(self.key_ways(show, view, w, Opening::SpendSigners));
        }
        if short && w.steps.contains(&Step::Collect) {
            blocks.push(Block::Buttons(vec![ButtonModel {
                label: Shown::plain(s.step_collect_a_signature),
                style: Style::Tonal,
                offered: Offered::Yes(FlowPress::Open(Step::Collect)),
                chosen: false,
                icon: None,
            }]));
        }
        blocks.extend(Self::signers_count(s, w));
        blocks
    }

    /// The Collect card: a row per key with whether its signature is in, the count, and while
    /// more are needed the copies' ways in: the held files are the step's pick, a copy by camera
    /// is Scan a copy.
    fn collect_blocks<'s>(
        &self,
        s: &'static Strings,
        view: &View<'_>,
        w: &Work,
    ) -> Vec<Block<'s, P>> {
        let mut blocks = vec![
            self.key_list(s, view, w, Step::Collect),
            Self::fact(
                s.spend_panel_signatures,
                Text::fill(
                    s.spend_panel_count,
                    &[
                        Text::num(w.signers.len() as u64).as_str(),
                        Text::num(w.needed as u64).as_str(),
                    ],
                ),
            ),
        ];
        if !w.complete {
            let scan = Shown::plain(s.step_scan_a_copy);
            let mut buttons = self.part_code(s, view, w);
            buttons.push(self.button(view, scan, Style::Tonal, Press::ScanCopy));
            blocks.push(Block::Buttons(buttons));
        }
        blocks
    }

    /// Show as QR of the PSBT the next signer takes: none while it is held back (F227).
    fn part_code<'s>(
        &self,
        s: &'static Strings,
        view: &View<'_>,
        w: &Work,
    ) -> Vec<ButtonModel<'s, P>> {
        if w.spend.nonce_hold {
            return Vec::new();
        }
        let label = Shown::plain(s.show_as_qr);
        vec![self.button(view, label, Style::Tonal, Press::QrPart)]
    }

    /// The Path card (WALLETS §4): a row per way of the wallet, with its keys, its waits and
    /// whether the transaction's inputs have aged enough for it, pressed to choose it; a way not
    /// aged enough is drawn refused, and its press says why.
    fn path_blocks<'s>(&self, s: &'static Strings, view: &View<'_>, w: &Work) -> Vec<Block<'s, P>> {
        let rows = w
            .ways
            .iter()
            .enumerate()
            .map(|(k, way)| {
                let keys: Vec<Text> = way
                    .keys
                    .iter()
                    .map(|key| {
                        let fp = key.fingerprint.map(|f| fp_text(f.0)).unwrap_or_default();
                        Text::fill(
                            s.step_key,
                            &[Text::num(key.slot as u64).as_str(), fp.as_str()],
                        )
                    })
                    .collect();
                let waits: Vec<Text> = if way.locks.is_empty() {
                    vec![Text::of(s.step_no_wait)]
                } else {
                    way.locks
                        .iter()
                        .map(|l| {
                            Text::fill(s.step_waits, &[crate::warnings::wait_text(*l, s).as_str()])
                        })
                        .collect()
                };
                let supporting = Text::joined(
                    &[Text::joined(&keys, ", "), Text::joined(&waits, ", ")],
                    " · ",
                );
                let trailing = match (way.aged(), way.locks.is_empty()) {
                    (false, _) => Some((Shown::plain(s.step_path_not_aged), Role::Warning.paint())),
                    (true, false) => Some((Shown::plain(s.step_path_aged), Role::Ok.paint())),
                    (true, true) => None,
                };
                RowModel {
                    headline: Shown::made(Text::fill(
                        s.step_path,
                        &[Text::num(k as u64 + 1).as_str()],
                    )),
                    supporting: Shown::made(supporting),
                    trailing,
                    offered: self.offered(view, Press::Way(u8::try_from(k).unwrap_or(u8::MAX))),
                    chosen: w.way == Some(k),
                    whole: false,
                    chevron: false,
                }
            })
            .collect();
        vec![Block::Rows(rows)]
    }

    /// The Nonces card, MuSig2's first round (WALLETS §4.2): a row per participant with whether
    /// its nonce is in, this device's marked; where this device's nonce was made before a lock,
    /// that the round starts again; the press that shares this device's nonce while it is
    /// wanted; the file the cosigners take it from; and while others' nonces are missing the
    /// ways they come in (the step's pick of held files and Scan a copy), as Collect's.
    fn nonce_blocks<'s>(
        &self,
        s: &'static Strings,
        view: &View<'_>,
        w: &Work,
    ) -> Vec<Block<'s, P>> {
        let rows = w
            .nonce_rows
            .iter()
            .map(|r| {
                let (tag, role) = match r.is {
                    NonceIs::In => (s.step_nonce_here, Role::Ok),
                    NonceIs::Waiting => (s.step_waiting, Role::OnSurfaceVariant),
                    NonceIs::Stale => (s.step_nonce_stale, Role::Warning),
                };
                RowModel {
                    headline: Shown::made(fp_text(r.fingerprint.0)),
                    supporting: Shown::plain(if r.here { s.step_this_device } else { "" }),
                    trailing: Some((Shown::plain(tag), role.paint())),
                    offered: Offered::No,
                    chosen: false,
                    whole: false,
                    chevron: false,
                }
            })
            .collect();
        let mut blocks = vec![Block::Rows(rows)];
        let share = w.share();
        if share == Some(crate::work::Share::Again) {
            blocks.push(Block::Caution(CautionModel {
                text: Shown::plain(s.step_nonce_round_again),
                size: CautionSize::Body,
            }));
        }
        if let Some(share) = share {
            let label = match share {
                crate::work::Share::First => s.step_go_first_share,
                crate::work::Share::Next => s.step_share_nonce,
                crate::work::Share::Again => s.step_share_new_nonce,
            };
            blocks.push(Block::Buttons(vec![self.button(
                view,
                Shown::plain(label),
                Style::Filled,
                Press::SignHere,
            )]));
        }
        if let Some(part) = &w.out_names.part {
            blocks.push(Self::fact(s.step_nonces_file, part.clone()));
        }
        let mut buttons = self.part_code(s, view, w);
        if w.nonces_wanted() {
            let scan = Shown::plain(s.step_scan_a_copy);
            buttons.push(self.button(view, scan, Style::Tonal, Press::ScanCopy));
        }
        if !buttons.is_empty() {
            blocks.push(Block::Buttons(buttons));
        }
        blocks
    }

    /// The Finish card. Not finished: how many signatures it still needs, or why it is not.
    /// Finished: the transaction's id and size, each result with Remove while it waits in the
    /// Outbox (Make again once removed) and Show as QR, and Decode it while the transaction waits
    /// there. The
    /// files themselves stand in the take-away, with its Write.
    fn finish_blocks<'s>(
        &self,
        s: &'static Strings,
        view: &View<'_>,
        w: &Work,
    ) -> Vec<Block<'s, P>> {
        let mut blocks = Vec::new();
        // The nonce check of what was signed, as the Nonce check page says it.
        if let Some(k) = &w.nonce {
            blocks.extend(faraday_present::nonce_card::card(s, &k.check, None));
        }
        let Some(done) = w.spend.finished.as_ref() else {
            let missing = w.needed.saturating_sub(w.signers.len()).max(1);
            let more = if w.signers.is_empty() {
                String::new()
            } else {
                format!(" {}", s.step_more)
            };
            let noun = if missing == 1 {
                s.step_signature
            } else {
                s.step_signatures
            };
            if !w.spend.nonce_hold {
                // What keeps it from being finished, where that is no signature still to come
                // (`main`'s `step_finish`).
                let why = w
                    .unfinished
                    .as_ref()
                    .filter(|_| w.refused.is_some() || w.signers.len() >= w.needed);
                let said = match why {
                    Some(Cause::NotEnoughSignatures) => Text::of(s.wallet_script_unsatisfied),
                    Some(why) => why.words(s),
                    None => Text::fill(
                        s.step_needs,
                        &[Text::num(missing as u64).as_str(), &more, noun],
                    ),
                };
                blocks.push(Block::Caution(CautionModel {
                    text: Shown::made(said),
                    size: CautionSize::Body,
                }));
            }
            return blocks;
        };
        blocks.push(Block::Fact {
            label: Shown::plain(s.spend_panel_txid),
            value: Shown::made(Text::fill(
                s.step_vb,
                &[&done.txid.to_string(), &done.vsize.to_string()],
            )),
            mono: true,
        });
        let outbox = view.session.outbox();
        let results = [
            (
                crate::outbox::Piece::Signed,
                s.step_signed_psbt,
                s.step_for_the_wallet,
                Press::RemoveSigned,
                Press::SignedToOutbox,
            ),
            (
                crate::outbox::Piece::Tx,
                s.step_finished_transaction,
                s.step_ready_to_broadcast,
                Press::RemoveTx,
                Press::TxToOutbox,
            ),
        ];
        for (piece, head, sub, remove, again) in results {
            blocks.push(Self::fact(head, Text::of(sub)));
            let code = match piece {
                crate::outbox::Piece::Tx => Press::QrTx,
                _ => Press::QrSigned,
            };
            let code = self.button(view, Shown::plain(s.show_as_qr), Style::Tonal, code);
            // A result written to a stick is neither taken back nor made again: the take-away
            // says it was written. Its code is still shown on asking.
            if w.write_of(outbox, piece) == Some(faraday_present::take_away::FileWrite::Written) {
                blocks.push(Block::Buttons(vec![code]));
                continue;
            }
            let waits = w.waiting(outbox, piece).is_some();
            let (label, press) = if waits {
                (s.step_remove, remove)
            } else {
                (s.step_make_again, again)
            };
            let made = self.button(view, Shown::plain(label), Style::Tonal, press);
            let mut buttons = vec![made, code];
            if piece == crate::outbox::Piece::Tx && waits {
                buttons.push(self.button(
                    view,
                    Shown::plain(s.step_decode_button),
                    Style::Tonal,
                    Press::DecodeFinished,
                ));
            }
            blocks.push(Block::Buttons(buttons));
        }
        blocks.push(Block::Wrapped(vec![self.button(
            view,
            Shown::plain(if w.hex.is_some() {
                s.step_hide_the_raw_hex
            } else {
                s.step_show_the_raw_hex
            }),
            Style::Tonal,
            Press::ToggleHex,
        )]));
        if let Some(hex) = &w.hex {
            blocks.push(Block::Fact {
                label: Shown::plain(s.step_finished_transaction),
                value: Shown::made(hex.clone()),
                mono: true,
            });
        }
        blocks.extend(faraday_present::end_card::end_card(
            s,
            view.facts.medium,
            w.files_waiting(view.session.outbox()),
            [Press::SignAnother, Press::Lock, Press::PowerOff].map(|p| self.offered(view, p)),
        ));
        blocks
    }

    /// Whether a key here has a signature to give (`main`'s `primary_signs`): the signatures box
    /// then stands after the facts, so no way to sign is in view before them.
    fn primary_signs(w: &Work) -> bool {
        w.spend.finished.is_none()
            && !w.complete
            && w.held_keys.iter().any(|fp| w.to_sign.contains(fp))
    }

    /// The signatures box: how many of the signatures the spend needs are in, and what is left
    /// (`main`'s `spend_status`).
    fn signatures_box<'s>(show: &Show<'_>, view: &View<'_>, w: &Work) -> Block<'s, P> {
        let s = show.strings();
        let needed = w.needed;
        let missing = if w.complete {
            0
        } else {
            needed.saturating_sub(w.signers.len()).max(1)
        };
        let signed = if w.complete {
            needed
        } else {
            w.signers.len().min(needed)
        };
        // A partial in the file the device cannot confirm is not counted as signed, and is not
        // asked for again.
        let to_come = missing.saturating_sub(w.in_file.len()).max(1);
        let finished = w.spend.finished.is_some();
        let signs = w.held_keys.iter().any(|fp| w.to_sign.contains(fp));
        let stopped =
            !finished && missing > 0 && signs && review_stop(&w.inspection, &w.held).is_some();
        let line = if stopped {
            Text::fill(s.spend_status_stopped, &[s.app_transaction])
        } else if finished && w.files_waiting(view.session.outbox()) == 2 {
            let medium = show.medium(view.facts.medium);
            Text::fill(s.spend_status_both_wait, &[medium.for_the()])
        } else if missing == 0 {
            Text::of(s.spend_status_complete)
        } else if signs && to_come > 1 {
            Text::fill(
                s.spend_status_sign_and_collect,
                &[Text::num((to_come - 1) as u64).as_str()],
            )
        } else if signs {
            Text::of(s.spend_status_sign_here)
        } else if Self::single_key_unloaded(view, w) {
            Text::of(s.step_no_signing_key)
        } else {
            let more = if signed == 0 {
                Text::new()
            } else {
                Text::joined(&[Text::new(), Text::of(s.wallet_more)], " ")
            };
            let noun = if to_come == 1 {
                s.wallet_signature
            } else {
                s.wallet_signatures
            };
            let n = Text::num(to_come as u64);
            Text::fill(s.wallet_collect, &[n.as_str(), more.as_str(), noun])
        };
        Block::Part(Organism::Signatures(SignaturesModel {
            label: Shown::plain(s.spend_panel_signatures),
            count: Shown::made(Text::fill(
                s.spend_panel_count,
                &[
                    Text::num(signed as u64).as_str(),
                    Text::num(needed as u64).as_str(),
                ],
            )),
            needed,
            signed,
            line: Shown::made(line),
            done: missing == 0,
        }))
    }

    /// The transaction's id as a fact, mono where it is known; before signing, whether signing
    /// leaves it as it is (`main`'s txid row).
    fn txid_blocks<'s>(s: &'static Strings, w: &Work) -> Vec<Block<'s, P>> {
        let mut blocks = vec![Block::Fact {
            label: Shown::plain(s.spend_panel_txid),
            value: Shown::made(txid_value(s, w.txid)),
            mono: !matches!(w.txid, TxidSays::NotYet),
        }];
        if matches!(w.txid, TxidSays::Known(_)) {
            blocks.push(Block::Heading(Shown::plain(s.step_unchanged_by_signing)));
        }
        blocks
    }

    fn fact<'s>(label: &'static str, value: Text) -> Block<'s, P> {
        Block::Fact {
            label: Shown::plain(label),
            value: Shown::made(value),
            mono: false,
        }
    }

    /// Review's warnings, each in its own words and tone: a blocked one or a danger is what is
    /// lost, a caution is in the warning tone, a notice is stated plain. None says there are none.
    fn warning_blocks<'s>(
        s: &'static Strings,
        i: &faraday_psbt::Inspection,
        key_path: Option<Text>,
    ) -> Vec<Block<'s, P>> {
        use faraday_psbt::Level;
        if i.warnings.is_empty() && key_path.is_none() {
            return vec![Block::Heading(Shown::plain(s.step_no_warnings))];
        }
        // A key that is not one of the wallet's spends it alone (F132): its danger line, as a
        // caution, first.
        let danger = key_path.map(|text| {
            Block::Caution(CautionModel {
                text: Shown::made(text),
                size: CautionSize::Body,
            })
        });
        danger
            .into_iter()
            .chain(i.warnings.iter().map(|w| {
                let text = Shown::made(crate::warnings::warning_words(&w.detail, s));
                match w.level {
                    Level::Blocked | Level::Danger => Block::Lost(CautionModel {
                        text,
                        size: CautionSize::Body,
                    }),
                    Level::Caution => Block::Caution(CautionModel {
                        text,
                        size: CautionSize::Body,
                    }),
                    Level::Info => Block::Heading(text),
                }
            }))
            .collect()
    }

    /// The danger line of the wallet's key path (F132): who can spend alone by a key that is not
    /// one of the wallet's. A lookup.
    fn key_path_danger(s: &'static Strings, view: &View<'_>, w: &Work) -> Option<Text> {
        use faraday_bip::policy::KeyPath;
        let policy = &view.session.wallets().get(w.wallet?)?.policy;
        match policy.key_path()? {
            KeyPath::Other(key) => Some(Text::fill(
                s.wallet_key_path_other,
                &[grouped(key).as_str()],
            )),
            KeyPath::Unspendable | KeyPath::WalletKey(_) => None,
        }
    }

    /// The keys of a wallet of several keys while any is not checked, each with its extended key
    /// and its state, and the count under them (F286); one line once every key is. A key nothing
    /// loaded here vouches for reads checked where the person ticked it on the wallet
    /// (`WalletView::ticks`: its card, a register sheet, a vault that keeps the wallet), and a
    /// press on it ticks or unticks it there (`main`'s `draw_review_keys`).
    fn key_blocks<'s>(&self, s: &'static Strings, view: &View<'_>, w: &Work) -> Vec<Block<'s, P>> {
        let wallet = w.spend.wallet_id.and_then(|id| view.session.wallet(id));
        let ticked = |i: usize| wallet.is_some_and(|wl| wl.ticked(i));
        let keys =
            w.key_rows
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let tick = match wallet {
                        Some(_) => self
                            .offered(view, Press::ReviewTick(u8::try_from(i).unwrap_or(u8::MAX))),
                        None => Offered::No,
                    };
                    let mut e = entry(k, tick);
                    if e.state == KeyState::Unchecked && ticked(i) {
                        e.state = KeyState::Checked;
                    }
                    e
                })
                .collect();
        faraday_present::key_block::block(s, keys)
    }

    /// The inputs and outputs as a table as wide as its columns: what each is, its outpoint or
    /// whole address in groups of four (a script with no address form named as one), and how much; the wallet's own outputs say they are
    /// verified; then the fee.
    fn table_rows<'s>(s: &'static Strings, t: &crate::table::Table) -> Block<'s, P> {
        use crate::table::Whose;
        let amount = |sat: u64| Shown::made(faraday_organisms::btc(sat));
        let row = |what: Shown<'s>, at: Shown<'s>, sat: Shown<'s>| TableRow {
            cells: vec![what, at, sat],
            offered: Offered::No,
            action: None,
        };
        let mut rows = Vec::new();
        for inp in &t.inputs {
            rows.push(row(
                Shown::plain(s.step_input),
                Shown::made(Text::of(&inp.outpoint)),
                match inp.sat {
                    Some(sat) => amount(sat),
                    None => Shown::plain("?"),
                },
            ));
        }
        for o in &t.outputs {
            let what = match (&o.whose, &o.pays) {
                (Whose::Others, Some(pays)) => Shown::made(Text::of(&format!(
                    "{} · {}",
                    s.step_sends,
                    Text::fill(s.step_to_wallet, &[pays_name(s, pays).as_str()]).as_str()
                ))),
                (Whose::Others, None) => Shown::plain(s.step_sends),
                (Whose::Own { change, .. }, _) => Shown::made(Text::of(&format!(
                    "{} · {}",
                    if *change {
                        s.step_change
                    } else {
                        s.step_receive
                    },
                    s.step_verified
                ))),
            };
            rows.push(row(what, Shown::made(o.to.whole(s)), amount(o.sat)));
        }
        rows.push(row(
            Shown::plain(s.step_fee),
            Shown::plain(""),
            match t.fee {
                Some(sat) => amount(sat),
                None => Shown::plain(s.step_fee_not_known),
            },
        ));
        let column = |end: bool, mono: bool, muted: bool| TableColumn {
            heading: Shown::plain(""),
            end,
            mono,
            muted,
        };
        Block::Table(TableModel {
            columns: vec![
                column(false, false, true),
                column(false, true, false),
                column(true, true, false),
            ],
            rows,
        })
    }
}

impl ShowFlow for Spend {
    type Press = Press;

    /// The register sheet over Review, while it is open: the wallet the reading chosen writes,
    /// worded here and drawn by the template as the wallet confirmation sheet.
    fn register_line(
        &self,
        _view: &View<'_>,
        show: &Show<'_>,
    ) -> Option<faraday_present::RegisterLine<'_, Press>> {
        let w = &self.open.as_ref()?.work;
        let (ask, offer) = (w.register.as_ref()?, w.inspection.register.as_ref()?);
        let s = show.strings();
        let keys = ask.rows.as_ref().map(|rows| {
            let list = rows
                .keys
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let tick = Press::RegisterTick(u8::try_from(i).unwrap_or(u8::MAX));
                    entry(k, Offered::Yes(tick))
                })
                .collect();
            (list, Text::of(&rows.checksum))
        });
        Some(faraday_present::RegisterLine {
            shape: crate::words::shape_line(offer, ask.reading, s),
            readings: (offer.readings.len() > 1).then_some((
                ask.reading,
                [Press::RegisterReading(0), Press::RegisterReading(1)],
            )),
            name: ask.name.read(0),
            typing: ask.typing,
            field: Press::RegisterField,
            placed: Press::RegisterName,
            key: Press::RegisterKey,
            refused: ask.refused.as_ref().map(|why| why.words(s)),
            keys,
            hold: Press::RegisterHold,
            cancel: Press::RegisterCancel,
        })
    }

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        if at == Step::Finish && self.finished() {
            s.spend_status_sign_another
        } else if at == Step::Finish {
            s.app_done
        } else {
            s.signers_count_continue
        }
    }

    /// Review is read to its end: the fee, every recipient and every warning come into view before
    /// Continue (`main`'s `step_transaction`).
    fn read_to_end(&self, at: Step) -> bool {
        at == Step::Transaction
    }

    /// Finish's button while a result waits for the stick: one press locks and writes it.
    fn onward_text(&self, at: Step, view: &View<'_>, show: &Show<'_>) -> Option<Text> {
        (at == Step::Finish && self.finished() && !self.waiting_results(view).is_empty()).then(
            || {
                let s = show.strings();
                let noun = faraday_kernel::medium::Words::of(s, view.facts.medium).noun();
                Text::fill(s.spend_status_lock_write, &[noun])
            },
        )
    }

    /// Collect's pick: each held PSBT other than the spend's own file, pressed to merge it in
    /// while more signatures are needed; with none, the pick says no cosigner's copy is in
    /// Files. Another transaction's file is refused by Collect itself.
    fn pick<'s>(
        &'s self,
        at: Step,
        _view: &View<'s>,
        show: &Show<'s>,
    ) -> Option<PickDecl<'s, Press>> {
        let w = &self.open.as_ref()?.work;
        // Round 1 takes the others' nonces the way Collect takes signatures.
        let collecting = match at {
            Step::Collect => !w.complete,
            Step::Nonces => w.nonces_wanted(),
            _ => false,
        };
        if !collecting {
            return None;
        }
        // The step's title asks the question.
        Some(
            PickDecl::new("")
                .none(show.strings().step_no_cosigner_s)
                .files(move |f| {
                    w.copy_of(f)
                        .then(|| PickTake::of(false, Press::CollectFile(f.id)))
                }),
        )
    }

    /// Finish's take-away: the spend's results in the Outbox or written from it, a row each,
    /// the finished transaction first, and the one Write, through the take-away's fill. Write is
    /// refused while the press is (a nonce hold, Review owed); a press writes every one that
    /// waits.
    fn take<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Option<Take<'s, P>> {
        use faraday_present::take_away::{OutFile, files};
        let w = &self.open.as_ref()?.work;
        if self.at() != Step::Finish || w.spend.finished.is_none() {
            return None;
        }
        let s = show.strings();
        let outbox = view.session.outbox();
        let out: Vec<OutFile<'s>> = [
            (crate::outbox::Piece::Tx, s.step_finished_transaction),
            (crate::outbox::Piece::Signed, s.step_signed_psbt),
        ]
        .into_iter()
        .filter_map(|(piece, line)| {
            let write = w.write_of(outbox, piece)?;
            let name = w.out_name(piece)?.clone();
            Some(OutFile {
                name,
                line: Shown::plain(line),
                write,
            })
        })
        .collect();
        let offered = matches!(self.offered(view, Press::Write), Offered::Yes(_));
        files(view, show, out, offered, FlowPress::Own(Press::Write))
    }

    fn title(&self, step: Step, show: &Show<'_>) -> Line {
        let musig = self
            .open
            .as_ref()
            .is_some_and(|o| o.work.steps.contains(&Step::Nonces));
        Line::Fixed(title_of(show.strings(), step, musig))
    }

    /// The signing's sequence line: which of the four steps (pull the stick, load the key,
    /// sign, write) the transaction is at.
    fn note(&self, view: &View<'_>, show: &Show<'_>) -> Option<Line> {
        let w = &self.open.as_ref()?.work;
        let s = show.strings();
        let noun = show.medium(view.facts.medium).noun();
        let key_here = w.held_keys.iter().any(|fp| w.to_sign.contains(fp));
        let stick_in = view.facts.sticks.attached || !view.facts.sticks.listed.is_empty();
        let (n, name) = if w.spend.finished.is_some() {
            (4, Text::fill(s.seq_write, &[noun]))
        } else if key_here || w.complete {
            (3, Text::of(s.seq_sign))
        } else if !stick_in {
            (2, Text::of(s.seq_load))
        } else {
            (1, Text::fill(s.seq_pull, &[noun]))
        };
        Some(Line::Filled(Text::fill(
            s.seq_step,
            &[Text::num(n).as_str(), name.as_str()],
        )))
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let line = match &self.open {
            Some(o) => Line::Filled(summary(show.strings(), &o.work, a.0)),
            None => Line::Fixed(show.strings().step_summary_not_reached),
        };
        // The transaction id is data: set in the mono face.
        match a.0 {
            Step::Txid => ChoiceLine::mono(line),
            _ => ChoiceLine::plain(line),
        }
    }

    /// The wallet's keys (else the keys that take part), under Signers once it is reached, or
    /// under Sign once reached where there is no Signers step: each by fingerprint and name,
    /// marked "Signs here" while it is still to sign here and "Signed" while a verified signature
    /// of it is in the file. A name that could read as a mark is left out. Each opens its step,
    /// which the runner refuses once a key here has signed, as the steps before Sign.
    fn rows_under(&self, step: Step, _view: &View<'_>, show: &Show<'_>) -> Vec<KeyLine<Press>> {
        let Some(o) = self.open.as_ref() else {
            return Vec::new();
        };
        let w = &o.work;
        let home = if w.steps.contains(&Step::Signers) {
            Step::Signers
        } else {
            Step::Sign
        };
        if step != home || !self.reached(step) {
            return Vec::new();
        }
        let s = show.strings();
        w.listed_keys
            .iter()
            .map(|fp| {
                let mark = if w.signed_in_file(*fp) {
                    Some(s.step_choice_signed)
                } else if w.signs_here(*fp, &w.backup_owed) {
                    Some(s.step_signs_here)
                } else {
                    None
                };
                let name = w
                    .key_names
                    .iter()
                    .find(|(f, _)| f == fp)
                    .map(|(_, n)| n.clone())
                    .filter(|n| {
                        let n = n.as_str().trim();
                        !n.eq_ignore_ascii_case(s.step_choice_signed)
                            && !n.eq_ignore_ascii_case(s.step_signs_here)
                    })
                    .unwrap_or_default();
                KeyLine {
                    fingerprint: Line::Filled(fp_text(fp.0)),
                    name: Line::Filled(name),
                    mark: mark.map(Line::Fixed),
                    press: None,
                }
            })
            .collect()
    }

    /// Each output verified as change of the wallet spent, under Transaction once it is reached,
    /// in output order: its path on the change chain over its whole address. None where the
    /// transaction has no verified change.
    fn addresses_under(&self, step: Step, _view: &View<'_>, show: &Show<'_>) -> Vec<AddressLine> {
        let Some(o) = self.open.as_ref() else {
            return Vec::new();
        };
        if step != Step::Transaction || !self.reached(step) {
            return Vec::new();
        }
        let s = show.strings();
        o.work
            .verified_change()
            .map(|(index, address)| AddressLine {
                label: Line::Filled(Text::fill(
                    s.step_change_path,
                    &[Text::num(u64::from(index)).as_str()],
                )),
                address: Line::Filled(Text::of(address)),
            })
            .collect()
    }

    /// The six facts of the review, plain lines with no press, from the Transaction step on; at
    /// Sign the signatures box after them, so no way to sign is in view before the facts.
    fn under<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Option<Content<'s, P>> {
        let o = self.open.as_ref()?;
        let w = &o.work;
        let seen = |step| w.steps.iter().position(|&k| k == step);
        let reviewed = seen(Step::Transaction)? <= seen(self.at())?;
        if !reviewed {
            return None;
        }
        let s = show.strings();
        let fact = |label: &'static str, value: Text, mono: bool| Block::Fact {
            label: Shown::plain(label),
            value: Shown::made(value),
            mono,
        };
        let i = &w.inspection;
        let others: Vec<Text> = w
            .table
            .outputs
            .iter()
            .filter(|row| row.whose == crate::table::Whose::Others)
            .map(|row| row.to.short(s))
            .collect();
        let change: u64 = w
            .table
            .outputs
            .iter()
            .filter(|row| matches!(row.whose, crate::table::Whose::Own { change: true, .. }))
            .map(|row| row.sat)
            .sum();
        let fee = match i.fee_rate_sat_vb {
            Some(rate) => Text::fill(
                s.spend_panel_sat_sat,
                &[&i.fee.to_sat().to_string(), &format!("{rate:.1}")],
            ),
            None => Text::of(s.step_fee_not_known),
        };
        let mut blocks = vec![
            fact(s.spend_panel_wallet, wallet_line(s, view, w), false),
            fact(
                s.spend_panel_sends,
                Text::fill(
                    s.spend_panel_btc,
                    &[faraday_organisms::btc(i.amount_to_others.to_sat()).as_str()],
                ),
                false,
            ),
            fact(
                s.spend_panel_to_label,
                if others.is_empty() {
                    Text::of(s.spend_panel_none)
                } else {
                    Text::joined(&others, ", ")
                },
                true,
            ),
            fact(s.spend_panel_fee, fee, false),
            fact(
                s.spend_panel_change,
                if change == 0 {
                    Text::of(s.spend_panel_none)
                } else {
                    Text::fill(
                        s.spend_panel_btc,
                        &[faraday_organisms::btc(change).as_str()],
                    )
                },
                false,
            ),
            fact(
                s.spend_panel_txid,
                txid_value(s, w.txid),
                !matches!(w.txid, TxidSays::NotYet),
            ),
        ];
        if Self::primary_signs(w) {
            blocks.push(Self::signatures_box(show, view, w));
        }
        Some(Content(blocks))
    }

    /// The signatures box where no key here is to sign: pinned at the pane's foot.
    fn foot<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Option<Content<'s, P>> {
        let w = &self.open.as_ref()?.work;
        (!Self::primary_signs(w)).then(|| Content(vec![Self::signatures_box(show, view, w)]))
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, P> {
        let s = show.strings();
        let Some(o) = self.open.as_ref() else {
            let mut blocks = vec![Block::Headline(Shown::plain(s.spend_no_transaction))];
            blocks.push(Block::Buttons(faraday_present::stick_way::files(
                view,
                show,
                FlowPress::Own(Press::Files),
                FlowPress::Own(Press::Stick),
            )));
            return Content(blocks);
        };
        let w = &o.work;
        let mut blocks = Vec::new();
        if let Some(error) = &w.error {
            blocks.push(Block::Refused(Shown::made(error.words(s))));
        }
        let i = &w.inspection;
        match self.at() {
            Step::Wallet => {
                blocks.push(Self::fact(
                    s.spend_panel_wallet,
                    match w.wallet_name {
                        Some(_) => wallet_line(s, view, w),
                        None => Text::of(s.step_no_loaded_wallet),
                    },
                ));
            }
            Step::Check => {
                blocks.push(Self::fact(s.spend_panel_wallet, wallet_line(s, view, w)));
                // The wallet's first addresses, to compare with the online wallet's: whole, in
                // groups of four, under their own labels; none where no wallet is loaded, and a
                // line saying so where the wallet's could not all be derived.
                if w.addresses_of.is_none() {
                    blocks.push(Block::Heading(Shown::plain(s.step_no_wallet_to_show)));
                } else if w.addresses.len() < 3 {
                    blocks.push(Block::Heading(Shown::plain(
                        s.step_addresses_not_worked_out,
                    )));
                }
                // How many of the wallet's keys nothing vouches for, over the addresses
                // (`main`'s `keys_caution`).
                if let Some(wallet) = w.addresses_of.and_then(|id| view.session.wallet(id)) {
                    blocks.extend(over_addresses(view, wallet, s));
                }
                let labels = [s.step_receive_0_0, s.step_receive_0_1, s.step_change_1_0];
                for (label, address) in labels.into_iter().zip(&w.addresses) {
                    blocks.push(Block::Address(
                        AddressModel {
                            label: Shown::plain(label),
                            address: Shown::made(address.clone()),
                            mark: None,
                        },
                        Offered::No,
                    ));
                }
            }
            Step::Transaction => {
                blocks.push(Self::fact(
                    s.spend_panel_sends,
                    Text::fill(
                        s.spend_panel_btc,
                        &[faraday_organisms::btc(i.amount_to_others.to_sat()).as_str()],
                    ),
                ));
                blocks.push(Self::fact(
                    s.spend_panel_fee,
                    match i.fee_rate_sat_vb {
                        Some(rate) => Text::fill(
                            s.spend_panel_sat_sat,
                            &[&i.fee.to_sat().to_string(), &format!("{rate:.1}")],
                        ),
                        None => Text::of(s.step_fee_not_known),
                    },
                ));
                // A height lock is no warning: a plain line, where it holds.
                if let (true, faraday_psbt::LocktimeKind::Height(h)) =
                    (i.locktime.holds, i.locktime.kind)
                {
                    blocks.push(Self::fact(
                        s.step_locked_until,
                        Text::fill(s.psbt_locktime_block, &[&h.to_string()]),
                    ));
                }
                // Whether the transaction can be replaced: an input signals it (BIP 125) or it is
                // version 3 (BIP 431); then its id, as far as it is known before signing.
                blocks.push(Self::fact(
                    s.step_replacement,
                    Text::of(if i.rbf {
                        s.step_replaceable
                    } else {
                        s.step_not_signalled
                    }),
                ));
                blocks.extend(Self::txid_blocks(s, w));
                // Other transactions of Files spending the same inputs, each with its fee bump
                // result as kept (`docs/COMPARE.md` §4.2).
                let others = self.others.made();
                if !others.is_empty() {
                    blocks.push(fee_bump::heading(s));
                    for other in others {
                        let compare = self.offered(view, Press::Compare(other.id));
                        fee_bump::blocks(s, &other.words, Some(compare), &mut blocks);
                    }
                }
                blocks.extend(Self::warning_blocks(
                    s,
                    i,
                    Self::key_path_danger(s, view, w),
                ));
                // A wallet of several keys is signed only once registered: where the PSBT carries
                // every key it offers to, else the descriptor is to be loaded (`main`'s Review).
                if i.warnings
                    .iter()
                    .any(|wn| wn.kind == faraday_psbt::WarningKind::WalletNotRegistered)
                {
                    if i.register.is_some() {
                        blocks.push(Block::Heading(Shown::plain(s.step_review_register)));
                        blocks.push(Block::Buttons(vec![self.button(
                            view,
                            Shown::plain(s.register_head),
                            Style::Tonal,
                            Press::RegisterOpen,
                        )]));
                    } else {
                        blocks.push(Block::Heading(Shown::plain(s.register_load_descriptor)));
                    }
                }
                blocks.extend(self.key_blocks(s, view, w));
                // The table of inputs and outputs shows under Show the table, until Hide the
                // table.
                blocks.push(Block::Buttons(vec![self.button(
                    view,
                    Shown::plain(if w.table_shown {
                        s.step_hide_the_table
                    } else {
                        s.step_show_the_table
                    }),
                    Style::Outlined,
                    Press::ToggleTable,
                )]));
                if w.table_shown {
                    blocks.push(Self::table_rows(s, &w.table));
                }
                match review_stop(i, &w.held) {
                    // A fee a hold accepts (F136, `main`'s `review_stop_block`): the fee, its
                    // rate and its share of what is sent in the error tone, the cases such a fee
                    // is for, and the hold.
                    Some(Stop::HoldFirst) => {
                        // A share that cannot be worked out (nothing is sent) is left out, and
                        // a fee not known reads "Not known": never a blank or a zero.
                        let fee = thousands(i.fee.to_sat());
                        let facts = match (i.fee_rate_sat_vb, i.fee_share_pct()) {
                            (Some(rate), Some(pct)) => Text::fill(
                                s.step_fee_hold_facts,
                                &[fee.as_str(), &format!("{rate:.1}"), &pct.to_string()],
                            ),
                            (Some(rate), None) => Text::fill(
                                s.step_fee_hold_facts_unshared,
                                &[fee.as_str(), &format!("{rate:.1}")],
                            ),
                            (None, _) => Text::of(s.step_fee_not_known),
                        };
                        blocks.push(Block::Lost(CautionModel {
                            text: Shown::made(facts),
                            size: CautionSize::Body,
                        }));
                        blocks.push(Block::Heading(Shown::plain(s.step_fee_hold_cases)));
                        blocks.push(Block::Hold(HoldModel {
                            label: Shown::plain(s.step_fee_hold),
                            tone: HoldTone::Warning,
                            id: HOLD,
                            offered: self.offered(
                                view,
                                Press::Hold {
                                    shown: i.holdable(),
                                },
                            ),
                        }));
                    }
                    Some(stop) => blocks.push(Block::Lost(CautionModel {
                        text: Shown::plain(stop.words(s)),
                        size: CautionSize::Body,
                    })),
                    None => {}
                }
            }
            Step::Txid => blocks.extend(Self::txid_blocks(s, w)),
            Step::Signers => blocks.extend(self.signers_blocks(show, view, w)),
            Step::Sign => blocks.extend(self.sign_blocks(show, view, w)),
            Step::Collect => blocks.extend(self.collect_blocks(s, view, w)),
            Step::Finish => blocks.extend(self.finish_blocks(s, view, w)),
            Step::Path => blocks.extend(self.path_blocks(s, view, w)),
            Step::Nonces => blocks.extend(self.nonce_blocks(s, view, w)),
        }
        Content(blocks)
    }
}

/// The loaded wallet as the wallet fact says it: its name and its shape, "Savings · 2 of 3 ·
/// native SegWit multisig" (`main`'s step summary); none loaded says so.
fn wallet_line(s: &'static Strings, view: &View<'_>, w: &Work) -> Text {
    let Some(name) = w.wallet_name.as_ref() else {
        return Text::of(s.step_summary_no_loaded);
    };
    match w.wallet.and_then(|i| view.session.wallets().get(i)) {
        Some(wallet) => Text::of(&format!(
            "{} · {}",
            name.as_str(),
            faraday_kernel::session::kind_line(&wallet.policy, s).as_str()
        )),
        None => Text::of(name.as_str()),
    }
}

/// A key of the wallet as the key block takes it, with the press that ticks it.
fn entry<A>(k: &KeyRow, tick: Offered<A>) -> KeyEntry<A> {
    KeyEntry {
        number: k.number,
        fingerprint: k.fingerprint,
        path: k.path.as_ref().map(|p| Text::of(&p.to_string())),
        xpub: Text::of(&k.xpub),
        state: match k.mark {
            Mark::Yours => KeyState::Yours,
            Mark::Checked => KeyState::Checked,
            Mark::Unchecked => KeyState::Unchecked,
            Mark::Wrong => KeyState::Wrong,
        },
        tick,
    }
}

/// The transaction's id where it is known, else that it is not known until signed.
fn txid_value(s: &'static Strings, txid: TxidSays) -> Text {
    match txid {
        TxidSays::Known(id) | TxidSays::Finished(id) => Text::of(&id.to_string()),
        TxidSays::NotYet => Text::of(s.step_not_known_until),
    }
}

/// An address in groups of four, so a long one wraps and none of it is cut.
fn grouped(s: &str) -> Text {
    let mut out = Text::with_room(s.len() + s.len() / 4);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// The wallet an output pays into, as `main`'s `own_wallet_name` words it: a wallet by its name,
/// else the key and the kind of account.
fn pays_name(s: &'static Strings, pays: &crate::table::Pays) -> Text {
    use crate::table::Pays;
    const H: u32 = 0x8000_0000;
    match pays {
        Pays::Wallet(name) => Text::of(name),
        Pays::Account { key, purpose } => {
            let kind = match purpose {
                Some(n) if *n == H | 44 => s.explore_legacy,
                Some(n) if *n == H | 49 => s.explore_nested_segwit,
                Some(n) if *n == H | 84 => s.explore_native_segwit,
                Some(n) if *n == H | 86 => s.explore_taproot,
                _ => return Text::of(key),
            };
            Text::of(&format!("{key} · {kind}"))
        }
    }
}
