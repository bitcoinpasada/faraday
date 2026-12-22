//! What stops a press on the spend, typed (A30: an update forms no text); `words` says it in the
//! strings file's words, where it is shown.

use faraday_kernel::Public;
use faraday_port::Text;
use faraday_strings::Strings;

use crate::review::Stop;

/// The last refusal or failure of the open spend.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// A step before the one pressed is not done: its place in the steps, from 1.
    FinishFirst(usize),
    /// Review does not go on.
    Stopped(Stop),
    /// Keys made here whose backup is not done: their fingerprints.
    BackupFirst(Vec<String>),
    /// A MuSig2 round needs randomness and the session has none.
    NoRandomness,
    /// No key held here takes part.
    NoSigningKey,
    /// A file collected or a finish refused: the refusal.
    Refused(Cause),
    /// A collected file brings nothing: its name.
    NothingFrom(Text),
    /// A version 2 PSBT does not take the signatures back: no file is made.
    V2NotWritten,
    /// The transaction was signed here before with other amounts for its inputs: refused.
    OtherAmounts,
    /// A lock dropped the signing and then stopped.
    LockStopped,
    /// The session refused the signing or the signing failed: its words.
    Signing(Text),
}

impl Problem {
    /// Said in the strings file's words.
    #[must_use]
    pub fn words(&self, s: &'static Strings) -> Text {
        match self {
            Problem::FinishFirst(place) => {
                Text::fill(s.primary_finish_step, &[&Text::num(*place as u64)])
            }
            Problem::Stopped(stop) => Text::of(stop.words(s)),
            Problem::BackupFirst(fps) => Text::fill(s.sign_here_backup_first, &[&fps.join(", ")]),
            Problem::V2NotWritten => Text::of(s.spend_v2_not_written),
            Problem::NoRandomness => Text::of(s.no_randomness),
            Problem::NoSigningKey => Text::of(s.wallet_no_signing_key),
            Problem::NothingFrom(name) => Text::fill(s.collect_has_nothing, &[name.as_str()]),
            Problem::Refused(cause) => cause.words(s),
            Problem::OtherAmounts => Text::of(s.sign_here_this_transaction),
            Problem::LockStopped => Text::of(s.sign_lock_stopped),
            Problem::Signing(t) => Text::of(t.as_str()),
        }
    }
}

/// Why a collected file or a finish is refused, as a fact; `words` says it in the strings file's
/// words (A30: the domain forms no text). Names are the file's: where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// The file is no PSBT.
    NotAPsbt,
    /// The file is for another transaction: its name.
    OtherTransaction(String),
    /// The file asks another sighash of an input: its name.
    SighashFieldOther(String),
    /// The merge failed: what the PSBT library said.
    CannotCombine(String),
    /// A signature of the file is not valid: its name.
    BadSignature(String),
    /// The file carries a signature under another sighash than the input asks for: its name.
    SighashOther(String),
    /// The file's output for an input differs from the spend's, neither proven: name and input.
    OutputsDiffer(String, usize),
    /// The file states an output its previous transaction does not bear out: name and input.
    FileStatesFalse(String, usize),
    /// Two different final witnesses for an input: name and input.
    FinalsDiffer(String, usize),
    /// A row of the file's cannot be checked: name and input.
    SignatureUnchecked(String, usize),
    /// Two different scripts for one control block: name and input.
    ScriptsDiffer(String, usize),
    /// An input's output and its previous transaction disagree.
    PrevDisagree(usize),
    /// An input's final fields do not match its output.
    WitnessMismatch(usize),
    /// A final input's script refuses its fields.
    FinalSignatureRefused(usize),
    /// A final input's previous output does not read.
    PrevUnread(usize),
    /// An input states an output its previous transaction does not have.
    PrevFalse(usize),
    /// A file is no transaction an input spends as a previous one: its name.
    PreviousNotSpent(String),
    /// The nonce check holds the spend.
    NonceHeld,
    /// Not enough signatures to finish.
    NotEnoughSignatures,
    /// The PSBT library refused to sign or finish.
    Sign(faraday_psbt::Error),
}

/// Why an offered file does not open.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum NotOpened {
    /// The file is not a PSBT.
    NotAPsbt,
    /// The PSBT pays to silent payment addresses, which are not read.
    SilentPayments,
}

impl NotOpened {
    #[must_use]
    /// The words for the refusal.
    pub fn words(self, s: &'static Strings) -> &'static str {
        match self {
            NotOpened::NotAPsbt => s.start_spend_not_a_psbt,
            NotOpened::SilentPayments => s.start_spend_silent_payments,
        }
    }
}
