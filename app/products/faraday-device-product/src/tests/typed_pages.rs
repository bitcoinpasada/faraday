//! Every page with a field to type in brings the on-screen keyboard up on the Pi's panel, which has
//! no other way to type, and a key pressed on it types in the field; with a stick in, a field that
//! holds a secret takes none.

#![cfg(test)]

use faraday_boot_import::Press as Import;
use faraday_codex_shares::Press as Sheet;
use faraday_create::Press as Make;
use faraday_files_area::FilesPress as Files;
use faraday_guide_sheet::Press as Guide;
use faraday_kernel::Tool;
use faraday_ots_check::Press as Ots;
use faraday_port::event::{Input, Key, KeyBy, Typed};
use faraday_present::{FlowPress as F, Pressed as _};
use faraday_randomness::Pad;
use faraday_randomness::Press as Random;
use faraday_tools_area::Press as Tools;
use faraday_vault_list::CreatePress as Create;

use super::add_randomness_menu::{add_randomness, open_menu};
use super::decode_ways::{decode, open_decode, with_inbox_bytes};
use super::messages_ways::open_by_search;
use super::stick_secrets::{plug, with_a_stick_at_hand};
use super::{
    KeysPress, Kit, ORDINARY, Run, at_child_value, create_press, files_press, keys_press, open_keys_page,
    sign_press, vanity_press, vanity_searched, with_typed,
};
use crate::{AppPress, Press};

/// The on-screen keyboard's key `c`.
fn osk(t: &Typed, c: char) -> bool {
    t.by == KeyBy::Screen && t.key == Key::Char(c)
}

/// A press of the Tools area whose press `is`.
fn tools(is: impl Fn(&Tools) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::App(AppPress::Device(faraday_device::Press::Tools(t))) if is(t))
}

/// The calculators' field's key `c`.
fn calculator_key(c: char) -> impl Fn(&Press) -> bool {
    tools(
        move |t| matches!(t, Tools::Calculators(F::Own(faraday_calculators::Press::FieldKey(t))) if osk(t, c)),
    )
}

/// The key `osk` finds on the drawn keyboard, pressed: the page's text changes by it.
fn types(run: &mut Run, page: &str, osk: impl Fn(&Press) -> bool) {
    assert!(
        run.draws_where(&osk),
        "{page}: the keyboard is up: {:?}",
        run.texts()
    );
    let before = run.texts();
    run.touch_where(&osk);
    run.rest();
    assert_ne!(before, run.texts(), "{page}: the key typed in the field");
}

/// Invariant: On the Pi's panel the field of Vanity, Child keys and Convert's Check my copy raises the on-screen keyboard, and a key pressed on it types in the field.
/// Regression: The field declared no route for its keys, so no keyboard rose and nothing could be typed in it on a panel with no other keyboard.
/// Owner: app
#[test]
fn a_keys_pages_field_raises_the_keyboard_and_takes_its_keys() {
    let mut run = with_typed(ORDINARY);
    run.watch_text();
    open_keys_page(&mut run, Tool::Vanity);
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::Vanity(F::Own(faraday_vanity::Press::Key(_))))
    }));
    run.touch(&vanity_press(faraday_vanity::Press::Dial(1)));
    run.touch(&vanity_press(faraday_vanity::Press::Script(2)));
    run.rest();
    types(
        &mut run,
        "Vanity",
        keys_press(
            |k| matches!(k, KeysPress::Vanity(F::Own(faraday_vanity::Press::FieldKey(t))) if osk(t, 'q')),
        ),
    );

    let mut run = with_typed(ORDINARY);
    run.watch_text();
    open_keys_page(&mut run, Tool::Bip85);
    at_child_value(&mut run, 0);
    run.input(Input::Back);
    run.rest();
    types(
        &mut run,
        "Child keys",
        keys_press(
            |k| matches!(k, KeysPress::Bip85(F::Own(faraday_bip85::Press::FieldKey(t))) if osk(t, '7')),
        ),
    );

    let mut run = with_typed(ORDINARY);
    run.watch_text();
    open_keys_page(&mut run, Tool::Convert);
    run.touch_where(keys_press(|k| {
        matches!(
            k,
            KeysPress::Convert(F::Own(faraday_convert::Press::Key(_)))
        )
    }));
    run.rest();
    for press in [
        faraday_convert::Press::To(faraday_convert::Target::HexEntropy.place()),
        faraday_convert::Press::Check,
    ] {
        run.bring_where(keys_press(|k| {
            *k == KeysPress::Convert(F::Own(press.clone()))
        }));
        run.rest();
    }
    types(
        &mut run,
        "Check my copy",
        keys_press(
            |k| matches!(k, KeysPress::Convert(F::Own(faraday_convert::Press::CopyKey(t))) if osk(t, 'a')),
        ),
    );
}

