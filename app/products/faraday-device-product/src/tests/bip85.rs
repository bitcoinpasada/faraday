//! Child keys' ways on, driven as a person drives them on the small panel: the key it opens on,
//! Add a key on the Key card, "Record it as a child seed?" over the card, what the card offers once
//! child words are loaded as a key, Save as a file and the way to a vault where none is open.

use faraday_bip85::Press as P;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;

use super::{
    KeysPress, ORDINARY_TOO, Run, at_child_key_result, in_make_a_wallet, key_typed_on, keys_press,
    open_keys_page, vaults_list_page, with_the_key_loaded,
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
