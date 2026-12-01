use faraday_bip::keys::{Fingerprint, ScriptType};
use faraday_bip::policy::WalletPolicy;
use faraday_bip::vanity::Kind;
use faraday_kernel::session::{
    AddRefusal, AddWallet, Hold, PassphraseThen, WalletSource, WithPassphrase,
};
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FactsChanged, FlowFx, FlowMsg, Gate, Notice, Public,
    StepFlow, Steps, View, Width,
};
use faraday_keys::Spec;
use faraday_port::Text;
use faraday_text::secret::SecretText;

use crate::state::Found;
use crate::{Out, Own, Press, Vanity};

/// The flow's steps, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// Which loaded key.
    Key,
    /// Which dial turns.
    Dial,
    /// Which kind of address.
    Script,
    /// The characters.
    Prefix,
    /// The search and what it found.
    Search,
}

const STEPS: [Step; 5] = [
    Step::Key,
    Step::Dial,
    Step::Script,
    Step::Prefix,
    Step::Search,
];

/// Which dial the counter turns.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Dial {
    /// The key's passphrase, with the counter appended.
    Passphrase,
    /// The account index of the key's own passphrase.
    Account,
}

impl Dial {
    /// Both dials, in the order the card lists them.
    pub const ALL: [Dial; 2] = [Dial::Passphrase, Dial::Account];
}

/// Why a step or a message is refused, or what the card says went wrong.
#[derive(Public)]
pub enum Refusal {
    /// Next on Key before a key is chosen.
    NoKey,
    /// The passphrase dial for a key with no words, or in Practice.
    NoWords,
    /// Start with nothing typed after the fixed part.
    TypeAtLeast,
    /// A character that cannot appear there in this kind of address.
    CannotStand(char),
    /// Every counter was tried.
    EveryCounter,
    /// Use on the passphrase dial of a key that has a passphrase of its own.
    HasPassphrase,
    /// Use with no find.
    NoFind,
    /// A use is awaiting the session.
    Using,
    /// The session refused the key.
    Key(Box<faraday_keys::Refusal>),
    /// The session refused the wallet.
    Wallet(Box<AddRefusal>),
}

/// What a step shows in Your choices.
#[derive(Public)]
pub enum Answer {
    Key(Fingerprint),
    Dial(Dial),
    Script(u8),
    Prefix(Text),
    Tried(u64),
    Address(Text),
    BackUp,
}

/// The gate the suffix's Show is asked under.
pub(crate) fn reveal() -> Gate {
    Gate::app(1)
}

type Fx = FlowFx<Vanity>;

fn words(v: &View<'_>, fp: Option<Fingerprint>) -> bool {
    let keys = v.session.keys();
    !v.mode.practice
        && fp
            .and_then(|f| keys.position(f))
            .is_some_and(|i| keys.has_words(i))
}

/// The single-key descriptor of `key` as `script` says.
fn descriptor(script: ScriptType, key: &str) -> Text {
    let k = format!("{key}/<0;1>/*");
    Text::of(&match script {
        ScriptType::Legacy => format!("pkh({k})"),
        ScriptType::NestedSegwit => format!("sh(wpkh({k}))"),
        ScriptType::NativeSegwit => format!("wpkh({k})"),
        ScriptType::Taproot => format!("tr({k})"),
    })
}

impl Vanity {
    fn start_search(&mut self, cx: &Ctx<'_>) -> Result<Fx, Refusal> {
        let net = cx.view.session.keys().network();
        if self.dial == Dial::Passphrase && !words(&cx.view, self.key) {
            return Err(Refusal::NoWords);
        }
        if !self.has_free(net) {
            return Err(Refusal::TypeAtLeast);
        }
        self.error = None;
        self.begin(cx.view.clock.now_ms);
        self.at = Step::Search;
        Ok(Fx::none())
    }

