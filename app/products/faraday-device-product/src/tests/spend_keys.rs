//! A spend short of a key of its wallet (`docs/WALLETS.md` §4): the ways to type or scan it on
//! Signers and on a single key's Sign, run whole by drawn presses, and the same spend at the same
//! step when the person comes back.

use faraday_present::FlowPress as F;
use faraday_spend::Press as S;
use faraday_strings::EN;
use faraday_ways_in::Press as W;

use super::home_sign_lead::sign_from_home;
use super::*;

/// The small panel, and the display a stick's computer has.
const SIZES: [(u16, u16, u16); 2] = [(480, 640, 286), (1920, 1080, 160)];

pub(super) fn own(p: S) -> impl Fn(&Press) -> bool {
    spend_press(move |s| matches!(s, F::Own(o) if *o == p))
}

fn words() -> S {
    S::Ways(W::Form(faraday_forms::Form::Words.code()))
}

/// Continue touched, a step at a time, until `wanted` is drawn.
pub(super) fn on_to(run: &mut Run, wanted: &impl Fn(&Press) -> bool) {
    let forward = spend_press(|s| matches!(s, F::Forward(_)));
    for _ in 0..30 {
        if run.draws_where(wanted) {
            return;
        }
        run.bring_where(&forward);
        run.rest();
    }
    panic!("not reached: {:?}", run.texts());
}

/// Settings' Remove every key held to its end: no key is left, and the wallets stay.
fn keys_removed(run: &mut Run) {
    go_to(run, faraday_device::Page::Home, faraday_home::Place::Files);
    // The wide display's bar has Settings; the small panel's Home has its tile.
    let bar = Press::App(AppPress::Open(crate::Page::Settings(
        faraday_settings::Page::Settings,
    )));
    if has(run, &bar) {
        run.touch(&bar);
    } else {
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Settings),
        ))));
    }
    run.rest();
    let remove = Press::Settings(faraday_settings::Press::RemoveEvery);
    run.scroll_to(&remove);
    run.touch(&remove);
    run.after_the_slide();
    let hold = faraday_device::Press::Power(faraday_power::Press::RemoveKeys);
    run.hold(&Press::App(AppPress::Device(hold)));
    run.rest();
}

/// A spend of a 2-of-3 wallet, one of whose keys is `ORDINARY`'s, gone through to Signers with the
/// wallet loaded and no key here: the key registered the wallet from the spend and was removed.
/// The key is under `passphrase` where that is not empty.
fn at_signers(run: Run, passphrase: &str) -> Run {
    let mut run = if passphrase.is_empty() {
        key_typed_on(run, ORDINARY)
    } else {
        key_typed_under(run, passphrase)
    };
    run.watch_text();
    sign_from_home(&mut run);
    run.bring_where(own(S::RegisterOpen));
    run.rest();
    run.hold(&Press::App(AppPress::Device(
        faraday_device::Press::Signing(faraday_signing_area::Press::Spend(F::Own(S::RegisterHold))),
    )));
    run.rest();
    keys_removed(&mut run);
    sign_from_home(&mut run);
    on_to(&mut run, &own(words()));
    run
}

/// `ORDINARY` typed on Add a key with `passphrase` in both of its boxes, shown, and added.
fn key_typed_under(mut run: Run, passphrase: &str) -> Run {
    use faraday_pass_field::Which;
    go_to(
        &mut run,
        faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
        faraday_home::Place::Tools,
    );
    let tile = Press::App(AppPress::Device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(faraday_kernel::Tool::AddKey),
    )));
    run.scroll_to(&tile);
    run.touch(&tile);
    run.rest();
    typed(&mut run, ORDINARY);
    for which in [Which::First, Which::Again] {
        run.bring_where(electrum_words::pass_box(which));
        run.rest();
        typed(&mut run, passphrase);
    }
    run.bring_where(electrum_words::eye());
    run.rest();
    run.bring_where(add);
    run.rest();
    run
}

fn shared(passphrase: &str) -> Vec<u8> {
    faraday_testkit::registrable_under(ORDINARY, passphrase)
        .expect("a PSBT with its cosigners' keys")
}

