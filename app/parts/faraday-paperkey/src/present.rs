//! What a card of a restore shows, as blocks: the public key's facts and line 1 of its paperkey,
//! the lines checked and the one being typed, and why one was not taken. The presses are the
//! owner's.

use faraday_keys::vault::VaultId;
use faraday_organisms::content::Block;
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, KeyFn, Offered, Shown, Style, Typing,
};
use faraday_pgp::{fingerprint_text, utc_date};
use faraday_port::Text;
use faraday_port::event::Typed;
use faraday_present::Pressed;
use faraday_strings::Strings;

use crate::{Fault, Live, RestoreFrom};

/// The owner's presses of the lines being typed, each as offered now.
pub struct Presses<A> {
    /// The line's box: typing goes to it.
    pub line: Offered<A>,
    /// A press on the line's words.
    pub at: fn(faraday_text_field::Press) -> A,
    /// A key typed in the line.
    pub key: fn(Typed) -> A,
    /// **Next line**: the line typed so far ends.
    pub next: Offered<A>,
    /// **Type line n again**, the last line checked.
    pub again: Offered<A>,
    /// **Scan the paperkey**.
    pub scan: Offered<A>,
}

/// A Unix time as the person's zone reads it (`zone_min`: minutes east of UTC, none until one is
/// chosen), for `utc_date` to print (`main`'s `local_secs`).
#[must_use]
pub fn local_secs(unix: u64, zone_min: Option<i16>) -> u64 {
    let at = i64::try_from(unix)
        .unwrap_or(i64::MAX)
        .saturating_add(i64::from(zone_min.unwrap_or(0)) * 60);
    u64::try_from(at).unwrap_or(0)
}

/// What a fault says (`docs/GPG-PAPERKEY.md` §4.4), the vault's name looked up in `names`.
#[must_use]
pub fn fault_text(s: &Strings, f: &Fault, names: &[(VaultId, Text)]) -> Text {
    let num = |n: u32| Text::num(u64::from(n));
    let name_of = |id: &VaultId| {
        names
            .iter()
            .find(|(v, _)| v == id)
            .map_or("", |(_, n)| n.as_str())
    };
    match f {
        Fault::NotPublic => Text::of(s.gpg_restore_not_public),
        Fault::FileGone => Text::of(s.gpg_file_gone),
        Fault::Algorithm(a) => Text::fill(s.gpg_restore_algorithm, &[a]),
        Fault::Version(v) => Text::fill(s.gpg_restore_version, &[&num(u32::from(*v))]),
        Fault::Shape => Text::of(s.gpg_restore_shape),
        Fault::NoUserId => Text::of(s.gpg_restore_no_user_id),
        Fault::Format(v) => Text::fill(s.gpg_restore_format, &[&num(u32::from(*v))]),
        Fault::OtherKey(fp) => Text::fill(s.gpg_restore_other_key, &[&fingerprint_text(fp)]),
        Fault::OtherSubkey(fp) => Text::fill(s.gpg_restore_other_subkey, &[&fingerprint_text(fp)]),
        Fault::Count(n) => Text::fill(s.gpg_restore_count, &[&Text::num(*n as u64)]),
        Fault::Protected => Text::of(s.gpg_restore_protected),
        Fault::CrcAll => Text::of(s.gpg_restore_crc_all),
        Fault::Unreadable => Text::of(s.gpg_restore_unreadable),
        Fault::Mismatch => Text::of(s.gpg_restore_mismatch),
        Fault::NotOurs => Text::of(s.gpg_restore_not_ours),
        Fault::Chars => Text::of(s.gpg_restore_chars),
        Fault::Number { line, typed } => {
            Text::fill(s.gpg_restore_number, &[&num(*line), &num(*typed)])
        }
        Fault::Crc(n) => Text::fill(s.gpg_restore_crc, &[&num(*n)]),
        Fault::NotPaperkey => Text::of(s.gpg_restore_not_paperkey),
        Fault::CrcMissing => Text::of(s.gpg_restore_crc_missing),
        Fault::After(n) => Text::fill(s.gpg_restore_after, &[&num(*n)]),
        Fault::InVault(id) => Text::fill(s.vault_holds_key, &[name_of(id)]),
        Fault::NoVault => Text::of(s.secrets_no_vault_open),
        Fault::NotKept(why, id) => {
            faraday_present::vault_put::put_words(s, *why, Some(&Text::of(name_of(id))))
        }
        Fault::NoName => Text::of(s.gpg_a_key_needs_a_name),
        Fault::NoRandomness => Text::of(s.no_randomness),
        Fault::RemoveFirst => Text::of(s.gpg_restore_remove_first),
    }
}

