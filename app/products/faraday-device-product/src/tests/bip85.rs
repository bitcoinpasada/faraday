//! Child keys' ways on, driven as a person drives them (on the small panel, and on a large one
//! where a page's readings are to be read whole): the key it opens on,
//! Add a key on the Key card, "Record it as a child seed?" over the card, what the card offers once
//! child words are loaded as a key, Save as a file and the way to a vault where none is open.

use faraday_bip85::Press as P;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_present::Pressed as _;

use super::{
    KeysPress, ORDINARY, ORDINARY_TOO, Run, at_child_key_result, at_child_value, go_to,
    in_make_a_wallet, key_typed_on, keys_press, open_keys_page, vaults_list_page,
    with_the_key_loaded, with_typed_at,
};
use crate::{AppPress, Press};

/// A press of Child keys' own whose press `is`.
fn own(is: impl Fn(&P) -> bool) -> impl Fn(&Press) -> bool {
    keys_press(move |k| matches!(k, KeysPress::Bip85(FlowPress::Own(p)) if is(p)))
}

fn page_of(page: faraday_device::Page) -> (&'static str, u32) {
    let a = faraday_device::anchor(page);
    (a.scope, a.n)
}

/// Child keys on child words' Value card, with the question of Load up.
fn asked_to_record(run: &mut Run) {
    run.touch_where(own(|p| *p == P::Load));
    run.rest();
    assert!(
        run.draws_where(own(|p| *p == P::Record(true))),
        "Load asks Record it as a child seed?"
    );
}

/// Invariant: Child keys opened with one key loaded stands on Application with that key; with two it stands on the Key card, which lists both and ends on Add a key, whose press opens Add a key's page.
/// Regression: The flow picked its key only when the scope was built, before any key was loaded, so it always opened on the Key card; the Key card had no way to add a key.
/// Owner: app
#[test]
fn child_keys_opens_on_the_only_key_and_its_key_card_adds_another() {
    let mut run = with_the_key_loaded();
    open_keys_page(&mut run, faraday_kernel::Tool::Bip85);
    assert!(
        run.draws_where(own(|p| matches!(p, P::App(_)))),
        "on Application"
    );
    assert!(!run.draws_where(own(|p| matches!(p, P::Pick(_)))));

    let mut run = key_typed_on(with_the_key_loaded(), ORDINARY_TOO);
    open_keys_page(&mut run, faraday_kernel::Tool::Bip85);
    let keys = run
        .runtime
        .hits()
        .iter()
        .filter(|h| own(|p| matches!(p, P::Pick(_)))(&h.press))
        .count();
    assert_eq!(keys, 2, "the Key card lists both keys");
    run.touch_where(own(|p| *p == P::AddKey));
    run.rest();
    assert_eq!(
        run.page(),
        page_of(faraday_device::Page::Keys(faraday_keys_area::Page::Entry))
    );
}

/// The fingerprints the Key card offers, as it prints them.
fn offered(run: &Run) -> Vec<String> {
    let mut all = Vec::new();
    for hit in run.runtime.hits() {
        if let Press::App(AppPress::Device(faraday_device::Press::Keys(KeysPress::Bip85(
            FlowPress::Own(P::Pick(fp)),
        )))) = &hit.press
        {
            all.push(fp.iter().map(|b| format!("{b:02x}")).collect());
        }
    }
    all
}

/// Invariant: A key typed on the Add a key that Child keys' Key card opened brings the person back to that card, and the key chosen is the new one in place of the one before.
/// Regression: The key was loaded and Add a key stayed up; Child keys kept the key picked before.
/// Owner: app
#[test]
fn a_key_added_from_child_keys_stands_picked_there() {
    let mut run = with_the_key_loaded();
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::Bip85);
    run.input(Input::Back);
    run.rest();
    let before = offered(&run);
    assert_eq!(before.len(), 1, "on the Key card with the key loaded");
    run.touch_where(own(|p| *p == P::AddKey));
    run.rest();
    for c in ORDINARY_TOO.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    run.touch_where(|p| p.kind() == "faraday-add-key.Add");
    run.rest();
    assert_eq!(
        run.page(),
        page_of(faraday_device::Page::Keys(faraday_keys_area::Page::Bip85))
    );
    let added: Vec<String> = offered(&run)
        .into_iter()
        .filter(|fp| !before.contains(fp))
        .collect();
    assert_eq!(added.len(), 1, "the new key is on the card");
    // The choices made so far, which a small panel lists in a sheet.
    run.touch_where(|p| p.kind() == "faraday-present.ChoicesOpen");
    run.rest();
    let lines = run.texts();
    assert!(
        lines.iter().any(|t| t.contains(&added[0]))
            && !lines.iter().any(|t| t.contains(&before[0])),
        "the choice is the key added: {lines:?}"
    );
}

