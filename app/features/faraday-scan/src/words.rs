//! The words for what the scan part says: the line under the picture and the names on the read
//! card (`main`'s `scan_refusal`, `registry_text`, `envelope_text`, `part_note`, `Kind::label`,
//! `Way::label`). The part holds none.

use faraday_kernel::NodeKind;
use faraday_kernel::session::{WalletView, kind_line};
use faraday_qr::bbqr::{Error as Bbqr, Malformed};
use faraday_qr::registry;
use faraday_qr::specter::Fault;
use faraday_qr::{Refusal, envelope};
use faraday_scan_part::{Fact, Kind, Note, Pasted, Progress, Way, Which, Why};
use faraday_strings::Strings;
use faraday_text::Text;

/// The line in the picture's place for why the camera gives none: the three the camera says by
/// name, and the one line for a camera that is not there or gives nothing the scan reads.
pub fn camera_failed(why: faraday_port::camera::Failure, s: &'static Strings) -> Text {
    use faraday_port::camera::Failure;
    Text::of(match why {
        Failure::Refused => s.scan_camera_refused,
        Failure::InUse => s.scan_camera_in_use,
        Failure::NotFound => s.scan_no_camera_found,
        Failure::Unavailable | Failure::Unsupported | Failure::Adapter => s.event_no_camera,
    })
}

/// The line under the picture for what the scan part last said.
pub fn note(note: &Note, s: &'static Strings) -> Text {
    match note {
        Note::Progress(p) => progress(p, s),
        Note::NewUr => Text::of(s.ur_feed_new_qr),
        Note::Refused(why) => why_text(why, s),
        Note::TooFine => Text::of(s.storage_event_too_fine),
        Note::NothingToPaste => Text::of(s.pasted_nothing),
    }
}

/// "UR: 2 of 9 · missing 1, 4, …": which transfer, how far, and the first eight parts missing.
pub fn progress(p: &Progress, s: &'static Strings) -> Text {
    let what = match p.what {
        Which::Ur => s.qr_ur,
        Which::Bbqr => s.qr_bbqr,
        Which::Numbered => s.part_note_numbered,
    };
    let mut list = Text::new();
    for (k, m) in p.missing.iter().take(8).enumerate() {
        if k > 0 {
            list.push_str(", ");
        }
        list.push_str(&faraday_text::text!("{}", m));
    }
    let more = if p.missing.len() > 8 { ", …" } else { "" };
    Text::fill(
        s.part_note_of_missing,
        &[
            what,
            &faraday_text::text!("{}", p.have),
            &faraday_text::text!("{}", p.total),
            &list,
            more,
        ],
    )
}

/// Why a code was not taken.
pub fn why_text(why: &Why, s: &'static Strings) -> Text {
    match why {
        Why::Secret(kind) => Text::of(secret(*kind, s)),
        Why::HoldsSecret => Text::of(s.secret_text_file_holds),
        Why::Qr(r) => refusal(*r, s),
        Why::NotAPart => Text::of(s.ur_feed_not_a_part),
        Why::UrUnknown(t) => Text::fill(s.read_code_ur_unknown, &[t]),
        Why::Registry(e) => registry_text(e, s),
        Why::NotHere(kind) => not_here(*kind, s),
        Why::StickIn => Text::of(s.read_need_no_stick),
        Why::NotKrux => Text::of(s.kef_read_scan_not_code),
        Why::Pasted(p) => Text::of(match p {
            Pasted::Words => s.pasted_words,
            Pasted::PrivateKey => s.pasted_private_key,
            Pasted::SeedQr => s.pasted_seedqr,
            Pasted::Share => s.pasted_share,
        }),
    }
}

