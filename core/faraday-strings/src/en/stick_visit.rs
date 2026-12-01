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
        }
    };
}
