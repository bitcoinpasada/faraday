//! What the strip asks of the stick pills: the boot stick's flash while a step waits for it to be
//! pulled (DESKTOP-HOST §3).

use faraday_app_test::TestView;
use faraday_kernel::PracticeSamples;
use faraday_organisms_online::strip::Mark;
use faraday_port::Text;
use faraday_port::storage::{StickId, StickInfo, StickMake};
use faraday_present::Present;

use crate::{State, Strip};

static TAKEN: PracticeSamples = PracticeSamples {
    handouts: &[],
    public: &[],
    nodes: &[],
    signer: None,
    texts: &[],
};

fn stick(folder: &str) -> StickInfo {
    StickInfo {
        id: StickId(Text::of(folder)),
        label: Text::of(folder),
        boot: folder == "BOOTSTICK",
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: StickMake::default(),
    }
}

fn marks(view: &TestView) -> Vec<Mark> {
    view.showing(|v, show| Strip::present(&State::new(), v, show).bar.marks)
}

/// Invariant: The boot stick's pill is marked to flash while a stick is in the way of a session that holds what a lock would lose, and is plain once the stick is out or the session holds nothing.
/// Regression: The pill never flashes though the step waits for the stick to go, or keeps flashing after it is pulled, or flashes with nothing held (main 27112a8c5).
/// Owner: app
#[test]
fn the_boot_pill_flashes_while_a_step_waits_for_the_stick_to_go() {
    let base = || TestView::demo().with_samples(&TAKEN).with_selftest_passed();
    let waiting = base().with_sticks(vec![stick("BOOTSTICK")]).with_unclean();
    assert_eq!(marks(&waiting), [Mark::Flash, Mark::No]);
    // The stick is out: nothing waits.
    assert_eq!(marks(&base().with_unclean()), [Mark::No, Mark::No]);
    // The session holds nothing a lock would lose: no step waits.
    let idle = base().with_sticks(vec![stick("BOOTSTICK")]);
    assert_eq!(marks(&idle), [Mark::No, Mark::No]);
}
