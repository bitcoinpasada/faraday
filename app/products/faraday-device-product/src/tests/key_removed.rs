//! A key removed from the session while a flow holds it: the slot it filled is open again, and
//! nothing is made or signed with it. And a Krux code's key, put in Restore's slot.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! way a key goes, and walks it press by press.

// Marked again so the layer lint reads it as test-only: it finds the container's Continue.
#![cfg(test)]

use faraday_forms::Form;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress as F;
use faraday_present::Pressed as _;
use faraday_restore::Press as R;
use faraday_spend_backup::Press as B;
use faraday_strings::EN;

use super::krux_sheet::{KEY, add, scanned_on_the_form};
use super::restore_slot::{add_words, at_the_slot, opened, restore, to_the_slot, words_way};
use super::spend_backup::{ADDRESS, DESCRIPTOR, from_tools, own, psbt_scanned, said, seed_scanned};
use super::spend_keys::keys_removed;
use super::{
    ORDINARY, PUBLISHED, PublishedPress, Run, SpendPress, has, key_typed_on, open_keys_page,
    published, spend_press,
};

fn filled(run: &mut Run, n: &str) -> bool {
    said(run).contains(&format!("{n} of 1"))
}

/// Invariant: A key removed while Restore holds it in its slot, by Remove every key or alone by the published words' Remove, opens the slot again: the page counts none filled and asks where the key comes from, and Make the wallet makes nothing and says a slot is empty.
/// Regression: The slot counted as filled by a key that was gone, so a wallet was made from it (main 083d29bc5).
/// Owner: app
#[test]
fn restores_slot_asks_again_for_a_key_that_was_removed() {
    let size = (1280, 800, 160);
    for every in [true, false] {
        let mut run = at_the_slot(size);
        run.scroll_to(&words_way());
        run.touch(&words_way());
        run.rest();
        if every {
            add_words(&mut run, ORDINARY);
            assert!(filled(&mut run, "1"), "{:?}", run.texts());
            keys_removed(&mut run);
            opened(&mut run);
        } else {
            add_words(&mut run, PUBLISHED);
            run.touch_where(published(PublishedPress::Remove));
            run.rest();
        }
        assert!(filled(&mut run, "0"), "{every}: {:?}", run.texts());
        assert!(has(&run, &words_way()), "{every}: the slot asks again");
        run.touch_where(|p| p.kind() == "faraday-present.Forward");
        run.rest();
        assert!(
            has(&run, &words_way()) && said(&mut run).contains("still empty"),
            "{every}: nothing is made: {:?}",
            run.texts()
        );
    }
}

/// Invariant: Keys removed while a spend stands one press from Sign here take that press away: the spend goes back to its transaction and says that no key here signs it.
/// Regression: The spend stood on Sign with a key that was gone, and the press signed nothing or said nothing.
/// Owner: app
#[test]
fn a_spend_about_to_sign_goes_back_when_its_key_is_removed() {
    let psbt = faraday_testkit::unsigned_for_address(ORDINARY, ADDRESS)
        .expect("the spend is made")
        .expect("the account of the key makes the address");
    let mut run = Run::start_cameras(1280, 800, 96, &["Camera"]);
    from_tools(&mut run);
    seed_scanned(&mut run);
    run.fixtures.camera_sees_qr(DESCRIPTOR.as_bytes());
    run.rest();
    psbt_scanned(&mut run, &psbt);
    let sign = spend_press(|s: &SpendPress| matches!(s, F::Own(faraday_spend::Press::SignHere)));
    let next = spend_press(|s: &SpendPress| matches!(s, F::Forward(_)));
    for _ in 0..30 {
        if run.draws_where(&sign) {
            break;
        }
        run.bring_where(&next);
        run.rest();
    }
    assert!(run.draws_where(&sign), "Sign here: {:?}", run.texts());
    keys_removed(&mut run);
    super::home_sign_lead::sign_from_home(&mut run);
    assert!(!run.draws_where(&sign), "{:?}", run.texts());
    assert!(
        said(&mut run).contains(EN.step_no_signing_key),
        "{:?}",
        run.texts()
    );
}

/// Invariant: A seed that came in to Spend from a backup and was then removed, by Remove every key or alone by the published words' Remove, is in no more: What do you have? has nothing in, and does not offer to go on.
/// Regression: The tab went on with a seed that was gone and opened no wallet, or one nobody could spend from.
/// Owner: app
#[test]
fn spend_from_a_backup_forgets_a_seed_that_was_removed() {
    for every in [true, false] {
        let mut run = Run::start_at(1280, 800, 96);
        from_tools(&mut run);
        run.bring_where(own(B::TypeWords));
        run.rest();
        let words = if every { ORDINARY } else { PUBLISHED };
        for c in words.chars() {
            run.input(Input::Key(Key::Char(c)));
        }
        run.input(Input::Key(Key::Enter));
        run.rest();
        if every {
            assert!(run.draws_where(own(B::Everything)), "{:?}", run.texts());
            keys_removed(&mut run);
            open_keys_page(&mut run, faraday_kernel::Tool::SpendBackup);
            run.rest();
        } else {
            run.touch_where(published(PublishedPress::Remove));
            run.rest();
        }
        assert!(
            said(&mut run).contains(EN.spend_backup_nothing_in_yet),
            "{every}: {:?}",
            run.texts()
        );
        assert!(!run.draws_where(own(B::Everything)), "{every}");
    }
}

/// Invariant: The seed a Krux code held, read on Add a key's form for Restore's open slot, fills that slot, whether its key is new to the session or was loaded before.
/// Regression: The key was loaded and the slot still asked, or a key loaded already was refused and the slot left empty.
/// Owner: app
#[test]
fn a_krux_codes_seed_fills_restores_slot() {
    for loaded in [false, true] {
        let mut run = Run::start_cameras(1280, 800, 160, &["Camera"]);
        if loaded {
            run = key_typed_on(run, ORDINARY);
        }
        run.watch_text();
        to_the_slot(&mut run);
        let ways = |w| restore(R::Ways(w));
        run.bring_where(|p| *p == ways(faraday_ways_in::Press::OtherForms));
        run.rest();
        run.bring_where(|p| *p == ways(faraday_ways_in::Press::Form(Form::Krux.code())));
        run.rest();
        assert!(
            run.draws_where(add(|p| *p == faraday_add_key::Press::KruxScan)),
            "Add a key's Krux code form: {:?}",
            run.texts()
        );
        scanned_on_the_form(&mut run);
        assert!(
            filled(&mut run, "1") && said(&mut run).contains(KEY),
            "loaded {loaded}: {:?}",
            run.texts()
        );
    }
}
