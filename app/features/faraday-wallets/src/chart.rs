//! The wallet's chart (`main`'s `chart_edit.rs`): the changes to the notes the plan's record keeps
//! on a wallet's backup, and the passphrase the person types to be checked. A part or share of a
//! set is never marked Checked (F276), and a date is kept only with the clock checked. Writing the
//! notes into a vault's plan record is the vault's (`plan_store`), not built here.

use faraday_bip::keys::Fingerprint;
use faraday_crypto::date;
use faraday_crypto::work::Compute;
use faraday_kernel::{Clock, WalletId};
use faraday_keys::Keys;
use faraday_pass_field as pass;
use faraday_plan::{At, KeyForm, What};
use faraday_text::Text;
use faraday_text::secret::SecretText;

/// The most characters a holder's or a vault's name takes as it is typed (`main`'s
/// `type_name_char`).
pub(crate) const CHART_NAME_MAX: usize = 48;

/// A thing of the plan's map: where it is kept and what it is.
pub(crate) type Thing = (At, What);

/// What a chart's sheet asks the person to type or compare.
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    /// The name of whoever holds the key with this master fingerprint.
    Holder([u8; 4]),
    /// The name of the plan's vault `v`.
    VaultName(usize),
    /// A passphrase to compare with the key with this master fingerprint; a match marks `things`
    /// (the passphrase's line of the chart) checked.
    Passphrase { key: [u8; 4], things: Vec<Thing> },
}

/// A chart's field open on a wallet.
pub(crate) struct Chart {
    pub(crate) wallet: WalletId,
    pub(crate) field: Field,
    /// The name typed, for a holder or a vault.
    pub(crate) name: String,
    /// The passphrase typed: the one field a passphrase is typed in.
    pub(crate) pass: pass::State,
}

impl Chart {
    pub(crate) fn open(wallet: WalletId, field: Field) -> Chart {
        Chart {
            wallet,
            field,
            name: String::new(),
            pass: pass::State::new(pass::Kind::Bip39),
        }
    }

    /// A character typed into a name.
    pub(crate) fn type_name(&mut self, c: char) {
        if !c.is_control() && self.name.chars().count() < CHART_NAME_MAX {
            self.name.push(c);
        }
    }
}

/// Today's local date, `YYYY-MM-DD`; empty unless the clock is checked: a date kept is a checked
/// one (`main`'s `today`).
pub(crate) fn today(clock: &Clock) -> Text {
    let Some(secs) = clock.checked() else {
        return Text::new();
    };
    let (y, m, d) = date::civil_from_days(i64::try_from(secs / 86_400).unwrap_or(0));
    Text::of(&format!("{y:04}-{m:02}-{d:02}"))
}

/// Whether a thing is a part or share of a set (Seed XOR, SLIP-39), written or kept: its check is
/// a match and never a mark (F276).
fn of_a_set(what: What) -> bool {
    match what {
        What::Written(c) => matches!(c.form, KeyForm::Xor | KeyForm::Slip39),
        What::XorKept(..) | What::Slip39Kept(..) => true,
        _ => false,
    }
}

/// `things` less those of a set.
pub(crate) fn checkable(things: &[Thing]) -> Vec<Thing> {
    things
        .iter()
        .copied()
        .filter(|(_, w)| !of_a_set(*w))
        .collect()
}

/// Costs a PBKDF2 and an elliptic-curve multiplication. Whether the passphrase makes the
/// fingerprint `fp` from the words of the loaded key with that fingerprint; false for a key not
/// loaded and one with no words.
pub(crate) fn pass_matches(keys: &Keys, c: &Compute, fp: [u8; 4], typed: &SecretText) -> bool {
    keys.position_of(fp)
        .and_then(|i| keys.fingerprint_with(c, i, typed.as_str()))
        .is_some_and(|made| made == Fingerprint(fp))
}

/// A change to the notes a wallet's plan keeps, asked of whoever writes the plan's record in the
/// vault (not built: the composite drops it).
#[derive(Clone, Debug, PartialEq)]
pub enum NoteChange {
    /// Things of the map checked here on a date; a set's parts and shares are never among them
    /// (F276).
    Check { things: Vec<Thing>, date: Text },
    /// The holder's name of a key; empty takes it away.
    Holder([u8; 4], Text),
    /// The plan's vault's name; empty takes it away.
    VaultName(usize, Text),
}
