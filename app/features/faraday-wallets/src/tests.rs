//! The Wallets feature's rules: what vouches for each key of a wallet of several keys, the
//! person's ticks, a name typed, the chart's fields, what a card offers, and what a lock leaves.

use faraday_app_test::{Seen, TestView, changed, seen, test_compute};
use faraday_bip::bitcoin::bip32::{ChainCode, DerivationPath, Xpub};
use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::PassCheck;
use faraday_kernel::shared::{AnyChange, Changed, Done, session};
use faraday_kernel::vaults::{self, KeepTicks, KeptPlan, VaultKeys};
use faraday_kernel::{AtLock, Carried, Clock, Ctx, Feature, KeyId, Notice, WalletId, route};
use faraday_keys::vault::OpenVaults;
use faraday_organisms::Offered;
use faraday_organisms::chart::{ChartModel, NodeModel, WalletCardModel};
use faraday_organisms::content::{Block, Organism};
use faraday_plan::{At, KeyForm, Medium, Piece, What, Writing};
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_strings::EN;
use faraday_templates::menu_page::Body;
use faraday_testkit::{TestWallet, kits, savings, test_seeds};
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{self, field, kind};
use std::rc::Rc;

use crate::chart::{self, Field, NoteChange};
use crate::keycheck::{Count, KeyCheck, Mark};
use crate::{Act, Msg, Out, Press, State, Wallets, Ways};

mod backup_row;
mod hand_tick;
mod node_sheet;
mod receive;
mod vault_keys;

/// The first wallet of a [`TestView`].
fn id() -> WalletId {
    WalletId::minted(0)
}

fn policy(text: &str) -> WalletPolicy {
    let body = text.split('#').next().unwrap_or(text);
    WalletPolicy::parse_any(test_compute(), body).expect("a test wallet")
}

fn savings_policy() -> WalletPolicy {
    policy(&savings())
}

/// The three keys of the Savings wallet, as its descriptor writes them.
fn savings_keys() -> Vec<String> {
    let text = savings();
    let body = text.split('#').next().unwrap_or_default();
    body.strip_prefix("wsh(sortedmulti(2,")
        .and_then(|b| b.strip_suffix("))"))
        .expect("the savings descriptor")
        .split(',')
        .map(str::to_owned)
        .collect()
}

/// The Savings wallet's keys written in another order, as a register sheet that listed them so
/// would ask about them: its third, its first, its second.
fn savings_reordered() -> WalletPolicy {
    let k = savings_keys();
    policy(&format!("wsh(sortedmulti(2,{},{},{}))", k[2], k[0], k[1]))
}

/// A wallet that has none of the Savings wallet's keys.
fn other_policy() -> WalletPolicy {
    policy(&kits()[5].descriptor)
}

/// A test wallet of this descriptor.
fn wallet_of(descriptor: &str) -> TestWallet {
    TestWallet {
        descriptor: descriptor.to_owned(),
        ..kits()[0].clone()
    }
}

/// Practice's session with the keys of these test seeds.
fn demo_with(seeds: &[usize]) -> TestView {
    seeds
        .iter()
        .fold(TestView::demo(), |v, n| v.with_key(test_seeds()[*n]))
}

/// As [`demo_with`], with the Savings wallet, whose key `n` is test seed `n`'s.
fn savings_with(seeds: &[usize]) -> TestView {
    demo_with(seeds).with_loaded_wallet(kits()[0].clone())
}

fn seed_fp(view: &TestView, n: usize) -> Fingerprint {
    let cx = view.ctx();
    let key = cx.view.session.keys().all().nth(n);
    key.expect("a loaded key").fingerprint
}

fn send(state: &mut State, cx: &Ctx<'_>, msg: Msg) -> Seen<Msg, Out> {
    seen(route::<Wallets>(state, msg, cx))
}

fn press(state: &mut State, cx: &Ctx<'_>, p: Press) -> Seen<Msg, Out> {
    send(state, cx, Msg::Press(p))
}

fn key(state: &mut State, cx: &Ctx<'_>, k: Key) -> Seen<Msg, Out> {
    send(state, cx, Msg::Key(k))
}

fn typed(state: &mut State, cx: &Ctx<'_>, text: &str) {
    for c in text.chars() {
        let _ = key(state, cx, Key::Char(c));
    }
}

fn notice(state: &mut State, cx: &Ctx<'_>, what: session::Changed) -> Seen<Msg, Out> {
    let what = Changed::Session(what);
    seen(Wallets::notice(state, &Notice::Shared(&what), cx))
}

/// The feature's state once the wallets of the session came.
fn came(cx: &Ctx<'_>) -> State {
    let mut state = Wallets::start(&mut Carried::empty(), cx).0;
    for w in cx.view.session.wallets() {
        let _ = notice(&mut state, cx, session::Changed::WalletCame(w.id));
    }
    state
}

/// What each key of wallet `id` is known by.
fn known(state: &State, id: WalletId) -> Vec<KeyCheck> {
    state.rows(id).iter().map(|r| r.mark.state()).collect()
}

/// The keys of wallet `id` the person ticked.
fn ticks_of(state: &State, id: WalletId) -> Vec<bool> {
    let known = known(state, id);
    known.iter().map(|k| *k == KeyCheck::Checked).collect()
}

