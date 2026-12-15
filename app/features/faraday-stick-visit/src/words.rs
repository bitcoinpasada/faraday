//! The words the visit's screens say, worked out from what the state holds (the page names no
//! string).

use faraday_kernel::medium::Words;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Show, View, Worded};
use faraday_port::Failure;
use faraday_port::values::Medium;
use faraday_strings::Strings;
use faraday_text::{Text, text};

use crate::state::{Logged, Why};
use crate::ticks::Unread;

/// What a file of this kind is called.
pub(crate) fn kind_name(s: &Strings, kind: FileKind) -> &'static str {
    match kind {
        FileKind::Psbt => s.stick_visit_kind_psbt,
        FileKind::Wallet => s.kind_name_wallet_descriptor,
        FileKind::SecretWallet => s.kind_name_secret_wallet,
        FileKind::Transaction => s.kind_name_finished,
        FileKind::Sheet => s.kind_name_print_sheet,
        FileKind::Message => s.kind_name_signed_message,
        FileKind::Key => s.kind_name_account_xpub,
        FileKind::KeyWithSecret => s.kind_name_secret_key,
        FileKind::Words => s.kind_name_seed_words,
        FileKind::Share => s.kind_name_split_share,
        FileKind::Vault => s.kind_name_vault_locked,
        FileKind::Entries => s.kind_name_vault_entries,
        FileKind::Kdbx => s.kind_name_keepass_database,
        FileKind::KdbxOther => s.kind_name_keepass_file,
        FileKind::Pdf => s.kind_name_pdf_to_print,
        FileKind::EfiImage => s.kind_name_efi_image,
        FileKind::SeedPart => s.kind_name_seed_part,
        FileKind::KeyLine => s.kind_name_key_line,
        FileKind::Text => s.kind_name_text,
        FileKind::Gpg => s.kind_name_gpg,
        FileKind::CoreWallet => s.kind_name_sqlite,
        FileKind::KruxCode => s.kind_name_krux_code,
        FileKind::Other => s.kind_name_file,
    }
}

/// A size as Faraday writes one: decimal units, one decimal from KB up.
pub(crate) fn size_text(s: &Strings, bytes: u64) -> Text {
    let one = |n: f64| text!("{:.1}", n);
    if bytes >= 1_000_000_000 {
        Text::fill(s.kind_line_gb, &[&one(bytes as f64 / 1e9)])
    } else if bytes >= 1_000_000 {
        Text::fill(s.kind_line_mb, &[&one(bytes as f64 / 1e6)])
    } else if bytes >= 1000 {
        Text::fill(s.kind_line_kb, &[&one(bytes as f64 / 1e3)])
    } else {
        Text::fill(s.stick_visit_size_bytes, &[&text!("{bytes}")])
    }
}

/// What a visit calls a stick file by its extension; a vault by its contents too.
pub(crate) fn stick_kind(s: &Strings, name: &str, vault: bool) -> &'static str {
    if vault {
        return s.stick_kind_vault;
    }
    let lower = Text::ascii_lowercase(name);
    match lower.rsplit('.').next().unwrap_or("") {
        "psbt" => s.stick_kind_psbt,
        "txt" | "json" | "descriptor" => s.stick_kind_text,
        "txn" => s.stick_kind_transaction,
        "faraday-sheet" => s.stick_kind_print_sheet,
        "kdbx" => s.stick_kind_vault,
        "efi" => s.stick_kind_efi_image,
        "png" => s.stick_kind_qr_codes,
        _ => s.stick_kind_file,
    }
}

/// Why a stick file is not read.
pub(crate) fn unread(s: &Strings, why: Unread) -> &'static str {
    match why {
        Unread::TooLarge => s.visit_file_too_large,
        Unread::MemoryUnknown => s.visit_file_memory_unknown,
    }
}

/// Why a read or a write failed.
pub(crate) fn why(s: &Strings, why: Why) -> &'static str {
    match why {
        Why::NoRoom => s.stick_visit_why_no_room,
        Why::ReadOnly => s.stick_visit_why_read_only,
        Why::TooLarge => s.stick_visit_why_too_large,
        Why::Gone => s.stick_visit_why_gone,
        Why::Other => s.stick_visit_why_other,
    }
}

