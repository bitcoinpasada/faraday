//! The key block (DESIGN §4, "Key block"; F286; 04 §12.6, K22): the keys of a wallet of more than
//! one key, one entry each: "Key 2 · fingerprint · path", the path whole (wrapped, never cut)
//! with its state under it, the extended public key whole beneath, and under them all how many
//! are not checked. A flow declares each
//! key's facts and the press that ticks it; this draws the entries, so no screen words a key's
//! state or places its extended key on its own.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::View;
use faraday_kernel::session::WalletView;
use faraday_organisms::content::Block;
use faraday_organisms::{AddressModel, CautionModel, CautionSize, Offered, RowModel, Shown};
use faraday_strings::Strings;
use faraday_text::Text;

/// What vouches for a key of the wallet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyState {
    /// A key loaded here, at its path: the wallet's key is its own.
    Yours,
    /// The same, at a single-key account's path (BIP 44, 49, 84, 86): "· your single-key account".
    YoursSingle,
    /// A key loaded here, at its path, whose backup is not done: it signs once it is.
    YoursWaiting,
    /// The same, at a single-key account's path.
    YoursSingleWaiting,
    /// The person ticked it as compared with its own device.
    Checked,
    /// Nothing vouches for it.
    Unchecked,
    /// The fingerprint is a loaded key's; the key at the path is not.
    Wrong,
}

impl KeyState {
    /// Whether a key loaded here or the person vouches for the key.
    #[must_use]
    pub fn vouched(self) -> bool {
        !matches!(self, KeyState::Unchecked | KeyState::Wrong)
    }
}

/// One key of the wallet as the block lists it. Nothing here is a secret.
pub struct KeyEntry<A> {
    /// The key's place in the wallet, from 1.
    pub number: usize,
    /// Its fingerprint, where its origin names one.
    pub fingerprint: Option<Fingerprint>,
    /// Its path, where its origin names one.
    pub path: Option<Text>,
    /// The extended public key whole.
    pub xpub: Text,
    /// What vouches for it.
    pub state: KeyState,
    /// The press that ticks or unticks it, where the screen keeps ticks: taken only by a key
    /// nothing else vouches for (Not checked or Checked by you).
    pub tick: Offered<A>,
}

/// Every key's entry, then the count of those not checked (none while a red mark stands and no
/// key is unchecked). A lookup.
pub fn entries<'s, A: Clone>(s: &'static Strings, keys: Vec<KeyEntry<A>>) -> Vec<Block<'s, A>> {
    entries_marked(s, keys, &[])
}

/// [`entries`] with the keys at the places of `this_seed` (counted from 0) marked "This seed"
/// under their entry, in the good tone: the seed a check was given is that cosigner's key. A
/// lookup.
pub fn entries_marked<'s, A: Clone>(
    s: &'static Strings,
    keys: Vec<KeyEntry<A>>,
    this_seed: &[usize],
) -> Vec<Block<'s, A>> {
    let not_checked = keys
        .iter()
        .filter(|k| k.state == KeyState::Unchecked)
        .count();
    let mut blocks = Vec::new();
    for (place, k) in keys.into_iter().enumerate() {
        let mut head = Text::fill(s.mscheck_key, &[Text::num(k.number as u64).as_str()]);
        if let Some(fp) = k.fingerprint {
            head.push_str(" · ");
            head.push_str(faraday_organisms::fp_text(fp.0).as_str());
        }
        if let Some(path) = k.path.as_ref().filter(|p| !p.as_str().is_empty()) {
            head.push_str(" · ");
            head.push_str(path.as_str());
        }
        let state = match k.state {
            KeyState::Yours => Text::of(s.mscheck_yours),
            KeyState::YoursSingle => Text::of(s.mscheck_yours_single),
            KeyState::YoursWaiting => Text::of(s.mscheck_yours_waiting),
            KeyState::YoursSingleWaiting => Text::of(s.mscheck_yours_waiting_single),
            KeyState::Checked => Text::of(s.keycheck_checked),
            KeyState::Unchecked => Text::of(s.keycheck_unchecked),
            KeyState::Wrong => Text::fill(
                s.mscheck_wrong_key,
                &[
                    k.fingerprint
                        .map(|f| faraday_organisms::fp_text(f.0))
                        .unwrap_or_default()
                        .as_str(),
                    k.path.as_ref().map_or("", |p| p.as_str()),
                ],
            ),
        };
        // A press anywhere on the entry ticks it: on its row and on its extended key alike.
        let tick = if matches!(k.state, KeyState::Unchecked | KeyState::Checked) {
            k.tick
        } else {
            Offered::No
        };
        // The path stands in the head, in the mono face and never cut: a person compares it with
        // the key's own device, and a path of sixteen steps wraps to as many lines as it needs.
        blocks.push(Block::Rows(vec![RowModel {
            headline: Shown::made(head),
            supporting: Shown::made(state),
            trailing: None,
            offered: tick.clone(),
            chosen: k.state.vouched(),
            whole: true,
            chevron: false,
        }]));
        blocks.push(Block::Address(
            AddressModel {
                label: Shown::plain(""),
                address: Shown::made(k.xpub),
                mark: None,
            },
            tick,
        ));
        if this_seed.contains(&place) {
            blocks.push(Block::Good(CautionModel {
                text: Shown::plain(s.mscheck_this_seed),
                size: CautionSize::Body,
            }));
        }
    }
    match not_checked {
        0 => {}
        1 => blocks.push(Block::Heading(Shown::plain(s.keycheck_line_one))),
        n => blocks.push(Block::Heading(Shown::made(Text::fill(
            s.keycheck_line_many,
            &[Text::num(n as u64).as_str()],
        )))),
    }
    blocks
}

/// The block where it stands on a review (Spend's Review): nothing for a wallet of one key, one
/// **Every key checked** line once no key is unchecked and none is wrong, else [`entries`]. A
/// lookup.
pub fn block<'s, A: Clone>(s: &'static Strings, keys: Vec<KeyEntry<A>>) -> Vec<Block<'s, A>> {
    if keys.len() < 2 {
        return Vec::new();
    }
    if keys.iter().all(|k| k.state.vouched()) {
        return vec![Block::Good(CautionModel {
            text: Shown::plain(s.keycheck_line_all),
            size: CautionSize::Body,
        })];
    }
    entries(s, keys)
}

/// The caution over a wallet's receive addresses (`main`'s `keys_caution`): how many of its keys
/// neither a key loaded here nor the person's tick vouches for; nothing while none is, nor for a
/// wallet of one key. A key under a loaded fingerprint that is not that key's is the key block's to
/// say, as it is wrong and not unchecked. A lookup.
#[must_use]
pub fn over_addresses<'s, A>(
    view: &View<'_>,
    wallet: &WalletView,
    s: &Strings,
) -> Option<Block<'s, A>> {
    let keys = wallet.policy.keys();
    if keys.len() < 2 {
        return None;
    }
    let loaded = |k: &faraday_bip::policy::PolicyKey| {
        let fp = k.fingerprint().filter(|_| k.path().is_some());
        fp.is_some_and(|fp| view.session.keys().position(fp).is_some())
    };
    let each = keys.iter().enumerate();
    let text = match each
        .filter(|(i, k)| !loaded(k) && !wallet.ticked(*i))
        .count()
    {
        0 => return None,
        1 => Shown::plain(s.keycheck_receive_one),
        n => Shown::made(Text::fill(
            s.keycheck_receive_many,
            &[Text::num(n as u64).as_str()],
        )),
    };
    Some(Block::Caution(CautionModel {
        text,
        size: CautionSize::Body,
    }))
}
