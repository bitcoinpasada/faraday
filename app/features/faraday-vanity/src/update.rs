use faraday_bip::keys::{Fingerprint, ScriptType};
use faraday_bip::policy::WalletPolicy;
use faraday_bip::vanity::Kind;
use faraday_kernel::session::{
    self, AddFound, AddRefusal, AddWallet, Hold, Search, SearchDial, Searched, StopSearch,
    WalletSource,
};
use faraday_kernel::shared::Changed;
use faraday_kernel::{
    Allow, CancelOffer, Carried, CodeOf, Ctx, Ending, FactsChanged, FlowFx, FlowMsg, KeyId, Notice,
    Onward, Public, StepFlow, Steps, View,
};
use faraday_keys::{Refusal as KeysRefusal, Spec};
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_text::secret::SecretText;
use faraday_text_field::{Last, Msg as FieldMsg};

use crate::names;
use crate::state::{Found, held, tries};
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
    /// The passphrase dial for a key with no words.
    NoWords,
    /// The passphrase dial in Practice: it makes a new key under a passphrase, which Practice
    /// does not (DEMO §4).
    Practice,
    /// Start with nothing typed after the fixed part.
    TypeAtLeast,
    /// A character that cannot appear there in this kind of address.
    CannotStand(char),
    /// Every counter was tried.
    EveryCounter,
    /// Use with no find.
    NoFind,
    /// A use is awaiting the session.
    Using,
    /// The key's text was refused, in the words of the one that said so.
    Said(Text),
    /// The wallet's descriptor was refused.
    Policy(Box<faraday_bip::policy::Error>),
    /// The session refused the key.
    Key(Box<faraday_keys::Refusal>),
    /// The session refused the wallet.
    Wallet(Box<AddRefusal>),
}

/// What a step shows in Your choices.
#[derive(Public)]
pub enum Answer {
    /// The key the search is for.
    Key(Fingerprint),
    /// The dial setting chosen.
    Dial(Dial),
    /// The script type chosen.
    Script(u8),
    /// The prefix searched for.
    Prefix(Text),
    /// The address found.
    Address(Text),
    /// The backup step's answer.
    BackUp,
    /// This search's tries so far.
    Tried(u64),
}

type Fx = FlowFx<Vanity>;

/// The session's handle of the loaded key `fp`.
fn handle(v: &View<'_>, fp: Fingerprint) -> Option<KeyId> {
    v.session
        .key_ids()
        .into_iter()
        .find(|id| v.session.key(*id).is_some_and(|k| k.fingerprint == fp))
}

fn words(v: &View<'_>, fp: Option<Fingerprint>) -> bool {
    let keys = v.session.keys();
    !v.mode.practice
        && fp
            .and_then(|f| keys.position(f))
            .is_some_and(|i| keys.has_words(i))
}

/// The single-key descriptor of `key` as `script` says.
fn descriptor(script: ScriptType, key: &str) -> Text {
    let k = format!("{key}/<0;1>/*"); // public text: an xpub with its origin and path
    Text::of(&match script {
        ScriptType::Legacy => format!("pkh({k})"), // public text: the descriptor of the xpub
        ScriptType::NestedSegwit => format!("sh(wpkh({k}))"), // public text: the descriptor of the xpub
        ScriptType::NativeSegwit => format!("wpkh({k})"), // public text: the descriptor of the xpub
        ScriptType::Taproot => format!("tr({k})"),        // public text: the descriptor of the xpub
    })
}

impl Vanity {
    /// The prefix back to the kind's fixed characters, which the caret stays after.
    pub(crate) fn reset_prefix(&mut self, cx: &Ctx<'_>) {
        let fixed = self.fixed(cx.view.session.keys().network());
        let _ =
            faraday_text_field::update(&mut self.field, FieldMsg::Fill(SecretText::of(fixed)), cx);
        let floor = FieldMsg::Floor(fixed.chars().count());
        let _ = faraday_text_field::update(&mut self.field, floor, cx);
    }

