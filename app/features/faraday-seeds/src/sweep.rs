//! Sweep a private key (`main`'s `seeds::sweep`): a WIF scanned on Home's Scan or the sheet's own
//! scanner, or typed on the sheet, never loaded as a key and never kept.
//!
//! The sheet names the key by its legacy address and shows the addresses it pays, each with its
//! QR code, for an online wallet to watch. That wallet builds the sweep's PSBT; the sheet's
//! scanner reads it, and the review shows what this key's inputs hold, the inputs it does not
//! sign, each output with the loaded wallet whose address it is (or flagged as none of theirs),
//! the fee and the warnings. A hold signs the key's inputs; the signed PSBT, and the finished
//! transaction when every input is signed, go to the Outbox.
//!
//! The key lives in a key store of this sheet's own, which holds the swept key alone and is
//! dropped, erasing it, at Done, a lock and leaving the sheet. What the sheet shows of the PSBT is
//! worked out once, when the PSBT is read, and kept here ([`Review`]); drawing reads it.

use faraday_bip::keys::{Network, ScriptType};
use faraday_codec::qr::QrMatrix;
use faraday_crypto::work::Compute;
use faraday_kernel::{AtLock, Holds, Public, View};
use faraday_keys::Keys;
use faraday_present::psbt_words::PaidTo;
use faraday_psbt::{Level, Psbt, WarningKind};
use faraday_text::Text;
use faraday_text::secret::SecretText;

/// Why a key or a PSBT was not taken.
#[derive(Public, PartialEq)]
pub enum Problem {
    /// The text is no WIF private key.
    NotAKey,
    /// A mainnet key on a test network; the session's network.
    MainnetKey(Network),
    /// A test network's key on Mainnet.
    TestKey,
    /// A stick is attached; the medium it is.
    Stick(faraday_port::values::Medium),
    /// The self-test has not passed.
    SelfTest,
    /// A code on the sweep's scanner that is no PSBT.
    NotPsbt,
    /// A private key scanned on a scanner that does not sweep.
    Elsewhere,
    /// Practice takes no private key.
    Practice,
    /// The signature was refused, in words.
    Signing(Text),
    /// The signatures do not go into the version 2 PSBT as it came.
    NotWritten,
    /// Another key typed or read waits on the sheet, its sweep not signed.
    UnderWay,
}

/// One output, as the review shows it.
pub struct OutputLine {
    /// The address it pays, or its script where that has no address form.
    pub to: PaidTo,
    /// Its amount, in bitcoin.
    pub amount: Text,
    /// The loaded wallet whose address it is, with the chain and index; `None` flags it.
    pub wallet: Option<(Text, bool, u32)>,
}

/// One warning, as the review shows it: a danger or a block.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Warn {
    /// Whether the warning blocks signing.
    pub blocked: bool,
    /// Whether the warning can be held down to go past.
    pub holdable: bool,
}

/// Why nothing signs.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Stop {
    /// No input of the PSBT spends the key.
    NoInputs,
    /// A warning no hold signs past.
    Warning(Warn),
}

/// The PSBT the sweep signs, and what its review shows: worked out once when it was read.
pub struct Review {
    /// The PSBT as read, in its version 0 form, which is what is signed.
    pub(crate) psbt: Psbt,
    /// The version 2 PSBT as read, when it came as one: the signed PSBT goes back out as it.
    pub(crate) v2: Option<faraday_psbt::v2::PsbtV2>,
    /// How many inputs spend the key, and their total in satoshis.
    pub from: (usize, u64),
    /// Each of the key's inputs: the address it spends and its amount.
    pub inputs: Vec<(Text, Text)>,
    /// Inputs that do not spend the key: left unsigned.
    pub others: usize,
    /// The outputs the sweep pays.
    pub outputs: Vec<OutputLine>,
    /// The fee in bitcoin, when it is known.
    pub fee: Option<Text>,
    /// The warnings a danger or a block raised, as shown.
    pub warnings: Vec<Warn>,
    /// Why nothing signs, when something stops it.
    pub stop: Option<Stop>,
    /// The holdable dangers the hold signs past.
    pub(crate) accepted: Vec<WarningKind>,
}

/// What the hold signed.
pub struct Signed {
    /// How many inputs it signed.
    pub inputs: usize,
    /// The signed PSBT.
    pub psbt: Vec<u8>,
    /// The finished transaction in hex, when every input is signed.
    pub hex: Option<Text>,
    /// What was signed, as a QR code, once Show as QR was pressed.
    pub qr: Option<QrMatrix>,
}

