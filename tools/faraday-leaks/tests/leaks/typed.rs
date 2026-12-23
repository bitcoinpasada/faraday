//! The flows of what is typed (07 TS18): each types a secret of its own where a person would, sees
//! it held, and takes the ways out of that place: Clear, Cancel, the secret used, and a lock with it
//! typed. What a page left for another keeps until the lock is kept by rule (A13), so that is seen
//! held, not gone. A test here takes seconds, as those of `flows.rs` do and for the same reason: the
//! thirteen take 58 s added up (measured in one run of this file, side by side), so one start of
//! the product walks every feature it can.

use std::path::Path;
use std::sync::Arc;

use faraday_device::Press as D;
use faraday_device_product::{AppPress, Page, Press};
use faraday_fixture_adapters::Fixtures;
use faraday_kernel::Tool;
use faraday_pass_field::{Press as Pass, Which};
use faraday_port::Adapters as _;
use faraday_port::bytes::Bytes;
use faraday_port::event::{DevicesFact, Event, Input, Key};
use faraday_port::storage::Carry;
use faraday_present::{FlowPress as F, Pressed as _};
use faraday_runtime::{Runtime, Workers};
use faraday_text::Text;
use faraday_wallets_area::Press as W;

use crate::harness::{self, Run};

/// What the operating system answers every ask for randomness with here.
const RANDOM: [u8; 32] = [9; 32];

/// The second ordinary key of the device product's tests: published in this repository and no
/// sample, so nothing asks about it when it loads.
const WORDS: &str = "tornado ability loud town excuse youth turn twist dynamic fatal law enough";

/// [`WORDS`] as a SeedQR.
const SEEDQR: &str = "183500011057184206322043187818840550066810070599";

/// The numbers of [`WORDS`], as a phrase read keeps its words in memory.
fn numbers() -> Vec<u8> {
    SEEDQR
        .as_bytes()
        .chunks(4)
        .filter_map(|n| core::str::from_utf8(n).ok()?.parse::<u16>().ok())
        .flat_map(u16::to_ne_bytes)
        .collect()
}

struct NoWake;

impl faraday_port::Waker for NoWake {
    fn wake(&self) {}
}

/// The device on the tall display, the system's randomness given, with `inbox` in Files as a lock
/// leaves it.
fn started(inbox: &[(&str, &[u8])]) -> Run {
    started_carrying(Carry {
        inbox: inbox
            .iter()
            .map(|(name, file)| (Text::of(name), Bytes::new(file.to_vec())))
            .collect(),
        outbox: Vec::new(),
        kept: Vec::new(),
    })
}

/// As [`started`], with all a lock left.
fn started_carrying(carry: Carry) -> Run {
    faraday_leak_scan::Leak::arm();
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(480, 2400, 286);
    fixtures.randomness(RANDOM);
    fixtures.carrying(carry);
    let mut run = Run {
        runtime: Box::new(Runtime::new(
            faraday_device_product::Device,
            Arc::new(NoWake),
            Workers::Inline,
        )),
        fixtures,
        wheel_at: faraday_port::values::Point { x: 360, y: 1200 },
    };
    run.runtime.leave_unpainted(true);
    run.settle();
    run
}

/// A control brought into view and touched, and the frames after it drawn.
#[track_caller]
fn press(run: &mut Run, is: impl Fn(&Press) -> bool) {
    run.bring_where(is);
    run.rest();
}

/// `text` typed in the box whose press `is`, touched first.
#[track_caller]
fn type_in(run: &mut Run, is: impl Fn(&Press) -> bool, text: &str) {
    press(run, is);
    typed(run, text);
}

/// `text` typed where the keys go: every key told, then the frames drawn. A frame a key is most of
/// what a flow of typing costs, and nothing here looks between two keys.
fn typed(run: &mut Run, text: &str) {
    for c in text.chars() {
        for effect in run.runtime.event(Event::Input(Input::Key(Key::Char(c)))) {
            run.fixtures.carry(effect);
        }
    }
    run.rest();
}

/// The step flow's Continue, or what stands in its place.
#[track_caller]
fn onward(run: &mut Run) {
    press(run, |p| p.kind() == "faraday-present.Forward");
}

/// The step flow's Cancel, in the bar's More on one column, and its yes where it asks.
#[track_caller]
fn cancel(run: &mut Run) {
    hide_keyboard(run);
    let own = |p: &Press| p.kind() == "faraday-present.Cancel";
    if !run.draws_where(own) {
        run.touch_where(|p| *p == Press::App(AppPress::More));
        run.rest();
    }
    run.touch_where(own);
    run.rest();
    let sure = |p: &Press| p.kind() == "faraday-present.CancelSure";
    if run.draws_where(sure) {
        run.touch_where(sure);
        run.rest();
    }
    assert!(
        !run.draws_where(sure),
        "the flow is not cancelled: it still asks"
    );
}

fn hide_keyboard(run: &mut Run) {
    let hide = |p: &Press| *p == Press::App(AppPress::KeyboardHide);
    if run.draws_where(hide) {
        run.touch_where(hide);
        run.rest();
    }
}

fn wallets(is: impl Fn(&W) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::App(AppPress::Device(D::Wallets(w))) if is(w))
}

fn vaults(is: impl Fn(&faraday_vaults::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::Vaults(v) if is(v))
}

