//! The BIP-85 flow's rules: `main`'s `bip85/mod.rs` (`act_on`, `key_on`, `value`, `to_vault`).

use faraday_bip::bip39::Language;
use faraday_bip::bip85::MAX_INDEX;
use faraday_kernel::session::AddChild;
use faraday_kernel::vaults::{Put, PutRefusal};
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FlowFx, FlowMsg, Notice, Onward, Public, StepFlow,
    Steps, Tool, View,
};
use faraday_keys::Reveal;
use faraday_keys::bip85::App as KeysApp;
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_vault::Record;
use faraday_vault::records::{self, field, kind};

use crate::state::{Child, To};
use crate::{App, Bip85, Out, Own, Press};

/// The flow's steps, in order.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// Choose the parent key.
    Key,
    /// Choose the application and its length.
    App,
    /// Choose the child index.
    Index,
    /// Read the derived value.
    Value,
}

pub(crate) const ORDER: [Step; 4] = [Step::Key, Step::App, Step::Index, Step::Value];

impl Bip85 {
    /// Why the open step cannot go on: no key picked, or an index BIP-85 does not take.
    fn onward_refusal(&self) -> Option<Refusal> {
        match self.at {
            Step::Key if self.key.is_none() => Some(Refusal::NoKey),
            Step::Index if self.index().is_none() => Some(Refusal::BadIndex),
            _ => None,
        }
    }
}

impl Step {
    pub(crate) fn place(self) -> usize {
        match self {
            Step::Key => 0,
            Step::App => 1,
            Step::Index => 2,
            Step::Value => 3,
        }
    }
}

/// Why a step or a message is refused.
#[derive(Public)]
pub enum Refusal {
    /// Next on Key before a key is picked.
    NoKey,
    /// Next on Index while the index reads as no number BIP-85 takes.
    BadIndex,
    /// Practice derives no value.
    Practice,
    /// Save with no vault open.
    NoVault,
    /// Load as a key before the self-test has passed.
    SelfTest,
}

/// What a toast says.
#[derive(Public)]
pub enum Toast {
    /// There is no open vault to record the value in.
    NoVault,
    /// The vault refused the record, and the label of the vault it went to (none where it has none).
    Refused(PutRefusal, Option<Text>),
    /// Memory is short for the record: what it needs and what this computer has free, MiB.
    Short(u32, Option<u32>),
    /// The value is in the vault, under the title of this application, key and index.
    InVault(App, Option<[u8; 4]>, u32),
    /// The session refused the child as a key.
    NotAdded(faraday_keys::Refusal),
}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub enum Answer {
    /// The parent key, by its fingerprint.
    Key([u8; 4]),
    /// The application and the length chosen for it.
    App(App, usize),
    /// The child index.
    Index(u32),
}

impl Bip85 {
    /// Any change to what the value is: it goes, and every ask in flight is stale.
    fn changed(&mut self) {
        self.child = Child::Hidden;
        self.reveal.forget();
        self.asking = None;
        self.loaded = None;
        self.ticket = self.ticket.wrapping_add(1);
    }

    fn keys_app(&self) -> KeysApp {
        match self.app {
            App::Words => KeysApp::Words(self.length),
            App::Wif => KeysApp::Wif,
            App::Xprv => KeysApp::Xprv,
            App::Hex => KeysApp::Hex(self.length),
            App::Base64 => KeysApp::Base64(self.length),
            App::Base85 => KeysApp::Base85(self.length),
        }
    }

    /// Costs what `faraday_keys::bip85::child` costs. The value, through the key boundary.
    pub(crate) fn derive(&self, cx: &Ctx<'_>) -> Option<faraday_keys::Held<Text>> {
        if cx.view.mode.practice {
            return None;
        }
        let keys = cx.view.session.keys();
        let place = keys.position_of(self.key?)?;
        keys.bip85_child(
            cx.compute,
            place,
            self.keys_app(),
            self.index()?,
            Reveal::Bip85Child,
        )
    }

