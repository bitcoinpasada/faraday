//! Sign a message: the flow and the rules that come before the key (`main`'s
//! `Session::sign_message`, `screens/message.rs`, `state.rs`'s `message_*`).
//!
//! The signing itself is not here: the session owner has no change that signs a message (rule
//! A35: a feature builds no signing job). `SignOwn::Sign` runs every refusal and ends at
//! `SignRefusal::Unavailable`.

use faraday_kernel::session::{WaitingItem, WalletView};
use faraday_kernel::{
    AtLock, Back, CancelOffer, Carried, Ctx, Ending, FlowFx, Message, Notice, Public, ScanFor,
    StepFlow, Steps, View, WalletId, Width,
};
use faraday_port::Text;
use faraday_psbt::message::Format as Standard;

use crate::Out;

/// BIP-322 or BIP-137.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Format {
    Bip322,
    Bip137,
}

impl Format {
    pub(crate) fn standard(self) -> Standard {
        match self {
            Format::Bip322 => Standard::Bip322,
            Format::Bip137 => Standard::Bip137,
        }
    }
}

/// The four cards, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum SignStep {
    Address,
    Text,
    Format,
    Signature,
}

const ORDER: [SignStep; 4] = [
    SignStep::Address,
    SignStep::Text,
    SignStep::Format,
    SignStep::Signature,
];

impl SignStep {
    fn index(self) -> usize {
        match self {
            SignStep::Address => 0,
            SignStep::Text => 1,
            SignStep::Format => 2,
            SignStep::Signature => 3,
        }
    }
}

/// Why a wallet is not signed with, or a press is refused.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum SignRefusal {
    /// No wallet of that name (`wallet_no_such_wallet`).
    NoSuchWallet,
    /// A wallet that is not a plain single key (`message_single_key_only`).
    NotSingleKey,
    /// A single-key wallet whose key is not loaded here (`message_key_not_held`).
    KeyNotHeld,
    /// Its key waits for its backup (`message_waits_backup`).
    WaitsBackup,
    /// The wallet has no key (`wallet_the_wallet_has`).
    NoKey,
    /// The key has no fingerprint, so no origin (`wallet_the_wallet_s_xpub`).
    NoOrigin,
    /// The key has no path (`wallet_the_wallet_s`).
    NoPath,
    /// No wallet is chosen (`message_none_chosen`).
    NoneChosen,
    /// No message is written (`message_not_written`).
    NotWritten,
    /// The format cannot sign for this wallet's script (`message_error_unsupported_format`).
    FormatNotAllowed,
    /// Every rule before the key held, and signing is not built (`wallet_signing_unavailable`).
    Unavailable,
}

/// The Sign a message's state.
#[derive(AtLock)]
pub struct SignFlow {
    #[lock(public)]
    at: SignStep,
    #[lock(public)]
    done: [bool; 4],
    #[lock(public)]
    wallet: Option<WalletId>,
    /// Opened from a key's details: the wallets of that key alone, by fingerprint.
    #[lock(public)]
    of_key: Option<[u8; 4]>,
    /// The chosen wallet's name, kept for the choice line (a wallet's name is public).
    #[lock(public)]
    named: Text,
    /// The receive address's index.
    #[lock(public)]
    index: u32,
    /// The message: typed, scanned or pasted. It may itself be a seed; a lock empties it.
    #[lock(typed)]
    text: Text,
    #[lock(public)]
    format: Format,
    #[lock(public)]
    problem: Option<SignRefusal>,
}

/// The flow's own messages.
#[derive(Message)]
pub enum SignOwn {
    /// Begin: the wallet already chosen (from a wallet's card) or the first offered, and the
    /// wallets of one key alone where opened from its details.
    Begin {
        wallet: Option<WalletId>,
        of_key: Option<[u8; 4]>,
    },
    /// A wallet picked: moves on to the message.
    Wallet(WalletId),
    /// The receive index one up or one down.
    Index(i8),
    /// The message, typed, scanned or pasted. Withheld from the log.
    #[withheld]
    Message(Text),
    /// Scan the message.
    Scan,
    /// A format picked: moves on.
    Format(Format),
    /// Sign.
    Sign,
    /// Another message, from the beginning.
    Another,
}

/// The value an answered step shows.
#[derive(Public, PartialEq, Eq)]
pub enum SignAnswer {
    Wallet(Text),
    Written(Text),
    Format(Format),
}

/// The farthest receive index a wallet is stepped to.
const MOST: i64 = 9999;

/// Whether the wallet is a plain single key (`main`'s `Kind::Single`): one key and one of the
/// four single-key templates. Read from the template's text, since the template's type is not
/// reachable from the crate's edges.
fn single(w: &WalletView) -> bool {
    w.policy.silent().is_none()
        && w.policy.keys().len() == 1
        && matches!(
            &*w.policy.template_text(),
            "pkh(@0/**)" | "sh(wpkh(@0/**))" | "wpkh(@0/**)" | "tr(@0/**)"
        )
}

