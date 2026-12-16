//! The open vault's Save a key and Save a wallet (`main`'s `save_panel` and `vault/keep.rs`): the
//! record goes into the vault on the page, with every check of a put.

use faraday_app_test::{TestView, seen, with_show};
use faraday_bip::keys::Fingerprint;
use faraday_kernel::{Ctx, Feature, KeyId, Line};
use faraday_keys::vault::VaultId;
use faraday_strings::EN;
use faraday_vault::records::{field, kind};
use faraday_vault_contents::Press;

use crate::tests::{opened_of, start};
use crate::{Msg, State, Vaults};

const KEYS: usize = 0;
const WALLETS: usize = 1;

/// Sends the contents page's press and all it leads to; what the notes say.
fn press(state: &mut State, press: Press, cx: &Ctx<'_>) -> Vec<String> {
    drive(
        state,
        Msg::Contents(faraday_vault_contents::Msg::Press(press)),
        cx,
    )
}

fn drive(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Vec<String> {
    let mut said = Vec::new();
    let mut queue = std::collections::VecDeque::from([msg]);
    while let Some(m) = queue.pop_front() {
        let fx = seen(Vaults::update(state, m, cx));
        with_show(|show| {
            said.extend(fx.notes.iter().map(|n| match n.words(show) {
                Line::Fixed(t) => t.to_owned(),
                Line::Filled(t) => t.as_str().to_owned(),
            }));
        });
        queue.extend(fx.thens);
    }
    said
}

/// A vault kept open as Unlock hands it over, its contents on the page.
fn shown(state: &mut State, opened: faraday_vault_unlock::Opened, cx: &Ctx<'_>) -> VaultId {
    let _ = drive(state, Msg::Opened(Box::new(opened)), cx);
    let id = state
        .open
        .each()
        .last()
        .map(|o| o.id)
        .expect("a vault open");
    assert_eq!(state.contents.shown(), Some(id));
    id
}

/// The first session key and its fingerprint.
fn first_key(cx: &Ctx<'_>) -> (KeyId, Fingerprint) {
    nth_key(cx, 0)
}

fn nth_key(cx: &Ctx<'_>, n: usize) -> (KeyId, Fingerprint) {
    let key = cx.view.session.key_ids()[n];
    let fp = cx.view.session.key(key).expect("a key").fingerprint;
    (key, fp)
}

fn count(state: &State, id: VaultId, k: u8) -> usize {
    state.open.store.records(id).of(k).count()
}

/// Invariant: With two vaults open, Save on the open vault's page writes the key and the wallet into the vault on the page and not the other, and says each is in the vault.
/// Regression: Save a key and Save a wallet drew a heading and saved nothing; the pane's Save beside it writes only while one vault is open.
/// Owner: app
#[test]
fn the_vault_on_the_page_gets_the_key_and_the_wallet() {
    let seed = faraday_testkit::test_seeds()[0];
    let kit = faraday_testkit::kits()[0].clone();
    let name = kit.name;
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(seed)
        .with_loaded_wallet(kit);
    let cx = view.ctx();
    let mut state = start(&view);
    let a = shown(&mut state, opened_of("a.kdbx", 7, 1), &cx);
    let b = shown(&mut state, opened_of("b.kdbx", 8, 2), &cx);
    let _ = drive(
        &mut state,
        Msg::Contents(faraday_vault_contents::Msg::Show(a)),
        &cx,
    );
    assert_eq!(state.contents.current(), Some(a));
    let (key, fp) = first_key(&cx);
    let _ = press(&mut state, Press::AddKind(KEYS), &cx);
    let said = press(&mut state, Press::SaveKey(key, fp, false), &cx);
    assert_eq!(
        said,
        vec![faraday_strings::fill(
            EN.vaults_is_in_the_vault,
            &[seed.name]
        )]
    );
    let _ = press(&mut state, Press::Kind(WALLETS), &cx);
    let _ = press(&mut state, Press::Add, &cx);
    let wallet = cx.view.session.wallets()[0].id;
    let said = press(&mut state, Press::SaveWallet(wallet), &cx);
    assert_eq!(
        said,
        vec![faraday_strings::fill(EN.vaults_is_in_the_vault, &[name])]
    );
    for k in [kind::KEY, kind::WALLET] {
        assert_eq!((count(&state, a, k), count(&state, b, k)), (1, 0));
    }
}

/// Invariant: Save writes a passphrase key's words without its passphrase, and Save with its passphrase writes both.
/// Regression: The record always left the passphrase out, so the vault could never hold a key as the person uses it.
/// Owner: app
#[test]
fn the_passphrase_goes_in_only_where_it_was_asked_for() {
    for with in [false, true] {
        let view = TestView::device()
            .with_selftest_passed()
            .with_key(faraday_testkit::test_seeds()[0])
            .with_passphrase_key(0, "correct horse");
        let cx = view.ctx();
        let mut state = start(&view);
        let id = shown(&mut state, opened_of("a.kdbx", 7, 1), &cx);
        let (key, fp) = nth_key(&cx, 1);
        let _ = press(&mut state, Press::AddKind(KEYS), &cx);
        let _ = press(&mut state, Press::SaveKey(key, fp, with), &cx);
        let held: Vec<bool> = state
            .open
            .store
            .records(id)
            .of(kind::KEY)
            .map(|(_, r)| r.has(field::KEY_PASSPHRASE))
            .collect();
        assert_eq!(held, vec![with]);
    }
}

/// Invariant: Save of a seed with a codex32 set asks first, from the vault's page and from Vaults' pane: Cancel writes nothing, Save writes the seed with the set, and with the set unticked the seed without it.
/// Regression: The set went into every record unasked, so a person who wanted it left out had to take it off the record after.
/// Owner: app
#[test]
fn a_seed_with_a_codex32_set_is_asked_about_first() {
    const A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
    const C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
    let view = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&[A, C]);
    let cx = view.ctx();
    let (key, fp) = first_key(&cx);
    for from_pane in [false, true] {
        for (answers, kept) in [
            (vec![Press::KeepCancel], None),
            (vec![Press::KeepSave], Some(true)),
            (vec![Press::KeepTick(0), Press::KeepSave], Some(false)),
        ] {
            let mut state = start(&view);
            let id = shown(&mut state, opened_of("a.kdbx", 7, 1), &cx);
            if from_pane {
                let _ = drive(&mut state, Msg::SaveKey(key, fp), &cx);
            } else {
                let _ = press(&mut state, Press::AddKind(KEYS), &cx);
                let _ = press(&mut state, Press::SaveKey(key, fp, false), &cx);
            }
            assert!(state.contents.sheet_is_up(), "the sheet asks");
            assert_eq!(count(&state, id, kind::KEY), 0, "nothing before the answer");
            for p in answers {
                let _ = press(&mut state, p, &cx);
            }
            assert!(!state.contents.sheet_is_up());
            let held: Vec<bool> = state
                .open
                .store
                .records(id)
                .of(kind::KEY)
                .map(|(_, r)| r.has(field::KEY_CODEX32))
                .collect();
            assert_eq!(held, kept.into_iter().collect::<Vec<_>>());
        }
    }
}