    /// What the field took: kept where an address of the kind can begin with it, and put back as it
    /// was where not. Enter is Start.
    fn typed(&mut self, m: FieldMsg, cx: &Ctx<'_>) -> Fx {
        let enter = matches!(m, FieldMsg::Key(Key::Enter));
        if self.at != Step::Prefix || self.running {
            return Fx::none();
        }
        let net = cx.view.session.keys().network();
        let before = self.prefix().to_string(); // public text: the typed vanity prefix, before the edit
        let _ = faraday_text_field::update(&mut self.field, m, cx);
        let now = self.prefix().to_string(); // public text: the typed vanity prefix, after the edit
        let mut dropped = Fx::none();
        if now != before {
            if self.accepts(&now, net) {
                self.error = None;
                // The find was made for the characters before.
                dropped = self.drop_find();
            } else {
                // Only a character typed can be named as one that cannot stand; an erase into the
                // fixed part is put back with nothing said of it.
                let typed_in = now.chars().count() > before.chars().count();
                let at = now
                    .chars()
                    .zip(before.chars())
                    .take_while(|(a, b)| a == b)
                    .count();
                self.error = if typed_in {
                    now.chars().nth(at).map(Refusal::CannotStand)
                } else {
                    None
                };
                let _ = faraday_text_field::update(
                    &mut self.field,
                    FieldMsg::Fill(SecretText::of(&before)),
                    cx,
                );
            }
        }
        if enter && self.field.last() == Last::Enter {
            return match self.start_search(cx) {
                Ok(fx) => dropped.and(fx),
                Err(r) => {
                    self.error = Some(r);
                    dropped
                }
            };
        }
        dropped
    }

    /// Why Start is refused: no words for the passphrase dial, or nothing typed after the fixed part.
    fn start_refusal(&self, view: &View<'_>) -> Option<Refusal> {
        let net = view.session.keys().network();
        if self.dial == Dial::Passphrase && view.mode.practice {
            Some(Refusal::Practice)
        } else if self.dial == Dial::Passphrase && !words(view, self.key) {
            Some(Refusal::NoWords)
        } else if !self.has_free(net) {
            Some(Refusal::TypeAtLeast)
        } else {
            None
        }
    }

    fn start_search(&mut self, cx: &Ctx<'_>) -> Result<Fx, Refusal> {
        if let Some(why) = self.start_refusal(&cx.view) {
            return Err(why);
        }
        self.error = None;
        self.begin();
        self.began_ms = cx.view.clock.now_ms;
        self.at = Step::Search;
        Ok(self.search(cx))
    }

    /// Asks the session's search job for the next find of the key chosen. Its answer carries the
    /// ticket made here; a newer search, a stop or a lock leaves it stale.
    fn search(&mut self, cx: &Ctx<'_>) -> Fx {
        let Some(id) = self.key.and_then(|f| handle(&cx.view, f)) else {
            self.running = false;
            self.error = Some(Refusal::NoKey);
            return Fx::none();
        };
        let dial = match self.dial {
            Dial::Account => SearchDial::Account,
            Dial::Passphrase => SearchDial::Passphrase,
        };
        let search = Search {
            key: id,
            dial,
            kind: self.kind(),
            prefix: Text::of(self.prefix()),
            from: self.cursor,
        };
        let ticket = self.waiting.begin();
        Fx::none().change(search, ticket, |t, done| {
            FlowMsg::Own(Own::Searched(t, done))
        })
    }

    /// Ends a search under way: its answer is dropped and the session's job is told to stop.
    fn stop(&mut self) -> Fx {
        if !self.running {
            return Fx::none();
        }
        self.running = false;
        self.waiting.forget();
        Fx::none().change(StopSearch, (), |(), ()| FlowMsg::Own(Own::Stopped))
    }

    /// What the session was asked for is let go: a search under way is stopped and a Use's answer
    /// dropped, so it neither ends the flow nor speaks of what the person went on to.
    fn let_go(&mut self) -> Fx {
        let stopped = self.stop();
        self.using = false;
        self.waiting.forget();
        stopped
    }

    /// The find goes, with what was said of it and what was asked for it: an earlier choice
    /// changed.
    fn drop_find(&mut self) -> Fx {
        self.found = None;
        self.failed = None;
        self.let_go()
    }

