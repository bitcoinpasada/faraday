use faraday_bip::keys::Fingerprint;
use faraday_kernel::reveal::Reveal;
use faraday_kernel::session::{
    self, AezeedRefusal, Draw, ForgetAezeed, ForgetSet, HoldShare, LoadVaultKey, NoRandomness,
    ReadAezeed, ShareRefusal, VaultKeyRefusal,
};
use faraday_kernel::shared::Changed;
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FactsChanged, FlowFx, Notice, Onward, Public,
    StepFlow, Steps, Ticket, View,
};
use faraday_port::bytes::Bytes;
use faraday_port::event::Key;
use faraday_text::{Text, text};

use crate::make::{self, Shape};
use crate::set::{self, SetAct, SetState};
use crate::state::Failed;
use crate::target::{Slip, TAKE_MAX, Target, slip_after, slip_fits, slip_need};
use crate::value::{Eye, Typed, WORDS, copy_is};
use crate::vault_key::{self, NoVaultKey};
use crate::{Convert, Out, Own, Press};
use faraday_keys::slip39_set::SetFacts;
use faraday_text::secret::SecretText;

/// The flow's steps, in order: Settings only where the target pressed has any.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// Choose the key to convert.
    From,
    /// Choose the form to write.
    To,
    /// Set the form's settings.
    Settings,
    /// Read the result.
    Result,
}

impl Step {
    pub(crate) fn index(self) -> usize {
        match self {
            Step::From => 0,
            Step::To => 1,
            Step::Settings => 2,
            Step::Result => 3,
        }
    }
}

/// Why a step or a message is refused.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The key is not loaded, or none is chosen.
    NoKey,
    /// No target is pressed.
    NoTarget,
    /// The row or control does not apply to the key or the card.
    NotOffered,
    /// A draw of randomness is awaited.
    Waiting,
    /// A stick is attached: no copy is typed or used.
    Stick,
    /// Practice takes no set's shares: a set typed in is a key typed in.
    Practice,
    /// A step of codex32's shares needed past BIP-93's: 0 (the secret alone), else 2 to 9.
    Needed,
    /// A step of codex32's shares made past the shares needed or 31.
    Made,
    /// A step of codex32's shares made while the secret alone is asked for: one string.
    Alone,
}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub enum Answer {
    /// The key converted, by its fingerprint.
    Key(Fingerprint),
    /// The SLIP-39 set held, by its identifier.
    Set(u16),
    /// The form chosen.
    Target(Target),
    /// The action on the set held.
    Act(SetAct),
    /// The settings chosen.
    Settings,
    /// The result is made.
    Made,
}

/// What the flow tells with a note: nothing else changes.
#[derive(Public, PartialEq, Eq)]
pub enum Said {
    /// The session had no randomness to give.
    NoRandomness,
    /// An aezeed read held nothing.
    Aezeed(NoAezeed),
    /// A share typed was not held, for this reason.
    Share(Text),
    /// The key of an open vault is loaded and is the source.
    VaultKeyLoaded {
        /// The fingerprint of the key loaded.
        fingerprint: Fingerprint,
        /// The label of the vault it came from.
        vault: Text,
    },
    /// The key of an open vault was not loaded, for this reason.
    VaultKey(NoVaultKey),
}

/// Why an aezeed read held nothing, as the entry words it.
#[derive(Public, PartialEq, Eq)]
pub enum NoAezeed {
    /// The words typed are not 24 (their number).
    Count(usize),
    /// The word at this place, from 1, is not on the list.
    NotInList(usize),
    /// The keys' own words: a stick attached, not an aezeed for this passphrase, a published
    /// sample node or a node that is a wallet's.
    Refused(Text),
}

fn makes_secrets(view: &View<'_>) -> bool {
    !view.mode.practice
}

/// The target at `place`, if it is offered for the key chosen.
fn row_for(c: &Convert, view: &View<'_>, place: u8) -> Option<Target> {
    let target = Target::at(place)?;
    key_for(c, view, target).map(|_| target)
}

/// The place and facts of the source chosen, if it is still there: the aezeed the session holds
/// (`Keys::AEZEED_SOURCE`), or the loaded key of the fingerprint.
fn source_of<'k>(
    c: &Convert,
    keys: &'k faraday_keys::Keys,
) -> Option<(usize, &'k faraday_keys::KeyInfo)> {
    let i = if c.aezeed {
        faraday_keys::Keys::AEZEED_SOURCE
    } else {
        keys.position_of(c.key?.0)?
    };
    let info = keys.source_info(i)?;
    (!c.aezeed || Some(info.fingerprint) == c.key).then_some((i, info))
}

/// The facts of the SLIP-39 set held, while it is this flow's source.
fn set_facts<'k>(c: &Convert, keys: &'k faraday_keys::Keys) -> Option<&'k SetFacts> {
    c.set.as_ref()?;
    keys.slip39_set_facts()
}

/// The place of the key chosen, if `target` is offered for it.
fn key_for(c: &Convert, view: &View<'_>, target: Target) -> Option<usize> {
    let keys = view.session.keys();
    let (i, info) = source_of(c, keys)?;
    target.applies(info).then_some(i)
}

