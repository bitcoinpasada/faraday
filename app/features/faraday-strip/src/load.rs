//! Load ticked: the ticked wallets' descriptions are read by a job, then each wallet goes into
//! the session by `AddKept` (the named way a wallet comes in with no sheet, F254) and each key
//! by `AddKey`, through the paths a typed or scanned key takes; one note counts what loaded
//! (`main`'s `samples_load` and `samples_loaded`).

use faraday_bip::codex32::Codex32;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{AddKept, AddKey, PutInbox, WalletSource};
use faraday_kernel::{Ctx, Effects, Job, Line, Public, SampleAsk, Show, Worded};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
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

/// A published sample a page asked for (03 §4.4), answered as `main` answered Load sample PSBT on
/// a step that is not What do you have?: the sample spend comes in as a file, so it stands in
/// Files and in the step's own list of what Files holds (`main`'s `sample_psbt_use`), and so does
/// the sample signed message, for Check a signed message's pick. The codex32 worksheet's sample set goes back to the worksheet (`Out::Codex32`), which puts it in.
/// A tool's sample text is answered by a message to the feature that asked, which no path from
/// the strip reaches: nothing is loaded for it, and no page draws a button that asks for it.
pub(crate) fn asked(ask: SampleAsk, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match ask {
        SampleAsk::Spend => match sample_spend(cx) {
            Some(bytes) => Effects::none().change(
                PutInbox {
                    name: Text::of(EN.sample_spend_file),
                    bytes: Bytes::new(bytes.to_vec()),
                },
                (),
                |(), _| Msg::Filed,
            ),
            None => Effects::none(),
        },
        // The sample signed message comes in as a file too, so Check a signed message's pick
        // lists it.
        SampleAsk::Message => Effects::none().change(
            PutInbox {
                name: Text::of(EN.sample_message_file),
                bytes: Bytes::new(SAMPLES.inputs.signed_message.as_bytes().to_vec()),
            },
            (),
            |(), _| Msg::Filed,
        ),
        // BIP 93's second vector's shares, which the worksheet puts in.
        SampleAsk::Codex32 => {
            let set: Vec<Codex32> = SAMPLES
                .keys
                .iter()
                .find(|k| k.name == "sample_codex32_shares")
                .map(|k| {
                    k.parts
                        .iter()
                        .filter_map(|p| Codex32::parse(p).ok())
                        .collect()
                })
                .unwrap_or_default();
            if set.is_empty() {
                Effects::none()
            } else {
                Effects::none().out(Out::Codex32(set))
            }
        }
        // The sample wallets of several keys, and the first with its checksum changed so the
        // refusal is seen, as files: Check a multisig setup's pick lists them (`main`'s
        // `setup_samples`).
        SampleAsk::MultisigSetup => {
            sample_setups()
                .into_iter()
                .fold(Effects::none(), |fx, (name, text)| {
                    fx.change(
                        PutInbox {
                            name,
                            bytes: Bytes::new(text.into_bytes()),
                        },
                        (),
                        |(), _| Msg::Filed,
                    )
                })
        }
        SampleAsk::ToolText(_) => Effects::none(),
    }
}

/// The files Use a sample puts in for Check a multisig setup: each sample wallet of several keys
/// under its number, then the first with the last character of its checksum changed. Public
/// data; costs a checksum.
fn sample_setups() -> Vec<(Text, String)> {
    use faraday_samples::types::SampleKind;
    let multi = || {
        SAMPLES
            .wallets
            .iter()
            .filter(|w| !matches!(w.kind, SampleKind::Single))
    };
    let mut files: Vec<(Text, String)> = multi()
        .enumerate()
        .map(|(n, w)| {
            (
                Text::fill(EN.sample_setup_file, &[&Text::num(n as u64 + 1)]),
                String::from(w.text),
            )
        })
        .collect();
    let broken = multi().next().and_then(|w| {
        let body = w.text.split('#').next()?;
        let sum = faraday_bip::descriptor::descriptor_checksum(body)?;
        let mut sum = String::from_utf8(sum.to_vec()).ok()?;
        let last = if sum.ends_with('q') { 'p' } else { 'q' };
        sum.pop();
        sum.push(last);
        Some((
            Text::of(EN.sample_setup_broken_file),
            format!("{body}#{sum}"),
        ))
    });
    files.extend(broken);
    files
}

/// Costs a wallet read for each sample wallet, once a wallet is loaded. The unsigned spend of
/// the first sample wallet the session holds that has one, else of the first sample wallet that
/// has one (`main`'s `sample_spend`; the strip cannot tell which wallet a step has in hand).
fn sample_spend(cx: &Ctx<'_>) -> Option<&'static [u8]> {
    let have: Vec<Text> = cx
        .view
        .session
        .wallets()
        .iter()
        .map(|w| w.policy.same_text())
        .collect();
    let spends = || SAMPLES.wallets.iter().filter(|w| !w.spend.is_empty());
    let loaded = (!have.is_empty())
        .then(|| {
            spends().find(|w| {
                faraday_intake::wallet::read_wallet(cx.compute, w.text)
                    .is_ok_and(|p| have.iter().any(|h| h.as_str() == p.same_text().as_str()))
            })
        })
        .flatten();
    loaded.or_else(|| spends().next()).map(|w| w.spend)
}
