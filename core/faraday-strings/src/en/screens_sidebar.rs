//! Faraday's English words for the screens sidebar area.

macro_rules! words_screens_sidebar {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- sidebar (faraday-core/src/screens/sidebar.rs) -----
    /// Text in `sidebar`. `{}`: `m`, `n`.
    sidebar_count: "{} of {}",
    /// Text in `sidebar`.
    sidebar_single_key: "single key",
        }
    };
}
