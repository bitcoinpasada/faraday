use faraday_bip::keys::Fingerprint;
use faraday_crypto::work::Compute;
use faraday_kernel::Never;
use faraday_kernel::session::{self, Change, FilesOwner, NoRandomness};
use faraday_kernel::shared;
use faraday_kernel::{
    AnyChange, Carried, CarriedFiles, ChangeId, Ctx, Done, Effects, FactsChanged, Feature, Notice,
    Owner, Top, View,
};
use faraday_kernel::{Job, JobKind, SelfTest};
use faraday_keys::{Keys, Refusal as KeyRefusal};
use faraday_port::Failure;
use faraday_port::ask::Entropy as AskEntropy;
use faraday_port::bytes::Entropy;
use faraday_text::secret::SecretText;

use crate::files::Files;
use crate::random::{Mix, POOL, TAKE_MAX, answers};
use crate::state::JobOut;
use crate::{Msg, Out, Session, State};
use faraday_kernel::medium::stick_in_the_way;

/// The job that checks a typed passphrase against a loaded key.
pub(crate) const PASS_CHECK: JobKind = JobKind("session.pass_check");

/// The job's input: the change it answers, the fingerprint to make, the store holding the one key
/// with its words (for the job's time) and the typed passphrase; all wiped as the job ends.
struct PassCheck {
    id: ChangeId,
    fp: [u8; 4],
    keys: Keys,
    typed: SecretText,
}

/// Costs a PBKDF2 (BIP 39's 2048 rounds of HMAC-SHA512) and an elliptic-curve multiplication:
/// whether the passphrase makes the fingerprint from the words of the key.
fn run_pass_check(job: PassCheck, c: &Compute) -> Msg {
    let matched = job
        .keys
        .fingerprint_with(c, 0, job.typed.as_str())
        .is_some_and(|made| made == Fingerprint(job.fp));
    Msg::PassChecked(job.id, matched)
}

impl Feature for Session {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Never;

    /// A start with no files carried: the runtime starts the session with its files
    /// (`FilesOwner::start_with_files`).
    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        Self::start_with_files(carried, CarriedFiles::empty(), cx)
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        // The store takes no key while the self-test has not passed, whichever change or answer
        // brings one: what it holds is the facts' latest word, read before anything is handled.
        state.store.set_self_test(self_test_passed(cx));
        let before = session::Read::edits(&*state);
        let fx = match msg {
            Msg::Press(_) => Effects::none(),
            Msg::Given(id, change) => given(state, id, change, cx),
            Msg::Entropy(answer) => entropy(state, answer, cx),
            Msg::PassChecked(id, matched) => {
                if state.job_done(JobOut::PassCheck(id)) {
                    let found = if matched {
                        session::PassCheck::Matches
                    } else {
                        session::PassCheck::Differs
                    };
                    answer(id, session::Done::CheckPassphrase(found))
                } else {
                    Effects::none()
                }
            }
            Msg::Compared(id, answered, check) => {
                crate::compare::compared(state, id, answered, check)
            }
            Msg::HeldCompared(id, held) => crate::held::compared(state, id, held),
            Msg::KefOpened(id, answered) => crate::kef::opened(state, id, answered, cx),
            Msg::KefSealed(id, answered) => crate::kef::sealed(state, id, answered),
            Msg::Searched(id, answer) => crate::search::searched(state, id, answer),
            Msg::AezeedRead(id, read) => crate::aezeed::read_done(state, id, read),
            Msg::NodeRead(id, found) => crate::node::read_done(state, id, found),
            Msg::MadeOnline(done) => crate::online::noted(state, done, cx),
            Msg::VaultKeyLoaded(id, chosen, loaded) => {
                crate::vault_key::loaded(state, id, chosen, loaded, cx)
            }
            Msg::KefTimed(id, ran) => crate::kef::timed(state, id, ran, cx),
            Msg::Passphrased(id, then, loaded) => {
                crate::passphrase::made(state, id, then, loaded, cx)
            }
            Msg::Signed(id, done) => crate::signing::signed(state, id, done),
            Msg::MessageSigned(id, fingerprint, answered) => {
                crate::signing::message_signed(state, id, fingerprint, answered)
            }
        };
        let fx = fx
            .and(vaults_read(state, cx))
            .and(crate::online::note(state, cx));
        state.refresh_found(cx.compute, before);
        fx
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match notice {
            Notice::Facts(FactsChanged::Sticks) => {
                let stick = stick_in_the_way(cx.view.facts);
                state.store.set_stick(stick);
                // A stick arriving stops the open and the seal: what was typed for them goes
                // (`main`'s `kef_stick_arrived`).
                if stick.is_some() {
                    crate::kef::stopped(state)
                } else {
                    Effects::none()
                }
            }
            Notice::Facts(FactsChanged::Time) => waited(state, cx),
            // A vault opened, edited or closed: its records say which keys wait for their backup.
            Notice::Shared(shared::Changed::Vaults(faraday_kernel::vaults::Changed::Opened(_))) => {
                vaults_read(state, cx)
            }
            Notice::Shared(shared::Changed::Vaults(_)) => {
                vaults_read(state, cx).and(crate::online::note(state, cx))
            }
            Notice::LockStopped => {
                state.move_over();
                crate::online::stopped(cx);
                crate::state::jobs_stopped(state)
                    .and(crate::compare::stopped(state))
                    .and(crate::search::stopped(state))
                    .and(crate::aezeed::stopped(state))
                    .and(crate::node::stopped(state))
                    .and(crate::vault_key::stopped(state))
                    .and(crate::kef::stopped(state))
            }
            _ => Effects::none(),
        }
    }

    fn refuses(_state: &State, msg: &Msg, _view: &View<'_>) -> Option<Never> {
        match msg {
            Msg::Press(_) => None,
            Msg::Given(..)
            | Msg::Entropy(..)
            | Msg::PassChecked(..)
            | Msg::Compared(..)
            | Msg::HeldCompared(..)
            | Msg::KefOpened(..)
            | Msg::KefSealed(..)
            | Msg::KefTimed(..)
            | Msg::Searched(..)
            | Msg::AezeedRead(..)
            | Msg::NodeRead(..)
            | Msg::MadeOnline(..)
            | Msg::VaultKeyLoaded(..)
            | Msg::Passphrased(..)
            | Msg::Signed(..)
            | Msg::MessageSigned(..) => None,
        }
    }

    /// The held keys' and the checked wallets' entries: the files go with `FilesOwner::carry_with_files`.
    fn carry(state: &mut State, into: &mut Carried) {
        state.store.carry(into);
        state.wallets.carry(into);
    }
}