/// The first key's fingerprint bytes.
fn first_fingerprint(w: &WalletView) -> Option<[u8; 4]> {
    Some(w.policy.keys().first()?.fingerprint()?.0)
}

/// Whether the wallet's first key is loaded.
fn key_loaded(view: &View<'_>, w: &WalletView) -> bool {
    first_fingerprint(w).is_some_and(|fp| view.session.keys().position_of(fp).is_some())
}

/// Whether the wallet's first key is held for its backup.
fn waits(view: &View<'_>, w: &WalletView) -> bool {
    let Some(fp) = first_fingerprint(w) else {
        return false;
    };
    view.session.waiting().iter().any(|item| {
        matches!(item, WaitingItem::Held(id)
            if view.session.key(*id).is_some_and(|k| k.held && k.fingerprint.0 == fp))
    })
}

/// The wallets a message is offered for: single-key, key loaded, not waiting for its backup.
pub(crate) fn offered(view: &View<'_>) -> Vec<WalletId> {
    view.session
        .wallets()
        .iter()
        .filter(|w| single(w) && key_loaded(view, w) && !waits(view, w))
        .map(|w| w.id)
        .collect()
}

/// What a wallet pick is refused for (`screens/message.rs:134-152`).
pub(crate) fn pick(view: &View<'_>, id: WalletId) -> Option<SignRefusal> {
    let Some(w) = view.session.wallet(id) else {
        return Some(SignRefusal::NoSuchWallet);
    };
    if single(w) && key_loaded(view, w) {
        waits(view, w).then_some(SignRefusal::WaitsBackup)
    } else if single(w) {
        Some(SignRefusal::KeyNotHeld)
    } else {
        Some(SignRefusal::NotSingleKey)
    }
}

/// Everything `Session::sign_message` refuses before the key is used, and the path the key
/// would sign at: the origin, then child 0 (the receive chain), then the index.
fn path_of(
    view: &View<'_>,
    id: WalletId,
    index: u32,
) -> Result<faraday_psbt::bitcoin::bip32::DerivationPath, SignRefusal> {
    use faraday_psbt::bitcoin::bip32::ChildNumber;
    let w = view.session.wallet(id).ok_or(SignRefusal::NoSuchWallet)?;
    if !single(w) {
        return Err(SignRefusal::NotSingleKey);
    }
    let key = w.policy.keys().first().ok_or(SignRefusal::NoKey)?;
    let fp = key.fingerprint().ok_or(SignRefusal::NoOrigin)?;
    if view.session.keys().position(fp).is_none() {
        return Err(SignRefusal::KeyNotHeld);
    }
    if waits(view, w) {
        return Err(SignRefusal::WaitsBackup);
    }
    let origin = key.path().ok_or(SignRefusal::NoPath)?;
    let child = |n| ChildNumber::from_normal_idx(n).map_err(|_| SignRefusal::NoPath);
    Ok(origin.child(child(0)?).child(child(index)?))
}

impl SignFlow {
    pub(crate) fn new() -> SignFlow {
        SignFlow {
            at: SignStep::Address,
            done: [false; 4],
            wallet: None,
            of_key: None,
            named: Text::default(),
            index: 0,
            text: Text::default(),
            format: Format::Bip322,
            problem: None,
        }
    }

    /// Closes `s` as done and opens the first step not done.
    fn next(&mut self, s: SignStep) {
        self.done[s.index()] = true;
        if let Some(n) = ORDER.into_iter().find(|n| !self.done[n.index()]) {
            self.at = n;
        }
    }

    /// Keeps the chosen wallet's name for the choice line.
    fn name_wallet(&mut self, view: &View<'_>) {
        self.named = match self.wallet.and_then(|id| view.session.wallet(id)) {
            Some(w) => w.name.duplicate(),
            None => Text::default(),
        };
    }

    /// Any change before the signature drops it.
    fn drop_signature(&mut self) {
        self.done[SignStep::Signature.index()] = false;
        self.problem = None;
    }

    /// A format the chosen wallet's script can sign in: the current one if it can, else the
    /// first it can (a nested or legacy wallet does not open on BIP-322).
    fn fit_format(&mut self, view: &View<'_>) {
        let Some(w) = self.wallet.and_then(|id| view.session.wallet(id)) else {
            return;
        };
        let allowed = Standard::for_script(w.policy.script_type());
        if !allowed.contains(&self.format.standard())
            && let Some(first) = allowed.first()
        {
            self.format = Format::of(*first);
        }
    }

    fn allows(&self, view: &View<'_>, format: Format) -> bool {
        self.wallet
            .and_then(|id| view.session.wallet(id))
            .is_none_or(|w| {
                Standard::for_script(w.policy.script_type()).contains(&format.standard())
            })
    }

    /// The wallet chosen, and the index.
    pub fn chosen(&self) -> Option<(WalletId, u32)> {
        Some((self.wallet?, self.index))
    }

    /// The message as written.
    pub fn text(&self) -> &Text {
        &self.text
    }

    /// The format chosen.
    pub fn format(&self) -> Format {
        self.format
    }

    /// The last refusal the flow shows.
    pub fn problem(&self) -> Option<SignRefusal> {
        self.problem
    }
}

