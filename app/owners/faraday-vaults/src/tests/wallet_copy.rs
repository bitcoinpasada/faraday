//! A wallet's **Copy the key** (`docs/BACKUP-FLOW.md` §15.8): what the vaults added after the lock
//! take from the one that holds the wallet's keys, in one action or not at all.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::vaults::{
    self, Change, CopyStop, CopyVault, Name, Part, PutRefusal, Stays, Unread, WalletCopied,
    WalletCopy, wallet_same,
};
use faraday_kernel::{AnyChange, ChangeId, Ctx, Done, KeyId, route};
use faraday_keys::fp_text;
use faraday_keys::vault::{Staged, VaultId, key_identity};
use faraday_plan::{Answers, At, Seed, Shape, Spot, Tag, What, seeds, wallet};
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind, words_payload};

use crate::tests::{kept_open_for_tests, start};
use crate::{Msg, State, Vaults};

const PASSPHRASE: &str = "kept apart";

/// The testkit's 2 of 3 wallet, and the same wallet with its first and last keys swapped.
fn wallets() -> (WalletPolicy, WalletPolicy) {
    let text = faraday_testkit::savings();
    let bare = text.split('#').next().unwrap_or_default();
    let inner = bare
        .strip_prefix("wsh(sortedmulti(2,")
        .and_then(|t| t.strip_suffix("))"))
        .unwrap_or_default();
    let keys: Vec<&str> = inner.split(',').collect();
    let swapped = format!("wsh(sortedmulti(2,{},{},{}))", keys[2], keys[1], keys[0]);
    let read = |t: &str| WalletPolicy::parse_any(test_compute(), t).expect("a wallet");
    (read(bare), read(&swapped))
}

/// Test seed `n`'s key record, its passphrase stored where one is given.
fn key(n: usize, passphrase: Option<&str>) -> Record {
    let words = faraday_testkit::test_seeds()[n].words;
    let language = faraday_bip::bip39::Language::English;
    let Ok(words) = faraday_keys::words::parse(test_compute(), language, words) else {
        panic!("a test seed's words parse")
    };
    let record = Record::new(kind::KEY).with(field::KEY, &words_payload(&words));
    match passphrase {
        Some(p) => record.with(field::KEY_PASSPHRASE, p.as_bytes()),
        None => record,
    }
}

fn plan(policy: &WalletPolicy, answers: &Answers) -> Record {
    Record::new(kind::PLAN)
        .with(
            field::PLAN_WALLET,
            policy.to_descriptor_checksummed().as_bytes(),
        )
        .with(field::PLAN_ANSWERS, answers.to_text().as_bytes())
}

/// A plan of the wallet after its lock: Vault 1 holds seed 1 and the plan; the vaults after it were
/// added, each for the seed given.
struct Round {
    state: State,
    ask: WalletCopy,
    holder: VaultId,
    added: Vec<VaultId>,
}

impl Round {
    /// The round with a vault added for each seed of `takes`, seed 2 with a passphrase the plan
    /// keeps apart where `apart`.
    fn new(view: &TestView, takes: &[usize], apart: bool) -> Round {
        let network = view.ctx().view.session.keys().network();
        let fp = |r: &Record| -> Fingerprint {
            let view = faraday_keys::vault::RecordView::of(r);
            key_identity(test_compute(), network, view)
                .expect("a key")
                .0
        };
        let base: Vec<Text> = (0..3).map(|n| fp_text(fp(&key(n, None)))).collect();
        let mut names = base.clone();
        if apart {
            names[1] = fp_text(fp(&key(1, Some(PASSPHRASE))));
        }
        let shape = Shape {
            m: 2,
            paths: Vec::new(),
            keys: 3,
            seeds: names
                .iter()
                .enumerate()
                .map(|(n, name)| Seed {
                    name: name.clone(),
                    here: true,
                    shares: false,
                    passphrase: apart && n == 1,
                    electrum: false,
                })
                .collect(),
            splits: true,
            vaults: 0,
            seed_alone_fails: true,
            text_files: false,
            silent: false,
            said: false,
        };
        let mut answers = Answers::defaults(&shape);
        answers.seeds[seeds::VAULT] = true;
        answers.wallet[wallet::VAULT] = true;
        answers.vaults = [0]
            .iter()
            .chain(takes)
            .map(|&s| (0..3).map(|n| n == s).collect())
            .collect();
        answers.sticks = vec![vec![true; answers.places]; answers.vaults.len()];
        for row in &mut answers.pass {
            if let Some(vault) = row.last_mut() {
                *vault = false;
            }
        }

        let (policy, _) = wallets();
        let mut state = start(view);
        let mut open = Vec::new();
        for n in 0..=takes.len() {
            let name = format!("{}.kdbx", n + 1);
            let at = u8::try_from(n).expect("few vaults");
            open.push(kept_open_for_tests(
                &mut state,
                &name,
                7 + at,
                1 + u32::from(at),
            ));
        }
        let holder = open.remove(0);
        for record in [
            key(0, None),
            Record::new(kind::WALLET)
                .with(field::WALLET, policy.to_descriptor_checksummed().as_bytes()),
            plan(&policy, &answers),
        ] {
            state.open.store.insert(holder, record).expect("room");
        }
        let ids = [holder].into_iter().chain(open.iter().copied());
        let vaults = ids
            .enumerate()
            .map(|(number, v)| CopyVault {
                number,
                id: state.open.store.vault_id(v).expect("an open vault"),
                added: number > 0,
            })
            .collect();
        let ask = WalletCopy {
            checksum: Text::of(policy.checksum()),
            id: Some(policy.id()),
            same: Some(wallet_same(&policy)),
            name: Text::of("Savings"),
            vaults,
            shape,
            answers,
            base,
            before: Vec::new(),
            phrased: Vec::new(),
            asked: Vec::new(),
            descriptions: Vec::new(),
        };
        Round {
            state,
            ask,
            holder,
            added: open,
        }
    }

    /// A record put into added vault `n` before the copy.
    fn holds(&mut self, n: usize, record: Record) {
        let v = self.added[n];
        self.state.open.store.insert(v, record).expect("room");
    }

    /// Vault `n` of the added ones keeps the plan for the other key order, with shares the copy
    /// would drop.
    fn holds_other_shares(&mut self, n: usize) {
        let mut shares = self.ask.answers.clone();
        shares.split = true;
        self.holds(n, plan(&wallets().1, &shares));
    }

    /// Why the copy stops where added vault `n` holds seed `s` and nothing else does.
    fn stays(&self, n: usize, s: usize) -> CopyStop {
        let label = self.state.open.label_of(self.added[n]).expect("open");
        CopyStop::Stays(label, Stays::Record(Name::key(&self.ask.base[s], false)))
    }

