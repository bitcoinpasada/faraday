//! The integration tests of faraday-vault, one module per subject (07 §2.6); the memory test stays a
//! binary of its own, for its allocator.
#![allow(
    clippy::disallowed_methods,
    reason = "tests mint their own work token and keys; library code does not"
)]

/// The example that writes the committed vectors, for their names, passphrases and contents.
#[path = "../../examples/vectors.rs"]
mod made;

mod attachments;
mod codex32;
mod contents;
mod file;
mod hostile;
mod judges;
mod kdbx;
mod kdbx_items;
mod kdbx_xml;
mod keyed;
mod keyfile_write;
mod open_py;
mod split_facts;
mod totp;
mod vault_contents_fixes;
mod vectors;