/// Vaults opened from the app's navigation.
fn open_vaults(run: &mut Run) {
    hide_keyboard(run);
    press(run, |p| {
        matches!(p, Press::App(AppPress::Open(Page::Vaults(_))))
    });
}

/// `tool` found by its name in Find a tool, which stands at the head of Tools: most of the catalog is
/// further down than a turn or two of the wheel.
#[track_caller]
fn find_tool(run: &mut Run, name: &str, tool: Tool) {
    hide_keyboard(run);
    press(
        run,
        |p| matches!(p, Press::App(AppPress::Open(Page::Device(d))) if *d == faraday_device::Page::TOOLS),
    );
    // The field keeps what was typed for the tool before.
    let clear = harness::device(D::Tools(faraday_tools_area::Press::Session(
        faraday_present::SessionPress::Search(faraday_present::SearchPress::Clear),
    )));
    if run.draws_where(&clear) {
        press(run, clear);
    }
    typed(run, name);
    press(
        run,
        harness::device(D::Tools(faraday_tools_area::Press::Session(
            faraday_present::SessionPress::Search(faraday_present::SearchPress::Tool(tool)),
        ))),
    );
}

/// Invariant: Text typed to be hashed is not live in any block after Clear; the passphrase typed for a Bitcoin Core wallet after Cancel and once a read has taken it; and neither, typed and left, after a lock.
/// Regression: A calculator's result or the reader's work kept what was typed after the field was emptied, or a page left kept it past the lock.
/// Owner: app
#[test]
fn a_calculators_text_and_a_core_wallets_passphrase() {
    use faraday_core_import::Press as C;
    use faraday_tools_area::Press as T;
    const HASHED: &str = "hashed-by-hand-4711";
    const PHRASE: &str = "Core4711Wallet";
    // Brought in from a stick: a file that may hold a secret is not carried past a lock.
    let kit = std::env::temp_dir().join(format!("leaks-core-{}", std::process::id()));
    let stick = kit.join("stick");
    std::fs::create_dir_all(&stick).expect("the kit folder");
    let wallet = include_bytes!("../../../vectors/core-wallet/encrypted.dat");
    std::fs::write(stick.join("wallet.dat"), wallet).expect("the wallet's file");
    let mut run = crate::flows::copied_in(&kit, Some("wallet.dat"));
    let _ = std::fs::remove_dir_all(&kit);
    harness::watch(&[HASHED.as_bytes(), PHRASE.as_bytes()]);

    find_tool(&mut run, "hashes", Tool::Hashes);
    typed(&mut run, HASHED);
    harness::held_now("the text typed to be hashed", 0);
    press(&mut run, |p| {
        matches!(
            p,
            Press::App(AppPress::Device(D::Tools(T::Calculators(F::Own(
                faraday_calculators::Press::Clear
            )))))
        )
    });
    harness::nothing_live("the text typed to be hashed, after Clear");

    let core =
        |is: fn(&C) -> bool| wallets(move |w| matches!(w, W::CoreImport(F::Own(c)) if is(c)));
    let passphrase = |run: &mut Run| {
        find_tool(run, "bitcoin core", Tool::ReadCoreWallet);
        let file = core(|c| matches!(c, C::File(_)));
        press(run, file);
        type_in(run, core(|c| matches!(c, C::Pass(Pass::Box(_)))), PHRASE);
        harness::held_now("a Core wallet's passphrase", 0);
    };
    passphrase(&mut run);
    cancel(&mut run);
    harness::nothing_live("a Core wallet's passphrase after Cancel");
    passphrase(&mut run);
    onward(&mut run);
    harness::nothing_live("a Core wallet's passphrase once the read took it");
    cancel(&mut run);

    passphrase(&mut run);
    harness::home(&mut run);
    let phrase = harness::copies();
    assert!(phrase > 0, "the page left keeps the passphrase (A13)");
    find_tool(&mut run, "hashes", Tool::Hashes);
    typed(&mut run, HASHED);
    harness::held_now("the text typed to be hashed, beside the passphrase", phrase);
    harness::lock(&mut run);
    harness::nothing_live("a calculator's text and a Core wallet's passphrase after a lock");
}

/// What the devices adapter tells.
fn told(run: &mut Run, fact: DevicesFact) {
    for effect in run.runtime.event(Event::Devices(fact)) {
        run.fixtures.carry(effect);
    }
    run.rest();
}