fn signers_on(size: (u16, u16, u16)) -> Run {
    signers_beside(size, Vec::new(), "")
}

/// [`signers_on`] with `files` in the Inbox after the PSBT, the key under `passphrase`.
fn signers_beside(
    (w, h, dpi): (u16, u16, u16),
    files: Vec<(&str, Vec<u8>)>,
    passphrase: &str,
) -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(w, h, dpi);
    fixtures.camera(&["Camera"]);
    let inbox = core::iter::once(("shared.psbt", shared(passphrase)))
        .chain(files)
        .map(|(name, file)| {
            let bytes = faraday_port::bytes::Bytes::new(file);
            (faraday_text::Text::of(name), bytes)
        })
        .collect();
    fixtures.carrying(faraday_port::storage::Carry {
        inbox,
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    at_signers(Run::start_with(fixtures, w, h), passphrase)
}

fn spend_page() -> (&'static str, u32) {
    let at = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Spend,
    ));
    (at.scope, at.n)
}

fn entry_page() -> (&'static str, u32) {
    let at = faraday_device::anchor(faraday_device::Page::Keys(faraday_keys_area::Page::Entry));
    (at.scope, at.n)
}

fn typed(run: &mut Run, words: &str) {
    for c in words.chars() {
        run.input(Input::Key(faraday_port::event::Key::Char(c)));
    }
    run.rest();
}

fn add(p: &Press) -> bool {
    p.kind() == "faraday-add-key.Add"
}

fn shows(run: &Run, want: &str) -> bool {
    run.texts().join(" ").contains(want)
}

/// Whether the page says `want`, above or below what is in view, scrolled to as a person does.
fn reads(run: &mut Run, want: &str) -> bool {
    for i in 0..60 {
        if shows(run, want) {
            return true;
        }
        run.input(Input::Wheel {
            at: run.over_the_page(240, 200),
            dx: 0,
            dy: if i < 30 { -40 } else { 40 },
        });
        run.rest();
    }
    false
}

/// How a person brings the key.
#[derive(Clone, Copy, PartialEq)]
enum By {
    /// Its words typed, and the button.
    Button,
    /// Its words typed, and Enter.
    Enter,
    /// Its SeedQR shown to the camera.
    Camera,
}

/// Invariant: From Signers of a spend short of a key, Back from Add a key and Cancel of the key scanner come back to the same spend still on Signers; the key typed (by the button or by Enter), or its SeedQR scanned, loads, and Signers stands with its row signing here and how many more are needed said; the scanner, with another key still wanted, has the camera on for it.
/// Regression: Signers of a spend short of a key had no way to bring one, or the person came back to another step, or the camera closed after the first of two keys.
/// Owner: app
#[test]
fn a_key_brought_from_signers_comes_back_to_the_same_step() {
    for (size, by) in [
        (SIZES[0], By::Button),
        (SIZES[1], By::Enter),
        (SIZES[0], By::Camera),
        (SIZES[1], By::Camera),
    ] {
        let mut run = signers_on(size);
        assert!(shows(&run, EN.step_not_here), "{:?}", run.texts());
        if by == By::Camera {
            run.bring_where(own(S::Ways(W::Scan)));
            run.rest();
            assert!(run.fixtures.camera_running(), "{size:?}: the camera is on");
            assert!(shows(&run, "Scan a key for "), "{:?}", run.texts());
            // The seed of `ORDINARY`, as a SeedQR.
            let seedqr = super::home_scan::SEEDQR.as_bytes();
            run.fixtures.camera_sees_qr(seedqr);
            run.rest();
            assert!(run.fixtures.camera_running(), "on for the next key");
            assert!(shows(&run, " added \u{b7} 1 more"), "{:?}", run.texts());
            run.touch_where(|p| p.kind() == "faraday-scan.Cancel");
            run.rest();
            assert!(!run.fixtures.camera_running(), "Cancel ends it");
        } else {
            run.bring_where(own(words()));
            run.rest();
            assert_eq!(run.page(), entry_page(), "{size:?}: Add a key opened");
            run.input(Input::Back);
            run.rest();
            assert_eq!(run.page(), spend_page(), "{size:?}: Back");
            assert!(run.draws_where(own(words())), "{size:?}: still on Signers");
            run.bring_where(own(words()));
            run.rest();
            typed(&mut run, ORDINARY);
            if by == By::Enter {
                run.input(Input::Key(faraday_port::event::Key::Enter));
            } else {
                run.bring_where(add);
            }
            run.rest();
            assert!(shows(&run, " added \u{b7} 1 more"), "{:?}", run.texts());
        }
        assert_eq!(run.page(), spend_page(), "{size:?}: the key here");
        assert!(run.draws_where(own(words())), "{size:?}: still on Signers");
        assert!(shows(&run, EN.step_signs_here), "{:?}", run.texts());
    }
}

