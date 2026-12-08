//! What Faraday prints and what it reads of a display, with no app in it:
//! the PDF sheets and their writer ([`pdf`]), the EDID rules ([`edid`])
//! and the build ID ([`build`]). faraday-core and the Starter use them.

#[cfg(test)]
#[global_allocator]
static LEAK: faraday_leak_scan::Leak = faraday_leak_scan::Leak::new();

pub mod blank;
pub mod build;
pub mod edid;
pub mod pdf;
mod wipe;