/// Invariant: On the Pi's panel Type a key on Make a new wallet's Keys card raises the on-screen keyboard, a key pressed on it types in the field, and Use this key is in reach over it.
/// Regression: The field declared no route for its keys, so no keyboard rose and a cosigner's key could not be typed on a panel with no other keyboard.
/// Owner: app
#[test]
fn a_cosigners_key_is_typed_on_the_on_screen_keyboard() {
    let mut run = Run::start();
    run.watch_text();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    for press in [
        Make::Vault(faraday_present::vault_first::VaultPress::No),
        Make::Kind(faraday_create::NewKind::Multi.index()),
    ] {
        run.touch(&create_press(press));
        run.rest();
    }
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
    run.bring_where(|p| *p == create_press(Make::XpubOpen(0)));
    run.rest();
    types(&mut run, "a cosigner's key", |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Create(F::Own(Make::XpubKey(t)))
        ))) if osk(t, 'x'))
    });
    run.bring_where(|p| *p == create_press(Make::XpubTake));
}

/// Invariant: On the Pi's panel a new codex32 set's identifier raises the on-screen keyboard, and a key pressed on it is the identifier's, as the typed dice of Add randomness do; the rolls of Make a new vault's dice entry leave its faces in view until their box is pressed, which brings the keyboard up, and its 3 is a roll.
/// Regression: None of them declared a route for its keys, so an identifier could only be suggested and rolls only pressed on a panel with no other keyboard.
/// Owner: app
#[test]
fn the_worksheets_identifier_and_the_rolls_are_typed_on_the_on_screen_keyboard() {
    let mut run = with_typed(ORDINARY);
    run.watch_text();
    open_keys_page(&mut run, Tool::NewKey);
    run.touch_where(keys_press(|k| {
        matches!(k, KeysPress::KeyGen(F::Own(faraday_keygen::Press::Start(i)))
            if *i == faraday_keygen::Start::Make(faraday_forms::Form::Codex32).index())
    }));
    run.rest();
    super::sheet_step(&mut run, Sheet::Next);
    let sheet = |is: fn(&Sheet) -> bool| {
        keys_press(move |k| matches!(k, KeysPress::CodexShares(s) if is(s)))
    };
    run.bring_where(sheet(|s| *s == Sheet::Identifier));
    run.rest();
    let before = run.texts();
    for key in [
        sheet(|s| matches!(s, Sheet::IdentifierKey(t) if osk(t, 'n'))),
        sheet(|s| matches!(s, Sheet::IdentifierKey(t) if osk(t, 'a'))),
        sheet(|s| matches!(s, Sheet::IdentifierKey(t) if osk(t, 'm'))),
        sheet(|s| matches!(s, Sheet::IdentifierKey(t) if osk(t, 'e'))),
    ] {
        assert!(
            run.draws_where(&key),
            "the keyboard is up: {:?}",
            run.texts()
        );
        run.touch_where(&key);
        run.rest();
    }
    assert_ne!(before, run.texts(), "the identifier is typed");
    // Continue is in reach over the keyboard.
    run.bring_where(sheet(|s| *s == Sheet::Next));
    run.rest();
    assert!(
        run.draws_where(sheet(|s| *s == Sheet::Way(0))),
        "Continue goes on: {:?}",
        run.texts()
    );

    let create = |is: fn(&Create) -> bool| {
        move |p: &Press| {
            matches!(p, Press::Vaults(faraday_vaults::Press::List(
                faraday_vault_list::Press::Flow(F::Own(c))
            )) if is(c))
        }
    };
    let three = create(|c| matches!(c, Create::Pad(Pad::Key(t)) if osk(t, '3')));
    let mut run = Run::start();
    run.watch_text();
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Home(
                faraday_home::Press::Place(faraday_home::Place::Vaults)
            )))
        )
    });
    run.rest();
    open_menu(&mut run);
    run.touch(&add_randomness());
    run.rest();
    for press in [
        Random::Source(faraday_kernel::session::OwnSource::Dice),
        Random::Typing(true),
    ] {
        run.bring_where(keys_press(|k| *k == KeysPress::Randomness(press.clone())));
        run.rest();
    }
    types(
        &mut run,
        "Add randomness",
        keys_press(|k| matches!(k, KeysPress::Randomness(Random::RollKey(t)) if osk(t, '3'))),
    );
    run.touch(&Press::App(AppPress::Back));
    run.rest();

    run.bring_where(create(|c| *c == Create::Dice(0)));
    run.rest();
    assert!(!run.draws_where(three), "the faces stay in view");
    run.bring_where(create(|c| *c == Create::Dice(0)));
    run.rest();
    types(&mut run, "the vault's rolls", three);
}

