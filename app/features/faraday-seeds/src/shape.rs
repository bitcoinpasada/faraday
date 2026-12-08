//! The seeds piece's state: the wallet's shape, which seeds fill which slots, and what is typed
//! for each cosigner (`main`'s `seeds::SeedsState`). It holds no seed material: the seeds live in
//! the session's key store and are named here by fingerprint, which is public.

use faraday_bip::keys::Network;
use faraday_kernel::{AtLock, Holds, Public};
use faraday_text::Text;

use crate::kind::{MULTI, NewKind, SINGLE, normal_path};

/// The most keys a wallet made here has.
pub const MAX_KEYS: usize = 15;

/// The most characters a cosigner's box or the custom path box takes.
pub const BOX_MAX: usize = 400;

/// Where typing goes.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Focus {
    /// A cosigner's account key box, by its place among the cosigners.
    Cosigner(u8),
    /// The custom path box.
    Path,
}

/// The piece's state.
#[derive(Public, Default)]
pub struct Shape {
    /// The seeds taken into the flow, by fingerprint, in order.
    pub(crate) keys: Vec<[u8; 4]>,
    /// The loaded keys ticked to be used, in the order ticked.
    pub(crate) ticked: Vec<[u8; 4]>,
    /// The wallet's shape is shown, after the seeds.
    pub(crate) shaping: bool,
    /// Signatures needed.
    pub(crate) m: usize,
    /// Keys in the wallet.
    pub(crate) n: usize,
    /// The kind.
    pub(crate) kind: NewKind,
    /// The account on the kind's standard path.
    pub(crate) account: u32,
    /// A path typed in, in place of the standard one.
    pub(crate) custom: Option<Text>,
    /// What is typed or scanned for each cosigner without a seed here.
    pub(crate) cosigners: Vec<Text>,
    /// Where typing goes.
    pub(crate) focus: Option<Focus>,
    /// The kind was chosen first (Restore's Kind card): the number of keys stays within it, and
    /// each slot is a seed or a cosigner's box.
    pub(crate) fixed: bool,
    /// The slider the arrow keys move.
    pub(crate) slider: u8,
}

impl AtLock for Shape {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    /// Fingerprints and what was typed for a cosigner are public: nothing here is secret.
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: false,
            session: !self.keys.is_empty() || self.cosigner_typed(),
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = Shape::default();
    }
}

impl Shape {
    /// The seeds taken into the flow.
    #[must_use]
    pub fn keys(&self) -> &[[u8; 4]] {
        &self.keys
    }

    /// The loaded keys ticked.
    #[must_use]
    pub fn ticked(&self) -> &[[u8; 4]] {
        &self.ticked
    }

    /// Whether the wallet's shape is shown.
    #[must_use]
    pub fn shaping(&self) -> bool {
        self.shaping
    }

    /// Signatures needed.
    #[must_use]
    pub fn m(&self) -> usize {
        self.m
    }

    /// Keys in the wallet.
    #[must_use]
    pub fn n(&self) -> usize {
        self.n
    }

    /// The kind.
    #[must_use]
    pub fn kind(&self) -> NewKind {
        self.kind
    }

    /// The cosigners' boxes.
    #[must_use]
    pub fn cosigners(&self) -> &[Text] {
        &self.cosigners
    }

    /// Where typing goes.
    #[must_use]
    pub fn focus(&self) -> Option<Focus> {
        self.focus
    }

    /// Whether a cosigner's box or the custom path box holds anything typed. The custom box,
    /// which starts as the standard path and holds it until it is edited, counts only when it
    /// differs from the standard path of the kind on every network.
    #[must_use]
    pub fn cosigner_typed(&self) -> bool {
        use Network::{Mainnet, Regtest, Signet, Testnet};
        self.cosigners.iter().any(|c| !c.is_empty())
            || self.custom.as_ref().is_some_and(|p| {
                !p.is_empty()
                    && ![Mainnet, Testnet, Signet, Regtest]
                        .iter()
                        .any(|&n| self.kind.path_at(n, self.account).as_str() == p.as_str())
            })
    }

