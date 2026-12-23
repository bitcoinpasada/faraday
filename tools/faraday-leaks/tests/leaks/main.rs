//! The leak flows (07 §4, TS17 to TS19): each reveal of `faraday_keys::Reveal` is driven through the
//! device product by pressing drawn controls, with its secret planted and the scan armed, and ends
//! (a screen left, an eye closed, a lock) with no copy of the secret in a live block.

use faraday_leak_scan::Leak;

#[global_allocator]
static LEAK: Leak = Leak::new();

mod areas;
mod flows;
mod harness;
mod made;
mod reveals;
mod typed;