/// Invariant: The code a new keyboard must type and what it typed are not live in any block once it is unplugged, once it is ignored, or after a lock with its sheet up.
/// Regression: A keyboard decided on stayed in the list of those held back with its letters, or the sheet's code was kept past the lock.
/// Owner: app
#[test]
fn an_unknown_keyboards_code_and_letters() {
    use faraday_port::devices::InputId;
    // Letters no code holds, so none of them is taken for the code's own.
    const LETTERS: &str = "zqgbsz";
    let mut run = started(&[]);
    // The code as the session's randomness makes it: the first answer hashed for this draw.
    let drawn =
        faraday_crypto::sha256(&[&b"faraday fresh"[..], b"faraday input code", &RANDOM].concat());
    let code: String = drawn[..6]
        .iter()
        .map(|b| char::from(b"acdefhjkmnprtvwxy"[usize::from(*b) % 17]))
        .collect();
    harness::watch(&[code.as_bytes()]);
    drop(code);
    let plugged = |run: &mut Run, id: u32| {
        told(
            run,
            DevicesFact::NewInput {
                id: InputId(id),
                name: Text::of("Keyboard"),
                keyboard: true,
                pointer: false,
                touch: false,
            },
        );
        told(run, DevicesFact::Used { id: InputId(id) });
        harness::held_now("the code a new keyboard must type", 0);
    };
    let typed = |run: &mut Run, id: u32| {
        let code = harness::copies();
        harness::watch(&[LETTERS.as_bytes()]);
        for ch in LETTERS.chars() {
            told(
                run,
                DevicesFact::Typed {
                    id: InputId(id),
                    ch,
                },
            );
        }
        harness::held_now("the letters a new keyboard typed", code);
    };
    plugged(&mut run, 1);
    typed(&mut run, 1);
    told(&mut run, DevicesFact::Gone { id: InputId(1) });
    harness::nothing_live("a new keyboard's code and letters once it is unplugged");
    plugged(&mut run, 2);
    typed(&mut run, 2);
    press(
        &mut run,
        harness::device(D::Devices(faraday_devices::Press::Ignore(2))),
    );
    harness::nothing_live("a new keyboard's code and letters once it is ignored");
    plugged(&mut run, 3);
    typed(&mut run, 3);
    harness::lock(&mut run);
    harness::nothing_live("a new keyboard's code and letters after a lock");
}

/// The vault just unlocked is on the screen, its offer to load what it holds put away.
#[track_caller]
fn opened(run: &mut Run) {
    use faraday_vault_contents::Press as C;
    let contents = |is: fn(&C) -> bool| {
        vaults(move |v| matches!(v, faraday_vaults::Press::Contents(c) if is(c)))
    };
    let not_now = contents(|c| matches!(c, C::LoadNotNow));
    if run.draws_where(&not_now) {
        press(run, not_now);
    }
    assert!(
        run.draws_where(contents(|_| true)),
        "the vault is not open: the flow does not reach its contents"
    );
}

/// Invariant: A vault's passphrase typed at Unlock is not live in any block after Back, and once the vault is open only in the one the vault keeps to seal with; a changed one adds none after its Cancel, and neither is live once the vault is sealed under it and closed, nor, half typed, after a lock.
/// Regression: The unlock, the change's dialog or the seal kept the passphrase it was given.
/// Owner: app
#[test]
fn a_vaults_passphrase_and_a_changed_one() {
    use faraday_vault_contents::Press as C;
    const OLD: &str = "Opened4711Once";
    const NEW: &str = "Changed0815Twice";
    let file = faraday_testkit::wallet_text_vault(OLD, "Wallet", "none").expect("the vault");
    let mut run = started(&[("own.kdbx", &file)]);
    drop(file);
    harness::watch(&[OLD.as_bytes(), NEW.as_bytes()]);
    let unlock = |is: fn(&faraday_vault_unlock::Press) -> bool| {
        vaults(move |v| matches!(v, faraday_vaults::Press::Unlock(u) if is(u)))
    };
    let open = |run: &mut Run| {
        press(
            run,
            vaults(|v| {
                matches!(
                    v,
                    faraday_vaults::Press::List(faraday_vault_list::Press::Open(_))
                )
            }),
        );
    };
    let contents = |is: fn(&C) -> bool| {
        vaults(move |v| matches!(v, faraday_vaults::Press::Contents(c) if is(c)))
    };

    open_vaults(&mut run);
    open(&mut run);
    typed(&mut run, OLD);
    harness::held_now("a vault's passphrase", 0);
    press(
        &mut run,
        unlock(|u| matches!(u, faraday_vault_unlock::Press::Back)),
    );
    harness::nothing_live("a vault's passphrase after Back");
    open(&mut run);
    typed(&mut run, OLD);
    let go = unlock(|u| matches!(u, faraday_vault_unlock::Press::Unlock));
    press(&mut run, &go);
    opened(&mut run);
    // An open vault keeps its passphrase to seal with (`docs/VAULT.md`), once.
    let open_vault = 1;
    harness::held_now("the open vault's own passphrase", 0);
    harness::no_more_than("a vault's passphrase once the vault is open", open_vault);

    let changing = |run: &mut Run| {
        press(run, contents(|c| matches!(c, C::ChangePassphrase)));
        type_in(
            run,
            contents(|c| matches!(c, C::RekeyPass(Pass::Box(Which::First)))),
            NEW,
        );
        harness::held_now("a vault's new passphrase", open_vault);
    };
    let again = contents(|c| matches!(c, C::RekeyPass(Pass::Box(Which::Again))));
    changing(&mut run);
    press(&mut run, contents(|c| matches!(c, C::RekeyCancel)));
    harness::no_more_than("a vault's new passphrase after Cancel", open_vault);
    changing(&mut run);
    type_in(&mut run, &again, NEW);
    press(&mut run, contents(|c| matches!(c, C::RekeySave)));
    harness::nothing_live("a vault's new passphrase once the vault is sealed under it");
    typed(&mut run, NEW);
    press(&mut run, &go);
    opened(&mut run);
    harness::no_more_than(
        "the changed passphrase once it opened the vault",
        open_vault,
    );
    changing(&mut run);
    harness::lock(&mut run);
    harness::nothing_live("a vault's new passphrase half typed, after a lock");
}

