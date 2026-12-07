//! Faraday's English words for the calculators.

macro_rules! words_calculators {
    ([$next:ident $($rest:ident)*] $($acc:tt)*) => {
        $next! {
            [$($rest)*]
            $($acc)*
    // ----- calculators (app/features/faraday-calculators) -----
    /// Note when a held file is no longer in Files as a calculator asks for it.
    calculators_file_gone: "That file is no longer in Files",
    /// Note when Take to Wallets did not add the wallet.
    calculators_not_added: "Not added to Wallets",
    /// Note when Take to Wallets holds a wallet of several keys, which Wallets confirms.
    calculators_confirm_in_wallets: "A wallet of several keys is confirmed in Wallets, not from here",
    /// Your choices: the Input's text was typed or pasted.
    calculators_typed: "Typed",
    /// Your choices: the Input's text is a scan's.
    calculators_scanned: "Scanned",
        }
    };
}