/// How many of the spend's rows say a key is not here.
fn not_here(run: &Run) -> usize {
    run.texts()
        .iter()
        .filter(|t| *t == EN.step_not_here)
        .count()
}

/// Invariant: The words of a key that is none of the wallet's, typed from Signers, are refused in the form's own words and load nothing; after Back the spend stands on Signers as it was, with nothing of that key left on Add a key, which opened for itself takes it.
/// Regression: Add a key opened for a spend took any key, or stayed open for that wallet after the person left it, its refused words still typed.
/// Owner: app
#[test]
fn a_key_that_is_not_the_wallets_is_refused_and_dropped() {
    for size in SIZES {
        let mut run = signers_on(size);
        let before = not_here(&run);
        run.bring_where(own(words()));
        run.rest();
        typed(&mut run, ORDINARY_TOO);
        run.bring_where(add);
        run.rest();
        assert_eq!(run.page(), entry_page(), "{size:?}: refused on its page");
        assert!(
            reads(&mut run, "These words give ") && shows(&run, ", not a key of "),
            "{size:?}: {:?}",
            run.texts()
        );
        run.input(Input::Back);
        run.rest();
        assert_eq!(run.page(), spend_page(), "{size:?}: Back");
        assert!(run.draws_where(own(words())), "{size:?}: still on Signers");
        assert_eq!(not_here(&run), before, "{size:?}: no key came");
        assert!(!shows(&run, EN.step_signs_here), "{:?}", run.texts());

        // Add a key opened for itself holds nothing of it and takes any key.
        let mut run = key_typed_on(run, ORDINARY_TOO);
        assert!(!shows(&run, ", not a key of "), "{:?}", run.texts());
        assert_ne!(run.page(), entry_page(), "{size:?}: it loaded");
        run.rest();
    }
}

/// Invariant: Scan a key on Signers opens the camera titled for the wallet; a SeedQR of one of its missing keys loads it, the camera on for the next key, and Cancel is back on Signers with its row signing here and what is still needed said; a seed of another key is named as none of the wallet's and asked for a passphrase, and its Cancel leaves the spend as it was.
/// Regression: Signers had no scan of a key, or the scan took any seed as a key of the wallet.
/// Owner: app
#[test]
fn a_key_scanned_from_signers_comes_back_to_the_same_step() {
    for size in SIZES {
        let mut run = signers_on(size);
        let before = not_here(&run);
        run.bring_where(own(S::Ways(W::Scan)));
        run.rest();
        assert!(run.fixtures.camera_running(), "{size:?}: the camera is on");
        assert!(shows(&run, "Scan a key for "), "{:?}", run.texts());
        for key in ["Key 1 \u{b7} ", "Key 2 \u{b7} "] {
            assert!(shows(&run, key), "{size:?}: {key}: {:?}", run.texts());
        }

        run.fixtures.camera_sees_qr(ORDINARY_TOO.as_bytes());
        run.rest();
        assert!(!run.fixtures.camera_running(), "{size:?}: it was read");
        assert!(shows(&run, " is not one of "), "{:?}", run.texts());
        run.touch_where(super::home_scan::seed_sheet(|s| {
            *s == faraday_seeds::Press::Cancel
        }));
        run.rest();
        assert_eq!(run.page(), spend_page());
        assert_eq!(not_here(&run), before, "{size:?}: no key came");

        run.bring_where(own(S::Ways(W::Scan)));
        run.rest();
        // The seed of `ORDINARY`, as a SeedQR.
        run.fixtures
            .camera_sees_qr(super::home_scan::SEEDQR.as_bytes());
        run.rest();
        assert!(
            run.fixtures.camera_running(),
            "{size:?}: on for the next key"
        );
        run.touch_where(|p| p.kind() == "faraday-scan.Cancel");
        run.rest();
        assert_eq!(run.page(), spend_page(), "{size:?}");
        assert!(shows(&run, EN.step_signs_here), "{:?}", run.texts());
        assert!(shows(&run, " added \u{b7} 1 more"), "{:?}", run.texts());
    }
}