    /// Copy the key given to the vault owner, and what it answers.
    fn copy(&mut self, cx: &Ctx<'_>) -> Result<WalletCopied, CopyStop> {
        let ask = WalletCopy {
            checksum: self.ask.checksum.clone(),
            id: self.ask.id,
            same: self.ask.same.clone(),
            name: self.ask.name.clone(),
            vaults: self.ask.vaults.clone(),
            shape: self.ask.shape.clone(),
            answers: self.ask.answers.clone(),
            base: self.ask.base.clone(),
            before: self.ask.before.clone(),
            phrased: self.ask.phrased.clone(),
            asked: self.ask.asked.clone(),
            descriptions: self.ask.descriptions.clone(),
        };
        let id = ChangeId {
            generation: 0,
            n: 1,
        };
        let change = AnyChange::Vaults(Change::WalletCopy(Box::new(ask)));
        let mut fx = seen(route::<Vaults>(&mut self.state, Msg::Given(id, change), cx));
        let Some((_, Done::Vaults(vaults::Done::WalletCopy(answer)))) = fx.dones.drain(..).next()
        else {
            panic!("a copy is answered once")
        };
        answer
    }

    /// Whether each key record of added vault `n` has each of `fields`.
    fn keys_with<const N: usize>(&self, n: usize, fields: [u8; N]) -> Vec<[bool; N]> {
        let records = self.state.open.store.records(self.added[n]);
        records
            .of(kind::KEY)
            .map(|(_, r)| fields.map(|f| r.has(f)))
            .collect()
    }

    /// The flow put everything added vault `n` holds into it.
    fn held_nothing_before(&mut self, n: usize) {
        let id = self.state.open.store.vault_id(self.added[n]);
        self.ask.before.push((id.expect("open"), Vec::new()));
    }

    fn versions(&self) -> Vec<u64> {
        let all = [self.holder].into_iter().chain(self.added.iter().copied());
        all.map(|v| self.state.open.store.version(v)).collect()
    }

    /// The copy stops as `why`, with no vault changed.
    fn stops(&mut self, cx: &Ctx<'_>, why: &CopyStop) {
        let before = self.versions();
        assert_eq!(self.copy(cx).as_ref(), Err(why));
        assert_eq!(self.versions(), before);
    }
}

/// Invariant: a seed whose passphrase the plan keeps apart, loaded here with that passphrase and held by no vault, goes into the added vault as its words alone.
/// Regression: the copy said the seed was kept only on paper (main 33d9175a0)
/// Owner: app
#[test]
fn a_loaded_passphrase_seed_kept_apart_is_copied_as_its_words_alone() {
    let zebra = faraday_testkit::test_seeds()[1];
    let view = TestView::device()
        .with_selftest_passed()
        .with_key_under(zebra, PASSPHRASE);
    let cx = view.ctx();
    let mut round = Round::new(&view, &[1], true);
    assert!(round.copy(&cx).is_ok());
    let store = &round.state.open.store;
    let network = cx.view.session.keys().network();
    let kept: Vec<_> = store
        .records(round.added[0])
        .of(kind::KEY)
        .map(|(_, r)| {
            let fp = key_identity(cx.compute, network, r).map(|(fp, _)| fp_text(fp));
            (fp, r.has(field::KEY_PASSPHRASE))
        })
        .collect();
    assert_eq!(kept, vec![(Some(round.ask.base[1].clone()), false)]);
}

/// Invariant: an added vault that is locked stops the copy before anything is asked of the person for another.
/// Regression: a vault before the locked one asked for a share or a seed typed back, and the copy then stopped on the locked one (main 66713db42)
/// Owner: app
#[test]
fn a_locked_added_vault_stops_the_copy_before_a_seed_is_asked_for() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    // Seed 2 is on paper only: the first added vault would ask for it.
    let mut round = Round::new(&view, &[1, 2], false);
    let locked = round.added.pop().expect("two were added");
    round.state.open.store.close(locked);
    round.stops(&cx, &CopyStop::Locked(2));
}

/// Invariant: a vault that keeps the wallet's shares for its keys in another order refuses the copy before a codex32 string is asked for.
/// Regression: the person typed a string back from its copy and was then refused (main cf5002d40)
/// Owner: app
#[test]
fn shares_for_another_key_order_refuse_before_a_codex32_string_is_asked_for() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut round = Round::new(&view, &[0], false);
    let answers = &mut round.ask.answers;
    answers.codex32 = vec![faraday_plan::codex32::C32 {
        seed: 0,
        k: 2,
        length: 48,
        indices: vec![1, 2],
        identifier: *b"test",
        unknown: 0,
    }];
    answers.map = Some(vec![faraday_plan::Spot {
        at: faraday_plan::At::Vault(1),
        holds: vec![(
            faraday_plan::What::codex32_share(0, 1),
            faraday_plan::Tag::Sealed,
        )],
    }]);
    round.holds_other_shares(0);
    let name = round.state.open.label_of(round.added[0]).expect("open");
    round.stops(&cx, &CopyStop::OtherOrder(name));
}

/// Invariant: every added vault is checked for shares kept for another key order before a seed is asked for.
/// Regression: only the vault being gathered was checked, so the vault before it asked first (main e5a674c48)
/// Owner: app
#[test]
fn the_second_added_vaults_shares_refuse_before_the_first_asks_for_a_seed() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut round = Round::new(&view, &[1, 2], false);
    round.holds_other_shares(1);
    let name = round.state.open.label_of(round.added[1]).expect("open");
    round.stops(&cx, &CopyStop::OtherOrder(name));
}

/// Invariant: an added vault's plan for the wallet's keys in another order is replaced by the holder's record whole, with no wallet loaded.
/// Regression: the copy was refused with no wallet loaded, though every shares-free plan reads in any key order (main d71a5c5e4)
/// Owner: app
#[test]
fn a_plan_in_another_key_order_is_replaced_by_the_holders() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut round = Round::new(&view, &[0], false);
    let holder = round.holder;
    let store = &mut round.state.open.store;
    let (at, _) = store.records(holder).of(kind::PLAN).next().expect("a plan");
    assert!(store.set_public_all(holder, at, field::PLAN_HOLDS, &[b"Dropped work"]));
    assert!(store.set_public_all(holder, at, field::PLAN_NOTE, &[b"A note"]));
    assert!(store.set_public_all(holder, at, field::PLAN_PLACE, &[b"Home", b"Office"]));
    let stale = plan(&wallets().1, &round.ask.answers);
    round.holds(0, stale);
    assert!(round.copy(&cx).is_ok());
    let plans = |v: VaultId| -> Vec<Vec<Vec<u8>>> {
        let records = round.state.open.store.records(v);
        records
            .of(kind::PLAN)
            .map(|(_, r)| {
                [
                    field::PLAN_WALLET,
                    field::PLAN_HOLDS,
                    field::PLAN_NOTE,
                    field::PLAN_PLACE,
                ]
                .into_iter()
                .flat_map(|n| r.public_all(n).map(<[u8]>::to_vec))
                .collect()
            })
            .collect()
    };
    assert_eq!(plans(round.added[0]), plans(holder));
}

