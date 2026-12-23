//! Orders, asks and replies, changes served (05 §3).

use core::borrow::Borrow;
use core::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

use faraday_crypto::work::Compute;
use faraday_kernel::shared::Owner;
use faraday_kernel::{
    AtLock, ChangeId, Ctx, Effects, FactsChanged, Fault, Feature, Fx, HoldDone, HoldLent, Job,
    Message, Notice, Running, Top, route, session, shared, vaults,
};
use faraday_port as port;

use crate::facts::{Lent, as_was, build_view};
use crate::pool::{Answered, JobId, Lane, Queued};
use crate::queue::{Item, Part, Pending};
use crate::root::{Addr, Root, Tops, has_outside};
use crate::runtime::{Phase, Runtime};

/// A kept reply, turned into the message of the top state that asked.
pub(crate) type KeptReply<R> = Box<dyn FnOnce(port::Answer) -> (Addr<R>, Fault) + Send>;

/// A kept change reply, likewise; `None` answers a change no owner was given with its fault.
pub(crate) type KeptChange<R> = Box<dyn FnOnce(Option<shared::Done>) -> (Addr<R>, Fault) + Send>;

/// The reply table: each id to its reply and its top state (§3.1).
pub(crate) struct Replies<R: Root> {
    asks: HashMap<(u32, u32), (Part, KeptReply<R>)>,
    changes: HashMap<(u32, u32), (Part, KeptChange<R>)>,
    /// The next `n` of an ask, a change and a job: the part outside the scope (generation 0)
    /// counts apart from the scope (§3.1).
    next: [Counters; 2],
}

#[derive(Clone, Copy, Default)]
struct Counters {
    ask: u32,
    change: u32,
    job: u32,
}

impl<R: Root> Replies<R> {
    pub(crate) fn new() -> Self {
        Replies {
            asks: HashMap::new(),
            changes: HashMap::new(),
            next: [Counters::default(); 2],
        }
    }

    fn counters(&mut self, generation: u32) -> &mut Counters {
        &mut self.next[usize::from(generation != 0)]
    }

    /// The scope is built again: its ids count from the start (§3.1).
    pub(crate) fn new_generation(&mut self) {
        self.next[1] = Counters::default();
    }

    /// §7.2 step 7: the scope's waiting replies are dropped (their contexts are `Public`); the
    /// part outside the scope keeps its own (generation 0).
    pub(crate) fn drop_scope(&mut self) {
        self.asks.retain(|(generation, _), _| *generation == 0);
        self.changes.retain(|(generation, _), _| *generation == 0);
    }

    pub(crate) fn job_id(&mut self, generation: u32) -> JobId {
        let counters = self.counters(generation);
        let n = counters.job;
        counters.job += 1;
        JobId { generation, n }
    }
}

impl<R: Root> Runtime<R> {
    /// The generation a part's asks, changes and jobs carry: 0 outside the scope (R26).
    pub(crate) fn gen_of(&self, part: Part) -> u32 {
        match part {
            Part::Outside => 0,
            Part::Settings if has_outside::<R>() => 0,
            _ => self.generation,
        }
    }

    /// Whether the scope is locking or ending: only what serves `Close` is delivered (R16).
    pub(crate) fn winding_down(&self) -> bool {
        matches!(self.phase, Phase::Locking | Phase::Ending)
    }

    /// R16: while the scope winds down, what is delivered to a top state is what serves
    /// `Close` (the vault owner's) and every answer of generation 0.
    pub(crate) fn delivers(&self, part: Part) -> bool {
        !self.winding_down() || part == Part::Vaults || self.gen_of(part) == 0
    }

