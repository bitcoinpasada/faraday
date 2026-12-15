//! Make a copy's Blank template opens a sheet naming the template to print, and its Close shuts
//! it (`docs/BACKUP-FLOW.md` §19.2).

use faraday_app_test::TestView;
use faraday_strings::EN;

use super::quick_support::{begun_quick, quick, title};
use super::{drawn, held, on, press_drawn};
use crate::{From, QuickPress};

/// Invariant: Blank template on Make a copy opens its sheet over the screen, naming the blank template to print as the Templates item does, and its Close shuts it with Make a copy still standing.
/// Regression: The quick paper backup recorded the templates at the match with nowhere saying which template to print before copying by hand.
/// Owner: app
#[test]
fn blank_template_opens_its_sheet_and_close_shuts_it() {
    let view = TestView::device();
    let held = held("Spending", true, 0);
    let cx = on(&view, &held);
    let (mut state, _) = begun_quick(&cx, From::Create);
    let close = quick(QuickPress::Close);
    assert!(!drawn(&state, &cx, false).1.contains(&close));
    let _ = press_drawn(&mut state, &cx, false, quick(QuickPress::Template));
    let (texts, hits) = drawn(&state, &cx, false);
    assert!(hits.contains(&close), "the sheet's Close is drawn");
    assert!(
        texts
            .iter()
            .any(|t| t.contains(EN.starter_tpl_form_words) && t.contains("24")),
        "the sheet names the 24-word template: {texts:?}"
    );
    let _ = press_drawn(&mut state, &cx, false, close.clone());
    assert!(!drawn(&state, &cx, false).1.contains(&close));
    assert_eq!(title(&state), Some(EN.quick_write_title));
}