fn fact<'s, A>(label: &'static str, value: Text, mono: bool) -> Block<'s, A> {
    Block::Fact {
        label: Shown::plain(label),
        value: Shown::made(value),
        mono,
    }
}

fn caution<'s>(text: Text) -> CautionModel<'s> {
    CautionModel {
        text: Shown::made(text),
        size: CautionSize::Body,
    }
}

/// What the certificate chosen states (`docs/GPG-PAPERKEY.md` §4.2): its user ID, its
/// fingerprints, when it is valid, a revocation by the key, and line 1 of its paperkey, as the
/// person finds it on the sheet.
#[must_use]
pub fn head_blocks<'s, A>(from: &RestoreFrom, zone: Option<i16>, s: &Strings) -> Vec<Block<'s, A>> {
    let date = |t: u64| utc_date(local_secs(t, zone));
    let made = date(u64::from(from.created));
    let valid = if from.expiry == 0 {
        Text::fill(s.vault_gpg_no_expiry, &[&made])
    } else {
        let ends = date(u64::from(from.created) + u64::from(from.expiry));
        Text::fill(s.vault_gpg_validity, &[&made, &ends])
    };
    let mut blocks = vec![
        fact(s.vault_user_id, from.user_id.duplicate(), false),
        fact(s.vault_fingerprint, from.fingerprint_text(), true),
        fact(s.vault_signing_subkey, fingerprint_text(&from.subkey), true),
        fact(s.vault_valid, valid, false),
    ];
    if let Some(t) = from.revoked {
        blocks.push(Block::Lost(caution(Text::fill(
            s.vault_revoked_date,
            &[&date(u64::from(t))],
        ))));
    }
    blocks.push(fact(s.gpg_restore_line_one, from.line_one(), true));
    blocks
}

/// The lines checked, line 1 with the fingerprint it names, and **Type line n again** for the
/// last of them; while one is left, the line being typed with its number, why it was not taken,
/// **Next line** and, until a line is checked, **Scan the paperkey**. `names` gives each open
/// vault's name for what a fault says; `focused`, that typing goes to the line.
#[must_use]
pub fn line_blocks<'s, A: Pressed>(
    live: &'s Live,
    presses: Presses<A>,
    names: &[(VaultId, Text)],
    focused: bool,
    s: &Strings,
) -> Vec<Block<'s, A>> {
    let button = |label: Shown<'s>, style, offered| ButtonModel {
        label,
        style,
        offered,
        chosen: false,
        icon: None,
    };
    let mut blocks = Vec::new();
    let checked = live.checked();
    for k in 1..=checked {
        let line = Text::fill(s.gpg_restore_checked, &[&Text::num(k as u64)]);
        blocks.push(Block::Good(caution(line)));
        if k == 1
            && let Some(fp) = &live.named
        {
            blocks.push(fact(s.vault_fingerprint, fp.duplicate(), true));
        }
    }
    if checked > 0 {
        let again = Text::fill(s.gpg_restore_again, &[&Text::num(checked as u64)]);
        blocks.push(Block::Buttons(vec![button(
            Shown::made(again),
            Style::Text,
            presses.again,
        )]));
    }
    if live.complete() {
        return blocks;
    }
    let next = Text::num(u64::from(live.next()));
    let label = match live.lines() {
        Some(n) => Text::fill(s.gpg_restore_line_of, &[&next, &Text::num(n as u64)]),
        None => Text::fill(s.gpg_restore_line, &[&next]),
    };
    let mut line = faraday_present::text_field_model(
        &live.typed.read(0),
        Some(Shown::made(label)),
        focused,
        presses.line,
        presses.at,
        KeyFn::new(Typing::Private, presses.key),
    );
    line.error = live
        .error
        .as_ref()
        .map(|f| Shown::made(fault_text(s, f, names)));
    blocks.push(Block::Field(line));
    let mut buttons = vec![button(
        Shown::plain(s.gpg_restore_next),
        Style::Tonal,
        presses.next,
    )];
    // A paperkey's code fills every line, so it is offered while none is checked yet.
    if checked == 0 {
        buttons.push(button(
            Shown::plain(s.gpg_restore_scan_paperkey),
            Style::Outlined,
            presses.scan,
        ));
    }
    blocks.push(Block::Buttons(buttons));
    blocks
}