/// The scanner's line for a secret kind it names and refuses; a kind it routes has none.
fn secret(kind: Kind, s: &'static Strings) -> &'static str {
    match kind {
        Kind::Paperkey => s.read_code_is_paperkey,
        Kind::SeedQr => s.read_code_is_seedqr,
        Kind::CompactSeedQr => s.read_code_that_may,
        Kind::SeedWords => s.secret_text_those_are,
        Kind::Wif | Kind::Xprv | Kind::SpendKey => s.secret_text_private_key,
        Kind::Nostr => s.secret_text_nostr,
        Kind::BadChecksum => s.secret_text_not_a_seed,
        Kind::ElectrumSeed => s.secret_text_electrum,
        Kind::Aezeed => s.secret_text_aezeed,
        other => label(other, s),
    }
}

/// Why the scanner refused a BBQr, numbered-part or envelope code.
fn refusal(r: Refusal, s: &'static Strings) -> Text {
    let malformed = |m: Malformed| match m {
        Malformed::Short => s.scan_bbqr_malformed_short,
        Malformed::Encoding => s.scan_bbqr_malformed_encoding,
        Malformed::Count => s.scan_bbqr_malformed_count,
        Malformed::Number => s.scan_bbqr_malformed_number,
        Malformed::Data => s.scan_bbqr_malformed_data,
        Malformed::Uneven => s.scan_bbqr_malformed_uneven,
        Malformed::Inflate => s.scan_bbqr_malformed_inflate,
    };
    match r {
        Refusal::TooLong => Text::of(s.scan_refused_too_long),
        Refusal::Bbqr(Bbqr::Malformed(m)) => {
            Text::fill(s.scan_refused_bbqr_malformed, &[malformed(m)])
        }
        Refusal::Bbqr(Bbqr::Type(t)) => {
            Text::fill(s.scan_refused_bbqr_type, &[&faraday_text::text!("{}", t)])
        }
        Refusal::Bbqr(Bbqr::OtherTransfer) => Text::of(s.scan_refused_bbqr_other),
        Refusal::Bbqr(Bbqr::Conflict) => Text::of(s.scan_refused_bbqr_conflict),
        Refusal::Bbqr(Bbqr::TooLarge) => Text::of(s.scan_refused_bbqr_large),
        Refusal::Numbered(Fault::OtherSet) => Text::of(s.scan_refused_numbered_other),
        Refusal::Numbered(Fault::Conflict) => Text::of(s.scan_refused_numbered_conflict),
        Refusal::Numbered(Fault::TooLarge) => Text::of(s.scan_refused_numbered_large),
        Refusal::BbqrText => Text::of(s.scan_refused_bbqr_text),
        Refusal::BbqrJson => Text::of(s.scan_refused_bbqr_json),
        Refusal::Envelope(e) => Text::of(envelope_words(e, s)),
    }
}

/// Why a Faraday file envelope was refused, scanned or to be sent.
pub(crate) fn envelope_words(e: envelope::Error, s: &'static Strings) -> &'static str {
    match e {
        envelope::Error::Size => s.envelope_size,
        envelope::Error::Kind => s.envelope_kind,
        envelope::Error::Name => s.envelope_name,
        envelope::Error::TooLarge => s.envelope_too_large,
        envelope::Error::NotEnvelope => s.envelope_not,
        envelope::Error::NoName => s.envelope_no_name,
        envelope::Error::NoKind => s.envelope_no_kind,
        envelope::Error::NoData => s.envelope_no_data,
        envelope::Error::NotBase64 => s.envelope_not_base64,
        envelope::Error::Mismatch => s.envelope_mismatch,
    }
}

/// Why a UR registry type was refused.
fn registry_text(e: &registry::Error, s: &'static Strings) -> Text {
    use registry::Error;
    match e {
        Error::Shape(ur_type) => Text::fill(s.ur_registry_shape, &[ur_type]),
        Error::Psbt => Text::fill(s.ur_registry_shape, &[s.ur_registry_psbt_name]),
        Error::Seed => Text::of(s.ur_registry_seed),
        Error::Path => Text::of(s.ur_registry_path),
        Error::Key => Text::of(s.ur_registry_key),
        Error::Private => Text::of(s.ur_registry_private_key),
        Error::NoChainCode => Text::of(s.ur_registry_no_chain_code),
        Error::Wallet => Text::of(s.ur_registry_wallet),
        Error::NotExtended => Text::of(s.ur_registry_not_extended),
        Error::NoThreshold => Text::of(s.ur_registry_no_threshold),
        Error::NoMultisigKeys => Text::of(s.ur_registry_no_multisig_keys),
        Error::Script(t) => Text::fill(s.ur_registry_script, &[&faraday_text::text!("{}", t)]),
        Error::NoFingerprint => Text::of(s.ur_registry_no_fingerprint),
        Error::NoAccountKeys => Text::of(s.ur_registry_no_account_keys),
        Error::NoKeyRead => Text::of(s.ur_registry_no_key_read),
    }
}

/// "A transaction to sign · not used here"; what is nothing Faraday reads is said so.
fn not_here(kind: Kind, s: &'static Strings) -> Text {
    if kind == Kind::Unreadable {
        return Text::of(s.read_unreadable);
    }
    Text::fill(s.read_not_here, &[label(kind, s)])
}

/// What the kind is called (`docs/SCANNING.md` §7.2).
pub fn label(kind: Kind, s: &'static Strings) -> &'static str {
    match kind {
        Kind::SeedWords => s.read_seed_words,
        Kind::SeedQr => s.read_seedqr,
        Kind::CompactSeedQr => s.read_compact_seedqr,
        Kind::Codex32Secret => s.read_codex32_secret,
        Kind::Codex32Share => s.read_codex32_share,
        Kind::Slip39Share => s.read_slip39_share,
        Kind::BadChecksum => s.read_bad_checksum,
        Kind::ElectrumSeed => s.read_electrum_seed,
        Kind::Aezeed => s.read_aezeed,
        Kind::Wif => s.read_private_key,
        Kind::Xprv => s.read_xprv,
        Kind::UrSeed => s.read_ur_seed,
        Kind::Nostr => s.read_nostr_secret,
        Kind::SpendKey => s.read_spend_key,
        Kind::Paperkey => s.read_paperkey,
        Kind::Totp => s.read_totp,
        Kind::Entries => s.read_entries,
        Kind::Psbt => s.read_psbt,
        Kind::Transaction => s.read_transaction,
        Kind::Wallet => s.read_wallet,
        Kind::SplitSheets => s.read_split_sheets,
        Kind::AccountKey => s.read_account_key,
        Kind::Address => s.read_address,
        Kind::PaymentRequest => s.read_payment_request,
        Kind::SilentAddress => s.read_silent_address,
        Kind::Message => s.read_message,
        Kind::Gpg => s.read_gpg,
        Kind::File => s.read_file,
        Kind::Labels => s.read_labels,
        Kind::Invoice => s.read_invoice,
        Kind::Web => s.read_web,
        Kind::Kef => s.read_kef,
        Kind::Text => s.read_text,
        Kind::Unreadable => s.read_unreadable,
    }
}

/// A way over's button label.
pub fn way(way: &Way, s: &'static Strings) -> Text {
    match way {
        Way::Key => Text::of(s.read_go_key),
        Way::Share => Text::of(s.read_go_share),
        Way::Sweep => Text::of(s.catalog_sweep_key),
        Way::Lightning => Text::of(s.read_go_lightning),
        Way::AddTo(v) => Text::fill(s.read_go_vault, &[v]),
        Way::Unlock(_, v) => Text::fill(s.read_go_unlock, &[v]),
        Way::MakeVault => Text::of(s.read_go_make_vault),
        Way::Sign => Text::of(s.read_go_sign),
        Way::Collect => Text::of(s.read_go_collect),
        Way::Decode | Way::Invoice => Text::of(s.read_go_decode),
        Way::Wallet => Text::of(s.read_go_wallet),
        Way::Restore => Text::of(s.read_go_restore),
        Way::Check => Text::of(s.read_go_check),
        Way::SignMessage => Text::of(s.read_go_message),
        Way::Note => Text::of(s.read_go_note),
        Way::Keep => Text::of(s.read_keep),
        Way::UseKey => Text::of(s.read_go_use_key),
        Way::RestoreGpg => Text::of(s.gpg_restore_files_action),
        Way::Open => Text::of(s.kef_open),
        Way::NotEncrypted => Text::of(s.kef_not_encrypted),
    }
}

/// A line of fact on the card.
pub fn fact(fact: &Fact, s: &'static Strings) -> Text {
    match fact {
        Fact::Share { index, id, needed } => Text::fill(s.read_share_fact, &[index, id, needed]),
        Fact::Account {
            master,
            path: Some(path),
        } => Text::fill(s.read_account_fact, &[master, path]),
        Fact::Account { master, path: None } => master.clone(),
    }
}

/// The line under a QR view's title: what the codes are.
pub fn made(made: faraday_qr::send::Made, s: &'static Strings) -> Text {
    use faraday_qr::send::Made;
    let n = |k: usize| Text::num(k as u64);
    let letter = |t: char| faraday_text::text!("{t}");
    let what = |file: bool| {
        if file {
            s.of_file_ur_bytes
        } else {
            s.qr_ur_bytes_name
        }
    };
    match made {
        Made::UrPsbtOne => Text::of(s.of_ur_crypto_psbt_one),
        Made::UrPsbtFrames(k) => Text::fill(s.of_ur_crypto_psbt_frames, &[&n(k)]),
        Made::TextOne => Text::of(s.of_text_one_code),
        Made::KeyOne => Text::of(s.of_key_one_code),
        Made::UrAccount => Text::of(s.of_ur_crypto_account),
        Made::UrBytesOne { file } => Text::fill(s.ur_bytes_frames_one, &[what(file)]),
        Made::UrBytesFrames { file, frames } => {
            Text::fill(s.ur_bytes_frames_frames, &[what(file), &n(frames)])
        }
        Made::BbqrOne(t) => Text::fill(s.bbqr_frames_bbqr_one, &[&letter(t)]),
        Made::BbqrFrames(t, k) => Text::fill(s.bbqr_frames_bbqr_frames, &[&letter(t), &n(k)]),
        Made::PartsOne => Text::of(s.parts_frames_text_one),
        Made::PartsNumbered(k) => Text::fill(s.parts_frames_numbered, &[&n(k)]),
    }
}

/// Why the sender made no codes, as the sheet says it.
pub(crate) fn cannot(fault: crate::qr::Fault, s: &'static Strings) -> &'static str {
    use crate::qr::{Enveloped as E, Fault};
    match fault {
        Fault::TooLargeForBbqr => s.bbqr_frames_too_large,
        Fault::Code => s.qr_send_code_failed,
        Fault::Envelope(e) => match e {
            E::Size => s.envelope_size,
            E::Kind => s.envelope_kind,
            E::Name => s.envelope_name,
            E::TooLarge => s.envelope_too_large,
            E::NotEnvelope => s.envelope_not,
            E::NoName => s.envelope_no_name,
            E::NoKind => s.envelope_no_kind,
            E::NoData => s.envelope_no_data,
            E::NotBase64 => s.envelope_not_base64,
            E::Mismatch => s.envelope_mismatch,
        },
    }
}

/// A public code as a picture: its file's name, the title over the lines and the lines under the
/// code. The words a file holds are its content, made where the file is made.
pub(crate) struct Picture {
    pub(crate) name: Text,
    pub(crate) title: Text,
    pub(crate) lines: Vec<Text>,
}

/// A wallet's descriptor code as a picture (`main`'s `code_view` of `Code::Descriptor`):
/// `{stem}-descriptor.png`, titled as the sheet is, with the wallet's shape (its network beside
/// it off Mainnet), its keys' fingerprints, the checksum and that it is public. Not for a silent
/// payments wallet, whose descriptor is its address: its caller offers none.
pub(crate) fn descriptor_picture(w: &WalletView, s: &'static Strings) -> Picture {
    let mut shape = kind_line(&w.policy, s);
    if !w.network.is_mainnet() {
        shape.push_str(" · ");
        shape.push_str(w.network.name());
    }
    let mut lines = vec![shape];
    let fps: Vec<Text> = w
        .policy
        .keys()
        .iter()
        .filter_map(|k| k.fingerprint())
        .map(|fp| faraday_organisms::fp_text(fp.0))
        .collect();
    if !fps.is_empty() {
        let word = if fps.len() == 1 {
            s.wallet_label_key
        } else {
            s.wallet_label_keys
        };
        let mut line = Text::of(word);
        for (n, fp) in fps.iter().enumerate() {
            line.push_str(if n == 0 { " " } else { " · " });
            line.push_str(fp.as_str());
        }
        lines.push(line);
    }
    lines.push(Text::fill(s.code_view_descriptor, &[w.policy.checksum()]));
    lines.push(Text::of(s.code_view_public_watch));
    let stem: Text = w
        .name
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    Picture {
        name: Text::fill("{}-descriptor.png", &[stem.as_str()]),
        title: Text::fill(s.code_view_wallet_descriptor, &[w.name.as_str()]),
        lines,
    }
}

/// A Lightning node id's code as a picture (`docs/QR.md` §7.1): `lightning-{first 8 hex}.png`,
/// titled "Lightning node id", with the node's kind and that it is public.
pub(crate) fn node_picture(kind: NodeKind, id: &str, s: &'static Strings) -> Picture {
    let fp = |fp: [u8; 4]| faraday_organisms::fp_text(fp);
    let kind_line = match kind {
        NodeKind::Ldk(k) => Text::fill(s.lightning_ldk_node, &[fp(k).as_str()]),
        NodeKind::CoreLightningKey(k) => Text::fill(s.lightning_cln_node, &[fp(k).as_str()]),
        NodeKind::CoreLightning => Text::of(s.code_view_node_cln),
        NodeKind::Lnd => Text::of(s.code_view_node_lnd),
    };
    Picture {
        name: Text::fill("lightning-{}.png", &[id.get(..8).unwrap_or(id)]),
        title: Text::of(s.code_view_node_id),
        lines: vec![kind_line, Text::of(s.code_view_public_node)],
    }
}

/// A silent payments address's code as a picture: `silent-{fp}.png`, titled as the sheet is.
pub(crate) fn silent_picture(fp: [u8; 4], s: &'static Strings) -> Picture {
    let fp = faraday_organisms::fp_text(fp);
    Picture {
        name: Text::fill("silent-{}.png", &[fp.as_str()]),
        title: Text::fill(s.silent_silent_payment, &[fp.as_str()]),
        lines: Vec::new(),
    }
}

/// A silent payments record's code as a picture (`main`'s `silent-{fp}-record`): titled as the
/// sheet is, with the key it is of and that it is public.
pub(crate) fn silent_record_picture(fp: [u8; 4], s: &'static Strings) -> Picture {
    let fp = faraday_organisms::fp_text(fp);
    Picture {
        name: Text::fill("silent-{}-record.png", &[fp.as_str()]),
        title: Text::of(s.silent_silent_payments_record),
        lines: vec![
            Text::fill(s.silent_silent_payment, &[fp.as_str()]),
            Text::of(s.silent_public_watch),
        ],
    }
}