/// What `read` finds on the card of the wallet shown, with every flow it opens built.
fn on_the_card<R>(
    state: &State,
    cx: &Ctx<'_>,
    read: impl FnOnce(&WalletCardModel<'_, Press>, &ChartModel<'_, Press>, &[Block<'_, Press>]) -> R,
) -> R {
    let every = Ways {
        create: true,
        restore: true,
        spend_backup: true,
        add_key: true,
        new_key: true,
        backup: true,
        check_address: true,
        sign_message: true,
        explore: true,
        spend: true,
    };
    faraday_app_test::with_show(|show| {
        let page = crate::page(state, crate::Page::Wallets, every, &cx.view, show);
        let Body::Block(content) = &page.page.sections()[0].body else {
            panic!("the card is a block");
        };
        let mut card = None;
        let mut chart = None;
        for block in &content.0 {
            match block {
                Block::Part(Organism::WalletCard(c)) => card = Some(c),
                Block::Part(Organism::Chart(c)) => chart = Some(c),
                _ => {}
            }
        }
        read(card.expect("a card"), chart.expect("its chart"), &content.0)
    })
}

/// The presses offered on the lines of a chart's node.
fn offered(node: &NodeModel<'_, Press>) -> Vec<Press> {
    let lines = node.lines.iter();
    lines
        .filter_map(|l| match &l.press {
            Some(Offered::Yes(p)) => Some(p.clone()),
            _ => None,
        })
        .collect()
}

/// Invariant: A key is Yours only where a loaded key gives that extended key at its path, and the count line says how many keys are not checked; the person's tick of an unchecked key makes it Checked, and the line is green only once none is unchecked.
/// Regression: The line reads "every key checked" with a key still unchecked, or a tick on a key a loaded key gives changes what it shows.
/// Owner: app
#[test]
fn a_loaded_key_is_yours_and_ticks_count_the_rest() {
    use KeyCheck::{Checked, Unchecked, Yours};
    let view = savings_with(&[0]);
    let cx = view.ctx();
    let mut state = came(&cx);
    assert_eq!(known(&state, id()), [Yours, Unchecked, Unchecked]);
    assert_eq!(state.count(id()), Count::Unchecked(2));
    // Key 0 is a loaded key's, not the person's to tick; there is no key 7.
    for (key, after, count) in [
        (1, [Yours, Checked, Unchecked], Count::Unchecked(1)),
        (2, [Yours, Checked, Checked], Count::All),
        (0, [Yours, Checked, Checked], Count::All),
        (7, [Yours, Checked, Checked], Count::All),
        (1, [Yours, Unchecked, Checked], Count::Unchecked(1)),
    ] {
        let _ = press(&mut state, &cx, Press::Tick { wallet: id(), key });
        assert_eq!(known(&state, id()), after, "after key {key}");
        assert_eq!(state.count(id()), count, "after key {key}");
    }
}

/// The Savings wallet with its first key's extended key replaced by `other`, and seed 0 loaded.
fn savings_whose_first_key_is(other: &Xpub) -> TestView {
    let first = savings_policy().keys()[0].xpub().to_string();
    let text = savings();
    let body = text.split('#').next().unwrap_or_default();
    demo_with(&[0]).with_loaded_wallet(wallet_of(&body.replace(&first, &other.to_string())))
}

/// Invariant: A key under a loaded key's fingerprint that is not what that key gives at its path is Wrong: it cannot be ticked and the line is not green.
/// Regression: A wallet naming this device's fingerprint with another seed's key at that path reads Yours or can be ticked into an "every key checked" line.
/// Owner: app
#[test]
fn a_key_that_is_not_what_the_loaded_key_gives_is_wrong() {
    let other: DerivationPath = "m/48'/1'/0'/1'".parse().expect("a path");
    let loaded = demo_with(&[0]);
    let elsewhere = loaded.ctx().view.session.keys();
    let elsewhere = elsewhere.xpub_at(test_compute(), 0, &other);
    let view = savings_whose_first_key_is(&elsewhere.expect("a loaded key gives it"));
    let cx = view.ctx();
    let mut state = came(&cx);
    let Mark::Wrong { fingerprint, path } = &state.rows(id())[0].mark else {
        panic!("a key not the loaded key's reads Wrong");
    };
    assert_eq!(*fingerprint, seed_fp(&view, 0));
    assert_eq!(path.to_string(), "48'/1'/0'/2'");
    for key in 0..3 {
        let _ = press(&mut state, &cx, Press::Tick { wallet: id(), key });
    }
    use KeyCheck::{Checked, Wrong};
    assert_eq!(known(&state, id()), [Wrong, Checked, Checked]);
    // Every other key checked, and still no green line.
    assert_eq!(state.count(id()), Count::NoLine);
}

/// Invariant: A key whose public key is the loaded key's at its path but whose chain code is not is Wrong, never Yours.
/// Regression: A cosigner's key is judged by its public key alone, so a key with another chain code reads Yours and signs for addresses the device does not derive.
/// Owner: app
#[test]
fn a_key_with_only_another_chain_code_is_wrong() {
    let given = *savings_policy().keys()[0].xpub();
    let state = came(&savings_whose_first_key_is(&given).ctx());
    assert_eq!(known(&state, id())[0], KeyCheck::Yours);
    let other = Xpub {
        chain_code: ChainCode::from([7u8; 32]),
        ..given
    };
    let state = came(&savings_whose_first_key_is(&other).ctx());
    assert_eq!(known(&state, id())[0], KeyCheck::Wrong);
}

/// Invariant: A key at a single-key account's path (three steps, the first hardened 44, 49, 84 or 86) is marked as the person's single-key account; a key at a multisig path is not.
/// Regression: A BIP-48 multisig key is worded as a single-key account, or the other way round.
/// Owner: app
#[test]
fn a_key_at_a_single_key_accounts_path_is_marked_so() {
    let keys = demo_with(&[0, 1]);
    let path: DerivationPath = "m/84'/1'/0'".parse().expect("a path");
    let line = |n: usize| {
        let x = keys
            .ctx()
            .view
            .session
            .keys()
            .xpub_at(test_compute(), n, &path);
        let fp = seed_fp(&keys, n);
        format!("[{fp}/84'/1'/0']{}/<0;1>/*", x.expect("a key"))
    };
    let single = format!("wsh(sortedmulti(1,{},{}))", line(0), line(1));
    for (descriptor, single) in [(single, true), (savings(), false)] {
        let view = demo_with(&[0]).with_loaded_wallet(wallet_of(&descriptor));
        let state = came(&view.ctx());
        assert_eq!(state.rows(id())[0].mark, Mark::Yours { single });
    }
}

/// Invariant: A seed loaded later makes its key Yours and the ticks stay; a key removed puts it back to not checked with the ticks still there.
/// Regression: Loading a seed wipes the person's ticks, or a removed key still reads Yours, so the wallet is said to sign with a key that is gone.
/// Owner: app
#[test]
fn a_seed_loaded_later_makes_its_key_yours_and_the_ticks_stay() {
    use KeyCheck::{Checked, Unchecked, Yours};
    let (without, with) = (savings_with(&[]), savings_with(&[0]));
    let mut state = came(&without.ctx());
    let _ = press(
        &mut state,
        &without.ctx(),
        Press::Tick {
            wallet: id(),
            key: 1,
        },
    );
    let loaded = session::Changed::KeyCame(KeyId::minted(0));
    let _ = notice(&mut state, &with.ctx(), loaded);
    assert_eq!(known(&state, id()), [Yours, Checked, Unchecked]);
    let gone = session::Changed::KeyGone(KeyId::minted(0));
    let _ = notice(&mut state, &without.ctx(), gone);
    assert_eq!(known(&state, id()), [Unchecked, Checked, Unchecked]);
}

/// A session that holds these wallets and no key: one whose first wallet left keeps the second
/// under its own id, which a [`TestView`] numbers anew.
struct Rest {
    keys: faraday_keys::Keys,
    wallets: Vec<session::WalletView>,
}

impl session::Read for Rest {
    fn keys(&self) -> &faraday_keys::Keys {
        &self.keys
    }
    fn key(&self, _id: KeyId) -> Option<session::KeyView<'_>> {
        None
    }
    fn wallets(&self) -> &[session::WalletView] {
        &self.wallets
    }
    fn wallet(&self, id: WalletId) -> Option<&session::WalletView> {
        self.wallets.iter().find(|w| w.id == id)
    }
    fn waiting(&self) -> &[session::WaitingItem] {
        &[]
    }
    fn inbox(&self) -> &[session::FileView] {
        &[]
    }
    fn outbox(&self) -> &[session::FileView] {
        &[]
    }
    fn seeded(&self) -> bool {
        false
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
}

/// Invariant: A tick is for a wallet by its id: one drawn before its wallet was taken out is refused and changes no wallet, the one that took its place included.
/// Regression: A tick drawn on a wallet's place before it was removed toggles a key of the wallet that took its place (main c239c5105, 68a0eff42, 6ccc7839b).
/// Owner: app
#[test]
fn a_tick_for_a_wallet_that_left_changes_no_wallet() {
    let view = savings_with(&[]).with_loaded_wallet(kits()[0].clone());
    let mut cx = view.ctx();
    let mut state = came(&cx);
    let second = &cx.view.session.wallets()[1];
    let next = session::WalletView {
        id: second.id,
        name: second.name.clone(),
        policy: second.policy.clone(),
        source: session::WalletSource::Made,
        checked: false,
        network: second.network,
        ticks: Vec::new(),
    };
    let (left, stays) = (id(), next.id);
    let rest = Rest {
        keys: faraday_keys::Keys::on(faraday_bip::keys::Network::Testnet, true),
        wallets: vec![next],
    };
    cx.view.session = &rest;
    let _ = notice(&mut state, &cx, session::Changed::WalletGone(left));
    let tick = |wallet| Press::Tick { wallet, key: 1 };
    let fx = press(&mut state, &cx, tick(left));
    assert!(!fx.refused.is_empty() && fx.changes.is_empty());
    assert_eq!(ticks_of(&state, stays), [false; 3]);
    let _ = press(&mut state, &cx, tick(stays));
    assert_eq!(ticks_of(&state, stays), [false, true, false]);
}

/// Something the person made or typed that a lock loses, and whether it is a typed secret.
type Made = (&'static str, bool, fn(&mut State, &Ctx<'_>));

/// Invariant: A tick, a name half typed, an open chart field and a passphrase typed in one are each, alone, something a lock loses, the passphrase alone as a typed secret; after the lock nothing of them is held or shown.
/// Regression: One of them is not counted, so a lock goes unasked and loses it, or a passphrase typed before a lock is still there for the next person.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_held() {
    let made: [Made; 4] = [
        ("a tick", false, |state, cx| {
            let _ = press(
                state,
                cx,
                Press::Tick {
                    wallet: id(),
                    key: 1,
                },
            );
        }),
        ("a name", false, |state, cx| {
            let _ = press(state, cx, Press::Rename(id()));
        }),
        ("a chart's field", false, |state, cx| {
            open_holder(state, cx, FP)
        }),
        ("a passphrase", true, |state, cx| {
            open_pass(state, cx);
            typed(state, cx, "faraday");
        }),
    ];
    let view = savings_with(&[]);
    let cx = view.ctx();
    for (what, secret, make) in made {
        let mut state = came(&cx);
        assert!(!state.holds().any());
        make(&mut state, &cx);
        let held = state.holds();
        assert!(held.any() && !held.kept, "{what} is held");
        assert_eq!(held.typed, secret, "{what}");
        state.at_lock();
        assert!(!state.holds().any(), "{what} is gone");
        assert!(state.rows(id()).is_empty());
        assert!(state.renaming().is_none() && state.chart().is_none());
    }
}

