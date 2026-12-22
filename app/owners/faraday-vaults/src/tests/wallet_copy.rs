//! A wallet's **Copy the key** (`docs/BACKUP-FLOW.md` §15.8): what the vaults added after the lock
//! take from the one that holds the wallet's keys, in one action or not at all.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::vaults::{
    self, Change, CopyStop, CopyVault, PutRefusal, WalletCopied, WalletCopy,
};
use faraday_kernel::{AnyChange, ChangeId, Ctx, Done, Feature};
use faraday_keys::fp_text;
use faraday_keys::vault::{VaultId, key_identity};
use faraday_plan::{Answers, Seed, Shape, seeds, wallet};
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
            name: Text::of("Savings"),
            vaults,
            shape,
            answers,
            base,
            before: Vec::new(),
            asked: Vec::new(),
            description: None,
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

    /// Copy the key given to the vault owner, and what it answers.
    fn copy(&mut self, cx: &Ctx<'_>) -> Result<WalletCopied, CopyStop> {
        let ask = WalletCopy {
            checksum: self.ask.checksum.clone(),
            id: self.ask.id,
            name: self.ask.name.clone(),
            vaults: self.ask.vaults.clone(),
            shape: self.ask.shape.clone(),
            answers: self.ask.answers.clone(),
            base: self.ask.base.clone(),
            before: self.ask.before.clone(),
            asked: self.ask.asked.clone(),
            description: self.ask.description.clone(),
        };
        let id = ChangeId {
            generation: 0,
            n: 1,
        };
        let change = AnyChange::Vaults(Change::WalletCopy(Box::new(ask)));
        let mut fx = seen(Vaults::update(&mut self.state, Msg::Given(id, change), cx));
        let Some((_, Done::Vaults(vaults::Done::WalletCopy(answer)))) = fx.dones.drain(..).next()
        else {
            panic!("a copy is answered once")
        };
        answer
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
    let stale = plan(&wallets().1, &round.ask.answers);
    round.holds(0, stale);
    assert!(round.copy(&cx).is_ok());
    let plans = |v: VaultId| -> Vec<Vec<Vec<u8>>> {
        let records = round.state.open.store.records(v);
        records
            .of(kind::PLAN)
            .map(|(_, r)| {
                [field::PLAN_WALLET, field::PLAN_HOLDS, field::PLAN_NOTE]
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

/// Invariant: a key of the wallet an added vault held before the copy stays in it, though the plan does not put it there.
/// Regression: taking out what the plan no longer keeps in a vault takes a key the person put there themselves.
/// Owner: app
#[test]
fn a_key_an_added_vault_held_before_the_copy_stays() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut round = Round::new(&view, &[0], false);
    round.holds(0, key(2, None));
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
