use faraday_app_test::TestView;
use faraday_kernel::{Carried, End, Feature, Fx, Top};
use faraday_runtime::{Addr, Root};
use faraday_starter::Page;

use crate::{Msg, Outside, Press, Starter, StarterOptions};

/// Invariant: On a page of the Starter's opened from Home the top app bar names Home as its way back, and its back arrow shows Home again.
/// Regression: The Starter's bar has no way back, or its arrow reaches the composite, which drops it, so a person on Tools cannot return to Home but by the keyboard.
/// Owner: app
#[test]
fn the_back_arrow_over_tools_names_home_and_shows_it() {
    let view = TestView::demo();
    let cx = view.ctx();
    let (mut app, _) = Outside::start(&mut Carried::empty(), &cx);
    let _ = Outside::update(&mut app, Msg::Open(Page::Tools), &cx);
    assert_eq!(app.frame.nav().shown(), Page::Tools);
    let back = view.showing(|v, show| {
        let screen = crate::present::screen(&app, v, show);
        assert_eq!(screen.frame.top.title.as_str(), "Tools");
        screen
            .frame
            .top
            .back
            .map(|b| (b.name.as_str().to_owned(), b.press))
    });
    let Some((name, press)) = back else {
        panic!("Tools has a way back")
    };
    assert_eq!(name, "Home");
    let Addr::Outside(msg) = Starter::press(press) else {
        panic!("the arrow is the Starter's frame's")
    };
    let _ = Outside::update(&mut app, msg, &cx);
    assert_eq!(app.frame.nav().shown(), Page::Home);
    view.showing(|v, show| {
        let screen = crate::present::screen(&app, v, show);
        assert!(screen.frame.top.back.is_none());
        assert!(screen.frame.head.is_some());
    });
}

/// Invariant: The Starter's window close ends the Starter with Quit from outside the lock scope.
/// Regression: The close is sent into the scope, which only closes the Demo, so the Starter's window cannot be closed.
/// Owner: app
#[test]
fn the_window_close_quits_the_starter() {
    let view = TestView::demo();
    let cx = view.ctx();
    let root = Starter::new(StarterOptions {
        uninstall: false,
        image: None,
    });
    let Some(Addr::Outside(msg)) = root.close_asked() else {
        panic!("the close is the Starter's own")
    };
    let (mut app, _) = Outside::start(&mut Carried::empty(), &cx);
    let fx = Outside::update(&mut app, msg, &cx).into_list();
    assert!(fx.iter().any(|f| matches!(f, Fx::Out(Top::End(End::Quit)))));
    // The press the Starter's own pages give stays the Starter's.
    assert!(matches!(
        Starter::press(Press::Outside(faraday_starter::Press::Back)),
        Addr::Outside(Msg::Press(faraday_starter::Press::Back))
    ));
}
