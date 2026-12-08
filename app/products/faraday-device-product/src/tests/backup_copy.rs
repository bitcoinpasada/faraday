//! Back up's copy item on the small panel, from a wallet made by presses: the seed shown behind
//! the device check, and gone once the item is left.

use faraday_plan::Item;
use faraday_port::event::Input;
use faraday_present::FlowPress;

use super::{Run, back_up, back_up_continue, back_ups_plan_at, has, understood};
use crate::{AppPress, Press};

/// The last word of the key the wallet is made from, drawn just above Show the seed.
const LAST: &str = "crucial";

/// The small panel, a new wallet's checklist made and walked by its own presses to the copy item.
fn on_the_copy() -> Run {
    let mut run = back_ups_plan_at((480, 640, 286));
    let forward = back_up_continue();
    let show = back_up(FlowPress::Own(faraday_backup::Press::CopyShow));
    let copy = back_up(FlowPress::Own(faraday_backup::Press::Open(Item::Copy(0))));
    // Make the checklist.
    run.scroll_to(&forward);
    run.touch(&forward);
    let row = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Backup(FlowPress::Own(faraday_backup::Press::Open(_)))
            )))
        )
    };
    // A control anywhere on the page: the wheel up to the top, then down, as a person looks.
    let seek = |run: &mut Run, is: &dyn Fn(&Press) -> bool| {
        run.wheel_until(is, -40);
        run.wheel_until(is, 40);
        run.draws_where(is)
    };
    for _ in 0..6 {
        run.rest();
        if seek(&mut run, &|p| *p == show) {
            return run;
        }
        if seek(&mut run, &|p| *p == copy) {
            run.touch(&copy);
        } else if seek(&mut run, &row) {
            // The checklist: the one row that opens, the item before the copy.
            run.touch_where(row);
        } else {
            // That item's own Done, which goes on to the next.
            seek(&mut run, &|p| *p == forward);
            run.touch(&forward);
        }
    }
    panic!("the checklist reaches the copy item");
}

fn asks(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Devices(
            faraday_devices::Press::Understood
        )))
    )
}

/// Invariant: On the small panel, Show the seed on the copy item draws the seed's words once the device check lets it, and Back leaves the item with the words gone; opened again it shows nothing until Show is pressed again.
/// Regression: The copy item opened to a title and a Continue with no way to see the seed, or the seed stayed on show after the item was left.
/// Owner: app
#[test]
fn show_the_seed_draws_the_words_and_back_puts_them_away() {
    let mut run = on_the_copy();
    run.watch_text();
    assert!(
        !run.texts().iter().any(|t| t == LAST),
        "the seed starts hidden"
    );
    let show = back_up(FlowPress::Own(faraday_backup::Press::CopyShow));
    run.scroll_to(&show);
    run.touch(&show);
    run.rest();
    assert!(
        !run.texts().iter().any(|t| t == LAST),
        "nothing shows before the device check"
    );
    assert!(run.draws_where(asks), "Show the seed asks the device check");
    understood(&mut run);
    run.rest();
    run.scroll_to(&show);
    assert!(
        run.texts().iter().any(|t| t == LAST),
        "Show the seed draws its words: {:?}",
        run.texts()
    );
    run.input(Input::Back);
    run.rest();
    let copy = back_up(FlowPress::Own(faraday_backup::Press::Open(Item::Copy(0))));
    run.scroll_to(&copy);
    run.touch(&copy);
    run.rest();
    run.wheel_until(&|p| *p == show, -40);
    run.scroll_to(&show);
    assert!(has(&run, &show), "the copy item is open again");
    assert!(
        !run.texts().iter().any(|t| t == LAST),
        "the seed is not on show after the item was left"
    );
}
