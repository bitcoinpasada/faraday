use faraday_present::PressOf;
use faraday_templates::flow::FlowModel;

use crate::{CheckFlow, SignFlow};

/// What `present` works out for the screen: the step-flow template's model of the page on show
/// (04 §5).
pub enum Model<'s> {
    Sign(FlowModel<'s, PressOf<SignFlow>>),
    Check(FlowModel<'s, PressOf<CheckFlow>>),
}
