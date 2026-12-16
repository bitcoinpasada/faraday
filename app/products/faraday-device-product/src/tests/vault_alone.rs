//! Vaults pressed with no vault file in Files: Make a new vault opens by itself, and each way out
//! of it goes back to where Vaults was pressed; with a vault file there, the list is shown.

#![cfg(test)]

use faraday_present::FlowPress;

use super::{Run, at_vaults, vaults_list_page};
use crate::{AppPress, Press};

/// A press of Make a new vault's own bar or foot.
fn flow(
    is: impl Fn(&FlowPress<faraday_vault_list::Step, faraday_vault_list::CreatePress>) -> bool,
) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::List(faraday_vault_list::Press::Flow(f))) if is(f)
        )
    }
}

/// Whether Make a new vault is the page shown: a press of its flow is drawn.
pub(super) fn making(run: &Run) -> bool {
    run.draws_where(flow(|_| true))
}

/// Presses Vaults: its destination where the window draws one, else Home's place.
fn press_vaults(run: &mut Run) {
    let open = Press::App(AppPress::Open(crate::Page::Vaults(
        faraday_vaults::Page::Vaults,
    )));
    if run.draws_where(|p| *p == open) {
        run.touch(&open);
    } else {
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Vaults),
        ))));
    }
    run.rest();
}

/// The drawn Back of the bar: the flow's own, or the frame's.
fn is_back(p: &Press) -> bool {
    flow(|f| matches!(f, FlowPress::Back))(p) || *p == Press::App(AppPress::Back)
}

/// Invariant: Vaults pressed with no vault file to list opens Make a new vault; Back out of its first card, drawn or by the Back key, and Cancel each go back to the page Vaults was pressed on, never to an empty list. With a vault file in Files the list is shown.
/// Regression: Vaults showed an empty list with one button, and leaving Make a new vault landed on it (main c1603fb1f).
/// Owner: app
#[test]
fn vaults_with_no_vault_file_opens_make_a_new_vault_and_leaves_to_where_it_was_pressed() {
    for (w, h, dpi) in [(480, 640, 286), (1366, 768, 96)] {
        for way in ["Back", "Cancel", "the Back key"] {
            let mut run = Run::start_at(w, h, dpi);
            let home = run.page();
            press_vaults(&mut run);
            assert!(making(&run), "{w}x{h}");
            // It opens on its passphrases, the last of its cards.
            for _ in 0..4 {
                if !making(&run) {
                    break;
                }
                match way {
                    "Back" => run.touch_where(is_back),
                    "Cancel" => {
                        super::press_cancel(&mut run, flow(|f| matches!(f, FlowPress::Cancel)));
                    }
                    _ => run.input(faraday_port::event::Input::Back),
                }
                run.rest();
            }
            assert_eq!(run.page(), home, "{w}x{h} by {way}");
            assert!(!making(&run), "{w}x{h} by {way}");
        }
    }
    let mut listed = at_vaults();
    assert_eq!(listed.page(), vaults_list_page());
    assert!(!making(&listed));
    // Begun from the list, it goes back to the list, the menu its Cancel stood in put away.
    listed.touch(&Press::Vaults(faraday_vaults::Press::List(
        faraday_vault_list::Press::Create,
    )));
    listed.rest();
    super::press_cancel(&mut listed, flow(|f| matches!(f, FlowPress::Cancel)));
    listed.rest();
    assert_eq!((listed.page(), listed.sheets()), (vaults_list_page(), 0));
}
