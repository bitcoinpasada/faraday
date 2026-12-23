//! **Look further** on the address check (`main`'s `address_find/look.rs`): an address that is none
//! of the first hundred receive and change addresses of any loaded wallet is looked for to a
//! thousand, then ten thousand, in every wallet that was loaded when the look began, a chunk of
//! indices at a time as a job, with how far it has got and **Stop**.

use faraday_bip::bitcoin::secp256k1::Secp256k1;
use faraday_bip::keys::{Fingerprint, Network, ScriptType};
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::session::WalletView;
use faraday_kernel::{FlowMsg, Job, JobKind, Public, Ticket, WalletId};
use faraday_keys::Keys;
use faraday_text::Text;

use crate::accounts::Places;
use crate::check::{CheckMsg, CheckOwn};
use crate::path::DEPTHS;

/// The job that looks through one chunk of indices.
pub const LOOK: JobKind = JobKind("addresses.look");

/// How many indices of each chain one chunk takes.
pub const CHUNK: u32 = 64;

/// Where a look is: an address not found to `looked` indices of each chain, and the look beyond it
/// under way. Public: an address, scripts and wallets' policies.
#[derive(Public)]
pub struct Look {
    /// The script looked for.
    target: Vec<u8>,
    /// The address looked for, as it is shown.
    pub(crate) address: Text,
    /// The wallets looked in, by place, as they were when the look began.
    policies: Vec<WalletPolicy>,
    /// The ids of those wallets.
    loaded: Vec<WalletId>,
    /// The keys loaded when the look began.
    keys: Vec<Fingerprint>,
    /// The wallets' names, by place; past the wallets, the names of the keys whose standard
    /// accounts are looked in.
    names: Vec<Text>,
    /// How many of the places are loaded wallets: the rest are key accounts.
    wallets: usize,
    /// Whether the answer no longer stands beside the keys and wallets loaded (`check_stands`): it
    /// is shown no more, and looks no further.
    stale: bool,
    /// Indices of each chain every wallet is known not to hold it in.
    looked: u32,
    /// The look under way.
    under_way: Option<UnderWay>,
    /// What it was found in, once it was.
    found: Option<Found>,
    /// Whether the address is one of a file's several.
    pub(crate) listed: bool,
}

#[derive(Public, Copy, PartialEq, Eq)]
struct UnderWay {
    depth: u32,
    next: u32,
}

/// The script of a place's addresses.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Script {
    /// A legacy (P2PKH) address.
    Legacy,
    /// A nested SegWit (P2SH-P2WPKH) address.
    Nested,
    /// A native SegWit address.
    Native,
    /// A Taproot address.
    Taproot,
}

impl Script {
    /// The script of a kind of key.
    pub(crate) fn kind(self) -> ScriptType {
        match self {
            Script::Legacy => ScriptType::Legacy,
            Script::Nested => ScriptType::NestedSegwit,
            Script::Native => ScriptType::NativeSegwit,
            Script::Taproot => ScriptType::Taproot,
        }
    }

    pub(crate) fn of(t: ScriptType) -> Script {
        match t {
            ScriptType::Legacy => Script::Legacy,
            ScriptType::NestedSegwit => Script::Nested,
            ScriptType::NativeSegwit => Script::Native,
            ScriptType::Taproot => Script::Taproot,
        }
    }
}

/// Where the address is: the wallet, the chain and the index, and each key's path to it.
#[derive(Public)]
pub struct Found {
    /// The place in the list of places looked through.
    pub place: usize,
    /// The wallet's name, or the key's, when `account`.
    pub name: Text,
    /// Whether the place is a loaded key's standard account, no wallet made from it.
    pub account: bool,
    /// Whether the address is on the change chain.
    pub change: bool,
    /// The address's index on its chain.
    pub index: u32,
    /// The script the place's addresses are of.
    pub script: Script,
    /// Signatures needed and keys, for a place of several keys.
    pub multi: Option<(usize, usize)>,
    /// Each key's fingerprint and the path of the address under it, `m/84h/0h/0h/0/12`.
    pub keys: Vec<(Fingerprint, Text)>,
}