/// Invariant: "Record it as a child seed?" stands over the Value card as a sheet of its own: Back, Escape and a press beside it put it away unanswered and leave the card as it was; answered, the key is loaded and the card says so and offers Make a wallet and Explore in place of Load: Explore opens Explore, and Make a wallet opens Make a new wallet.
/// Regression: The question was drawn in the Value card, so Back left the card for Index with the question still waiting; after Load a toast said the key was added and nothing led on from it, and Load stood again for a key already loaded.
/// Owner: app
#[test]
fn record_it_as_a_child_seed_is_a_sheet_and_the_loaded_key_leads_on() {
    let mut run = at_child_key_result((480, 640, 286));
    for away in [Input::Back, Input::Key(Key::Escape)] {
        asked_to_record(&mut run);
        run.input(away);
        run.rest();
        assert!(!run.draws_where(own(|p| matches!(p, P::Record(_)))));
        assert!(run.draws_where(own(|p| *p == P::Load)), "still on Value");
    }
    asked_to_record(&mut run);
    run.touch_where(own(|p| *p == P::Unask));
    run.rest();
    assert!(!run.draws_where(own(|p| matches!(p, P::Record(_)))));
    assert!(run.draws_where(own(|p| *p == P::Load)), "still on Value");

    asked_to_record(&mut run);
    run.touch_where(own(|p| *p == P::Record(false)));
    run.rest();
    assert!(run.draws_where(own(|p| *p == P::Wallet)), "Make a wallet");
    assert!(!run.draws_where(own(|p| *p == P::Load)), "loaded once");
    run.touch_where(own(|p| *p == P::Explore));
    run.rest();
    assert_eq!(
        run.page(),
        page_of(faraday_device::Page::Wallets(
            faraday_wallets_area::Page::Explore
        ))
    );

    let mut run = at_child_key_result((480, 640, 286));
    asked_to_record(&mut run);
    run.touch_where(own(|p| *p == P::Record(true)));
    run.rest();
    run.touch_where(own(|p| *p == P::Wallet));
    run.rest();
    assert!(in_make_a_wallet(&mut run), "Make a wallet opens Create");
    // Begun on the loaded key: past the kind, which only a start with no key asks first.
    assert!(
        !run.draws_where(|p| matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Create(FlowPress::Own(
                    faraday_create::Press::Kind(_) | faraday_create::Press::MoreKinds
                ))
            )))
        )),
        "begun on the loaded key"
    );
}

/// Child keys on child words' Value card with the words recorded as a key (the session's second
/// key, after the parent), the text record on; with the child's fingerprint as the card draws it.
fn recorded_child(size: (u16, u16, u16)) -> (Run, String) {
    let mut run = at_child_key_result(size);
    asked_to_record(&mut run);
    run.touch_where(own(|p| *p == P::Record(false)));
    run.watch_text();
    let (before, after) = faraday_strings::EN
        .bip85_key_added
        .split_once("{}")
        .unwrap_or_default();
    let child = run
        .texts()
        .iter()
        .find_map(|t| {
            t.strip_prefix(before)
                .and_then(|r| r.strip_suffix(after))
                .map(str::to_owned)
        })
        .unwrap_or_else(|| panic!("the card names the key added: {:?}", run.texts()));
    (run, child)
}

/// Explore's drawn readings: the address and the extended key at the path.
fn readings(run: &Run) -> Vec<String> {
    run.texts()
        .into_iter()
        .filter(|t| t.starts_with("bc1") || t.starts_with("xpub"))
        .collect()
}

fn explore(p: faraday_addresses::ExplorePress) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Addresses(faraday_addresses::Press::Explore(p)),
    )))
}

/// Invariant: Explore pressed on the card of child words loaded as a key opens Explore on the child key, the session's second, not on the parent the flow derived it from.
/// Regression: Explore opened on whatever key it last stood on, the parent, and read the parent's addresses for the child's.
/// Owner: app
#[test]
fn explore_on_the_loaded_child_stands_on_the_child() {
    use faraday_addresses::ExplorePress as E;
    let (mut run, _) = recorded_child((1600, 1100, 160));
    run.touch_where(own(|p| *p == P::Explore));
    run.rest();
    run.touch(&explore(E::Preset(0)));
    run.rest();
    let opened = readings(&run);
    assert!(
        !opened.is_empty(),
        "Explore reads the path: {:?}",
        run.texts()
    );
    // The keys stand as rows of the session pane beside Explore's card, the parent first.
    let rows: Vec<Press> = run
        .runtime
        .hits()
        .iter()
        .filter(|h| {
            matches!(
                &h.press,
                Press::App(AppPress::Device(faraday_device::Press::Wallets(
                    faraday_wallets_area::Press::Addresses(faraday_addresses::Press::Explore(
                        E::Row(faraday_present::SessionPress::Key(_))
                    ))
                )))
            )
        })
        .map(|h| h.press.clone())
        .collect();
    assert_eq!(rows.len(), 2, "both keys are rows");
    run.touch(&rows[0]);
    run.rest();
    assert_ne!(readings(&run), opened, "opened on the parent");
    run.touch(&rows[1]);
    run.rest();
    assert_eq!(readings(&run), opened, "opened on the child");
}