    /// Walk the effects a top state returned, in order (§3), from `Effects::into_list`.
    /// `wrap` addresses one of that top state's own messages to it.
    pub(crate) fn walk<M: Message>(
        &mut self,
        from: Part,
        effects: Effects<M, Top>,
        wrap: fn(M) -> Addr<R>,
    ) {
        for fx in effects.into_list() {
            match fx {
                Fx::Order(order) => self.order(order),
                Fx::Ask(ask) => {
                    let (request, reply) = ask.into_parts();
                    self.ask(
                        from,
                        request,
                        Box::new(move |answer| {
                            let (message, fault) = reply(answer);
                            (wrap(message), fault)
                        }),
                    );
                }
                Fx::Change(change) => {
                    let (change, reply) = change.into_kept();
                    self.change(
                        from,
                        change,
                        Box::new(move |done| {
                            let (message, fault) = reply(done);
                            (wrap(message), fault)
                        }),
                    );
                }
                Fx::Done(id, done) => self.done(id, done),
                Fx::Job(job) => self.job(from, job, wrap),
                Fx::Stop(kind) => self.pool.stop(from, kind),
                Fx::Then(message) => self.queue.push(Item::Msg(wrap(message))),
                Fx::Out(top) => {
                    self.queue.reached += 1;
                    self.top(from, top);
                }
                Fx::Shown => self.queue.reached += 1,
                Fx::Note(note) => {
                    if self.notes.queue(note, self.clock.now_ms) {
                        self.frame.want();
                    }
                }
                // Kept with the layer pressed, the top layer of the last frame drawn (only it takes
                // presses), never queued (04 §12.6.2).
                Fx::Refused(note) => {
                    if let Some(out) = self.frame.out.as_ref() {
                        let layer = out.top_layer();
                        if let Some(on) = crate::frame::shown_on(out, layer) {
                            self.notes.refuse(note, layer, on);
                            self.frame.want();
                        }
                    }
                }
                Fx::DropNotes(key) => {
                    if self
                        .notes
                        .drop_naming(|n| n.names_key() == Some(key), self.clock.now_ms)
                    {
                        self.frame.want();
                    }
                }
                Fx::View(order) => {
                    self.queue.reached += 1;
                    let focus = matches!(order, faraday_kernel::ViewOrder::Focus(_));
                    self.frame.orders.push(order);
                    if focus {
                        self.frame.want();
                    }
                }
            }
        }
    }

    /// `Fx::Order`: carried to the root in the order made. `CameraOff` also ends the stream.
    pub(crate) fn order(&mut self, order: port::Order) {
        if matches!(order, port::Order::CameraOff) {
            self.scope.stream = None;
            // The stream no longer holds the process unclean: what features read from here on in
            // this event says so (R14). `Order::Clean` goes to the host at the event's end, as
            // the marker's own value changes then.
            let holds = self.facts.facts.holds;
            self.facts.facts.clean = !self.facts.tainted && !(holds.kept || holds.typed);
        }
        self.out.push(port::Effect::Order(order));
    }

    /// `Fx::Ask`: a new `AskId`, the reply kept, `Effect::Ask` appended.
    pub(crate) fn ask(&mut self, from: Part, ask: port::Ask, reply: KeptReply<R>) {
        let generation = self.gen_of(from);
        let counters = self.replies.counters(generation);
        let n = counters.ask;
        counters.ask += 1;
        self.replies.asks.insert((generation, n), (from, reply));
        self.out
            .push(port::Effect::Ask(port::AskId { generation, n }, ask));
    }

    /// An ask of the runtime's own (§7.2 step 8, §7.7): a new `AskId` of the scope's generation,
    /// no reply kept, `Effect::Ask` appended.
    pub(crate) fn ask_own(&mut self, ask: port::Ask) -> port::AskId {
        let generation = self.generation;
        let counters = self.replies.counters(generation);
        let n = counters.ask;
        counters.ask += 1;
        let id = port::AskId { generation, n };
        self.out.push(port::Effect::Ask(id, ask));
        id
    }

    /// A change of the runtime's own (§7.2 step 3): a new `ChangeId` of the scope's generation.
    pub(crate) fn change_id_own(&mut self) -> ChangeId {
        let generation = self.generation;
        let counters = self.replies.counters(generation);
        let n = counters.change;
        counters.change += 1;
        ChangeId { generation, n }
    }