impl StepFlow for SignFlow {
    type Step = SignStep;
    type Own = SignOwn;
    type Out = Out;
    type Refusal = SignRefusal;
    type Answer = SignAnswer;

    fn steps(&self) -> Steps<SignStep> {
        Steps {
            list: ORDER.to_vec(),
            known: true,
        }
    }

    fn at(&self) -> SignStep {
        self.at
    }

    fn answer(&self, s: SignStep) -> Option<SignAnswer> {
        match s {
            SignStep::Address => self
                .wallet
                .map(|_| SignAnswer::Wallet(self.named.duplicate())),
            SignStep::Text => (!self.text.is_empty())
                .then(|| SignAnswer::Written(Text::of(self.text.lines().next().unwrap_or("")))),
            SignStep::Format => {
                (self.done[s.index()] || self.at == s).then_some(SignAnswer::Format(self.format))
            }
            SignStep::Signature => None,
        }
    }

    fn back_stop(&self) -> Option<SignStep> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.done.iter().any(|d| *d) || !self.text.is_empty()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn width(&self, _s: SignStep) -> Width {
        Width::Column
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (SignFlow, FlowFx<SignFlow>) {
        (SignFlow::new(), FlowFx::<SignFlow>::none())
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<FlowFx<SignFlow>, SignRefusal> {
        match self.at {
            SignStep::Address if self.wallet.is_none() => return Err(SignRefusal::NoneChosen),
            SignStep::Text if self.text.is_empty() => return Err(SignRefusal::NotWritten),
            SignStep::Address | SignStep::Text | SignStep::Format => self.next(self.at),
            SignStep::Signature => {}
        }
        Ok(FlowFx::<SignFlow>::none())
    }

    fn back(&mut self) -> Back {
        match ORDER.iter().position(|s| *s == self.at) {
            Some(i) if i > 0 => {
                self.at = ORDER[i - 1];
                Back::Stepped
            }
            _ => Back::Leave,
        }
    }

    fn open(&mut self, s: SignStep) -> bool {
        if !(self.done[s.index()] || self.at == s) {
            return false;
        }
        self.at = s;
        true
    }

    fn own(&mut self, m: SignOwn, cx: &Ctx<'_>) -> FlowFx<SignFlow> {
        let none = FlowFx::<SignFlow>::none();
        match m {
            SignOwn::Begin { wallet, of_key } => {
                *self = SignFlow::new();
                self.of_key = of_key;
                let chosen = wallet.filter(|id| offered(&cx.view).contains(id));
                self.wallet = chosen.or_else(|| offered(&cx.view).first().copied());
                self.name_wallet(&cx.view);
                if chosen.is_some() {
                    self.done[SignStep::Address.index()] = true;
                    self.at = SignStep::Text;
                }
                self.fit_format(&cx.view);
            }
            SignOwn::Wallet(id) => {
                self.wallet = Some(id);
                self.name_wallet(&cx.view);
                self.index = 0;
                self.drop_signature();
                self.fit_format(&cx.view);
                self.next(SignStep::Address);
            }
            SignOwn::Index(by) => {
                let to = (i64::from(self.index) + i64::from(by)).clamp(0, MOST);
                self.index = u32::try_from(to).unwrap_or(0);
                self.drop_signature();
            }
            SignOwn::Message(text) => {
                self.text = text;
                self.drop_signature();
            }
            SignOwn::Scan => return none.out(Out::Scan(ScanFor::Message)),
            SignOwn::Format(format) => {
                self.format = format;
                self.drop_signature();
                self.next(SignStep::Format);
            }
            // Every rule before the key held (`refuses`); signing is not built.
            SignOwn::Sign => self.problem = Some(SignRefusal::Unavailable),
            SignOwn::Another => {
                let of_key = self.of_key;
                *self = SignFlow::new();
                self.of_key = of_key;
                self.wallet = offered(&cx.view).first().copied();
                self.name_wallet(&cx.view);
                self.fit_format(&cx.view);
            }
        }
        none
    }

    fn notice(&mut self, _n: &Notice<'_>, _cx: &Ctx<'_>) -> FlowFx<SignFlow> {
        FlowFx::<SignFlow>::none()
    }

    fn refuses(&self, m: &SignOwn, view: &View<'_>) -> Option<SignRefusal> {
        match m {
            SignOwn::Wallet(id) => pick(view, *id),
            SignOwn::Format(f) => (!self.allows(view, *f)).then_some(SignRefusal::FormatNotAllowed),
            SignOwn::Sign => {
                let Some(id) = self.wallet else {
                    return Some(SignRefusal::NoneChosen);
                };
                if self.text.is_empty() {
                    return Some(SignRefusal::NotWritten);
                }
                if !self.allows(view, self.format) {
                    return Some(SignRefusal::FormatNotAllowed);
                }
                path_of(view, id, self.index).err()
            }
            SignOwn::Begin { .. }
            | SignOwn::Index(_)
            | SignOwn::Message(_)
            | SignOwn::Scan
            | SignOwn::Another => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}
