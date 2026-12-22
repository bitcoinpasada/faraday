//! A recovery wallet's card on the device, run whole (`docs/BACKUP-FLOW.md` §18.4): its spend
//! paths and the margin, Set the time offered in I moved every coin's place while the clock is
//! not checked, the date the vault keeps, and that date read back after a lock.

use faraday_port::event::Input;
use faraday_strings::EN;

use super::lock_truth::{after_the_lock, after_the_lock_at, press_lock};
use super::{Run, go_to, has, set_time_page, with_a_vault_given};
use crate::{AppPress, Press};

/// A press of the wallets feature that `is`.
pub(super) fn wallets(is: impl Fn(&faraday_wallets::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Wallets(w)
            ))) if is(w)
        )
    }
}

fn moved(p: &Press) -> bool {
    wallets(|w| matches!(w, faraday_wallets::Press::Moved(_)))(p)
}

fn set_the_time(p: &Press) -> bool {
    wallets(|w| matches!(w, faraday_wallets::Press::SetTime))(p)
}

/// The next process, in Testnet: Settings' Mode card asks for Testnet, its Lock sheet's Lock ends
/// this process, and the next one starts in that mode from what the lock kept (the vault file
/// with it), given `random` as its randomness. The test vaults' wallets are testnet ones, which a
/// Mainnet device would not keep.
pub(super) fn on_testnet(run: Run, random: Option<[u8; 32]>) -> Run {
    on_testnet_at(run, random, (480, 640, 286))
}

/// [`on_testnet`], the next process on a display of `size`.
pub(super) fn on_testnet_at(mut run: Run, random: Option<[u8; 32]>, size: (u16, u16, u16)) -> Run {
    let settings = Press::App(AppPress::Open(crate::Page::Settings(
        faraday_settings::Page::Settings,
    )));
    if has(&run, &settings) {
        run.touch(&settings);
    } else {
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Settings),
        ))));
    }
    run.rest();
    let card = Press::Settings(faraday_settings::Press::OpenCard(
        faraday_settings::Part::Mode,
    ));
    if has(&run, &card) {
        run.touch(&card);
    }
    let ask = Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    ));
    run.wheel_until(&|p| *p == ask, 40);
    run.touch(&ask);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    ))));
    after_the_lock_at(&run, random, size)
}

/// The vault in the session unlocked from Vaults (its last copy listed), all its Load sheet
/// offers loaded, and its one wallet's card open from Wallets start, the ink record on.
pub(super) fn the_card_from_the_vault(run: &mut Run) {
    let vaults = Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    )));
    if has(run, &vaults) {
        run.touch(&vaults);
    } else {
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Vaults),
        ))));
    }
    run.rest();
    // The last copy listed: after a sealing lock, the copy the seal wrote over the one opened.
    let copies: Vec<Press> = run
        .runtime
        .hits()
        .iter()
        .filter(|h| {
            matches!(
                h.press,
                Press::Vaults(faraday_vaults::Press::List(
                    faraday_vault_list::Press::Open(_)
                ))
            )
        })
        .map(|h| h.press.clone())
        .collect();
    let newest = copies.last().expect("a vault is listed").clone();
    run.touch(&newest);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    // A vault of one wallet and its seeds loads them with nothing asked.
    run.rest();
    go_to(
        run,
        faraday_device::Page::Wallets(faraday_wallets_area::Page::WalletsStart),
        faraday_home::Place::Wallets,
    );
    run.rest();
    run.touch_where(wallets(|w| matches!(w, faraday_wallets::Press::Open(_))));
    run.rest();
    run.watch_text();
}

/// The texts the page draws from where it stands to its foot, the wheel turned a step at a time,
/// and whether a control whose press `is` was drawn on the way; the page is then wheeled back to
/// its head.
pub(super) fn through(run: &mut Run, is: &dyn Fn(&Press) -> bool) -> (Vec<String>, bool) {
    let at = run.over_the_page(240, 320);
    let mut texts = run.texts();
    let mut drawn = has_where(run, is);
    for _ in 0..16 {
        run.input(Input::Wheel { at, dx: 0, dy: 40 });
        run.rest();
        texts.extend(run.texts());
        drawn |= has_where(run, is);
    }
    for _ in 0..16 {
        run.input(Input::Wheel { at, dx: 0, dy: -40 });
    }
    run.rest();
    (texts, drawn)
}

