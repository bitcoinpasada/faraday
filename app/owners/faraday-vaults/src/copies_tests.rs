//! The vault files this session has seen (`main`'s `vault_is_this_sessions` and `vault_copies`):
//! recorded when a vault is made, unlocked and sealed, and kept across a lock.

use faraday_app_test::{TestView, seen};
use faraday_kernel::vaults::Read;
use faraday_kernel::{AtLock, Carried, Feature, FileId};
use faraday_keys::vault::{SEAL_RANDOM_LEN, VaultId};
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::tests::{opened_of, start};
use crate::{Msg, State, Vaults, hex_id};

const OPENED_FROM: [u8; 32] = [4; 32];

/// Vault `vault` opened from a file whose SHA-256 is `sha`.
fn open_from(
    state: &mut State,
    cx: &faraday_kernel::Ctx<'_>,
    vault: u8,
    sha: Option<[u8; 32]>,
) -> VaultId {
    let mut opened = opened_of("a.kdbx", vault, 1);
    opened.sha = sha;
    let _ = seen(Vaults::update(state, Msg::Opened(Box::new(opened)), cx));
    state
        .open
        .each()
        .last()
        .map(|o| o.id)
        .unwrap_or_else(|| unreachable!())
}

/// A change and a seal to the Outbox, as a lock of this one vault makes it; the SHA-256 of the
/// file the seal wrote.
fn sealed(state: &mut State, cx: &faraday_kernel::Ctx<'_>, id: VaultId) -> [u8; 32] {
    sealed_with(state, cx, id, Bytes::new(vec![9; SEAL_RANDOM_LEN + 32]))
}

/// [`sealed`], the seal drawing `draw`.
fn sealed_with(
    state: &mut State,
    cx: &faraday_kernel::Ctx<'_>,
    id: VaultId,
    draw: Bytes,
) -> [u8; 32] {
    assert!(state.open.store.set_passphrase(id, SecretText::of("new")));
    state.open.edited(id);
    let _ = seen(crate::lock_one(state, id, cx).unwrap_or_else(|| unreachable!()));
    let fx = seen(Vaults::update(
        state,
        Msg::Seal(faraday_vault_seal::Msg::Drawn(Ok(draw))),
        cx,
    ));
    for job in fx.jobs {
        let (_, done) = faraday_app_test::work(job);
        let _ = seen(Vaults::update(state, done, cx));
    }
    let _ = seen(Vaults::update(
        state,
        Msg::Seal(faraday_vault_seal::Msg::Put(Ok(
            faraday_kernel::session::Placed {
                file: FileId::minted(0),
                name: faraday_text::Text::of("a.kdbx"),
            },
        ))),
        cx,
    ));
    match state.seal.outcomes().last().map(|o| o.how) {
        Some(faraday_vault_seal::How::Sealed { digest, .. }) => digest,
        _ => unreachable!("the vault was sealed"),
    }
}

/// Invariant: a vault file whose hash is the file a vault was unlocked from is this session's while that vault is open, and the lineage a write names is that file alone; any other hash is not this session's.
/// Regression: the vault owner recorded no hash at unlock, so a vault the person unlocked from Files and changed was written beside the old vault on the stick instead of over it.
/// Owner: app
#[test]
fn a_vault_file_is_this_sessions_while_the_vault_unlocked_from_it_is_open() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = open_from(&mut state, &cx, 7, Some(OPENED_FROM));
    assert!(state.made_or_unlocked(&OPENED_FROM));
    assert!(!state.made_or_unlocked(&[5; 32]));
    assert_eq!(state.vault_copies(&OPENED_FROM), vec![OPENED_FROM]);
    state.open.store.close(id);
    let _ = state.open.sync();
    assert!(!state.made_or_unlocked(&OPENED_FROM));
}

