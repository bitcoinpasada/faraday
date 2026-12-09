//! The descriptor row (DESIGN §4.5, "Descriptor"; 04 §12.6, K22): a wallet's descriptor as its
//! summary row, "Descriptor" above, the wallet's shape, its keys' fingerprints and its checksum
//! below, the whole row one press that opens the wallet's code (the code sheet titled with the
//! wallet's name, its descriptor whole under the code, with the formats a wallet reads it in). A
//! screen declares the wallet and the press; this words and places the row, so no screen words
//! the summary on its own.

use faraday_kernel::session::{WalletView, descriptor_summary};
use faraday_organisms::content::Block;
use faraday_organisms::{Offered, Shown};
use faraday_strings::Strings;

/// The descriptor row of `wallet`, its press `offered`: what opens the wallet's code.
pub fn descriptor_row<'s, A>(
    wallet: &WalletView,
    s: &Strings,
    offered: Offered<A>,
) -> Block<'s, A> {
    Block::Summary {
        label: Shown::plain(s.descriptor_row_descriptor),
        value: Shown::made(descriptor_summary(wallet, s)),
        offered,
    }
}
