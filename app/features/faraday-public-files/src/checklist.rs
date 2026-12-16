//! What Back up's checklist asks of a wallet's files (`main`'s `backup_public_for` and the
//! checklist's **Make it** and **Make them**): the wallet's sheet or its split sheets for the
//! Sheets item, and for the Public files item the files the software the plan names reads.

use faraday_kernel::session::{Need, WaitingItem, WalletView, held_fingerprints, wallet_need};
use faraday_kernel::shared::silent::{RecordCheck, record_check};
use faraday_kernel::{Ctx, View, WalletId};
use faraday_plan::Item;
use faraday_plan::software as sw;

use crate::pictures::wallet_label;
use crate::{Inputs, Part, PublicFile, Shown, code_head};

/// What the checklist asks to be made for a wallet, as the backup's answers stand.
#[derive(faraday_kernel::Public)]
pub struct Order {
    /// The wallet.
    pub wallet: WalletId,
    /// The checklist's item: `Item::Sheets` or `Item::PublicFiles`.
    pub item: Item,
    /// The plan splits the wallet's sheet between its signers.
    pub split: bool,
    /// The watch-only software, by `faraday_plan::software` row.
    pub software: [bool; 5],
    /// The public files' form, by `faraday_plan::form` row: the QR picture, the text file.
    pub form: [bool; 2],
    /// How many keys the split sheets leave off each sheet.
    pub omit: usize,
}

/// The kinds of file the order makes for a wallet with `policy`: the split sheets where the plan
/// splits a wallet whose sheets rebuild it, else its backup sheet; for the public files, one
/// file each software named reads (the multisig config where the wallet has one, BIP 129's
/// record for a `wsh` or `sh(wsh)` multisig, Bitcoin Core's import but for a silent payments
/// wallet, else the descriptor), and the descriptor where none is named. A lookup.
#[must_use]
pub fn kinds(policy: &faraday_bip::policy::WalletPolicy, order: &Order) -> Vec<PublicFile> {
    use faraday_bip::policy::{Template, Wrapper};
    match order.item {
        Item::Sheets if order.split && faraday_intake::rebuild::splits(policy) => {
            vec![PublicFile::SplitShares]
        }
        Item::Sheets => vec![PublicFile::BackupSheet],
        Item::PublicFiles => {
            let config = crate::kind::offers(policy, false, PublicFile::MultisigConfig);
            let bsms = matches!(
                policy.template(),
                Template::Multi {
                    wrapper: Wrapper::Wsh | Wrapper::ShWsh,
                    ..
                }
            );
            let core = policy.silent().is_none();
            let mut v: Vec<PublicFile> = Vec::new();
            let add = |v: &mut Vec<PublicFile>, x: PublicFile| {
                if !v.contains(&x) {
                    v.push(x);
                }
            };
            let named = |row: usize| order.software.get(row).copied().unwrap_or(false);
            if named(sw::SPARROW) {
                add(&mut v, PublicFile::WalletJson);
            }
            if named(sw::HARDWARE) {
                add(
                    &mut v,
                    if config {
                        PublicFile::MultisigConfig
                    } else {
                        PublicFile::Descriptor
                    },
                );
            }
            if named(sw::NUNCHUK) {
                add(
                    &mut v,
                    if bsms {
                        PublicFile::Bsms
                    } else {
                        PublicFile::Descriptor
                    },
                );
            }
            if named(sw::CORE) {
                add(
                    &mut v,
                    if core {
                        PublicFile::CoreImport
                    } else {
                        PublicFile::Descriptor
                    },
                );
            }
            if named(sw::NOT_SURE) || v.is_empty() {
                add(&mut v, PublicFile::Descriptor);
            }
            v
        }
        Item::Templates
        | Item::Codex32(_)
        | Item::Copy(_)
        | Item::Parts(_)
        | Item::Passphrase(_)
        | Item::KefCode(_)
        | Item::Vault(_)
        | Item::SeedFiles
        | Item::ShowDescriptor
        | Item::Envelopes
        | Item::Sticks => Vec::new(),
    }
}

/// `(signatures needed, keys)` for what is split or indexed by key (`main`'s
/// `Session::quorum_keys`): the script's own quorum, else the key count as the keys.
fn quorum_keys(policy: &faraday_bip::policy::WalletPolicy) -> (usize, usize) {
    let (m, n) = faraday_kernel::session::quorum(policy);
    match policy.quorum() {
        Some(_) => (m, n),
        None => (m, policy.keys().len().max(1)),
    }
}

/// What the order makes for the wallet of `inp`, kind by kind, in the form the plan chose: a
/// public file as its labelled picture, its text or both, and one with no picture as its text
/// (`main`'s `checklist_parts`). A lookup.
#[must_use]
pub fn parts(inp: &Inputs, order: &Order) -> Vec<Part> {
    let [qr, text] = order.form;
    kinds(inp.policy(), order)
        .into_iter()
        .map(|what| {
            if order.item != Item::PublicFiles {
                return Part::Kind(what);
            }
            let picture = match what {
                _ if !qr => None,
                PublicFile::Descriptor => Some(Shown::Descriptor),
                PublicFile::MultisigConfig | PublicFile::Bsms => {
                    let (title, name, lines) = code_head(inp.name(), &wallet_label(inp), what);
                    Some(Shown::Code {
                        what,
                        title,
                        name,
                        lines,
                    })
                }
                _ => None,
            };
            Part::Public {
                what,
                picture,
                text,
            }
        })
        .collect()
}

/// Whether `w` is a silent payments wallet whose key waits for its backup: its address has no
/// code then. A lookup.
pub(crate) fn address_waits(w: &WalletView, view: &View<'_>) -> bool {
    let session = view.session;
    w.policy.silent().is_some_and(|r| {
        session.waiting().iter().any(|i| {
            matches!(i, WaitingItem::Held(id)
                if session.key(*id).is_some_and(|k| k.held && k.fingerprint == r.fingerprint))
        })
    })
}

/// Costs two key derivations per loaded key for a silent payments wallet, nothing for another.
/// What the files of wallet `w` are made from, owned: its name, policy and network, each key's
/// fingerprint, its shape in words, its quorum, how many keys a split sheet leaves off, whether a
/// loaded key contradicts its silent payments record (it has no files then), and whether that
/// record's key waits for its backup (its address has no code then). With no `omit`, for the sheet
/// and not a backup under way, its pictures say so while any key of the wallet waits.
#[must_use]
pub fn inputs_of(w: &WalletView, omit: Option<usize>, cx: &Ctx<'_>) -> Inputs {
    let keys = w.policy.keys();
    let session = cx.view.session;
    let silent = w.policy.silent();
    let waits = wallet_need(w, &[], &held_fingerprints(session)) == Some(Need::NotBackedUp);
    let blank =
        silent.is_some_and(|r| record_check(cx.compute, session.keys(), r) == RecordCheck::Differs);
    Inputs::new(
        w.name.as_str(),
        w.policy.clone(),
        w.network,
        keys.iter().map(|k| k.fingerprint()).collect(),
        faraday_kernel::session::kind_line(&w.policy, &faraday_strings::EN).as_str(),
        quorum_keys(&w.policy),
        omit,
        blank,
        address_waits(w, &cx.view),
    )
    .with_waits(omit.is_none() && waits)
}
