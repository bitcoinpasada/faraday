//! Practice's aids on the vault area's and Settings' pages in Faraday Demo's host strip
//! (`docs/MODES.md` §6.3, `docs/DESKTOP-HOST.md` §3), driven by presses on drawn hits: whatever
//! page the root shows hands its aids to the strip, an owner's page as the online app's.

use faraday_fixture_adapters::Scripted;
use faraday_port::event::{Input, Key};

use super::{Run, strip};
use crate::Press;

fn unlock(is: impl Fn(&faraday_vault_unlock::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::Vaults(faraday_vaults::Press::Unlock(u)) if is(u))
}

/// Unlock's Use faraday, as the strip hands it.
fn use_faraday(p: &Press) -> bool {
    unlock(|u| *u == faraday_vault_unlock::Press::UseFaraday)(p)
}

fn more() -> Press {
    strip(faraday_strip::Press::Menu(faraday_strip::Menu::More))
}

fn samples() -> Press {
    strip(faraday_strip::Press::Menu(faraday_strip::Menu::Samples))
}

fn drawn(run: &Run, is: &dyn Fn(&Press) -> bool) -> bool {
    run.runtime.hits().iter().any(|h| is(&h.press))
}

/// No aid of any page stands: every control the strip draws is its own, and no More stands.
fn no_aid_stands(run: &Run) -> bool {
    !run.on_screen(&more())
        && run.runtime.hits().iter().all(|h| {
            !matches!(
                h.press,
                Press::Vaults(_) | Press::Settings(_) | Press::Session(_)
            ) || !is_aid(&h.press)
        })
}

/// A press the strip hands as an aid of an owner's page.
fn is_aid(p: &Press) -> bool {
    use_faraday(p)
}

pub(super) fn settle(run: &mut Run) {
    for _ in 0..10 {
        run.fixtures.advance(100);
        run.settle();
    }
}

/// At the vault's Unlock page, by drawn presses: Vaults, then the vault's row.
pub(super) fn on_unlock(run: &mut Run) {
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Vaults(faraday_kernel::vaults::Page::Vaults),
    )));
    // A vault picked before and left is kept on its Unlock (A13); otherwise the list's row opens it.
    let open = |p: &Press| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::List(
                faraday_vault_list::Press::Open(_)
            ))
        )
    };
    if run.runtime.hits().iter().any(|h| open(&h.press)) {
        run.touch_where(&open);
    }
    settle(run);
}

pub(super) fn sample_vault() -> Run {
    Run::with_a_vault(faraday_samples::SAMPLES.inputs.vault.to_vec())
}

fn press_unlock() -> impl Fn(&Press) -> bool {
    unlock(|u| *u == faraday_vault_unlock::Press::Unlock)
}

fn contents_on_show(run: &Run) -> bool {
    run.runtime
        .hits()
        .iter()
        .any(|h| matches!(h.press, Press::Vaults(faraday_vaults::Press::Contents(_))))
}

/// Invariant: In Faraday Demo's Practice, Unlock's Use faraday stands in the strip, a press on it there fills the passphrase with the sample's, and Unlock then opens the sample vault.
/// Regression: The root handed the strip no aids for an owner's page, so the vault area's aid never stood and the sample vault needed its passphrase typed.
/// Owner: app
#[test]
fn use_faraday_on_unlock_fills_the_sample_passphrase_and_opens_the_vault() {
    let mut run = sample_vault();
    on_unlock(&mut run);
    assert!(drawn(&run, &use_faraday), "the aid stands on Unlock");
    run.touch_where(&use_faraday);
    settle(&mut run);
    assert!(no_aid_stands(&run), "the field is filled: the aid goes");
    run.touch_where(&press_unlock());
    settle(&mut run);
    assert!(contents_on_show(&run), "the sample vault opened");
}

/// Invariant: Enter in the filled field unlocks as the Unlock button does.
/// Regression: The aid filled a field the unlock does not read, so only the button worked.
/// Owner: app
#[test]
fn enter_unlocks_after_use_faraday() {
    let mut run = sample_vault();
    on_unlock(&mut run);
    run.touch_where(&use_faraday);
    run.input(Input::Key(Key::Enter));
    settle(&mut run);
    assert!(contents_on_show(&run), "Enter opened the sample vault");
}

/// Invariant: Escape and another page take Use faraday away from the strip with Unlock; the vault opened again brings it back (MODES §6.1).
/// Regression: The aid stayed in the strip after its page went, or never came back with the page.
/// Owner: app
#[test]
fn use_faraday_stands_only_while_unlock_is_on_show() {
    let mut run = sample_vault();
    on_unlock(&mut run);
    assert!(drawn(&run, &use_faraday));
    // The first Escape leaves the passphrase's box, the second the page.
    for _ in 0..2 {
        run.input(Input::Key(Key::Escape));
        settle(&mut run);
    }
    assert!(no_aid_stands(&run), "Escape left Unlock, the aid with it");
    on_unlock(&mut run);
    assert!(drawn(&run, &use_faraday), "opened again, the aid stands");
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Device(faraday_device::Page::Home),
    )));
    settle(&mut run);
    assert!(no_aid_stands(&run), "Home hands no aid");
}