/// Invariant: On the Pi's panel the field of a calculator, the invoice reader, the timestamp check, Decode's Type it, Sign a message and Core wallet's passphrase raises the on-screen keyboard, and a key pressed on it types in the field.
/// Regression: The field declared no route for its keys, so no keyboard rose and nothing could be typed in it on a panel with no other keyboard.
/// Owner: app
#[test]
fn a_tools_pages_field_raises_the_keyboard_and_takes_its_keys() {
    let mut run = with_typed(ORDINARY);
    run.watch_text();
    open_by_search(&mut run, "hashes", Tool::Hashes);
    types(&mut run, "a calculator", calculator_key('q'));

    let mut run = with_typed(ORDINARY);
    run.watch_text();
    open_keys_page(&mut run, Tool::Invoice);
    types(&mut run, "Invoice", |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Tools(Tools::Lightning(
            faraday_lightning::Press::Invoice(F::Own(faraday_lightning::InvoicePress::FieldKey(t)))
        )))) if osk(t, 'q'))
    });

    let proof = include_bytes!(
        "../../../../../tools/vectors/opentimestamps/examples/different-blockchains.txt.ots"
    );
    let mut run = with_inbox_bytes((480, 640, 286), &[("a.ots", proof.to_vec())]);
    run.watch_text();
    open_keys_page(&mut run, Tool::CheckTimestamp);
    // The file's step, which has the field, comes after the proof's.
    let ots =
        |is: fn(&Ots) -> bool| tools(move |t| matches!(t, Tools::OtsCheck(F::Own(o)) if is(o)));
    let pick = ots(|o| matches!(o, Ots::Pick(faraday_ots_check::Which::Proof, _)));
    let hash = ots(|o| *o == Ots::Focus(faraday_ots_check::Field::Hash));
    if run.draws_where(&pick) {
        run.touch_where(&pick);
        run.rest();
    }
    for _ in 0..20 {
        if run.draws_where(&hash) {
            break;
        }
        run.wheel(40);
    }
    assert!(run.draws_where(&hash), "the file's step: {:?}", run.texts());
    run.touch_where(&hash);
    run.rest();
    types(
        &mut run,
        "the timestamp check",
        tools(
            |t| matches!(t, Tools::OtsCheck(F::Own(faraday_ots_check::Press::FieldKey(t))) if osk(t, 'a')),
        ),
    );

    let mut run = with_typed(ORDINARY);
    run.watch_text();
    open_keys_page(&mut run, Tool::ReadCoreWallet);
    let core = |is: fn(&faraday_core_import::Press) -> bool| {
        move |p: &Press| {
            matches!(p, Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::CoreImport(F::Own(c))
            ))) if is(c))
        }
    };
    run.bring_where(core(|c| {
        matches!(
            c,
            faraday_core_import::Press::Pass(faraday_pass_field::Press::Box(_))
        )
    }));
    run.rest();
    types(&mut run, "Core wallet", |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::CoreImport(F::Own(faraday_core_import::Press::PassKey(t)))
        ))) if osk(t, 'q'))
    });

    let mut run = with_typed(ORDINARY);
    open_decode(&mut run);
    run.bring_where(|p| *p == decode(faraday_decode::DecodePress::TypeIt));
    run.rest();
    types(&mut run, "Decode", |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Signing(
            faraday_signing_area::Press::Decode(F::Own(faraday_decode::DecodePress::FieldKey(t)))
        ))) if osk(t, '0'))
    });
}

