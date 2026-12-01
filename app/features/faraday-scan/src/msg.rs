use faraday_kernel::{Message, ScanFor};
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

#[derive(Message)]
pub enum Msg {
    Press(Press),
    /// A parent asks for a scan of this kind: the camera comes on.
    Ask(ScanFor),
    /// The text the camera's decoder read: it goes to the parent, and the camera goes off.
    #[withheld]
    Read(SecretText),
}

impl From<Press> for Msg {
    fn from(_press: Press) -> Msg {
        todo!()
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// The camera on or off.
    Camera(bool),
    /// The text a scan read.
    #[withheld]
    Read(SecretText),
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {}
