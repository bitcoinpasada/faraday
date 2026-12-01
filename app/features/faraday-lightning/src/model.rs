use faraday_present::PressOf;
use faraday_templates::flow::FlowModel;

use crate::{InvoiceFlow, LightningFlow};

/// What `present` works out for the screen: the step-flow template's model of the page on show
/// (04 §5).
pub enum Model<'s> {
    Lightning(Box<FlowModel<'s, PressOf<LightningFlow>>>),
    Invoice(Box<FlowModel<'s, PressOf<InvoiceFlow>>>),
}
