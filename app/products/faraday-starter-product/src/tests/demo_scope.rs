use faraday_app_test::TestView;
use faraday_kernel::{Carried, Feature, Fx, Notice, Top};
use faraday_starter::Page;

use crate::{Msg, Outside};

/// Invariant: Opening Faraday Demo from the Starter's Home asks for the Demo's sticks first and opens nothing until they are prepared.
/// Regression: The Demo card opens the lock scope before its sticks exist, so the Demo starts with no BOOTSTICK and its Files page is empty.
/// Owner: app
#[test]
fn the_demo_card_asks_for_the_sticks_before_the_scope_opens() {
    let view = TestView::demo();
    let cx = view.ctx();
    let (mut app, _) = Outside::start(&mut Carried::empty(), &cx);
    let fx = Outside::update(&mut app, Msg::Open(Page::Demo), &cx).into_list();
    assert!(fx.iter().any(|f| matches!(f, Fx::Ask(_))));
    assert!(!fx.iter().any(|f| matches!(f, Fx::Out(Top::Open))));
    assert_eq!(app.frame.nav().shown(), Page::Home);
}

/// Invariant: Once the Demo's sticks are prepared the Demo is the page shown and the runtime is told to open the lock scope; when the scope closes the Starter's Home shows again and neither Back nor Forward leads into the closed Demo.
/// Regression: The Starter keeps showing a Demo whose scope has closed, or Forward reopens it, so the window draws an empty page.
/// Owner: app
#[test]
fn the_demo_opens_once_its_sticks_are_ready_and_home_shows_when_it_closes() {
    let view = TestView::demo();
    let cx = view.ctx();
    let (mut app, _) = Outside::start(&mut Carried::empty(), &cx);
    let fx = Outside::update(&mut app, Msg::Sticks(Ok(())), &cx).into_list();
    assert!(fx.iter().any(|f| matches!(f, Fx::Out(Top::Open))));
    assert!(app.demo_shown());
    let _ = Outside::notice(&mut app, &Notice::Left, &cx);
    assert!(!app.demo_shown());
    assert_eq!(app.frame.nav().shown(), Page::Home);
    assert!(!app.frame.nav().can_back());
    assert!(!app.frame.nav().can_forward());
    // The next press of the card asks for the sticks again: the scope is not built.
    let fx = Outside::update(&mut app, Msg::Open(Page::Demo), &cx).into_list();
    assert!(!fx.iter().any(|f| matches!(f, Fx::Out(Top::Open))));
}

/// Invariant: When the Demo's sticks could not be prepared the Starter stays on Home and asks the runtime to open nothing.
/// Regression: A failed preparation opens the lock scope anyway, so the Demo runs over sticks that are not there.
/// Owner: app
#[test]
fn sticks_that_could_not_be_prepared_leave_the_starter_on_home() {
    let view = TestView::demo();
    let cx = view.ctx();
    let (mut app, _) = Outside::start(&mut Carried::empty(), &cx);
    let fx = Outside::update(
        &mut app,
        Msg::Sticks(Err(faraday_port::system::Reason::NotCarried)),
        &cx,
    )
    .into_list();
    assert!(!fx.iter().any(|f| matches!(f, Fx::Out(Top::Open))));
    assert_eq!(app.frame.nav().shown(), Page::Home);
}