fn xor_part(seed: usize, part: usize) -> What {
    What::Written(faraday_plan::Written {
        form: KeyForm::Xor,
        seed,
        piece: Piece::Part(part),
        writing: Writing::PartWords,
        medium: Medium::Paper,
    })
}

fn words(seed: usize) -> What {
    What::Written(faraday_plan::Written {
        form: KeyForm::Words,
        seed,
        piece: Piece::Whole,
        writing: Writing::Words,
        medium: Medium::Paper,
    })
}

const FP: [u8; 4] = [1, 2, 3, 4];

/// Invariant: A date the chart keeps is today's local day and only with the clock checked: with the time unset it is empty, and the person's offset moves the day.
/// Regression: A check is dated from a clock the person never set, or by the UTC day where the person's own day is the day before.
/// Owner: app
#[test]
fn a_date_is_kept_only_with_the_clock_checked_and_is_the_local_day() {
    // 2026-01-10 01:00 UTC.
    let unix_secs = 1_767_225_600 + 9 * 86_400 + 3_600;
    let clock = |set: bool, offset_secs: i64| Clock {
        now_ms: 0,
        unix_secs,
        offset_secs,
        set,
        last_input_ms: 0,
        prev_key_ms: 0,
    };
    assert_eq!(chart::today(&clock(true, 0)).as_str(), "2026-01-10");
    assert_eq!(chart::today(&clock(true, -7_200)).as_str(), "2026-01-09");
    assert_eq!(chart::today(&clock(false, 0)).as_str(), "");
}

/// Invariant: A part or share of a set (Seed XOR, SLIP-39), written or kept, is never among the things the chart's check marks Checked; the other things of the node are.
/// Regression: Checking a node dated a Seed XOR part that nothing compared (F276), so the chart read a part as checked that may be wrong.
/// Owner: app
#[test]
fn a_sets_parts_and_shares_are_never_marked_checked() {
    let at = At::Place(0);
    let share = What::Written(faraday_plan::Written {
        form: KeyForm::Slip39,
        seed: 0,
        piece: Piece::Member(0, 1),
        writing: Writing::ShareWords,
        medium: Medium::Paper,
    });
    let things = [
        (at, share),
        (at, xor_part(0, 1)),
        (at, What::XorKept(0, FP)),
        (at, What::Slip39Kept(0, 7, 0, 1)),
        (at, words(0)),
        (at, What::Sheet),
    ];
    assert_eq!(
        chart::checkable(&things),
        vec![(at, words(0)), (at, What::Sheet)]
    );
}

fn open_holder(state: &mut State, cx: &Ctx<'_>, fp: [u8; 4]) {
    let field = Field::Holder(fp);
    let _ = press(
        state,
        cx,
        Press::Chart {
            wallet: id(),
            field,
        },
    );
    assert!(state.chart().is_some(), "the field opens");
}

/// The chart's passphrase field opened on a line of the passphrase and a Seed XOR part.
fn open_pass(state: &mut State, cx: &Ctx<'_>) {
    let field = Field::Passphrase {
        key: FP,
        things: vec![
            (At::Place(0), What::Passphrase(0)),
            (At::Place(0), xor_part(0, 1)),
        ],
    };
    let _ = press(
        state,
        cx,
        Press::Chart {
            wallet: id(),
            field,
        },
    );
    assert!(state.chart().is_some(), "the field opens");
}

/// Enter in the passphrase's field: the reply to the one check it asks the session for.
fn check_asked(state: &mut State, cx: &Ctx<'_>) -> impl FnOnce(PassCheck) -> Msg + use<> {
    let mut fx = key(state, cx, Key::Enter);
    assert!(fx.outs.is_empty(), "nothing is marked before the answer");
    let (request, reply) = changed(fx.changes.pop().expect("a check"));
    assert!(fx.changes.is_empty(), "one check");
    let AnyChange::Session(session::Change::CheckPassphrase(check)) = request else {
        panic!("the session checks it");
    };
    assert_eq!((check.key, check.passphrase.as_str()), (FP, "faraday"));
    |found| reply(Done::Session(session::Done::CheckPassphrase(found))).0
}

/// Invariant: Escape closes the chart's field and the passphrase typed goes with it.
/// Regression: Escape left the typed passphrase in the field for the next sheet.
/// Owner: app
#[test]
fn escape_closes_the_field_and_wipes_the_passphrase() {
    let view = savings_with(&[]);
    let cx = view.ctx();
    let mut state = came(&cx);
    open_pass(&mut state, &cx);
    typed(&mut state, &cx, "faraday");
    assert!(state.holds().typed);
    let _ = key(&mut state, &cx, Key::Escape);
    assert!(state.chart().is_none() && !state.holds().any());
}

/// Invariant: A passphrase typed into the chart's field stays when the screen is hidden or the page is left, until a lock (A13): Enter after it checks all of it.
/// Regression: Hiding the window or leaving the page dropped a passphrase half typed.
/// Owner: app
#[test]
fn hiding_the_screen_or_leaving_the_page_keeps_the_passphrase_typed() {
    let view = savings_with(&[]);
    let cx = view.ctx();
    let mut state = came(&cx);
    open_pass(&mut state, &cx);
    typed(&mut state, &cx, "fara");
    let _ = Wallets::notice(&mut state, &Notice::Hide, &cx);
    typed(&mut state, &cx, "da");
    let _ = Wallets::notice(&mut state, &Notice::Left, &cx);
    typed(&mut state, &cx, "y");
    let _ = check_asked(&mut state, &cx);
}

/// Invariant: A wallet that leaves takes what was open on it: the name half typed for it, and the chart's field with the passphrase typed in it; a field for it is refused after.
/// Regression: A passphrase typed for a wallet that left stays in the app with no page to show it, or a name typed goes to a wallet no longer there.
/// Owner: app
#[test]
fn a_wallet_that_leaves_takes_its_open_field_with_it() {
    let (view, without) = (savings_with(&[]), demo_with(&[]));
    let (cx, cx_without) = (view.ctx(), without.ctx());
    for passphrase in [true, false] {
        let mut state = came(&cx);
        if passphrase {
            open_pass(&mut state, &cx);
            typed(&mut state, &cx, "faraday");
        } else {
            let _ = press(&mut state, &cx, Press::Rename(id()));
        }
        assert!(state.holds().any());
        let gone = session::Changed::WalletGone(id());
        let _ = notice(&mut state, &cx_without, gone);
        assert!(!state.holds().any());
        let field = Field::Holder(FP);
        let again = Press::Chart {
            wallet: id(),
            field,
        };
        assert!(!press(&mut state, &cx_without, again).refused.is_empty());
    }
}