/// Invariant: The passphrase typed for a new vault is not live in any block after Cancel, once the vault is made, nor after a lock with it typed.
/// Regression: The form, or the seal it asked for, kept the passphrase once the form was gone.
/// Owner: app
#[test]
fn a_new_vaults_passphrase() {
    use faraday_vault_list::{CreatePress, Press as L};
    const PHRASE: &str = "Made4711Fresh";
    let mut run = started(&[]);
    harness::watch(&[PHRASE.as_bytes()]);
    let field = |which: Which| {
        vaults(move |v| {
            *v == faraday_vaults::Press::List(L::Flow(F::Own(CreatePress::Pass(
                0,
                Pass::Box(which),
            ))))
        })
    };
    // With no vault in Files, Vaults opens on the form.
    open_vaults(&mut run);
    type_in(&mut run, field(Which::First), PHRASE);
    harness::held_now("a new vault's passphrase", 0);
    cancel(&mut run);
    harness::nothing_live("a new vault's passphrase after Cancel");
    open_vaults(&mut run);
    type_in(&mut run, field(Which::First), PHRASE);
    type_in(&mut run, field(Which::Again), PHRASE);
    onward(&mut run);
    assert!(
        !run.draws_where(field(Which::First)),
        "the vault is not made: the flow does not reach the seal"
    );
    harness::nothing_live("a new vault's passphrase once the vault is made");
    press(
        &mut run,
        vaults(|v| {
            matches!(
                v,
                faraday_vaults::Press::Unlock(faraday_vault_unlock::Press::Back)
            )
        }),
    );
    press(
        &mut run,
        vaults(|v| matches!(v, faraday_vaults::Press::List(L::Create))),
    );
    type_in(&mut run, field(Which::First), PHRASE);
    harness::held_now("a new vault's passphrase at the lock", 0);
    harness::lock(&mut run);
    harness::nothing_live("a new vault's passphrase after a lock");
}

/// Invariant: The words and the passphrase typed in My seed makes my wallet are not live in any block after Cancel, before the wallet is worked out and after, nor after a lock with them typed.
/// Regression: The check's own key, kept apart from the session's, outlived the check it was made for.
/// Owner: app
#[test]
fn a_seed_checks_words_and_passphrase() {
    use faraday_seed_checks::Press as S;
    const PHRASE: &str = "Compared4711";
    let mut run = started(&[]);
    harness::watch(&[WORDS.as_bytes(), &numbers()]);
    let own = |is: fn(&S) -> bool| {
        move |p: &Press| {
            matches!(p, Press::App(AppPress::Device(D::Checks(
                faraday_checks_area::Press::SeedChecks(F::Own(s))
            ))) if is(s))
        }
    };
    let words = |run: &mut Run| {
        harness::home(run);
        press(
            run,
            harness::device(D::Home(faraday_home::Press::Place(
                faraday_home::Place::Check,
            ))),
        );
        press(
            run,
            harness::device(D::Checks(faraday_checks_area::Press::Check(
                Tool::SeedCheck,
            ))),
        );
        press(
            run,
            own(|s| {
                matches!(s, S::Ways(faraday_ways_in::Press::Form(c))
                    if *c == faraday_forms::Form::Words.code())
            }),
        );
        typed(run, WORDS);
        harness::held_now("the words typed to be checked", 0);
    };
    let phrase = |run: &mut Run| {
        onward(run);
        press(run, own(|s| matches!(s, S::AddPass)));
        harness::held_now("the words, the passphrase to come", 0);
        let before = harness::copies();
        harness::watch(&[PHRASE.as_bytes()]);
        type_in(run, own(|s| *s == S::Pass(Pass::Box(Which::First))), PHRASE);
        harness::held_now("the passphrase typed to be checked", before);
    };
    words(&mut run);
    cancel(&mut run);
    harness::nothing_live("the words typed to be checked, after Cancel");
    words(&mut run);
    phrase(&mut run);
    type_in(
        &mut run,
        own(|s| *s == S::Pass(Pass::Box(Which::Again))),
        PHRASE,
    );
    press(&mut run, own(|s| *s == S::Pass(Pass::Eye)));
    onward(&mut run);
    assert!(
        run.draws_where(own(|s| matches!(s, S::Pick(_)))),
        "the wallet is not worked out: the flow does not reach the check's key"
    );
    cancel(&mut run);
    harness::nothing_live("the words and passphrase checked, after Cancel");
    words(&mut run);
    phrase(&mut run);
    harness::lock(&mut run);
    harness::nothing_live("the words and passphrase typed to be checked, after a lock");
}

/// The Starter's window, whose Transfer the device has not.
struct Window {
    runtime: Box<Runtime<faraday_starter_product::Starter>>,
    fixtures: Fixtures,
}

impl Window {
    fn told(&mut self, event: Option<Event>) {
        let mut next = event;
        for _ in 0..10_000 {
            let mut moved = false;
            while let Some(event) = next.take().or_else(|| self.fixtures.poll()) {
                moved = true;
                for effect in self.runtime.event(event) {
                    self.fixtures.carry(effect);
                }
            }
            for effect in self.runtime.woken() {
                moved = true;
                self.fixtures.carry(effect);
            }
            if !moved {
                break;
            }
        }
        let _ = self.runtime.frame();
    }

