//! Faraday's English words for the Krux code flow (the ones the Krux code tool's earlier wording
//! in `scan.rs` and `sweep.rs` does not already give).

macro_rules! words_krux {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- krux (app/features/faraday-krux) -----
    /// Refusal on Next of the Contents step: more than a code holds.
    krux_text_too_long: "The text is more than a code holds: 1,024 bytes at most.",
    /// Text on the Make step: the sheet sides the contents can take, before the buttons of them.
    krux_sizes: "Size",
        }
    };
}