    fn grind(&mut self, cx: &Ctx<'_>) {
        let keys = cx.view.session.keys();
        let Some(i) = self.key.and_then(|f| keys.position(f)) else {
            self.running = false;
            return;
        };
        let dial = match self.dial {
            Dial::Account => faraday_keys::Dial::Account,
            Dial::Passphrase => faraday_keys::Dial::Passphrase,
        };
        let Some(out) = keys.vanity_grind(
            cx.compute,
            i,
            dial,
            self.kind(),
            self.prefix.as_str(),
            self.cursor,
            self.budget,
        ) else {
            self.running = false;
            return;
        };
        self.ticked(out.tested, cx.view.clock.now_ms);
        if let Some(f) = out.find {
            self.found = Some(Found {
                counter: f.counter,
                account: f.account,
                address: Text::of(f.address.as_str()),
                suffix: SecretText::of(f.suffix.as_str()),
            });
            self.running = false;
        } else if self.exhausted {
            self.running = false;
            self.error = Some(Refusal::EveryCounter);
        }
    }

    /// The wallet of `fp` at `account` for the kind found, asked of the session.
    fn add_wallet(&mut self, cx: &Ctx<'_>, fp: Fingerprint, account: u32) -> Fx {
        let Kind::Script(script) = self.kind() else {
            self.using = false;
            return Fx::none().out(Out::Leave(Ending::Finished));
        };
        let keys = cx.view.session.keys();
        let (Some(place), Some(found)) = (keys.position(fp), self.found.as_ref()) else {
            self.using = false;
            return Fx::none();
        };
        let label = keys
            .info(place)
            .map(|k| k.label.clone())
            .unwrap_or_default();
        let key = match keys.key_text(cx.compute, place, &Spec::Single(script, account)) {
            Some(Ok(t)) => t,
            Some(Err(_)) | None => {
                self.using = false;
                return Fx::none();
            }
        };
        let policy = match WalletPolicy::parse_any(cx.compute, &descriptor(script, key.as_str())) {
            Ok(p) => p,
            Err(_) => {
                self.using = false;
                return Fx::none();
            }
        };
        let first = found.address.as_str().get(..10).unwrap_or("");
        let name = Text::of(&format!("{} · {}", label.as_str(), first));
        let ticket = self.waiting.begin();
        Fx::none().change(
            AddWallet {
                policy,
                name: Some(name),
                source: WalletSource::Named(Text::of("Vanity search")),
            },
            ticket,
            |t, done| FlowMsg::Own(Own::Added(t, done.map_err(Box::new))),
        )
    }

    fn use_find(&mut self, cx: &Ctx<'_>) -> Fx {
        if self.using {
            self.error = Some(Refusal::Using);
            return Fx::none();
        }
        let (Some(fp), Some(found)) = (self.key, self.found.as_ref()) else {
            return Fx::none();
        };
        self.failed = None;
        match self.dial {
            Dial::Account => {
                let account = found.account;
                self.using = true;
                self.add_wallet(cx, fp, account)
            }
            Dial::Passphrase => {
                let keys = cx.view.session.keys();
                if keys.find(fp).is_some_and(|k| k.has_passphrase) || !words(&cx.view, Some(fp)) {
                    self.failed = Some(Refusal::HasPassphrase);
                    return Fx::none();
                }
                let passphrase = SecretText::of(found.suffix.as_str());
                let ticket = self.waiting.begin();
                self.using = true;
                Fx::none().change(
                    WithPassphrase {
                        key: fp.0,
                        passphrase,
                        then: PassphraseThen::Add,
                    },
                    ticket,
                    |t, done| FlowMsg::Own(Own::Passphrased(t, done)),
                )
            }
        }
    }

    fn again(&mut self) {
        let key = self.key;
        let waiting = std::mem::take(&mut self.waiting);
        *self = Vanity::new();
        self.waiting = waiting;
        self.waiting.begin();
        self.key = key;
        self.at = if key.is_some() { Step::Dial } else { Step::Key };
    }
}