    /// The kinds a wallet of this many keys can be.
    #[must_use]
    pub fn kinds(&self) -> &'static [NewKind] {
        if self.n <= 1 { &SINGLE } else { &MULTI }
    }

    /// The path the seeds' keys are taken at.
    #[must_use]
    pub fn path(&self, network: Network) -> Text {
        match &self.custom {
            Some(p) => p.clone(),
            None => self.kind.path_at(network, self.account),
        }
    }

    /// Takes a seed into the flow, once. With the kind fixed it goes in the first empty slot,
    /// and is refused when none is; none is taken past [`MAX_KEYS`]. The same seed given twice changes nothing.
    pub fn take(&mut self, fp: [u8; 4]) -> bool {
        if self.keys.contains(&fp) {
            return true;
        }
        // No wallet has more than MAX_KEYS keys: a sixteenth seed is refused.
        if self.keys.len() >= MAX_KEYS {
            return false;
        }
        if self.fixed {
            let Some(k) = self.first_empty() else {
                return false;
            };
            self.cosigners.remove(k);
            self.focus = None;
            self.keys.push(fp);
            self.untick(fp);
            self.trim_ticks();
            return true;
        }
        self.keys.push(fp);
        self.fit();
        true
    }

    /// Fixes the kind, chosen before the seeds: the shape is open, one slot for each key.
    pub fn fix(&mut self, kind: NewKind) {
        self.fixed = true;
        self.shaping = true;
        self.kind = kind;
        // The set starts afresh: no tick made for the last one stands.
        self.ticked.clear();
        if self.n == 0 {
            self.n = 1;
            self.m = 1;
        }
        self.set_n(self.n);
    }

    /// Lets a seed go, as when its key is removed: the slot it held is open again.
    pub fn drop_key(&mut self, fp: [u8; 4]) {
        self.untick(fp);
        let before = self.keys.len();
        self.keys.retain(|k| *k != fp);
        if self.keys.len() != before {
            self.fit();
        }
    }

    /// Takes the tick off loaded key `fp`.
    pub(crate) fn untick(&mut self, fp: [u8; 4]) {
        self.ticked.retain(|f| *f != fp);
    }

    /// Whether the ticks fill the free slots, so no other key can be ticked. Only a fixed kind
    /// has a number of slots to fill.
    pub(crate) fn ticks_full(&self) -> bool {
        self.fixed && self.ticked.len() >= self.free_slots()
    }

    /// Takes off the latest ticks past the free slots.
    pub(crate) fn trim_ticks(&mut self) {
        if self.fixed {
            let free = self.free_slots();
            self.ticked.truncate(free);
        }
    }

    /// The slots with neither a seed nor anything typed for a cosigner.
    fn free_slots(&self) -> usize {
        self.cosigners
            .iter()
            .filter(|c| c.trim().is_empty())
            .count()
    }

    /// The first slot with neither a seed nor anything typed for a cosigner.
    pub(crate) fn first_empty(&self) -> Option<usize> {
        self.cosigners.iter().position(|c| c.trim().is_empty())
    }

    /// The fewest keys the shape takes.
    fn least(&self) -> usize {
        let kind = if self.fixed && self.kind.multi() {
            2
        } else {
            1
        };
        self.keys.len().max(kind)
    }

    /// Opens the shape at its defaults: as many keys as seeds, a majority of them to sign, the
    /// usual kind for that many.
    pub(crate) fn start_shape(&mut self) {
        self.shaping = true;
        self.n = self.keys.len().max(1);
        self.m = default_m(self.n);
        self.kind = self.kinds()[0];
        self.cosigners.clear();
    }

    /// Sets the number of keys: at least the seeds here, at most [`MAX_KEYS`]. The kind changes
    /// with it between one key and several, and the signatures needed stay within it.
    pub(crate) fn set_n(&mut self, n: usize) {
        let n = n.clamp(self.least(), self.kind.max_keys().min(MAX_KEYS));
        let was_multi = self.n > 1;
        if n != self.n {
            // A majority again, unless the person chose otherwise.
            if self.m == default_m(self.n) || self.m > n || self.m == 0 {
                self.m = default_m(n);
            }
        }
        self.n = n;
        if self.fixed {
            if self.kind.all_sign() {
                self.m = n;
            }
        } else if was_multi != (n > 1) || !self.kinds().contains(&self.kind) {
            self.kind = self.kinds()[0];
        }
        self.fit();
    }

    /// Sets the signatures needed, 1 to N; every key for MuSig2.
    pub(crate) fn set_m(&mut self, m: usize) {
        self.m = if self.fixed && self.kind.all_sign() {
            self.n
        } else {
            m.clamp(1, self.n.max(1))
        };
    }

    /// The cosigners' boxes, one for each key the seeds do not make.
    pub(crate) fn fit(&mut self) {
        if !self.shaping {
            return;
        }
        if self.fixed {
            // An empty slot goes first, then the last typed.
            let want = self.n.saturating_sub(self.keys.len());
            while self.cosigners.len() < want {
                self.cosigners.push(Text::new());
            }
            while self.cosigners.len() > want {
                match self.cosigners.iter().rposition(|c| c.trim().is_empty()) {
                    Some(k) => {
                        self.cosigners.remove(k);
                    }
                    None => {
                        self.cosigners.pop();
                    }
                }
            }
            if matches!(self.focus, Some(Focus::Cosigner(k)) if usize::from(k) >= want) {
                self.focus = None;
            }
            self.trim_ticks();
            return;
        }
        if self.n < self.keys.len() {
            self.set_n(self.keys.len());
            return;
        }
        let want = self.n - self.keys.len();
        self.cosigners.resize(want, Text::new());
        if matches!(self.focus, Some(Focus::Cosigner(k)) if usize::from(k) >= want) {
            self.focus = None;
        }
    }

    /// The slider's ends and value for signatures needed (`0`) and keys (`1`).
    #[must_use]
    pub fn slider_at(&self, id: u8) -> Option<(usize, usize, usize)> {
        if !self.shaping {
            return None;
        }
        match id {
            // MuSig2: every key signs; there is nothing to choose.
            0 if self.fixed && self.kind.all_sign() => None,
            0 => Some((1, self.n.max(1), self.m)),
            1 => Some((self.least(), self.kind.max_keys().min(MAX_KEYS), self.n)),
            _ => None,
        }
    }

    /// A key typed into the box typing goes to: control characters are refused, at most
    /// [`BOX_MAX`] characters a box. Returns whether a box took it.
    pub(crate) fn typed(&mut self, c: char) -> bool {
        let field = match self.focus {
            Some(Focus::Cosigner(k)) => self.cosigners.get_mut(usize::from(k)),
            Some(Focus::Path) => self.custom.as_mut(),
            None => None,
        };
        let Some(field) = field else {
            self.focus = None;
            return false;
        };
        if c.is_control() || field.chars().count() >= BOX_MAX {
            return true;
        }
        field.push(c);
        self.trim_ticks();
        true
    }

    /// Backspace in the box typing goes to.
    pub(crate) fn erase(&mut self) -> bool {
        let field = match self.focus {
            Some(Focus::Cosigner(k)) => self.cosigners.get_mut(usize::from(k)),
            Some(Focus::Path) => self.custom.as_mut(),
            None => None,
        };
        let Some(field) = field else {
            self.focus = None;
            return false;
        };
        field.pop();
        self.trim_ticks();
        true
    }

    /// The path the keys are taken at, as a normal derivation other than `m` itself.
    pub(crate) fn derivation(&self, network: Network) -> Option<Text> {
        normal_path(&self.path(network)).filter(|p| p.as_str() != "m")
    }
}

/// A majority of `n`: 1 of 1, 2 of 2, 2 of 3, 3 of 5.
#[must_use]
pub fn default_m(n: usize) -> usize {
    if n <= 1 { 1 } else { n / 2 + 1 }
}

/// A cosigner's account key as typed, pasted or scanned: `[fingerprint/path]xpub` or the xpub
/// alone, in any of its SLIP-132 forms whose script type agrees with the purpose in its path,
/// with or without a `/<0;1>/*`, `/0/*` or `/*` tail. Whitespace is stripped. Returns it as a
/// descriptor writes it. Costs a base58 decode.
#[must_use]
pub fn cosigner_key(text: &str) -> Option<Text> {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let t = t.split_once("/<").map_or(t.as_str(), |(a, _)| a);
    let t = t
        .strip_suffix("/0/*")
        .or_else(|| t.strip_suffix("/*"))
        .unwrap_or(t);
    let line = faraday_bip::slip132::key_line(t)?.ok()?;
    faraday_bip::policy::PolicyKey::parse(&line.text)
        .ok()
        .map(|k| Text::of(&k.key_text()))
}
