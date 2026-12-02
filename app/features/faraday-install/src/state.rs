use faraday_kernel::AtLock;

/// What the feature holds across a lock: nothing.
#[derive(AtLock)]
pub struct State {
    #[lock(public)]
    skeleton: (),
}
