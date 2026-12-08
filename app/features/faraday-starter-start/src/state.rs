use faraday_kernel::AtLock;

#[derive(AtLock)]
/// The feature's own state.
pub struct State {
    #[lock(public)]
    skeleton: (),
}
