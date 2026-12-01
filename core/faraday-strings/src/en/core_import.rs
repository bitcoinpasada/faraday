//! Faraday's English words for the Bitcoin Core wallet import's own buttons; its other words are
//! the `core_wallet_*` ones in `sweep.rs` and `wallet.rs`.

macro_rules! words_core_import {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- core_import (faraday-core-import) -----
    /// Read a Bitcoin Core wallet: the Result card's button that starts again with no file chosen.
    core_import_another: "Another",
        }
    };
}
