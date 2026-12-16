use faraday_kernel::AtLock;
use faraday_port::Text;

#[derive(AtLock)]
/// The feature's own state: the guide the reading sheet shows, by its id or place.
pub struct State {
    #[lock(public)]
    pub(crate) open: Option<Text>,
}