/// Invariant: the file a vault was made into is this session's once the vault is open, whether or not the unlock read it again.
/// Regression: a made vault's hash was not remembered, so a vault made here and copied from Files was written beside the vault on a stick.
/// Owner: app
#[test]
fn a_vault_made_here_makes_its_file_this_sessions() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = start(&view);
    let made = faraday_vault_list::Made {
        name: Text::of("a.kdbx"),
        file: FileId::minted(1),
        id: [7; 16],
        sha: [6; 32],
        parts: None,
    };
    let _ = seen(Vaults::update(&mut state, Msg::Made(Box::new(made)), &cx));
    let _ = open_from(&mut state, &cx, 7, None);
    assert_eq!(state.summaries.all()[0].id, hex_id(&[7; 16]));
    assert!(state.made_or_unlocked(&[6; 32]));
}

/// Invariant: a vault sealed is a copy of itself descending from the file it was opened from, and from every file before that one: the file written names them all, and goes over the vault on a stick holding any of them.
/// Regression: a seal recorded nothing, or only the file just before it, so a vault sealed twice since the stick was written was put beside the older copy on it.
/// Owner: app
#[test]
fn a_seal_makes_the_file_it_wrote_a_copy_descending_from_the_one_opened() {
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = open_from(&mut state, &cx, 7, Some(OPENED_FROM));
    let digest = sealed(&mut state, &cx, id);
    let mut both = vec![OPENED_FROM, digest];
    both.sort_unstable();
    assert_eq!(state.vault_copies(&digest), both);
    // The file written is opened and sealed again: it descends from both. (The file made for the
    // test states no seal, so the copy is asked about before it opens.)
    let mut opened = opened_of("a.kdbx", 7, 1);
    opened.sha = Some(digest);
    for msg in [Msg::Opened(Box::new(opened)), Msg::OlderAnswered(true)] {
        let _ = seen(Vaults::update(&mut state, msg, &cx));
    }
    let again = state.open.each().last().map(|o| o.id).expect("open again");
    let bytes = Bytes::new(vec![5; SEAL_RANDOM_LEN + 32]);
    let second = sealed_with(&mut state, &cx, again, bytes);
    assert_ne!(second, digest);
    let mut all = vec![OPENED_FROM, digest, second];
    all.sort_unstable();
    assert_eq!(state.vault_copies(&second), all);
}

/// Invariant: what a lock carries holds the hashes and the seal count seen of each vault, so after a lock a copy older than the earlier session's seal is asked about, and a copy of a vault the earlier session sealed is still this session's once the vault is open again, and still names the file it descends from.
/// Regression: the hashes were not carried, so after a lock a vault copied back from Files was written beside the older copy on the stick, which a later write-back refused as twice on the stick.
/// Owner: app
#[test]
fn the_hashes_seen_of_a_vault_are_still_known_after_a_lock() {
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let mut state = start(&view);
    let id = open_from(&mut state, &cx, 7, Some(OPENED_FROM));
    let digest = sealed(&mut state, &cx, id);
    let mut carried = Carried::empty();
    Vaults::carry(&mut state, &mut carried);
    state.at_lock();
    let mut later = State::start(&mut carried, &cx);
    assert!(!later.made_or_unlocked(&digest));
    // The vault is unlocked again from another copy in Files: older than the seal the earlier
    // session saw, which the lock carried, so it is asked about and opened.
    let mut opened = opened_of("a.kdbx", 7, 1);
    opened.sha = Some([3; 32]);
    let _ = seen(Vaults::update(
        &mut later,
        Msg::Opened(Box::new(opened)),
        &cx,
    ));
    assert!(
        later.open.held.is_some(),
        "the older copy is held at Open this copy?"
    );
    let _ = seen(Vaults::update(&mut later, Msg::OlderAnswered(true), &cx));
    assert!(later.open.held.is_none() && !later.open.each().is_empty());
    assert!(later.made_or_unlocked(&digest));
    assert!(later.vault_copies(&digest).contains(&OPENED_FROM));
}

/// The vaults after a lock whose earlier session sealed `a.kdbx`: a copy of it older than that
/// seal is asked about.
pub(crate) fn after_a_seal(view: &TestView) -> State {
    let cx = view.ctx();
    let mut state = start(view);
    let id = open_from(&mut state, &cx, 7, Some(OPENED_FROM));
    let _ = sealed(&mut state, &cx, id);
    let mut carried = Carried::empty();
    Vaults::carry(&mut state, &mut carried);
    state.at_lock();
    State::start(&mut carried, &cx)
}