    #[track_caller]
    fn touch(&mut self, press: &faraday_starter::Press) {
        let press = faraday_starter_product::Press::Outside(press.clone());
        let hits = self.runtime.hits();
        let Some(hit) = hits.iter().rev().find(|h| h.press == press) else {
            let kinds: Vec<_> = hits.iter().map(|h| h.press.kind()).collect();
            panic!("the control is not on the window: {kinds:?}")
        };
        let at = faraday_port::values::Point {
            x: hit.rect.x + hit.rect.w / 2,
            y: hit.rect.y + hit.rect.h / 2,
        };
        self.fixtures
            .input(&[faraday_fixture_adapters::Scripted::Touch(at)]);
        self.told(None);
        self.fixtures.advance(1000);
        self.told(None);
    }
}

/// Invariant: A text typed in the Starter's Transfer and shown as codes is live no more than the field's own copies once Done puts the codes away, and not at all after Clear.
/// Regression: The codes' page kept the text it was given, or the field kept what Clear took off the screen.
/// Owner: app
#[test]
fn a_text_typed_to_be_sent() {
    use faraday_starter::Press as S;
    const TYPED: &str = "sent to nobody, 4711";
    faraday_leak_scan::Leak::arm();
    let mut fixtures = Fixtures::starter(Path::new(""));
    fixtures.display_of(1280, 800, 160);
    let mut window = Window {
        runtime: Box::new(Runtime::new(
            faraday_starter_product::Starter::new(faraday_starter_product::StarterOptions::plain()),
            Arc::new(NoWake),
            Workers::Inline,
        )),
        fixtures,
    };
    window.told(None);
    harness::watch(&[TYPED.as_bytes()]);
    window.touch(&S::Open(faraday_starter::Page::Tools));
    window.touch(&S::Tool(faraday_starter::Tool::Transfer));
    for c in TYPED.chars() {
        window.told(Some(Event::Input(Input::Key(Key::Char(c)))));
    }
    harness::held_now("the text typed to be sent", 0);
    let field = harness::copies();
    window.touch(&S::Transfer(faraday_transfer::Press::Show));
    window.touch(&S::Scan(faraday_scan::Press::QrDone));
    harness::no_more_than("the text shown as codes, after Done", field);
    window.touch(&S::Transfer(faraday_transfer::Press::Clear));
    harness::nothing_live("the text typed to be sent, after Clear");
}

/// Restore opened from Tools and answered up to its open slot, whose Type the words opens Add a
/// key.
fn restoring(run: &mut Run) {
    use faraday_present::vault_first::VaultPress;
    use faraday_restore::Press as R;
    let own = |is: fn(&R) -> bool| wallets(move |w| matches!(w, W::Restore(F::Own(r)) if is(r)));
    harness::open_tool(run, Tool::RestoreWallet);
    press(run, own(|r| *r == R::Vault(VaultPress::No)));
    press(run, own(|r| *r == R::Kind(0)));
    press(run, own(|r| *r == R::Seeds));
    press(
        run,
        own(|r| {
            matches!(r, R::Ways(faraday_ways_in::Press::Form(c))
                if *c == faraday_forms::Form::Words.code())
        }),
    );
}

/// Invariant: Words and a passphrase typed for Restore's open slot, once added, are live in no more blocks after Restore's Cancel than the session keeps them in, and in none after a lock.
/// Regression: Restore took the seed added for its slot into its own state, where Cancel and the lock did not reach it.
/// Owner: app
#[test]
fn a_seed_typed_for_restores_slot() {
    const PHRASE: &str = "Restored4711";
    let own = |p: Pass| {
        harness::device(D::Keys(faraday_keys_area::Press::AddKey(
            faraday_add_key::Press::Pass(p),
        )))
    };
    let mut run = started(&[]);
    harness::watch(&[WORDS.as_bytes(), &numbers()]);
    restoring(&mut run);
    typed(&mut run, WORDS);
    harness::held_now("the words typed for the slot", 0);
    let words = harness::copies();
    harness::watch(&[PHRASE.as_bytes()]);
    type_in(&mut run, own(Pass::Box(Which::First)), PHRASE);
    harness::held_now("the passphrase typed for the slot", words);
    press(&mut run, own(Pass::Eye));
    type_in(&mut run, own(Pass::Box(Which::Again)), PHRASE);
    press(&mut run, |p| p.kind() == "faraday-add-key.Add");
    harness::held_now("the seed added, which the session keeps", 0);
    let added = harness::copies();
    cancel(&mut run);
    harness::no_more_than("the seed added, after Restore's Cancel", added);
    harness::lock(&mut run);
    harness::nothing_live("the seed added for the slot, after a lock");
}