/// The session is the one part the runtime hands the carry's files (05 R21).
impl FilesOwner for Session {
    fn start_with_files(
        carried: &mut Carried,
        mut files: CarriedFiles,
        cx: &Ctx<'_>,
    ) -> (State, Effects<Msg, Out>) {
        let files = Files::carried(cx.compute, cx.view.mode.network, carried, &mut files);

        let mut state = State::new(cx.view.mode.network, files);
        state.store.set_stick(stick_in_the_way(cx.view.facts));
        state.store.set_self_test(self_test_passed(cx));
        state.store.restore(carried);
        state.wallets.restore(carried);
        if cx.view.mode.practice {
            state.store.practice(cx.view.mode.samples);
        }
        state.refresh_all(cx.compute);
        // The system's answers are asked for at the start: the first is the seed, the rest the
        // pool (F102; `main` asked for one more than the pool holds).
        state.random.begin(cx.view.clock.now_ms);
        state.random.asked(POOL + 1);
        let mut fx = Effects::none();
        for _ in 0..=POOL {
            fx = fx.ask(AskEntropy, false, came);
        }
        (state, fx)
    }

    /// The files go across, their bytes moved (R21); and a key held, or a sealed vault in the
    /// Outbox, is the only copy of itself: the next build is told (05 §7.4).
    fn carry_with_files(state: &mut State, into: &mut Carried, files: &mut CarriedFiles) {
        if state.store.any_held() || state.files.holds_sealed_vault() {
            files.mark_only_copy();
        }
        Self::carry(state, into);
        state.files.carry(into, files);
    }
}

impl Owner for Session {
    fn given(id: ChangeId, change: AnyChange) -> Msg {
        Msg::Given(id, change)
    }
}

pub(crate) fn said(change: session::Changed) -> Out {
    Top::Shared(shared::Changed::Session(change))
}

pub(crate) fn answer(id: ChangeId, done: session::Done) -> Effects<Msg, Out> {
    Effects::none().done(id, Done::Session(done))
}