/// Invariant: an added vault with no room for what the plan puts in it leaves every vault as it was.
/// Regression: a copy written vault by vault leaves the wallet in the first and not in the second.
/// Owner: app
#[test]
fn an_added_vault_with_no_room_leaves_every_vault_unchanged() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut round = Round::new(&view, &[0, 0], false);
    let full = round.added[1];
    // Forty notes: more than the holder and the first added vault hold, the copy with them.
    for _ in 0..40 {
        round.holds(
            1,
            Record::new(kind::NOTE).with(field::NOTE, &vec![b'x'; 1024]),
        );
    }
    // Under a ceiling below its bound, the vault is counted exactly.
    let store = &mut round.state.open.store;
    store.lower_limit(1);
    let held = store.records(full).counted(cx.compute).expect("a count");
    store.lower_limit(held + 16);
    let name = round.state.open.label_of(full).expect("open");
    round.stops(&cx, &CopyStop::Vault(name, PutRefusal::NoRoom));
}

/// Invariant: a key of the wallet an added vault held before the copy stays in it, though the plan does not put it there and another vault holds it too.
/// Regression: taking out what the plan no longer keeps in a vault takes a key the person put there themselves.
/// Owner: app
#[test]
fn a_key_an_added_vault_held_before_the_copy_stays() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut round = Round::new(&view, &[0], false);
    round.holds(0, key(2, None));
    let store = &mut round.state.open.store;
    store.insert(round.holder, key(2, None)).expect("room");
    assert!(round.copy(&cx).is_ok());
    let records = round.state.open.store.records(round.added[0]);
    let network = cx.view.session.keys().network();
    let mut kept: Vec<Text> = records
        .of(kind::KEY)
        .filter_map(|(_, r)| key_identity(cx.compute, network, r))
        .map(|(fp, _)| fp_text(fp))
        .collect();
    kept.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
    let mut both = vec![round.ask.base[0].clone(), round.ask.base[2].clone()];
    both.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
    assert_eq!(kept, both);
}

/// Invariant: a seed that would be written with its codex32 set is asked about before anything is written, and is then written without what the person left out.
/// Regression: a copy that writes the set unasked tells whoever opens the vault how the seed is split.
/// Owner: app
#[test]
fn a_seeds_codex32_set_is_asked_about_and_left_out() {
    const SET: [&str; 2] = [
        "MS12NAMEA320ZYXWVUTSRQPNMLKJHGFEDCAXRPP870HKKQRM",
        "MS12NAMECACDEFGHJKLMNPQRSTUVWXYZ023FTR2GDZMPY6PN",
    ];
    let view = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&SET);
    let cx = view.ctx();
    let mut round = Round::new(&view, &[1], false);
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    round.ask.base[1] = fp_text(fp);
    round.ask.shape.seeds[1].name = fp_text(fp);
    let before = round.versions();
    let Err(CopyStop::Asks(asks)) = round.copy(&cx) else {
        panic!("the copy asks first")
    };
    assert_eq!(round.versions(), before);
    let asked: Vec<_> = asks
        .into_iter()
        .map(|a| (a.fingerprint, a.fields))
        .collect();
    assert_eq!(asked, vec![(fp, vec![field::KEY_CODEX32])]);
    round.ask.asked = asked;
    assert!(round.copy(&cx).is_ok());
    let records = round.state.open.store.records(round.added[0]);
    let sets: Vec<bool> = records
        .of(kind::KEY)
        .map(|(_, r)| r.has(field::KEY_CODEX32))
        .collect();
    assert_eq!(sets, vec![false]);
}

/// What the added vault's one key record keeps of an Electrum seed with an extension (Electrum's
/// words, the extension), the extension in the plan's vault or kept `apart`; the seed loaded, or
/// in the holder with its extension.
fn electrum_copied(apart: bool, loaded: bool) -> Vec<[bool; 2]> {
    const WORDS: &str =
        "bitter grass shiver impose acquire brush forget axis eager alone wine silver";
    let with = TestView::device()
        .with_selftest_passed()
        .with_electrum_key(WORDS, PASSPHRASE);
    let without = TestView::device().with_selftest_passed();
    let mut round = Round::new(&with, &[1], true);
    let cx = with.ctx();
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    round.ask.base[1] = fp_text(fp);
    let seed = &mut round.ask.shape.seeds[1];
    (seed.name, seed.electrum) = (fp_text(fp), true);
    *round.ask.answers.pass[1].last_mut().expect("a vault") = !apart;
    if !loaded {
        let record = crate::save::key_record(KeyId::minted(0), fp, true, &[], &cx);
        let staged = Staged::Held(record.expect("a record"));
        let holder = round.holder;
        round.state.open.store.insert(holder, staged).expect("room");
    }
    let view = if loaded { &with } else { &without };
    assert!(round.copy(&view.ctx()).is_ok());
    round.keys_with(0, [field::KEY_ELECTRUM, field::KEY_EXTENSION])
}

/// Invariant: an Electrum seed whose extension the plan keeps with it goes into the added vault with Electrum's words and the extension, from the key loaded and from a vault that holds it.
/// Regression: only a BIP-39 passphrase was read as one, so the copy said the seed was kept only on paper while an open vault held it.
/// Owner: app
#[test]
fn an_electrum_seed_is_copied_with_the_extension_the_plan_keeps_with_it() {
    assert_eq!(electrum_copied(false, true), vec![[true, true]]);
    assert_eq!(electrum_copied(false, false), vec![[true, true]]);
}

/// Invariant: an Electrum seed whose extension the plan keeps apart goes into the added vault as its master seed alone, from the key loaded and from a vault that holds it with the extension.
/// Regression: the extension was copied from the vault that held it, against the plan.
/// Owner: app
#[test]
fn an_electrum_extension_kept_apart_is_not_copied() {
    assert_eq!(electrum_copied(true, true), vec![[false, false]]);
    assert_eq!(electrum_copied(true, false), vec![[false, false]]);
}

/// Invariant: a passphrase goes only into the added vault the plan keeps it in: another one given the same seed takes its words alone.
/// Regression: a passphrase in any vault of the plan was written into every vault that takes the seed, so whoever opens the second can spend alone.
/// Owner: app
#[test]
fn a_passphrase_goes_only_into_the_vault_the_plan_keeps_it_in() {
    let zebra = faraday_testkit::test_seeds()[1];
    let view = TestView::device()
        .with_selftest_passed()
        .with_key_under(zebra, PASSPHRASE);
    let mut round = Round::new(&view, &[1, 1], true);
    let vaults = [
        vec![What::Seed(0), What::Wallet],
        vec![What::SeedPassphrase(1)],
        vec![What::Seed(1)],
    ];
    let spot = |at, holds: Vec<What>| Spot {
        at,
        holds: holds.into_iter().map(|w| (w, Tag::Sealed)).collect(),
    };
    let sticks = (0..vaults.len()).map(|v| spot(At::Place(v), vec![What::VaultStick(v)]));
    round.ask.answers.places = vaults.len();
    round.ask.answers.map = Some(
        sticks
            .chain(
                vaults
                    .iter()
                    .enumerate()
                    .map(|(v, h)| spot(At::Vault(v), h.clone())),
            )
            .collect(),
    );
    assert!(round.copy(&view.ctx()).is_ok());
    assert_eq!(round.keys_with(0, [field::KEY_PASSPHRASE]), vec![[true]]);
    assert_eq!(round.keys_with(1, [field::KEY_PASSPHRASE]), vec![[false]]);
}

