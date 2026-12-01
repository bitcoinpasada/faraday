//! Why the session refused the key added, kept as plain facts (`main`'s `Refusal::text`).

use faraday_bip::keys::{Fingerprint, Network};
use faraday_kernel::Public;
use faraday_text::Text;

/// Why the session refused the key added: the facts `main` worded, kept public.
#[derive(Public)]
pub enum Why {
    /// A stick is in the way.
    Stick,
    Duplicate(Fingerprint),
    Words(Text),
    NotAllowed(Text),
    Network(Network, Network),
    Other,
}

impl Why {
    pub(crate) fn of(refusal: &faraday_keys::Refusal) -> Why {
        use faraday_keys::Refusal as R;
        match refusal {
            R::StickAttached(_) => Why::Stick,
            R::Duplicate(fp) => Why::Duplicate(*fp),
            R::Words(t) => Why::Words(t.clone()),
            R::NotAllowed(t) => Why::NotAllowed(t.clone()),
            R::Network { offered, loaded } => Why::Network(*offered, *loaded),
            _ => Why::Other,
        }
    }
}