/// Whether the self-test has passed: until it has, no key is added.
fn self_test_passed(cx: &Ctx<'_>) -> bool {
    matches!(cx.view.facts.selftest, SelfTest::Passed)
}

/// One change given to the session, answered once on every path (A22).
#[expect(
    clippy::cognitive_complexity,
    reason = "one match over every change a session is given, each arm one short answer"
)]
fn given(state: &mut State, id: ChangeId, change: AnyChange, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let AnyChange::Session(change) = change else {
        // Another owner's change is not this owner's to answer.
        return Effects::none();
    };
    match change {
        Change::AddKey(_) if state.moving() => {
            answer(id, session::Done::AddKey(Err(KeyRefusal::Moving)))
        }
        Change::AddFound(_) if state.moving() => {
            answer(id, session::Done::AddFound(Err(KeyRefusal::Moving)))
        }
        Change::AddChild(_) if state.moving() => {
            answer(id, session::Done::AddChild(Err(KeyRefusal::Moving)))
        }
        // No key joins the session before the self-test has passed, whoever sends the change: a
        // sender that forgets its own check is still refused here.
        Change::AddKey(_) if !self_test_passed(cx) => {
            answer(id, session::Done::AddKey(Err(KeyRefusal::SelfTest)))
        }
        Change::AddFound(_) if !self_test_passed(cx) => {
            answer(id, session::Done::AddFound(Err(KeyRefusal::SelfTest)))
        }
        Change::AddChild(_) if !self_test_passed(cx) => {
            answer(id, session::Done::AddChild(Err(KeyRefusal::SelfTest)))
        }
        Change::AddLoaded(_) if !self_test_passed(cx) => {
            answer(id, session::Done::AddLoaded(Err(KeyRefusal::SelfTest)))
        }
        Change::AddWallet(_) if state.moving() => answer(
            id,
            session::Done::AddWallet(Err(session::AddRefusal::Refused(KeyRefusal::Moving))),
        ),
        Change::ConfirmWallet(_) if state.moving() => {
            answer(id, session::Done::ConfirmWallet(Err(KeyRefusal::Moving)))
        }
        Change::AddLoaded(_) if state.moving() => {
            answer(id, session::Done::AddLoaded(Err(KeyRefusal::Moving)))
        }
        Change::AddKept(_) if state.moving() => {
            answer(id, session::Done::AddKept(Err(KeyRefusal::Moving)))
        }
        Change::KeepCheck(_) if state.moving() => answer(
            id,
            session::Done::KeepCheck(Err(session::NotKept {
                why: KeyRefusal::Moving,
                check: None,
            })),
        ),
        Change::KeepCheck(keep) => {
            let kept = state
                .store
                .keep_check(cx.compute, keep.0, cx.view.vaults.open());
            let came = kept.as_ref().ok().copied();
            let mut fx = answer(id, session::Done::KeepCheck(kept));
            if let Some(key) = came {
                state.changed();
                fx = fx.out(said(session::Changed::KeyCame(key)));
                fx = fx.and(forged(state, cx));
            }
            fx
        }
        Change::AddKey(add) => {
            let added = state
                .store
                .add(cx.compute, add.key, add.passphrase, cx.view.vaults.open());
            let came = added.as_ref().ok().copied();
            let mut fx = answer(id, session::Done::AddKey(added));
            if let Some(key) = came {
                state.changed();
                fx = fx.out(said(session::Changed::KeyCame(key)));
                fx = fx.and(forged(state, cx));
            }
            fx
        }
        Change::AddChild(add) => {
            let added = state.store.add_child(
                cx.compute,
                add.parent,
                usize::from(add.words),
                add.index,
                add.record,
            );
            let came = added.as_ref().ok().copied();
            let mut fx = answer(id, session::Done::AddChild(added));
            if let Some(key) = came {
                state.changed();
                fx = fx.out(said(session::Changed::KeyCame(key)));
                fx = fx.and(forged(state, cx));
            }
            fx
        }
        Change::AddFound(add) => {
            let added = state
                .store
                .add_found(cx.compute, add.key, add.suffix, add.label.as_str());
            let came = added.as_ref().ok().copied();
            let mut fx = answer(id, session::Done::AddFound(added));
            if let Some(key) = came {
                state.changed();
                fx = fx.out(said(session::Changed::KeyCame(key)));
                fx = fx.and(forged(state, cx));
            }
            fx
        }
        Change::AddLoaded(add) => {
            let (keys, refused) = state.store.add_loaded(cx.compute, add.0);
            let came = keys.clone();
            let mut fx = answer(
                id,
                session::Done::AddLoaded(Ok(session::Loaded { keys, refused })),
            );
            if !came.is_empty() {
                state.changed();
                for key in came {
                    fx = fx.out(said(session::Changed::KeyCame(key)));
                }
                fx = fx.and(forged(state, cx));
            }
            fx
        }
        Change::RemoveKey(remove) => {
            let went = state.store.remove(remove.0);
            let mut fx = answer(id, session::Done::RemoveKey(Ok(())));
            if went {
                state.changed();
                fx = fx.out(said(session::Changed::KeyGone(remove.0)));
                fx = fx.and(crate::search::key_gone(state, remove.0));
            }
            fx
        }
        Change::RemoveAll(_) => {
            let gone = state.store.remove_all();
            let mut fx = answer(id, session::Done::RemoveAll(Ok(())));
            if !gone.is_empty() {
                state.changed();
            }
            for key in gone {
                fx = fx.out(said(session::Changed::KeyGone(key)));
                fx = fx.and(crate::search::key_gone(state, key));
            }
            fx
        }
        Change::Seed(seed) => {
            let new_seed = state.random.arrived(seed.0.bytes.expose());
            state.changed();
            if new_seed {
                state.reblind(cx.compute);
            }
            answer(id, session::Done::Seed(())).and(serve(state))
        }
        Change::AddOwn(own) => {
            // A batch of nothing changes nothing: no count, no mix, no reblind.
            if state
                .random
                .own_add(own.source, own.n, own.commitment.expose())
            {
                state.changed();
                state.reblind(cx.compute);
            }
            answer(id, session::Done::AddOwn(()))
        }
        Change::Draw(draw) => draw_for(state, id, Mix::Fresh(draw.what), draw.n, cx),
        Change::DrawDevice(_) => draw_for(state, id, Mix::Device, 32, cx),
        Change::Hold(hold) => {
            let new = state.store.hold(hold.0);
            state.changed();
            // A key that begins to be held is checked against every wallet again, and told to
            // every feature, so what waits on its backup (a signed message's file) is held now.
            let mut fx = answer(id, session::Done::Hold(())).and(forged(state, cx));
            if new {
                fx = fx.out(said(session::Changed::Held(hold.0)));
            }
            fx
        }
        Change::KeepPublished(keep) => {
            // What the caution waits on, and what spend-backup's `withheld` reads, changes now.
            if state.store.keep_published(keep.0) {
                state.changed();
            }
            answer(id, session::Done::KeepPublished(()))
        }
        Change::Release(release) => {
            let mut fx = answer(id, session::Done::Release(()));
            // Changed though nothing was held: its copy is written, which the vaults read.
            state.changed();
            for key in state.store.release(cx.compute, release.0) {
                fx = fx.out(said(session::Changed::HeldReleased(key)));
            }
            fx
        }
        Change::HoldToFlow(to) => {
            // Told first, answered after: the vaults take their marks off before the flow goes on
            // to its lock.
            let mut fx = Effects::none();
            for key in to.0 {
                if state.store.hold_to_flow(key) {
                    fx = fx.out(said(session::Changed::HeldByFlow(key)));
                }
            }
            state.changed();
            fx.and(answer(id, session::Done::HoldToFlow(())))
        }
        Change::ReleaseAway(release) => {
            state.store.release_away(&release.0);
            state.changed();
            answer(id, session::Done::ReleaseAway(()))
        }
        Change::AddWallet(add) => {
            let added = state.wallets.add(
                cx.compute,
                &state.store,
                (add.policy, add.name, add.source),
                true,
            );
            // A wallet already held is answered with its handle and told to no one; one raised
            // to more silent payments labels is a change of the wallet held.
            let came = added
                .as_ref()
                .ok()
                .filter(|(_, came)| came.changed())
                .map(|(w, _)| *w);
            let mut fx = answer(id, session::Done::AddWallet(added.map(|(w, _)| w)));
            if let Some(wallet) = came {
                state.changed();
                fx = fx.out(said(session::Changed::WalletCame(wallet)));
            }
            fx
        }
        Change::AddKept(add) => {
            // No sheet (F254's named way); every refusal before it stands.
            let added = state
                .wallets
                .add(
                    cx.compute,
                    &state.store,
                    (add.policy, add.name, add.source),
                    false,
                )
                .map_err(|refusal| match refusal {
                    session::AddRefusal::Refused(refusal) => refusal,
                    session::AddRefusal::Unconfirmed(_) => KeyRefusal::Unconfirmed,
                });
            let came = added
                .as_ref()
                .ok()
                .filter(|(_, came)| came.changed())
                .map(|(w, _)| *w);
            let mut fx = answer(id, session::Done::AddKept(added.map(|(w, _)| w)));
            if let Some(wallet) = came {
                state.changed();
                fx = fx.out(said(session::Changed::WalletCame(wallet)));
            }
            fx
        }
        Change::ConfirmWallet(confirm) => {
            let added = state.wallets.confirm(cx.compute, &state.store, confirm.0);
            let came = added
                .as_ref()
                .ok()
                .filter(|(_, came)| came.changed())
                .map(|(w, _)| *w);
            let mut fx = answer(id, session::Done::ConfirmWallet(added.map(|(w, _)| w)));
            if let Some(wallet) = came {
                state.changed();
                fx = fx.out(said(session::Changed::WalletCame(wallet)));
            }
            fx
        }
        Change::RemoveWallet(remove) => {
            let went = state.wallets.remove(remove.0);
            let mut fx = answer(id, session::Done::RemoveWallet(Ok(())));
            if went {
                state.changed();
                fx = fx.out(said(session::Changed::WalletGone(remove.0)));
            }
            fx
        }
        // A wallet no longer held is not renamed, and the answer says so.
        Change::RenameWallet(rename) => {
            if state
                .wallets
                .rename(cx.compute, rename.wallet, &rename.name)
            {
                state.changed();
                answer(id, session::Done::RenameWallet(Ok(()))).out(said(session::Changed::Renamed))
            } else {
                answer(
                    id,
                    session::Done::RenameWallet(Err(faraday_keys::Refusal::NoSuchFile)),
                )
            }
        }
        Change::CheckPassphrase(check) => {
            // A key not loaded, or whose words are not held, compares as different: no job.
            let view = state
                .store
                .keys()
                .position_of(check.key)
                .and_then(|i| state.store.keys().compare_view(Some(i)));
            match view {
                None => answer(
                    id,
                    session::Done::CheckPassphrase(session::PassCheck::Differs),
                ),
                Some(keys) => {
                    state.job_out(JobOut::PassCheck(id));
                    Effects::none().job(Job::new(
                        PASS_CHECK,
                        PassCheck {
                            id,
                            fp: check.key,
                            keys,
                            typed: check.passphrase,
                        },
                        run_pass_check,
                    ))
                }
            }
        }
        Change::Compare(_) if state.moving() => crate::compare::replaced(state).and(answer(
            id,
            session::Done::Compare(session::Comparison::of(Err(KeyRefusal::Moving))),
        )),
        Change::Compare(compare) => crate::compare::start(state, id, compare, cx),
        Change::OpenKef(open) => crate::kef::open(state, id, open, cx),
        Change::CheckKef(check) => crate::kef::check(state, id, check, cx),
        Change::SealKef(seal) => crate::kef::seal(state, id, seal, cx),
        Change::StopKef(stop) => crate::kef::stop(state, id, stop),
        Change::KefTime(time) => crate::kef::time(state, id, time, cx),
        Change::Search(_) if state.moving() => crate::search::moving(state, id),
        Change::Search(search) => crate::search::start(state, id, search, cx.view.mode.practice),
        Change::StopSearch(stop) => crate::search::stop(state, id, stop),
        Change::ReadAezeed(_) if state.moving() => crate::aezeed::moving(state, id),
        Change::ReadAezeed(read) => crate::aezeed::read(state, id, read, cx),
        Change::StopAezeed(stop) => crate::aezeed::stop(state, id, stop),
        Change::ForgetAezeed(forget) => crate::aezeed::forget(state, id, forget),
        Change::ReadNode(_) if state.moving() => crate::node::moving(state, id),
        Change::ReadNode(read) => crate::node::read(state, id, read, cx),
        Change::HoldShare(_) if state.moving() => crate::slip39_set::moving(id),
        Change::HoldShare(hold) => crate::slip39_set::hold(state, id, hold, cx),
        Change::ForgetSet(forget) => crate::slip39_set::forget(state, id, forget),
        Change::LoadVaultKey(_) if state.moving() => crate::vault_key::moving(id),
        Change::LoadVaultKey(load) => crate::vault_key::start(state, id, load, cx),
        Change::RecordSet(_) if state.moving() => crate::records::moving(id),
        Change::RecordSet(record) => crate::records::record(state, id, record),
        Change::KeepStrings(keep) => crate::records::keep_strings(state, id, keep, cx.compute),
        Change::TakeString(take) => {
            crate::records::take_string(state, id, &take, cx.view.vaults.open(), cx.compute)
        }
        Change::WithPassphrase(with) => crate::passphrase::start(state, id, with),
        Change::MarkChecked(mark) => {
            if state.wallets.mark_checked(mark.0) {
                state.changed();
            }
            answer(id, session::Done::MarkChecked(Ok(())))
        }
        // The person's ticks are no input to the Inbox's finds: nothing is worked out again.
        Change::TickKeys(tick) => {
            state.wallets.tick_keys(tick.wallet, tick.ticks);
            answer(id, session::Done::TickKeys(()))
        }
        // The network is the mode's, fixed for a build of the scope: the same kind of network
        // is no move, another kind is refused (`wallets::follow`).
        Change::Follow(follow) => {
            let followed = crate::wallets::followed(
                state,
                &cx.view.mode,
                cx.view.started,
                cx.view
                    .facts
                    .holds
                    .asks_first
                    .merge(cx.view.facts.lost_by_move)
                    .beyond(&follow.1),
                follow.0,
            );
            let mode = match followed {
                Ok(session::Followed::Moves(network)) => cx.view.mode.offered.of_network(network),
                _ => None,
            };
            let mut fx = answer(id, session::Done::Follow(followed));
            // The move is returned after the answer, so the asker keeps its item first (R27).
            if let Some(mode) = mode {
                state.move_answered();
                fx = fx.and(crate::search::replaced(state));
                fx = fx.out(Top::ModeMove(mode));
            }
            fx
        }
        // A moved-in PSBT and round are answered once, and the round comes back whole (A22).
        Change::Sign(sign) => crate::signing::sign(state, id, sign, cx),
        Change::SignMessage(sign) => crate::signing::sign_message(state, id, sign),
        Change::PutOutbox(put) => {
            match state
                .files
                .put_outbox(cx.compute, &put.name, put.bytes, &put.admit)
            {
                Err(refusal) => answer(id, session::Done::PutOutbox(Err(refusal))),
                Ok(put) => {
                    let file = put.file;
                    let mut fx = answer(id, session::Done::PutOutbox(Ok(file)));
                    if put.changed {
                        state.changed();
                        // A replaced file is gone before its successor comes.
                        if let Some(old) = put.replaced {
                            fx = fx.out(said(session::Changed::FileGone(old)));
                        }
                        fx = fx.out(said(session::Changed::FileCame(file)));
                    }
                    fx
                }
            }
        }
        Change::PutOutboxBeside(put) => {
            match state
                .files
                .put_outbox_beside(cx.compute, &put.name, put.bytes, &put.admit)
            {
                Err(refusal) => answer(id, session::Done::PutOutboxBeside(Err(refusal))),
                Ok(placed) => {
                    let mut fx = answer(
                        id,
                        session::Done::PutOutboxBeside(Ok(session::Placed {
                            file: placed.file,
                            name: placed.name,
                        })),
                    );
                    if placed.changed {
                        state.changed();
                        fx = fx.out(said(session::Changed::FileCame(placed.file)));
                    }
                    fx
                }
            }
        }
        Change::PutOutboxOver(put) => {
            match state.files.put_outbox_over(
                cx.compute,
                &put.name,
                put.bytes,
                &put.admit,
                &put.copies,
            ) {
                Err(refusal) => answer(id, session::Done::PutOutboxOver(Err(refusal))),
                Ok(put) => {
                    let file = put.file;
                    let name = state
                        .files
                        .outbox()
                        .iter()
                        .find(|v| v.id == file)
                        .map(|v| v.name.clone())
                        .unwrap_or_default();
                    state.changed();
                    let mut fx = answer(
                        id,
                        session::Done::PutOutboxOver(Ok(session::Placed { file, name })),
                    );
                    // A replaced file is gone before its successor comes.
                    if let Some(old) = put.replaced {
                        fx = fx.out(said(session::Changed::FileGone(old)));
                    }
                    fx.out(said(session::Changed::FileCame(file)))
                }
            }
        }
        Change::PutOutboxParts(put) => {
            match state.files.put_outbox_parts(cx.compute, put.files) {
                Err(refusal) => answer(id, session::Done::PutOutboxParts(Err(refusal))),
                Ok(puts) => {
                    let files = puts.iter().map(|p| p.file).collect();
                    let mut fx = answer(id, session::Done::PutOutboxParts(Ok(files)));
                    if puts.iter().any(|p| p.changed) {
                        state.changed();
                    }
                    for put in puts.into_iter().filter(|p| p.changed) {
                        // A replaced file is gone before its successor comes.
                        if let Some(old) = put.replaced {
                            fx = fx.out(said(session::Changed::FileGone(old)));
                        }
                        fx = fx.out(said(session::Changed::FileCame(put.file)));
                    }
                    fx
                }
            }
        }
        Change::PutOutboxPairBeside(put) => {
            match state
                .files
                .put_outbox_pair_beside(cx.compute, put.png, put.file, &put.admit)
            {
                Err(refusal) => answer(id, session::Done::PutOutboxPairBeside(Err(refusal))),
                Ok((png, file)) => {
                    let came: Vec<_> = png
                        .iter()
                        .chain([&file])
                        .filter(|p| p.changed)
                        .map(|p| p.file)
                        .collect();
                    let mut fx = answer(
                        id,
                        session::Done::PutOutboxPairBeside(Ok(session::PlacedPair {
                            png: png.map(|p| session::Placed {
                                file: p.file,
                                name: p.name,
                            }),
                            file: session::Placed {
                                file: file.file,
                                name: file.name,
                            },
                        })),
                    );
                    if !came.is_empty() {
                        state.changed();
                    }
                    for file in came {
                        fx = fx.out(said(session::Changed::FileCame(file)));
                    }
                    fx
                }
            }
        }
        Change::PutInbox(put) => {
            let network = cx.view.mode.network;
            let arrived =
                state
                    .files
                    .put_inbox(cx.compute, network, &put.name, put.bytes, put.scanned);
            let file = arrived.file;
            let came = arrived.how != session::Arrival::Already;
            let mut fx = answer(id, session::Done::PutInbox(Ok(arrived)));
            if came {
                state.changed();
                fx = fx.out(said(session::Changed::FileCame(file)));
            }
            fx
        }
        Change::TakeFile(take) => answer(
            id,
            session::Done::TakeFile(state.files.take(take.0).ok_or(KeyRefusal::NoSuchFile)),
        ),
        Change::ReadFile(read) => answer(
            id,
            session::Done::ReadFile(state.files.take(read.0).ok_or(KeyRefusal::NoSuchFile)),
        ),
        Change::ReadTimestamp(read) => answer(
            id,
            session::Done::ReadTimestamp(state.files.timestamp_bytes(read.0)),
        ),
        Change::HeldIsDigest(held) => crate::held::start(state, cx.compute, id, held),
        Change::RemoveFile(remove) => {
            let went = state.files.remove(cx.compute, remove.0);
            let mut fx = answer(id, session::Done::RemoveFile(Ok(())));
            if went {
                state.changed();
                fx = fx.out(said(session::Changed::FileGone(remove.0)));
            }
            fx
        }
        Change::RenameFile(rename) => {
            let renamed = state.files.rename(cx.compute, rename.file, &rename.name);
            let went = renamed.is_ok();
            let fx = answer(id, session::Done::RenameFile(renamed));
            if went {
                state.changed();
                return fx.out(said(session::Changed::Renamed));
            }
            fx
        }
        Change::ToFiles(written) => {
            let moved = state.files.move_to_files(cx.compute, written.0);
            let went = moved.is_ok();
            let (over, moved) = match moved {
                Ok(over) => (over, Ok(())),
                Err(why) => (None, Err(why)),
            };
            let mut fx = answer(id, session::Done::ToFiles(moved));
            if went {
                state.changed();
                fx = fx.out(said(session::Changed::FileCame(written.0)));
            }
            if let Some(over) = over {
                fx = fx.out(said(session::Changed::FileGone(over)));
            }
            fx
        }
        Change::MarkWritten(written) => {
            let marked = state.files.mark_written(written.file, &written.sha);
            let mut fx = answer(id, session::Done::MarkWritten(marked.clone()));
            if marked.is_ok() {
                state.changed();
                fx = fx.out(said(session::Changed::FileGone(written.file)));
            }
            fx
        }
    }
}

