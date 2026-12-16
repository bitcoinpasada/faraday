/// The page under the sheets: one variant per page.
pub enum Body<'s> {
    /// The key gen page's model.
    KeyGen(faraday_keygen::Model<'s>),
    /// The randomness page's model.
    Randomness(faraday_randomness::Model<'s>),
    /// The entry page's model.
    Entry(faraday_add_key::Model<'s>),
    /// The kef tool page's model.
    KefTool(faraday_krux::Model<'s>),
    /// The bip85 page's model.
    Bip85(faraday_bip85::Model<'s>),
    /// The convert page's model.
    Convert(faraday_convert::Model<'s>),
    /// The vanity page's model.
    Vanity(faraday_vanity::Model<'s>),
}

/// The sheets over a page.
pub enum Over<'s> {
    /// The codex shares sheet's model.
    CodexShares(faraday_codex_shares::Model<'s>),
    /// The sheet that opens a Krux code.
    Krux(
        Box<
            faraday_organisms::sheet::DialogModel<'s, faraday_present::PressOf<faraday_krux::Krux>>,
        >,
    ),
    /// The secure boot sheet's model.
    SecureBoot(faraday_secure_boot::Model<'s>),
}
