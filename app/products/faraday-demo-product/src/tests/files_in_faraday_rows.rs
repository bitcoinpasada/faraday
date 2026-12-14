//! Files' In Faraday in Faraday Demo holds the settings row only once a choice differs from the
//! first start's, and a row for an open vault that opens its contents, each run by presses on
//! what the page drew.

use faraday_files_area::FilesPress;
use faraday_kernel::settings::{Appearance, Choice, Contrast, Motion, TextSize, ThemeId};

use super::{Run, wheel_to};
use crate::Press;

fn files_way(p: &Press) -> bool {
    *p == Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
        faraday_device::Page::FILES,
    )))
}

fn settings_way(p: &Press) -> bool {
    matches!(
        p,
        Press::App(faraday_online::Press::Open(faraday_online::Page::Settings(
            _
        )))
    )
}

fn rest(run: &mut Run) {
    for _ in 0..6 {
        run.fixtures.advance(100);
        run.settle();
    }
}

fn settings_row_drawn(run: &Run) -> bool {
    faraday_app_test::ink_texts(run.runtime.seen().ink)
        .iter()
        .any(|t| t == "faraday-settings.txt")
}

fn appearance(motion: Motion) -> Appearance {
    Appearance {
        theme: ThemeId(0),
        dark: false,
        contrast: Contrast::Standard,
        text: TextSize::Standard,
        motion,
    }
}

/// Invariant: In Faraday Demo, Files' In Faraday has no settings row at a first start's settings, has one once Motion is chosen Off in Settings, and has none again once On is chosen back.
/// Regression: The settings row showed at default settings. Fixed on main in b007ac257
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test reads the text the page drew"
)]
fn the_demos_settings_row_shows_only_once_a_choice_differs() {
    let mut run = Run::start();
    run.runtime.record_ink(true);
    run.touch_where(&files_way);
    rest(&mut run);
    assert!(
        !settings_row_drawn(&run),
        "none at the first start's settings"
    );

    run.touch_where(&settings_way);
    rest(&mut run);
    let choose = |motion| {
        Press::Settings(faraday_settings::Press::Choose(Choice::Appearance(
            appearance(motion),
        )))
    };
    wheel_to(&mut run, &|p| *p == choose(Motion::Off));
    run.touch(&choose(Motion::Off));
    rest(&mut run);
    run.touch_where(&files_way);
    rest(&mut run);
    assert!(settings_row_drawn(&run), "Motion Off differs: the row");

    run.touch_where(&settings_way);
    rest(&mut run);
    wheel_to(&mut run, &|p| *p == choose(Motion::On));
    run.touch(&choose(Motion::On));
    rest(&mut run);
    run.touch_where(&files_way);
    rest(&mut run);
    assert!(!settings_row_drawn(&run), "On chosen back: no row");
}

/// Invariant: In Faraday Demo, the sample vault unlocked has a row in Files' In Faraday, and pressed it opens that vault's contents.
/// Regression: Files' session pane listed the files Faraday holds and no row for an open vault.
/// Owner: app
#[test]
fn the_demos_open_vault_has_a_row_that_opens_its_contents() {
    let mut run = Run::with_a_vault(faraday_samples::SAMPLES.inputs.vault.to_vec());
    let row = |p: &Press| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Files(
                faraday_files_area::Press::Files(FilesPress::Vault(_))
            )))
        )
    };
    run.touch_where(&files_way);
    rest(&mut run);
    assert!(!run.draws_where(&row), "no row while it is locked");

    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Vaults(faraday_kernel::vaults::Page::Vaults),
    )));
    rest(&mut run);
    run.touch_where(&|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::List(
                faraday_vault_list::Press::Open(_)
            ))
        )
    });
    rest(&mut run);
    run.touch_where(&|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::UseFaraday
            ))
        )
    });
    run.touch_where(&|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    rest(&mut run);
    assert!(
        run.runtime
            .hits()
            .iter()
            .any(|h| matches!(h.press, Press::Vaults(faraday_vaults::Press::Contents(_)))),
        "the sample vault opened"
    );
    // The Load sheet it offers is declined.
    run.touch_where(&|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Contents(
                faraday_vault_contents::Press::LoadNotNow
            ))
        )
    });
    rest(&mut run);

    run.touch_where(&files_way);
    rest(&mut run);
    assert!(run.draws_where(&row), "the open vault has its row");
    run.touch_where(&row);
    rest(&mut run);
    assert!(
        run.runtime
            .hits()
            .iter()
            .any(|h| matches!(h.press, Press::Vaults(faraday_vaults::Press::Contents(_)))),
        "its contents"
    );
}