/// Invariant: On the Pi's panel Sign a message's field raises the on-screen keyboard once an address is chosen, and a key pressed on it types in the message.
/// Regression: The field declared no route for its keys, so no keyboard rose and no message could be typed on a panel with no other keyboard.
/// Owner: app
#[test]
fn the_message_to_sign_is_typed_on_the_on_screen_keyboard() {
    let mut run = vanity_searched('q');
    run.watch_text();
    run.touch(&vanity_press(faraday_vanity::Press::Use));
    run.rest();
    run.open_tool(Tool::SignMessage);
    run.bring_where(sign_press(|s| matches!(s, F::Forward(_))));
    run.rest();
    types(
        &mut run,
        "Sign a message",
        sign_press(
            |s| matches!(s, F::Own(faraday_messages::SignPress::FieldKey(t)) if osk(t, 'h')),
        ),
    );
}

/// Invariant: On the Pi's panel the passphrase of a wallet made from a seed in Files raises the on-screen keyboard once its box is pressed, a key pressed on it types in the box, and Make is in reach over it.
/// Regression: The sheet's boxes raised no keyboard, so the passphrase could not be typed on a panel with no other keyboard.
/// Owner: app
#[test]
fn a_seed_in_files_takes_its_passphrase_from_the_on_screen_keyboard() {
    let seed = ("seed.txt", ORDINARY.as_bytes());
    let mut run =
        super::files_menu_offers::on_files_at((480, 640, 286), "typed-seed", &[seed], &[], &[]);
    run.watch_text();
    run.bring_where(files_press(|p| {
        matches!(p, Files::Found(faraday_files_area::Offer::MakeWallet(..)))
    }));
    run.rest();
    run.bring_where(files_press(|p| {
        matches!(
            p,
            Files::Pass(faraday_pass_field::Press::Box(
                faraday_pass_field::Which::First
            ))
        )
    }));
    run.rest();
    types(
        &mut run,
        "a seed in Files",
        files_press(|p| matches!(p, Files::PassKey(t) if osk(t, 'q'))),
    );
    assert!(run.draws_where(files_press(|p| *p == Files::Make)));
}

/// A press of the boot import whose press `is`.
fn import(is: impl Fn(&Import) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(p, Press::App(AppPress::Device(faraday_device::Press::Files(
            faraday_files_area::Press::BootImport(i)
        ))) if is(i))
    }
}