/// One open sheet.
pub struct Sheet {
    /// The WIF typed, until **Use this key** reads it; wiped then.
    pub(crate) typed: SecretText,
    /// Typing goes to the field.
    pub(crate) typing: bool,
    /// The key being swept, in a store of the sheet's own.
    pub(crate) keys: Keys,
    /// The sheet's Scan asked and has no answer yet: a code for the sweep arrives only then.
    pub(crate) scanning: bool,
    pub(crate) problem: Option<Problem>,
    pub(crate) review: Option<Review>,
    pub(crate) signed: Option<Signed>,
    /// The key's addresses with their codes, worked out when the key was read.
    pub(crate) codes: Vec<(ScriptType, Text, Option<QrMatrix>)>,
    /// The page it was up over is left: the sheet is off the screen and takes no press or key,
    /// and what was typed or read is kept until a lock (A13).
    pub(crate) away: bool,
}

impl Sheet {
    pub(crate) fn new(network: Network) -> Sheet {
        Sheet {
            typed: SecretText::new(),
            typing: true,
            // Told the self-test's answer before each read (`read_key`); until then it admits no key.
            keys: Keys::on(network, false),
            scanning: false,
            problem: None,
            review: None,
            signed: None,
            codes: Vec::new(),
            away: false,
        }
    }

    /// The key is read: the sheet shows its addresses.
    #[must_use]
    pub fn has_key(&self) -> bool {
        self.keys.sweep().is_some()
    }

    /// The key's name, its legacy address.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.keys.sweep().map(faraday_keys::sweep::SweepKey::name)
    }

    /// Whether the WIF states a compressed key.
    #[must_use]
    pub fn compressed(&self) -> bool {
        self.keys
            .sweep()
            .is_none_or(faraday_keys::sweep::SweepKey::compressed)
    }

    /// How many characters are typed in the field.
    #[must_use]
    pub fn typed_count(&self) -> usize {
        self.typed.as_str().chars().count()
    }

    /// Whether the sheet's scanner is asked and waits for a code.
    #[must_use]
    pub fn scanning(&self) -> bool {
        self.scanning
    }

    /// Typing goes to the field.
    #[must_use]
    pub fn typing(&self) -> bool {
        self.typing
    }

    /// Why the last key or PSBT was not taken.
    #[must_use]
    pub fn problem(&self) -> Option<&Problem> {
        self.problem.as_ref()
    }

    /// The review of the PSBT read.
    #[must_use]
    pub fn review(&self) -> Option<&Review> {
        self.review.as_ref()
    }

    /// What the hold signed.
    #[must_use]
    pub fn signed(&self) -> Option<&Signed> {
        self.signed.as_ref()
    }

    /// The key's addresses, each with its script type and its code.
    #[must_use]
    pub fn addresses(&self) -> &[(ScriptType, Text, Option<QrMatrix>)] {
        &self.codes
    }
}

/// The Sweep sheet while it is open.
#[derive(Default)]
pub struct Sweep {
    pub(crate) sheet: Option<Sheet>,
}

impl Sweep {
    /// The sheet, while it is open, on the screen or kept off it.
    #[must_use]
    pub fn sheet(&self) -> Option<&Sheet> {
        self.sheet.as_ref()
    }

    /// The sheet, while it is up on the screen: open and not kept off it.
    #[must_use]
    pub fn up(&self) -> Option<&Sheet> {
        self.sheet.as_ref().filter(|s| !s.away)
    }

    /// Whether the sheet is kept off the screen, its page left (A13).
    #[must_use]
    pub fn away(&self) -> bool {
        self.sheet.as_ref().is_some_and(|s| s.away)
    }

    /// The page under the sheet is left (`true`): it goes off the screen with what was typed or
    /// read, and its Scan stops waiting, so a late code reaches nothing; or that page is shown
    /// again (`false`) and the sheet is up as it was.
    pub(crate) fn set_away(&mut self, away: bool) {
        if let Some(s) = self.sheet.as_mut() {
            s.away = away;
            if away {
                s.scanning = false;
            }
        }
    }
}