impl Convert {
    /// The place and facts of the source chosen, if it is still there.
    pub(crate) fn source<'k>(
        &self,
        keys: &'k faraday_keys::Keys,
    ) -> Option<(usize, &'k faraday_keys::KeyInfo)> {
        source_of(self, keys)
    }

    fn order(&self) -> Vec<Step> {
        let mut order = vec![Step::From, Step::To];
        let acting = self.set.as_ref().is_some_and(|s| s.act.is_some());
        if self.settings && (self.target.is_some() || acting) {
            order.push(Step::Settings);
        }
        order.push(Step::Result);
        order
    }

    /// Drops the value and what is typed to check it.
    fn drop_value(&mut self) {
        self.held = None;
        self.reveal.forget();
        self.eye = Eye::Shut;
        self.check = None;
        self.found = None;
        self.found_part = None;
        self.found_scan = None;
    }

    /// Drops the result, as leaving its card does; with `keep_target` the target stays, for
    /// its Settings card. Any draw awaited is forgotten.
    fn drop_result(&mut self, keep_target: bool) {
        self.drop_value();
        self.draw.forget();
        self.part = 0;
        self.checkable = false;
        self.failed = None;
        self.paths.clear();
        self.done[Step::Settings.index()] = false;
        self.done[Step::Result.index()] = false;
        if let Some(set) = self.set.as_mut() {
            set.refused = None;
        }
        if !keep_target {
            self.target = None;
            self.settings = false;
            self.done[Step::To.index()] = false;
            if let Some(set) = self.set.as_mut() {
                set.act = None;
            }
        }
    }

    /// Chooses `key`, and To opens. Another key starts a SLIP-39 shape afresh.
    fn choose(&mut self, key: Fingerprint) {
        self.drop_result(false);
        self.aezeed = false;
        self.set = None;
        if self.key != Some(key) {
            self.slip_t = 1;
            self.slip = vec![(2, 3)];
        }
        self.key = Some(key);
        self.done[Step::From.index()] = true;
        self.step_to(Step::To);
    }

    /// The aezeed the session now holds, whose seed has fingerprint `key`, is the source, and To
    /// opens.
    fn choose_aezeed(&mut self, key: Fingerprint) {
        self.choose(key);
        self.aezeed = true;
        self.owed = true;
    }

    /// The session is told to drop the aezeed and the SLIP-39 set it holds, whichever this flow
    /// holds or asked for.
    fn forget_aezeed(&mut self) -> FlowFx<Convert> {
        self.forgets().into_effects()
    }

    /// The same, as what the flow owes.
    fn forgets(&mut self) -> faraday_kernel::Owed<Convert> {
        let mut fx = faraday_kernel::Owed::<Convert>::none();
        if self.owed || self.aezeed || self.reading.live() {
            self.owed = false;
            fx = fx.forget(ForgetAezeed, |_, ()| {
                faraday_kernel::FlowMsg::Own(Own::Forgot)
            });
        }
        if self.owed_set || self.set.is_some() || self.sharing.live() {
            self.owed_set = false;
            fx = fx.forget(ForgetSet, |_, ()| faraday_kernel::FlowMsg::Own(Own::Forgot));
        }
        fx
    }

    /// The key of an open vault is asked of the session to load, as the vault's own Load does.
    /// An ask still out is answered in its own turn and only the newest ticket counts.
    fn load_vault_key(&mut self, fp: Fingerprint) -> FlowFx<Convert> {
        let none = FlowFx::<Convert>::none();
        let Some(row) = self.vault_keys.iter().find(|r| r.fingerprint == fp) else {
            return none;
        };
        let change = LoadVaultKey {
            vault: row.vault,
            record: row.record,
            fingerprint: fp,
            wallet: None,
        };
        let ticket = self.loading.begin();
        none.change(change, ticket, |ticket, answer| {
            faraday_kernel::FlowMsg::Own(Own::VaultKey { ticket, answer })
        })
    }

    /// The session's answer: the key is loaded and is the source, with a note of where it came
    /// from, or the note says why it was not loaded.
    fn vault_key_loaded(
        &mut self,
        ticket: Ticket,
        answer: Result<Fingerprint, VaultKeyRefusal>,
    ) -> FlowFx<Convert> {
        let none = FlowFx::<Convert>::none();
        if !self.loading.take(ticket) {
            return none;
        }
        match answer {
            Ok(fp) => {
                let from = self
                    .vault_keys
                    .iter()
                    .find(|r| r.fingerprint == fp)
                    .map(|r| r.vault_name.clone())
                    .unwrap_or_default();
                let forgot = self.forget_aezeed();
                self.choose(fp);
                forgot.note(Said::VaultKeyLoaded {
                    fingerprint: fp,
                    vault: from,
                })
            }
            Err(why) => match NoVaultKey::of(why) {
                Some(said) => none.note(Said::VaultKey(said)),
                None => none,
            },
        }
    }

    /// A typed share is given to the session to hold. A share still out is answered by the
    /// session in its own turn, and only the newest ticket counts.
    pub(crate) fn hold_share(&mut self, share: SecretText) -> FlowFx<Convert> {
        let ticket = self.sharing.begin();
        self.owed_set = true;
        FlowFx::<Convert>::none().change(HoldShare { share }, ticket, |ticket, answer| {
            faraday_kernel::FlowMsg::Own(Own::Share { ticket, answer })
        })
    }

    /// The session's answer to the share: the set it holds is the source and From is done once an
    /// action is offered, or the note says why the share was not held.
    fn share_held(
        &mut self,
        ticket: Ticket,
        answer: Result<(), ShareRefusal>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Convert> {
        let none = FlowFx::<Convert>::none();
        if !self.sharing.take(ticket) {
            return none;
        }
        match answer {
            Ok(()) => {
                // The session holds the share: the box is emptied for the next, the card stays.
                self.forget_typed();
                let Some(f) = cx.view.session.keys().slip39_set_facts() else {
                    return none;
                };
                let ready = set::offered(f, SetAct::Add).is_ok();
                self.choose_set(f.identifier, ready);
                none
            }
            Err(ShareRefusal::Refused(why)) => none.note(Said::Share(why)),
            Err(ShareRefusal::Moving) => none,
        }
    }

    /// The set the session holds is the source; nothing is chosen or made. The shape of a set to
    /// be made is kept while the set is the one already the source.
    fn choose_set(&mut self, identifier: u16, ready: bool) {
        let kept = self.set.is_some();
        self.drop_result(false);
        self.aezeed = false;
        self.key = None;
        if !kept {
            self.slip_t = 1;
            self.slip = vec![(2, 3)];
        }
        self.set = Some(SetState::fresh(identifier));
        self.done[Step::From.index()] = ready;
        self.step_to(Step::From);
    }

    /// What `forward` refuses with on the open step, and so what Continue is drawn refused with.
    fn forward_refusal(&self, view: &View<'_>) -> Option<Refusal> {
        match self.at {
            Step::From => (!self.done[Step::From.index()]).then_some(Refusal::NoKey),
            Step::To if self.set.is_some() => self
                .set
                .as_ref()
                .is_none_or(|s| s.act.is_none())
                .then_some(Refusal::NoTarget),
            Step::Settings if self.set.is_some() => {
                let held = set_facts(self, view.session.keys());
                let waits = match (&self.set, held) {
                    (Some(x), Some(f)) if x.act == Some(SetAct::Rotate) => !set::rotate_ready(f, x),
                    (Some(x), Some(_)) => x.act.is_none(),
                    (Some(_), None) => true,
                    (None, _) => false,
                };
                waits.then_some(Refusal::NotOffered)
            }
            Step::To | Step::Settings => self.target.is_none().then_some(Refusal::NoTarget),
            Step::Result => None,
        }
    }

    /// The Settings card of `act`.
    fn open_set_act(&mut self, f: &SetFacts, act: SetAct) {
        self.drop_result(false);
        self.set = Some(SetState::acting(f, act));
        self.settings = true;
        self.done[Step::To.index()] = true;
        self.step_to(Step::Settings);
    }

    /// What `act` makes, from the settings: a share at once, or the new set once the randomness
    /// is drawn. Rotate waits for every share to be pressed destroyed.
    fn make_set(&mut self, cx: &Ctx<'_>) -> FlowFx<Convert> {
        let none = FlowFx::<Convert>::none;
        let keys = cx.view.session.keys();
        let (Some(f), Some(state)) = (set_facts(self, keys).cloned(), self.set.as_ref()) else {
            return none();
        };
        match state.act {
            None => none(),
            Some(SetAct::Rotate) => {
                if !set::rotate_ready(&f, state) {
                    return none();
                }
                self.tries = 0;
                self.ask_rotation(&f)
            }
            Some(_) => {
                self.finish_set(&[], cx);
                none()
            }
        }
    }

    /// The randomness a new set takes, asked for.
    fn ask_rotation(&mut self, f: &SetFacts) -> FlowFx<Convert> {
        let n = slip_need(f.secret_len, self.slip_t, &self.slip);
        let ticket = self.draw.begin();
        FlowFx::<Convert>::none().change(
            Draw {
                what: "convert split",
                n,
            },
            ticket,
            |ticket, answer| faraday_kernel::FlowMsg::Own(Own::Drew { ticket, answer }),
        )
    }

    /// The share or the new set the keys make, or why not: Result opens. A new set that drew the
    /// old identifier asks the randomness again, as `main` did, up to eight times. `true` where
    /// it should be asked again.
    fn finish_set(&mut self, random: &[u8], cx: &Ctx<'_>) -> bool {
        use crate::value::Value;
        use faraday_keys::slip39_set::SetRefused;
        let keys = cx.view.session.keys();
        let Some(state) = self.set.as_ref() else {
            return false;
        };
        let why = faraday_keys::Reveal::PaperForm;
        let (act, group, member) = (state.act, state.group, state.member);
        let given: Result<Value, SetRefused> = match act {
            Some(SetAct::Add | SetAct::Replace) => {
                keys.slip39_set_share(group, member, why).map(Value::Text)
            }
            Some(SetAct::Rotate) => keys
                .slip39_set_rotated(self.slip_t, &crate::target::groups(&self.slip), random, why)
                .map(Value::Set),
            None => return false,
        };
        if matches!(given, Err(SetRefused::SameIdentifier)) && self.tries < 8 {
            self.tries += 1;
            return true;
        }
        self.drop_result(true);
        let (held, refused) = match given {
            Ok(value) => (Some(value), None),
            Err(why) => (None, Some(set::refused_text(&why))),
        };
        self.checkable = held.is_some();
        self.held = held;
        if let Some(state) = self.set.as_mut() {
            state.refused = refused;
        }
        self.done[Step::Settings.index()] = true;
        self.done[Step::Result.index()] = true;
        self.step_to(Step::Result);
        false
    }

    /// The typed aezeed words and passphrase are given to the session to read and hold. A read
    /// still out is answered by the session as stopped and its ticket no longer counts.
    pub(crate) fn read_aezeed(
        &mut self,
        words: SecretText,
        passphrase: SecretText,
    ) -> FlowFx<Convert> {
        let ticket = self.reading.begin();
        self.owed = true;
        FlowFx::<Convert>::none().change(
            ReadAezeed { words, passphrase },
            ticket,
            |ticket, answer| faraday_kernel::FlowMsg::Own(Own::Aezeed { ticket, answer }),
        )
    }

    /// The session's answer to the read: the aezeed it holds is the source, or the note says why
    /// none is.
    fn aezeed_read(
        &mut self,
        ticket: Ticket,
        answer: Result<Fingerprint, AezeedRefusal>,
    ) -> FlowFx<Convert> {
        let none = FlowFx::<Convert>::none();
        if !self.reading.take(ticket) {
            return none;
        }
        match answer {
            Ok(fp) => {
                // The session holds the aezeed: what was typed goes with the card.
                self.close_entry();
                self.choose_aezeed(fp);
                none
            }
            Err(AezeedRefusal::Count(n)) => none.note(Said::Aezeed(NoAezeed::Count(n))),
            Err(AezeedRefusal::NotInList(k)) => none.note(Said::Aezeed(NoAezeed::NotInList(k))),
            Err(AezeedRefusal::Refused(why)) => none.note(Said::Aezeed(NoAezeed::Refused(why))),
            // Said by the press that stopped it, or by a session that is moving.
            Err(AezeedRefusal::Moving | AezeedRefusal::Stopped) => none,
        }
    }

    pub(crate) fn groups_made(&self) -> Vec<u8> {
        let rotating = self.set.as_ref().and_then(|s| s.act) == Some(SetAct::Rotate);
        if self.target == Some(Target::SlipSet) || rotating {
            self.slip.iter().map(|g| g.1).collect()
        } else {
            Vec::new()
        }
    }

    /// Works out what the open eye shows.
    fn refresh_eye(&mut self) {
        if matches!(self.eye, Eye::Open(_)) {
            let shown = self.held.as_ref().map(|v| {
                v.display(&self.groups_made(), self.part, &WORDS)
                    .unwrap_or_default()
            });
            self.eye = shown.map_or(Eye::Shut, Eye::Open);
            if matches!(self.eye, Eye::Shut) {
                self.reveal.hide();
            }
        }
    }

    /// The share that shows and the count, for a result of several.
    pub fn part_of(&self) -> Option<(usize, usize)> {
        let n = self.held.as_ref().map_or(0, crate::value::Value::count);
        (n > 1).then(|| (self.part.min(n - 1), n))
    }

    fn seed_len(&self, view: &View<'_>) -> usize {
        if let Some(f) = set_facts(self, view.session.keys()) {
            return f.secret_len;
        }
        source_of(self, view.session.keys())
            .and_then(|(_, k)| k.seed_len)
            .unwrap_or(32)
    }

    fn open_settings(&mut self, target: Target) {
        self.drop_result(false);
        self.target = Some(target);
        self.settings = true;
        self.done[Step::To.index()] = true;
        self.step_to(Step::Settings);
    }

    /// A key typed into Check my copy; whether it was taken.
    fn check_key(&mut self, key: Key) -> bool {
        let Some(check) = self.check.as_mut() else {
            return false;
        };
        match key {
            // Every value with a check is printable ASCII: anything else cannot be part of a
            // right copy, and is not typed.
            Key::Char(ch) if !(' '..='~').contains(&ch) => return true,
            Key::Char(ch) => check.text.push(ch),
            Key::Backspace | Key::Delete => {
                check.text.pop();
            }
            Key::Enter => self.compare(),
            Key::Escape => self.toggle_check(),
            _ => return false,
        }
        if !matches!(key, Key::Enter | Key::Escape) {
            self.found = None;
            self.found_part = None;
            self.found_scan = None;
        }
        true
    }

    fn toggle_check(&mut self) {
        self.found = None;
        self.found_part = None;
        self.found_scan = None;
        self.check = match (&self.check, &self.held) {
            (None, Some(_)) if self.checkable => Some(Typed::default()),
            _ => None,
        };
    }

    /// Compares what is typed with the value. A match closes the check; a difference wipes
    /// what was typed. Nothing typed compares nothing.
    fn compare(&mut self) {
        use crate::value::Value;
        let target = self.target;
        let (Some(check), Some(value)) = (self.check.as_mut(), self.held.as_ref()) else {
            return;
        };
        if check.text.is_empty() {
            return;
        }
        let (same, part) = match value {
            Value::Text(t) => (copy_is(target, check.text.as_str(), t), None),
            Value::Set(parts) => {
                let hit = parts
                    .iter()
                    .position(|p| copy_is(target, check.text.as_str(), p));
                (
                    hit.is_some(),
                    hit.filter(|_| parts.len() > 1).map(|i| i + 1),
                )
            }
            Value::Code(..) => return,
        };
        check.text.clear();
        self.found = Some(same);
        self.found_part = part;
        self.found_scan = None;
        if same {
            self.check = None;
        }
    }

    fn make(&mut self, target: Target, cx: &Ctx<'_>) -> FlowFx<Convert> {
        let Some(_) = key_for(self, &cx.view, target) else {
            return FlowFx::<Convert>::none();
        };
        if target.draws_randomness() && !makes_secrets(&cx.view) {
            return FlowFx::<Convert>::none();
        }
        let settings = target.has_settings() && makes_secrets(&cx.view);
        let (keys, i) = (
            cx.view.session.keys(),
            key_for(self, &cx.view, target).unwrap_or(0),
        );
        let n = make::need(keys, i, target, &self.shape(settings, &[]));
        if n == 0 {
            self.finish(target, settings, &[], cx);
            return FlowFx::<Convert>::none();
        }
        let ticket = self.draw.begin();
        FlowFx::<Convert>::none().change(
            Draw {
                what: "convert split",
                n,
            },
            ticket,
            |ticket, answer| faraday_kernel::FlowMsg::Own(Own::Drew { ticket, answer }),
        )
    }

    fn shape<'a>(&'a self, settings: bool, taken: &'a [[u8; 4]]) -> Shape<'a> {
        let (parts, k, n) = if settings {
            (self.parts, self.k, self.n)
        } else {
            (2, 0, 1)
        };
        Shape {
            parts,
            k,
            n,
            slip_t: self.slip_t,
            slip: &self.slip,
            taken,
        }
    }

    /// The press's result: the value, or the line in its place. Result opens.
    fn finish(&mut self, target: Target, settings: bool, random: &[u8], cx: &Ctx<'_>) {
        let Some(i) = key_for(self, &cx.view, target) else {
            return;
        };
        let keys = cx.view.session.keys();
        let Some(info) = keys.source_info(i) else {
            return;
        };
        let taken = if target == Target::Codex32 {
            crate::taken::ids(&cx.view, &self.others)
        } else {
            Vec::new()
        };
        let given = make::convert(
            keys,
            cx.compute,
            i,
            target,
            &self.shape(settings, &taken),
            random,
        );
        let (checkable, paths) = (
            target.checks(info.language),
            paths_of(&cx.view, info.fingerprint),
        );
        self.drop_result(false);
        let (held, failed) = match given {
            Ok(value) => (Some(value), None),
            Err(faraday_keys::Convert::NotSameWallet) => (None, Some(Failed::NotSameWallet)),
            Err(_) => (None, Some(Failed::NotGiven)),
        };
        self.checkable = checkable && failed.is_none();
        self.held = held;
        self.failed = failed;
        self.target = Some(target);
        self.settings = settings;
        self.paths = paths;
        for step in [Step::To, Step::Settings, Step::Result] {
            self.done[step.index()] = true;
        }
        self.step_to(Step::Result);
    }

    fn drew(
        &mut self,
        ticket: Ticket,
        answer: Result<Bytes, NoRandomness>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Convert> {
        if !self.draw.take(ticket) {
            return FlowFx::<Convert>::none();
        }
        let Ok(bytes) = answer else {
            return FlowFx::<Convert>::none().note(Said::NoRandomness);
        };
        if let Some(target) = self.target {
            // The key is found again by its fingerprint: the places may have moved.
            self.finish(target, self.settings, bytes.expose(), cx);
        } else if self.set.as_ref().and_then(|s| s.act) == Some(SetAct::Rotate)
            && let Some(f) = set_facts(self, cx.view.session.keys()).cloned()
            && self.finish_set(bytes.expose(), cx)
        {
            return self.ask_rotation(&f);
        }
        FlowFx::<Convert>::none()
    }

    fn press(&mut self, p: Press, cx: &Ctx<'_>) -> FlowFx<Convert> {
        let none = FlowFx::<Convert>::none;
        match p {
            Press::Key(fp) => {
                if cx.view.session.keys().position_of(fp.0).is_some() {
                    self.close_entry();
                    let forgot = self.forget_aezeed();
                    self.choose(fp);
                    return forgot;
                }
            }
            Press::VaultKey(fp) => {
                self.close_entry();
                return self.load_vault_key(fp);
            }
            // The row of the aezeed or the set held, drawn once From is answered: it closes the card
            // typed into and opens To.
            Press::Held => {
                if self.done[Step::From.index()] {
                    self.close_entry();
                    self.step_to(Step::To);
                }
            }
            Press::Ways(w) => match w {
                faraday_ways_in::Press::AddAKey => {
                    self.close_entry();
                    return none().out(Out::AddKey);
                }
                // The part keeps whether Other forms is open.
                open @ faraday_ways_in::Press::OtherForms => {
                    let _ = faraday_ways_in::update(
                        &mut self.ways,
                        faraday_ways_in::Msg::Press(open),
                        cx,
                    );
                }
                faraday_ways_in::Press::Aezeed => self.open_entry(crate::Entry::Aezeed),
                // Convert's one form beyond a loaded key: a SLIP-39 set, typed one share at a time.
                faraday_ways_in::Press::Form(code)
                    if faraday_forms::Form::from_code(code)
                        == Some(faraday_forms::Form::Slip39) =>
                {
                    self.open_entry(crate::Entry::Set);
                }
                // Convert's opener offers no other way; a press on the field is the field's own
                // (`Own::from`).
                faraday_ways_in::Press::Form(_)
                | faraday_ways_in::Press::Scan
                | faraday_ways_in::Press::SeedQr
                | faraday_ways_in::Press::Field(_)
                | faraday_ways_in::Press::Grid(_) => {}
            },
            Press::To(place) => {
                let Some(target) = row_for(self, &cx.view, place) else {
                    return none();
                };
                self.test_net =
                    cx.view.session.keys().network() != faraday_bip::keys::Network::Mainnet;
                if target.draws_randomness() && !makes_secrets(&cx.view) {
                    return none();
                }
                if target.has_settings() && makes_secrets(&cx.view) {
                    self.open_settings(target);
                } else {
                    return self.make(target, cx);
                }
            }
            Press::Parts(by) => self.parts = self.parts.saturating_add_signed(by).clamp(2, 4),
            Press::K(by) => {
                self.k = match (self.k, by.signum()) {
                    (0, 1) => 2,
                    (0, _) | (2, -1) => 0,
                    (k, d) => k.saturating_add_signed(d).clamp(2, 9),
                };
                self.n = if self.k == 0 {
                    1
                } else {
                    self.n.clamp(self.k, 31).max(self.k)
                };
            }
            Press::N(by) => {
                if self.k > 0 {
                    self.n = self.n.saturating_add_signed(by).clamp(self.k, 31);
                }
            }
            Press::Slip(by) => {
                let len = self.seed_len(&cx.view);
                let (t, slip) = slip_after(self.slip_t, &self.slip, by);
                if slip_need(len, t, &slip) <= TAKE_MAX {
                    (self.slip_t, self.slip) = (t, slip);
                }
            }
            Press::Part(d) => {
                if let Some((at, n)) = self.part_of() {
                    self.part = if d < 0 {
                        at.saturating_sub(1)
                    } else {
                        (at + 1).min(n - 1)
                    };
                    self.refresh_eye();
                }
            }
            // The value shows only once the device check answered this press's own ask; Show
            // while it shows hides it.
            Press::Show => {
                if self.held.is_some() {
                    // A value drawn as a code (a SeedQR) asks as a code: every other secret goes
                    // off the screen before it shows.
                    let code = matches!(self.held, Some(crate::value::Value::Code(..)));
                    let asked = if code {
                        self.reveal.press_code(())
                    } else {
                        self.reveal.press(())
                    };
                    match asked {
                        Some(gate) => return none().out(Out::Reveal(gate)),
                        None => self.eye = Eye::Shut,
                    }
                }
            }
            // A code's copy is scanned back: the scanner takes that form of code alone and
            // names every other kind on its line; the code read is compared in the store.
            Press::Check if self.target.is_some_and(Target::is_code) => {
                self.found = None;
                self.found_part = None;
                self.found_scan = None;
                let compact = self.target == Some(Target::CompactSeedQr);
                return none().out(Out::Scan(faraday_kernel::ScanFor::CheckSeedQr { compact }));
            }
            Press::Check => self.toggle_check(),
            // Pressing the copy's box keeps the typing in it.
            Press::Copy => {}
            Press::CopyKey(t) => {
                self.check_key(t.key);
            }
            Press::Compare => self.compare(),
            Press::CheckClear => {
                self.found = None;
                self.found_part = None;
                self.found_scan = None;
                if let Some(c) = self.check.as_mut() {
                    c.text.clear();
                }
            }
            Press::SetAct(act) => {
                if let Some(f) = set_facts(self, cx.view.session.keys()).cloned()
                    && set::offered(&f, act).is_ok()
                {
                    self.open_set_act(&f, act);
                }
            }
            Press::SetGroup(by) => {
                let Some(f) = set_facts(self, cx.view.session.keys()).cloned() else {
                    return none();
                };
                let groups = set::quorum_groups(&f);
                if let Some(x) = self.set.as_mut()
                    && let Some(at) = groups.iter().position(|&g| g == x.group)
                {
                    let n = groups.len();
                    x.group = groups[(at + n).wrapping_add_signed(isize::from(by)) % n];
                    x.member = set::free_member(&f, x.group, 0, 1);
                }
            }
            Press::SetMember(by) => {
                let Some(f) = set_facts(self, cx.view.session.keys()).cloned() else {
                    return none();
                };
                if let Some(x) = self.set.as_mut() {
                    let next = (x.member + 16).wrapping_add_signed(by) % 16;
                    x.member = set::free_member(&f, x.group, next, by);
                }
            }
            Press::Lost(g, by) => {
                if let Some(x) = self.set.as_mut()
                    && let Some(n) = x.lost.get_mut(usize::from(g))
                {
                    *n = n.saturating_add_signed(by).min(16);
                    x.destroyed.clear();
                    x.others = false;
                }
            }
            Press::Destroy(g, m) => {
                if let Some(x) = self.set.as_mut() {
                    match x.destroyed.iter().position(|&d| d == (g, m)) {
                        Some(at) => {
                            x.destroyed.remove(at);
                        }
                        None => x.destroyed.push((g, m)),
                    }
                }
            }
            Press::DestroyOthers => {
                if let Some(x) = self.set.as_mut() {
                    x.others = !x.others;
                }
            }
            Press::SetAgain => {
                let forgot = self.forget_aezeed();
                self.reset(None);
                return forgot;
            }
            Press::Save => {
                // What is left of the secret here is what was here before: the value stays until
                // the card is done.
                if let Some(out) = self.secret_out(cx) {
                    return none().out(Out::Secret(Box::new(out)));
                }
            }
            Press::Another => {
                // Only a key still loaded is carried in; an aezeed starts at From.
                let forgot = self.forget_aezeed();
                let key = self.key.filter(|fp| {
                    !self.aezeed && cx.view.session.keys().position_of(fp.0).is_some()
                });
                self.reset(key);
                return forgot;
            }
            Press::Read => return self.read(),
            Press::Sample => self.use_sample(cx),
            Press::UseFaraday => {
                // The field owns it: only in Practice, and only into what is empty.
                let _ = faraday_pass_field::update(
                    &mut self.pass,
                    faraday_pass_field::Msg::UseFaraday,
                    cx,
                );
            }
            Press::FillWords => self.fill_words(cx),
            Press::UseShare => return self.use_share(),
            // Each becomes its box's own message (`Own::from`).
            Press::Pass(_) | Press::FieldKey(_) | Press::PassKey(_) => {}
        }
        none()
    }

    /// Everything forgotten, the flow on `key`; the ticket count goes on.
    fn reset(&mut self, key: Option<Fingerprint>) {
        let mut draw = core::mem::take(&mut self.draw);
        draw.forget();
        let mut reading = core::mem::take(&mut self.reading);
        reading.forget();
        let mut sharing = core::mem::take(&mut self.sharing);
        sharing.forget();
        let (owed, owed_set) = (self.owed, self.owed_set);
        // The ask out is dropped and the count of asks goes on, so a late answer opens nothing.
        self.reveal.forget();
        let reveal = core::mem::replace(&mut self.reveal, Reveal::new(0));
        *self = Convert::new(key);
        self.reveal = reveal;
        self.draw = draw;
        self.reading = reading;
        self.sharing = sharing;
        self.owed = owed;
        self.owed_set = owed_set;
    }
}

/// The Paths fact: each wallet's name and path the loaded wallets use from `fp`; present words it.
fn paths_of(view: &View<'_>, fp: Fingerprint) -> Vec<(Text, Text)> {
    let mut out = Vec::new();
    for w in view.session.wallets() {
        for k in w.policy.keys() {
            let Some(path) = k.path().filter(|_| k.fingerprint() == Some(fp)) else {
                continue;
            };
            let line = (w.name.clone(), text!("m/{path}"));
            if !out.contains(&line) {
                out.push(line);
            }
        }
    }
    out
}

impl StepFlow for Convert {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] = &[
        faraday_kernel::JobKind("session.aezeed"),
        faraday_kernel::JobKind("session.vault_key"),
    ];

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: self.order(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    /// Each step's section of the Guide.
    fn guide_part(&self, s: Step) -> Option<&'static str> {
        Some(match s {
            Step::From => "convert.from",
            Step::To => "convert.to",
            Step::Settings => "convert.settings",
            Step::Result => "convert.result",
        })
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        if !self.done[s.index()] {
            return None;
        }
        match s {
            Step::From => self
                .key
                .map(Answer::Key)
                .or_else(|| self.set.as_ref().map(|s| Answer::Set(s.identifier))),
            Step::To => self
                .target
                .map(Answer::Target)
                .or_else(|| self.set.as_ref().and_then(|s| s.act).map(Answer::Act)),
            Step::Settings => Some(Answer::Settings),
            Step::Result => Some(Answer::Made),
        }
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.key.is_some() || self.target.is_some() || self.set.is_some()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    /// Opens on the key when exactly one is loaded.
    fn start(_carried: &mut Carried, cx: &Ctx<'_>) -> (Convert, FlowFx<Convert>) {
        let mut all = cx.view.session.keys().all();
        let key = match (all.next(), all.next()) {
            (Some(only), None) => Some(only.fingerprint),
            _ => None,
        };
        let mut flow = Convert::new(key);
        flow.vault_keys = vault_key::rows(&cx.view);
        (flow, FlowFx::<Convert>::none())
    }

    fn onward(&self, view: &View<'_>) -> Onward<Refusal> {
        match self.at {
            // One choice each: a key, a target or an action moves on by itself.
            Step::From | Step::To => Onward::Hidden,
            Step::Settings => Onward::of(self.forward_refusal(view)),
            Step::Result => Onward::Ready,
        }
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<Convert>, Refusal> {
        if let Some(why) = self.forward_refusal(&cx.view) {
            return Err(why);
        }
        match self.at {
            // Leaving From closes the card typed into, as every other choice of source does.
            Step::From => {
                self.close_entry();
                self.step_to(Step::To);
                Ok(FlowFx::<Convert>::none())
            }
            Step::To if self.set.is_some() => {
                self.step_to(Step::Settings);
                Ok(FlowFx::<Convert>::none())
            }
            Step::Settings if self.set.is_some() => Ok(self.make_set(cx)),
            Step::To => match self.target {
                Some(t) if self.settings => {
                    self.open_settings(t);
                    Ok(FlowFx::<Convert>::none())
                }
                Some(t) => Ok(self.make(t, cx)),
                None => Err(Refusal::NoTarget),
            },
            Step::Settings => match self.target {
                Some(t) => Ok(self.make(t, cx)),
                None => Err(Refusal::NoTarget),
            },
            Step::Result => {
                let forgot = self.forget_aezeed();
                self.reset(None);
                Ok(forgot.out(Out::Leave(Ending::Finished)))
            }
        }
    }

    fn back(&mut self) -> Back {
        self.draw.forget();
        let order = self.order();
        match order.iter().position(|s| *s == self.at) {
            Some(here) if here > 0 => {
                let to = order[here - 1];
                match to {
                    Step::Settings => self.drop_result(true),
                    _ => self.drop_result(false),
                }
                self.step_to(to);
                Back::Stepped
            }
            _ => Back::Leave,
        }
    }

    fn open(&mut self, s: Step) -> bool {
        if self.at == s {
            return true;
        }
        if !self.order().contains(&s)
            || !(0..s.index()).all(|i| self.done[i] || (i == 2 && !self.settings))
        {
            return false;
        }
        match s {
            Step::Result => {}
            Step::Settings => self.drop_result(true),
            Step::From | Step::To => self.drop_result(false),
        }
        self.step_to(s);
        true
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<Convert> {
        match m {
            Own::Press(p) => self.press(p, cx),
            Own::Typed(key) => {
                self.check_key(key);
                FlowFx::<Convert>::none()
            }
            Own::Drew { ticket, answer } => self.drew(ticket, answer, cx),
            Own::ReadAezeed { words, passphrase } => self.read_aezeed(words, passphrase),
            Own::Aezeed { ticket, answer } => self.aezeed_read(ticket, answer),
            Own::HoldShare(share) => self.hold_share(share),
            Own::Share { ticket, answer } => self.share_held(ticket, answer, cx),
            Own::VaultKey { ticket, answer } => self.vault_key_loaded(ticket, answer),
            Own::Forgot => FlowFx::<Convert>::none(),
            Own::Others(ids) => {
                self.others = ids;
                FlowFx::<Convert>::none()
            }
            Own::Field(m) => self.field_msg(m, cx),
            Own::Pasted(ticket, answer) => self.pasted(ticket, answer, cx),
            Own::Pass(m) => self.pass_msg(m, cx),
            Own::Scanned(text) => {
                self.scanned(text.as_str().as_bytes(), cx);
                FlowFx::<Convert>::none()
            }
            Own::ScannedCode(code) => {
                self.scanned(code.expose(), cx);
                FlowFx::<Convert>::none()
            }
            // The value opens only on Result, with a value: an answer elsewhere opens nothing.
            Own::Reveal(a) => {
                if self.reveal.answer(a).is_some() {
                    if self.at == Step::Result && self.held.is_some() {
                        self.eye = Eye::Open(Text::new());
                        self.refresh_eye();
                    } else {
                        self.reveal.hide();
                    }
                }
                FlowFx::<Convert>::none()
            }
        }
    }

    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<Convert> {
        let fx = FlowFx::<Convert>::none();
        match n {
            // A page left keeps what was typed and made, and the aezeed the session holds for
            // it, until a lock (A13); the ask out is dropped, so a late answer opens nothing.
            Notice::Left => self.reveal.forget(),
            Notice::Hide | Notice::LockStopped => {}
            Notice::Facts(FactsChanged::Sticks) => {
                // A stick attached: the copy typed goes, and the entry cards with what they hold.
                if cx.view.facts.stick_in() {
                    self.close_entry();
                    self.check = None;
                    self.found = None;
                    self.found_part = None;
                    self.found_scan = None;
                }
            }
            Notice::Facts(
                FactsChanged::Display
                | FactsChanged::Cameras
                | FactsChanged::Time
                | FactsChanged::Downloads
                | FactsChanged::System,
            ) => {}
            Notice::Shared(Changed::Vaults(_)) => {
                self.vault_keys = vault_key::rows(&cx.view);
            }
            Notice::Shared(Changed::Settings(_)) => {}
            Notice::Shared(Changed::Session(
                session::Changed::KeyCame(_)
                | session::Changed::KeyGone(_)
                | session::Changed::WalletCame(_)
                | session::Changed::WalletGone(_)
                | session::Changed::FileCame(_)
                | session::Changed::FileGone(_)
                | session::Changed::Held(_)
                | session::Changed::Renamed
                | session::Changed::HeldReleased(_)
                | session::Changed::HeldByFlow(_)
                | session::Changed::Network(_),
            )) => {
                // Keys and wallets changed: the result's paths and key may be stale.
                let keys = cx.view.session.keys();
                let aezeed = self.aezeed
                    && keys
                        .source_info(faraday_keys::Keys::AEZEED_SOURCE)
                        .map(|k| k.fingerprint)
                        == self.key;
                let key = self
                    .key
                    .filter(|fp| aezeed || keys.position_of(fp.0).is_some());
                let set = self
                    .set
                    .take()
                    .filter(|_| keys.slip39_set_facts().is_some());
                if key != self.key
                    || self.held.is_some()
                    || self.target.is_some()
                    || set.as_ref().is_some_and(|s| s.act.is_some())
                {
                    self.reset(key);
                    self.aezeed = aezeed && key.is_some();
                    if let Some(kept) = set {
                        let ready = keys
                            .slip39_set_facts()
                            .is_some_and(|f| set::offered(f, SetAct::Add).is_ok());
                        self.choose_set(kept.identifier, ready);
                        self.slip_t = 1;
                    }
                } else {
                    self.set = set;
                }
            }
        }
        fx
    }

    /// The aezeed and the SLIP-39 set the session holds for this flow go when the page is left
    /// and when it ends by a cancel, where no page behind it sends `Notice::Left`.
    fn owes(&mut self) -> faraday_kernel::Owed<Convert> {
        self.forgets()
    }

    /// The person ended the flow (after `owes` ended the aezeed's ask): the typed copy and the
    /// keys go.
    fn discard(&mut self) {
        self.reset(None);
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        let waiting = self.draw.live();
        match m {
            Own::Drew { .. }
            | Own::Reveal(_)
            | Own::ReadAezeed { .. }
            | Own::Aezeed { .. }
            | Own::Share { .. }
            | Own::VaultKey { .. }
            | Own::Scanned(_)
            | Own::ScannedCode(_)
            | Own::Others(_)
            | Own::Forgot => None,
            // A typed key with a stick in goes nowhere: the words, share and passphrase fields
            // are secret fields and refuse it themselves, and the root sends the page (a
            // `Private` one) no key for the check, under the frame's one notice.
            Own::Field(_) if view.mode.practice && self.entry == Some(crate::Entry::Set) => {
                Some(Refusal::Practice)
            }
            Own::Field(_) | Own::Pass(_) | Own::Typed(_) | Own::Pasted(..) => None,
            Own::HoldShare(_) if view.mode.practice => Some(Refusal::Practice),
            Own::HoldShare(_) => None,
            Own::Press(Press::Show) => self.held.is_none().then_some(Refusal::NotOffered),
            Own::Press(_) if waiting => Some(Refusal::Waiting),
            Own::Press(p) => match p {
                Press::Key(fp) => view
                    .session
                    .keys()
                    .position_of(fp.0)
                    .is_none()
                    .then_some(Refusal::NoKey),
                Press::VaultKey(fp) => {
                    if view.facts.stick_in() {
                        Some(Refusal::Stick)
                    } else {
                        self.vault_keys
                            .iter()
                            .all(|r| r.fingerprint != *fp)
                            .then_some(Refusal::NotOffered)
                    }
                }
                // The aezeed and a set are typed keys: no stick, and no set in Practice.
                Press::Ways(faraday_ways_in::Press::Aezeed | faraday_ways_in::Press::Form(_))
                    if view.facts.stick_in() =>
                {
                    Some(Refusal::Stick)
                }
                Press::Ways(faraday_ways_in::Press::Form(_)) if view.mode.practice => {
                    Some(Refusal::Practice)
                }
                Press::Ways(_) | Press::Another | Press::Held | Press::Copy | Press::CopyKey(_) => {
                    None
                }
                Press::Read => (self.entry != Some(crate::Entry::Aezeed)
                    || self.ways.field().is_empty())
                .then_some(Refusal::NotOffered),
                Press::UseShare => (self.entry != Some(crate::Entry::Set)
                    || self.ways.field().is_empty())
                .then_some(Refusal::NotOffered),
                Press::Sample => (!self.sample_offered(view)).then_some(Refusal::NotOffered),
                Press::UseFaraday => (self.entry != Some(crate::Entry::Aezeed)
                    || !view.mode.practice)
                    .then_some(Refusal::NotOffered),
                Press::FillWords => (!self.fill_offered(view)).then_some(Refusal::NotOffered),
                Press::Pass(_) | Press::FieldKey(_) | Press::PassKey(_) => None,
                // Nothing made, or nothing a practice session makes: nothing to offer.
                Press::Save => {
                    (self.held.is_none() || !makes_secrets(view) || self.at != Step::Result)
                        .then_some(Refusal::NotOffered)
                }
                Press::SetAgain => self.set.is_none().then_some(Refusal::NotOffered),
                Press::SetAct(act) => set_facts(self, view.session.keys())
                    .is_none_or(|f| set::offered(f, *act).is_err())
                    .then_some(Refusal::NotOffered),
                Press::SetGroup(_) | Press::SetMember(_) => {
                    let adding = matches!(
                        self.set.as_ref().and_then(|s| s.act),
                        Some(SetAct::Add | SetAct::Replace)
                    );
                    (self.at != Step::Settings || !adding).then_some(Refusal::NotOffered)
                }
                Press::Lost(g, _) => {
                    let rotating = self.set.as_ref().is_some_and(|s| {
                        s.act == Some(SetAct::Rotate) && usize::from(*g) < s.lost.len()
                    });
                    (self.at != Step::Settings || !rotating).then_some(Refusal::NotOffered)
                }
                Press::Destroy(..) | Press::DestroyOthers => {
                    let rotating = self.set.as_ref().and_then(|s| s.act) == Some(SetAct::Rotate);
                    (self.at != Step::Settings || !rotating).then_some(Refusal::NotOffered)
                }
                Press::To(place) => match row_for(self, view, *place) {
                    Some(t) if t.draws_randomness() && !makes_secrets(view) => {
                        Some(Refusal::NotOffered)
                    }
                    Some(_) => None,
                    None => Some(Refusal::NotOffered),
                },
                // BIP-93's shapes: shares needed 0 (the secret alone, one string) or 2 to 9, shares
                // made from that to 31. A step past them is drawn and refused with why.
                Press::K(_) | Press::N(_) if !self.codex32_settings() => Some(Refusal::NotOffered),
                Press::K(by) => {
                    let past = match by.signum() {
                        -1 => self.k == 0,
                        1 => self.k >= 9,
                        _ => true,
                    };
                    past.then_some(Refusal::Needed)
                }
                Press::N(_) if self.k == 0 => Some(Refusal::Alone),
                Press::N(by) => {
                    let past = match by.signum() {
                        -1 => self.n <= self.k,
                        1 => self.n >= 31,
                        _ => true,
                    };
                    past.then_some(Refusal::Made)
                }
                Press::Parts(_) => {
                    (self.at != Step::Settings || !self.settings || self.set.is_some())
                        .then_some(Refusal::NotOffered)
                }
                // A shape the randomness cannot pay for is a press the card does not draw.
                Press::Slip(by) => {
                    let shaped = self.set.is_none()
                        || self.set.as_ref().and_then(|s| s.act) == Some(SetAct::Rotate);
                    (self.at != Step::Settings
                        || !self.settings
                        || !shaped
                        || !self.slip_offered(view, *by))
                    .then_some(Refusal::NotOffered)
                }
                Press::Part(_) => self.part_of().is_none().then_some(Refusal::NotOffered),
                Press::Show => None,
                Press::Check => {
                    // A code's copy is scanned back, a typed one typed; neither with a stick in.
                    if !self.checkable {
                        Some(Refusal::NotOffered)
                    } else if self.check.is_none() && view.facts.stick_in() {
                        Some(Refusal::Stick)
                    } else {
                        None
                    }
                }
                Press::Compare | Press::CheckClear => match &self.check {
                    None => Some(Refusal::NotOffered),
                    Some(c) if !c.text.is_empty() && view.facts.stick_in() => Some(Refusal::Stick),
                    Some(_) => None,
                },
            },
        }
    }

    fn cancelled(&mut self) -> Ending {
        self.reset(None);
        Ending::Cancelled
    }
}

impl Convert {
    /// Whether a press on the SLIP-39 shape leaves one the randomness can pay for: the card
    /// shows the button disabled otherwise.
    pub fn slip_offered(&self, view: &View<'_>, by: Slip) -> bool {
        slip_fits(self.seed_len(view), self.slip_t, &self.slip, by)
    }

    /// Whether the Settings card open is a codex32 split's, which draws its shares needed and
    /// made.
    pub(crate) fn codex32_settings(&self) -> bool {
        self.at == Step::Settings
            && self.settings
            && self.set.is_none()
            && self.target == Some(Target::Codex32)
    }
}