/// Invariant: On the Pi's panel the passphrase of a vault brought in from the boot stick is typed on the on-screen keyboard, once the stick is out.
/// Regression: The passphrase field declared no route for its keys, so no keyboard rose and a vault brought in at the start could not be unlocked on a panel with no other keyboard.
/// Owner: app
#[test]
fn a_boot_sticks_vault_takes_its_passphrase_from_the_on_screen_keyboard() {
    let vault = faraday_testkit::test_vault().unwrap_or_default();
    let kit = super::boot_landing::kit("typed", &[("test.kdbx", &vault)]);
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    run.rest();
    run.bring_where(import(|i| *i == Import::Go));
    run.rest();
    let boot = faraday_port::storage::StickId(faraday_text::Text::of("boot"));
    run.fixtures
        .input(&[faraday_fixture_adapters::Scripted::Stick(boot, false)]);
    run.settle();
    run.rest();
    types(
        &mut run,
        "the boot stick's vault",
        import(|i| matches!(i, Import::PassKey(t) if osk(t, 'q'))),
    );
}

/// The settings page's press whose press `is`.
fn settings(is: impl Fn(&faraday_settings::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::Settings(s) if is(s))
}

/// Invariant: On the Pi's panel Set the time's fields and the guide's Find each raise the on-screen keyboard, and a key pressed on it types in the field.
/// Regression: The field declared no route for its keys, so no keyboard rose and no time could be set and nothing found in the guide on a panel with no other keyboard.
/// Owner: app
#[test]
fn the_frames_own_fields_raise_the_keyboard_and_take_its_keys() {
    let mut run = with_typed(ORDINARY);
    run.watch_text();
    run.touch(&Press::App(AppPress::Open(crate::Page::Device(
        faraday_device::Page::Home,
    ))));
    run.rest();
    run.bring_where(|p| {
        *p == Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Settings),
        )))
    });
    run.rest();
    run.bring_where(settings(|s| *s == faraday_settings::Press::OpenSetTime));
    run.rest();
    run.bring_where(settings(|s| matches!(s, faraday_settings::Press::Focus(_))));
    run.rest();
    types(
        &mut run,
        "Set the time",
        settings(|s| matches!(s, faraday_settings::Press::TimeKey(t) if osk(t, '1'))),
    );

    let guide = |is: fn(&Guide) -> bool| move |p: &Press| matches!(p, Press::App(AppPress::Device(faraday_device::Press::Guide(g))) if is(g));
    let mut run = Run::start();
    run.watch_text();
    run.touch_where(|p| p.kind() == "faraday-home.Guide");
    run.rest();
    run.bring_where(guide(|g| *g == Guide::Contents));
    run.rest();
    assert!(
        !run.draws_where(guide(|g| matches!(g, Guide::FindKey(_)))),
        "down until Find is pressed"
    );
    run.bring_where(guide(|g| *g == Guide::Focus));
    run.rest();
    types(
        &mut run,
        "the guide's Find",
        guide(|g| matches!(g, Guide::FindKey(t) if osk(t, 'q'))),
    );
}

/// Invariant: With a stick in, a calculator's field, which may hold a mistyped secret, takes no key of the on-screen keyboard and none of a real one; with the stick out it takes both again.
/// Regression: The field moved onto a route of its own that did not say it holds a secret, so a secret was typed with a stick in the computer.
/// Owner: app
#[test]
fn a_secret_field_takes_no_key_with_a_stick_in() {
    let kit = Kit::with_an_empty_stick();
    let mut run = with_a_stick_at_hand(&kit, (480, 640, 286));
    plug(&mut run, true);
    open_by_search(&mut run, "hashes", Tool::Hashes);
    let before = run.texts();
    if run.draws_where(calculator_key('q')) {
        run.touch_where(calculator_key('q'));
    }
    run.input(Input::Key(Key::Char('q')));
    run.rest();
    assert_eq!(before, run.texts(), "nothing was typed with the stick in");
    // The stick out: the same page takes both.
    plug(&mut run, false);
    if !run.draws_where(calculator_key('q')) {
        open_by_search(&mut run, "hashes", Tool::Hashes);
    }
    types(&mut run, "the stick out", calculator_key('q'));
    let before = run.texts();
    run.input(Input::Key(Key::Char('q')));
    run.rest();
    assert_ne!(before, run.texts(), "a real key types again");
}
