//! The board's lines of words: a list chip's count, a form's name on a chip and what was written
//! in its place, the sheet's line over a drop that let a place see the balance, the line naming
//! where the description is short, and the software's name.

use faraday_bip::policy::{Template, WalletPolicy};
use faraday_forms::Form as KeyForm;
use faraday_plan::{Answers, At, Medium, Shape, Spot, What, Writing, Written, form, software};
use faraday_port::values::Medium as Removable;
use faraday_strings::EN;
use faraday_text::Text;

/// "2 places", "1 place", or nothing.
pub fn count_text(n: usize) -> Text {
    match n {
        0 => Text::new(),
        1 => Text::of(EN.board_one_place),
        n => Text::fill(EN.board_places, &[Text::num(n as u64).as_str()]),
    }
}

/// A form's name on a chip, or `None` where the zone has no other form to tell it from.
pub fn form_label(w: What, software: &str) -> Option<Text> {
    Some(match w {
        What::Written(c) => Text::of(written_label(c)?),
        What::PassphraseFile(_) => Text::of(EN.board_passphrase_file),
        What::WalletFile(f) | What::ShareFile(_, f) if f == form::TEXT => {
            Text::of(EN.board_text_file)
        }
        What::WalletFile(_) | What::ShareFile(..) => Text::of(EN.board_qr_picture),
        What::SoftwareFile => Text::fill(EN.board_software_file, &[software]),
        _ => return None,
    })
}

/// "Written as: Text file" where the plan marks an item at `at` as written as the text file in
/// the picture's place; else nothing.
pub fn written_as(a: &Answers, at: At) -> Text {
    if a.written_on(at) {
        Text::fill(EN.board_written_as, &[EN.board_text_file])
    } else {
        Text::new()
    }
}

/// A copy's name on a chip: a seed's words, SeedQR or file, a codex32 string's forms, a Krux
/// code on a stick or drawn on paper. A Seed XOR part and a SLIP-39 share have none: they are
/// the only form in their zone.
fn written_label(c: Written) -> Option<&'static str> {
    match c.form {
        KeyForm::Words => match (c.writing, c.medium) {
            (Writing::Words, Medium::Paper) => Some(EN.board_words),
            (Writing::SeedQr, Medium::Paper) => Some(EN.board_seedqr),
            (Writing::Words, Medium::File) => Some(EN.board_words_file),
            (Writing::SeedQr, Medium::File) => Some(EN.board_seedqr_file),
            _ => None,
        },
        KeyForm::Codex32 => match (c.writing, c.medium) {
            (Writing::Codex32String, Medium::Paper) => Some(EN.codex32_string),
            (Writing::Codex32Qr, Medium::Paper) => Some(EN.codex32_codex32qr),
            (Writing::Codex32String, Medium::File) => Some(EN.board_text_file),
            (Writing::Codex32Qr, Medium::File) => Some(EN.board_qr_picture),
            _ => None,
        },
        KeyForm::Krux => Some(EN.board_kef_code),
        KeyForm::Electrum => match (c.writing, c.medium) {
            (Writing::Words, Medium::Paper) => Some(EN.board_words),
            _ => None,
        },
        KeyForm::Xor | KeyForm::Slip39 | KeyForm::Xprv | KeyForm::HexSeed => None,
    }
}

/// The shares `js` as a one-based list: "1, 2".
fn numbered(js: &[usize]) -> Text {
    let items: Vec<Text> = js
        .iter()
        .map(|j| Text::of(Text::num((j + 1) as u64).as_str()))
        .collect();
    Text::joined(&items, ", ")
}

/// The line on the sheet over a drop that let a place see the balance: what kept there, `held`,
/// makes the description. The whole description, else the shares there; a seed kept beside a
/// share is not part of it, since Restore does not put the two together.
pub fn sees_line(held: &[What]) -> Text {
    let whole = held.iter().any(|w| {
        matches!(
            w,
            What::Sheet | What::Wallet | What::WalletFile(_) | What::SoftwareFile
        )
    });
    if whole {
        return Text::of(EN.board_sees_whole);
    }
    let mut shares: Vec<usize> = held
        .iter()
        .filter_map(|w| match w {
            What::Share(j) | What::ShareFile(j, _) => Some(*j),
            _ => None,
        })
        .collect();
    shares.sort_unstable();
    shares.dedup();
    let what = match shares.as_slice() {
        [] => return Text::of(EN.board_sees_whole),
        [j] => Text::fill(EN.board_sees_share, &[Text::num((j + 1) as u64).as_str()]),
        [rest @ .., last] => Text::fill(
            EN.board_sees_shares,
            &[
                numbered(rest).as_str(),
                Text::num((last + 1) as u64).as_str(),
            ],
        ),
    };
    if shares.len() == 1 {
        Text::fill(EN.board_sees_alone, &[what.as_str()])
    } else {
        Text::fill(EN.board_sees_together, &[what.as_str()])
    }
}