/// Invariant: a key this flow put into an added vault, which the plan no longer puts there, is taken out of it while another vault holds it too; where nothing else does the copy stops, names it and changes nothing.
/// Regression: what the flow said the vault held before it was not read, so its own record counted as the person's and the key stayed where the plan does not show it; and one that stayed was not said.
/// Owner: app
#[test]
fn a_key_the_flow_put_there_goes_when_the_plan_no_longer_does() {
    let view = TestView::device().with_selftest_passed();
    let mut round = Round::new(&view, &[0], false);
    round.holds(0, key(2, None));
    round.held_nothing_before(0);
    let stays = round.stays(0, 2);
    round.stops(&view.ctx(), &stays);
    let store = &mut round.state.open.store;
    store.insert(round.holder, key(2, None)).expect("room");
    assert!(round.copy(&view.ctx()).is_ok());
    assert_eq!(round.keys_with(0, [field::KEY]).len(), 1);
}

/// Invariant: of two added vaults that hold one key the plan no longer puts in either, the last copy is not deleted: with nothing else to hold it the copy stops, names it and changes neither vault, and with its key loaded it leaves both.
/// Regression: each was the other's second copy as the vaults were read, so both went and the key was in no place.
/// Owner: app
#[test]
fn the_last_copy_of_a_key_in_two_added_vaults_stays() {
    let bare = TestView::device().with_selftest_passed();
    let loaded = TestView::device()
        .with_selftest_passed()
        .with_key(faraday_testkit::test_seeds()[2]);
    let mut round = Round::new(&bare, &[0, 0], false);
    for n in [0, 1] {
        round.holds(n, key(2, None));
        round.held_nothing_before(n);
    }
    let stays = round.stays(1, 2);
    round.stops(&bare.ctx(), &stays);
    assert!(round.copy(&loaded.ctx()).is_ok());
    let left = |n| round.keys_with(n, [field::KEY]).len();
    assert_eq!((left(0), left(1)), (1, 1), "the plan's key in each");
}

/// Invariant: a key the plan no longer puts in an added vault is not taken out while the vault keeps a record of another wallet, though another vault holds the key too: the copy stops and says so.
/// Regression: the key was taken out though the other wallet's keys may come from it, and that wallet could no longer be signed for; then it stayed and nothing said it.
/// Owner: app
#[test]
fn a_key_stays_while_the_vault_keeps_another_wallet() {
    let view = TestView::device().with_selftest_passed();
    let mut round = Round::new(&view, &[0], false);
    round.holds(0, key(2, None));
    let other = faraday_testkit::kits().remove(1);
    let text = Record::new(kind::WALLET).with(field::WALLET, other.descriptor.as_bytes());
    round.holds(0, text);
    round.held_nothing_before(0);
    let store = &mut round.state.open.store;
    store.insert(round.holder, key(2, None)).expect("room");
    round.stops(&view.ctx(), &CopyStop::OtherWallet(1));
}

/// Invariant: after the copy every vault of the plan that keeps it says the plan as it is now, the vaults that held the keys included.
/// Regression: the vaults kept the plan from before the vault was added, so the next backup began from a plan without it.
/// Owner: app
#[test]
fn every_vaults_plan_says_the_answers_as_they_are_now() {
    let view = TestView::device().with_selftest_passed();
    let mut round = Round::new(&view, &[0], false);
    round.ask.answers.form = [false, true];
    let now = round.ask.answers.to_text();
    assert!(round.copy(&view.ctx()).is_ok());
    for v in [round.holder, round.added[0]] {
        let records = round.state.open.store.records(v);
        let says: Vec<_> = records
            .of(kind::PLAN)
            .map(|(_, r)| r.public_text(field::PLAN_ANSWERS))
            .collect();
        assert_eq!(says, vec![Some(now.as_str())]);
    }
}

/// Invariant: a vault that would take the copy but not the seal counts its plan is given at the lock leaves every vault as it was.
/// Regression: the copy was written and the lock could then not seal the vault, too full for its own plan.
/// Owner: app
#[test]
fn a_vault_with_no_room_for_the_seal_counts_leaves_every_vault_unchanged() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    // More in the added vault than the holder has, by more than the counts take.
    let round = |view: &TestView| {
        let mut round = Round::new(view, &[0], false);
        let note = Record::new(kind::NOTE).with(field::NOTE, &vec![b'x'; 4096]);
        round.holds(0, note);
        round
    };
    let mut free = round(&view);
    assert!(free.copy(&cx).is_ok());
    let store = &mut free.state.open.store;
    store.lower_limit(1);
    let filled = store.records(free.added[0]).counted(cx.compute);
    let mut full = round(&view);
    full.state
        .open
        .store
        .lower_limit(filled.expect("a count") + 16);
    let name = full.state.open.label_of(full.added[0]).expect("open");
    full.stops(&cx, &CopyStop::Vault(name, PutRefusal::NoRoom));
}

/// Invariant: two records of one seed for two added vaults are one question, naming what either would hold.
/// Regression: only the first was asked about, and what the second held beside it was written unasked.
/// Owner: app
#[test]
fn two_records_of_one_seed_are_asked_about_together() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut round = Round::new(&view, &[1, 2], true);
    // Seed 3 is seed 2's words under another passphrase; both are kept apart.
    let network = cx.view.session.keys().network();
    let other = key(1, Some("another"));
    let read = faraday_keys::vault::RecordView::of(&other);
    let (fp, _) = key_identity(cx.compute, network, read).expect("a key");
    let seed = &mut round.ask.shape.seeds[2];
    (seed.name, seed.passphrase) = (fp_text(fp), true);
    round.ask.base[2] = round.ask.base[1].clone();
    let set = faraday_vault::codex32::set_payload(&faraday_vault::codex32::SetFacts {
        threshold: 2,
        identifier: *b"name",
        length: 74,
        unknown: 2,
        strings: Vec::new(),
    });
    let child = faraday_vault::child::payload(&faraday_vault::child::ChildOf {
        parent: [1; 4],
        language: 0,
        words: 24,
        index: 0,
    });
    let holder = round.holder;
    for record in [
        key(1, Some(PASSPHRASE)).with(field::KEY_CODEX32, &set.expect("a set")),
        other.with(field::KEY_CHILD, &child.expect("a child")),
    ] {
        round.state.open.store.insert(holder, record).expect("room");
    }
    let answer = round.copy(&cx);
    let Err(CopyStop::Asks(asks)) = answer else {
        panic!("the copy asks first: {answer:?}")
    };
    let asked: Vec<_> = asks.into_iter().map(|a| a.fields).collect();
    assert_eq!(asked, vec![vec![field::KEY_CODEX32, field::KEY_CHILD]]);
}

