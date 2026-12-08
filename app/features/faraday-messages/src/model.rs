use faraday_present::PressOf;
use faraday_templates::flow::FlowModel;

use crate::{CheckFlow, SignFlow};

/// What `present` works out for the screen: the step-flow template's model of the page on show
/// (04 §5). Boxed: each flow's model is large, and the page body that holds this one is not.
pub enum Model<'s> {
    /// The sign flow's model.
    Sign(Box<FlowModel<'s, PressOf<SignFlow>>>),
    /// The check flow's model.
    Check(Box<FlowModel<'s, PressOf<CheckFlow>>>),
}
