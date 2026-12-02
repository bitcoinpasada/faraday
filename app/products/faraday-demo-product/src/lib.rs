//! Faraday Demo's product crate: the owners, the online app, and the runtime's `Root` for it.
//! Section 09 §4.8: the product's shape (06 §2, §4, §5.2).

#![warn(missing_docs)]

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod demo;
mod l1;
mod model;
mod page;
mod practice;
mod present;
mod press;
#[cfg(test)]
mod tests;

pub use demo::{Demo, DemoOptions, MODES};
pub use faraday_kernel::settings::TextSize;
pub use model::{Body, Over};
pub use practice::practice_samples;
pub use press::Press;

/// The Demo window's title, and its title when standing for a device's panel (its `{}` is the
/// panel's inches), for the root to hand the window.
#[must_use]
pub fn window_titles() -> (&'static str, &'static str) {
    (
        faraday_strings::EN.desktop_title,
        faraday_strings::EN.desktop_title_panel,
    )
}
