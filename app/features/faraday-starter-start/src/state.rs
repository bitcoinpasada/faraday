use faraday_kernel::AtLock;
use faraday_port::Text;

#[derive(AtLock)]
/// The feature's own state.
pub struct State {
    /// The TVs and KVM switches let through until the app is closed, by id.
    #[lock(public)]
    pub(crate) let_through: Vec<Text>,
    /// A wireless display shows the screen, as last reported.
    #[lock(public)]
    pub(crate) wireless_display: bool,
    /// A remote session shows the screen, as last reported.
    #[lock(public)]
    pub(crate) remote_session: bool,
    /// Continue anyway was pressed on a wireless display or a remote session.
    #[lock(public)]
    pub(crate) anyway: bool,
    /// A restart was asked and has not answered.
    #[lock(public)]
    pub(crate) restarting: bool,
    /// Why the last restart did not happen.
    #[lock(public)]
    pub(crate) failed: Option<Text>,
}
