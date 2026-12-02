//! The Demo product run whole: the runtime over the fixture adapters, a person's touches in, the
//! page and the session out.

use std::path::Path;
use std::sync::Arc;

use faraday_app_test::TestView;
use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_kernel::{Carried, Feature};
use faraday_port::{Adapters, Waker};
use faraday_runtime::{Runtime, Workers};

use crate::{Demo, DemoOptions, Press};

struct NoWake;

impl Waker for NoWake {
    fn wake(&self) {}
}

/// Faraday Demo's runtime on a 1024 by 600 display at 170 dpi.
struct Run {
    runtime: Runtime<Demo>,
    fixtures: Fixtures,
}

impl Run {
    fn start() -> Run {
        let mut fixtures = Fixtures::demo(Path::new(""));
        fixtures.display_of(1024, 600, 170);
        let demo = Demo::new(DemoOptions {
            text: None,
            transfer: false,
        });
        let runtime = Runtime::new(demo, Arc::new(NoWake), Workers::Inline);
        let mut run = Run { runtime, fixtures };
        run.settle();
        run
    }

    fn settle(&mut self) {
        for _ in 0..10_000 {
            let mut moved = false;
            while let Some(event) = self.fixtures.poll() {
                moved = true;
                for effect in self.runtime.event(event) {
                    self.fixtures.carry(effect);
                }
            }
            for effect in self.runtime.woken() {
                moved = true;
                self.fixtures.carry(effect);
            }
            if !moved {
                break;
            }
        }
        // The frame drawn, so its hits are the ones a touch meets.
        let _ = self.runtime.frame();
    }

    fn on_screen(&self, press: &Press) -> bool {
        self.runtime.hits().iter().any(|h| h.press == *press)
    }

    /// Touches the control of the top layer that sends `press`.
    fn touch(&mut self, press: &Press) {
        let hit = self
            .runtime
            .hits()
            .iter()
            .filter(|h| h.press == *press)
            .max_by_key(|h| h.layer);
        let Some(hit) = hit else {
            panic!("the control is not on the screen")
        };
        let at = faraday_port::values::Point {
            x: hit.rect.x + hit.rect.w / 2,
            y: hit.rect.y + hit.rect.h / 2,
        };
        self.fixtures.input(&[Scripted::Touch(at)]);
        self.settle();
    }

    fn page(&self) -> (&'static str, u32) {
        let page = self.runtime.seen().page;
        (page.scope, page.n)
    }
}

fn strip(press: faraday_strip::Press) -> Press {
    Press::App(faraday_online::Press::Strip(press))
}

/// Invariant: Faraday Demo starts on Home with the strip on screen, and loading a sample from the Samples sheet puts a wallet in the session, which is then shown.
/// Regression: The Demo's frame leaves the strip undrawn or the Samples sheet unreachable, or Load ticked reaches no session, so the Demo has nothing to try.
/// Owner: app
#[test]
fn the_demo_starts_and_loads_a_sample() {
    let mut run = Run::start();
    let home = faraday_home::ANCHORS[0];
    assert_eq!(run.page(), (home.scope, home.n));
    let samples = strip(faraday_strip::Press::Menu(faraday_strip::Menu::Samples));
    assert!(run.on_screen(&samples));
    run.touch(&samples);
    run.touch(&strip(faraday_strip::Press::Load));
    // The first wallet the load added is shown.
    assert_ne!(run.page(), (home.scope, home.n));
    assert!(!run.on_screen(&strip(faraday_strip::Press::Load)));
}

/// Invariant: On Mainnet, which the Demo never offers, the strip's Samples menu and Load ticked are refused.
/// Regression: The Demo's composite does not ask the strip, so a Mainnet session is offered a published sample.
/// Owner: app
#[test]
fn a_public_sample_is_refused_on_mainnet() {
    let view = TestView::device_on(faraday_bip::keys::Network::Mainnet).with_selftest_passed();
    let (state, _) = faraday_online::Online::start(&mut Carried::empty(), &view.ctx());
    for press in [
        faraday_strip::Press::Load,
        faraday_strip::Press::Menu(faraday_strip::Menu::Samples),
    ] {
        assert!(
            <faraday_online::Online as Feature>::refuses(
                &state,
                &faraday_online::Msg::Strip(press.into()),
                &view.ctx().view
            )
            .is_some()
        );
    }
}

/// Invariant: While the self-test has failed the Demo's frame draws the failed page alone, whatever page the navigation is on: no destination, no sheet, no strip and a single control, the way out.
/// Regression: The Demo presents the navigation's page and its bar whatever the self-test said, so a failed Demo still offers every page and every key load.
/// Owner: app
#[test]
fn a_failed_self_test_draws_its_page_alone_over_any_page() {
    use faraday_app_test::hits_of;
    let view = TestView::device().with_selftest_failed("aes");
    let cx = view.ctx();
    let (app, _) = <faraday_online::Online as Feature>::start(&mut Carried::empty(), &cx);
    let (settings, _) = <faraday_settings::Settings as Feature>::start(&mut Carried::empty(), &cx);
    faraday_app_test::with_show(|show| {
        let screen = crate::present::screen(&app, &settings, None, &cx.view, show)
            .expect("the failed page is drawn");
        assert!(matches!(
            screen.body,
            crate::Body::Online(faraday_online::Body::SelfTestFailed(_))
        ));
        assert!(screen.over.is_empty());
        let hits = hits_of((1024, 600), |ui| faraday_present::draw(&screen, ui));
        assert!(!hits.is_empty() && hits.iter().all(|h| h.press == hits[0].press));
    });
}