/// Invariant: On Sign of a single key's spend whose key is not here, the ways to bring it are drawn, Other forms among them; the key typed there comes back to Sign of the same spend with the ways gone, Review is owed again for the key it never showed, and once it is gone through the key signs and Finish stands.
/// Regression: Sign said no key of this session signs and offered nothing to do about it.
/// Owner: app
#[test]
fn a_single_key_typed_from_sign_comes_back_and_signs() {
    let cameras: [&[&str]; 2] = [&[], &["Camera"]];
    for seen in cameras {
        let mut run = with_a_wallet_and_its_psbt_in_the_inbox_seen_by(seen).0;
        keys_removed(&mut run);
        sign_from_home(&mut run);
        on_to(&mut run, &own(words()));
        assert!(shows(&run, EN.step_no_signing_key), "{:?}", run.texts());
        run.bring_where(own(S::Ways(W::OtherForms)));
        run.rest();
        let slip39 = faraday_forms::Form::Slip39.code();
        run.bring_where(own(S::Ways(W::Form(slip39))));
        run.rest();
        assert_eq!(run.page(), entry_page(), "a form opens Add a key");
        run.input(Input::Back);
        run.rest();
        assert_eq!(run.page(), spend_page(), "Back");
        run.bring_where(own(words()));
        run.rest();
        typed(&mut run, ORDINARY);
        run.bring_where(add);
        run.rest();
        assert_eq!(run.page(), spend_page(), "the key added");
        let page = run.page_lines().join(" ");
        assert!(!page.contains(EN.step_no_signing_key), "{page}");
        // Review never showed this key, so it is owed again: Sign says so and opens it.
        run.bring_where(own(S::SignHere));
        run.rest();
        let owed = faraday_strings::fill(EN.primary_finish_step, &["2"]);
        assert!(shows(&run, &owed), "{:?}", run.texts());
        on_to(&mut run, &own(S::SignHere));
        run.bring_where(own(S::SignHere));
        run.rest();
        // Signing goes on to Finish by itself; its Continue is Done, which would leave.
        let page = run.page_lines().join(" ");
        assert!(page.contains(EN.step_finished_transaction), "{page}");
        run.bring_where(own(S::QrSigned));
    }
}

/// Invariant: While a stick is in, the ways on Signers are drawn refused over the line that says to remove it, and a press opens nothing; once it is out they open again.
/// Regression: A way to bring a key opened Add a key while a stick was in, where no key loads, and the card did not say why.
/// Owner: app
#[test]
fn the_ways_wait_while_a_stick_is_in() {
    let kit = super::Kit::with_an_empty_stick();
    let stick = faraday_port::storage::StickId(faraday_text::Text::of("stick"));
    let put = |run: &mut Run, in_: bool| {
        run.fixtures
            .input(&[faraday_fixture_adapters::Scripted::Stick(
                stick.clone(),
                in_,
            )]);
        run.settle();
        run.rest();
    };
    let (w, h, dpi) = SIZES[0];
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(w, h, dpi);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: vec![(
            faraday_text::Text::of("shared.psbt"),
            faraday_port::bytes::Bytes::new(shared("")),
        )],
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, w, h);
    put(&mut run, false);
    let mut run = at_signers(run, "");
    put(&mut run, true);
    // The stick asks for a lock; Cancel keeps the session, with the stick in.
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Away,
    ))));
    run.rest();
    let line = EN.step_remove_the_first.replace("{}", "");
    let waits = line.split_whitespace().next().unwrap_or_default();
    assert!(shows(&run, waits), "{:?}", run.texts());
    run.bring_where(own(words()));
    run.rest();
    assert_eq!(run.page(), spend_page(), "nothing opened");
    put(&mut run, false);
    run.bring_where(own(words()));
    run.rest();
    assert_eq!(run.page(), entry_page(), "the stick out, it opens");
}