/// Invariant: a seed whose name does not read as a key's fingerprint stops the copy as one no open vault holds.
/// Regression: the seed was passed over and the copy answered as done without it.
/// Owner: app
#[test]
fn a_seed_that_cannot_be_told_stops_the_copy() {
    let view = TestView::device().with_selftest_passed();
    let mut round = Round::new(&view, &[1], false);
    round.ask.shape.seeds[1].name = Text::of("Seed");
    round.stops(&view.ctx(), &CopyStop::OnPaper(1));
}

/// Invariant: an added vault the plan leaves out of keeping it is left with no plan of the wallet, in this key order or in another.
/// Regression: a plan in this key order stayed and was written again, while one in another order went.
/// Owner: app
#[test]
fn a_vault_left_out_of_keeping_the_plan_is_left_with_none() {
    let view = TestView::device().with_selftest_passed();
    for policy in [wallets().0, wallets().1] {
        let mut round = Round::new(&view, &[0], false);
        round.ask.answers.set_keeps_plan(1, false);
        let kept = plan(&policy, &round.ask.answers);
        round.holds(0, kept);
        assert!(round.copy(&view.ctx()).is_ok());
        let records = round.state.open.store.records(round.added[0]);
        assert_eq!(records.of(kind::PLAN).count(), 0);
    }
}

/// Invariant: a seed the plan moved from one vault to another after the lock is copied from the vault that still holds it, and leaves that one once the other has it.
/// Regression: only vaults whose contents had not changed were read, so the copy said the seed was kept only on paper while an open vault held it; or it stayed in both, and the first was never sealed for the backup.
/// Owner: app
#[test]
fn a_seed_moved_between_vaults_is_taken_from_the_one_that_holds_it() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut round = Round::new(&view, &[0], false);
    // Vault 1 gives its seed up: it is one of the round's too, all it holds put there by the backup.
    round.ask.vaults[0].added = true;
    round.ask.answers.vaults[0] = vec![false; 3];
    round.ask.before.push((round.ask.vaults[0].id, Vec::new()));
    assert!(round.copy(&cx).is_ok());
    let keys = |v| round.state.open.store.records(v).of(kind::KEY).count();
    assert_eq!((keys(round.holder), keys(round.added[0])), (0, 1));
}

/// Invariant: a vault of the round counts as changed though it already held everything the plan puts in it, so the lock writes its file.
/// Regression: a seed taken off a vault and put back before the copy left nothing to write: the lock sealed no file, and the flow came back to the same round without end.
/// Owner: app
#[test]
fn a_vault_that_lacked_nothing_is_still_sealed_again() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut round = Round::new(&view, &[0], false);
    assert!(round.copy(&cx).is_ok());
    let added = round.added[0];
    let changes = |round: &Round| {
        let each = round.state.open.each().iter();
        each.filter(|o| o.id == added).map(|o| o.changes).sum()
    };
    let before: usize = changes(&round);
    let records = round.state.open.store.records(added).len();
    assert!(round.copy(&cx).is_ok());
    assert_eq!(round.state.open.store.records(added).len(), records);
    assert!(changes(&round) > before);
}

impl Round {
    /// The added vault takes `holds` alone.
    fn takes(&mut self, holds: &[What]) {
        self.planned(&[&[What::Seed(0), What::Wallet], holds], &[]);
    }

    /// The plan puts each of `vaults` in its vault, and `paper` on the first place's paper.
    fn planned(&mut self, vaults: &[&[What]], paper: &[What]) {
        let spot = |at, holds: &[What]| Spot {
            at,
            holds: holds.iter().map(|w| (*w, Tag::Sealed)).collect(),
        };
        // A vault no stick keeps is out of the plan.
        let numbers = 0..vaults.len();
        let sticks = numbers.map(|v| spot(At::Stick(v, 0), &[What::VaultStick(v)]));
        let mut map = vec![spot(At::Place(0), paper)];
        map.extend(sticks);
        map.extend(
            vaults
                .iter()
                .enumerate()
                .map(|(v, h)| spot(At::Vault(v), h)),
        );
        self.ask.answers.map = Some(map);
    }

    /// Both vaults are the round's, everything in them put there by this backup: Vault 1 has seed 2
    /// with its passphrase beside what it is made with.
    fn seed_two_in_the_first(view: &TestView) -> Round {
        let mut round = Round::new(view, &[0], true);
        round.ask.vaults[0].added = true;
        for v in 0..2 {
            round.ask.before.push((round.ask.vaults[v].id, Vec::new()));
        }
        let store = &mut round.state.open.store;
        let stored = key(1, Some(PASSPHRASE));
        store.insert(round.holder, stored).expect("room");
        round
    }

    /// How many of the first vault's keys have no passphrase, and how many have one.
    fn first_vaults_keys(&self) -> (usize, usize) {
        let records = self.state.open.store.records(self.holder);
        let with =
            |(_, r): &(usize, faraday_keys::vault::RecordView<'_>)| r.has(field::KEY_PASSPHRASE);
        let (with, alone): (Vec<_>, Vec<_>) = records.of(kind::KEY).partition(with);
        (alone.len(), with.len())
    }

    fn count(&self, v: VaultId, kind: u8) -> usize {
        self.state.open.store.records(v).of(kind).count()
    }
}

/// Invariant: a passphrase the plan keeps alone in an added vault is taken from the vault whose key record stores it, with no key loaded.
/// Regression: the copy stopped at any passphrase kept alone, so a vault added for one could never be filled.
/// Owner: app
#[test]
fn a_passphrase_kept_alone_is_taken_from_the_record_that_stores_it() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut round = Round::new(&view, &[0], true);
    round.takes(&[What::PassphraseSealed(1)]);
    round.stops(&cx, &CopyStop::NotHere(Part::Passphrase(1)));
    let (holder, added) = (round.holder, round.added[0]);
    let stored = key(1, Some(PASSPHRASE));
    round.state.open.store.insert(holder, stored).expect("room");
    assert!(round.copy(&cx).is_ok());
    assert_eq!(round.count(added, kind::PASSPHRASE), 1);
    assert_eq!(round.count(added, kind::KEY), 0);
    // Pressed again, it is there.
    assert!(round.copy(&cx).is_ok());
    assert_eq!(round.count(added, kind::PASSPHRASE), 1);
}

