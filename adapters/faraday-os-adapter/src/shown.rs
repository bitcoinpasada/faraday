//! What the adapter says as `Text`: a value shown, for the port's reasons and facts, which hold
//! `Text` where `main` held `String`.

use core::fmt::Display;

use faraday_port::Text;

/// A value's `Display` as `Text`.
pub(crate) trait Shown {
    /// The value shown.
    fn text(&self) -> Text;
}

impl<T: Display + ?Sized> Shown for T {
    fn text(&self) -> Text {
        Text::formatted(format_args!("{self}"))
    }
}
