use faraday_present::PressOf;
use faraday_templates::flow::FlowModel;

use crate::{InvoiceFlow, LightningFlow};

/// What `present` works out for the screen: the step-flow template's model of the page on show
/// (04 §5).
pub enum Model<'s> {
    /// The Lightning keys flow's model.
    Lightning(Box<FlowModel<'s, PressOf<LightningFlow>>>),
    /// The invoice flow's model.
    Invoice(Box<FlowModel<'s, PressOf<InvoiceFlow>>>),
}
