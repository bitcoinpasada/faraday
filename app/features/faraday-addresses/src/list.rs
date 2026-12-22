//! A file that holds several addresses (`main`'s `address_check/file.rs`): each is read and
//! checked against the first hundred receive and change addresses of every loaded wallet, derived
//! once for the whole list.

use std::collections::HashMap;

use faraday_bip::bitcoin::secp256k1::Secp256k1;
use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_kernel::Public;
use faraday_text::Text;

use crate::accounts::Places;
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

/// The first addresses of every place, by script: the place, the chain and the index of each.
type Owned = HashMap<Vec<u8>, (usize, bool, u32)>;

/// Costs `DEPTHS[0] + 1` address derivations for each chain of each place.
fn owned(c: &Compute, places: &Places<'_>) -> Owned {
    let secp = Secp256k1::verification_only();
    let mut owned = Owned::new();
    let policies = places
        .wallets
        .iter()
        .map(|w| &w.policy)
        .chain(places.accounts.iter().map(|a| &a.policy));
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
    owned
}

/// What the address written as `text` comes to in `places`; none for a text that is no address.
fn outcome(text: &str, net: Network, places: &Places<'_>, owned: &Owned) -> Option<Outcome> {
    Some(match address_read(text, net)? {
        Err(why) => Outcome::Unread(why),
        Ok(addr) => {
            let target = addr.script_pubkey().into_bytes();
            let mut look = Look::new(Text::of(&addr.to_string()), target.clone(), places);
            look.listed = true;
            if let Some(&(place, change, index)) = owned.get(&target) {
                look.found_at(place, change, index);
            }
            Outcome::Checked(Box::new(look))
        }
    })
}

/// Costs `DEPTHS[0] + 1` address derivations for each chain of each place, then a read for each
/// address. The rows of `addresses`: a text that is no address is no row.
pub(crate) fn listed(
    c: &Compute,
    places: &Places<'_>,
    net: Network,
    addresses: &[String],
    total: usize,
) -> Listed {
    let owned = owned(c, places);
    let rows = addresses
        .iter()
        .filter_map(|text| {
            Some(Row {
                address: Text::of(text),
                outcome: outcome(text, net, places, &owned)?,
            })
        })
        .collect();
    Listed {
        total,
        rows,
        shown: None,
    }
}

impl Listed {
    /// Whether an answer of the list no longer stands beside the keys and wallets loaded.
    pub(crate) fn stale(&self) -> bool {
        self.rows
            .iter()
            .any(|r| matches!(&r.outcome, Outcome::Checked(look) if look.stale()))
    }

    /// Costs what [`listed`] costs. The addresses whose answer no longer stands are looked for
    /// again; the others keep theirs, a find past the first hundred too.
    pub(crate) fn again(&mut self, c: &Compute, places: &Places<'_>, net: Network) {
        let owned = owned(c, places);
        for row in &mut self.rows {
            if matches!(&row.outcome, Outcome::Checked(look) if look.stale())
                && let Some(now) = outcome(row.address.as_str(), net, places, &owned)
            {
                row.outcome = now;
            }
        }
    }
}