    /// `Fx::Change`: a new `ChangeId`, the reply kept, `Owner::given` pushed to its owner. A change
    /// to an owner not built is noted and answered at once with its fault (03 §7.3), so the part
    /// that sent it never waits for ever.
    pub(crate) fn change(&mut self, from: Part, change: shared::AnyChange, reply: KeptChange<R>) {
        if !self.delivers(from) {
            return;
        }
        let owner = match &change {
            shared::AnyChange::Session(_) => Part::Session,
            shared::AnyChange::Vaults(_) => Part::Vaults,
            shared::AnyChange::Settings(_) => Part::Settings,
        };
        if !self.tops.built(owner) {
            self.fault("a change to an owner not built");
            let (addr, _unanswered) = reply(None);
            self.queue.push(Item::Owed(addr));
            return;
        }
        let generation = self.gen_of(from);
        let counters = self.replies.counters(generation);
        let n = counters.change;
        counters.change += 1;
        let id = ChangeId { generation, n };
        self.replies.changes.insert((generation, n), (from, reply));
        let addr = match owner {
            Part::Session => Addr::Session(<R::Session as Owner>::given(id, change)),
            Part::Vaults => Addr::Vaults(<R::Vaults as Owner>::given(id, change)),
            _ => Addr::Settings(<R::Settings as Owner>::given(id, change)),
        };
        self.queue.push(Item::Owed(addr));
    }

    /// `Fx::Done`: the kept reply under `id` called, the asker's message pushed. A change whose
    /// id is not in the table is dropped and noted (R12).
    pub(crate) fn done(&mut self, id: ChangeId, done: shared::Done) {
        if self.scope.close == Some(id) {
            // The runtime's own change at a lock: read, never routed (§7.2 step 3).
            self.scope.close = None;
            if matches!(
                done,
                shared::Done::Vaults(vaults::Done::Close(vaults::Closed::Stopped))
            ) {
                self.lock_stopped();
            } else {
                self.lock_next();
            }
            return;
        }
        let Some((part, reply)) = self.replies.changes.remove(&(id.generation, id.n)) else {
            self.fault("a change answer with no change waiting");
            return;
        };
        let held = !self.delivers(part);
        if held && self.phase != Phase::Locking {
            return;
        }
        let (addr, fault) = reply(Some(done));
        if fault == Fault::WrongKind {
            self.fault("a change answer of the wrong kind");
        }
        // An answer that comes while the scope locks is kept for a lock that stops (05 §7.2).
        if held {
            self.held.push(addr);
        } else {
            self.queue.push(Item::Owed(addr));
        }
    }

    /// `Event::Answer`: the kept reply called; an answer not in the table is dropped and wiped
    /// as it drops (R11).
    pub(crate) fn answered(&mut self, id: port::AskId, answer: port::Answer) {
        if self.scope.keep == Some(id) {
            self.scope.keep = None;
            self.kept(answer);
            return;
        }
        if self.scope.forget == Some(id) {
            self.scope.forget = None;
            self.forgotten();
            return;
        }
        let Some((part, reply)) = self.replies.asks.remove(&(id.generation, id.n)) else {
            self.fault("an answer with no ask waiting");
            return;
        };
        // The session's entropy answers still refill its pool while a lock seals: a seal draws
        // six answers a vault, and a pool that cannot refill would stop the fifth vault's seal
        // for ever (R16).
        let refill = self.phase == Phase::Locking
            && part == Part::Session
            && matches!(answer, port::Answer::Entropy(_));
        let held = !self.delivers(part) && !refill;
        let started = matches!(answer, port::Answer::Camera(Ok(_)));
        if held && self.phase != Phase::Locking {
            // A stream started for a scope that ends is turned off: no part will hold it (R17).
            if started {
                self.order(port::Order::CameraOff);
            }
            return;
        }
        if started {
            if held {
                self.scope.held_stream = Some(id);
            } else {
                self.scope.stream = Some(id);
            }
        }
        let (addr, fault) = reply(answer);
        if fault == Fault::WrongKind {
            self.fault("an answer of the wrong kind");
        }
        // An answer that comes while the scope locks is kept for a lock that stops (05 §7.2).
        if held {
            self.held.push(addr);
        } else {
            self.queue.push(Item::Owed(addr));
        }
    }