    /// What the job's answer to the live search does to the card.
    fn searched(&mut self, done: Searched, cx: &Ctx<'_>) {
        self.running = false;
        match done {
            Searched::Found(f) => {
                self.found = Some(Found {
                    counter: f.counter,
                    account: f.account,
                    address: f.address,
                    suffix: f.suffix,
                });
                self.held = held(&cx.view, self.key);
            }
            Searched::Exhausted => self.error = Some(Refusal::EveryCounter),
            Searched::NoKey if self.dial == Dial::Passphrase => self.error = Some(Refusal::NoWords),
            Searched::NoKey => self.error = Some(Refusal::NoKey),
            Searched::Practice => self.error = Some(Refusal::Practice),
            Searched::Moving | Searched::Stopped => self.at = Step::Prefix,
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
            self.failed = Some(Refusal::NoKey);
            return Fx::none();
        };
        // Named after the loaded key, as `main` named it, though the policy is the key's at `fp`.
        let label = self
            .key
            .and_then(|k| keys.find(k))
            .map(|k| k.display_name())
            .unwrap_or_default();
        let key = match keys.key_text(cx.compute, place, &Spec::Single(script, account)) {
            Some(Ok(t)) => t,
            Some(Err(why)) => {
                self.using = false;
                self.failed = Some(Refusal::Said(why));
                return Fx::none();
            }
            None => {
                self.using = false;
                self.failed = Some(Refusal::NoKey);
                return Fx::none();
            }
        };
        let policy = match WalletPolicy::parse_any(cx.compute, &descriptor(script, key.as_str())) {
            Ok(p) => p,
            Err(why) => {
                self.using = false;
                self.failed = Some(Refusal::Policy(Box::new(why)));
                return Fx::none();
            }
        };
        let first = found.address.as_str().get(..10).unwrap_or("");
        let name = Text::of(&format!("{} · {}", label.as_str(), first)); // public text: a wallet label and the first address
        let ticket = self.waiting.begin();
        Fx::none().change(
            AddWallet {
                policy,
                name: Some(name),
                source: WalletSource::Named(crate::names::wallet_source()),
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
                let (Some(key), Some(info)) = (handle(&cx.view, fp), keys.find(fp)) else {
                    self.failed = Some(Refusal::NoKey);
                    return Fx::none();
                };
                let label = names::passphrase_key(info.display_name().as_str());
                // The find keeps its own copy, so a refusal leaves it to try again.
                let suffix = SecretText::of(found.suffix.as_str());
                let ticket = self.waiting.begin();
                self.using = true;
                Fx::none().change(AddFound { key, suffix, label }, ticket, |t, done| {
                    FlowMsg::Own(Own::KeyAdded(t, done))
                })
            }
        }
    }

    /// The key the suffix made is in the session and its wallet follows. The find keeps its
    /// suffix: the card still tells the person to write it down, and a refused wallet or a second
    /// Use needs it.
    fn key_added(&mut self, id: KeyId, cx: &Ctx<'_>) -> Fx {
        let fp = cx.view.session.key(id).map(|k| k.fingerprint);
        match fp {
            Some(fp) if self.kind() != Kind::Silent => self.add_wallet(cx, fp, 0),
            _ => {
                self.using = false;
                Fx::none().out(Out::Leave(Ending::Finished))
            }
        }
    }

    /// Stands at a step the runner moves to (Back, a row of Your choices, the step to come back
    /// to); a find is kept, as `Open` always kept it, until a press that changes the search.
    fn go(&mut self, s: Step) {
        self.at = s;
    }