/// Invariant: Typing in Unlock's passphrase takes Use faraday away for the visit.
/// Regression: The aid stood over a typed passphrase and a press on it overwrote what was typed.
/// Owner: app
#[test]
fn typing_in_the_passphrase_takes_use_faraday_away() {
    let mut run = sample_vault();
    on_unlock(&mut run);
    assert!(drawn(&run, &use_faraday));
    run.input(Input::Key(Key::Char('a')));
    settle(&mut run);
    assert!(no_aid_stands(&run), "a key typed took it away");
    run.input(Input::Key(Key::Backspace));
    settle(&mut run);
    assert!(no_aid_stands(&run), "emptied again, it stays away");
}

/// Invariant: Choosing a key file on Unlock is no press in the passphrase field, so Use faraday still stands.
/// Regression: The key file's row sent the field's press and hid the aid.
/// Owner: app
#[test]
fn choosing_a_key_file_leaves_use_faraday_standing() {
    let mut run = Run::with_a_vault_and(
        faraday_samples::SAMPLES.inputs.vault.to_vec(),
        vec![(
            "k.psbt",
            faraday_samples::SAMPLES.inputs.signer_sent.to_vec(),
        )],
    );
    on_unlock(&mut run);
    run.touch_where(&unlock(|u| {
        matches!(u, faraday_vault_unlock::Press::KeyPick(..))
    }));
    settle(&mut run);
    assert!(drawn(&run, &use_faraday));
}

/// Invariant: On a vault whose passphrase is not the sample's, Use faraday then Unlock says the passphrase is wrong and keeps Unlock's page.
/// Regression: The aid filled something that opened any vault, or ended the page on a wrong passphrase.
/// Owner: app
#[test]
fn use_faraday_on_another_vault_is_a_wrong_passphrase() {
    let file = faraday_testkit::vault_of_codes(3).unwrap_or_default();
    let mut run = Run::with_a_vault(file);
    on_unlock(&mut run);
    run.touch_where(&use_faraday);
    run.touch_where(&press_unlock());
    settle(&mut run);
    assert!(!contents_on_show(&run), "the vault stays closed");
    assert!(drawn(&run, &press_unlock()), "Unlock keeps its page");
}

/// Invariant: Settings and the vault list hand the strip no aid, and the strip keeps its own controls there, Samples loading a sample as on Home.
/// Regression: The root handed the strip nothing for an owner's page, or lost the strip's presses over it.
/// Owner: app
#[test]
fn an_owners_page_keeps_the_strip_and_hands_no_aid() {
    let mut run = sample_vault();
    on_unlock(&mut run);
    assert!(drawn(&run, &use_faraday), "the aid stands on Unlock first");
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Settings(faraday_settings::Page::Settings),
    )));
    settle(&mut run);
    assert!(no_aid_stands(&run), "Settings hands none");
    assert!(run.on_screen(&samples()), "the strip's own Samples stands");
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Vaults(faraday_kernel::vaults::Page::Vaults),
    )));
    settle(&mut run);
    run.touch(&samples());
    run.touch(&strip(faraday_strip::Press::All));
    run.touch(&strip(faraday_strip::Press::Load));
    assert!(
        !run.on_screen(&strip(faraday_strip::Press::Load)),
        "a sample loaded from the vault page: the strip's press reached the app"
    );
}

/// Invariant: In Testnet no aid stands on Unlock, and the passphrase typed still unlocks the vault.
/// Regression: The aid stood outside Practice, filling a sample into a person's own session.
/// Owner: app
#[test]
fn unlock_has_no_aid_in_testnet() {
    let mut run = sample_vault();
    on_unlock(&mut run);
    assert!(drawn(&run, &use_faraday), "Practice stands the aid");
    // Testnet is the next start's, as a lock carries it.
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Settings(faraday_settings::Page::Settings),
    )));
    run.touch_where(&|p| {
        matches!(
            p,
            Press::Settings(faraday_settings::Press::ModeAsk(
                faraday_settings::ModeAsked::Testnet
            ))
        )
    });
    settle(&mut run);
    // The Lock sheet asks at once, and its Lock carries the mode over the restart.
    let lock = Press::App(faraday_online::Press::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    )));
    run.touch(&lock);
    settle(&mut run);
    // The lock restarted the Demo in the mode it carried; the vault is still in the Outbox.
    on_unlock(&mut run);
    assert!(no_aid_stands(&run), "Testnet stands no aid");
    run.fixtures
        .input(&[Scripted::Text(faraday_text::Text::of("faraday"))]);
    run.settle();
    run.touch_where(&press_unlock());
    settle(&mut run);
    assert!(contents_on_show(&run), "the typed passphrase unlocks");
}
