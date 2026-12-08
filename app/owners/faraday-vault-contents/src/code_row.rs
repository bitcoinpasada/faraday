//! An entry's one-time code on its own page: worked out once for each period and held while the
//! page shows it, never at drawing; gone when the page is left, a sheet or the idle warning is
//! over it, the record changes and at a lock. `main`'s `entry_code_held`
//! (`vault/screen/codes.rs`, `entry_code_row`).

use faraday_crypto::work::{Compute, Work};
use faraday_kernel::{AtLock, Ctx, Effects, Holds};
use faraday_keys::session::{Part, Reveal};
use faraday_keys::totp::NotTotp;
use faraday_keys::vault::VaultId;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::records::{field, kind};

use crate::{Msg, Out, State};

/// What the row says in place of a secret: the code and its time left, or the badge saying why
/// there is none. Never `Clone`, never printed: the code is wiping text and lives only here.
pub(crate) enum What {
    /// The code at one period, grouped for reading.
    Code {
        grouped: Text,
        /// Seconds until it changes, kept up by the clock's second.
        left: u32,
        /// The period it lasts, in seconds.
        period: u64,
        /// Which period of the clock it was worked out for: `now / period`.
        counter: u64,
    },
    /// A counter-based entry: no code, a badge.
    Hotp,
    /// A secret this does not read (a Steam URI, a repeated parameter): no code, a badge.
    Unreadable,
    /// No clock was checked this power-on: no code was worked out; the row leads to Set the time.
    NoClock,
}

/// The code of the record shown, with what it was made for.
pub(crate) struct Held {
    pub(crate) vault: VaultId,
    pub(crate) record: usize,
    /// The vault's version when it was made: a changed record makes it again.
    pub(crate) version: u64,
    pub(crate) what: What,
}

/// The one code held, and whether it was taken off the screen and waits for a press.
#[derive(Default)]
pub struct Codes {
    pub(crate) held: Option<Held>,
    pub(crate) hidden: bool,
}

impl Codes {
    /// Whether a code is held in clear.
    pub fn any(&self) -> bool {
        self.held
            .as_ref()
            .is_some_and(|h| matches!(h.what, What::Code { .. }))
    }

    /// The code gone, wiped as it drops.
    pub(crate) fn clear(&mut self) {
        self.held = None;
    }

    /// Whether the secret reads as a TOTP key as far as is known: it does where nothing is held
    /// (a sheet is over the page) or the held row is a code or the want of a clock.
    pub(crate) fn reads(&self) -> bool {
        self.held
            .as_ref()
            .is_none_or(|h| matches!(h.what, What::Code { .. } | What::NoClock))
    }
}

impl AtLock for Codes {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.any(),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    /// Off the screen at once; the next press brings it back.
    fn hide(&mut self) {
        self.held = None;
        self.hidden = true;
    }

    fn at_lock(&mut self) {
        self.held = None;
        self.hidden = false;
    }
}

/// Keeps the code of the record shown as it should be: none unless the page is up on an entry with
/// a TOTP secret and nothing is put over it; moved on to the seconds left each wall second; made
/// again, one HMAC, when its period turned, a clock became checked or the record changed. Called
/// at the end of every update and notice, cheap while nothing changed.
pub(crate) fn refresh(state: &mut State, cx: &Ctx<'_>, c: &Compute) {
    let want = state
        .current()
        .zip(state.place.item)
        .filter(|(_, i)| !state.codes.hidden && state.secrets_allowed(*i));
    let Some((id, i)) = want else {
        state.codes.clear();
        return;
    };
    let store = cx.view.vaults.open();
    let has_secret = store
        .records(id)
        .get(i)
        .is_some_and(|r| r.kind() == kind::ENTRY && r.has(field::TOTP));
    if !has_secret {
        state.codes.clear();
        return;
    }
    let version = store.version(id);
    let now = cx.view.clock.checked();
    if let Some(h) = state
        .codes
        .held
        .as_mut()
        .filter(|h| h.vault == id && h.record == i && h.version == version)
    {
        match (&mut h.what, now) {
            (What::Hotp | What::Unreadable, _) | (What::NoClock, None) => return,
            (
                What::Code {
                    left,
                    period,
                    counter,
                    ..
                },
                Some(n),
            ) if n / (*period).max(1) == *counter => {
                *left = u32::try_from((*period).max(1) - n % (*period).max(1)).unwrap_or(0);
                return;
            }
            _ => {}
        }
    }
    let Some(t) = store.totp(id, i, now, Reveal::VaultEntry(Part::Totp)) else {
        state.codes.clear();
        return;
    };
    let what = match t.code {
        Ok(Some(s)) => {
            // A code is one HMAC, made here and never at drawing.
            c.count(Work::TotpCode);
            What::Code {
                counter: now.map_or(0, |n| n / s.period.max(1)),
                grouped: s.grouped,
                left: s.left,
                period: s.period,
            }
        }
        Ok(None) => What::NoClock,
        Err(NotTotp::Hotp) => What::Hotp,
        Err(NotTotp::Unreadable) => What::Unreadable,
    };
    state.codes.held = Some(Held {
        vault: id,
        record: i,
        version,
        what,
    });
}

/// Show as QR: the entry's stored `otpauth://` URI (a bare key is stored as one) goes up to the
/// code sheet, which makes its one code and marks it Secret (`docs/QR.md` §7); nothing of it is
/// held here. Only where the secret reads as TOTP: an HOTP or unreadable one has no code to show
/// (`vault_totp_view`). The sheet comes over the page, so the page's shown secrets and held codes
/// come off first, as for every sheet over it, and stay off after it is put away.
pub(crate) fn show_as_qr(
    state: &mut State,
    (vault, record): (VaultId, usize),
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let store = cx.view.vaults.open();
    let why = Reveal::VaultEntry(Part::Totp);
    if !store
        .totp(vault, record, None, why)
        .is_some_and(|t| t.code.is_ok())
    {
        return Effects::none();
    }
    let uri = store.reveal(cx.compute, vault, record, field::TOTP, why);
    if uri.is_empty() {
        return Effects::none();
    }
    let s = &faraday_strings::EN;
    let name = store
        .records(vault)
        .get(record)
        .and_then(|r| r.public_text(field::TITLE))
        .filter(|t| !t.is_empty());
    let title = match name {
        Some(name) => Text::fill(s.code_view_totp, &[name]),
        None => Text::of(s.vault_totp_secret),
    };
    state.hide_shown();
    Effects::none().out(Out::Code(title, SecretText::of(&uri)))
}
