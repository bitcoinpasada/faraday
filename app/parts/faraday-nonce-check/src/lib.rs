//! A part of the app: the nonce check's findings and rules, and Compare's choice and judging of
//! the review's other transactions, shared by Spend and Decode so that no feature depends on
//! another (`docs/spec/09-manifest.md`, the parts). Logic over explicit inputs: it draws nothing
//! and holds no words (`Headline` and a Compare result name what is said; the host feature
//! says it), and it keeps no secret: a nonce entry is public and a file's bytes are borrowed
//! for one call.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod check;
mod compare;
mod entry;
mod make;
mod proof;
#[cfg(test)]
mod proof_tests;
#[cfg(test)]
mod refusal_tests;
#[cfg(test)]
mod tests;

pub use check::{Headline, NonceCheck, NonceRow, Rest, Unmatched, UsedBefore};
pub use compare::{
    Held, Kind, Other, Review, Spends, counting, judge_others, raw_as_psbt, shares, spends,
};
pub use entry::{entry_of_partial, entry_of_signature, partial_entries, partial_name};
pub use make::{Worked, make};
pub use proof::{check_here, proved_here};
