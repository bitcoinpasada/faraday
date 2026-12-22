//! The integration tests of faraday-pgp. What it writes is judged by GnuPG and Sequoia
//! (`gnupg`, `sequoia`) and by paperkey (`paperkey`); what it reads (`read`, `lengths`, `secret`,
//! `paperkey`, `verify`, `verify_refusals`) is read from what those tools made, or refused; and
//! `hostile` hands each reader damaged copies of real files.
#![allow(
    clippy::disallowed_methods,
    reason = "tests and examples mint their own work token and keys; library code does not"
)]

mod common;
mod gnupg;
mod hostile;
mod lengths;
mod paperkey;
mod read;
mod secret;
mod sequoia;
mod verify;
mod verify_refusals;
