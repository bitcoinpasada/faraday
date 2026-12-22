//! faraday-codec's integration tests, one binary (docs/spec/07-tests.md §2.6). The leak tests are
//! `tests/leak.rs`, a binary of their own for its allocator.

mod bolt11;
mod bolt12;
mod cbor;
#[cfg(feature = "decode")]
mod crafted_frames;
#[cfg(feature = "decode")]
mod dense_codes;
mod encodings;
mod hostile;
mod kef;
#[cfg(feature = "decode")]
mod large_codes;
mod pieces;
mod png;
mod png_aside;
mod restore_wallet_pieces;
#[cfg(feature = "decode")]
mod seedqr_vectors;
mod ur_fountain;
mod ur_single;
mod ur_vectors;
mod vault_file;
