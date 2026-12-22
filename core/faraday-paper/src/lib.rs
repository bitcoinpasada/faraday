//! What Faraday prints and what it reads of a display, with no app in it:
//! the PDF sheets and their writer ([`pdf`]), the EDID rules ([`edid`])
//! the build ID ([`build`]) and the codex32 and Krux blank templates ([`codex32`]). The Starter and
//! the app use them.

#[cfg(test)]
#[global_allocator]
static LEAK: faraday_leak_scan::Leak = faraday_leak_scan::Leak::new();

pub mod blank;
pub mod build;
pub mod codex32;
pub mod edid;
pub mod pdf;
mod wipe;
