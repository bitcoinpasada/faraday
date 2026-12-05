//! A file that holds several addresses (`main`'s `address_check/file.rs`): each is read and
//! checked against the first hundred receive and change addresses of every loaded wallet, derived
//! once for the whole list.

use std::collections::HashMap;

use faraday_bip::bitcoin::secp256k1::Secp256k1;
use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_kernel::Public;
use faraday_kernel::session::WalletView;
use faraday_text::Text;

use crate::accounts::Account;
use crate::look::Look;
use crate::path::DEPTHS;
use crate::read::{Unread, address_read};

/// What one address of the list came to.
#[derive(Public)]
pub enum Outcome {
    /// The text is address-like and refused.
    Unread(Unread),
    /// The address, checked: found, or missed with the look further to offer.
    Checked(Box<Look>),
}

/// One address of the list, as written.
#[derive(Public)]
pub struct Row {
    /// The address as written.
    pub address: Text,
    /// What the check answered for it.
    pub outcome: Outcome,
}

/// The addresses of a file that held several.
#[derive(Public)]
pub struct Listed {
    /// How many different addresses the file holds, past the ones read.
    pub total: usize,
    /// The addresses read from the file.
    pub rows: Vec<Row>,
    /// The row whose answer is on show.
    pub shown: Option<usize>,
}

/// Costs `DEPTHS[0] + 1` address derivations for each chain of each wallet, then a read for each
/// address. The rows of `addresses`: a text that is no address is no row.
pub(crate) fn listed(
    c: &Compute,
    wallets: &[WalletView],
    accounts: &[Account],
    net: Network,
    addresses: &[String],
    total: usize,
) -> Listed {
    let secp = Secp256k1::verification_only();
    let mut owned: HashMap<Vec<u8>, (usize, bool, u32)> = HashMap::new();
    let policies = wallets
        .iter()
        .map(|w| &w.policy)
        .chain(accounts.iter().map(|a| &a.policy));
    for (place, policy) in policies.enumerate() {
        for index in 0..=DEPTHS[0] {
            for change in [false, true] {
                if let Ok(s) = policy.script_at_with(c, &secp, change, index) {
                    owned
                        .entry(s.into_bytes())
                        .or_insert((place, change, index));
                }
            }
        }
    }
    let rows = addresses
        .iter()
        .filter_map(|text| {
            let address = Text::of(text);
            let outcome = match address_read(text, net)? {
                Err(why) => Outcome::Unread(why),
                Ok(addr) => {
                    let target = addr.script_pubkey().into_bytes();
                    let mut look = Look::new(
                        Text::of(&addr.to_string()),
                        target.clone(),
                        wallets,
                        accounts,
                    );
                    look.listed = true;
                    if let Some(&(place, change, index)) = owned.get(&target) {
                        look.found_at(place, change, index);
                    }
                    Outcome::Checked(Box::new(look))
                }
            };
            Some(Row { address, outcome })
        })
        .collect();
    Listed {
        total,
        rows,
        shown: None,
    }
}
