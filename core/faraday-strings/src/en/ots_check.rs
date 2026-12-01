//! Faraday's English words for Check a timestamp that are new to the port, beside the lines
//! `sweep.rs` already holds for it.

macro_rules! words_ots_check {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    /// Check a timestamp: a file chosen is no longer held.
    ots_file_gone: "That file is no longer in Files",
    /// Check a timestamp: a file that may hold a secret is not offered.
    ots_file_secret: "That file may hold a secret and is not read here",
    /// Check a timestamp: the refusal of a press while a file is read or hashed.
    ots_busy: "Reading the file",
    /// Check a timestamp: the loaded network has no block header rules.
    ots_unknown_network: "This network has no block header rules here",
    /// Check a timestamp: the button on the Result that starts again.
    ots_another: "Check another timestamp",
        }
    };
}