/// "1 and 2" style join of already worded pieces: all but the last, a comma apart, then the
/// last.
pub fn joined_both(v: &[Text]) -> Text {
    match v {
        [] => Text::new(),
        [one] => one.clone(),
        [rest @ .., last] => Text::fill(
            EN.board_sees_both,
            &[Text::joined(rest, ", ").as_str(), last.as_str()],
        ),
    }
}

/// The line under the board when nothing kept puts the description back together: what is kept,
/// and what would complete it.
pub fn description_line(shape: &Shape, m: &faraday_plan::Mapped) -> Text {
    let kept = faraday_plan::shares_kept_on(shape, m);
    if kept.is_empty() {
        return Text::of(EN.board_desc_nothing);
    }
    let held: Vec<Text> = kept
        .iter()
        .map(|&(j, n)| {
            let j = Text::num((j + 1) as u64);
            match n {
                1 => Text::fill(EN.board_sees_share, &[j.as_str()]),
                2 => Text::fill(EN.board_share_twice, &[j.as_str()]),
                n => Text::fill(
                    EN.board_share_times,
                    &[j.as_str(), Text::num(n as u64).as_str()],
                ),
            }
        })
        .collect();
    let missing: Vec<usize> = (0..shape.keys)
        .filter(|j| !kept.iter().any(|(k, _)| k == j))
        .collect();
    let add = match missing.as_slice() {
        [] => {
            return Text::fill(EN.board_desc_kept_add, &[joined_both(&held).as_str()]);
        }
        [one] => Text::fill(EN.board_sees_share, &[Text::num((one + 1) as u64).as_str()]),
        [rest @ .., last] => Text::fill(
            EN.board_sees_shares,
            &[
                numbered(rest).as_str(),
                Text::num((last + 1) as u64).as_str(),
            ],
        ),
    };
    Text::fill(
        EN.board_desc_missing,
        &[joined_both(&held).as_str(), add.as_str()],
    )
}

/// The software the plan names: the first chosen, or "Watch-only software" when it is none or
/// "Not sure". The software place's title, and the name of its own file's form.
pub fn software_name(a: &Answers) -> Text {
    let rows = [
        EN.app_sparrow,
        EN.app_coldcard_keystone,
        EN.app_nunchuk,
        EN.app_bitcoin_core,
        EN.app_not_sure,
    ];
    a.software
        .iter()
        .position(|&on| on)
        .filter(|&k| k != software::NOT_SURE)
        .and_then(|k| rows.get(k))
        .map_or_else(|| Text::of(EN.board_watch_only), |s| Text::of(s))
}

/// Whether the board offers partial descriptions: `Some(None)` where the description splits; for
/// a multisig whose description does not (`multi`, `multi_a`, another internal key, two keys of
/// one seed), the line saying why; none after the lock or for any other wallet.
pub fn partials(
    policy: Option<&WalletPolicy>,
    splits: bool,
    locked: bool,
) -> Option<Option<&'static str>> {
    if locked {
        return None;
    }
    if splits {
        return Some(None);
    }
    let policy = policy?;
    let multisig = policy.silent().is_none()
        && (policy.tapscript_quorum().is_some()
            || matches!(policy.template(), Template::Multi { .. }));
    multisig.then_some(Some(if repeats_a_seed(policy) {
        EN.board_partials_one_seed
    } else {
        EN.board_partials_not_offered
    }))
}

/// Whether two of a policy's keys name one fingerprint: one seed at two of its keys, which the
/// sheets of Restore cannot tell apart from sheets of two wallets.
fn repeats_a_seed(policy: &WalletPolicy) -> bool {
    let fps: Vec<_> = policy
        .keys()
        .iter()
        .filter_map(|k| k.fingerprint())
        .collect();
    fps.iter().enumerate().any(|(i, f)| fps[..i].contains(f))
}