    /// The derivation path, as BIP-85 writes it.
    pub fn path(&self) -> Text {
        let i = self.index().unwrap_or(0);
        let n = self.length;
        match self.app {
            App::Words => Text::formatted(format_args!("m/83696968'/39'/0'/{n}'/{i}'")),
            App::Wif => Text::formatted(format_args!("m/83696968'/2'/{i}'")),
            App::Xprv => Text::formatted(format_args!("m/83696968'/32'/{i}'")),
            App::Hex => Text::formatted(format_args!("m/83696968'/128169'/{n}'/{i}'")),
            App::Base64 => Text::formatted(format_args!("m/83696968'/707764'/{n}'/{i}'")),
            App::Base85 => Text::formatted(format_args!("m/83696968'/707785'/{n}'/{i}'")),
        }
    }

    /// What the vault records of child words: the key they come from and where.
    fn child_of(&self) -> Option<faraday_vault::child::ChildOf> {
        if self.app != App::Words {
            return None;
        }
        Some(faraday_vault::child::ChildOf {
            parent: self.key?,
            language: 0,
            words: u8::try_from(self.length).ok()?,
            index: self.index()?,
        })
    }

    fn all_done_before(&self, s: Step) -> bool {
        self.done[..s.place()].iter().all(|d| *d)
    }

    /// The Index step is answered only while the index is one BIP-85 takes (`main`'s `settle`).
    fn settle(&mut self) {
        self.done[Step::Index.place()] = self.index().is_some();
    }

    fn type_key(&mut self, key: Key, cx: &Ctx<'_>) {
        if self.at != Step::Index {
            return;
        }
        match key {
            Key::Enter => {
                // As Next: a refusal leaves the card as it is, its error line showing.
                let _ = self.forward(cx);
            }
            Key::Char(c) if c.is_ascii_digit() => {
                if self.index.as_str() == "0" {
                    self.index.clear();
                }
                if self.index.len() < 10 {
                    self.index.push(c);
                }
                self.changed();
                self.settle();
            }
            Key::Backspace => {
                self.index.pop();
                self.changed();
                self.settle();
            }
            _ => {}
        }
    }

    fn press(&mut self, p: Press, cx: &Ctx<'_>) -> FlowFx<Bip85> {
        self.by_itself = false;
        match p {
            Press::Pick(fp) => {
                self.key = Some(fp);
                self.changed();
                // A key is the step's one choice: it goes straight on.
                if self.at == Step::Key {
                    self.done[Step::Key.place()] = true;
                    self.at = Step::App;
                }
            }
            Press::App(i) => {
                if let Some(&app) = App::ALL.get(usize::from(i)) {
                    self.app = app;
                    self.length = app.lengths().2;
                    self.changed();
                    // An application with no length goes straight on.
                    if !app.has_length() && self.at == Step::App {
                        self.done[Step::App.place()] = true;
                        self.at = Step::Index;
                    }
                }
            }
            Press::Length(up) => {
                let (lo, hi, _) = self.app.lengths();
                let step = if self.app == App::Words { 3 } else { 1 };
                let next = if up {
                    self.length.saturating_add(step)
                } else {
                    self.length.saturating_sub(step)
                };
                self.length = next.clamp(lo, hi);
                self.changed();
            }
            Press::Index(up) => {
                let now = i64::from(self.index().unwrap_or(0));
                let next = (now + if up { 1 } else { -1 }).clamp(0, i64::from(MAX_INDEX));
                self.index = Text::formatted(format_args!("{}", next));
                self.changed();
                self.settle();
            }
            // The value shows only once the device check answered this press's own ask; the eye
            // while it shows hides it.
            Press::Show => {
                if self.reveal.is_open(()) || (self.at == Step::Value && self.derive_possible()) {
                    match self.reveal.press(()) {
                        Some(gate) => return FlowFx::<Bip85>::none().out(Out::Reveal(gate)),
                        None => self.child = Child::Hidden,
                    }
                }
            }
            Press::Another => {
                let key = self.key;
                let ticket = self.ticket.wrapping_add(1);
                // The ask out is dropped and the count of asks goes on: a late answer opens nothing.
                let reveal = self.reveal.take_forgotten();
                *self = Bip85 {
                    key,
                    ticket,
                    reveal,
                    done: [key.is_some(), false, false, false],
                    at: if key.is_some() { Step::App } else { Step::Key },
                    ..Bip85::new()
                };
            }
            Press::Save => return self.save(cx),
            Press::Record(record) => match self.asking.take() {
                Some(To::Vault) => return self.put(cx, record),
                Some(To::Load) => return self.load(record),
                None => {}
            },
            Press::Load => {
                if self.at == Step::Value
                    && self.app == App::Words
                    && self.loaded.is_none()
                    && self.derive_possible()
                    && self.child_of().is_some()
                {
                    self.asking = Some(To::Load);
                }
            }
            Press::Unask => self.asking = None,
            Press::File => {
                if self.at == Step::Value
                    && let Some(out) = self.secret_out(cx)
                {
                    return FlowFx::<Bip85>::none().out(Out::Secret(Box::new(out)));
                }
            }
            // What the key just loaded is for: a wallet made with it, or its addresses.
            Press::Wallet => {
                if let Some(fp) = self.loaded {
                    return FlowFx::<Bip85>::none().out(Out::MakeWallet(fp));
                }
            }
            Press::Explore => {
                let keys = cx.view.session.keys();
                if let Some(place) = self
                    .loaded
                    .and_then(|fp| keys.position_of(fp))
                    .and_then(|i| u8::try_from(i).ok())
                {
                    return FlowFx::<Bip85>::none()
                        .out(Out::Explore(place))
                        .out(Out::Go(Tool::Explore));
                }
            }
            // No vault open: the vaults page, to make one or unlock one; the flow keeps its
            // choices for the way back.
            Press::Vault if cx.view.vaults.current().is_none() => {
                return FlowFx::<Bip85>::none().out(Out::Go(Tool::Vaults));
            }
            // Pressing the index's box keeps the typing in it.
            Press::Field => {}
            Press::FieldKey(t) => self.type_key(t.key, cx),
            Press::AddKey => return FlowFx::<Bip85>::none().out(Out::AddKey),
            Press::Vault => {}
        }
        FlowFx::<Bip85>::none()
    }