    fn again(&mut self) {
        let key = self.key;
        let waiting = std::mem::take(&mut self.waiting);
        let reveal = self.fresh_reveal();
        *self = Vanity::new();
        self.waiting = waiting;
        self.reveal = reveal;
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
    const JOBS: &'static [faraday_kernel::JobKind] = &[faraday_kernel::JobKind("session.search")];
    const NAVIGATION: faraday_kernel::Navigation<Vanity> =
        faraday_kernel::Navigation::Runner(Vanity::go);

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: STEPS.to_vec(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    /// Each step's section of the Guide.
    fn guide_part(&self, s: Step) -> Option<&'static str> {
        Some(match s {
            Step::Key => "vanity.key",
            Step::Dial => "vanity.dial",
            Step::Script => "vanity.script",
            Step::Prefix => "vanity.prefix",
            Step::Search => "vanity.run",
        })
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        let reached =
            STEPS.iter().position(|x| *x == s) <= STEPS.iter().position(|x| *x == self.at);
        match s {
            Step::Key => self.key.map(Answer::Key),
            Step::Dial => (reached && self.key.is_some()).then_some(Answer::Dial(self.dial)),
            Step::Script => (reached && self.key.is_some()).then_some(Answer::Script(self.script)),
            Step::Prefix => (self.at == Step::Search
                || (self.at == Step::Prefix && !self.field.is_empty()))
            .then(|| Answer::Prefix(Text::of(self.prefix()))),
            Step::Search => match &self.found {
                // As the page: no address while the find's key waits for its backup.
                Some(_) if self.key.is_some() && self.held => Some(Answer::BackUp),
                Some(f) if self.key.is_some() => {
                    Some(Answer::Address(Text::of(f.address.as_str())))
                }
                None if self.running => Some(Answer::Tried(self.tried)),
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

    fn start(_carried: &mut Carried, cx: &Ctx<'_>) -> (Vanity, Fx) {
        let mut v = Vanity::new();
        v.reset_prefix(cx);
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

    fn onward(&self, view: &View<'_>) -> Onward<Refusal> {
        match self.at {
            // One choice each: a key, a dial or a kind of address moves on by itself.
            Step::Key | Step::Dial | Step::Script => Onward::Hidden,
            Step::Prefix => Onward::of(self.start_refusal(view)),
            // Done once something is found; while it runs the step has Stop.
            Step::Search if self.found.is_some() => Onward::Ready,
            Step::Search => Onward::Hidden,
        }
    }

    /// Search opens only with a find to show: a search stopped leaves Prefix done and nothing
    /// to open.
    fn row_refusal(&self, s: Step) -> Option<Refusal> {
        (s == Step::Search && self.found.is_none()).then_some(Refusal::NoFind)
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> Fx {
        match m {
            Own::Press(p) => {
                self.error = None;
                match p {
                    Press::Key(fp) => {
                        if cx.view.session.keys().position(fp).is_some() {
                            self.key = Some(fp);
                            self.at = Step::Dial;
                            return self.drop_find();
                        }
                        Fx::none()
                    }
                    Press::Dial(i) => {
                        if let Some(d) = Dial::ALL.get(usize::from(i)) {
                            self.dial = *d;
                            self.at = Step::Script;
                            return self.drop_find();
                        }
                        Fx::none()
                    }
                    Press::Script(i) => {
                        if usize::from(i) < Kind::ALL.len() {
                            self.script = i;
                            self.reset_prefix(cx);
                            self.at = Step::Prefix;
                            return self.drop_find();
                        }
                        Fx::none()
                    }
                    Press::Stop => {
                        self.reveal.hide();
                        if self.found.is_none() {
                            self.at = Step::Prefix;
                        }
                        self.stop()
                    }
                    // The suffix shows only once the device check answered this press's own ask;
                    // Show while it shows hides it.
                    Press::Show => {
                        if self.reveal.is_open(())
                            || (self.found.is_some() && self.dial == Dial::Passphrase)
                        {
                            match self.reveal.press(()) {
                                Some(gate) => Fx::none().out(Out::Reveal(gate)),
                                None => Fx::none(),
                            }
                        } else {
                            Fx::none()
                        }
                    }
                    Press::Use => self.use_find(cx),
                    Press::Another => {
                        let stopped = self.stop();
                        self.again();
                        self.reset_prefix(cx);
                        stopped
                    }
                    Press::AddKey => Fx::none().out(Out::AddKey),
                    // The address as the card prints it; none while the key's backup is not done,
                    // as the card then hides it.
                    Press::Code => match &self.found {
                        Some(f) if !crate::state::held(&cx.view, self.key) => {
                            Fx::none().out(Out::Code(CodeOf::Address, Text::of(f.address.as_str())))
                        }
                        _ => Fx::none(),
                    },
                    Press::Field(p) => self.typed(FieldMsg::Press(p), cx),
                    Press::FieldKey(t) => self.typed(FieldMsg::Key(t.key), cx),
                }
            }
            Own::Field(m) => self.typed(m, cx),
            // The suffix opens only with a find: an answer without one opens nothing.
            Own::Reveal(a) => {
                if self.reveal.answer(a).is_some() && self.found.is_none() {
                    self.reveal.hide();
                }
                Fx::none()
            }
            Own::Searched(ticket, done) => {
                if self.waiting.take(ticket) {
                    self.searched(done, cx);
                }
                Fx::none()
            }
            Own::KeyAdded(ticket, done) => {
                // The session adds the key whether or not this flow still waits, so the key is held
                // for its backup for every answer that names one; only the wallet depends on the ticket.
                let hold = done
                    .as_ref()
                    .ok()
                    .map(|id| Fx::none().change(Hold(*id), false, |_, ()| FlowMsg::Own(Own::Held)));
                let live = self.waiting.take(ticket);
                let fx = match done {
                    Ok(id) if live => self.key_added(id, cx),
                    // A key with no words: refused as `main` refused it, with nothing said.
                    Err(KeysRefusal::Words(w)) if live && w.as_str().is_empty() => {
                        self.using = false;
                        Fx::none()
                    }
                    Err(r) if live => {
                        self.using = false;
                        self.failed = Some(Refusal::Key(Box::new(r)));
                        Fx::none()
                    }
                    Ok(_) | Err(_) => Fx::none(),
                };
                match hold {
                    Some(h) => h.and(fx),
                    None => fx,
                }
            }
            Own::Held | Own::Stopped => Fx::none(),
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
                let was = (self.held, self.tried);
                if self.found.is_some() {
                    self.held = held(&cx.view, self.key);
                }
                if self.running
                    && let Some(n) = tries(&cx.view, self.cursor)
                {
                    self.tried = n;
                }
                // The count of tries and the found key's hold are shown.
                if (self.held, self.tried) != was {
                    return Fx::none().shown();
                }
            }
            // A page left stops the search and keeps the field, the prefix and a key found until
            // a lock (A13); every ask out is dropped, so a late answer opens nothing and ends no
            // page the person went on to.
            Notice::Left => {
                self.reveal.forget();
                return self.let_go();
            }
            // Why a Use was refused was said beside the keys loaded then. A key that comes takes
            // nothing back: it may be the one this Use added, whose wallet was just refused.
            Notice::Shared(Changed::Session(session::Changed::KeyGone(_))) => {
                self.failed = None;
                let keys = cx.view.session.keys();
                if self.key.is_some_and(|fp| keys.position(fp).is_none()) {
                    // The key searched for left, and the find was an address of it.
                    self.key = None;
                    self.at = Step::Key;
                    return self.drop_find();
                }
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

    /// The person ended the flow: the field, the prefix and the found key go, the waiting
    /// stays.
    fn discard(&mut self) {
        let waiting = std::mem::take(&mut self.waiting);
        let reveal = self.fresh_reveal();
        *self = Vanity::new();
        self.waiting = waiting;
        self.reveal = reveal;
        self.waiting.begin();
    }

    fn allow(m: &Own) -> Allow {
        match m {
            // The passphrase dial makes a new key under a passphrase, which Practice does not.
            Own::Press(Press::Dial(i))
                if Dial::ALL.get(usize::from(*i)) == Some(&Dial::Passphrase) =>
            {
                Allow::NOT_IN_PRACTICE
            }
            Own::Press(_)
            | Own::Field(_)
            | Own::Reveal(_)
            | Own::Searched(..)
            | Own::KeyAdded(..)
            | Own::Stopped
            | Own::Held
            | Own::Added(..) => Allow::ALWAYS,
        }
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        match m {
            Own::Press(Press::Dial(i))
                if Dial::ALL.get(usize::from(*i)) == Some(&Dial::Passphrase) =>
            {
                (!words(view, self.key)).then_some(Refusal::NoWords)
            }
            Own::Press(Press::Dial(_)) => None,
            Own::Press(Press::Use) => {
                if self.found.is_none() {
                    Some(Refusal::NoFind)
                } else if self.using {
                    Some(Refusal::Using)
                } else {
                    None
                }
            }
            Own::Press(Press::Show | Press::Code) if self.found.is_none() => Some(Refusal::NoFind),
            Own::Press(_)
            | Own::Field(_)
            | Own::Reveal(_)
            | Own::Searched(..)
            | Own::KeyAdded(..)
            | Own::Stopped
            | Own::Held
            | Own::Added(..) => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}
