//! The words the visit's screens say, worked out from what the state holds (the page names no
//! string).

use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Show, View, Worded};
use faraday_port::Failure;
use faraday_port::values::Medium;
use faraday_strings::Strings;
use faraday_text::{Text, text};

use crate::state::{Logged, Why};
use crate::ticks::Unread;

/// A card's words say "card or stick"; a stick's and the desktop's say "stick".
fn card(medium: Medium) -> bool {
    medium == Medium::SdCard
}

/// The medium mid-sentence: "stick".
pub(crate) fn noun(s: &Strings, m: Medium) -> &'static str {
    if card(m) {
        s.medium_card_or_stick_inline
    } else {
        s.medium_stick_inline
    }
}

/// "On the stick".
pub(crate) fn on_box(s: &Strings, m: Medium) -> &'static str {
    if card(m) {
        s.medium_on_box_card_or_stick
    } else {
        s.medium_on_box_stick
    }
}

/// "on the stick".
pub(crate) fn on_the(s: &Strings, m: Medium) -> &'static str {
    if card(m) {
        s.medium_on_the_card_or_stick
    } else {
        s.medium_on_the_stick
    }
}

/// "for the stick".
pub(crate) fn for_the(s: &Strings, m: Medium) -> &'static str {
    if card(m) {
        s.medium_for_the_card_or_stick_inline
    } else {
        s.medium_for_the_stick_inline
    }
}

/// "a stick", mid-sentence.
pub(crate) fn a(s: &Strings, m: Medium) -> &'static str {
    if card(m) {
        s.medium_a_card_or_stick_inline
    } else {
        s.medium_a_stick_inline
    }
}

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
                Some(Text::fill(s.stick_wipe_the_was, &[noun(s, *pulled)])),
            ),
            false,
        ),
        Logged::StoppedFailed(percent, failure) => (
            stopped(s, *percent, Some(failure_text(show, failure))),
            false,
        ),
        Logged::Renamed(from, to) => (Text::fill(s.rename_done, &[from, to]), true),
        Logged::RenameTaken(to) => (
            Text::fill(s.rename_taken_on_medium, &[to, noun(s, m)]),
            false,
        ),
        Logged::RenameSameVault(to) => (Text::fill(s.rename_same_vault, &[to, noun(s, m)]), false),
        Logged::StickNamed(label) => (
            Text::fill(s.stick_name_done, &[noun(s, m), label.as_str()]),
            true,
        ),
        Logged::StickUnnamed => (Text::fill(s.stick_name_removed, &[noun(s, m)]), true),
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
    let stays = Text::fill(s.storage_event_it_still, &[for_the(s, m)]);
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

/// "From the stick".
pub(crate) fn from_box(s: &Strings, m: Medium) -> &'static str {
    if card(m) {
        s.medium_from_the_card_or_stick
    } else {
        s.medium_from_the_stick
    }
}

/// "On this stick".
pub(crate) fn on_this(s: &Strings, m: Medium) -> &'static str {
    if card(m) {
        s.medium_on_this_card_or_stick
    } else {
        s.medium_on_this_stick
    }
}

/// "sticks", mid-sentence.
pub(crate) fn sticks(s: &Strings, m: Medium) -> &'static str {
    if card(m) {
        s.medium_cards_or_sticks_inline
    } else {
        s.medium_sticks_inline
    }
}

/// "Remove the stick to keep working": a stick is in while the session holds what a lock would
/// lose, so keys and secrets wait for it to go (06 §4.4). It goes when the stick is pulled, or at
/// a lock that starts a new process (the device); where the scope survives the lock (Demo, a failed
/// keep) it stays while the stick is in, as the stick visit refuses the stick then too. The frame shows it as a warning that stays, never over a sheet; `None` otherwise.
#[must_use]
pub fn in_the_way(view: &View<'_>, show: &Show<'_>) -> Option<Text> {
    let s = show.strings();
    view.facts
        .asks_stick_out()
        .then(|| Text::fill(s.notices_remove_medium, &[noun(s, view.facts.medium)]))
}
