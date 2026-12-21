//! Save to a stick (`main`'s `vault_stick_save_open`, `vault_stick_save_ask`,
//! `vault_stick_save_write`, `vault/out.rs`): a key record's words (and its SeedQR, for English
//! words) or a wallet record's public files go to the Outbox, for the stick. Nothing is stored in
//! the vault.
//!
//! A key's words and SeedQR are made only when Save is held, from the record, and are never held
//! here before: the popup holds the names of its files, never their bytes. They reach the Outbox
//! only as a secret let out (`PutOutbox` with `secret`, the person's hold, F129, `main`'s
//! `outbox_secret(OutReason::VaultStick)`). A wallet's files are public, made when the popup
//! opens and kept until it closes.

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::policy::WalletPolicy;
use faraday_codec::{png, seedqr};
use faraday_crypto::Zeroizing;
use faraday_forms::{Form, Medium, Writing};
use faraday_kernel::session::{Admit, Consent, PublicFile, PutOutbox};
use faraday_kernel::{AtLock, Ctx, Effects, FileId, HoldDone, Holds};
use faraday_keys::session::{Part, Reveal};
use faraday_keys::vault::VaultId;
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_vault::records::{field, kind};

use crate::said::Said;
use crate::{Msg, Out, State};

/// The files a seed's Save writes: what the key's form is written as on a stick, in the
/// registry's order.
fn seed_files() -> impl Iterator<Item = What> {
    Form::Words
        .outputs()
        .iter()
        .filter(|o| o.medium == Medium::File)
        .filter_map(|o| match o.writing {
            Writing::Words => Some(What::Words),
            Writing::SeedQr => Some(What::SeedQr),
            _ => None,
        })
}

/// What a file of the popup is made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum What {
    /// The key's words, one line.
    Words,
    /// The key's SeedQR, as a picture.
    SeedQr,
    /// The wallet's descriptor.
    Descriptor,
    /// The wallet's `importdescriptors` file for Bitcoin Core.
    Core,
    /// The wallet's BIP 129 record (Nunchuk), for a multisig script.
    Bsms,
    /// The descriptor's QR picture.
    QrPicture,
    /// The wallet's `.json` file for Sparrow.
    Sparrow,
    /// The multisig config the hardware signers read (Coldcard, Keystone, Passport).
    Config,
}

impl What {
    /// Whether the file is a secret: made at Save, and let out unprotected.
    pub(crate) fn secret(self) -> bool {
        matches!(self, What::Words | What::SeedQr)
    }
}

/// One line of the popup: a form, the files it is written as, ticked or not.
pub(crate) struct Line {
    pub(crate) what: What,
    /// The files' names.
    pub(crate) names: Vec<Text>,
    /// A wallet's files, made when the popup opened: public, so kept until it closes. Empty for
    /// a seed's, which are made at Save.
    pub(crate) made: Vec<(Text, Bytes)>,
    pub(crate) ticked: bool,
}

/// Save to a stick's popup.
pub(crate) struct Save {
    /// The vault and the record of it, and the version of the vault the popup was opened at.
    pub(crate) vault: VaultId,
    pub(crate) record: usize,
    pub(crate) version: u64,
    /// The record is a key: the popup says what the stick gives whoever finds it.
    pub(crate) seed: bool,
    pub(crate) lines: Vec<Line>,
    /// The hold that saves without encryption is up (a secret is ticked).
    pub(crate) asking: bool,
}

impl Save {
    pub(crate) fn any_ticked(&self) -> bool {
        self.lines.iter().any(|l| l.ticked)
    }

    /// The names of the secret files ticked.
    pub(crate) fn secret_names(&self) -> Vec<Text> {
        self.lines
            .iter()
            .filter(|l| l.ticked && l.what.secret())
            .flat_map(|l| l.names.iter().cloned())
            .collect()
    }
}

/// The Outbox writes of one save, still to be answered.
pub(crate) struct Pending {
    waiting: usize,
    names: Vec<Text>,
    refused: bool,
    seed: bool,
}

/// What Save to a stick holds: the popup, and the writes it made.
#[derive(Default)]
pub(crate) struct Stick {
    pub(crate) save: Option<Save>,
    pending: Option<Pending>,
}

impl AtLock for Stick {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: false,
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = Stick::default();
    }
}

impl Stick {
    /// The popup is given up.
    pub(crate) fn close(&mut self) {
        self.save = None;
    }
}