/// The vault of `ORDINARY`'s key alone, as a file of this name.
fn key_vault() -> Vec<(&'static str, Vec<u8>)> {
    let vault = faraday_testkit::key_vault(ORDINARY).expect("a vault of one key");
    vec![("vault.kdbx", vault)]
}

fn unlock(p: &Press) -> bool {
    spend_press(|s| matches!(s, F::Own(S::Unlock(_))))(p)
}

fn load(p: &Press) -> bool {
    spend_press(|s| matches!(s, F::Own(S::LoadFromVault(_))))(p)
}

/// Unlock touched, left by Back and by Escape and touched again: the spend stands as it was
/// between. Then the vault's passphrase typed, and Enter or the button.
fn unlocked_and_back(run: &mut Run, enter: bool) {
    let page = |n: usize| {
        let at = faraday_vaults::ANCHORS[n];
        (at.scope, at.n)
    };
    for leave in [Input::Back, Input::Key(faraday_port::event::Key::Escape)] {
        let said = format!("{leave:?}");
        run.bring_where(unlock);
        run.rest();
        assert_eq!(run.page(), page(1), "Unlock opened");
        if matches!(leave, Input::Key(_)) {
            // Unlock opens with the typing in its box: Escape leaves the box, then the page
            // (04 §12.6.7).
            run.input(Input::Key(faraday_port::event::Key::Escape));
            run.rest();
            assert_eq!(run.page(), page(1), "{said}: the first leaves the box only");
        }
        run.input(leave);
        run.rest();
        assert_eq!(run.page(), spend_page(), "{said}");
        assert!(
            reads(run, EN.entry_type_the_words),
            "{said}: the step it was left on"
        );
        assert!(
            !run.page_lines()
                .iter()
                .any(|l| l == EN.step_load_from_vault),
            "{said}: the vault is locked"
        );
    }
    run.bring_where(unlock);
    run.rest();
    run.typed(faraday_testkit::VAULT_PASSPHRASE);
    if enter {
        run.input(Input::Key(faraday_port::event::Key::Enter));
    } else {
        run.bring_where(|p| {
            matches!(
                p,
                Press::Vaults(faraday_vaults::Press::Unlock(
                    faraday_vault_unlock::Press::Unlock
                ))
            )
        });
    }
    run.rest();
    assert_eq!(run.page(), spend_page(), "the vault open");
    let page = run.page_lines().join(" ");
    assert!(
        page.contains(EN.entry_type_the_words),
        "the step it was left on: {page}"
    );
    assert!(
        !page.contains("Unlock vault.kdbx"),
        "no vault is left to unlock: {page}"
    );
}

/// Invariant: On Signers of a spend short of a key, Unlock by the vault file's name opens Unlock on it, from which Back, and the passphrase by the button or by Enter, come back to the same spend still on Signers; the missing key the vault keeps then loads from its row, which signs here, the note naming the vault.
/// Regression: Signers offered no vault, or the person was left on the vault's contents with the spend to find again.
/// Owner: app
#[test]
fn a_vault_unlocked_from_signers_comes_back_and_loads_the_missing_key() {
    for (size, enter) in [(SIZES[0], false), (SIZES[1], true)] {
        let mut run = signers_beside(size, key_vault(), "");
        assert!(reads(&mut run, "Unlock vault.kdbx"), "{size:?}");
        unlocked_and_back(&mut run, enter);
        run.bring_where(load);
        run.rest();
        assert_eq!(run.page(), spend_page(), "{size:?}");
        assert!(shows(&run, " loaded from Key vault"), "{:?}", run.texts());
        let page = run.page_lines().join(" ");
        assert!(page.contains(EN.step_signs_here), "{size:?}: {page}");
        assert!(!page.contains(EN.step_load_from_vault), "{size:?}: {page}");
        assert!(
            page.contains(EN.step_not_here),
            "{size:?}, the others: {page}"
        );
    }
}