/// Invariant: a backup flow's unlock that finds an older copy of a vault (its seal older than the one a lock carried) holds the copy unread at Open this copy?, over the flow's page, and tells the flow nothing until the person answers: Open answers with the vault open, Keep locked that it was kept locked, and a lock with the question up that the try ended; the last two leave no copy held or open.
/// Regression: the copy was closed with no question asked, so an older copy could not be used from the backup flow and its row went back without a word; before that the ask was never answered.
/// Owner: app
#[test]
fn a_backup_flows_unlock_of_an_older_copy_waits_for_the_persons_answer() {
    use faraday_kernel::feature::UnlockAnswer;
    use faraday_kernel::vaults::{self, Change, FlowUnlock};
    use faraday_kernel::{AnyChange, ChangeId, Done};
    type Told = Vec<Result<faraday_keys::vault::VaultId, UnlockAnswer>>;
    fn told(fx: faraday_app_test::Seen<Msg, crate::Out>, ask: ChangeId) -> Told {
        let dones = fx.dones.into_iter().filter(|(at, _)| *at == ask);
        dones
            .filter_map(|(_, done)| match done {
                Done::Vaults(vaults::Done::FlowUnlock(answer)) => Some(answer),
                _ => None,
            })
            .collect()
    }
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let id = |n| ChangeId { generation: 0, n };
    let ask = id(1);
    for way in ["open", "keep", "lock"] {
        let mut later = after_a_seal(&view);
        let unlock = FlowUnlock {
            file: FileId::minted(1),
            name: Text::of("a.kdbx"),
            passphrase: SecretText::of("abc"),
            known: None,
            others: Vec::new(),
        };
        let given = Msg::Given(ask, AnyChange::Vaults(Change::FlowUnlock(unlock)));
        let _ = seen(Vaults::update(&mut later, given, &cx));
        let mut opened = opened_of("a.kdbx", 7, 1);
        opened.sha = Some([3; 32]);
        let fx = Vaults::update(&mut later, Msg::Opened(Box::new(opened)), &cx);
        assert!(told(seen(fx), ask).is_empty(), "{way}: not answered yet");
        assert!(later.open.held.is_some() && later.open.each().is_empty());
        assert!(crate::seeds_asked(&later), "{way}: over the flow's page");
        let answered = match way {
            "open" => Msg::OlderAnswered(true),
            "keep" => Msg::OlderAnswered(false),
            _ => Msg::Given(
                id(2),
                AnyChange::Vaults(Change::Close(vaults::Close {
                    seal: false,
                    idle: false,
                })),
            ),
        };
        let answer = told(seen(Vaults::update(&mut later, answered, &cx)), ask);
        let right = match way {
            "open" => matches!(answer.as_slice(), [Ok(_)]),
            "keep" => matches!(answer.as_slice(), [Err(UnlockAnswer::KeptLocked)]),
            _ => matches!(answer.as_slice(), [Err(UnlockAnswer::Ended)]),
        };
        assert!(right, "{way}: {answer:?}");
        assert!(later.open.held.is_none(), "{way}: no copy is held");
        assert_eq!(later.open.each().len(), usize::from(way == "open"), "{way}");
    }
}

/// What a flow that asks for the vault known by `known` is told when `a.kdbx` opens beside another
/// vault already open, and how many vaults are open then.
fn flow_told(known: Option<[u8; 32]>) -> (bool, usize) {
    use faraday_kernel::feature::UnlockAnswer;
    use faraday_kernel::vaults::{self, Change, FlowUnlock};
    use faraday_kernel::{AnyChange, ChangeId, Done};
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let mut state = start(&view);
    let opened = |name, vault, file| Msg::Opened(Box::new(opened_of(name, vault, file)));
    let _ = seen(Vaults::update(&mut state, opened("b.kdbx", 8, 2), &cx));
    let ask = ChangeId {
        generation: 0,
        n: 1,
    };
    let unlock = FlowUnlock {
        file: FileId::minted(1),
        name: Text::of("a.kdbx"),
        passphrase: SecretText::of("abc"),
        known,
        others: Vec::new(),
    };
    let given = Msg::Given(ask, AnyChange::Vaults(Change::FlowUnlock(unlock)));
    let _ = seen(Vaults::update(&mut state, given, &cx));
    let fx = seen(Vaults::update(&mut state, opened("a.kdbx", 7, 1), &cx));
    let another = fx.dones.iter().any(|(_, done)| {
        matches!(
            done,
            Done::Vaults(vaults::Done::FlowUnlock(Err(UnlockAnswer::Another)))
        )
    });
    (another, state.open.each().len())
}

