//! Making an owner's keys for the backup flow: `main`'s `sb_build`. The keys, the enrolment
//! files and the record come from `faraday-keys`; this module holds only the order of the
//! refusals and what the flow takes away.

use faraday_crypto::work::Compute;
use faraday_kernel::Public;
use faraday_keys::vault::MadeKey;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_sb::Policy;

use crate::facts::{Failure, guid_text};

/// What the backup flow takes of the keys made: the record every vault of the plan takes, the
/// owner GUID as the subject, the name (the owner as typed, or the GUID when none was) and the
/// enrolment files for the Outbox (public). Never `Clone` and never printed: the record holds
/// the private keys, and wipes when it drops.
pub struct Built {
    /// The record every vault of the plan takes.
    pub record: MadeKey,
    /// The owner GUID, as the subject.
    pub subject: Vec<u8>,
    /// The owner as typed, or the GUID when none was.
    pub name: Text,
    /// The enrolment files for the Outbox, each with its name.
    pub outbox: Vec<(Text, Vec<u8>)>,
}

/// Why no keys were made.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum MakeRefusal {
    /// The time is not yet asked: Set the time is open, and the person presses Make again.
    TimeAsked,
    /// The clock is not known (`secureboot_this_computer`).
    Clock,
    /// The system gave none of the randomness (`no_randomness`).
    NoRandomness,
    /// A stick was put in since the press (`backup_flow_pull_to_unlock_toast`).
    PullFirst,
    /// A lock stopped before the keys came: the answer was dropped (05 §7.2).
    Stopped,
    /// The keys' crate refused.
    Failed(Failure),
}

/// What the job takes: the draw (the seed, then the blinding seed, 32 bytes each), the owner
/// as typed, the policy and the time.
pub(crate) struct Input {
    pub(crate) ticket: u32,
    pub(crate) drawn: Bytes,
    pub(crate) owner: Text,
    pub(crate) own_only: bool,
    pub(crate) now: u64,
}

/// The seed bytes `at` of a draw, when it holds that many.
pub(crate) fn seed(drawn: &[u8], at: usize) -> Option<[u8; 32]> {
    drawn.get(at..at + 32)?.try_into().ok()
}

/// Costs three RSA key generations and the enrolment's RSA signatures. The keys for an owner
/// named `owner` (trimmed), valid from `now`, with the enrolment files for the policy chosen.
pub(crate) fn make(input: Input, _c: &Compute) -> (u32, Result<Built, MakeRefusal>) {
    let Input {
        ticket,
        drawn,
        owner,
        own_only,
        now,
    } = input;
    let both = seed(drawn.expose(), 0).zip(seed(drawn.expose(), 32));
    let Some((seed, blind)) = both else {
        return (ticket, Err(MakeRefusal::NoRandomness));
    };
    let owner = owner.as_str().trim();
    let policy = if own_only {
        Policy::OwnKeysOnly
    } else {
        Policy::Windows
    };
    let made = faraday_keys::secure_boot::create(&seed, &blind, owner, policy, now);
    let built = made
        .map(|made| Built {
            name: if owner.is_empty() {
                guid_text(&made.owner)
            } else {
                Text::of(owner)
            },
            subject: made.owner.to_vec(),
            outbox: made
                .enrolment
                .into_iter()
                .map(|(name, bytes)| (Text::of(&name), bytes))
                .collect(),
            record: made.key,
        })
        .map_err(|e| MakeRefusal::Failed(e.into()));
    (ticket, built)
}
