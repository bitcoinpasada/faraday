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
    /// The read ended because what the code held (a secret or a code a scanner reads) is not taken
    /// here: {} is what it is ("An account key").
    krux_handed: "{} is not taken here.",
    /// A wallet description a scan or a Krux code held was not loaded: {} is why.
    read_not_loaded: "Not loaded: {}",
    /// The code made does not fit one picture.
    krux_too_big: "Too large for one code.",
    /// The session would not open or make a code now (moving, self-test not passed).
    krux_held: "Not now: Faraday is not ready for codes.",
    /// The toast when the code's picture, or its file, is put in the Outbox. `{}`: the name it has.
    krux_saved: "{} is in the Outbox.",
    /// The toast when the Outbox would not take the code's files.
    krux_not_saved: "The code is not in the Outbox.",
    /// A line of the Code card: a name and its value. `{}`: the name; the value.
    krux_pair: "{}: {}",
    /// The line for contents no sheet takes. `{}`: the largest sheet's side, as "37 × 37".
    krux_no_sheet: "By hand: No · Largest: {}",
    /// Continue on the Code card while Check my code asks the passphrase.
    krux_check: "Check",
    /// Skip, on Check my code.
    krux_check_skip: "Skip",
    /// Check my code: the code did not open under that passphrase.
    krux_check_failed: "The code did not open with that passphrase.",
    /// Check my code: the code opened and is not what it was made from.
    krux_check_other: "The code opened and holds something else.",
        }
    };
}