/// Invariant: Make a wallet pressed on the card of child words loaded as a key begins Make a new wallet with the child key in its slot, not the parent.
/// Regression: The card's Make a wallet was held only by the page it opened, so a Create begun on another key passed.
/// Owner: app
#[test]
fn make_a_wallet_on_the_loaded_child_begins_on_the_child() {
    let (mut run, child) = recorded_child((1600, 1100, 160));
    run.touch_where(own(|p| *p == P::Wallet));
    run.rest();
    assert!(in_make_a_wallet(&mut run), "Make a wallet opens Create");
    // The key in the slot is a row under Keys in Your choices, by its fingerprint.
    let here: Vec<String> = run
        .texts()
        .into_iter()
        .filter(|t| t.as_str() == child)
        .collect();
    assert!(
        !here.is_empty(),
        "the slot holds the child {child}: {:?}",
        run.texts()
    );
}

/// Invariant: Two child passwords saved as files on the Value card's Save as a file both wait in the Outbox: the second is numbered beside the first rather than over it.
/// Regression: Both took the one name F172 gives a password's file, and the Outbox replaced the first with the second.
/// Owner: app
#[test]
fn a_second_password_saved_as_a_file_goes_beside_the_first() {
    // The Secret out sheet's presses, by their name: the sheet is the device composite's.
    let drawn_of = |run: &Run, name: &str| {
        run.runtime
            .hits()
            .iter()
            .find(|h| {
                matches!(
                    &h.press,
                    Press::App(AppPress::Device(faraday_device::Press::Secrets(p)))
                        if format!("{p:?}") == name
                )
            })
            .map(|h| h.press.clone())
            .unwrap_or_else(|| {
                let drawn: Vec<_> = run.runtime.hits().iter().map(|h| h.press.kind()).collect();
                panic!("{name} is not drawn: {drawn:?}")
            })
    };
    let mut run = with_typed_at((1600, 1100, 160), ORDINARY);
    open_keys_page(&mut run, faraday_kernel::Tool::Bip85);
    // Base64 then Base85: two passwords, both a file of the one name.
    for (n, app) in [4u8, 5].into_iter().enumerate() {
        if n > 0 {
            run.touch_where(own(|p| *p == P::Another));
            run.rest();
        }
        at_child_value(&mut run, app);
        run.touch_where(own(|p| *p == P::File));
        run.rest();
        let unprotected = drawn_of(&run, "Unprotected");
        run.touch(&unprotected);
        run.rest();
        let hold = drawn_of(&run, "Hold");
        run.hold(&hold);
    }
    go_to(
        &mut run,
        faraday_device::Page::Files(faraday_files_area::Page::Files),
        faraday_home::Place::Files,
    );
    run.watch_text();
    let drawn = run.texts();
    for name in ["password.txt", "password-2.txt"] {
        assert!(
            drawn.iter().any(|t| t.contains(name)),
            "{name} waits in the Outbox: {drawn:?}"
        );
    }
}

/// Invariant: Save as a file on the Value card opens the Secret out sheet over the page, which Back puts away; with no vault open the way to a vault stands beside Save and opens the vault list.
/// Regression: The value could go only into an open vault; with none open Save was refused and nothing led to a vault.
/// Owner: app
#[test]
fn the_value_goes_out_as_a_file_and_the_way_to_a_vault_opens_the_vaults() {
    let secrets = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Secrets(_)))
        )
    };
    let mut run = at_child_key_result((480, 640, 286));
    assert!(!run.draws_where(secrets));
    run.touch_where(own(|p| *p == P::File));
    run.rest();
    assert!(run.draws_where(secrets), "the Secret out sheet is up");
    run.input(Input::Back);
    run.rest();
    assert!(!run.draws_where(secrets));

    run.touch_where(own(|p| *p == P::Vault));
    run.rest();
    assert_eq!(run.page(), vaults_list_page());
}