/// The wallets a key that came, or began to be held, makes forged: each is taken out and told.
pub(crate) fn forged(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let mut fx = Effects::none();
    for wallet in state.wallets.drop_forged(cx.compute, &state.store) {
        state.changed();
        fx = fx.out(said(session::Changed::WalletGone(wallet)));
    }
    fx
}

/// Costs what `Store::read_vaults` costs, and where a key begins to be held what `forged` costs.
/// The keys the open vaults say wait for their backup, held before anything else is handled: a
/// vault opened or edited, or a key that came in while one is open (`main`'s `held_keys_now`).
fn vaults_read(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let (began, ended) = state.store.read_vaults(cx.compute, cx.view.vaults.open());
    if began.is_empty() && ended.is_empty() {
        return Effects::none();
    }
    state.changed();
    let mut fx = if began.is_empty() {
        Effects::none()
    } else {
        forged(state, cx)
    };
    for key in began {
        fx = fx.out(said(session::Changed::Held(key)));
    }
    for key in ended {
        fx = fx.out(said(session::Changed::HeldReleased(key)));
    }
    fx
}

/// A draw: `n` bytes made as `mix` says, one pooled answer for every 32, from the pool once the seed is in
/// (the seed comes first), else kept until the system's answers are. More than the pool's most
/// is refused, and so is any draw once the seed is a minute late with the system giving none.
fn draw_for(
    state: &mut State,
    id: ChangeId,
    mix: Mix<'static>,
    n: usize,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if n > TAKE_MAX {
        return answer(id, session::Done::Draw(Err(NoRandomness::TooLong)));
    }
    let now = cx.view.clock.now_ms;
    if state.random.gives_none(now) {
        return answer(id, session::Done::Draw(Err(NoRandomness::System)));
    }
    if !state.random.is_waiting()
        && let Some(bytes) = state.random.take(mix, n)
    {
        return answer(id, session::Done::Draw(Ok(bytes))).and(ask_more(state, answers(n)));
    }
    state.random.wait(id, mix, n, now);
    ask_more(state, 0)
}