/// What the board calls each of its sticks: its pill's number, one numbering across every place,
/// so a stick has one name on the board, its menus and the checklist.
pub struct StickNumbers {
    /// Stick `s` of place `p`'s number: `at[p][s]`.
    at: Vec<Vec<usize>>,
    /// The software place's stick of files.
    pub files: usize,
    /// The first number after every stick of the plan: the board's empty sticks take the
    /// numbers from here, place by place.
    next: usize,
}

impl StickNumbers {
    /// Stick `s` of place `p`.
    pub fn of(&self, p: usize, s: usize) -> usize {
        self.at.get(p).and_then(|x| x.get(s)).copied().unwrap_or(0)
    }

    /// Place `p`'s empty stick `k`, the board's empty sticks `empty` by place numbered after the
    /// plan's.
    pub fn empty(&self, empty: &[usize], p: usize, k: usize) -> usize {
        self.next + empty.iter().take(p).sum::<usize>() + k
    }
}

/// What a stick is for, as the flow names it, ordered as the flow asks for them: places and
/// their vaults in order, each vault's sticks there in order, the place's sticks of files after
/// them, then the stick of files.
type StickKey = (u8, usize, usize, usize);

/// The key of stick `s` at place `p` of the map `m`: the place's only stick with a vault, or its
/// vault's first stick there, or a later one; a stick with no vault, the place's first stick of
/// files, or a later one. `None` past the place's sticks.
fn stick_key(m: &[Spot], p: usize, s: usize) -> Option<StickKey> {
    use faraday_plan::{stick_vault, sticks_at};
    let n = sticks_at(m, p);
    if s >= n {
        return None;
    }
    let vault = stick_vault(m, p, s);
    let before = (0..s).filter(|&k| stick_vault(m, p, k) == vault).count();
    Some(match vault {
        Some(v) => {
            let vault_sticks = (0..n).filter(|&k| stick_vault(m, p, k).is_some()).count();
            if vault_sticks <= 1 {
                (0, p, 0, 0)
            } else if before == 0 {
                (0, p, v + 1, 0)
            } else {
                (0, p, v + 1, before)
            }
        }
        None if before == 0 => (0, p, usize::MAX, 0),
        None => (0, p, usize::MAX, before),
    })
}

/// The number of every stick of the map `m`: from 2 in the order the flow asks for them, the
/// boot stick being 1 (a stick past the lock that the flow numbered itself is the flow's, which
/// is not built here).
pub fn stick_numbers(m: &[Spot]) -> StickNumbers {
    let places = faraday_plan::places_of(m).max(1);
    let keys: Vec<Vec<Option<StickKey>>> = (0..places)
        .map(|p| {
            (0..faraday_plan::sticks_at(m, p))
                .map(|s| stick_key(m, p, s))
                .collect()
        })
        .collect();
    let mut order: Vec<StickKey> = keys.iter().flatten().flatten().copied().collect();
    order.sort_unstable();
    let files_key: StickKey = (1, 0, 0, 0);
    if m.iter().any(|s| s.at == At::Files) {
        order.push(files_key);
    }
    let number = |k: StickKey| 2 + order.iter().position(|&x| x == k).unwrap_or(order.len());
    let at: Vec<Vec<usize>> = keys
        .iter()
        .map(|ks| ks.iter().map(|k| k.map_or(0, number)).collect())
        .collect();
    StickNumbers {
        at,
        files: number(files_key),
        next: 1 + order.len() + 1,
    }
}

/// "Stick {}", or "Card or stick {}" where the medium is a card or stick.
pub fn stick_word(medium: Removable) -> &'static str {
    match medium {
        Removable::Stick | Removable::Desktop => EN.board_stick,
        Removable::SdCard => EN.board_card_or_stick,
    }
}

/// The medium's noun mid-sentence: "stick", "card or stick".
pub fn noun(medium: Removable) -> &'static str {
    match medium {
        Removable::Stick | Removable::Desktop => EN.medium_stick_inline,
        Removable::SdCard => EN.medium_card_or_stick_inline,
    }
}