/// Invariant: On Sign of a single key's spend whose key is not here, the vault file held is opened by its name and the person comes back to Sign, where Load from vault brings the key and the ways go; with no vault file held, Open a vault shows the vaults.
/// Regression: Sign offered no vault for its key, or a vault opened from it did not lead back.
/// Owner: app
#[test]
fn a_single_keys_vault_opened_from_sign_comes_back_and_loads_it() {
    let at_sign = |files| {
        let mut run = with_a_wallet_its_psbt_and(&[], files).0;
        keys_removed(&mut run);
        sign_from_home(&mut run);
        on_to(&mut run, &own(words()));
        run
    };
    let mut run = at_sign(key_vault());
    assert!(!run.draws_where(own(S::OpenVaults)), "a vault is held");
    unlocked_and_back(&mut run, false);
    run.bring_where(load);
    run.rest();
    assert_eq!(run.page(), spend_page(), "the key loaded");
    let page = run.page_lines().join(" ");
    assert!(!page.contains(EN.step_no_signing_key), "{page}");
    assert!(!run.draws_where(load) && !run.draws_where(own(words())));

    let mut run = at_sign(Vec::new());
    run.bring_where(own(S::OpenVaults));
    run.rest();
    let vaults = faraday_vaults::ANCHORS[0];
    assert_eq!(run.page(), (vaults.scope, vaults.n), "Open a vault");
}

/// Invariant: On Signers of a spend short of a key, with an open vault that keeps its seed without the passphrase the wallet uses, Load with a passphrase on the key's row asks for it over the spend; Escape and Cancel come back to Signers with nothing loaded, a passphrase that gives another key loads nothing and says so with the field empty for another, and the right one, by the button or by Enter, loads the key, which signs here.
/// Regression: The seed could not be used from the spend, the sheet's Cancel did nothing, or a wrong passphrase closed it or loaded another key.
/// Owner: app
#[test]
fn a_seed_kept_without_its_passphrase_loads_with_it_from_signers() {
    use faraday_vault_contents::Press as C;
    let sheet =
        |p: C| move |q: &Press| *q == Press::Vaults(faraday_vaults::Press::Contents(p.clone()));
    let with = own(S::LoadWithPassphrase);
    for (size, enter) in [(SIZES[0], false), (SIZES[1], true)] {
        let mut run = signers_beside(size, key_vault(), "Blue Moon");
        assert!(
            !run.page_lines()
                .join(" ")
                .contains(EN.vault_load_with_a_passphrase)
        );
        unlocked_and_back(&mut run, enter);
        for leave in 0..2 {
            run.bring_where(&with);
            run.rest();
            assert!(shows(&run, EN.pass_seeds_passphrase), "{:?}", run.texts());
            if leave == 0 {
                run.input(Input::Key(faraday_port::event::Key::Escape));
            } else {
                run.bring_where(sheet(C::PassCancel));
            }
            run.rest();
            assert_eq!(run.page(), spend_page(), "{size:?}");
            assert!(!shows(&run, EN.pass_seeds_passphrase), "{size:?}: closed");
        }
        run.bring_where(&with);
        run.rest();
        let press_load = |run: &mut Run, text: &str| {
            typed(run, text);
            if enter {
                run.input(Input::Key(faraday_port::event::Key::Enter));
            } else {
                run.bring_where(sheet(C::PassLoad));
            }
            run.rest();
        };
        press_load(&mut run, "Red Moon");
        assert!(shows(&run, "not a key of"), "{:?}", run.texts());
        assert!(shows(&run, EN.pass_seeds_passphrase), "{size:?}: it stays");
        press_load(&mut run, "Blue Moon");
        assert_eq!(run.page(), spend_page(), "{size:?}");
        assert!(!shows(&run, EN.pass_seeds_passphrase), "{:?}", run.texts());
        let page = run.page_lines().join(" ");
        assert!(page.contains(EN.step_signs_here), "{size:?}: {page}");
    }
}

/// A press of the read card's way over at `i`.
fn way_over(i: usize) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Scan(
            faraday_scan::Press::Go(n)
        ))) if *n == i)
    }
}