    /// `Fx::Job`: opened with `into_parts` and handed to the pool, its answer addressed to the
    /// top state that started it. Once the scope is locking or ending, a job of it that is not
    /// a seal is dropped at once, unstarted (§3.3).
    fn job<M: Message>(&mut self, from: Part, job: Job<M>, wrap: fn(M) -> Addr<R>) {
        let parts = job.into_parts();
        let generation = self.gen_of(from);
        // A job a part starts once the scope locks or ends is dropped, unstarted (R16).
        if self.winding_down() && !parts.seal && generation != 0 {
            return;
        }
        let id = self.replies.job_id(generation);
        let lane = if parts.heavy {
            Lane::Heavy
        } else {
            Lane::Light
        };
        let run = parts.run;
        let seal = parts.seal;
        self.pool.clock(self.clock.now_ms);
        self.pool.submit(
            lane,
            Queued {
                id,
                part: from,
                kind: parts.kind,
                quiet: parts.quiet,
                seal: parts.seal,
                run: Box::new(move |compute| Answered {
                    id,
                    part: from,
                    seal,
                    message: Box::new(wrap(run(compute))),
                }),
            },
        );
    }

    /// `Facts::hiding`, worked out: a hide stands while the app says so (`Top::Hiding`), and from
    /// the first step of a lock or an end until it is over or stops, however long a seal runs.
    pub(crate) fn hiding(&mut self) {
        let on = self.facts.hide_asked || matches!(self.phase, Phase::Locking | Phase::Ending);
        if self.facts.facts.hiding != on {
            self.facts.facts.hiding = on;
            self.frame.want();
        }
    }