/// Invariant: a backup flow's unlock whose file opens as another vault than the one asked for closes that vault again and leaves the other open vault open; a file with no vault asked for stays open.
/// Regression: the wrong vault stayed open, or closing it closed every vault, with what was changed in them.
/// Owner: app
#[test]
fn a_backup_flows_unlock_of_another_vault_closes_it_alone() {
    assert_eq!(flow_told(Some([9; 32])), (true, 1), "closed, it alone");
    assert_eq!(flow_told(None), (false, 2), "taken");
}

/// Invariant: the import's unlock of an older copy is told that the person is asked, and is answered once they are: ended by Keep locked, opened by Open; a backup flow's ask of another file is answered by neither.
/// Regression: the question of an import's vault told nobody, so the import waited with nothing on the screen; or its answer went to the backup flow.
/// Owner: app
#[test]
fn an_imports_unlock_of_an_older_copy_waits_for_the_persons_answer() {
    use faraday_kernel::Waiting;
    use faraday_kernel::feature::{UnlockAnswer, UnlockText};
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    for open in [false, true] {
        let mut later = after_a_seal(&view);
        later.flow_unlock = Some(crate::flow_unlock::Asked::of_another(8));
        let _ = later.flow_live.begin();
        let ticket = Waiting::default().begin();
        let _ = seen(Vaults::update(
            &mut later,
            Msg::UnlockAsked(
                ticket,
                FileId::minted(1),
                Text::of("a.kdbx"),
                UnlockText::of("abc"),
            ),
            &cx,
        ));
        let mut opened = opened_of("a.kdbx", 7, 1);
        opened.sha = Some([3; 32]);
        let told = |fx: faraday_app_test::Seen<Msg, crate::Out>| -> Vec<UnlockAnswer> {
            assert!(fx.dones.is_empty(), "the backup flow is told nothing");
            let outs = fx.outs.into_iter();
            outs.filter_map(|o| match o {
                faraday_kernel::Top::UnlockAnswered(t, a) if t == ticket => Some(a),
                _ => None,
            })
            .collect()
        };
        let asks = told(seen(Vaults::update(
            &mut later,
            Msg::Opened(Box::new(opened)),
            &cx,
        )));
        assert!(matches!(asks.as_slice(), [UnlockAnswer::Asks]));
        assert!(crate::seeds_asked(&later), "drawn over the import's page");
        let answer = told(seen(Vaults::update(
            &mut later,
            Msg::OlderAnswered(open),
            &cx,
        )));
        match open {
            true => assert!(matches!(answer.as_slice(), [UnlockAnswer::Opened])),
            false => assert!(matches!(answer.as_slice(), [UnlockAnswer::Ended])),
        }
        assert_eq!(later.open.each().len(), usize::from(open));
        assert!(
            later.flow_unlock.is_some(),
            "the flow's own ask is still out"
        );
    }
}