fn has_where(run: &Run, is: &dyn Fn(&Press) -> bool) -> bool {
    run.runtime.hits().iter().any(|h| is(&h.press))
}

/// Invariant: On the device, a wallet whose recovery path waits 52 560 blocks states its paths and Move each coin within on its card; with the clock not checked Set the time stands in I moved every coin's place and opens the page that sets the clock, which comes back to the card; I moved every coin then says "Coins moved today", Coins last moved reads today, and after a lock that sealed the vault, the vault opened again still keeps the date.
/// Regression: The card had no Spend paths group, the date was kept from an unchecked clock or nowhere, or the vault's note was lost at the lock, so Coins last moved never read back.
/// Owner: app
#[test]
fn i_moved_every_coin_is_kept_by_the_vault_across_a_lock() {
    let mut run = on_testnet(
        with_a_vault_given(
            faraday_testkit::inheritance_vault().unwrap_or_default(),
            (480, 640, 286),
            None,
        ),
        Some([7; 32]),
    );
    the_card_from_the_vault(&mut run);
    let (texts, offered) = through(&mut run, &set_the_time);
    for want in [
        EN.wallet_paths_heading,
        "52 560 blocks after each coin arrives · about 365 days",
        EN.wallet_paths_move_within,
        "about 328 days of arriving",
    ] {
        assert!(
            texts.iter().any(|t| t == want),
            "{want} is drawn: {texts:?}"
        );
    }
    assert!(offered, "Set the time stands in its place: {texts:?}");
    assert!(
        !texts.iter().any(|t| t == EN.wallet_coins_i_moved),
        "no date is kept from a clock not checked"
    );
    run.touch_where(set_the_time);
    run.rest();
    assert_eq!(run.page(), set_time_page());
    let zone_list = Press::Settings(faraday_settings::Press::ZoneList(true));
    run.scroll_to(&zone_list);
    run.touch(&zone_list);
    run.touch_where(|p| matches!(p, Press::Settings(faraday_settings::Press::Zone(_))));
    run.touch(&Press::Settings(faraday_settings::Press::Keep));
    run.rest();
    let (_, offered) = through(&mut run, &moved);
    assert!(offered, "back on the card, I moved every coin is offered");
    run.touch_where(moved);
    run.rest();
    let texts = run.texts();
    assert!(
        texts.iter().any(|t| t == EN.chart_edit_moved),
        "the vault kept it: {texts:?}"
    );
    let (texts, _) = through(&mut run, &moved);
    assert!(
        texts
            .iter()
            .any(|t| t == "today · the wait ends at about 365 days"),
        "Coins last moved reads today: {texts:?}"
    );
    // Locked with the randomness in: the vault is sealed with the note.
    press_lock(&mut run);
    let lock = Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    )));
    if has(&run, &lock) {
        run.touch(&lock);
    }
    let mut next = after_the_lock(&run);
    the_card_from_the_vault(&mut next);
    let (texts, _) = through(&mut next, &moved);
    assert!(
        texts.iter().any(|t| t == EN.wallet_coins_last_moved)
            && texts
                .iter()
                .any(|t| t == "today · the wait ends at about 365 days"),
        "the reopened vault keeps the date: {texts:?}"
    );
}

/// Invariant: On the device, a wallet whose spend has no relative wait (the Savings 2-of-3) has no Spend paths group and offers neither I moved every coin nor Set the time.
/// Regression: Every wallet's card was offered the button, so a wallet with nothing to move dated a note for nothing.
/// Owner: app
#[test]
fn a_wallet_with_no_relative_wait_offers_no_coins_moved() {
    let mut run = on_testnet(
        with_a_vault_given(
            faraday_testkit::savings_vault().unwrap_or_default(),
            (480, 640, 286),
            None,
        ),
        None,
    );
    the_card_from_the_vault(&mut run);
    let (texts, offered) = through(&mut run, &|p| moved(p) || set_the_time(p));
    assert!(!offered, "no button: {texts:?}");
    assert!(!texts.iter().any(|t| t == EN.wallet_paths_heading));
}