/// What a look's chunk found: the indices it went through to `next`, or the place of a find.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Stepped {
    /// The index the next chunk starts at.
    pub next: u32,
    /// The place, chain and index of a find, when the chunk made one.
    pub found: Option<(usize, bool, u32)>,
}

/// What one chunk of the job takes.
struct Chunk {
    ticket: Ticket,
    policies: Vec<WalletPolicy>,
    target: Vec<u8>,
    start: u32,
    end: u32,
}

impl Look {
    /// A miss at the first depth in `places`.
    pub(crate) fn new(address: Text, target: Vec<u8>, places: &Places<'_>) -> Look {
        let Places {
            wallets,
            keys,
            accounts,
        } = places;
        Look {
            target,
            address,
            policies: wallets
                .iter()
                .map(|w| w.policy.clone())
                .chain(accounts.iter().map(|a| a.policy.clone()))
                .collect(),
            loaded: wallets.iter().map(|w| w.id).collect(),
            keys: keys.all().map(|k| k.fingerprint).collect(),
            names: wallets
                .iter()
                .map(|w| w.name.clone())
                .chain(accounts.iter().map(|a| a.label.clone()))
                .collect(),
            wallets: wallets.len(),
            stale: false,
            looked: DEPTHS[0],
            under_way: None,
            found: None,
            listed: false,
        }
    }

    /// The wallet at `place` holds the address at this chain and index: what it was found in.
    pub(crate) fn found_at(&mut self, place: usize, change: bool, index: u32) {
        let (Some(policy), Some(name)) = (self.policies.get(place), self.names.get(place)) else {
            return;
        };
        let keys = policy
            .keys()
            .iter()
            .filter_map(|k| {
                let path = format!("m/{}/{}/{index}", k.path()?, u8::from(change));
                Some((k.fingerprint()?, Text::of(&path.replace('\'', "h"))))
            })
            .collect();
        self.found = Some(Found {
            place,
            name: name.clone(),
            account: place >= self.wallets,
            script: Script::of(policy.script_type()),
            multi: policy.quorum(),
            change,
            index,
            keys,
        });
        self.under_way = None;
    }

    /// The loaded wallet at a place of the look, when the place is a wallet.
    pub(crate) fn wallet_at(&self, place: usize) -> Option<WalletId> {
        self.loaded.get(place).copied()
    }

    /// The policy at a place of the look, a wallet's or a key account's.
    pub(crate) fn policy_at(&self, place: usize) -> Option<&WalletPolicy> {
        self.policies.get(place)
    }

    pub(crate) fn found(&self) -> Option<&Found> {
        self.found.as_ref()
    }

    /// How many places are wallets and how many are key accounts.
    pub(crate) fn counts(&self) -> (usize, usize) {
        (self.wallets, self.policies.len() - self.wallets)
    }

    /// The name of the first place: the one wallet, when only one was looked in.
    pub(crate) fn first_name(&self) -> Option<&Text> {
        self.names.first()
    }

    pub(crate) fn looked(&self) -> u32 {
        self.looked
    }

    /// How far the look under way is, and its depth.
    pub(crate) fn progress(&self) -> Option<(u32, u32)> {
        self.under_way.map(|u| (u.next, u.depth))
    }

    pub(crate) fn running(&self) -> bool {
        self.under_way.is_some()
    }

    /// Whether a key or a wallet that came or went took the answer's ground away.
    pub(crate) fn stale(&self) -> bool {
        self.stale
    }