/// Invariant: A Save on the vault's page while a lock seals the vault writes nothing and says the vault is being sealed; a read-only vault puts up no panel and a Save sent to it writes nothing.
/// Regression: A record written during the seal was answered saved and wiped unsealed.
/// Owner: app
#[test]
fn a_sealing_and_a_read_only_vault_take_nothing() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_seeded()
        .with_answers(faraday_kernel::session::ANSWER_POOL)
        .with_key(faraday_testkit::test_seeds()[0]);
    let cx = view.ctx();
    let (key, fp) = first_key(&cx);
    let mut state = start(&view);
    let id = shown(&mut state, opened_of("a.kdbx", 7, 1), &cx);
    let _ = press(&mut state, Press::AddKind(KEYS), &cx);
    state.open.edited(id);
    let _ = seen(Vaults::update(
        &mut state,
        Msg::Given(
            faraday_kernel::ChangeId {
                generation: 0,
                n: 1,
            },
            faraday_kernel::AnyChange::Vaults(faraday_kernel::vaults::Change::Close(
                faraday_kernel::vaults::Close {
                    seal: true,
                    idle: false,
                },
            )),
        ),
        &cx,
    ));
    assert!(state.seal.sealing());
    let said = press(&mut state, Press::SaveKey(key, fp, false), &cx);
    assert_eq!(said, vec![EN.vault_save_sealing.to_owned()]);
    assert_eq!(count(&state, id, kind::KEY), 0);

    let mut state = start(&view);
    let mut opened = opened_of("old.kdbx", 7, 1);
    opened.stretched = faraday_keys::job::StretchJob::open(
        faraday_testkit::read_only_vault().expect("the read-only vault"),
        faraday_text::secret::SecretText::of("test vault"),
    )
    .run(faraday_app_test::test_compute());
    let id = shown(&mut state, opened, &cx);
    assert!(state.open.store.read_only(id).is_some());
    let before = count(&state, id, kind::KEY);
    let _ = press(&mut state, Press::AddKind(KEYS), &cx);
    let _ = press(&mut state, Press::SaveKey(key, fp, false), &cx);
    assert_eq!(count(&state, id, kind::KEY), before);
}
