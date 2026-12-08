use faraday_kernel::AtLock;
use faraday_port::Text;

#[derive(AtLock)]
/// The feature's own state: the guide page open, by its place, or the list.
pub struct State {
    #[lock(public)]
    pub(crate) open: Option<Text>,
}