/// Invariant: The passphrase typed for a seed that Spend from a backup says is not its wallet's is not live in any block after the sheet's Cancel, nor after a lock with it typed; the seed's code read there is not once its sheet is cancelled.
/// Regression: The sheet cancelled left its passphrase, or the seed it was read with, with the tab that asked.
/// Owner: app
#[test]
fn a_passphrase_typed_to_check_a_spend_from_a_backup() {
    use faraday_seeds::Press as Sheet;
    use faraday_spend_backup::Press as B;
    const PHRASE: &str = "Checked4711";
    /// A native SegWit account of another seed, and its description.
    const DESCRIPTION: &str = "wpkh([bf459b98/84h/0h/0h]xpub6CZCBwAz93TuUWXu5bhhDeSYf4xEg7oAmAbNnKmAvX1AgSSmTuQSYMoZ3mUEQ3XFcRsXE1wHDYAdLngWBenoRTP3Zk4LLswexiQAnfMvbDv/<0;1>/*)";
    let own =
        |is: fn(&B) -> bool| wallets(move |w| matches!(w, W::SpendBackup(F::Own(b)) if is(b)));
    let sheet = |is: fn(&Sheet) -> bool| wallets(move |w| matches!(w, W::Seeds(s) if is(s)));
    let mut run = started(&[]);
    run.fixtures.camera(&["Camera"]);
    run.rest();
    harness::open_tool(&mut run, Tool::SpendBackup);
    onward(&mut run);
    let read = |run: &mut Run, code: &str| {
        if !run.fixtures.camera_running() {
            press(run, own(|b| *b == B::Scan));
        }
        run.fixtures.camera_sees_qr(code.as_bytes());
        run.rest();
    };
    harness::watch(&[SEEDQR.as_bytes(), WORDS.as_bytes(), &numbers()]);
    let mine = harness::copies();
    read(&mut run, SEEDQR);
    harness::held_now("the seed read", mine);
    press(&mut run, sheet(|s| *s == Sheet::Cancel));
    harness::no_more_than("the seed read, after its sheet's Cancel", mine);
    read(&mut run, SEEDQR);
    press(&mut run, sheet(|s| *s == Sheet::Plain));
    read(&mut run, DESCRIPTION);

    harness::watch(&[PHRASE.as_bytes()]);
    let entered = |run: &mut Run| {
        press(run, own(|b| matches!(b, B::StrayPass(_))));
        let before = harness::copies();
        type_in(
            run,
            sheet(|s| *s == Sheet::Pass(Pass::Box(Which::First))),
            PHRASE,
        );
        harness::held_now("the passphrase typed for the seed", before);
        before
    };
    let before = entered(&mut run);
    press(&mut run, sheet(|s| *s == Sheet::Cancel));
    harness::no_more_than("the passphrase typed for the seed, after Cancel", before);
    let _ = entered(&mut run);
    harness::lock(&mut run);
    harness::nothing_live("the seed and the passphrase typed for it, after a lock");
}

/// What a lock on Testnet leaves: Settings' Mode asked, and its Lock sheet answered.
fn on_testnet() -> Carry {
    use faraday_settings::{ModeAsked, Press as S};
    let mut run = started(&[]);
    let settings = |p: &Press| matches!(p, Press::App(AppPress::Open(Page::Settings(_))));
    if run.draws_where(settings) {
        press(&mut run, settings);
    } else {
        press(
            &mut run,
            harness::device(D::Home(faraday_home::Press::Place(
                faraday_home::Place::Settings,
            ))),
        );
    }
    press(&mut run, |p| *p == Press::Settings(S::ModeSheet));
    press(&mut run, |p| {
        *p == Press::Settings(S::ModeAsk(ModeAsked::Testnet))
    });
    press(
        &mut run,
        harness::device(D::Power(faraday_power::Press::Lock)),
    );
    let kept = run.fixtures.kept().expect("the lock ended the product");
    let copied = |files: &[(Text, Bytes)]| {
        files
            .iter()
            .map(|(name, file)| (name.clone(), Bytes::new(file.expose().to_vec())))
            .collect()
    };
    Carry {
        inbox: Vec::new(),
        outbox: Vec::new(),
        kept: copied(&kept.kept),
    }
}

/// Invariant: The seed of a MuSig2 round's secret nonces, which this device holds from its first pass until every signer has signed, is not live in any block after the spend's Cancel, nor after a lock with the round open.
/// Regression: The round outlived the spend it was opened for, so a nonce could be signed with again.
/// Owner: app
#[test]
fn a_musig2_rounds_secret_nonces() {
    use faraday_spend::Press as S;
    let mut carry = on_testnet();
    let policy = faraday_testkit::musig_policy().expect("the MuSig2 wallet");
    let vault = faraday_testkit::wallet_vault(
        faraday_testkit::test_seeds()[0].words,
        &policy.to_descriptor_checksummed(),
    )
    .expect("its vault");
    let psbt = faraday_testkit::musig_unsigned().expect("its spend");
    carry.inbox = vec![
        (Text::of("own.kdbx"), Bytes::new(vault)),
        (Text::of("spend.psbt"), Bytes::new(psbt)),
    ];
    let mut run = started_carrying(carry);
    // The seed a pass draws its nonces from: the session's own, hashed with the count of passes.
    for pass in 1..=2u64 {
        let seed = faraday_crypto::sha256(
            &[&b"faraday sign seed"[..], &RANDOM, &pass.to_le_bytes()].concat(),
        );
        harness::watch(&[&seed]);
    }
    open_vaults(&mut run);
    press(
        &mut run,
        vaults(|v| {
            matches!(
                v,
                faraday_vaults::Press::List(faraday_vault_list::Press::Open(_))
            )
        }),
    );
    typed(&mut run, faraday_testkit::VAULT_PASSPHRASE);
    press(
        &mut run,
        vaults(|v| {
            matches!(
                v,
                faraday_vaults::Press::Unlock(faraday_vault_unlock::Press::Unlock)
            )
        }),
    );
    // A vault of one wallet and its seed loads them with nothing asked.
    let round = |run: &mut Run| {
        harness::home(run);
        press(run, |p| {
            matches!(
                p,
                Press::App(AppPress::Device(D::Home(faraday_home::Press::Sign(_))))
            )
        });
        let sign = |p: &Press| {
            matches!(
                p,
                Press::App(AppPress::Device(D::Signing(
                    faraday_signing_area::Press::Spend(F::Own(S::SignHere))
                )))
            )
        };
        for _ in 0..10 {
            if run.draws_where(sign) {
                break;
            }
            onward(run);
        }
        harness::no_more_than("the round's nonces before it is opened", 0);
        press(run, sign);
        harness::held_now("the round's nonces", 0);
    };
    round(&mut run);
    cancel(&mut run);
    harness::nothing_live("the round's nonces after Cancel");
    round(&mut run);
    harness::lock(&mut run);
    harness::nothing_live("the round's nonces after a lock");
}