/// A seed's words, one line, as Add a key reads them, in a buffer sized first to the bytes of
/// these words in their own list (a Japanese or Korean word takes three bytes a letter), so that
/// no copy is left behind by a reallocation. Wiped when dropped (`main`'s `out::words_line`).
pub(crate) fn words_line(m: &Mnemonic) -> Zeroizing<Vec<u8>> {
    let lang = m.language();
    let len = m
        .indices()
        .iter()
        .map(|i| lang.word(*i).len() + 1)
        .sum::<usize>();
    let mut v = Zeroizing::new(Vec::with_capacity(len.max(1)));
    for (k, i) in m.indices().iter().enumerate() {
        if k > 0 {
            v.push(b' ');
        }
        v.extend_from_slice(lang.word(*i).as_bytes());
    }
    v.push(b'\n');
    v
}

/// The name seed form `what` is written as on a stick, the `n`th: `seed-{n}.txt`,
/// `seedqr-{n}.png`. A secret file's name says nothing of whose it is: no fingerprint, no wallet
/// name (owner, 2026-12-02).
pub(crate) fn seed_name(what: What, n: u32) -> Option<Text> {
    match what {
        What::Words => Some(Text::fill(
            "seed-{}.txt",
            &[&Text::formatted(format_args!("{n}"))],
        )),
        What::SeedQr => Some(Text::fill(
            "seedqr-{}.png",
            &[&Text::formatted(format_args!("{n}"))],
        )),
        _ => None,
    }
}

/// The least number whose words and SeedQR names no file of the Outbox or Files has, so that a
/// second seed saved is never written over the first.
fn free_seed_number(view: &faraday_kernel::View<'_>) -> u32 {
    let taken = |n: &str| {
        view.session
            .outbox()
            .iter()
            .chain(view.session.inbox())
            .any(|f| f.name.as_str().eq_ignore_ascii_case(n))
    };
    (1u32..)
        .find(|n| {
            seed_files()
                .filter_map(|w| seed_name(w, *n))
                .all(|name| !taken(name.as_str()))
        })
        .unwrap_or(1)
}

/// A SeedQR as a picture, `scale` pixels a module as `main`'s picture made it: 640 pixels across
/// at most. `None` for words of another list than English, which SeedQR does not number.
fn seedqr_picture(c: &faraday_crypto::work::Compute, m: &Mnemonic) -> Option<Zeroizing<Vec<u8>>> {
    if m.language() != Language::English {
        return None;
    }
    let matrix = seedqr::encode_seedqr(c, m).ok()?;
    let modules = matrix.size() + 2 * faraday_codec::qr::QUIET_ZONE;
    let scale = (640 / modules.max(1)).max(1);
    Some(Zeroizing::new(png::qr_png(&matrix, scale)))
}

/// Costs a parse of the record shown and, for a silent payments record, two key derivations per
/// loaded key (`faraday_kernel::shared::silent::record_check`). Why Save to a stick writes nothing for the record
/// shown: a silent payments record whose key waits for its backup, or that a loaded key
/// contradicts, goes out by no vault item (`main`'s `silent_record_held`, `silent_record_differs`),
/// as its own page gives no address for it. `None` for any other record.
pub(crate) fn withheld(state: &State, cx: &Ctx<'_>) -> Option<Said> {
    let id = state.current()?;
    let r = cx.view.vaults.open().records(id).get(state.place.item?)?;
    if r.kind() != kind::WALLET {
        return None;
    }
    let policy =
        faraday_intake::wallet::read_wallet(cx.compute, r.public_text(field::WALLET)?).ok()?;
    let w = policy.silent()?;
    if faraday_kernel::session::held_fingerprints(cx.view.session).contains(&w.fingerprint) {
        return Some(Said::SilentWithheld(None));
    }
    (faraday_kernel::shared::silent::record_check(cx.compute, cx.view.session.keys(), w)
        == faraday_kernel::shared::silent::RecordCheck::Differs)
        .then_some(Said::SilentWithheld(Some(w.fingerprint)))
}