/// One line of the log, and whether it is good news.
pub(crate) fn logged(show: &Show<'_>, m: Medium, line: &Logged) -> (Text, bool) {
    let s = show.strings();
    match line {
        Logged::NotCopied(name) => (Text::fill(s.storage_event_seed_not_copied, &[name]), true),
        Logged::NoCode(name) => (Text::fill(s.qr_read_copied_no_qr, &[name]), true),
        Logged::SeedQr(name, got) => (
            Text::fill(
                s.qr_read_a_seedqr_copied,
                &[name.as_str(), got.as_str(), Words::of(s, m).noun()],
            ),
            true,
        ),
        Logged::ReadInto(name, got) => (Text::fill(s.qr_read_read_into_files, &[name, got]), true),
        Logged::Part(name, p) => (
            text!("{}: {}", name.as_str(), progress(s, p).as_str()),
            true,
        ),
        Logged::Left(name) => (Text::fill(s.qr_read_text_left, &[name]), true),
        Logged::NotRead(name, w) => (text!("{}: {}", name.as_str(), why(s, *w)), false),
        Logged::KeptAs(name, kept) => (Text::fill(s.storage_event_kept_as, &[name, kept]), true),
        Logged::Wrote { name, wrote_as } => (
            if wrote_as == name {
                Text::fill(s.storage_event_wrote_read, &[name])
            } else {
                Text::fill(s.storage_event_wrote, &[name, wrote_as])
            },
            true,
        ),
        Logged::NotWritten(name, w) => (not_written(s, m, name, why(s, *w)), false),
        Logged::Given(name) => (not_written(s, m, name, s.visit_taken_name_taken), false),
        Logged::Deleted(name) => (Text::fill(s.stick_wipe_deleted, &[name]), true),
        Logged::NameOnly(name) => (Text::fill(s.stick_wipe_name_only, &[name]), true),
        Logged::NotDeleted(name, failure) => (
            Text::fill(
                s.stick_wipe_not_deleted,
                &[name, failure_text(show, failure).as_str()],
            ),
            false,
        ),
        Logged::FreeZeroed(label) => (Text::fill(s.stick_wipe_free_space, &[label]), true),
        Logged::PartitionZeroed(label) => {
            (Text::fill(s.stick_wipe_s_partition_zeroed, &[label]), true)
        }
        Logged::PartitionPasses(label, passes) => (
            Text::fill(
                s.stick_wipe_s_partition,
                &[label, Text::num(u64::from(*passes)).as_str()],
            ),
            true,
        ),
        Logged::Stopped(percent) => (stopped(s, *percent, None), false),
        Logged::StoppedPulled(percent, pulled) => (
            stopped(
                s,
                *percent,
                Some(Text::fill(
                    s.stick_wipe_the_was,
                    &[Words::of(s, *pulled).noun()],
                )),
            ),
            false,
        ),
        Logged::StoppedFailed(percent, failure) => (
            stopped(s, *percent, Some(failure_text(show, failure))),
            false,
        ),
        Logged::Renamed(from, to) => (Text::fill(s.rename_done, &[from, to]), true),
        Logged::RenameTaken(to) => (
            Text::fill(s.rename_taken_on_medium, &[to, Words::of(s, m).noun()]),
            false,
        ),
        Logged::RenameSameVault(to) => (
            Text::fill(s.rename_same_vault, &[to, Words::of(s, m).noun()]),
            false,
        ),
        Logged::StickNamed(label) => (
            Text::fill(s.stick_name_done, &[Words::of(s, m).noun(), label.as_str()]),
            true,
        ),
        Logged::StickUnnamed => (
            Text::fill(s.stick_name_removed, &[Words::of(s, m).noun()]),
            true,
        ),
        Logged::StickNameInvalid => (
            Text::fill(s.stick_name_not_done, &[s.stick_name_character]),
            false,
        ),
        Logged::StickNotNamed(failure) => (
            Text::fill(
                s.stick_name_not_done,
                &[failure_text(show, failure).as_str()],
            ),
            false,
        ),
        Logged::NotRenamed(from, failure) => (
            Text::fill(
                s.rename_not_done,
                &[from, failure_text(show, failure).as_str()],
            ),
            false,
        ),
    }
}

/// A failure in the kernel's words.
pub(crate) fn failure_text(show: &Show<'_>, failure: &Failure) -> Text {
    match failure.words(show) {
        Line::Fixed(t) => Text::of(t),
        Line::Filled(t) => t,
    }
}

/// "Stopped at 40%", with why when it is known.
fn stopped(s: &Strings, percent: u32, why: Option<Text>) -> Text {
    let percent = Text::num(u64::from(percent));
    match why {
        None => Text::fill(s.stick_wipe_stopped_percent, &[percent.as_str()]),
        Some(why) => Text::fill(s.stick_wipe_stopped, &[percent.as_str(), why.as_str()]),
    }
}

fn not_written(s: &Strings, m: Medium, name: &str, reason: &str) -> Text {
    let stays = Text::fill(s.storage_event_it_still, &[Words::of(s, m).for_the()]);
    Text::fill(s.storage_event_not_written, &[name, reason, &stays])
}

/// The time of day, `14:02`, of Unix seconds moved by the zone in minutes east.
pub(crate) fn time_of_day(unix: u64, zone_min: i16) -> Text {
    let local = i64::try_from(unix)
        .unwrap_or(i64::MAX)
        .saturating_add(i64::from(zone_min) * 60)
        .rem_euclid(86_400);
    text!("{:02}:{:02}", local / 3600, local % 3600 / 60)
}

/// "Remove the stick to keep working": a stick is in while the session holds what a lock would
/// lose, or while the shown page may take a secret (`private`, its `typing()` declaration), so
/// keys and secrets wait for it to go (06 §4.4). It is the one refusal of the stick a page shows:
/// a page that takes no entry with a stick in words nothing of its own. It goes when the stick is
/// pulled, or at a lock that starts a new process (the device); where the scope survives the lock
/// (Demo, a failed keep) it stays while the stick is in, as the stick visit refuses the stick then
/// too. The frame shows it as a warning that stays, never over a sheet; `None` otherwise.
#[must_use]
pub fn in_the_way(view: &View<'_>, show: &Show<'_>, private: bool) -> Option<Text> {
    let s = show.strings();
    view.facts.asks_stick_out_of(private).then(|| {
        Text::fill(
            s.notices_remove_medium,
            &[Words::of(s, view.facts.medium).noun()],
        )
    })
}

/// "UR: 2 of 9 · missing 1, 4, …": which transfer a picture's part is of, how far it is, and the
/// first eight parts missing, as the scanner says it.
fn progress(s: &Strings, p: &faraday_scan_part::Progress) -> Text {
    use faraday_scan_part::Which;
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
        list.push_str(&text!("{}", m));
    }
    let more = if p.missing.len() > 8 { ", …" } else { "" };
    Text::fill(
        s.part_note_of_missing,
        &[
            what,
            text!("{}", p.have).as_str(),
            text!("{}", p.total).as_str(),
            list.as_str(),
            more,
        ],
    )
}
