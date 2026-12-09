use faraday_codec::qr::{Ecc, Payload, QrMatrix, encode};
use faraday_crypto::work::Compute;
use faraday_kernel::{AtLock, Public, Wiped};
use faraday_secrets::{MAX_TEXT, SecretKind, TextCheck, check};
use faraday_text_field::Rules;

/// The most the Send text field holds: four times what it shows as a code, so a longer paste is
/// seen to be too long rather than cut (`main`'s `HOLD`).
pub(crate) const HOLD: usize = 4 * MAX_TEXT;

/// What the check found in the text, as the line under the field says it.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum Check {
    /// Nothing refused: empty, or fit to show.
    Fine,
    /// Over what Send text shows.
    TooLong,
    /// The whole text is this secret.
    Secret(Kind),
    /// This secret is in the text.
    Inside(Kind),
    /// Part of a code that can hold a secret.
    Partial,
    /// Bare hex of a seed's length.
    SeedHex,
}

/// The kinds of secret the check names, as the line names them.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    SeedWords,
    SeedQr,
    CompactSeedQr,
    Codex32Secret,
    Codex32Share,
    Slip39Share,
    BadChecksum,
    Aezeed,
    Wif,
    Xprv,
    UrSeed,
    Nostr,
    SpendKey,
    Paperkey,
    Totp,
    Entries,
    Wallet,
}

impl Kind {
    fn of(k: SecretKind) -> Kind {
        match k {
            SecretKind::SeedWords => Kind::SeedWords,
            SecretKind::SeedQr => Kind::SeedQr,
            SecretKind::CompactSeedQr => Kind::CompactSeedQr,
            SecretKind::Codex32Secret => Kind::Codex32Secret,
            SecretKind::Codex32Share => Kind::Codex32Share,
            SecretKind::Slip39Share => Kind::Slip39Share,
            SecretKind::BadChecksum => Kind::BadChecksum,
            SecretKind::Aezeed => Kind::Aezeed,
            SecretKind::Wif => Kind::Wif,
            SecretKind::Xprv => Kind::Xprv,
            SecretKind::UrSeed => Kind::UrSeed,
            SecretKind::Nostr => Kind::Nostr,
            SecretKind::SpendKey => Kind::SpendKey,
            SecretKind::Paperkey => Kind::Paperkey,
            SecretKind::Totp => Kind::Totp,
            SecretKind::Entries => Kind::Entries,
            SecretKind::Wallet => Kind::Wallet,
        }
    }
}

impl Check {
    fn of(c: TextCheck) -> Check {
        match c {
            TextCheck::Fine => Check::Fine,
            TextCheck::TooLong => Check::TooLong,
            TextCheck::Secret(k) => Check::Secret(Kind::of(k)),
            TextCheck::Inside(k) => Check::Inside(Kind::of(k)),
            TextCheck::Partial => Check::Partial,
            TextCheck::SeedHex => Check::SeedHex,
        }
    }
}

/// The text's code, shown under the field: it holds what was typed, so it counts as typed from
/// the time it is made. A lock wipes the matrix and the `Option` that holds it goes to `None`;
/// the matrix also wipes itself as it is dropped.
#[derive(AtLock)]
pub(crate) struct Code(#[lock(typed)] Wiped<QrMatrix>);

impl Code {
    /// The code of the text, held until it is put away or a lock wipes it.
    fn new(m: QrMatrix) -> Code {
        Code(Wiped::dropped(m))
    }

    /// The code's modules.
    fn matrix(&self) -> &QrMatrix {
        &self.0
    }
}

#[derive(AtLock)]
/// The feature's own state: Send text's field, what its check found and the code shown.
pub struct State {
    #[lock(typed)]
    text: faraday_text_field::State,
    #[lock(public)]
    check: Check,
    #[lock(typed)]
    code: Option<Code>,
    #[lock(public)]
    unfit: bool,
}

impl State {
    /// An empty field, no code.
    pub(crate) fn new() -> State {
        State {
            text: faraday_text_field::State::new(Rules::public().capped(HOLD).multiline()),
            check: Check::Fine,
            code: None,
            unfit: false,
        }
    }

    /// The field, for its part's update.
    pub(crate) fn text_mut(&mut self) -> &mut faraday_text_field::State {
        &mut self.text
    }

    /// The field.
    pub(crate) fn text(&self) -> &faraday_text_field::State {
        &self.text
    }

    /// Costs the text check (`faraday_secrets::check`). The text changed: its check is worked
    /// out again, and a code of the text before goes.
    pub(crate) fn changed(&mut self, c: &Compute) {
        self.check = Check::of(check(c, self.text.secret().as_str()));
        self.code = None;
        self.unfit = false;
    }

    /// What the check found.
    pub(crate) fn check(&self) -> Check {
        self.check
    }

    /// Whether Show as QR shows the text: something to show and nothing refused
    /// (`main`'s `sendable`).
    pub(crate) fn sendable(&self) -> bool {
        !self.text.secret().as_str().trim().is_empty() && self.check == Check::Fine
    }

    /// Costs a QR encoding. Show as QR: the text as one code, at the level that holds the most;
    /// a text no one code holds is said to be so and shows none.
    pub(crate) fn show(&mut self, c: &Compute) {
        let bytes = self.text.secret().as_str().trim().as_bytes();
        match encode(c, Payload::Bytes(bytes), Ecc::Low) {
            Ok(m) => {
                self.code = Some(Code::new(m));
                self.unfit = false;
            }
            Err(_) => {
                self.code = None;
                self.unfit = true;
            }
        }
    }

    /// The code shown, if any.
    pub(crate) fn code(&self) -> Option<&QrMatrix> {
        self.code.as_ref().map(Code::matrix)
    }

    /// Whether the text shown is more than one code holds.
    pub(crate) fn unfit(&self) -> bool {
        self.unfit
    }

    /// The code is put away; the text stays.
    pub(crate) fn hide_code(&mut self) {
        self.code = None;
    }
}