/// The name the session was asked to keep.
fn renamed_to(fx: Seen<Msg, Out>) -> Option<Text> {
    fx.changes.into_iter().find_map(|c| match changed(c).0 {
        AnyChange::Session(session::Change::RenameWallet(r)) => Some(r.name),
        _ => None,
    })
}

/// Invariant: Enter in the new name sends the name, its first line and trimmed, to the session to be kept, and ends the typing; an empty name sends nothing.
/// Regression: Enter did nothing, so a typed name was never kept, or an empty name replaced a wallet's name.
/// Owner: app
#[test]
fn enter_in_the_new_name_renames_the_wallet_and_ends_the_typing() {
    let view = savings_with(&[]);
    let cx = view.ctx();
    let mut state = came(&cx);
    for (name, kept) in [("  Bob \nmore ", Some("Bob")), (" ", None)] {
        let _ = press(&mut state, &cx, Press::Rename(id()));
        // The field opens on the name the wallet has.
        for _ in "Savings".chars() {
            let _ = key(&mut state, &cx, Key::Backspace);
        }
        typed(&mut state, &cx, name);
        let fx = key(&mut state, &cx, Key::Enter);
        assert_eq!(renamed_to(fx), kept.map(Text::of));
        assert!(state.renaming().is_none());
    }
}

/// Invariant: On the small panel, Wallets start offers Make a wallet from this key for each key held that no held wallet uses, and for no other; a press for a key a wallet uses, or for one not held, is refused.
/// Regression: The small panel, which has no session pane, gives no way to make a wallet from a key just added; or a press for a key since forgotten opens Create.
/// Owner: app
#[test]
fn the_small_panel_lists_keys_with_no_wallet_and_each_makes_one() {
    let view = demo_with(&[0, 1])
        .with_loaded_wallet(kits()[1].clone())
        .with_display(500, 400)
        .with_dpi(160);
    let cx = view.ctx();
    let (used, loose) = (seed_fp(&view, 0), seed_fp(&view, 1));
    let mut state = came(&cx);
    assert!(keys_offered(&state, &cx) == [Press::FromKey(loose)]);
    let not_held = seed_fp(&demo_with(&[2]), 0);
    for fp in [used, not_held] {
        assert!(
            !press(&mut state, &cx, Press::FromKey(fp))
                .refused
                .is_empty()
        );
    }
    let fx = press(&mut state, &cx, Press::FromKey(loose));
    assert!(matches!(fx.outs.as_slice(), [Out::CreateFromKey(f)] if *f == loose));
}

/// Invariant: The key of a silent payments wallet held is a key a wallet uses: Wallets start does not offer to make a wallet from it, and a press that would is refused.
/// Regression: A silent payments wallet states no key in its policy, so its key was listed under Keys with no wallet beside the wallet made from it.
/// Owner: app
#[test]
fn a_silent_payments_wallets_key_is_not_a_key_with_no_wallet() {
    let keys = demo_with(&[0, 1]).with_display(500, 400).with_dpi(160);
    let (used, loose) = (seed_fp(&keys, 0), seed_fp(&keys, 1));
    let view = keys.with_silent_wallet(silent_wallet(used));
    let cx = view.ctx();
    let mut state = came(&cx);
    assert!(keys_offered(&state, &cx) == [Press::FromKey(loose)]);
    let fx = press(&mut state, &cx, Press::FromKey(used));
    assert!(!fx.refused.is_empty() && fx.outs.is_empty());
}

/// The keys Wallets start offers to make a wallet from.
fn keys_offered(state: &State, cx: &Ctx<'_>) -> Vec<Press> {
    let built = Ways {
        create: true,
        ..Ways::default()
    };
    faraday_app_test::with_show(|show| {
        let model = crate::page(state, crate::Page::WalletsStart, built, &cx.view, show);
        let mut keys = Vec::new();
        for section in model.page.sections() {
            let Body::Tiles(faces) = &section.body else {
                continue;
            };
            keys.extend(faces.iter().filter_map(|f| match &f.offered {
                Offered::Yes(p @ Press::FromKey(_)) => Some(p.clone()),
                _ => None,
            }));
        }
        keys
    })
}

/// Invariant: On a wallet's chart each key the person may check offers its own tick, and the press shows that key ticked and no other; a key a loaded key gives has no box.
/// Regression: A key with nothing to press to tick it, or a node's press that ticks another key than the one it stands for.
/// Owner: app
#[test]
fn a_press_on_a_keys_node_ticks_that_key() {
    let view = savings_with(&[0]);
    let cx = view.ctx();
    let mut state = came(&cx);
    let boxes = |state: &State| {
        on_the_card(state, &cx, |_, chart, _| {
            let nodes = chart.rows[1].iter();
            nodes
                .map(|n| match &n.tick {
                    Some((on, Offered::Yes(p))) => Some((*on, p.clone())),
                    Some(_) => panic!("a box that takes no press"),
                    None => None,
                })
                .collect::<Vec<_>>()
        })
    };
    let before = boxes(&state);
    let [None, Some((false, _)), Some((false, last))] = before.as_slice() else {
        panic!("a box, not ticked, on each key not loaded here");
    };
    let _ = press(&mut state, &cx, last.clone());
    let ticked: Vec<_> = boxes(&state)
        .iter()
        .map(|b| b.as_ref().map(|b| b.0))
        .collect();
    assert_eq!(ticked, [None, Some(false), Some(true)]);
}

/// Invariant: A loaded key still held for its backup is told apart on the chart from one whose backup is done, and only that key.
/// Regression: The card passed no held keys to its chart, so a key waiting on its backup read "Yours, can sign"; or every loaded key was taken for a held one.
/// Owner: app
#[test]
fn a_loaded_key_held_for_its_backup_reads_that_it_signs_after_it() {
    let said = |view: TestView| {
        let cx = view.ctx();
        on_the_card(&came(&cx), &cx, |_, chart, _| {
            let nodes = chart.rows[1].iter();
            nodes
                .map(|n| n.lines[0].text.as_str().to_owned())
                .collect::<Vec<_>>()
        })
    };
    let done = said(savings_with(&[0, 1]));
    let waits = said(savings_with(&[0, 1]).with_held_key());
    assert_eq!(done[0], done[1], "both are yours");
    assert_ne!(done[0], waits[0]);
    assert_eq!(done[1..], waits[1..]);
}

/// Invariant: Where the script states no quorum, a wallet needs every seed in it and what is here counts seeds, a seed at two of its keys once; where it states one, what is here counts key slots.
/// Regression: One seed at two keys counted as two of what was needed, or a wallet with no stated quorum as needing one key, so a wallet that needs a second seed read "Can spend" (main c1c88d6e4, 61fcca48d).
/// Owner: app
#[test]
fn one_seed_at_two_keys_is_one_of_the_seeds_needed() {
    use faraday_organisms::chart::Signing;
    let k = savings_keys();
    let one = demo_with(&[0]);
    // The first seed's key at a second account: another key of the same seed.
    let path: DerivationPath = "m/48'/1'/1'/2'".parse().expect("a path");
    let second = one
        .ctx()
        .view
        .session
        .keys()
        .xpub_at(test_compute(), 0, &path);
    let second = second.expect("the second account");
    let second = format!("[{}/48'/1'/1'/2']{second}/<0;1>/*", seed_fp(&one, 0));
    let every = format!(
        "wsh(and_v(v:pk({}),and_v(v:pk({second}),pk({}))))",
        k[0], k[1]
    );
    let two_of_three = format!("wsh(sortedmulti(2,{},{second},{}))", k[0], k[1]);
    for (seeds, descriptor, stands) in [
        (&[0][..], &every, (1, 2, false)),
        (&[0, 1], &every, (2, 2, true)),
        (&[0], &two_of_three, (2, 2, true)),
        (&[1], &two_of_three, (1, 2, false)),
    ] {
        let view = demo_with(seeds).with_loaded_wallet(wallet_of(descriptor));
        let cx = view.ctx();
        let (here, needed, can) = on_the_card(&came(&cx), &cx, |card, _, _| {
            let s = card.signatures.as_ref().expect("the signatures");
            (s.here, s.needed, matches!(s.signing, Signing::Can { .. }))
        });
        assert_eq!((here, needed, can), stands, "{seeds:?} {descriptor}");
    }
}