impl AtLock for Sweep {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    /// A WIF typed or a key read is a secret on its way.
    fn holds(&self) -> Holds {
        let typed = self
            .sheet
            .as_ref()
            .is_some_and(|s| !s.typed.is_empty() || s.has_key());
        Holds {
            kept: false,
            typed,
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    /// Nothing of the sheet is on show in a form a hide takes away: the key typed is drawn as
    /// dots and the rest is public. What was typed or read stays until Done, Back or a lock (A13).
    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.sheet = None;
    }
}

/// The PSBT in `data`, as bytes or as base64 text, in version 0, with the version 2 PSBT it was
/// read from when it came as one; none when it carries a BIP-375 silent payment field, as
/// everywhere on the device.
pub(crate) fn read_psbt(
    c: &Compute,
    data: &[u8],
) -> Option<(Psbt, Option<faraday_psbt::v2::PsbtV2>)> {
    Psbt::read_kept(c, data)
}

/// The signed PSBT `signed` as it goes out, in the version it came in: a version 2 PSBT as read
/// with only the signing fields the sweep added. A version 2 PSBT is never answered with a
/// version 0 one: where the signatures do not go back into it, this refuses and nothing is
/// written.
pub(crate) fn out_bytes(
    v2: Option<&faraday_psbt::v2::PsbtV2>,
    signed: &Psbt,
) -> Result<Vec<u8>, faraday_psbt::v2::Error> {
    let Some(v2) = v2 else {
        return Ok(signed.to_bytes());
    };
    let mut out = v2.clone();
    out.merge_signed(signed)?;
    Ok(out.to_bytes())
}

/// The address the output input `i` of `psbt` spends pays, on `network`; empty where it has none.
fn spent_address(psbt: &Psbt, i: usize, network: Network) -> Text {
    faraday_psbt::verify::spent_output_of(psbt.inner(), i)
        .and_then(|o| {
            faraday_bip::bitcoin::Address::from_script(
                &o.script_pubkey,
                faraday_bip::bitcoin::Network::from(network),
            )
            .ok()
        })
        .map(|a| faraday_text::text!("{}", a))
        .unwrap_or_default()
}

/// The loaded wallet whose address `address` is, among each wallet's first hundred on each chain:
/// its name, whether the address is change, and its index.
fn whose(c: &Compute, view: &View<'_>, address: &str) -> Option<(Text, bool, u32)> {
    let net = view.mode.network;
    let a = address
        .parse::<faraday_bip::bitcoin::Address<faraday_bip::bitcoin::address::NetworkUnchecked>>()
        .ok()?
        .require_network(net.into())
        .ok()?;
    view.session.wallets().iter().find_map(|w| {
        let (change, index) = w.policy.find_address(c, net, &a, 100)?;
        Some((w.name.clone(), change, index))
    })
}

/// What the review shows of `psbt` for the key being swept: its inputs, the others, each output's
/// wallet, the fee, and what stops a signature: a block, a danger the hold does not sign past, or
/// no input of the key. Costs what `inspect` costs and what `whose` costs per output.
pub(crate) fn review(
    c: &Compute,
    view: &View<'_>,
    keys: &Keys,
    (psbt, v2): (Psbt, Option<faraday_psbt::v2::PsbtV2>),
) -> Review {
    let net = view.mode.network;
    let refs = view.session.keys().key_refs(c);
    let policies: Vec<_> = view
        .session
        .wallets()
        .iter()
        .map(|w| w.policy.clone())
        .collect();
    let ctx = faraday_psbt::Context {
        network: net,
        keys: &refs,
        wallets: &policies,
        musig_session: None,
    };
    let inspection = faraday_psbt::inspect(c, &psbt, &ctx);
    let mine = keys.sweep().map(|k| k.inputs_of(&psbt)).unwrap_or_default();
    let mut total = 0u64;
    let inputs: Vec<(Text, Text)> = mine
        .iter()
        .map(|&i| {
            let sats = inspection
                .inputs
                .get(i)
                .and_then(|x| x.amount)
                .map_or(0, |a| a.to_sat());
            total = total.saturating_add(sats);
            (spent_address(&psbt, i, net), faraday_organisms::btc(sats))
        })
        .collect();
    let others = inspection
        .inputs
        .iter()
        .filter(|x| !x.finalized && !mine.contains(&x.index))
        .count();
    let outputs = inspection
        .outputs
        .iter()
        .map(|o| OutputLine {
            to: PaidTo::of(o),
            amount: faraday_organisms::btc(o.amount.to_sat()),
            wallet: whose(c, view, &o.address),
        })
        .collect();
    // Only a danger or a block is shown, and not the one that says no loaded key takes part.
    let shown: Vec<&faraday_psbt::Warning> = inspection
        .warnings
        .iter()
        .filter(|w| {
            matches!(w.level, Level::Danger | Level::Blocked)
                && w.kind != WarningKind::NoParticipatingKey
        })
        .collect();
    let warnings: Vec<Warn> = shown
        .iter()
        .map(|w| Warn {
            blocked: w.level == Level::Blocked,
            holdable: w.kind.is_holdable(),
        })
        .collect();
    let stop = if mine.is_empty() {
        Some(Stop::NoInputs)
    } else {
        warnings
            .iter()
            .find(|w| w.blocked || !w.holdable)
            .map(|_| Stop::Warning(warnings[0]))
    };
    let fee = inspection
        .fee_rate_sat_vb
        .is_some()
        .then(|| faraday_organisms::btc(inspection.fee.to_sat()));
    Review {
        from: (mine.len(), total),
        inputs,
        others,
        outputs,
        fee,
        warnings,
        stop,
        accepted: inspection.holdable(),
        psbt,
        v2,
    }
}