    /// With no key chosen yet, the only loaded key is the key and the flow stands on App. The
    /// scope is built before any key is loaded, so this runs again each time the keys change; a
    /// key taken so, before the person pressed anything, is given up again when the keys change
    /// (a second key loaded before the page opens leaves the choice to the Key card).
    fn only_key(&mut self, cx: &Ctx<'_>) {
        let keys = cx.view.session.keys();
        if self.by_itself && self.at == Step::App {
            self.key = None;
            self.done[Step::Key.place()] = false;
            self.at = Step::Key;
            self.by_itself = false;
        }
        if self.key.is_none()
            && self.at == Step::Key
            && keys.len() == 1
            && let Some(k) = keys.info(0)
        {
            self.key = Some(k.fingerprint.0);
            self.done[Step::Key.place()] = true;
            self.at = Step::App;
            self.by_itself = true;
        }
    }

    fn derive_possible(&self) -> bool {
        self.key.is_some() && self.index().is_some()
    }

    /// Save into the open vault: child words ask first whether they are recorded as a child
    /// seed.
    fn save(&mut self, cx: &Ctx<'_>) -> FlowFx<Bip85> {
        if self.at != Step::Value || !self.derive_possible() {
            return FlowFx::<Bip85>::none();
        }
        if self.child_of().is_some() {
            self.asking = Some(To::Vault);
            return FlowFx::<Bip85>::none();
        }
        self.put(cx, false)
    }

    /// The child words as a key of the session, under the live ticket: the session derives them
    /// itself, no words come here. They carry the mark of the key they come from, and are
    /// recorded as a child seed of it only when `record`.
    fn load(&mut self, record: bool) -> FlowFx<Bip85> {
        let (Some(parent), Some(index), Ok(words)) =
            (self.key, self.index(), u8::try_from(self.length))
        else {
            return FlowFx::<Bip85>::none();
        };
        FlowFx::<Bip85>::none().change(
            AddChild {
                parent: faraday_bip::keys::Fingerprint(parent),
                words,
                index,
                record,
            },
            self.ticket,
            |ticket, done| FlowMsg::Own(Own::Loaded(ticket, done)),
        )
    }