/// The adapter is asked for the answers the draws waiting still need, and `extra` to refill
/// what a draw took.
fn ask_more(state: &mut State, extra: usize) -> Effects<Msg, Out> {
    let n = state.random.wanted() + extra;
    state.random.asked(n);
    let mut fx = Effects::none();
    for _ in 0..n {
        fx = fx.ask(AskEntropy, false, came);
    }
    fx
}

fn came(_context: bool, answer: Result<Entropy, Failure>) -> Msg {
    Msg::Entropy(answer)
}

/// The draws waiting that the pool can serve now, each answered; the answers they took are asked
/// for again, and what the draws still waiting need.
fn serve(state: &mut State) -> Effects<Msg, Out> {
    let mut fx = Effects::none();
    let mut taken = 0;
    while let Some((id, bytes, used)) = state.random.serve() {
        taken += used;
        fx = fx.and(answer(id, session::Done::Draw(Ok(bytes))));
    }
    fx.and(ask_more(state, taken))
}

/// The adapter answered the session's own ask.
fn entropy(
    state: &mut State,
    answered: Result<Entropy, Failure>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    state.random.answered();
    // A failed ask gives nothing; the waiting draws try again at the next tick and give up when
    // their wait is over.
    let Ok(entropy) = answered else {
        return Effects::none();
    };
    if state.random.arrived(entropy.bytes.expose()) {
        state.reblind(cx.compute);
    }
    state.changed();
    serve(state)
}

/// A tick: the draws that waited as long as they do are answered with no randomness, and the
/// ones left ask again when nothing is on its way.
fn waited(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.random.note_none(cx.view.clock.now_ms) {
        state.changed();
    }
    let mut fx = Effects::none();
    for id in state.random.expired(cx.view.clock.now_ms) {
        fx = fx.and(answer(id, session::Done::Draw(Err(NoRandomness::System))));
    }
    if state.random.in_flight() == 0 {
        fx = fx.and(ask_more(state, 0));
    }
    fx
}