/// Invariant: A press but a chart's own or a tick closes the open chart field and wipes what was typed in it, so the keys that follow are the rename's.
/// Regression: An open chart field kept taking keys after the person pressed Rename, so the new name went into a hidden field (main 278d951d8).
/// Owner: app
#[test]
fn another_press_closes_the_chart_field_and_the_keys_go_to_the_rename() {
    let view = savings_with(&[]);
    let cx = view.ctx();
    let mut state = came(&cx);
    open_pass(&mut state, &cx);
    typed(&mut state, &cx, "far");
    let _ = press(
        &mut state,
        &cx,
        Press::Tick {
            wallet: id(),
            key: 1,
        },
    );
    assert!(state.holds().typed, "a tick leaves the field open");
    let _ = press(&mut state, &cx, Press::Rename(id()));
    assert!(state.chart().is_none() && !state.holds().typed);
    typed(&mut state, &cx, "Bo");
    assert_eq!(state.renaming(), Some((id(), "SavingsBo")));
}

/// Invariant: Pressing the chart sheet's own field, or a key of its keyboard, keeps the sheet open and the name typed in it; only another press closes it.
/// Regression: Putting the keyboard away, or pressing the chart holder's field, closed the Chart sheet (main f36ccb21d).
/// Owner: app
#[test]
fn a_press_in_the_chart_sheets_own_field_keeps_the_sheet_open() {
    let view = savings_with(&[]);
    let cx = view.ctx();
    let mut state = came(&cx);
    open_holder(&mut state, &cx, FP);
    typed(&mut state, &cx, "Al");
    let _ = press(&mut state, &cx, Press::ChartField);
    assert_eq!(state.chart_name(), Some("Al"));
    let on_screen = Typed {
        key: Key::Char('i'),
        by: KeyBy::Screen,
    };
    let _ = press(&mut state, &cx, Press::ChartKey(on_screen));
    assert_eq!(state.chart_name(), Some("Ali"));
}

/// Invariant: A key typed while the chart's passphrase field is open is withheld from the log and a replay: the message never reads as public.
/// Regression: The characters of a passphrase travelled in a public message variant, open to a log or a replay.
/// Owner: app
#[test]
fn a_typed_key_is_never_public() {
    use faraday_kernel::Message;
    assert!(Msg::Key(Key::Char('x')).public().is_none());
    assert!(Msg::Press(Press::Make).public().is_some());
}

/// Invariant: A check of the chart's passphrase that a stopped lock dropped is said and marks nothing; a passphrase that does not match marks nothing either, and is not said to be one the lock stopped.
/// Regression: The stopped check emptied the field and said nothing, just as a wrong passphrase does, so the person took a right passphrase for a wrong one; or a wrong one marked the line Checked.
/// Owner: app
#[test]
fn a_check_the_lock_stopped_is_not_a_wrong_passphrase() {
    let view = savings_with(&[]);
    let cx = view.ctx();
    for (found, notes) in [(PassCheck::Stopped, 1), (PassCheck::Differs, 0)] {
        let mut state = came(&cx);
        open_pass(&mut state, &cx);
        typed(&mut state, &cx, "faraday");
        let answer = check_asked(&mut state, &cx)(found);
        let fx = send(&mut state, &cx, answer);
        assert!(fx.outs.is_empty(), "no line is marked");
        assert_eq!(fx.notes.len(), notes);
    }
}

/// Invariant: Enter has the session check the chart's passphrase, which leaves the field; while it works the field takes no key and every press is refused; a match marks the passphrase's line Checked, and never a part of a set beside it (F276).
/// Regression: The check ran inside update, stalling the screen for the key stretch, or a second Enter asked a second check, or a press during the wait closed the field under the check, or the passphrase stayed typed after it was compared.
/// Owner: app
#[test]
fn the_passphrase_check_is_asked_of_the_session_and_the_field_waits_for_it() {
    let view = savings_with(&[]);
    let cx = view.ctx();
    let mut state = came(&cx);
    open_pass(&mut state, &cx);
    typed(&mut state, &cx, "faraday");
    let answer = check_asked(&mut state, &cx);
    assert!(!state.holds().typed, "the check took the passphrase");
    typed(&mut state, &cx, "x");
    assert!(!state.holds().typed, "no key is taken");
    assert!(key(&mut state, &cx, Key::Enter).changes.is_empty());
    assert!(
        !press(&mut state, &cx, Press::Rename(id()))
            .refused
            .is_empty()
    );
    let matched = answer(PassCheck::Matches);
    let outs = send(&mut state, &cx, matched).outs;
    let [Out::Notes(wallet, NoteChange::Check { things, .. })] = outs.as_slice() else {
        panic!("the line is marked");
    };
    assert_eq!(*wallet, id());
    assert_eq!(things, &[(At::Place(0), What::Passphrase(0))]);
    assert!(
        press(&mut state, &cx, Press::Rename(id()))
            .refused
            .is_empty()
    );
}

/// Invariant: An answer of the passphrase check that comes after the person left the page or the device locked is dropped: nothing is marked, and nothing typed is held.
/// Regression: A late answer marked a line Checked for a chart that was gone after a leave or a lock.
/// Owner: app
#[test]
fn a_passphrase_answer_after_leaving_or_a_lock_is_dropped() {
    let view = savings_with(&[]);
    let cx = view.ctx();
    for lock in [false, true] {
        let mut state = came(&cx);
        open_pass(&mut state, &cx);
        typed(&mut state, &cx, "faraday");
        let answer = check_asked(&mut state, &cx)(PassCheck::Matches);
        if lock {
            state.at_lock();
        } else {
            let _ = Wallets::notice(&mut state, &Notice::Left, &cx);
        }
        assert!(send(&mut state, &cx, answer).outs.is_empty());
        assert!(!state.holds().typed);
    }
}

/// Invariant: A check's answer belongs to the chart that asked: Escape gives the check up, and a chart opened after it does not take its answer.
/// Regression: Escape left the check taking effect, or ticket numbers restarted with each chart, so an old answer marked a new chart's line (main f1a755273).
/// Owner: app
#[test]
fn an_answer_of_an_earlier_chart_is_not_taken_by_the_next() {
    let view = savings_with(&[]);
    let cx = view.ctx();
    let mut state = came(&cx);
    let ask = |state: &mut State| {
        open_pass(state, &cx);
        typed(state, &cx, "faraday");
        check_asked(state, &cx)(PassCheck::Matches)
    };
    let first = ask(&mut state);
    let _ = key(&mut state, &cx, Key::Escape);
    let second = ask(&mut state);
    assert!(send(&mut state, &cx, first).outs.is_empty());
    assert_eq!(send(&mut state, &cx, second).outs.len(), 1);
}

/// The register sheet's ticks of `from`'s keys for wallet `wallet`.
fn ticked(wallet: WalletId, from: WalletPolicy, ticks: &[bool]) -> Msg {
    Msg::Ticked {
        wallet,
        from: Box::new(from),
        ticks: ticks.to_vec(),
    }
}