    /// `Fx::Out`: handled as 05 §1.1 says.
    pub(crate) fn top(&mut self, from: Part, top: Top) {
        match top {
            Top::Hide => {
                // V19: a hide cuts a step fade or a change of page short, and its kept picture
                // is emptied.
                self.frame.end_fade();
                self.frame.end_turn();
                self.frame.want();
                self.notify(Pending::Hide);
            }
            Top::Hiding(on) => {
                // The screens that read `Facts::hiding` draw again at the change, so what a
                // hide took off comes back with no press once it ends.
                self.facts.hide_asked = on;
                self.hiding();
            }
            Top::Shared(changed) => self.notify(Pending::Shared(Arc::new(changed))),
            Top::Lock(lock) => {
                if self.phase == Phase::Running {
                    self.begin_lock(lock);
                } else {
                    self.fault("a Lock while the scope is not running");
                }
            }
            Top::End(end) => {
                // A Quit from inside the scope, where a part stands outside it, closes the scope
                // alone (§7.7, §7.9).
                let inside = matches!(from, Part::Session | Part::Vaults | Part::App);
                if self.phase == Phase::Running
                    && has_outside::<R>()
                    && end == faraday_kernel::End::Quit
                    && inside
                {
                    self.close_scope();
                } else if matches!(self.phase, Phase::Running | Phase::Closed) {
                    self.begin_end(end);
                } else {
                    self.fault("an End while one is under way");
                }
            }
            Top::ModeLock(mode) => {
                let told = self.root.mode_lock_asked(mode);
                self.tell(told);
            }
            Top::ModeCancel => {
                let told = self.root.mode_cancel_asked();
                self.tell(told);
            }
            Top::ModeMove(mode) => self.queue_move(from, mode),
            Top::SettingsLeft => self.queue.push(Item::Notice(Part::Settings, Pending::Left)),
            // The vault pages left: the vault owner is told, then hides what its screens showed,
            // as every area does at a leave (A13); what it holds stays until a lock.
            Top::VaultsLeft => {
                self.queue.push(Item::Notice(Part::Vaults, Pending::Left));
                self.queue.push(Item::Notice(Part::Vaults, Pending::Hide));
            }
            Top::SelfTest => self.run_selftest(),
            Top::Reveal(gate) => {
                let told = self.root.reveal_asked(gate);
                self.tell(told);
            }
            Top::VaultsShown(page) => {
                let told = self.root.vaults_shown(page);
                self.tell(told);
            }
            Top::SetTime => {
                for addr in self.root.set_time_asked() {
                    self.queue.push(Item::Msg(addr));
                }
            }
            Top::SetTimeAndBack => {
                for addr in self.root.set_time_and_back() {
                    self.queue.push(Item::Msg(addr));
                }
            }
            Top::SetTimeDone => {
                for addr in self.root.set_time_done() {
                    self.queue.push(Item::Msg(addr));
                }
            }
            Top::SettingsFound(at) => {
                for addr in self.root.settings_found(at) {
                    self.queue.push(Item::Msg(addr));
                }
            }
            Top::Cleared(gate) => {
                let told = self.root.cleared(gate);
                self.tell(told);
            }
            Top::ScanAsked(ticket, scan) => {
                let told = self.root.scan_asked(ticket, scan);
                self.tell(told);
            }
            Top::ScanRead(ticket, text) => {
                let told = self.root.scan_read(ticket, text);
                self.tell(told);
            }
            Top::SecretCode(title, text) => {
                let told = self.root.secret_code(title, text);
                self.tell(told);
            }
            Top::PublicCode(code) => {
                let told = self.root.public_code(*code);
                self.tell(told);
            }
            Top::SecureBoot(record) => {
                let told = self.root.secure_boot(record);
                self.tell(told);
            }
            Top::KeyFlow(flow) => {
                let told = self.root.key_flow(flow);
                self.tell(told);
            }
            Top::VaultsBack(alone) => {
                let told = self.root.vaults_back(alone);
                self.tell(told);
            }
            Top::VaultLeads(lead) => {
                let told = self.root.vault_leads(lead);
                self.tell(told);
            }
            Top::SecretOffered(secret) => {
                let told = self.root.secret_offered(secret);
                self.tell(told);
            }
            Top::UnlockAsked(ticket, file, name, passphrase) => {
                let told = self.root.unlock_asked(ticket, file, name, passphrase);
                self.tell(told);
            }
            Top::UnlockStopped(ticket) => {
                let told = self.root.unlock_stopped(ticket);
                self.tell(told);
            }
            Top::UnlockAnswered(ticket, answer) => {
                let told = self.root.unlock_answered(ticket, answer);
                self.tell(told);
            }
            Top::SettingsText => {
                let addr = Tops::lend(&self.tops).and_then(|tops| self.root.settings_text(&tops));
                if let Some(addr) = addr {
                    self.queue.push(Item::Msg(addr));
                }
            }
            Top::SettingsWritten => {
                let told = self.root.settings_written();
                self.tell(told);
            }
            Top::PullAsked => {
                let told = self.root.pull_asked();
                self.tell(told);
            }
            Top::StickOut => {
                let told = self.root.stick_out();
                self.tell(told);
            }
            Top::SetupCode(ticket, text, into) => {
                let told = self.root.setup_code(ticket, text, into);
                self.tell(told);
            }
            Top::SetupAnswered(ticket, answer) => {
                for addr in self.root.setup_answered(ticket, answer) {
                    self.queue.push(Item::Msg(addr));
                }
            }
            Top::VaultFile(file, name, ask) => {
                for addr in self.root.vault_file(file, name, ask) {
                    self.queue.push(Item::Msg(addr));
                }
            }
            Top::VaultTool(tool) => {
                for addr in self.root.vault_tool(tool) {
                    self.queue.push(Item::Msg(addr));
                }
            }
            Top::RestoreGpg => {
                for addr in self.root.restore_gpg() {
                    self.queue.push(Item::Msg(addr));
                }
            }
            Top::UnlockLeft => {
                let told = self.root.unlock_left();
                self.tell(told);
            }
            Top::VaultsAndBack => {
                let told = self.root.vaults_and_back();
                self.tell(told);
            }
            Top::VaultSeeds(wallet) => {
                let told = self.root.vault_seeds(wallet);
                self.tell(told);
            }
            Top::VaultSave(key, fp) => {
                let told = self.root.vault_save(key, fp.0);
                self.tell(told);
            }
            Top::Open => {
                if has_outside::<R>() && self.phase == Phase::Closed {
                    self.build_scope(None);
                } else {
                    self.fault("an Open where there is nothing to open");
                }
            }
        }
    }

