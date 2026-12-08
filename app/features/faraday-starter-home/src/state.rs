use faraday_kernel::AtLock;
use faraday_port::Text;

#[derive(AtLock)]
/// What Home keeps: nothing here is a secret, and nothing is kept in a file (§5.1): the
/// checklist is read live from the facts each time Home is drawn.
pub struct State {
    /// BitLocker is on on the system drive, as last read.
    #[lock(public)]
    pub(crate) bitlocker_on: bool,
    /// The items of concern let through until the app is closed, by id.
    #[lock(public)]
    pub(crate) let_through: Vec<Text>,
    /// The person said they have the other encryption product's rescue disk or password.
    #[lock(public)]
    pub(crate) rescue_confirmed: bool,
    /// The restart from the stick was tried and did not happen.
    #[lock(public)]
    pub(crate) stick_restart_failed: bool,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            bitlocker_on: false,
            let_through: Vec::new(),
            rescue_confirmed: false,
            stick_restart_failed: false,
        }
    }
}