impl StepFlow for Vanity {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: STEPS.to_vec(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        let reached =
            STEPS.iter().position(|x| *x == s) <= STEPS.iter().position(|x| *x == self.at);
        match s {
            Step::Key => self.key.map(Answer::Key),
            Step::Dial => (reached && self.key.is_some()).then_some(Answer::Dial(self.dial)),
            Step::Script => (reached && self.key.is_some()).then_some(Answer::Script(self.script)),
            Step::Prefix => (self.at == Step::Search
                || (self.at == Step::Prefix && !self.prefix.is_empty()))
            .then(|| Answer::Prefix(Text::of(self.prefix.as_str()))),
            Step::Search => match &self.found {
                Some(_) if self.key.is_some() => Some(Answer::Address(
                    self.found
                        .as_ref()
                        .map(|f| Text::of(f.address.as_str()))
                        .unwrap_or_default(),
                )),
                _ if self.running => Some(Answer::Tried(self.tested)),
                _ => None,
            },
        }
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    fn running(&self) -> bool {
        self.running
    }

    fn begun(&self) -> bool {
        self.key.is_some()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn width(&self, _s: Step) -> Width {
        Width::Column
    }

    fn start(_carried: &mut Carried, cx: &Ctx<'_>) -> (Vanity, Fx) {
        let mut v = Vanity::new();
        let net = cx.view.session.keys().network();
        v.reset_prefix(net);
        // The only loaded key is the key.
        let keys = cx.view.session.keys();
        if keys.len() == 1
            && let Some(k) = keys.info(0)
        {
            v.key = Some(k.fingerprint);
            v.at = Step::Dial;
        }
        (v, Fx::none())
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<Fx, Refusal> {
        match self.at {
            Step::Key => {
                if self.key.is_none() {
                    return Err(Refusal::NoKey);
                }
                self.at = Step::Dial;
                Ok(Fx::none())
            }
            Step::Dial => {
                self.at = Step::Script;
                Ok(Fx::none())
            }
            Step::Script => {
                self.at = Step::Prefix;
                Ok(Fx::none())
            }
            Step::Prefix => self.start_search(cx),
            Step::Search => Ok(Fx::none().out(Out::Leave(Ending::Finished))),
        }
    }

    fn back(&mut self) -> Back {
        let before = self.at;
        self.at = match before {
            Step::Key => return Back::Leave,
            Step::Dial => Step::Key,
            Step::Script => Step::Dial,
            Step::Prefix => Step::Script,
            Step::Search => {
                self.found = None;
                Step::Prefix
            }
        };
        Back::Stepped
    }

    fn open(&mut self, s: Step) -> bool {
        let ok = match s {
            Step::Key => true,
            Step::Dial | Step::Script | Step::Prefix => self.key.is_some(),
            Step::Search => self.found.is_some(),
        };
        if ok {
            self.at = s;
        }
        ok
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> Fx {
        let net = cx.view.session.keys().network();
        match m {
            Own::Press(p) => {
                self.error = None;
                match p {
                    Press::Key(fp) => {
                        if cx.view.session.keys().position(fp).is_some() {
                            self.key = Some(fp);
                            self.found = None;
                            self.running = false;
                            self.at = Step::Dial;
                        }
                        Fx::none()
                    }
                    Press::Dial(i) => {
                        if let Some(d) = Dial::ALL.get(usize::from(i)) {
                            self.dial = *d;
                            self.found = None;
                            self.running = false;
                            self.at = Step::Script;
                        }
                        Fx::none()
                    }
                    Press::Script(i) => {
                        if usize::from(i) < Kind::ALL.len() {
                            self.script = i;
                            self.found = None;
                            self.running = false;
                            self.reset_prefix(net);
                            self.at = Step::Prefix;
                        }
                        Fx::none()
                    }
                    Press::Start => match self.start_search(cx) {
                        Ok(fx) => fx,
                        Err(r) => {
                            self.error = Some(r);
                            Fx::none()
                        }
                    },
                    Press::Stop => {
                        self.running = false;
                        if self.found.is_none() {
                            self.at = Step::Prefix;
                        }
                        Fx::none()
                    }
                    Press::Show => {
                        if self.shown {
                            self.shown = false;
                            Fx::none()
                        } else if self.found.is_some() && self.dial == Dial::Passphrase {
                            self.revealing = true;
                            Fx::none().out(Out::Reveal(reveal()))
                        } else {
                            Fx::none()
                        }
                    }
                    Press::Use => self.use_find(cx),
                    Press::Another => {
                        self.again();
                        self.reset_prefix(net);
                        Fx::none()
                    }
                    Press::Done => Fx::none().out(Out::Leave(Ending::Finished)),
                    Press::AddKey => Fx::none().out(Out::AddKey),
                }
            }
            Own::Typed(c) => {
                if self.at == Step::Prefix && !self.running {
                    self.error = if self.push(c, net) {
                        None
                    } else {
                        Some(Refusal::CannotStand(c))
                    };
                }
                Fx::none()
            }
            Own::Erase => {
                if self.at == Step::Prefix && !self.running {
                    self.pop(net);
                    self.error = None;
                }
                Fx::none()
            }
            Own::Enter => {
                if self.at == Step::Prefix {
                    match self.start_search(cx) {
                        Ok(fx) => return fx,
                        Err(r) => self.error = Some(r),
                    }
                }
                Fx::none()
            }
            Own::Cleared(gate) => {
                if self.revealing && gate == reveal() && self.found.is_some() {
                    self.shown = true;
                    self.revealing = false;
                }
                Fx::none()
            }
            Own::Passphrased(ticket, done) => {
                if !self.waiting.take(ticket) {
                    return Fx::none();
                }
                match done {
                    Ok(made) => {
                        let hold = made.key.map(|id| {
                            Fx::none().change(Hold(id), false, |_, ()| FlowMsg::Own(Own::Held))
                        });
                        let fx = if self.kind() == Kind::Silent {
                            self.using = false;
                            Fx::none().out(Out::Leave(Ending::Finished))
                        } else {
                            self.add_wallet(cx, made.fingerprint, 0)
                        };
                        match hold {
                            Some(h) => h.and(fx),
                            None => fx,
                        }
                    }
                    Err(r) => {
                        self.using = false;
                        self.failed = Some(Refusal::Key(Box::new(r)));
                        Fx::none()
                    }
                }
            }
            Own::Held => Fx::none(),
            Own::Added(ticket, done) => {
                if !self.waiting.take(ticket) {
                    return Fx::none();
                }
                self.using = false;
                match done {
                    Ok(_) => Fx::none().out(Out::Leave(Ending::Finished)),
                    Err(r) => {
                        self.failed = Some(Refusal::Wallet(r));
                        Fx::none()
                    }
                }
            }
        }
    }

    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> Fx {
        match n {
            Notice::Facts(FactsChanged::Time) => {
                if self.running {
                    self.grind(cx);
                }
            }
            Notice::Left => {
                let waiting = std::mem::take(&mut self.waiting);
                *self = Vanity::new();
                self.waiting = waiting;
                self.waiting.begin();
            }
            Notice::Hide
            | Notice::Shared(_)
            | Notice::LockStopped
            | Notice::Facts(
                FactsChanged::Sticks
                | FactsChanged::Display
                | FactsChanged::Cameras
                | FactsChanged::Downloads
                | FactsChanged::System,
            ) => {}
        }
        Fx::none()
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        match m {
            Own::Press(Press::Dial(i)) => (Dial::ALL.get(usize::from(*i))
                == Some(&Dial::Passphrase)
                && !words(view, self.key))
            .then_some(Refusal::NoWords),
            Own::Press(Press::Use) => {
                if self.found.is_none() {
                    Some(Refusal::NoFind)
                } else if self.using {
                    Some(Refusal::Using)
                } else {
                    None
                }
            }
            Own::Press(Press::Show) if self.found.is_none() => Some(Refusal::NoFind),
            Own::Press(_)
            | Own::Typed(_)
            | Own::Erase
            | Own::Enter
            | Own::Cleared(_)
            | Own::Passphrased(..)
            | Own::Held
            | Own::Added(..) => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}