    /// The record into the vault, under the live ticket.
    fn put(&mut self, cx: &Ctx<'_>, record: bool) -> FlowFx<Bip85> {
        let Some(value) = self.derive(cx) else {
            return FlowFx::<Bip85>::none();
        };
        let title = self.title();
        let path = self.path();
        let rec = match self.app {
            App::Base64 | App::Base85 => Record::new(kind::ENTRY)
                .with(field::TITLE, title.as_bytes())
                .with(field::PASSWORD, value.as_bytes())
                .with(field::NOTES, path.as_bytes()),
            App::Words => {
                let Ok(m) = faraday_keys::words::parse(cx.compute, Language::English, &value)
                else {
                    return FlowFx::<Bip85>::none();
                };
                let mut r = Record::new(kind::KEY).with(field::KEY, &records::words_payload(&m));
                if let Some(of) = self
                    .child_of()
                    .filter(|_| record)
                    .and_then(|o| faraday_vault::child::payload(&o))
                {
                    r = r.with(field::KEY_CHILD, &of);
                }
                let parent_online = self
                    .key
                    .and_then(|f| cx.view.session.keys().position_of(f))
                    .and_then(|i| cx.view.session.keys().info(i))
                    .is_some_and(|k| cx.view.session.keys().made_online(k.fingerprint));
                if cx.view.mode.online || parent_online {
                    records::mark_made_online(&mut r);
                }
                r
            }
            App::Wif | App::Xprv | App::Hex => {
                let note = Text::formatted(format_args!(
                    "{}\n{}\n{}",
                    title.as_str(),
                    path.as_str(),
                    value.as_str()
                ));
                Record::new(kind::NOTE).with(field::NOTE, note.as_bytes())
            }
        };
        FlowFx::<Bip85>::none().change(
            Put {
                vault: None,
                record: rec,
                also: false,
            },
            self.ticket,
            |ticket, done| FlowMsg::Own(Own::Put(ticket, done)),
        )
    }
}