/// Invariant: a share of the description goes into an added vault as the plan splits it now, and the flow is told its digest; the share of an older split goes once the new one is there.
/// Regression: the digests were those of the plan at the lock, so a vault that took the new share was never counted as sealed.
/// Owner: app
#[test]
fn a_share_goes_in_as_the_plan_splits_it_now() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut round = Round::new(&view, &[0], false);
    round.takes(&[What::Share(1)]);
    round.held_nothing_before(0);
    let added = round.added[0];
    let texts = |round: &Round| -> Vec<Text> {
        let records = round.state.open.store.records(added);
        let shares = records.of(kind::WALLET_SHARE);
        shares
            .filter_map(|(_, r)| r.public_text(field::SHARE).map(Text::of))
            .collect()
    };
    let mut seen = Vec::new();
    for omit in [0, 1] {
        round.ask.answers.omit = omit;
        let copied = round.copy(&cx).expect("a copy");
        let now = texts(&round);
        assert_eq!(now.len(), 1);
        let digest = faraday_kernel::vaults::share_digest(&now[0]);
        assert_eq!(copied.shares.get(1), Some(&Some(digest)));
        seen.push(now);
    }
    assert!(seen[0] != seen[1], "another split is another text");
}

/// Strings A and C of a set of threshold 2, named `name`.
const SET: [&str; 2] = [
    "MS12NAMEA320ZYXWVUTSRQPNMLKJHGFEDCAXRPP870HKKQRM",
    "MS12NAMECACDEFGHJKLMNPQRSTUVWXYZ023FTR2GDZMPY6PN",
];

/// Invariant: a codex32 string moved to an added vault goes in only while its key is loaded, which tells it is the plan's; until then nothing is changed and the copy says the key is wanted.
/// Regression: the string was copied by its name, and the lock after it refused the vault as holding a string that may be an older set's, without end.
/// Owner: app
#[test]
fn a_codex32_string_is_copied_only_where_it_is_known_to_be_the_plans() {
    let loaded = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&SET);
    let fp = loaded.ctx().view.session.keys().info(0).expect("a key");
    let fp = fp.fingerprint;
    let locked = TestView::device().with_selftest_passed();
    let j = |c| faraday_plan::codex32::index_of(c).expect("an index");
    let (a, c) = (j(b'a'), j(b'c'));
    let mut round = Round::new(&locked, &[0], false);
    round.ask.shape.seeds[0].name = fp_text(fp);
    round.ask.base[0] = fp_text(fp);
    round.ask.answers.codex32 = vec![faraday_plan::codex32::C32 {
        seed: 0,
        k: 2,
        length: 48,
        indices: vec![a, c],
        identifier: *b"name",
        unknown: 0,
    }];
    round.takes(&[What::codex32_share(0, c)]);
    let string = Record::new(kind::CODEX32_SHARE)
        .with(field::CODEX32_STRING, SET[1].to_lowercase().as_bytes())
        .with(field::CODEX32_KEY, &fp.0);
    let (holder, added) = (round.holder, round.added[0]);
    round.state.open.store.insert(holder, string).expect("room");
    let part = Part::String(0, c);
    round.stops(&locked.ctx(), &CopyStop::Unread(part, Unread::NoKey));
    assert!(round.copy(&loaded.ctx()).is_ok());
    assert_eq!(round.count(added, kind::CODEX32_SHARE), 1);
}

/// Invariant: an added vault that keeps a key only another vault of the plan is to hold stops the copy, and nothing is written.
/// Regression: the copy went through and the lock then refused the vault as the plan's, so the round came back without end.
/// Owner: app
#[test]
fn an_added_vault_that_holds_another_vaults_key_stops_the_copy() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut round = Round::new(&view, &[1], false);
    round.holds(0, key(0, None));
    round.holds(0, key(1, None));
    let name = round.state.open.label_of(round.added[0]).expect("open");
    round.stops(&cx, &CopyStop::Taken(name, Part::Seed(0)));
}

/// Invariant: Where no vault of the plan has the wallet's description or the plan any more, the copy takes the description from the wallet loaded and writes the plan as the backup keeps it.
/// Regression: The person loaded the wallet from a vault outside the plan, or by scan, and the copy still said no copy of its descriptor was here: only the files were read. With the description there, the copy left the plan out and said nothing, and each lock sent the backup back to fill the same vault.
/// Owner: app
#[test]
fn what_no_vault_has_comes_from_the_wallet_loaded_and_the_backup() {
    let bare = TestView::device()
        .with_selftest_passed()
        .with_key(faraday_testkit::test_seeds()[1]);
    let mut round = Round::new(&bare, &[1], false);
    round.ask.answers.wallet[wallet::VAULT] = true;
    let of = [kind::WALLET, kind::PLAN];
    for k in of {
        let records = round.state.open.store.records(round.holder);
        let at = records.of(k).map(|(at, _)| at).next().expect("a record");
        assert!(round.state.open.store.remove(round.holder, at));
    }
    round.stops(&bare.ctx(), &CopyStop::NoDescription);
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(faraday_testkit::test_seeds()[1])
        .with_loaded_wallet(faraday_testkit::kits()[0].clone());
    assert!(round.copy(&view.ctx()).is_ok());
    let kept = round.state.open.store.records(round.added[0]);
    assert_eq!(kept.of(kind::WALLET).count(), 1);
    let plans: Vec<_> = kept.of(kind::PLAN).collect();
    assert_eq!(plans.len(), 1);
    let written = plans[0].1.public_text(field::PLAN_ANSWERS);
    let its = round.ask.answers.to_text();
    assert!(written.is_some_and(|t| faraday_plan::text::same_plan(t, &its)));
}

/// Invariant: a passphrase the plan moved from the vault of its seed to another leaves the first with the words alone, with no key loaded: whoever has that vault cannot spend.
/// Regression: the record with both stayed, as no other vault held the two together, the copy answered as done, and the vault was sealed and written with the passphrase beside its words.
/// Owner: app
#[test]
fn a_passphrase_moved_to_another_vault_leaves_its_words_alone() {
    let view = TestView::device().with_selftest_passed();
    let mut round = Round::seed_two_in_the_first(&view);
    let first = [What::Seed(0), What::Seed(1), What::Wallet];
    round.planned(&[&first, &[What::PassphraseSealed(1)]], &[]);
    assert!(round.copy(&view.ctx()).is_ok());
    assert_eq!(round.first_vaults_keys(), (2, 0));
    assert_eq!(round.count(round.added[0], kind::PASSPHRASE), 1);
}

/// Invariant: a passphrase taken off the one vault that has it leaves its words alone there where it was typed back from its paper before the lock; where no paper has it, or one nobody checked, the copy stops, names it and changes nothing.
/// Regression: the vault kept the passphrase beside its words, unnamed, though the plan drew it as words alone.
/// Owner: app
#[test]
fn a_passphrase_taken_off_its_vault_is_on_paper_or_named() {
    let view = TestView::device().with_selftest_passed();
    let mut round = Round::seed_two_in_the_first(&view);
    let first = [What::Seed(0), What::Seed(1), What::Wallet];
    round.planned(&[&first, &[What::Seed(0)]], &[]);
    let label = round.state.open.label_of(round.holder).expect("open");
    let stays = CopyStop::Stays(label, Stays::WithWords(1));
    round.stops(&view.ctx(), &stays);
    // A paper nobody typed it back from is no place.
    round.planned(&[&first, &[What::Seed(0)]], &[What::Passphrase(1)]);
    round.stops(&view.ctx(), &stays);
    round.ask.phrased = vec![1];
    assert!(round.copy(&view.ctx()).is_ok());
    assert_eq!(round.first_vaults_keys(), (2, 0));
}

