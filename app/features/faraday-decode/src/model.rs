use faraday_templates::flow::FlowModel;
use faraday_text::Text;

use crate::Press;

/// What `present` works out for the screen (04 §2): the step-flow template's model of Decode's
/// flow. Drawing reads it and works nothing out.
pub type Model<'s> = Box<FlowModel<'s, Press>>;

/// One row of the inputs or outputs.
pub(crate) struct Row {
    /// An outpoint or an address, whole.
    pub head: Text,
    /// What is under it.
    pub under: Text,
    /// The amount, when the row has one.
    pub amount: Option<Text>,
    /// An output's "whose" line under its row: a payment away from the loaded wallets is a
    /// warning, one back to a wallet is good (`Tone`); none for an input.
    pub whose: Option<(Text, Tone)>,
    /// The head is an address in groups of four: in the mono face, never cut.
    pub whole: bool,
}

/// Whose a payment is, as its row shows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tone {
    /// A payment back to a wallet held here.
    Ours,
    /// A payment away from the wallets held here.
    Away,
}

/// A transaction taken apart, as the Result card draws it.
pub(crate) struct Apart<'s> {
    /// Where the transaction came from.
    pub source: Text,
    /// Label, value, whether the value is in the mono face.
    pub facts: Vec<(&'static str, Text, bool)>,
    /// The heading over the inputs.
    pub inputs_heading: Text,
    /// The input rows.
    pub inputs: Vec<Row>,
    /// The heading over the outputs.
    pub outputs_heading: Text,
    /// The output rows.
    pub outputs: Vec<Row>,
    /// The hex, when it is shown: worked out when the transaction was decoded.
    pub hex: Option<&'s Text>,
    /// Whether the hex is shown.
    pub hex_shown: bool,
}

/// What `present` works out for Check a signer's page: the step-flow template's model of its
/// flow.
pub type SignerModel<'s> = Box<FlowModel<'s, crate::SignerOf>>;

/// What `present` works out for the Nonce check's page: the step-flow template's model of its
/// flow.
pub type NonceModel<'s> = Box<FlowModel<'s, crate::NonceOf>>;
