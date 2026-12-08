use faraday_organisms::content::Content;
use faraday_present::PressOf;
use faraday_templates::flow::FlowModel;

use crate::{NewVault, Press};

/// What `present` works out for the screen (04 §2): the list's blocks, or Make a new vault's
/// step-flow model (04 §5). Boxed: the flow's model is large.
pub enum Model<'s> {
    /// The list of vault files and its New vault.
    List(Content<'s, Press>),
    /// Make a new vault, drawn by the step-flow template.
    Create(Box<FlowModel<'s, PressOf<NewVault>>>),
}