/// Invariant: a seed taken off a vault whose other vault is locked stops the copy, which names it and changes nothing; one no vault of the plan has any more does too.
/// Regression: the seed stayed, as nothing open showed it held elsewhere, and the vault was sealed and written with it, nothing saying so.
/// Owner: app
#[test]
fn a_seed_that_stays_for_a_locked_vault_is_named() {
    let view = TestView::device().with_selftest_passed();
    let mut round = Round::seed_two_in_the_first(&view);
    round.ask.vaults[1].added = false;
    let first = [What::Seed(0), What::Wallet];
    round.planned(&[&first, &[What::SeedPassphrase(1)]], &[]);
    let stored = key(1, Some(PASSPHRASE));
    round.holds(0, stored);
    let label = round.state.open.label_of(round.holder).expect("open");
    let locked = round.added.pop().expect("the other vault");
    round.state.open.store.close(locked);
    let taken = CopyStop::Taken(label.clone(), Part::Seed(1));
    round.stops(&view.ctx(), &taken);
    round.planned(&[&first, &[What::Seed(0)]], &[]);
    let name = Name::key(&round.ask.shape.seeds[1].name, true);
    round.stops(&view.ctx(), &CopyStop::Stays(label, Stays::Record(name)));
}

/// The strings of another set "name" of threshold 2, at A, C, D and E.
fn another_set() -> Vec<String> {
    let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
    keys.add_seed(test_compute(), &[5; 16], "").expect("a key");
    let mut bytes = vec![1; faraday_bip::codex32::symbols_for(16)];
    let at = |x: u8| faraday_plan::codex32::index_of(x).and_then(|n| u8::try_from(n).ok());
    bytes.extend(b"name".iter().filter_map(|&x| at(x)));
    let shares = keys.codex32_shares(0, 2, 4, &bytes, faraday_keys::Reveal::PaperForm);
    let shares = shares.expect("shares");
    shares.iter().map(|s| s.as_str().to_lowercase()).collect()
}

/// The one of [`another_set`] at C.
fn another_string_c() -> String {
    let c = another_set()
        .into_iter()
        .find(|s| s.starts_with("ms12namec"));
    c.expect("the string at C")
}

impl Round {
    /// Seed 1 is the key `fp` in the strings A and C of set "name", and the added vault takes C alone.
    fn takes_string_c(&mut self, fp: Fingerprint) -> Part {
        let j = |c| faraday_plan::codex32::index_of(c).expect("an index");
        let (a, c) = (j(b'a'), j(b'c'));
        self.ask.shape.seeds[0].name = fp_text(fp);
        self.ask.base[0] = fp_text(fp);
        self.ask.answers.codex32 = vec![faraday_plan::codex32::C32 {
            seed: 0,
            k: 2,
            length: 48,
            indices: vec![a, c],
            identifier: *b"name",
            unknown: 0,
        }];
        self.takes(&[What::codex32_share(0, c)]);
        Part::String(0, c)
    }
}

/// Invariant: an added vault that holds another codex32 string under the name of the plan's stops the copy, which names it and changes nothing: neither is taken out, and none is put beside it.
/// Regression: the key was loaded from the papers of an older set of that name, and the copy deleted the plan's string from its vault for the old one, asking nobody.
/// Owner: app
#[test]
fn a_string_is_never_replaced_by_the_copy() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&SET);
    let cx = view.ctx();
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let mut round = Round::new(&view, &[0], false);
    let part = round.takes_string_c(fp);
    let other = another_string_c();
    round.holds(
        0,
        Record::new(kind::CODEX32_SHARE)
            .with(field::CODEX32_STRING, other.as_bytes())
            .with(field::CODEX32_KEY, &fp.0),
    );
    round.held_nothing_before(0);
    let label = round.state.open.label_of(round.added[0]).expect("open");
    round.stops(&cx, &CopyStop::Another(label, part));
}

/// Invariant: where the key loaded holds another codex32 string than an open vault of the plan under the name the plan asks for, the copy stops, names that vault and changes nothing.
/// Regression: the key was loaded from the papers of an older set of that name, and the copy put the old string into the added vault as the plan's, though the plan's own was in the vault it moved from.
/// Owner: app
#[test]
fn a_string_of_an_older_set_is_not_copied_for_the_plans() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&SET);
    let cx = view.ctx();
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let mut round = Round::new(&view, &[0], false);
    let part = round.takes_string_c(fp);
    let string = Record::new(kind::CODEX32_SHARE)
        .with(field::CODEX32_STRING, another_string_c().as_bytes())
        .with(field::CODEX32_KEY, &fp.0);
    let holder = round.holder;
    round.state.open.store.insert(holder, string).expect("room");
    let label = round.state.open.label_of(holder).expect("open");
    round.stops(&cx, &CopyStop::Another(label, part));
}

/// Invariant: where the key loaded says that the codex32 string this backup put in a vault of the plan is another, the copy stops and names that vault, though the vault to be filled holds one like the key's; a string of that name the vault held before the backup stops nothing.
/// Regression: the key was loaded from older papers and the vault to be filled had kept an old set's string, so that one counted as the plan's: the copy went through and the backup was written with a string that does not go with the others.
/// Owner: app
#[test]
fn a_key_of_older_papers_is_told_by_the_string_the_backup_put_there() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&SET);
    let cx = view.ctx();
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let string = |text: &str| {
        Record::new(kind::CODEX32_SHARE)
            .with(field::CODEX32_STRING, text.to_lowercase().as_bytes())
            .with(field::CODEX32_KEY, &fp.0)
    };
    for before in [false, true] {
        let mut round = Round::new(&view, &[0], false);
        let part = round.takes_string_c(fp);
        let holder = round.holder;
        let store = &mut round.state.open.store;
        store
            .insert(holder, string(&another_string_c()))
            .expect("room");
        round.holds(0, string(SET[1]));
        let named = Name::string(&fp_text(fp), 2, *b"name", b'c').to_text();
        let names = if before { vec![named] } else { Vec::new() };
        round.ask.before.push((round.ask.vaults[0].id, names));
        if before {
            assert!(round.copy(&cx).is_ok());
        } else {
            let label = round.state.open.label_of(holder).expect("open");
            round.stops(&cx, &CopyStop::Another(label, part));
        }
    }
}