/// Opens Save to a stick for the record shown: a key's words and SeedQR names, both ticked; a
/// wallet's files, made now, the descriptor alone ticked.
pub(crate) fn open(state: &mut State, cx: &Ctx<'_>) {
    let (Some(id), Some(i)) = (state.current(), state.place.item) else {
        return;
    };
    if state.forms.form.is_some() || state.sheet_is_up() || state.key.more.is_some() {
        return;
    }
    let store = cx.view.vaults.open();
    let version = store.version(id);
    let Some(r) = store.records(id).get(i) else {
        return;
    };
    let lines = match r.kind() {
        kind::KEY => {
            let n = free_seed_number(&cx.view);
            // Only a key with words: the language is read here and the words dropped at once.
            let Some(language) = store
                .words_of(cx.compute, r, Reveal::BackupStick(Part::Words))
                .map(|m| m.language())
            else {
                return;
            };
            seed_files()
                .filter(|w| *w != What::SeedQr || language == Language::English)
                .filter_map(|w| {
                    Some(Line {
                        what: w,
                        names: vec![seed_name(w, n)?],
                        made: Vec::new(),
                        ticked: true,
                    })
                })
                .collect::<Vec<_>>()
        }
        kind::WALLET => {
            let Some(text) = r.public_text(field::WALLET) else {
                return;
            };
            let Ok(policy) = faraday_intake::wallet::read_wallet(cx.compute, text) else {
                return;
            };
            let name = crate::kinds::public_title(r).filter(|n| !n.is_empty());
            wallet_lines(cx, name.unwrap_or("wallet"), &policy)
        }
        _ => return,
    };
    if lines.is_empty() {
        return;
    }
    // Something is put over the item: no secret stays on show under it.
    state.hide_secrets();
    state.stick.save = Some(Save {
        vault: id,
        record: i,
        version,
        seed: r.kind() == kind::KEY,
        lines,
        asking: false,
    });
}

/// Costs what the wallet's public files cost (`wallet_files::made`, and a picture drawn per code
/// of the descriptor). A wallet's lines, its files made now (`main`'s `wallet_save_files`): the
/// descriptor, ticked; its QR picture; and each file of the software Back up writes for that is
/// not the descriptor (Sparrow, the hardware signers, Nunchuk, Bitcoin Core). A kind that makes
/// nothing (a multisig config that would not rebuild the wallet) has no line.
fn wallet_lines(cx: &Ctx<'_>, name: &str, policy: &WalletPolicy) -> Vec<Line> {
    use faraday_present::wallet_files::{self as files, PublicFile as Kind};
    let inputs = files::Inputs::new(
        name,
        policy.clone(),
        cx.view.mode.network,
        policy.keys().iter().map(|k| k.fingerprint()).collect(),
        faraday_kernel::session::kind_line(policy, &faraday_strings::EN).as_str(),
        files::quorum_keys(policy),
        None,
        false,
        false,
    );
    let built = files::Built::of(&inputs);
    // Every software Back up writes for, as `main` asked them all.
    let software = files::for_software(policy, &[true, true, true, true, false]);
    let kinds = [
        (What::Descriptor, Kind::Descriptor, true),
        (What::QrPicture, Kind::DescriptorQr, false),
    ]
    .into_iter()
    .chain(software.into_iter().filter_map(|kind| {
        let what = match kind {
            Kind::WalletJson => What::Sparrow,
            Kind::MultisigConfig => What::Config,
            Kind::Bsms => What::Bsms,
            Kind::CoreImport => What::Core,
            _ => return None,
        };
        Some((what, kind, false))
    }));
    kinds
        .filter_map(|(what, kind, ticked)| {
            let made = files::made(cx.compute, &inputs, &built, kind);
            let mut out: Vec<(Text, Bytes)> = made
                .files
                .into_iter()
                .map(|(n, b)| (Text::of(&n), Bytes::new(b)))
                .collect();
            for picture in &made.pictures {
                out.extend(files::pngs(cx.compute, picture));
            }
            (!out.is_empty()).then(|| Line {
                what,
                names: out.iter().map(|f| f.0.clone()).collect(),
                made: out,
                ticked,
            })
        })
        .collect()
}

/// A line of the popup ticked, or unticked.
pub(crate) fn tick(state: &mut State, k: usize) {
    if let Some(save) = state.stick.save.as_mut().filter(|s| !s.asking)
        && let Some(line) = save.lines.get_mut(k)
    {
        line.ticked = !line.ticked;
    }
}

/// **Save**: a secret ticked asks the hold first (F129); public files alone are written at once.
pub(crate) fn go(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(save) = state.stick.save.as_mut().filter(|s| s.any_ticked()) else {
        return Effects::none();
    };
    if save.lines.iter().any(|l| l.ticked && l.what.secret()) {
        save.asking = true;
        return Effects::none();
    }
    write(state, cx)
}