/// Invariant: A tick for a key the wallet does not have is refused with nothing merged, and so are ticks that are not one per key of the sheet's policy and ticks for a wallet that is not held; a sheet that ticked nothing, whatever its keys, is no refusal.
/// Regression: A register sheet's tick for a key of another wallet marked a key of this one as checked, or added a key to it.
/// Owner: app
#[test]
fn a_tick_for_a_key_the_wallet_does_not_have_is_refused() {
    let view = savings_with(&[]);
    let cx = view.ctx();
    let mut state = came(&cx);
    let not_held = WalletId::minted(9);
    for (wallet, from, ticks, refused) in [
        (id(), other_policy(), &[true, false, false][..], true),
        (id(), savings_policy(), &[true, true], true),
        (not_held, savings_policy(), &[true, false, false], true),
        (id(), other_policy(), &[false; 3], false),
    ] {
        let fx = send(&mut state, &cx, ticked(wallet, from, ticks));
        assert_eq!(!fx.refused.is_empty(), refused, "{ticks:?}");
        assert_eq!(ticks_of(&state, id()), [false; 3]);
    }
}

/// Open vaults, with the key records and the wallet's plan the vault owner read from them.
#[derive(Default)]
struct Shelf {
    open: Rc<OpenVaults>,
    keys: Vec<VaultKeys>,
    plan: Option<KeptPlan>,
}

impl vaults::Read for Shelf {
    fn open(&self) -> &OpenVaults {
        &self.open
    }
    fn vault_keys(&self) -> &[VaultKeys] {
        &self.keys
    }
    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        None
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
    fn kept_plan(&self, _wallet: WalletId) -> Option<&KeptPlan> {
        self.plan.as_ref()
    }
}

/// An open vault holding `records`. Making and opening it takes most of a test's time: the
/// passphrase's stretch is the vault format's least, and each test opens one vault.
fn shelf_of(records: Vec<Record>) -> Box<Shelf> {
    let open = faraday_testkit::open_vault_of(records).expect("a vault").0;
    Box::new(Shelf {
        open: Rc::new(open),
        ..Shelf::default()
    })
}

/// Invariant: A wallet that comes from a vault takes the ticks of every record the open vaults keep of it, each on the key itself whatever order the record lists its keys in; a wallet that did not come from a vault takes none, and another wallet's record gives none.
/// Regression: The ticks were lost at every lock, so each key the person had checked asked again after an unlock, or a record in another key order ticked the wrong key (main 7274c60b3); or a wallet the session gained while a vault was open was ticked from it.
/// Owner: app
#[test]
fn a_vaults_ticks_come_back_when_the_wallet_does() {
    let record = |policy: WalletPolicy, places: &[usize]| {
        let text = policy.to_descriptor_checksummed();
        let mut record = Record::new(kind::WALLET).with(field::WALLET, text.as_bytes());
        records::set_keys_checked(&mut record, places);
        record
    };
    let view = savings_with(&[])
        .with_loaded_wallet_from_vault(kits()[0].clone(), "a.kdbx")
        .with_vaults(shelf_of(vec![
            // The first place of the other order is the wallet's third key.
            record(savings_reordered(), &[0]),
            record(savings_policy(), &[1]),
            record(other_policy(), &[0]),
        ]));
    let state = came(&view.ctx());
    assert_eq!(ticks_of(&state, id()), [false; 3], "not from a vault");
    assert_eq!(ticks_of(&state, WalletId::minted(1)), [false, true, true]);
}

/// The ticks the vaults and the session's wallet are asked to keep.
fn kept(fx: Seen<Msg, Out>) -> (Vec<KeepTicks>, Vec<Vec<bool>>) {
    let (mut vault, mut wallet) = (Vec::new(), Vec::new());
    for c in fx.changes {
        match changed(c).0 {
            AnyChange::Vaults(vaults::Change::KeepTicks(keep)) => vault.push(*keep),
            AnyChange::Session(session::Change::TickKeys(set)) => wallet.push(set.ticks),
            _ => panic!("ticks alone are kept"),
        }
    }
    (vault, wallet)
}

/// Invariant: A register sheet's ticks mark the wallet's own keys, each by the key itself and not by its place on the sheet, beside the ticks the wallet already had; they are set on the session's wallet for other screens to read and handed to the vaults to keep, with the policy the sheet asked about.
/// Regression: Ticks merged by position, so a sheet that listed the keys in another order checked the wrong key of the wallet (main 68a0eff42), or the merged ticks stayed in the feature, so the next lock lost them.
/// Owner: app
#[test]
fn a_merged_sheet_is_handed_to_the_vaults() {
    let view = savings_with(&[]);
    let cx = view.ctx();
    let mut state = came(&cx);
    let _ = press(
        &mut state,
        &cx,
        Press::Tick {
            wallet: id(),
            key: 0,
        },
    );
    // The sheet lists the wallet's third key first and ticks it.
    let sheet = ticked(id(), savings_reordered(), &[true, false, false]);
    let (vault, wallet) = kept(send(&mut state, &cx, sheet));
    assert_eq!(ticks_of(&state, id()), [true, false, true]);
    assert_eq!(wallet, [[true, false, true]]);
    let [keep] = vault.as_slice() else {
        panic!("the vaults keep the ticks")
    };
    assert_eq!(keep.policy.same_text(), savings_policy().same_text());
    assert_eq!(keep.from.keys(), savings_reordered().keys());
    assert_eq!(keep.ticks, [true, false, false]);
}

/// Electrum's wallets for its seed words (`tools/vectors/electrum/wallets-generated.json`,
/// written by Electrum 4.5.8 itself): the words, the extension, the key's origin (its root
/// fingerprint and the path Electrum derives the account at), and the first receive and change
/// addresses. The first two are Electrum's own published `test_electrum_seed_standard` and
/// `test_electrum_seed_segwit` cases, which that run reproduced.
/// One case: the words, the extension, the root fingerprint, the account's path, and the first
/// receive and change addresses.
type ElectrumCase = (
    &'static str,
    &'static str,
    [u8; 4],
    &'static str,
    &'static str,
    &'static str,
);

const ELECTRUM_WALLETS: [ElectrumCase; 4] = [
    (
        "cycle rocket west magnet parrot shuffle foot correct salt library feed song",
        "",
        [0x48, 0xad, 0xc7, 0xa0],
        "m",
        "1NNkttn1YvVGdqBW4PR6zvc3Zx3H5owKRf",
        "1KSezYMhAJMWqFbVFB2JshYg69UpmEXR4D",
    ),
    (
        "bitter grass shiver impose acquire brush forget axis eager alone wine silver",
        "",
        [0xb2, 0xe3, 0x5a, 0x7d],
        "m/0h",
        "bc1q3g5tmkmlvxryhh843v4dz026avatc0zzr6h3af",
        "bc1qdy94n2q5qcp0kg7v9yzwe6wvfkhnvyzje7nx2p",
    ),
    (
        "cycle rocket west magnet parrot shuffle foot correct salt library feed song",
        "Did you ever hear the tragedy of Darth Plagueis the Wise?",
        [0x3d, 0x25, 0x43, 0xb5],
        "m",
        "1CG2LPrgcKNHeSQHtvfiUVBmz5BP5xgDuN",
        "1HaWRBu9rrHqt43FhPh3VsVNp4EKriN4sc",
    ),
    (
        "bitter grass shiver impose acquire brush forget axis eager alone wine silver",
        "Did you ever hear the tragedy of Darth Plagueis the Wise?",
        [0xf0, 0x7b, 0x25, 0xc7],
        "m/0h",
        "bc1qsjgprk2zju9pmm2shw086rzuwlvmp6j8nq78cq",
        "bc1qv9gpxvlsc09sgd709w8uweapr3t4sf6nxrmvu7",
    ),
];