/// The bytes `raw` that the file was made of, which the app holds itself (`whose`): looked for from
/// here on too, so that the lock is seen to take them. Beside a file's text alone, a lock that
/// dropped nothing would pass.
#[track_caller]
fn holds_beside_the_file(whose: &str, raw: &[u8]) {
    let before = harness::copies();
    harness::watch(&[raw]);
    harness::held_now(whose, before);
}

/// The packets of an armoured certificate, as a vault's record keeps them.
fn packets(armoured: &str) -> Vec<u8> {
    let body: String = armoured
        .lines()
        .skip_while(|l| !l.contains("-----BEGIN PGP"))
        .skip_while(|l| !l.is_empty())
        .skip(1)
        .take_while(|l| !l.starts_with('=') && !l.starts_with("-----"))
        .collect();
    faraday_codec::kef::base64_decode(&body).expect("the armour's body")
}

/// A lock with the secret let out to the Outbox's file whose name ends with `file`: it is there
/// alone.
fn let_out(run: &mut Run, what: &str, file: &str, secret: String) {
    harness::lock(run);
    harness::only_in_the_outbox(run, what, &[file], secret.into_bytes());
}

/// The one vault in Files opened with the test vaults' passphrase, nothing of it loaded, and its
/// first record of `kind` shown.
fn vault_record(run: &mut Run, kind: usize) {
    use faraday_vault_contents::Press as C;
    open_vaults(run);
    press(
        run,
        vaults(|v| {
            matches!(
                v,
                faraday_vaults::Press::List(faraday_vault_list::Press::Open(_))
            )
        }),
    );
    typed(run, faraday_testkit::VAULT_PASSPHRASE);
    press(
        run,
        vaults(|v| {
            matches!(
                v,
                faraday_vaults::Press::Unlock(faraday_vault_unlock::Press::Unlock)
            )
        }),
    );
    let contents = |is: fn(&C) -> bool| {
        vaults(move |v| matches!(v, faraday_vaults::Press::Contents(c) if is(c)))
    };
    opened(run);
    press(
        run,
        vaults(move |v| *v == faraday_vaults::Press::Contents(C::Kind(kind))),
    );
    press(run, contents(|c| matches!(c, C::Item(_))));
}

/// Invariant: The words of a vault's key saved as a file are live in the Outbox alone: with what a lock keeps of it gone, no block holds them.
/// Regression: The popup that names the files, or the write it asked for, kept the words it made them of.
/// Owner: app
#[test]
fn a_vault_keys_words_let_out_to_a_file() {
    use faraday_vault_contents::Press as C;
    let file = faraday_testkit::test_vault().expect("the vault");
    let mut run = started(&[("own.kdbx", &file)]);
    drop(file);
    vault_record(&mut run, 0);
    let words = faraday_testkit::test_seeds()[0].words;
    harness::watch(&[words.as_bytes()]);
    let own = |is: fn(&C) -> bool| {
        vaults(move |v| matches!(v, faraday_vaults::Press::Contents(c) if is(c)))
    };
    // The open vault's record holds them itself.
    let record = harness::copies();
    press(&mut run, own(|c| matches!(c, C::SaveToStick)));
    press(&mut run, own(|c| matches!(c, C::SaveGo)));
    harness::no_more_than("the words, before the hold that lets them out", record);
    harness::hold_where(&mut run, own(|c| matches!(c, C::SaveHold)));
    harness::held_now("a vault key's words let out", record);
    let_out(
        &mut run,
        "a vault key's words let out, after a lock",
        ".txt",
        words.to_owned(),
    );
}