    /// The message the root answers a part's call with is queued; `None`, and nothing is.
    fn tell(&mut self, told: Option<Addr<R>>) {
        if let Some(addr) = told {
            self.queue.push(Item::Msg(addr));
        }
    }

    /// One message to its top state through `route` (A9), with `View` built as R13 says.
    pub(crate) fn dispatch(&mut self, addr: Addr<R>) {
        let part = addr.part();
        match &addr {
            Addr::Settings(m) => self.log_message(m),
            Addr::Session(m) => self.log_message(m),
            Addr::Vaults(m) => self.log_message(m),
            Addr::App(m) => self.log_message(m),
            Addr::Outside(m) => self.log_message(m),
        }
        self.deliver(part, Some(addr), None, false);
    }

    /// One notice to its top state (§2.3).
    pub(crate) fn dispatch_notice(&mut self, part: Part, pending: Pending) {
        let arrived = matches!(pending, Pending::Arrived);
        let notice = match &pending {
            Pending::Left => Notice::Left,
            Pending::Hide => Notice::Hide,
            Pending::Stopped => Notice::LockStopped,
            Pending::Shared(changed) => Notice::Shared(changed),
            Pending::Facts(facts) => Notice::Facts(*facts),
            Pending::Arrived => Notice::Facts(FactsChanged::Sticks),
        };
        self.deliver(part, None, Some(&notice), arrived);
    }