impl StepFlow for Bip85 {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = &[];

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: ORDER.to_vec(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    /// Each step's section of the Guide.
    fn guide_part(&self, s: Step) -> Option<&'static str> {
        Some(match s {
            Step::Key => "bip85.key",
            Step::App => "bip85.app",
            Step::Index => "bip85.index",
            Step::Value => "bip85.result",
        })
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        if !self.done[s.place()] {
            return None;
        }
        match s {
            Step::Key => self.key.map(Answer::Key),
            Step::App => Some(Answer::App(self.app, self.length)),
            Step::Index => self.index().map(Answer::Index),
            Step::Value => None,
        }
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.key.is_some()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn start(_carried: &mut Carried, cx: &Ctx<'_>) -> (Bip85, FlowFx<Bip85>) {
        let mut flow = Bip85::new();
        flow.only_key(cx);
        (flow, FlowFx::<Bip85>::none())
    }

    fn onward(&self, _view: &View<'_>) -> Onward<Refusal> {
        match self.at {
            // A step of one choice moves on by itself (a WIF or xprv has no length to set).
            Step::Key | Step::Value => Onward::Hidden,
            Step::App if matches!(self.app, App::Wif | App::Xprv) => Onward::Hidden,
            _ => Onward::of(self.onward_refusal()),
        }
    }

    fn forward(&mut self, _cx: &Ctx<'_>) -> Result<FlowFx<Bip85>, Refusal> {
        if let Some(why) = self.onward_refusal() {
            return Err(why);
        }
        self.done[self.at.place()] = true;
        if let Some(next) = ORDER.get(self.at.place() + 1) {
            self.at = *next;
        }
        Ok(FlowFx::<Bip85>::none())
    }

    fn back(&mut self) -> Back {
        self.by_itself = false;
        // Back over "Record it as a child seed?" puts the question away and stays.
        if self.asking.take().is_some() {
            return Back::Stepped;
        }
        match self.at.place().checked_sub(1).and_then(|i| ORDER.get(i)) {
            Some(prev) => {
                self.at = *prev;
                Back::Stepped
            }
            None => Back::Leave,
        }
    }

    fn open(&mut self, s: Step) -> bool {
        if s != self.at && self.all_done_before(s) {
            self.at = s;
        }
        true
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<Bip85> {
        match m {
            Own::Press(p) => self.press(p, cx),
            Own::Key(k) => {
                self.type_key(k, cx);
                FlowFx::<Bip85>::none()
            }
            // Only the live ask's answer shows a value, on Value; any edit since dropped the ask.
            Own::Reveal(a) => {
                if self.reveal.answer(a).is_some() {
                    if self.at == Step::Value
                        && let Some(held) = self.derive(cx)
                    {
                        self.child = Child::Shown(held);
                    } else {
                        self.reveal.hide();
                    }
                }
                FlowFx::<Bip85>::none()
            }
            Own::Put(ticket, done) => {
                if ticket != self.ticket {
                    return FlowFx::<Bip85>::none();
                }
                match done {
                    Ok(()) => FlowFx::<Bip85>::none().note(Toast::InVault(
                        self.app,
                        self.key,
                        self.index().unwrap_or(0),
                    )),
                    // Short of memory, the toast waits for what this computer has free.
                    Err(PutRefusal::Short(need)) => FlowFx::<Bip85>::none().ask(
                        faraday_port::ask::Memory,
                        (ticket, need),
                        |at, free| FlowMsg::Own(Own::Memory(at, free)),
                    ),
                    Err(why) => FlowFx::<Bip85>::none().note(put_refused(why, &cx.view)),
                }
            }
            Own::Memory((ticket, need), free) => {
                if ticket != self.ticket {
                    return FlowFx::<Bip85>::none();
                }
                FlowFx::<Bip85>::none().note(Toast::Short(need, free))
            }
            // On a later step the flow stays on the key the person picked; a value shown as Add a
            // key was pressed is hidden either way (`main`'s `took`).
            Own::Took(fp) => {
                if self.at == Step::Key {
                    self.key = Some(fp);
                }
                self.changed();
                FlowFx::<Bip85>::none()
            }
            Own::Loaded(ticket, done) => {
                if ticket != self.ticket {
                    return FlowFx::<Bip85>::none();
                }
                match done {
                    // The Value card says so and offers what the key is for.
                    Ok(key) => {
                        self.loaded = cx.view.session.key(key).map(|k| k.fingerprint.0);
                        FlowFx::<Bip85>::none()
                    }
                    Err(why) => FlowFx::<Bip85>::none().note(Toast::NotAdded(why)),
                }
            }
        }
    }

    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<Bip85> {
        match n {
            // The Devices sheet a Show brings up hides the page: the value goes, its ask stays, so
            // the answer after I understand opens it.
            Notice::Hide => {
                self.child = Child::Hidden;
                self.reveal.hide();
                self.asking = None;
                self.ticket = self.ticket.wrapping_add(1);
            }
            // A key came or went: with none chosen, the only loaded key is the key; a key the
            // child words loaded as that is gone takes its offers with it.
            Notice::Shared(_) => {
                let keys = cx.view.session.keys();
                if self.loaded.is_some_and(|fp| keys.position_of(fp).is_none()) {
                    self.loaded = None;
                }
                self.only_key(cx);
            }
            // The page left: a question waiting goes unanswered, so it is not up on the way back.
            Notice::Left => {
                self.asking = None;
                self.reveal.forget();
            }
            Notice::Facts(_) | Notice::LockStopped => {}
        }
        FlowFx::<Bip85>::none()
    }

    /// The person ended the flow: the value and every ask in flight go.
    fn discard(&mut self) {
        self.changed();
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        match m {
            Own::Press(Press::Show) if view.mode.practice => Some(Refusal::Practice),
            Own::Press(Press::Save) if view.mode.practice => Some(Refusal::Practice),
            Own::Press(Press::Save) if view.vaults.current().is_none() => Some(Refusal::NoVault),
            Own::Press(Press::Load) if view.mode.practice => Some(Refusal::Practice),
            Own::Press(Press::File) if view.mode.practice => Some(Refusal::Practice),
            Own::Press(Press::Load)
                if !matches!(view.facts.selftest, faraday_kernel::SelfTest::Passed) =>
            {
                Some(Refusal::SelfTest)
            }
            Own::Press(_)
            | Own::Key(_)
            | Own::Reveal(_)
            | Own::Put(..)
            | Own::Memory(..)
            | Own::Took(_)
            | Own::Loaded(..) => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        self.child = Child::Hidden;
        self.reveal.forget();
        Ending::Cancelled
    }
}

/// What a refused Save says, one answer for each way the vault refuses.
pub(crate) fn put_refused(why: PutRefusal, view: &View<'_>) -> Toast {
    match why {
        PutRefusal::NoVault => Toast::NoVault,
        PutRefusal::Short(need) => Toast::Short(need, None),
        why => Toast::Refused(why, faraday_present::vault_put::vault_label(view)),
    }
}
