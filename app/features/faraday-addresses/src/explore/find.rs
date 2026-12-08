//! Explore's address list and its search (`main`'s `explore/addresses.rs`): the receive and change
//! addresses of the account the explored path is in, a page at a time from any index, and the first
//! hundred, thousand or ten thousand of each chain searched for an address typed or pasted, whole
//! or in part. The addresses are worked out from the account's extended public key as a
//! single-key wallet over it. The search is a job that goes through a chunk of indices and
//! answers under the ticket of the ask that made it.

use faraday_bip::keys::Network as Bitcoin;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::{AtLock, Job, JobKind, Public, Ticket};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::Msg;
use crate::path::PAGE;

/// The job that looks through one chunk of indices.
pub const FIND: JobKind = JobKind("addresses.find");

/// How many indices of each chain one chunk takes.
pub const CHUNK: u32 = 16;

/// The most matches kept, the count goes on.
pub const MATCHES_KEPT: usize = 50;

/// The most characters the search text takes.
pub const QUERY_MAX: usize = 90;

/// One address that holds the search text: where, and which part of it is the text.
#[derive(Public)]
pub struct Match {
    /// Whether the address is on the change chain.
    pub change: bool,
    /// The address's index on its chain.
    pub index: u32,
    /// The address as written.
    pub address: Text,
    /// The bytes of `address` that are the text looked for.
    pub mark: (usize, usize),
}

/// What a chunk found: how far it went, its matches, how many it counted, and whether a match was
/// the whole address, which ends the search there.
#[derive(Public)]
pub struct Step {
    /// The index the next chunk starts at.
    pub next: u32,
    /// The addresses of this chunk that hold the search text.
    pub matches: Vec<Match>,
    /// How many addresses of this chunk matched.
    pub matched: u32,
    /// Whether a match was the whole address.
    pub whole: bool,
}

/// A search under way or done, of one account. The text looked for may be a secret that was typed:
/// a lock wipes it and drops the search. The rest is addresses.
#[derive(AtLock)]
pub struct Search {
    /// What it is a search of: another account drops it.
    #[lock(public)]
    pub(crate) of: super::state::AccountOf,
    #[lock(public)]
    pub(crate) policy: WalletPolicy,
    #[lock(typed)]
    pub(crate) query: SecretText,
    #[lock(public)]
    pub(crate) depth: u32,
    #[lock(public)]
    pub(crate) next: u32,
    #[lock(public)]
    pub(crate) found: Vec<Match>,
    #[lock(public)]
    pub(crate) matched: u32,
}

impl Search {
    pub(crate) fn new(
        of: super::state::AccountOf,
        policy: WalletPolicy,
        query: &str,
        depth: u32,
    ) -> Search {
        Search {
            of,
            policy,
            query: SecretText::of(query),
            depth,
            next: 0,
            found: Vec::new(),
            matched: 0,
        }
    }

    pub(crate) fn running(&self) -> bool {
        self.next < self.depth
    }

    /// The search ends where it is, the indices it went through kept as searched.
    pub(crate) fn stop(&mut self) {
        self.depth = self.next;
    }

    /// A chunk's answer: its matches kept, the next chunk's job unless it ended.
    pub(crate) fn stepped(&mut self, step: Step, net: Bitcoin, ticket: Ticket) -> Option<Job<Msg>> {
        let room = MATCHES_KEPT.saturating_sub(self.found.len());
        self.found.extend(step.matches.into_iter().take(room));
        self.matched = self.matched.saturating_add(step.matched);
        self.next = step.next.max(self.next);
        if step.whole {
            self.depth = self.next;
        }
        self.chunk(net, ticket)
    }

    /// The job of the chunk at `next`, none once the search is done.
    pub(crate) fn chunk(&self, net: Bitcoin, ticket: Ticket) -> Option<Job<Msg>> {
        if !self.running() {
            return None;
        }
        let input = Chunk {
            ticket,
            policy: self.policy.clone(),
            net,
            query: self.query.clone(),
            start: self.next,
            end: self.next.saturating_add(CHUNK).min(self.depth),
        };
        Some(Job::new(FIND, input, run))
    }
}

struct Chunk {
    ticket: Ticket,
    policy: WalletPolicy,
    net: Bitcoin,
    query: SecretText,
    start: u32,
    end: u32,
}

fn bech32(address: &str) -> bool {
    address.starts_with("bc1") || address.starts_with("tb1") || address.starts_with("bcrt1")
}

/// Where `query` lies in `address`: as typed, or where the address is bech32 (which is one case),
/// whatever its case.
pub(crate) fn mark(query: &str, address: &str) -> Option<(usize, usize)> {
    if query.is_empty() {
        return None;
    }
    let range = |q: &str, a: &str| a.find(q).map(|i| (i, i + q.len()));
    range(query, address).or_else(|| {
        if bech32(address) {
            range(
                &faraday_text::Text::ascii_lowercase(query),
                &faraday_text::Text::ascii_lowercase(address),
            )
        } else {
            None
        }
    })
}

fn whole(query: &str, address: &str) -> bool {
    address == query || (bech32(address) && address.eq_ignore_ascii_case(query))
}

/// The address at `change`/`index` of the account `policy` is over.
pub(crate) fn address(
    c: &Compute,
    policy: &WalletPolicy,
    net: Bitcoin,
    change: bool,
    index: u32,
) -> Text {
    policy
        .address_at(c, net, change, index)
        .map_or_else(|_| Text::new(), |a| faraday_text::text!("{}", a))
}

/// Costs an address derivation for each index of the chunk, on both chains. Its matches and how
/// far it went.
fn run(chunk: Chunk, c: &Compute) -> Msg {
    let mut step = Step {
        next: chunk.start,
        matches: Vec::new(),
        matched: 0,
        whole: false,
    };
    for i in chunk.start..chunk.end {
        for change in [false, true] {
            let a = address(c, &chunk.policy, chunk.net, change, i);
            let Some(m) = mark(chunk.query.as_str(), a.as_str()) else {
                continue;
            };
            step.matched += 1;
            let ends = whole(chunk.query.as_str(), a.as_str());
            if step.matches.len() < MATCHES_KEPT {
                step.matches.push(Match {
                    change,
                    index: i,
                    address: a,
                    mark: m,
                });
            }
            if ends {
                step.next = i + 1;
                step.whole = true;
                return Msg::Found(chunk.ticket, step);
            }
        }
        step.next = i + 1;
    }
    Msg::Found(chunk.ticket, step)
}

/// Costs an address derivation for each of a page of the list: the addresses of `change` from
/// `from`, ten.
pub(crate) fn page(
    c: &Compute,
    policy: &WalletPolicy,
    net: Bitcoin,
    change: bool,
    from: u32,
) -> Vec<(u32, Text)> {
    let end = from.saturating_add(PAGE).min(1 << 31);
    (from..end)
        .map(|i| (i, address(c, policy, net, change, i)))
        .collect()
}
