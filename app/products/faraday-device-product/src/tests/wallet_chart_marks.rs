//! A place on a wallet's chart marked exposed, run whole (`docs/BACKUP-FLOW.md` §18.3, `main`'s
//! chart sheets).
//!
//! A test here can take over a second in a debug build: it starts the whole app and walks it
//! press by press, and it opens a vault, which works out its key too.

use faraday_strings::EN;
use faraday_wallets::{Field, Press as W, Say};

use super::coins_moved::{on_testnet, the_card_from_the_vault, wallets};
use super::with_a_vault_given;

/// Invariant: On the device, a place on the chart of a wallet whose plan an open vault keeps opens its sheet, and Mark exposed there is kept by the vault and answered with what follows from it.
/// Regression: The chart's places took no press, so a sheet lost or seen could not be said from the wallet's own page.
/// Owner: app
#[test]
fn a_place_marked_exposed_on_the_chart_shows_what_follows() {
    let mut run = on_testnet(
        with_a_vault_given(
            faraday_testkit::shares_plan_vault().unwrap_or_default(),
            (480, 640, 286),
            None,
        ),
        None,
    );
    the_card_from_the_vault(&mut run);
    run.bring_where(wallets(|w| {
        matches!(
            w,
            W::Chart {
                field: Field::Node(faraday_plan::At::Place(0)),
                ..
            }
        )
    }));
    run.rest();
    let texts = run.texts().join(" ");
    assert!(texts.contains(EN.glance_sheet_mark_lost), "{texts}");
    run.touch_where(wallets(|w| {
        matches!(
            w,
            W::ChartSay {
                say: Say::Exposed,
                ..
            }
        )
    }));
    run.rest();
    let texts = run.texts().join(" ");
    assert!(texts.contains(EN.glance_sheet_nothing), "{texts}");
}
