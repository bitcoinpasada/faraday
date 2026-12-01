//! Load ticked: the ticked wallets' descriptions are read by a job, then each wallet goes into
//! the session by `AddKept` (the named way a wallet comes in with no sheet, F254) and each key
//! by `AddKey`, through the paths a typed or scanned key takes; one note counts what loaded
//! (`main`'s `samples_load` and `samples_loaded`).

use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{AddKept, AddKey, WalletSource};
use faraday_kernel::{Ctx, Effects, Job, Line, Public, Show, Worded};
use faraday_port::Text;
use faraday_samples::SAMPLES;
use faraday_strings::EN;

use crate::labels::wallet_name;
use crate::rows::{held, key_input};
use crate::state::Tally;
use crate::{LOAD, Msg, Out, State};

/// What a load that added something says: "Loaded 1 wallet and 3 keys".
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) struct Loaded {
    pub(crate) wallets: usize,
    pub(crate) keys: usize,
}

impl Worded for Loaded {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        let count = |n: usize, one: &str, many: &str| match n {
            0 => None,
            1 => Some(Text::fill(one, &["1"])),
            n => Some(Text::fill(
                many,
                &[&Text::num(u64::try_from(n).unwrap_or(u64::MAX))],
            )),
        };
        let w = count(self.wallets, s.samples_n_wallet, s.samples_n_wallets);
        let k = count(self.keys, s.samples_n_key, s.samples_n_keys);
        let what = match (w, k) {
            (Some(w), Some(k)) => Text::fill(s.samples_loaded_pair, &[&w, &k]),
            (w, k) => w.or(k).unwrap_or_default(),
        };
        Line::Filled(Text::fill(s.samples_loaded, &[&what]))
    }
}

/// The front half of Load ticked: reads which wallets are ticked and starts the job that reads
/// their descriptions. The sheet closes; the rows stay for the keys.
pub(crate) fn begin(state: &mut State) -> Effects<Msg, Out> {
    let wallets: Vec<usize> = state
        .wallets()
        .iter()
        .filter(|r| r.ticked && !r.loaded)
        .map(|r| r.sample)
        .collect();
    state.set_menu(None);
    *state.tally() = Some(Tally {
        pending: 0,
        wallets: 0,
        keys: 0,
        first: None,
    });
    Effects::none().job(read_job(wallets))
}

/// The job that reads the ticked wallets' descriptions: public data, so nothing secret crosses
/// to the worker (`main`'s `LoadJob`).
fn read_job(wallets: Vec<usize>) -> Job<Msg> {
    Job::new(LOAD, wallets, |wallets, c| {
        Msg::Read(
            wallets
                .into_iter()
                .map(|i| {
                    let policy = SAMPLES
                        .wallets
                        .get(i)
                        .and_then(|w| faraday_intake::wallet::read_wallet(c, w.text).ok());
                    (i, policy)
                })
                .collect(),
        )
    })
}

/// The back half: each ticked wallet read goes into the session, each with the sample keys it
/// uses, then the ticked keys. One already held is skipped, not shown as an error.
pub(crate) fn read(
    state: &mut State,
    read: Vec<(usize, Option<WalletPolicy>)>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if state.tally().is_none() {
        return Effects::none();
    }
    let (_, key_rows) = state.take_rows();
    let mut fx = Effects::none();
    let mut pending = 0usize;
    let mut queued: Vec<usize> = Vec::new();
    let mut key = |fx: Effects<Msg, Out>, i: usize, pending: &mut usize| {
        let Some(k) = SAMPLES.keys.get(i) else {
            return fx;
        };
        if queued.contains(&i) || held(&cx.view, k) {
            return fx;
        }
        let Some(input) = key_input(k) else {
            return fx;
        };
        queued.push(i);
        *pending += 1;
        fx.change(
            AddKey {
                key: input,
                passphrase: None,
            },
            (),
            |(), done| Msg::KeyAdded(done.ok()),
        )
    };
    for (i, policy) in read {
        let Some(w) = SAMPLES.wallets.get(i) else {
            continue;
        };
        if let Some(policy) = policy {
            pending += 1;
            fx = fx.change(
                AddKept {
                    policy,
                    name: Some(wallet_name(&EN, w)),
                    source: WalletSource::Named(Text::of(EN.samples_source)),
                },
                (),
                |(), done| Msg::WalletAdded(done.ok()),
            );
        }
        for fp in w.keys {
            if let Some(at) = SAMPLES.keys.iter().position(|k| k.plain == Some(*fp)) {
                fx = key(fx, at, &mut pending);
            }
        }
    }
    for r in key_rows.iter().filter(|r| r.ticked && !r.loaded) {
        fx = key(fx, r.sample, &mut pending);
    }
    if let Some(t) = state.tally() {
        t.pending = pending;
    }
    if pending == 0 {
        return fx.and(finish(state));
    }
    fx
}

/// One answer of the session to what Load sent: `count` tallies it. The last one ends the load.
pub(crate) fn answered(state: &mut State, count: impl FnOnce(&mut Tally)) -> Effects<Msg, Out> {
    let Some(t) = state.tally() else {
        return Effects::none();
    };
    count(t);
    t.pending = t.pending.saturating_sub(1);
    if t.pending == 0 {
        finish(state)
    } else {
        Effects::none()
    }
}

/// The load is over: one note counts what loaded, and the first wallet it added is shown.
fn finish(state: &mut State) -> Effects<Msg, Out> {
    let Some(t) = state.tally().take() else {
        return Effects::none();
    };
    if t.wallets + t.keys == 0 {
        return Effects::none();
    }
    let fx = Effects::none().note(Loaded {
        wallets: t.wallets,
        keys: t.keys,
    });
    match t.first {
        Some(id) => fx.out(Out::Show(id)),
        None => fx,
    }
}