/// Invariant: Load its Electrum wallet on a key loaded from Electrum's standard or segwit seed words, with or without an extension, asks the session for the wallet whose first receive and change addresses are those Electrum itself gives for the words; the session's answer opens the wallet's card. A key of BIP-39 words is refused it.
/// Regression: The wallet loaded is at another path or script than Electrum's for the seed type (BIP-44 or BIP-84 accounts, `m/0'` for a standard seed), or drops the key's origin, so its addresses are not the Electrum wallet's and its coins are not seen.
/// Owner: app
#[test]
fn an_electrum_keys_wallet_is_the_one_electrum_makes() {
    let file = include_str!("../../../../tools/vectors/electrum/wallets-generated.json");
    for (words, extension, root, derivation, receive, change_at) in ELECTRUM_WALLETS {
        assert!(
            file.contains(receive) && file.contains(change_at),
            "{receive}"
        );
        let view = TestView::device().with_electrum_key(words, extension);
        let cx = view.ctx();
        let mut state = came(&cx);
        let mut fx = press(&mut state, &cx, Press::Electrum(seed_fp(&view, 0)));
        let (request, reply) = changed(fx.changes.pop().expect("the wallet asked for"));
        let AnyChange::Session(session::Change::AddWallet(add)) = request else {
            panic!("an AddWallet");
        };
        let net = faraday_bip::keys::Network::Mainnet;
        let first = |change: bool| {
            let address = add.policy.address_at(test_compute(), net, change, 0);
            address.expect("an address").to_string()
        };
        // The key carries Electrum's origin: its root fingerprint and the path to the account.
        let [key] = add.policy.keys() else {
            panic!("a single-key wallet");
        };
        assert_eq!(
            key.fingerprint(),
            Some(Fingerprint(root)),
            "{words} / {extension:?}"
        );
        let path: DerivationPath = derivation.parse().expect("a path");
        assert_eq!(key.path(), Some(&path), "{words} / {extension:?}");
        assert_eq!(first(false), receive, "{words} / {extension:?}");
        assert_eq!(first(true), change_at, "{words} / {extension:?}");
        let done = Done::Session(session::Done::AddWallet(Ok(WalletId::minted(1))));
        let outs = send(&mut state, &cx, reply(done).0).outs;
        assert!(matches!(outs.as_slice(), [Out::Open(crate::Page::Wallets)]));
    }
    // A key of BIP-39 words has no Electrum wallet.
    let view = demo_with(&[0]);
    let cx = view.ctx();
    let electrum = Press::Electrum(seed_fp(&view, 0));
    assert!(!press(&mut came(&cx), &cx, electrum).refused.is_empty());
}

/// What the card of the first wallet of `view` offers under What you can do, in its order.
fn acts(view: &TestView) -> Vec<Act> {
    let cx = view.ctx();
    on_the_card(&came(&cx), &cx, |card, _, _| {
        let (_, offers) = card.offers.as_ref().expect("What you can do");
        let offers = offers.iter();
        offers
            .map(|o| match o.press {
                Press::Act { wallet, act } if wallet == id() => act,
                _ => panic!("an act of this wallet"),
            })
            .collect()
    })
}

/// Invariant: A wallet's card offers what its keys here can do: Spend only with enough of them, else Add a key; Explore its keys with any; Sign a message on a single key alone, never on a multisig; and while a key waits for its backup it leads with finishing it and offers neither Spend nor Sign a message.
/// Regression: The card led with Spend for a wallet whose key signs nothing until its backup is done, or offered Sign a message on a multisig or with no key here, which leads to a refusal.
/// Owner: app
#[test]
fn the_card_offers_what_the_wallets_keys_here_can_do() {
    use Act::{AddKey, Explore, FinishBackup, SignMessage, Spend};
    let single = |seeds| demo_with(seeds).with_loaded_wallet(kits()[1].clone());
    for (what, view, offered) in [
        ("none of three", savings_with(&[]), &[AddKey][..]),
        ("one of three", savings_with(&[0]), &[AddKey, Explore]),
        ("two of three", savings_with(&[0, 1]), &[Spend, Explore]),
        ("one of one", single(&[0]), &[Spend, SignMessage, Explore]),
        (
            "one of one, not backed up",
            single(&[0]).with_held_key(),
            &[FinishBackup, Explore],
        ),
    ] {
        let mut acts = acts(&view);
        acts.retain(|a| [AddKey, Explore, FinishBackup, SignMessage, Spend].contains(a));
        assert!(acts == offered, "{what}");
    }
}

/// Invariant: A key held here that a corrected codex32 string made says so on its wallet's chart, a repaired one that nothing checked the repairs, and a key not held says neither.
/// Regression: The chart compared fingerprints beside a key made of an unchecked string with nothing said of it.
/// Owner: app
#[test]
fn the_chart_says_what_a_corrected_string_left_the_key() {
    use faraday_strings::EN;
    let lines = |view: &TestView| -> Vec<Vec<String>> {
        let cx = view.ctx();
        on_the_card(&came(&cx), &cx, |_, chart, _| {
            let nodes = chart.rows.iter().flatten();
            nodes
                .map(|n| n.lines.iter().map(|l| l.text.as_str().to_owned()).collect())
                .collect()
        })
    };
    let held = |view: &TestView, words: &str| {
        let all = lines(view);
        all.iter().filter(|n| n.iter().any(|l| l == words)).count()
    };
    let (typed, repaired) = (
        EN.codex32_correct_entry_corrected,
        EN.codex32_correct_repairs_unchecked,
    );
    let one = savings_with(&[0]);
    assert_eq!((held(&one, typed), held(&one, repaired)), (0, 0));
    let one = one.with_key_mark(session::Mark::Corrected);
    assert_eq!((held(&one, typed), held(&one, repaired)), (1, 0));
    let one = one.with_key_mark(session::Mark::Repaired);
    assert_eq!((held(&one, typed), held(&one, repaired)), (0, 1));
}

/// A silent payments wallet of the key `fp`: its points are the generator and its double, public
/// keys and no key's own.
fn silent_wallet(fp: Fingerprint) -> faraday_bip::silent_wallet::SilentWallet {
    let point = |hex: &str| hex.parse().expect("a point");
    faraday_bip::silent_wallet::SilentWallet {
        network: faraday_bip::keys::Network::Testnet,
        fingerprint: fp,
        account: 0,
        scan: point("0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798"),
        spend: point("02c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5"),
        labels: 0,
    }
}

/// Invariant: A silent payments wallet's card offers Show wallet QR and Remove from session and nothing else, and while its key waits for its backup no QR either, which would show an address to pay (F31).
/// Regression: The card offered a silent payments wallet the actions of an ordinary one, none of which `main` offers on it, or a code to be paid at before its key was backed up.
/// Owner: app
#[test]
fn a_silent_payments_card_offers_its_qr_and_remove_alone() {
    let keys = demo_with(&[0]);
    let record = silent_wallet(seed_fp(&keys, 0));
    let view = keys.with_silent_wallet(record);
    assert!(acts(&view) == [Act::ShowWallet, Act::Remove]);
    assert!(acts(&view.with_held_key()) == [Act::Remove]);
}

/// Invariant: The chart's sheet's Save hands the holder's name typed up as a note, as Enter does, and Cancel closes it handing nothing up, as Escape does.
/// Regression: the sheet's buttons did nothing, or Save lost the name typed.
/// Owner: app
#[test]
fn the_charts_sheet_save_hands_the_name_up_and_cancel_nothing() {
    let view = savings_with(&[]);
    let cx = view.ctx();
    let mut state = came(&cx);
    for (ends, saves) in [
        (Msg::Press(Press::ChartSave), true),
        (Msg::Key(Key::Enter), true),
        (Msg::Press(Press::ChartCancel), false),
        (Msg::Key(Key::Escape), false),
    ] {
        open_holder(&mut state, &cx, FP);
        typed(&mut state, &cx, "Ada");
        let outs = send(&mut state, &cx, ends).outs;
        assert!(state.chart().is_none(), "the sheet is put away");
        match outs.as_slice() {
            [Out::Notes(wallet, NoteChange::Holder(FP, name))] => {
                assert!(saves && *wallet == id() && name.as_str() == "Ada");
            }
            [] => assert!(!saves, "Save hands the name up"),
            _ => panic!("one note at most"),
        }
    }
}

