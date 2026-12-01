//! Faraday's English words for the stick visit's refusals.

macro_rules! words_stick_visit {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- stick_visit (faraday-stick-visit) -----
    /// Said when a visit is asked for with no stick in.
    stick_visit_no_stick: "No stick is in",
    /// Said when a visit is asked for while a key or a secret is held: a stick is visited with
    /// nothing held.
    stick_visit_secret_held: "Lock first: a stick is visited with nothing held",
    /// Said when Import is pressed on the stick's card while the boot import's list is up.
    stick_visit_import_listing: "Answer the boot stick's import first",
    /// Said in a write's or a read's line: the stick has no room for the file.
    stick_visit_why_no_room: "no room on it",
    /// Said in a write's line: the stick refuses writes.
    stick_visit_why_read_only: "it is read-only",
    /// Said in a write's or a read's line: the file is over what is read or written.
    stick_visit_why_too_large: "it is too large",
    /// Said in a write's or a read's line: the stick or the file went.
    stick_visit_why_gone: "it is no longer there",
    /// Said in a write's or a read's line: any other failure.
    stick_visit_why_other: "it failed",
    /// What a PSBT file is called in a visit's lines.
    stick_visit_kind_psbt: "PSBT",
    /// A size under a thousand bytes in a visit's lines. `{}`: the count.
    stick_visit_size_bytes: "{}\u{a0}B",
        }
    };
}