/// The key scanner of a spend short of a key, the Krux code `code` read by it.
fn krux_code_carded(size: (u16, u16, u16), code: &[u8]) -> Run {
    let mut run = signers_on(size);
    run.bring_where(own(S::Ways(W::Scan)));
    run.rest();
    run.fixtures.camera_sees_qr(code);
    run.rest();
    assert!(!run.fixtures.camera_running(), "the card stands");
    run
}

/// Invariant: A Krux code read by Scan a key on Signers stands as its card, and Open on the card asks its passphrase: Cancel there comes back to Signers with nothing loaded, and the passphrase loads the key it held for that wallet, the camera on for the next key, as a SeedQR read there does.
/// Regression: The card had no way on, so a key kept in a Krux code could not be scanned for a spend; or its seed opened the seed sheet for no wallet (main 30d954098).
/// Owner: app
#[test]
fn a_krux_code_scanned_from_signers_opens_from_its_card() {
    for size in SIZES {
        let mut run = krux_code_carded(size, &super::krux_sheet::code());
        run.touch_where(way_over(1));
        run.rest();
        run.touch_where(super::krux_sheet::sheet(|k| {
            *k == faraday_krux::Press::CancelRead
        }));
        run.rest();
        assert_eq!(run.page(), spend_page(), "{size:?}: Cancel");
        assert!(run.draws_where(own(words())), "{size:?}: still on Signers");
        assert!(!shows(&run, EN.step_signs_here), "{:?}", run.texts());
        run.bring_where(own(S::Ways(W::Scan)));
        run.rest();
        run.fixtures.camera_sees_qr(&super::krux_sheet::code());
        run.rest();
        run.touch_where(way_over(1));
        run.rest();
        super::krux_sheet::opened_with(&mut run, super::krux_sheet::PASSPHRASE);
        assert!(
            run.fixtures.camera_running(),
            "{size:?}: on for the next key: {:?}",
            run.texts()
        );
        run.touch_where(|p| p.kind() == "faraday-scan.Cancel");
        run.rest();
        assert_eq!(run.page(), spend_page(), "{size:?}");
        assert!(shows(&run, EN.step_signs_here), "{:?}", run.texts());
    }
}

/// Invariant: Not encrypted on a Krux code's card puts up the card of an unknown code on the same scanner, which does not offer to open it, and its Keep files the code, says so and leaves the spend as it was.
/// Regression: The press ended the scan with nothing said, or the card offered the code as a new Krux code without end.
/// Owner: app
#[test]
fn a_krux_code_said_not_encrypted_is_carded_as_unknown() {
    // As text, which the card keeps; the same code's raw bytes are nothing Faraday reads.
    let text = faraday_codec::kef::base43_encode(&super::krux_sheet::code());
    let mut run = krux_code_carded(SIZES[0], text.as_bytes());
    run.touch_where(way_over(0));
    run.rest();
    let texts = run.texts();
    assert!(texts.iter().any(|t| t == EN.read_text), "{texts:?}");
    assert!(!texts.iter().any(|t| t == EN.kef_open), "{texts:?}");
    run.touch_where(way_over(0));
    run.rest();
    let said = faraday_strings::fill(EN.scanned_is_in_files, &["scanned.txt"]);
    assert!(run.texts().contains(&said), "{:?}", run.texts());
    assert_eq!(run.page(), spend_page());
}

/// Invariant: A public key a Krux code held, opened from Signers' key scanner, is filed and said by its name, and the spend stays on show, still on Signers.
/// Regression: Filing the key opened Files, so the person was taken out of the spend (main's `scan_landed` stayed on it).
/// Owner: app
#[test]
fn a_public_key_a_code_held_leaves_the_spend_on_show() {
    let held = super::krux_contents::sealed(super::spend_backup::COSIGNERS[0].as_bytes());
    let mut run = krux_code_carded(SIZES[0], &held);
    run.touch_where(way_over(1));
    run.rest();
    super::krux_sheet::opened_with(&mut run, super::krux_sheet::PASSPHRASE);
    let said = faraday_strings::fill(EN.scanned_is_in_files, &["scanned.txt"]);
    assert!(run.texts().contains(&said), "{:?}", run.texts());
    assert_eq!(run.page(), spend_page());
    assert!(run.draws_where(own(words())), "still on Signers");
}
