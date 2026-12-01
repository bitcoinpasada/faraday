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
    /// The eye on a note or bytes an open gave: show them.
    krux_show: "Show",
    /// The eye: hide them.
    krux_hide: "Hide",
    /// The read ended because what the code held (a seed, a code a scanner reads) is not taken here.
    krux_handed: "What the code held is not taken here.",
    /// The code made does not fit one picture.
    krux_too_big: "Too large for one code.",
    /// Contents, closed: a key's words. `{}`: its fingerprint.
    krux_key_sum: "Words of {}",
    /// The session would not open or make a code now (moving, self-test not passed).
    krux_held: "Not now: Faraday is not ready for codes.",
        }
    };
}
