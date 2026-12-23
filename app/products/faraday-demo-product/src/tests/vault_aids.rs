//! Practice's aids on the vault area's and Settings' pages in Faraday Demo's host strip
//! (`docs/MODES.md` §6.3, `docs/DESKTOP-HOST.md` §3), driven by presses on drawn hits: whatever
//! page the root shows hands its aids to the strip, an owner's page as the online app's.

use faraday_fixture_adapters::Scripted;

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