/// Invariant: A GPG key's kept revocation certificate is not live in any block after the Secret out sheet's Cancel; let out, it is live in the Outbox alone.
/// Regression: The sheet cancelled kept the certificate it was offered, or a copy stayed beside the file.
/// Owner: app
#[test]
fn a_kept_revocation_let_out_to_a_file() {
    use faraday_secrets::Press as Out;
    let file = faraday_testkit::gpg_vault().expect("the vault");
    let mut run = started(&[("own.kdbx", &file)]);
    drop(file);
    vault_record(&mut run, 4);
    let text = faraday_testkit::gpg_held_revocation().expect("the certificate");
    harness::watch(&[text.as_bytes()]);
    // The test's own copy is one of those counted.
    let mine = harness::copies();
    let export = vaults(|v| {
        matches!(
            v,
            faraday_vaults::Press::Gpg(faraday_gpg::Press::ExportRevocation)
        )
    });
    let sheet = |p: Out| harness::device(D::Secrets(p));
    press(&mut run, &export);
    harness::held_now("the revocation offered", mine);
    press(&mut run, sheet(Out::Cancel));
    harness::no_more_than("the revocation offered, after Cancel", mine);
    press(&mut run, &export);
    press(&mut run, sheet(Out::Unprotected));
    harness::hold_where(&mut run, sheet(Out::Hold));
    harness::held_now("a kept revocation let out", mine);
    holds_beside_the_file("the open vault's own record of it", &packets(&text));
    let_out(
        &mut run,
        "a kept revocation let out, after a lock",
        ".rev",
        text,
    );
}

/// Invariant: The key file made with a new vault is live, once the vault is made, in the Outbox alone.
/// Regression: The make, or the Unlock page that needs the file next, kept the document past the lock.
/// Owner: app
#[test]
fn a_new_vaults_key_file_let_out() {
    use faraday_vault_list::{CreatePress as C, Press as L};
    const PHRASE: &str = "Made4711Fresh";
    let own = |c: C| vaults(move |v| *v == faraday_vaults::Press::List(L::Flow(F::Own(c.clone()))));
    let mut run = started(&[]);
    // The key as the session's randomness makes it, the first line of its document. A draw is this
    // hash over and over; the key is cut from it after the vault's id and the seal's bytes, 156 in.
    let mut key = faraday_crypto::sha256(&[&b"faraday fresh"[..], b"vault", &RANDOM].concat());
    key.rotate_left(156 % 32);
    let line = key[..16]
        .chunks(4)
        .map(|b| b.iter().map(|b| format!("{b:02X}")).collect::<String>())
        .collect::<Vec<_>>()
        .join(" ");
    harness::watch(&[line.as_bytes()]);
    let mine = harness::copies();
    open_vaults(&mut run);
    press(&mut run, own(C::KeyAsk));
    press(&mut run, own(C::KeyMake));
    for which in [Which::First, Which::Again] {
        type_in(&mut run, own(C::Pass(0, Pass::Box(which))), PHRASE);
    }
    hide_keyboard(&mut run);
    harness::hold_where(&mut run, own(C::GoHold));
    harness::held_now("a new vault's key file", mine);
    holds_beside_the_file("the key the Unlock page takes", &key);
    let_out(
        &mut run,
        "a new vault's key file, after a lock",
        ".keyx",
        line,
    );
}

/// Invariant: A Lightning node's private key let out from its page is not live in any block after the Secret out sheet's Cancel; let out, it is live in the Outbox alone.
/// Regression: The sheet cancelled kept the key it was offered, or a copy stayed beside the file.
/// Owner: app
#[test]
fn a_node_key_let_out_to_a_file() {
    use faraday_lightning::{LightningPress as L, NodeSource};
    use faraday_secrets::Press as Out;
    let mut run = started(&[]);
    harness::add_key(&mut run, WORDS);
    harness::open_tool(&mut run, Tool::LightningNode);
    let own = |is: fn(&L) -> bool| {
        move |p: &Press| {
            matches!(p, Press::App(AppPress::Device(D::Tools(faraday_tools_area::Press::Lightning(
                faraday_lightning::Press::Lightning(F::Own(l))
            )))) if is(l))
        }
    };
    press(&mut run, own(|l| matches!(l, L::Pick(NodeSource::Key(_)))));
    run.ink(true);
    let before = faraday_app_test::ink_texts(run.runtime.seen().ink);
    press(&mut run, own(|l| matches!(l, L::Show)));
    harness::understood(&mut run);
    run.rest();
    let key = faraday_app_test::ink_texts(run.runtime.seen().ink)
        .into_iter()
        .find(|l| !before.contains(l) && l.len() >= 16 && l.bytes().all(|b| b.is_ascii_hexdigit()))
        .expect("the eye draws the key");
    harness::watch(&[key.as_bytes()]);
    drop(before);
    run.ink(false);
    press(&mut run, own(|l| matches!(l, L::Show)));
    // The test's own copy, and none beside it.
    let mine = 1;
    harness::no_more_than("the node key, hidden", mine);
    let sheet = |p: Out| harness::device(D::Secrets(p));
    press(&mut run, own(|l| matches!(l, L::Out)));
    harness::held_now("the node key offered", mine);
    press(&mut run, sheet(Out::Cancel));
    harness::no_more_than("the node key offered, after Cancel", mine);
    press(&mut run, own(|l| matches!(l, L::Out)));
    press(&mut run, sheet(Out::Unprotected));
    harness::hold_where(&mut run, sheet(Out::Hold));
    harness::held_now("a node key let out", mine);
    let raw: Vec<u8> = key
        .as_bytes()
        .chunks_exact(2)
        .filter_map(|two| u8::from_str_radix(core::str::from_utf8(two).ok()?, 16).ok())
        .collect();
    holds_beside_the_file("the node its page found", &raw);
    drop(raw);
    let_out(&mut run, "a node key let out, after a lock", ".txt", key);
}
