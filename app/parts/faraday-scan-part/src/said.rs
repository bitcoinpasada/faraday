//! The words for what the scan part says of a code, one for the scanner sheet and for a picture read
//! from a stick (`main`'s `scan_refusal`, `registry_text`, `envelope_text`, `part_note`,
//! `Kind::label`).

use faraday_qr::bbqr::{Error as Bbqr, Malformed};
use faraday_qr::registry;
use faraday_qr::specter::Fault;
use faraday_qr::{Refusal, envelope};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::{Kind, Note, Pasted, Progress, Receive, Which, Why};

/// The line under the picture for what the scan part last said.
pub fn note(note: &Note, s: &'static Strings) -> Text {
    match note {
        Note::Progress(p) => progress(p, s),
        Note::NewUr => Text::of(s.ur_feed_new_qr),
        Note::Refused(why) => why_text(why, s),
        Note::TooFine => Text::of(s.storage_event_too_fine),
        Note::NothingToPaste => Text::of(s.pasted_nothing),
        Note::Receive(line) => receive(line, s),
    }
}

/// What Transfer's Receive says of the file it took (`main`'s `transfer_saving`, `transfer_saved`).
pub fn receive(line: &Receive, s: &'static Strings) -> Text {
    match line {
        Receive::Saving(name) => Text::fill(s.transfer_saving, &[name.as_str()]),
        Receive::Saved(path) => Text::fill(s.transfer_saved, &[path.as_str()]),
        Receive::SavedSecret(path) => Text::fill(s.transfer_saved_secret, &[path.as_str()]),
        Receive::NotSaved(why) => {
            let reason = match faraday_kernel::failure_words(why, s) {
                faraday_kernel::Line::Fixed(t) => Text::of(t),
                faraday_kernel::Line::Filled(t) => t,
            };
            Text::fill(s.transfer_not_saved, &[reason.as_str()])
        }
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
        Why::NotLoaded(why) => Text::fill(s.read_not_loaded, &[why.as_str()]),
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