/// Invariant: two vaults of one file name, one from the Outbox and one from the Inbox, sealed in one lock each get the digest of their own seal: a write of one vault never names the other's file as a copy of it.
/// Regression: a seal's digest was paired with an open vault by file name, so the second vault's record took the first's digest and a later write put one vault over the other's file on a stick.
/// Owner: app
#[test]
fn two_vaults_of_one_name_sealed_in_one_lock_keep_their_own_digests() {
    use faraday_kernel::AnyChange;
    use faraday_kernel::ChangeId;
    use faraday_kernel::vaults::{Change, Close};
    let view = TestView::device().with_selftest_passed().with_seeded();
    let cx = view.ctx();
    let mut state = start(&view);
    let mut ids = Vec::new();
    for (vault, file, from) in [(7u8, 1u32, [0xA1; 32]), (8, 2, [0xB1; 32])] {
        let mut opened = opened_of("v.kdbx", vault, file);
        opened.sha = Some(from);
        let _ = seen(Vaults::update(
            &mut state,
            Msg::Opened(Box::new(opened)),
            &cx,
        ));
        let id = state
            .open
            .each()
            .last()
            .map(|o| o.id)
            .unwrap_or_else(|| unreachable!());
        assert!(state.open.store.set_passphrase(id, SecretText::of("new")));
        state.open.edited(id);
        ids.push(id);
    }
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Given(
            ChangeId {
                generation: 0,
                n: 1,
            },
            AnyChange::Vaults(Change::Close(Close {
                seal: true,
                idle: false,
            })),
        ),
        &cx,
    ));
    for _ in 0..2 {
        let draw = Bytes::new(vec![9; SEAL_RANDOM_LEN + 32]);
        let fx = seen(Vaults::update(
            &mut state,
            Msg::Seal(faraday_vault_seal::Msg::Drawn(Ok(draw))),
            &cx,
        ));
        for job in fx.jobs {
            let (_, done) = faraday_app_test::work(job);
            let _ = seen(Vaults::update(&mut state, done, &cx));
        }
        let _ = seen(Vaults::update(
            &mut state,
            Msg::Seal(faraday_vault_seal::Msg::Put(Ok(
                faraday_kernel::session::Placed {
                    file: FileId::minted(0),
                    name: faraday_text::Text::of("a.kdbx"),
                },
            ))),
            &cx,
        ));
    }
    let digest_of = |id: VaultId| {
        state
            .seal
            .outcomes()
            .iter()
            .find_map(|o| match (o.id, o.how) {
                (Some(i), faraday_vault_seal::How::Sealed { digest, .. }) if i == id => {
                    Some(digest)
                }
                _ => None,
            })
    };
    let (a, b) = (
        digest_of(ids[0]).expect("sealed"),
        digest_of(ids[1]).expect("sealed"),
    );
    assert_ne!(a, b);
    let mut of_a = vec![[0xA1; 32], a];
    of_a.sort_unstable();
    let mut of_b = vec![[0xB1; 32], b];
    of_b.sort_unstable();
    assert_eq!(state.vault_copies(&a), of_a);
    assert_eq!(state.vault_copies(&b), of_b);
}

/// Invariant: Copy to finds a locked vault's file by its bytes, whatever its name: a renamed copy of the vault is offered, and a file of the vault's name with other bytes is not.
/// Regression: The file was matched by its name, so another vault's file under that name was unlocked for the item, and a renamed copy was said not to be in Files.
/// Owner: app
#[test]
fn a_locked_vaults_file_is_found_by_its_bytes() {
    use faraday_port::bytes::Bytes;
    for (renamed, want) in [(b"right".to_vec(), Some(1)), (b"other".to_vec(), None)] {
        let view = faraday_app_test::TestView::device()
            .with_selftest_passed()
            .with_outbox_vault("a.kdbx")
            .with_outbox_vault("b.kdbx");
        let cx = view.ctx();
        let mut state = crate::tests::start(&view);
        state.summaries.merge(crate::summaries::Summary {
            file: faraday_text::Text::of("a.kdbx"),
            id: [3; 32],
            name: faraday_text::Text::of("Mine"),
            entries: 0,
            copies: vec![faraday_crypto::sha256(b"right")],
            parents: Vec::new(),
            seen: None,
            wallets: Vec::new(),
            contents: Default::default(),
            contents_file: None,
        });
        let files: Vec<_> = cx.view.session.outbox().iter().map(|f| f.id).collect();
        for (n, bytes) in [(0, b"wrong".to_vec()), (1, renamed)] {
            let read = Msg::FileHashed(files[n], Ok(Bytes::new(bytes)));
            let _ = faraday_app_test::seen(Vaults::update(&mut state, read, &cx));
        }
        let locked = crate::update::locked_vaults(&state, &cx);
        assert_eq!(locked.len(), 1);
        let found = locked[0].file.as_ref().map(|(id, _)| *id);
        assert_eq!(found, want.map(|n: usize| files[n]));
    }
}