    /// The depths still offered: those past what was looked at, with nothing found.
    pub(crate) fn offered(&self) -> impl Iterator<Item = (u8, u32)> + '_ {
        let open = self.found.is_none();
        DEPTHS
            .iter()
            .enumerate()
            .filter(move |&(_, &d)| open && d > self.looked)
            .map(|(i, &d)| (i as u8, d))
    }

    /// A key or a wallet came or went: whether the answer still stands beside the ones loaded now.
    /// A find stands while the wallet, or the key of the account, it was found in is loaded; a miss
    /// only while every wallet and key is one it was looked for in. An answer that fell once does
    /// not stand again: the address is looked for anew.
    pub(crate) fn check_stands(&mut self, wallets: &[WalletView], keys: &Keys) {
        let stands = match &self.found {
            Some(f) if f.account => f.keys.iter().all(|(fp, _)| keys.position(*fp).is_some()),
            Some(f) => self
                .wallet_at(f.place)
                .is_some_and(|id| wallets.iter().any(|w| w.id == id)),
            None => {
                wallets.iter().map(|w| w.id).eq(self.loaded.iter().copied())
                    && keys
                        .all()
                        .map(|k| k.fingerprint)
                        .eq(self.keys.iter().copied())
            }
        };
        self.stale |= !stands;
    }

    /// A look to the depth at `i` starts where the last one ended, when nothing is under way, the
    /// depth is past what was looked at, nothing is found and the answer stands.
    pub(crate) fn begin(&mut self, i: u8, ticket: Ticket) -> Option<Job<CheckMsg>> {
        let depth = *DEPTHS.get(usize::from(i))?;
        if self.under_way.is_some() || depth <= self.looked || self.found.is_some() || self.stale {
            return None;
        }
        self.under_way = Some(UnderWay {
            depth,
            next: self.looked,
        });
        self.chunk(ticket)
    }

    /// The look under way ends where it is, the indices it went through kept as looked.
    pub(crate) fn stop(&mut self) {
        if let Some(u) = self.under_way.take() {
            self.looked = self.looked.max(u.next);
        }
    }

    /// A chunk's answer: a find ends the look; otherwise the next chunk, or the depth is done.
    pub(crate) fn stepped(&mut self, step: Stepped, ticket: Ticket) -> Option<Job<CheckMsg>> {
        let u = self.under_way?;
        if let Some((place, change, index)) = step.found {
            self.found_at(place, change, index);
            return None;
        }
        if step.next >= u.depth {
            self.looked = u.depth;
            self.under_way = None;
            return None;
        }
        self.under_way = Some(UnderWay {
            depth: u.depth,
            next: step.next.max(u.next),
        });
        self.chunk(ticket)
    }

    fn chunk(&self, ticket: Ticket) -> Option<Job<CheckMsg>> {
        let u = self.under_way?;
        let input = Chunk {
            ticket,
            policies: self.policies.clone(),
            target: self.target.clone(),
            start: u.next,
            end: u.next.saturating_add(CHUNK).min(u.depth),
        };
        Some(Job::new(LOOK, input, run))
    }
}

/// Costs an address derivation for each index of the chunk, on both chains of every wallet: the
/// first place that holds the target, or how far the chunk went.
fn run(chunk: Chunk, c: &Compute) -> CheckMsg {
    let secp = Secp256k1::verification_only();
    let mut next = chunk.start;
    for i in chunk.start..chunk.end {
        for (w, policy) in chunk.policies.iter().enumerate() {
            for change in [false, true] {
                let at = policy.script_at_with(c, &secp, change, i).ok();
                if at.as_ref().map(|s| s.as_bytes()) == Some(chunk.target.as_slice()) {
                    return FlowMsg::Own(CheckOwn::Looked(
                        chunk.ticket,
                        Stepped {
                            next: i,
                            found: Some((w, change, i)),
                        },
                    ));
                }
            }
        }
        next = i + 1;
    }
    FlowMsg::Own(CheckOwn::Looked(
        chunk.ticket,
        Stepped { next, found: None },
    ))
}

impl Look {
    /// Costs an address derivation for each index of the first depth of each place. The first
    /// place that holds `addr` in the first depth, wallets before accounts: the place, the chain
    /// and the index.
    pub(crate) fn first_find(
        &self,
        c: &Compute,
        net: Network,
        addr: &faraday_bip::bitcoin::Address,
    ) -> Option<(usize, bool, u32)> {
        self.policies.iter().enumerate().find_map(|(w, p)| {
            let (change, index) = p.find_address(c, net, addr, DEPTHS[0])?;
            Some((w, change, index))
        })
    }
}