    /// Lend `View` to one top state, as 04 §4.1 and R13 say, and hand it a message or a notice:
    /// the top state is borrowed `&mut`, every other is lent `&`, and the slot of the one being
    /// dispatched to, and every slot of the part outside the scope, hold the empty reader.
    fn deliver(
        &mut self,
        part: Part,
        msg: Option<Addr<R>>,
        notice: Option<&Notice<'_>>,
        arrived: bool,
    ) {
        let Some(mode) = self.mode else {
            self.fault("a dispatch before the model was built");
            return;
        };
        let started = self.started;
        let outside = has_outside::<R>();
        // The press of a hold held to its end lends its hold, once (05 R21a).
        let held = Cell::new(self.hold_next.then(HoldDone::mint));
        let hold = if self.hold_next {
            HoldLent::lent(&held)
        } else {
            HoldLent::none()
        };
        let Runtime {
            tops,
            facts,
            clock,
            running,
            readers,
            compute,
            ..
        } = &mut *self;
        let facts = &facts.facts;
        let readers: &shared::Empty = readers;
        let compute: &Compute = compute;
        let running: &[Running] = running;
        let fallback = shared::Settings::default();
        match part {
            Part::Settings => {
                let Some(state) = tops.settings.as_mut() else {
                    self.fault("a message to a top state not built");
                    return;
                };
                let before = as_was(Borrow::<shared::Settings>::borrow(&*state));
                let (session, vaults) = if outside {
                    (readers as &dyn session::Read, readers as &dyn vaults::Read)
                } else {
                    (
                        tops.session
                            .as_ref()
                            .map_or(readers as &dyn session::Read, |s| s as &dyn session::Read),
                        tops.vaults
                            .as_ref()
                            .map_or(readers as &dyn vaults::Read, |v| v as &dyn vaults::Read),
                    )
                };
                let lent = Lent {
                    settings: &before,
                    session,
                    vaults,
                };
                let cx = Ctx {
                    view: build_view(lent, facts, mode, clock, running, started),
                    compute,
                    hold,
                };
                let message = match msg {
                    Some(Addr::Settings(m)) => Some(m),
                    _ => None,
                };
                let fx = step::<R::Settings>(state, message, notice, arrived, &cx);
                self.walk(Part::Settings, fx, Addr::Settings);
            }
            Part::Session => {
                let Some(state) = tops.session.as_mut() else {
                    self.fault("a message to a top state not built");
                    return;
                };
                let settings = tops
                    .settings
                    .as_ref()
                    .map_or(&fallback, |s| Borrow::<shared::Settings>::borrow(s));
                let lent = Lent {
                    settings,
                    session: readers,
                    vaults: tops
                        .vaults
                        .as_ref()
                        .map_or(readers as &dyn vaults::Read, |v| v as &dyn vaults::Read),
                };
                let cx = Ctx {
                    view: build_view(lent, facts, mode, clock, running, started),
                    compute,
                    hold,
                };
                let message = match msg {
                    Some(Addr::Session(m)) => Some(m),
                    _ => None,
                };
                let fx = step::<R::Session>(state, message, notice, arrived, &cx);
                self.walk(Part::Session, fx, Addr::Session);
            }
            Part::Vaults => {
                let Some(state) = tops.vaults.as_mut() else {
                    self.fault("a message to a top state not built");
                    return;
                };
                let settings = tops
                    .settings
                    .as_ref()
                    .map_or(&fallback, |s| Borrow::<shared::Settings>::borrow(s));
                let lent = Lent {
                    settings,
                    session: tops
                        .session
                        .as_ref()
                        .map_or(readers as &dyn session::Read, |s| s as &dyn session::Read),
                    vaults: readers,
                };
                let cx = Ctx {
                    view: build_view(lent, facts, mode, clock, running, started),
                    compute,
                    hold,
                };
                let message = match msg {
                    Some(Addr::Vaults(m)) => Some(m),
                    _ => None,
                };
                let fx = step::<R::Vaults>(state, message, notice, arrived, &cx);
                self.walk(Part::Vaults, fx, Addr::Vaults);
            }
            Part::App => {
                let Some(state) = tops.app.as_mut() else {
                    self.fault("a message to a top state not built");
                    return;
                };
                let settings = tops
                    .settings
                    .as_ref()
                    .map_or(&fallback, |s| Borrow::<shared::Settings>::borrow(s));
                let lent = Lent {
                    settings,
                    session: tops
                        .session
                        .as_ref()
                        .map_or(readers as &dyn session::Read, |s| s as &dyn session::Read),
                    vaults: tops
                        .vaults
                        .as_ref()
                        .map_or(readers as &dyn vaults::Read, |v| v as &dyn vaults::Read),
                };
                let cx = Ctx {
                    view: build_view(lent, facts, mode, clock, running, started),
                    compute,
                    hold,
                };
                let message = match msg {
                    Some(Addr::App(m)) => Some(m),
                    _ => None,
                };
                let fx = step::<R::App>(state, message, notice, arrived, &cx);
                self.walk(Part::App, fx, Addr::App);
            }
            Part::Outside => {
                let Some(state) = tops.outside.as_mut() else {
                    self.fault("a message to a top state not built");
                    return;
                };
                let settings = tops
                    .settings
                    .as_ref()
                    .map_or(&fallback, |s| Borrow::<shared::Settings>::borrow(s));
                let lent = Lent {
                    settings,
                    session: readers,
                    vaults: readers,
                };
                let cx = Ctx {
                    view: build_view(lent, facts, mode, clock, running, started),
                    compute,
                    hold,
                };
                let message = match msg {
                    Some(Addr::Outside(m)) => Some(m),
                    _ => None,
                };
                let fx = step::<R::Outside>(state, message, notice, arrived, &cx);
                self.walk(Part::Outside, fx, Addr::Outside);
            }
        }
    }
}

/// One top state's turn: a message through `route`, or a notice (with `hide` after a `Hide`, and
/// `stick_arrived` and `hide` before the notice of a stick's arrival).
fn step<F: Feature>(
    state: &mut F::State,
    msg: Option<F::Msg>,
    notice: Option<&Notice<'_>>,
    arrived: bool,
    cx: &Ctx<'_>,
) -> Effects<F::Msg, F::Out> {
    if let Some(msg) = msg {
        return route::<F>(state, msg, cx);
    }
    if let Some(notice) = notice {
        // The one place a stick's arrival reaches every passphrase field of the top state, before
        // its feature hears of it: no owner sends it (`AtLock::stick_arrived`). Every secret on
        // show comes off the screen with it, as at the idle warning's Hide: nothing secret is
        // shown while a stick is in (SECURITY-MODEL, "A stick plugged in while a vault is open").
        if arrived {
            state.stick_arrived();
            state.hide();
        }
        let effects = F::notice(state, notice, cx);
        if matches!(notice, Notice::Hide) {
            state.hide();
        }
        return effects;
    }
    Effects::none()
}