/// Invariant: With a vault open, Name its holder is on each key of the chart not held here and none held here, for that key; with none open its line takes no press. The field opens on the name the vault keeps for this wallet, never on one it keeps for another.
/// Regression: Name its holder on a key held here or with no vault to keep the name, so Save kept it nowhere; or a name kept was not shown again, or another wallet's holder was shown.
/// Owner: app
#[test]
fn name_its_holder_is_on_keys_not_held_here_and_opens_on_the_kept_name() {
    let p = savings_policy();
    let fps: Vec<[u8; 4]> = p
        .keys()
        .iter()
        .filter_map(|k| k.fingerprint())
        .map(|f| f.0)
        .collect();
    let plan = |of: &WalletPolicy, name: &str| {
        let holder = faraday_plan::Note::Holder(fps[1], Text::of(name));
        Record::new(kind::PLAN)
            .with(
                field::PLAN_WALLET,
                of.to_descriptor_checksummed().as_bytes(),
            )
            .with(field::PLAN_NOTE, holder.to_text().as_bytes())
    };
    let kept = vec![plan(&p, "Ada"), plan(&other_policy(), "Eve")];
    let open = savings_with(&[0]).with_vaults(shelf_of(kept));
    let shut = savings_with(&[0]);
    // The presses and the dimmed lines of each key's node.
    let holders = |view: &TestView| {
        let cx = view.ctx();
        on_the_card(&came(&cx), &cx, |_, chart, _| {
            let nodes = chart.rows[1].iter();
            nodes
                .map(|n| {
                    let dimmed = n
                        .lines
                        .iter()
                        .filter(|l| matches!(l.press, Some(Offered::No)));
                    (offered(n), dimmed.count())
                })
                .collect::<Vec<_>>()
        })
    };
    let holder = |n: usize| Press::Chart {
        wallet: id(),
        field: Field::Holder(fps[n]),
    };
    // With a vault open its holder's check is kept too.
    let kept_here = |n: usize| {
        let key = fps[n];
        vec![holder(n), Press::KeyChecked { wallet: id(), key }]
    };
    assert!(holders(&open) == [(vec![], 0), (kept_here(1), 0), (kept_here(2), 0)]);
    assert!(holders(&shut) == [(vec![], 0), (vec![], 1), (vec![], 1)]);
    let cx = open.ctx();
    let mut state = came(&cx);
    let _ = press(&mut state, &cx, holder(1));
    assert_eq!(state.chart_name(), Some("Ada"));
}

/// Invariant: Once Vaults' Save has put a wallet's record into a vault, the person's ticks of that wallet's keys are handed to the vaults to keep in it, with the wallet as the session holds it; a wallet with no tick hands nothing.
/// Regression: Save wrote the wallet's record with no key ticks, so the keys the person had checked asked again after the next unlock (`main`'s `vault_save_wallet` wrote `key_ticks`).
/// Owner: app
#[test]
fn a_saved_wallet_hands_the_persons_ticks_to_the_vaults() {
    let view = savings_with(&[]);
    let cx = view.ctx();
    let mut state = came(&cx);
    // The vault's name for the notice: only an opened vault has one (`shelf_of`, on its time).
    let vault = faraday_testkit::open_vault_of(Vec::new())
        .expect("a vault")
        .1;
    let saved = Changed::Vaults(vaults::Changed::WalletSaved(vault, id()));
    let saved = Notice::Shared(&saved);
    let fx = seen(Wallets::notice(&mut state, &saved, &cx));
    assert!(fx.changes.is_empty(), "no tick, nothing to keep");
    let _ = press(
        &mut state,
        &cx,
        Press::Tick {
            wallet: id(),
            key: 1,
        },
    );
    let (vault, _) = kept(seen(Wallets::notice(&mut state, &saved, &cx)));
    let [keep] = vault.as_slice() else {
        panic!("the vaults keep the ticks")
    };
    assert_eq!(keep.policy.same_text(), savings_policy().same_text());
    assert_eq!(keep.from.keys(), savings_policy().keys());
    assert_eq!(keep.ticks, [false, true, false]);
}

/// Invariant: I moved every coin keeps today's date only for a wallet with a relative wait, whose plan an open vault keeps, and with the clock checked; without any one of them the press is refused, and with the clock not checked the card offers to set the time in its place.
/// Regression: A date from a clock the person never set, or one no vault keeps, stands for the day the coins last moved, so a recovery path opens unnoticed.
/// Owner: app
#[test]
fn i_moved_every_coin_needs_a_plan_and_a_checked_clock() {
    // 2026-01-10, midnight UTC.
    let day = 1_767_225_600 + 9 * 86_400;
    let (savings, inheritance) = (&kits()[0], &kits()[8]);
    // Whether a plan is kept and the clock checked; the date noted, and what the card offers.
    for (wallet, plan, clock, date, button) in [
        (
            inheritance,
            true,
            true,
            Some("2026-01-10"),
            Some(Press::Moved(id())),
        ),
        (inheritance, true, false, None, Some(Press::SetTime)),
        (inheritance, false, true, None, None),
        (savings, true, true, None, None),
    ] {
        let shelf = Shelf {
            plan: plan.then_some(KeptPlan { moved: None }),
            ..Shelf::default()
        };
        let mut view = demo_with(&[])
            .with_loaded_wallet(wallet.clone())
            .with_vaults(Box::new(shelf));
        if clock {
            view = view.with_checked_clock(day);
        }
        let cx = view.ctx();
        let mut state = came(&cx);
        let offered = on_the_card(&state, &cx, |_, _, blocks| {
            blocks.iter().find_map(|b| match b {
                Block::Buttons(row) => match &row[0].offered {
                    Offered::Yes(p) => Some(p.clone()),
                    _ => panic!("a button that takes no press"),
                },
                _ => None,
            })
        });
        assert!(offered == button, "{} {plan} {clock}", wallet.id);
        let fx = press(&mut state, &cx, Press::Moved(id()));
        assert_eq!(fx.refused.is_empty(), date.is_some());
        let noted = match fx.outs.as_slice() {
            [Out::Notes(wallet, NoteChange::Moved(on))] if *wallet == id() => Some(on.as_str()),
            [] => None,
            _ => panic!("one note at most"),
        };
        assert_eq!(noted, date);
    }
}

/// Invariant: A wallet whose backup was left part way offers Continue the backup, whose press asks for that backup as it was left; any other wallet offers Back up.
/// Regression: The card read Back up over a backup under way, and its press began another in its place.
/// Owner: app
#[test]
fn a_backup_left_part_way_is_continued_from_the_card() {
    let view = savings_with(&[0]);
    let part_way = savings_with(&[0]).with_backups(|b| b.add_part_way(id()));
    for (view, label, left) in [
        (view, EN.wallets_back_up, false),
        (part_way, EN.backup_flow_continue, true),
    ] {
        let cx = view.ctx();
        let mut state = came(&cx);
        let said = on_the_card(&state, &cx, |card, _, _| {
            let (_, offers) = card.offers.as_ref().expect("What you can do");
            offers
                .iter()
                .find(|o| {
                    matches!(
                        o.press,
                        Press::Act {
                            act: Act::BackUp,
                            ..
                        }
                    )
                })
                .is_some_and(|o| o.label.as_str() == label)
        });
        assert!(said, "{label}");
        let back_up = Press::Act {
            wallet: id(),
            act: Act::BackUp,
        };
        let outs = press(&mut state, &cx, back_up).outs;
        match outs.as_slice() {
            [Out::FinishBackup(w)] if left => assert!(*w == id()),
            [Out::BackUp(w)] if !left => assert!(*w == id()),
            _ => panic!("{label}: another out"),
        }
    }
}