/// The hold was held, or no secret is ticked: the ticked files go to the Outbox, a key's words and
/// SeedQR picture made now from the record. The popup closes. A secret goes only with the person's
/// completed hold (`Ctx::hold`): a press that lends none writes nothing and leaves the popup asking.
pub(crate) fn write(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let held = cx.hold();
    // What lets each ticked line's files in, decided before anything is made: a line with no way
    // in leaves every line unwritten and the popup as it is.
    let Some(doors) = state.stick.save.as_ref().and_then(|s| {
        s.lines
            .iter()
            .filter(|l| l.ticked)
            .map(|l| door(l.what, held.as_ref()))
            .collect::<Option<Vec<_>>>()
    }) else {
        return Effects::none();
    };
    let Some(save) = state.stick.save.take() else {
        return Effects::none();
    };
    let store = cx.view.vaults.open();
    // The record is what the popup was opened on: the vault is as it was.
    let record = store
        .records(save.vault)
        .get(save.record)
        .filter(|r| store.version(save.vault) == save.version && r.kind() == kind::KEY);
    let words = record.and_then(|r| store.words_of(cx.compute, r, Reveal::OutboxFile(Part::Words)));
    let stale = save.seed && words.is_none();
    let mut fx = Effects::none();
    let mut names = Vec::new();
    for (line, door) in save.lines.into_iter().filter(|l| l.ticked).zip(doors) {
        let files: Vec<(Text, Bytes)> = match line.what {
            What::Words | What::SeedQr => {
                let (Some(m), Some(name)) = (words.as_ref(), line.names.first()) else {
                    continue;
                };
                let m: &Mnemonic = m;
                let bytes = if line.what == What::Words {
                    Some(words_line(m))
                } else {
                    seedqr_picture(cx.compute, m)
                };
                // Moved, not copied: the wiping buffer's bytes are the Outbox write's own.
                let Some(mut bytes) = bytes else { continue };
                vec![(name.clone(), Bytes::new(core::mem::take(&mut *bytes)))]
            }
            What::Descriptor
            | What::Core
            | What::Bsms
            | What::QrPicture
            | What::Sparrow
            | What::Config => line.made,
        };
        for (name, bytes) in files {
            let admit = match door {
                Door::Held(held) => {
                    Admit::Held(Consent::held(cx.compute, held, bytes.expose().as_slice()))
                }
                Door::Public => Admit::Public(PublicFile::Wallet),
            };
            names.push(name.clone());
            fx = fx.change(PutOutbox { name, bytes, admit }, false, |_, done| {
                Msg::StickPut(done)
            });
        }
    }
    if stale {
        return Effects::none().note(Said::SaveChanged);
    }
    if names.is_empty() {
        return fx;
    }
    state.stick.pending = Some(Pending {
        waiting: names.len(),
        names,
        refused: false,
        seed: save.seed,
    });
    fx
}

/// What lets a line's files into the Outbox.
#[derive(Clone, Copy)]
enum Door<'h> {
    /// The hold that was just completed, for each file's very bytes: a key's words or SeedQR.
    Held(&'h HoldDone),
    /// A public file: a wallet's descriptor or its file for another app.
    Public,
}

/// The way in for a line of `what`: a secret only with the hold completed for this act, never
/// without one.
fn door(what: What, held: Option<&HoldDone>) -> Option<Door<'_>> {
    if what.secret() {
        held.map(Door::Held)
    } else {
        Some(Door::Public)
    }
}

/// One Outbox write answered: once every one is, the person is told what waits for the stick, or
/// that the Outbox refused.
pub(crate) fn put(
    state: &mut State,
    done: Result<FileId, faraday_keys::Refusal>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(p) = state.stick.pending.as_mut() else {
        return Effects::none();
    };
    p.waiting = p.waiting.saturating_sub(1);
    p.refused |= done.is_err();
    if p.waiting > 0 {
        return Effects::none();
    }
    let Some(p) = state.stick.pending.take() else {
        return Effects::none();
    };
    let medium = cx.view.facts.medium;
    // The Outbox refuses nothing a hold or a public file sends: none is said of it.
    if p.refused {
        return Effects::none();
    }
    Effects::none().note(Said::SavedToStick {
        names: p.names,
        seed: p.seed,
        medium,
    })
}
