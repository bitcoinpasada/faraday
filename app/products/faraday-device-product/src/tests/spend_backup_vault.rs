//! Spend from a backup whose backup is a vault: unlocked from the tab, what it holds loaded over
//! it, and the tab gone on with it, by drawn presses.

use faraday_port::bytes::Bytes;
use faraday_port::event::{Input, Key};
use faraday_port::storage::Carry;
use faraday_spend_backup::Press as B;
use faraday_strings::EN;
use faraday_text::Text;

use super::spend_backup::{ADDRESS, DESCRIPTOR, from_tools, said, tab, tab_page};
use super::*;

/// The product on `size` with these files in the Inbox, as a lock leaves them, and the tab on What
/// do you have?.
fn on_the_tab((w, h, dpi): (u16, u16, u16), files: Vec<(&str, Vec<u8>)>) -> Run {
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(w, h, dpi);
    let inbox = files.into_iter();
    fixtures.carrying(Carry {
        inbox: inbox
            .map(|(name, bytes)| (Text::of(name), Bytes::new(bytes)))
            .collect(),
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    let mut run = Run::start_with(fixtures, w, h);
    from_tools(&mut run);
    run
}

fn unlock(p: &Press) -> bool {
    tab(|s| matches!(s, faraday_present::FlowPress::Own(B::Unlock(_))))(p)
}

/// The vault's Unlock opened from the tab and left by Back, then opened again and its passphrase
/// typed, with Enter or the button.
fn unlocked(run: &mut Run, enter: bool) {
    let at = faraday_vaults::ANCHORS[1];
    run.bring_where(unlock);
    run.rest();
    assert_eq!(run.page(), (at.scope, at.n), "Unlock opened");
    run.input(Input::Back);
    run.rest();
    assert_eq!(run.page(), tab_page(), "Back comes to the tab");
    assert!(said(run).contains("Unlock vault.kdbx"), "still locked");
    run.bring_where(unlock);
    run.rest();
    run.typed(faraday_testkit::VAULT_PASSPHRASE);
    if enter {
        run.input(Input::Key(Key::Enter));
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
    assert_eq!(run.page(), tab_page(), "the vault open");
}

/// The Load sheet's own Load, drawn over the tab.
fn loaded(run: &mut Run) {
    run.touch_where(|p| p.kind() == "faraday-vault-contents.LoadTicked");
    run.rest();
    assert_eq!(run.page(), tab_page(), "the tab stays");
}

/// Invariant: What do you have? unlocks a vault of Files, by the button or by Enter, and Back from its Unlock comes back to it; the vault's Load sheet then comes over the tab, and what it loads opens Check the money on the vault's wallet.
/// Regression: The tab offered no vault, so a backup that is a vault could not be spent from there; or the person was left on the vault's contents.
/// Owner: app
#[test]
fn a_vault_unlocked_on_the_tab_goes_on_with_its_wallet() {
    for (size, enter) in [((480, 640, 286), false), ((1920, 1080, 160), true)] {
        let vault = faraday_testkit::wallet_vault(ORDINARY, DESCRIPTOR).expect("the vault");
        let mut run = on_the_tab(size, vec![("vault.kdbx", vault)]);
        unlocked(&mut run, enter);
        loaded(&mut run);
        let page = said(&mut run);
        assert!(page.contains(EN.spend_backup_yes_my_money), "{page}");
        assert!(page.replace(' ', "").contains(ADDRESS), "{page}");
    }
}

/// Invariant: A vault that holds a seed and no wallet, loaded on the tab, has the one wallet description of Files open by itself, on Check the money with that wallet's first address.
/// Regression: The seed came in and the tab stood still, with its wallet in Files beside it.
/// Owner: app
#[test]
fn a_vault_of_a_seed_alone_opens_the_description_in_files() {
    let vault = faraday_testkit::key_vault(ORDINARY).expect("a vault of one key");
    let files = vec![
        ("vault.kdbx", vault),
        ("mine.txt", DESCRIPTOR.as_bytes().to_vec()),
    ];
    let mut run = on_the_tab((480, 640, 286), files);
    unlocked(&mut run, false);
    loaded(&mut run);
    let page = said(&mut run).replace(' ', "");
    assert!(page.contains(ADDRESS), "{page}");
}

/// Invariant: A vault unlocked on the way to a page leaves its page off the way: Forward opens nothing over What do you have? once the vault is open and loaded.
/// Regression: The Unlock gone to on the way stayed on the trail, so the mouse's forward button opened it again with no vault to unlock (main 3f3b64116)
/// Owner: app
#[test]
fn an_unlock_made_on_the_way_is_not_opened_again_by_forward() {
    let vault = faraday_testkit::wallet_vault(ORDINARY, DESCRIPTOR).expect("the vault");
    let mut run = on_the_tab((480, 640, 286), vec![("vault.kdbx", vault)]);
    unlocked(&mut run, false);
    loaded(&mut run);
    let before = run.page();
    run.input(Input::Forward);
    run.rest();
    assert_eq!(run.page(), before, "nothing to open");
}