/// Invariant: a codex32 string an added vault takes comes from the key loaded where no open vault has it.
/// Regression: only the vaults were read, so the string was said not to be here though its key held it.
/// Owner: app
#[test]
fn a_string_comes_from_the_key_loaded() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&SET);
    let cx = view.ctx();
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let mut round = Round::new(&view, &[0], false);
    let _ = round.takes_string_c(fp);
    assert!(round.copy(&cx).is_ok());
    let records = round.state.open.store.records(round.added[0]);
    let indices: Vec<_> = records
        .of(kind::CODEX32_SHARE)
        .filter_map(|(_, r)| faraday_keys::vault::codex32_share_header(r))
        .map(|(_, _, index)| index.to_ascii_lowercase())
        .collect();
    assert_eq!(indices, vec![b'c']);
}

impl Round {
    /// The first vault's records of `kind` are gone.
    fn forgets(&mut self, kind: u8) {
        let store = &mut self.state.open.store;
        let all: Vec<usize> = store.records(self.holder).of(kind).map(|x| x.0).collect();
        for at in all.into_iter().rev() {
            assert!(store.remove(self.holder, at));
        }
    }
}

/// Invariant: a description read from Files goes into the added vault only where it is this wallet's: another wallet's is passed over, alone or before the right one.
/// Regression: nothing tried a file of another wallet, so a copy that took the first description read would have written that one as this wallet's.
/// Owner: app
#[test]
fn a_description_from_files_is_this_wallets_own() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_key(faraday_testkit::test_seeds()[1]);
    let cx = view.ctx();
    let mut round = Round::new(&view, &[1], false);
    for kind in [kind::WALLET, kind::PLAN] {
        round.forgets(kind);
    }
    let other = Text::of(&faraday_testkit::kits().remove(1).descriptor);
    round.ask.descriptions = vec![other.clone()];
    round.stops(&cx, &CopyStop::NoDescription);
    let ours = wallets().0.to_descriptor_checksummed();
    round.ask.descriptions = vec![other, ours.clone()];
    assert!(round.copy(&cx).is_ok());
    let records = round.state.open.store.records(round.added[0]);
    let texts: Vec<_> = records
        .of(kind::WALLET)
        .filter_map(|(_, r)| r.public_text(field::WALLET).map(Text::of))
        .collect();
    assert_eq!(texts, vec![ours]);
}

/// Invariant: a vault that is only to keep the plan, which no open vault has, stops the copy with that, not with a description nobody put there.
/// Regression: the copy said that no copy of the descriptor was here to put in, though the plan put none in the vault.
/// Owner: app
#[test]
fn a_plan_that_cannot_be_written_is_named_as_the_plan() {
    let view = TestView::device().with_selftest_passed();
    let mut round = Round::new(&view, &[0], false);
    for kind in [kind::WALLET, kind::PLAN] {
        round.forgets(kind);
    }
    round.takes(&[What::Seed(0)]);
    let label = round.state.open.label_of(round.added[0]).expect("open");
    round.stops(&view.ctx(), &CopyStop::NoPlan(label));
}

/// Invariant: where the plan is written from what the backup keeps, an added vault that keeps the wallet's shares for its keys in another order still refuses the copy.
/// Regression: that refusal was looked for only beside a plan some vault had, so the shares were dropped where none had one.
/// Owner: app
#[test]
fn shares_for_another_key_order_refuse_a_plan_made_anew() {
    let view = TestView::device().with_selftest_passed();
    let mut round = Round::new(&view, &[0], false);
    round.forgets(kind::PLAN);
    round.holds_other_shares(0);
    let name = round.state.open.label_of(round.added[0]).expect("open");
    round.stops(&view.ctx(), &CopyStop::OtherOrder(name));
}

/// Invariant: a passphrase kept alone that is known not to be its key's is not copied for it: the one the key was loaded with goes in.
/// Regression: the record was taken by its name, so a vault that was to give the seed its passphrase back held one that opens another wallet.
/// Owner: app
#[test]
fn a_lone_passphrase_that_is_not_its_keys_is_not_copied() {
    let zebra = faraday_testkit::test_seeds()[1];
    let view = TestView::device()
        .with_selftest_passed()
        .with_key_under(zebra, PASSPHRASE);
    let cx = view.ctx();
    let keys = cx.view.session.keys();
    let fp = keys.info(0).expect("a key").fingerprint;
    let mut round = Round::new(&view, &[0], true);
    round.takes(&[What::PassphraseSealed(1)]);
    let wrong = Record::new(kind::PASSPHRASE)
        .with(field::PASSPHRASE, b"another")
        .with(field::PASSPHRASE_KEY, &fp.0);
    let holder = round.holder;
    round.state.open.store.insert(holder, wrong).expect("room");
    assert!(round.copy(&cx).is_ok());
    let store = &round.state.open.store;
    let right: Vec<bool> = store
        .records(round.added[0])
        .of(kind::PASSPHRASE)
        .map(|(_, r)| store.passphrase_record_is(r, keys, 0))
        .collect();
    assert_eq!(right, vec![true]);
}

/// Invariant: a codex32 string the plan moved from one vault to another is in the second after the copy and no more in the first.
/// Regression: the string stayed in both, as nothing beside the first vault held it before the copy, so whoever opens the first has a share the plan does not show there.
/// Owner: app
#[test]
fn a_string_moved_to_another_vault_leaves_the_first() {
    // Loaded from D and E the key makes A beside them: only the two vaults ever hold C.
    let from: Vec<&'static str> = another_set()
        .into_iter()
        .filter(|s| s.starts_with("ms12named") || s.starts_with("ms12namee"))
        .map(|s| &*s.leak())
        .collect();
    let view = TestView::device()
        .with_selftest_passed()
        .with_codex32_key(&from);
    let cx = view.ctx();
    assert!(!cx.view.session.keys().holds_codex32(0, b'c'));
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let mut round = Round::new(&view, &[0], false);
    let _ = round.takes_string_c(fp);
    round.ask.vaults[0].added = true;
    round.ask.before.push((round.ask.vaults[0].id, Vec::new()));
    let string = Record::new(kind::CODEX32_SHARE)
        .with(field::CODEX32_STRING, another_string_c().as_bytes())
        .with(field::CODEX32_KEY, &fp.0);
    let holder = round.holder;
    round.state.open.store.insert(holder, string).expect("room");
    // Seed 1 is in strings: the first vault keeps the wallet alone.
    round.forgets(kind::KEY);
    round.planned(
        &[
            &[What::Wallet],
            &[What::codex32_share(0, usize::from(c_index()))],
        ],
        &[],
    );
    assert!(round.copy(&cx).is_ok());
    let strings = |v| round.count(v, kind::CODEX32_SHARE);
    assert_eq!((strings(holder), strings(round.added[0])), (0, 1));
}

/// The place of the string C in a set.
fn c_index() -> u8 {
    let at = faraday_plan::codex32::index_of(b'c');
    at.and_then(|n| u8::try_from(n).ok()).expect("an index")
}
