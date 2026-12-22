//! The Demo product run whole: the runtime over the fixture adapters, a person's touches in, the
//! page and the session out.

use std::path::Path;
use std::sync::Arc;

use faraday_app_test::TestView;
use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_kernel::{Carried, Feature};
use faraday_port::{Adapters, Waker};
use faraday_present::Pressed as _;
use faraday_runtime::{Runtime, Workers};

use crate::{Demo, DemoOptions, Press};

mod backup_copy_gone;
mod backup_flow_tile;
mod banded_paint;
mod bar_menus;
mod boot_landing;
mod canvas_kept;
mod mode_sheet;
// Marked again so the layer lint reads it as test-only: it presses Convert's ways in.
#[cfg(test)]
mod convert_practice;
mod create_codex32;
// Marked again so the layer lint reads it as test-only: it presses Add a key's ways in.
#[cfg(test)]
mod aids;
// Marked again so the layer lint reads it as test-only: it presses Add a key's ways in.
#[cfg(test)]
mod electrum_words;
mod explore_keys;
mod files_in_faraday_rows;
mod frame_rows;
mod gpg_tile_practice;
mod guide_step;
mod home_actions;
mod home_landing;
mod home_pi_menu;
mod home_scan;
mod host;
mod hover;
mod idle_locked;
mod idle_warning;
mod invoice_paste;
mod key_details;
mod keyboard_button;
mod medium_words;
mod messages_samples;
mod motion_setting;
mod multisig_samples;
mod nav_badges;
mod nav_flows;
// Marked again so the layer lint reads it as test-only: it finds New key's Continue.
#[cfg(test)]
mod never_real_seed;
#[cfg(test)]
mod new_key_result;
mod pull_unlock;
mod samples_picks;
mod scan_button;
mod scan_camera;
mod scan_slot;
mod scan_stick;
// Marked again so the layer lint reads it as test-only: it finds the container's Continue.
#[cfg(test)]
mod secure_boot_keys;
mod seed_check_samples;
// Marked again so the layer lint reads it as test-only: it finds the container's Continue.
#[cfg(test)]
mod spend_backup;
#[cfg(test)]
mod spend_codes;
// Marked again so the layer lint reads it as test-only: it finds the container's Continue.
#[cfg(test)]
mod spend_keys;
mod stick_secrets;
mod tool_tiles;
#[cfg(test)]
mod vault_aids;
mod vault_alone;
mod vault_dice;
mod viewfinder;
mod wallet_card;
// Marked again so the layer lint reads it as test-only: it presses Add a key's ways in.
#[cfg(test)]
mod ways_in_paste;

struct NoWake;

impl Waker for NoWake {
    fn wake(&self) {}
}

/// Faraday Demo's runtime on a 1024 by 600 display at 170 dpi.
struct Run {
    runtime: Runtime<Demo>,
    fixtures: Fixtures,
    last: Vec<u8>,
}

impl Run {
    fn start() -> Run {
        Run::start_at(1024, 600, 170)
    }

    fn start_at(width: u16, height: u16, dpi: u16) -> Run {
        Run::start_with(width, height, dpi, None)
    }

    /// Started with these files carried in, as a lock leaves them.
    fn start_carrying(carry: Option<faraday_port::storage::Carry>) -> Run {
        Run::start_with(1024, 600, 170, carry)
    }

    /// Started with these cameras on the machine, listed right after the `Start` as the
    /// window's adapter does.
    fn start_cameras(width: u16, height: u16, dpi: u16, cameras: &[&str]) -> Run {
        let mut fixtures = Fixtures::demo(Path::new(""));
        fixtures.display_of(width, height, dpi);
        fixtures.camera(cameras);
        Run::start_fixtures(fixtures)
    }

    fn start_with(
        width: u16,
        height: u16,
        dpi: u16,
        carry: Option<faraday_port::storage::Carry>,
    ) -> Run {
        let mut fixtures = Fixtures::demo(Path::new(""));
        fixtures.display_of(width, height, dpi);
        if let Some(carry) = carry {
            fixtures.carrying(carry);
        }
        Run::start_fixtures(fixtures)
    }

    fn start_fixtures(fixtures: Fixtures) -> Run {
        let demo = Demo::new(DemoOptions {
            text: None,
            transfer: false,
        });
        let runtime = Runtime::new(demo, Arc::new(NoWake), Workers::Inline);
        let mut run = Run {
            runtime,
            fixtures,
            last: Vec::new(),
        };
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
        if let Some(f) = self.runtime.frame() {
            self.fixtures.present(&f);
            self.last = f.rgba.to_vec();
        }
    }

    /// Waits as a person waits for a pane or a sheet that slides in to stand still, where the
    /// control they mean is not yet on the window (the slide takes 600 ms; F352 point 3).
    fn after_the_slide(&mut self) {
        for _ in 0..8 {
            if !self.runtime.seen().sliding {
                return;
            }
            self.fixtures.advance(100);
            self.settle();
        }
    }

    fn on_screen(&self, press: &Press) -> bool {
        self.runtime.hits().iter().any(|h| h.press == *press)
    }

    /// Touches the control of the top layer that sends `press`.
    fn touch(&mut self, press: &Press) {
        if !self.on_screen(press) {
            self.after_the_slide();
        }
        let hit = self
            .runtime
            .hits()
            .iter()
            .filter(|h| h.press == *press)
            .max_by_key(|h| h.layer);
        let Some(hit) = hit else {
            let kinds: Vec<_> = self.runtime.hits().iter().map(|h| h.press.kind()).collect();
            panic!("the control is not on the screen: {kinds:?}")
        };
        let at = faraday_port::values::Point {
            x: hit.rect.x + hit.rect.w / 2,
            y: hit.rect.y + hit.rect.h / 2,
        };
        self.fixtures.input(&[Scripted::Touch(at)]);
        self.settle();
    }

    /// Opens Load samples, picks every sample with Select all and presses Load ticked.
    fn load_samples(&mut self) {
        self.touch(&strip(faraday_strip::Press::Menu(
            faraday_strip::Menu::Samples,
        )));
        self.touch(&strip(faraday_strip::Press::All));
        self.touch(&strip(faraday_strip::Press::Load));
    }

    /// Whether a control of the top layer sends a press that `is`.
    fn on_screen_where(&self, is: impl Fn(&Press) -> bool) -> bool {
        let top = self.runtime.hits().iter().map(|h| h.layer).max();
        self.runtime
            .hits()
            .iter()
            .any(|h| Some(h.layer) == top && is(&h.press))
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
    run.touch(&strip(faraday_strip::Press::All));
    run.touch(&strip(faraday_strip::Press::Load));
    // The first wallet the load added is shown.
    assert_ne!(run.page(), (home.scope, home.n));
    assert!(!run.on_screen(&strip(faraday_strip::Press::Load)));
}

/// Invariant: A note a feature sends in Faraday Demo reaches the screen, is drawn, and goes once its time is over.
/// Regression: The Demo's frame passed no note, so no note showed, and the runtime kept the last one up for good.
/// Owner: app
#[test]
fn a_note_in_the_demo_is_drawn_and_goes_when_its_time_is_over() {
    let mut run = Run::start();
    run.load_samples();
    let drawn = run.last.clone();
    assert!(run.runtime.note_shown(), "loading a sample says so");
    // `TOAST_SHOW_MS`: a product names no tokens crate.
    run.fixtures.advance(4_000 + 1);
    run.settle();
    assert!(!run.runtime.note_shown());
    assert_ne!(run.last, drawn, "the frame drew the note gone");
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

/// Invariant: While the self-test has failed, the Demo's window shows the failed page alone: the one drawn control is Quit, no key moves the page behind it or types into it, and pressing the control ends the Demo.
/// Regression: The Demo presents the navigation's page and its bar, and routes keys to it, whatever the self-test said, so a failed Demo still offers every page and every key load.
/// Owner: app
#[test]
fn a_failed_self_test_leaves_only_quit() {
    use faraday_port::event::{Input, Key};
    let mut fixtures = Fixtures::demo(Path::new(""));
    fixtures.display_of(1024, 600, 170);
    fixtures.root_writable();
    let demo = Demo::new(DemoOptions {
        text: None,
        transfer: false,
    });
    let runtime = Runtime::new(demo, Arc::new(NoWake), Workers::Inline);
    let mut run = Run {
        runtime,
        fixtures,
        last: Vec::new(),
    };
    run.settle();
    let failed = faraday_power::ANCHORS[0];
    assert_eq!(run.page(), (failed.scope, failed.n));
    let quit = Press::App(faraday_online::Press::Device(faraday_device::Press::Power(
        faraday_power::Press::PowerOff,
    )));
    let hits = |run: &Run| {
        run.runtime
            .hits()
            .iter()
            .map(|h| h.press.clone())
            .collect::<Vec<_>>()
    };
    assert!(!hits(&run).is_empty() && hits(&run).iter().all(|p| *p == quit));
    for input in [
        Input::Back,
        Input::Forward,
        Input::Key(Key::Escape),
        Input::Key(Key::Char('a')),
        Input::Key(Key::Enter),
    ] {
        for effect in run.runtime.event(faraday_port::event::Event::Input(input)) {
            run.fixtures.carry(effect);
        }
        run.settle();
        assert_eq!(run.page(), (failed.scope, failed.n));
        assert!(hits(&run).iter().all(|p| *p == quit));
    }
    run.touch(&quit);
    assert_eq!(run.runtime.phase(), faraday_runtime::Phase::Ended);
}

/// Invariant: The Demo's one search is the same one: its field is drawn on Home, keys typed after pressing it list the tools whose names match, and pressing a tool result opens that tool's page.
/// Regression: The Demo's frame keeps a search of its own or none, so the words typed on its Home find nothing or its results press nothing.
/// Owner: app
#[test]
fn the_demos_search_lists_tools_and_a_press_opens_one() {
    use faraday_present::SearchPress as S;
    let mut run = Run::start();
    let find = |s: S| {
        Press::App(faraday_online::Press::Device(faraday_device::Press::Find(
            s,
        )))
    };
    run.touch(&find(S::Focus));
    for c in "lock".chars() {
        run.fixtures
            .input(&[Scripted::Key(faraday_port::event::Key::Char(c))]);
        run.settle();
    }
    let tool = run
        .runtime
        .hits()
        .iter()
        .map(|h| h.press.clone())
        .find(|p| {
            matches!(p, Press::App(faraday_online::Press::Device(dp))
                if matches!(faraday_device::Msg::from(dp.clone()), faraday_device::Msg::Find(S::Tool(_))))
        })
        .expect("a tool result is drawn");
    let before = run.page();
    run.touch(&tool);
    assert_ne!(run.page(), before, "the tool's page opens");
}

/// Invariant: Choosing Dark on the Demo's Settings page draws the next frames in the Dark scheme.
/// Regression: Every frame was drawn in the default theme, so the Demo showed no scheme chosen.
/// Owner: app
#[test]
fn the_demos_chosen_mode_colours_the_page() {
    use faraday_organisms::Role;
    use faraday_templates::Theme;
    let mut run = Run::start();
    let open = run
        .runtime
        .hits()
        .iter()
        .map(|h| h.press.clone())
        .find(|p| {
            matches!(
                p,
                Press::App(faraday_online::Press::Open(faraday_online::Page::Settings(
                    _
                )))
            )
        })
        .expect("the way to Settings is drawn");
    run.touch(&open);
    let light = Theme::default();
    let dark = Theme::from_row(3).expect("a row of the table");
    assert_ne!(dark.role(Role::Surface), light.role(Role::Surface));
    let count = |rgba: &[u8], t: Theme| {
        let c = t.role(Role::Surface);
        rgba.chunks_exact(4)
            .filter(|p| p[0] == c.r && p[1] == c.g && p[2] == c.b)
            .count()
    };
    assert!(count(&run.last, light) > run.last.len() / 40);
    let mut a = faraday_kernel::settings::Appearance {
        theme: faraday_kernel::settings::ThemeId(0),
        dark: true,
        contrast: faraday_kernel::settings::Contrast::Standard,
        text: faraday_kernel::settings::TextSize::Standard,
        motion: faraday_kernel::settings::Motion::On,
    };
    a.dark = true;
    let press = Press::Settings(faraday_settings::Press::Choose(
        faraday_kernel::settings::Choice::Appearance(a),
    ));
    for _ in 0..60 {
        if run.on_screen(&press) {
            break;
        }
        let wheel = faraday_port::event::Event::Input(faraday_port::event::Input::Wheel {
            at: faraday_port::values::Point { x: 512, y: 300 },
            dx: 0,
            dy: 40,
        });
        for effect in run.runtime.event(wheel) {
            run.fixtures.carry(effect);
        }
        run.fixtures.advance(100);
        run.settle();
    }
    run.touch(&press);
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
    }
    assert!(count(&run.last, dark) > run.last.len() / 40);
    assert_eq!(count(&run.last, light), 0);
}

/// Invariant: In Faraday Demo, with a sample in the session, a stick put in brings the Lock sheet; once it is cancelled "Remove the stick to keep working" is drawn over the page and the strip, and it goes when the stick is pulled.
/// Regression: The strip, always along the Demo's foot, counted as a sheet up, so the warning never showed in the Demo.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away, and the test reads the text the page drew"
)]
fn remove_the_stick_shows_in_the_demo() {
    // The kit folder goes when the test ends, failed or not.
    struct Kit(std::path::PathBuf);
    impl Drop for Kit {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let kit =
        Kit(std::env::temp_dir().join(format!("demo-product-in-the-way-{}", std::process::id())));
    std::fs::create_dir_all(kit.0.join("stick")).expect("the kit folder");
    let stick = faraday_port::storage::StickId(faraday_port::Text::of("stick"));
    let mut fixtures = Fixtures::demo(&kit.0);
    fixtures.display_of(1024, 600, 170);
    let demo = Demo::new(DemoOptions {
        text: None,
        transfer: false,
    });
    let runtime = Runtime::new(demo, Arc::new(NoWake), Workers::Inline);
    let mut run = Run {
        runtime,
        fixtures,
        last: Vec::new(),
    };
    run.settle();
    run.fixtures.input(&[Scripted::Stick(stick.clone(), false)]);
    run.settle();
    run.load_samples();
    run.runtime.record_ink(true);
    let line = faraday_port::Text::fill(
        faraday_strings::EN.notices_remove_medium,
        &[faraday_strings::EN.medium_stick_inline],
    );
    let drawn = |run: &mut Run| {
        run.fixtures.advance(100);
        run.settle();
        faraday_app_test::ink_texts(run.runtime.seen().ink)
            .iter()
            .any(|t| t == line.as_str())
    };
    assert!(!drawn(&mut run), "no stick");
    run.fixtures.input(&[Scripted::Stick(stick.clone(), true)]);
    run.settle();
    assert!(!drawn(&mut run), "the Lock sheet is up");
    run.touch(&Press::App(faraday_online::Press::Device(
        faraday_device::Press::Power(faraday_power::Press::Away),
    )));
    assert!(drawn(&mut run), "the warning is drawn");
    run.fixtures.input(&[Scripted::Stick(stick, false)]);
    run.settle();
    assert!(!drawn(&mut run), "the stick is out");
}

/// The Demo with a vault of entries with TOTP secrets in the Outbox, at its open vault's Entries.
fn at_the_entries() -> Run {
    let file = faraday_testkit::vault_of_codes(3).unwrap_or_default();
    let mut run = Run::start_carrying(Some(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: vec![(
            faraday_text::Text::of("codes.kdbx"),
            faraday_port::bytes::Bytes::new(file),
        )],
        kept: Vec::new(),
    }));
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Vaults(faraday_kernel::vaults::Page::Vaults),
    )));
    run.touch_where(&|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::List(
                faraday_vault_list::Press::Open(_)
            ))
        )
    });
    run.fixtures
        .input(&[Scripted::Text(faraday_text::Text::of("test vault"))]);
    run.settle();
    run.touch_where(&|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.touch_where(&|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Contents(
                faraday_vault_contents::Press::Kind(2)
            ))
        )
    });
    run
}

/// Invariant: In Faraday Demo, whose clock is the computer's network-synced one, the codes screen opens on its codes at once after the device check, with no Set the time first, because the desktop's known clock counts as checked.
/// Regression: Demo asked Set the time before its codes, as the stick does for a hardware clock that may be hours off.
/// Owner: app
#[test]
fn the_demos_codes_open_without_set_the_time() {
    let mut run = at_the_entries();
    run.touch_where(&|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Contents(
                faraday_vault_contents::Press::OpenCodes
            ))
        )
    });
    // The device check is understood once; the codes follow it.
    if run.on_screen_where(|p| p.kind() == "faraday-devices.Understood") {
        run.touch_where(&|p| p.kind() == "faraday-devices.Understood");
    }
    let codes = faraday_vaults::ANCHORS[3];
    assert_eq!(run.page(), (codes.scope, codes.n));
    assert!(run.on_screen_where(|p| matches!(
        p,
        Press::Vaults(faraday_vaults::Press::Totp(faraday_totp::Press::Row(_)))
    )));
}

/// Invariant: Faraday Demo on the small panel shows the Pi's Home: its head carries the mode pill (the Demo starts in Practice), which opens the mode sheet over Home and does not leave the page.
/// Regression: The Demo's frame left the Pi's head and foot to the device product, so the small window's Home had no mode pill.
/// Owner: app
#[test]
fn the_demos_small_home_has_the_head_pill() {
    let pill = Press::App(faraday_online::Press::ModeMenu);
    let asks = |p: &Press| matches!(p, Press::Settings(faraday_settings::Press::ModeAsk(_)));
    let mut run = Run::start_at(480, 640, 286);
    assert!(
        run.draws_where(&|p| *p == pill),
        "the Practice pill stands in the head"
    );
    assert!(!run.draws_where(&asks), "the modes are not rows before");
    let home = run.page();
    run.touch(&pill);
    run.after_the_slide();
    assert!(run.draws_where(&asks), "the pill opens the mode sheet");
    assert_eq!(run.page(), home, "the sheet stands over Home");
}

/// Invariant: Faraday Demo draws its page in the window less the 64 dp strip: every control of the page stands above the strip's top, the strip's controls stand in it, and the window's foot rows are the strip's one colour with the page's colour right above them.
/// Regression: The page is laid out at the whole window's height, so its foot controls or its card run under the strip and are drawn over by it, or the strip's band is left unpainted.
/// Owner: app
#[test]
fn the_page_stands_above_the_strip() {
    let run = Run::start();
    let (w, h, dpi) = (1024_usize, 600_i32, 170_f32);
    let top = h - (64.0 * dpi / 160.0).round() as i32;
    let mut below = 0;
    for hit in run.runtime.hits() {
        let in_strip = matches!(hit.press, Press::App(faraday_online::Press::Strip(_)));
        let foot = hit.rect.y + hit.rect.h;
        if in_strip {
            assert!(hit.rect.y >= top, "a strip control stands above the strip");
            below += 1;
        } else {
            assert!(foot <= top, "a page control runs under the strip");
        }
    }
    assert!(below > 0);
    let px = |y: i32| {
        let i = (y as usize * w + 2) * 4;
        run.last[i..i + 3].to_vec()
    };
    assert_eq!(px(top), px(h - 1));
    assert_ne!(px(top), px(top - 1));
}

/// Loads a sample, opens Settings and presses Remove every key; the power feature's sheet is up.
fn open_remove_every_key_sheet(run: &mut Run) {
    use faraday_port::event::{Event, Input};
    run.load_samples();
    let open = run
        .runtime
        .hits()
        .iter()
        .map(|h| h.press.clone())
        .find(|p| {
            matches!(
                p,
                Press::App(faraday_online::Press::Open(faraday_online::Page::Settings(
                    _
                )))
            )
        })
        .expect("the way to Settings is drawn");
    run.touch(&open);
    let remove = Press::Settings(faraday_settings::Press::RemoveEvery);
    // Wheeled until the button is drawn, and a few turns more so that it stands clear of the
    // strip along the foot.
    let mut past = 0;
    for _ in 0..60 {
        if run.on_screen(&remove) {
            past += 1;
            if past > 4 {
                break;
            }
        }
        let wheel = Event::Input(Input::Wheel {
            at: faraday_port::values::Point { x: 512, y: 300 },
            dx: 0,
            dy: 40,
        });
        for effect in run.runtime.event(wheel) {
            run.fixtures.carry(effect);
        }
        run.fixtures.advance(100);
        run.settle();
    }
    run.touch(&remove);
}

/// Invariant: The Demo's window (964 dp) is one column, where Settings is its cards alone: with every sample loaded the session's rows stand nowhere on the page, and Remove every key is reached in a few turns of the wheel, not after scrolling past the rows.
/// Regression: A one-column Settings drew the whole session pane above its cards, so with samples loaded its controls stood under dozens of rows and Remove every key was out of reach.
/// Owner: app
#[test]
fn settings_in_the_demos_one_column_stands_without_the_session_rows() {
    use faraday_port::event::{Event, Input};
    let mut run = Run::start();
    run.load_samples();
    // Loading the samples may open a page of its own; the rows stand beside Home.
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Device(faraday_device::Page::Home),
    )));
    let rows = |run: &Run| {
        run.runtime
            .hits()
            .iter()
            .filter(|h| {
                matches!(
                    h.press.kind(),
                    "faraday-present.Key" | "faraday-present.Wallet"
                )
            })
            .count()
    };
    assert!(rows(&run) > 0, "the samples' rows are drawn beside Home");
    let open = run
        .runtime
        .hits()
        .iter()
        .map(|h| h.press.clone())
        .find(|p| {
            matches!(
                p,
                Press::App(faraday_online::Press::Open(faraday_online::Page::Settings(
                    _
                )))
            )
        })
        .expect("the way to Settings is drawn");
    run.touch(&open);
    let remove = Press::Settings(faraday_settings::Press::RemoveEvery);
    let mut turns = 0;
    while !run.on_screen(&remove) && turns < 40 {
        assert_eq!(rows(&run), 0, "a row of the session stands on Settings");
        let wheel = Event::Input(Input::Wheel {
            at: faraday_port::values::Point { x: 512, y: 300 },
            dx: 0,
            dy: 40,
        });
        for effect in run.runtime.event(wheel) {
            run.fixtures.carry(effect);
        }
        run.fixtures.advance(100);
        run.settle();
        turns += 1;
    }
    assert!(
        run.on_screen(&remove),
        "Remove every key is not within {turns} turns"
    );
    assert_eq!(rows(&run), 0, "a row of the session stands on Settings");
}

/// Invariant: In Faraday Demo, Settings' Remove every key with a sample's keys in the session opens the power feature's sheet, and its hold held to the end takes every key, so Remove every key is drawn no more.
/// Regression: The Demo routed Remove every key to the settings owner, which does nothing with it, so the button did nothing in the Demo.
/// Owner: app
#[test]
fn remove_every_key_in_the_demo_asks_and_its_hold_takes_the_keys() {
    use faraday_port::event::{Event, Input, TouchPhase};
    let mut run = Run::start();
    open_remove_every_key_sheet(&mut run);
    let remove = Press::Settings(faraday_settings::Press::RemoveEvery);
    // The sheet is taller than the window less the strip, so its body scrolls: wheeled over it
    // until the hold is drawn.
    let hold_press = Press::App(faraday_online::Press::Device(faraday_device::Press::Power(
        faraday_power::Press::RemoveKeys,
    )));
    for _ in 0..40 {
        if run.on_screen(&hold_press) {
            break;
        }
        let wheel = Event::Input(Input::Wheel {
            at: faraday_port::values::Point { x: 512, y: 250 },
            dx: 0,
            dy: 40,
        });
        for effect in run.runtime.event(wheel) {
            run.fixtures.carry(effect);
        }
        run.fixtures.advance(100);
        run.settle();
    }
    let hold = hold_press;
    let rect = run
        .runtime
        .hits()
        .iter()
        .filter(|h| h.press == hold)
        .max_by_key(|h| h.layer)
        .map(|h| h.rect)
        .unwrap_or_else(|| {
            let kinds: Vec<_> = run
                .runtime
                .hits()
                .iter()
                .map(|h| (h.layer, faraday_present::Pressed::kind(&h.press)))
                .collect();
            panic!("the sheet's hold is drawn: {kinds:?}")
        });
    let at = faraday_port::values::Point {
        x: rect.x + rect.w / 2,
        y: rect.y + rect.h / 2,
    };
    for phase in [TouchPhase::Down, TouchPhase::Up] {
        for effect in run.runtime.event(Event::Input(Input::Touch { at, phase })) {
            run.fixtures.carry(effect);
        }
        for _ in 0..30 {
            run.fixtures.advance(100);
            run.settle();
        }
    }
    assert!(!run.on_screen(&hold));
    assert!(!run.on_screen(&remove));
}

impl Run {
    /// The Demo with `file` in the session as `test.kdbx`, as a lock leaves the Outbox.
    fn with_a_vault(file: Vec<u8>) -> Run {
        Run::with_a_vault_and(file, Vec::new())
    }

    /// As `with_a_vault`, with `inbox` (named files) in the Inbox.
    fn with_a_vault_and(file: Vec<u8>, inbox: Vec<(&str, Vec<u8>)>) -> Run {
        let mut fixtures = Fixtures::demo(Path::new(""));
        fixtures.display_of(1024, 600, 170);
        fixtures.carrying(faraday_port::storage::Carry {
            inbox: inbox
                .into_iter()
                .map(|(name, bytes)| {
                    (
                        faraday_port::Text::of(name),
                        faraday_port::bytes::Bytes::new(bytes),
                    )
                })
                .collect(),
            outbox: vec![(
                faraday_port::Text::of("test.kdbx"),
                faraday_port::bytes::Bytes::new(file),
            )],
            kept: Vec::new(),
        });
        let demo = Demo::new(DemoOptions {
            text: None,
            transfer: false,
        });
        let runtime = Runtime::new(demo, Arc::new(NoWake), Workers::Inline);
        let mut run = Run {
            runtime,
            fixtures,
            last: Vec::new(),
        };
        run.settle();
        run
    }

    fn input(&mut self, input: faraday_port::event::Input) {
        for effect in self.runtime.event(faraday_port::event::Event::Input(input)) {
            self.fixtures.carry(effect);
        }
        self.settle();
    }

    /// Whether the top layer draws a control whose press `is`.
    fn draws_where(&self, is: &dyn Fn(&Press) -> bool) -> bool {
        let hits = self.runtime.hits();
        let top = hits.iter().map(|h| h.layer).max();
        hits.iter().any(|h| Some(h.layer) == top && is(&h.press))
    }

    /// Touches the control of the top layer whose press `is`, turning the wheel over the page
    /// until it is drawn.
    fn touch_where(&mut self, is: &dyn Fn(&Press) -> bool) {
        if !self.draws_where(is) {
            self.after_the_slide();
        }
        for _ in 0..40 {
            if self.draws_where(is) {
                break;
            }
            self.input(faraday_port::event::Input::Wheel {
                at: faraday_port::values::Point { x: 1000, y: 320 },
                dx: 0,
                dy: 40,
            });
            for _ in 0..4 {
                self.fixtures.advance(100);
                self.settle();
            }
        }
        let top = self.runtime.hits().iter().map(|h| h.layer).max();
        let Some(hit) = self
            .runtime
            .hits()
            .iter()
            .find(|h| Some(h.layer) == top && is(&h.press))
        else {
            use faraday_present::Pressed as _;
            let kinds: Vec<_> = self.runtime.hits().iter().map(|h| h.press.kind()).collect();
            panic!("the control is not on the screen: {kinds:?}")
        };
        let at = faraday_port::values::Point {
            x: hit.rect.x + hit.rect.w / 2,
            y: hit.rect.y + hit.rect.h / 2,
        };
        self.fixtures.input(&[Scripted::Touch(at)]);
        self.settle();
    }

    /// Touches the control of the top layer whose press `is` where it is drawn; nothing else.
    fn touch_if_drawn(&mut self, is: &dyn Fn(&Press) -> bool) {
        if self.draws_where(is) {
            self.touch_where(is);
        }
    }
}

fn contents(is: impl Fn(&faraday_vault_contents::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::Vaults(faraday_vaults::Press::Contents(c)) if is(c))
}

fn gpg(press: faraday_gpg::Press) -> Press {
    Press::Vaults(faraday_vaults::Press::Gpg(press))
}

/// Whether the Secret out sheet is drawn: its Cancel is a control of the top layer.
fn secret_sheet_up(run: &Run) -> bool {
    run.draws_where(&|p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(
                faraday_device::Press::Secrets(_)
            ))
        )
    })
}

/// The GPG test vault's GPG keys, from the vault list: the vault opened, unlocked where it asks,
/// and its Load sheet declined.
fn at_the_gpg_keys(run: &mut Run) {
    use faraday_vault_contents::Press as C;
    run.touch_where(&|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::List(
                faraday_vault_list::Press::Open(_)
            ))
        )
    });
    let unlock = |p: &Press| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    };
    if run.draws_where(&unlock) {
        run.fixtures.input(&[Scripted::Text(faraday_port::Text::of(
            faraday_testkit::VAULT_PASSPHRASE,
        ))]);
        run.settle();
        run.touch_where(&unlock);
    }
    run.touch_if_drawn(&contents(|c| matches!(c, C::LoadNotNow)));
    run.touch_where(&contents(|c| matches!(c, C::Kind(4))));
}

/// The GPG test vault's key page: its GPG keys, and the key shown.
fn on_the_gpg_keys_page(run: &mut Run) {
    at_the_gpg_keys(run);
    run.touch_where(&contents(|c| {
        matches!(c, faraday_vault_contents::Press::Item(_))
    }));
}

/// Invariant: In Faraday Demo's Practice, Restore from a paperkey under a vault's GPG keys is drawn refused: pressing it says "Practice restores no keys" and opens no sheet.
/// Regression: The vault contents refused nothing in Practice, so Restore from a paperkey was live and opened a sheet whose every row was refused.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test reads the text the page drew"
)]
fn practice_dims_restore_from_a_paperkey() {
    let mut run = Run::with_a_vault(faraday_testkit::gpg_vault().unwrap_or_default());
    run.touch_where(&|p| {
        *p == Press::App(faraday_online::Press::Open(faraday_online::Page::Vaults(
            faraday_kernel::vaults::Page::Vaults,
        )))
    });
    at_the_gpg_keys(&mut run);
    run.runtime.record_ink(true);
    let restore = contents(|c| matches!(c, faraday_vault_contents::Press::RestoreGpg));
    let reason = faraday_strings::EN.gpg_practice_restores_nothing;
    let said = |run: &Run| {
        faraday_app_test::ink_texts(run.runtime.seen().ink)
            .iter()
            .any(|t| t == reason)
    };
    run.touch_where(&restore);
    assert!(said(&run), "the reason {reason:?} is drawn");
    assert!(
        !run.draws_where(&|p| *p == gpg(faraday_gpg::Press::PickCancel)),
        "no sheet of public keys is opened"
    );
    assert!(run.runtime.seen().sheets.is_empty());
    assert!(run.draws_where(&restore), "the contents stay");
}

/// Turns the wheel over the page until the top layer draws a control whose press `is`.
fn wheel_to(run: &mut Run, is: &dyn Fn(&Press) -> bool) {
    for _ in 0..40 {
        if run.draws_where(is) {
            return;
        }
        run.input(faraday_port::event::Input::Wheel {
            at: faraday_port::values::Point { x: 600, y: 320 },
            dx: 0,
            dy: 40,
        });
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
    }
}

/// Invariant: In Faraday Demo, Set the time opened from Sign with {key} comes back by Back to the vault page with the sheet up and the same files ticked (F63).
/// Regression: The Demo's app did not keep the vault page for the way back, so Back from Set the time stayed on Settings and the files ticked were lost.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test reads the hold's count the sheet drew"
)]
fn set_the_time_from_the_sign_sheet_comes_back_to_it() {
    let mut run = Run::with_a_vault_and(
        faraday_testkit::gpg_vault().unwrap_or_default(),
        vec![
            ("manual.pdf", b"%PDF-1.4 the manual".to_vec()),
            ("release.pdf", b"%PDF-1.4 release notes".to_vec()),
        ],
    );
    run.touch_where(&|p| {
        *p == Press::App(faraday_online::Press::Open(faraday_online::Page::Vaults(
            faraday_kernel::vaults::Page::Vaults,
        )))
    });
    on_the_gpg_keys_page(&mut run);
    let keys_page = run.page();
    run.touch_where(&|p| *p == gpg(faraday_gpg::Press::Sign));
    for k in 0..2 {
        run.touch_where(&|p| *p == gpg(faraday_gpg::Press::Tick(k)));
    }
    run.touch_where(&|p| *p == gpg(faraday_gpg::Press::SignSheet));
    run.runtime.record_ink(true);
    let hold = faraday_strings::EN
        .vault_hold_to_sign_files
        .replace("{}", "2");
    let two_ticked = |run: &mut Run| {
        wheel_to(run, &|p| *p == gpg(faraday_gpg::Press::SignCancel));
        faraday_app_test::ink_texts(run.runtime.seen().ink).contains(&hold)
    };
    assert!(two_ticked(&mut run), "both files are ticked");
    run.touch_where(&|p| *p == gpg(faraday_gpg::Press::SetTime));
    assert_eq!(run.page().0, "settings.SetTime", "Set the time is shown");
    // Back, the mouse's back button or the back key: the Demo draws no Back on Set the time.
    run.input(faraday_port::event::Input::Back);
    assert_eq!(run.page(), keys_page, "the vault page is shown again");
    assert!(
        two_ticked(&mut run),
        "the sheet is up with both files ticked"
    );
}

/// Invariant: In Faraday Demo a GPG key's kept revocation, exported on its page in a vault, is offered on the Secret out sheet; Escape over the sheet is its Cancel and the key's page stays; leaving the key's page for another page by the navigation while the sheet is up (the mouse's Forward: the sheet covers the bar, the sidebar and Home) takes the sheet off the screen, nothing of the certificate is kept as an image, and the sheet is up again when the page is shown again (A13: kept until a lock).
/// Regression: The Demo had no close for the Secret out sheet when a page was left, so a revocation certificate stayed on its sheet over the next page; or the Demo dropped the vault owner's offer and the certificate never reached the sheet; or leaving the page wiped the certificate on the sheet, so the person exported it again.
/// Owner: app
#[test]
fn a_gpg_revocation_goes_to_the_secret_sheet_and_is_kept_with_its_page() {
    use faraday_online::Page;
    use faraday_port::event::{Input, Key};
    let mut run = Run::with_a_vault(faraday_testkit::gpg_vault().unwrap_or_default());
    run.touch_where(&|p| {
        *p == Press::App(faraday_online::Press::Open(Page::Vaults(
            faraday_kernel::vaults::Page::Vaults,
        )))
    });
    on_the_gpg_keys_page(&mut run);
    let keys_page = run.page();
    // Export the kept revocation: the sheet comes up; Escape is its Cancel and the page stays.
    run.touch_where(&|p| *p == gpg(faraday_gpg::Press::ExportRevocation));
    assert!(
        secret_sheet_up(&run),
        "the kept revocation is on the Secret out sheet"
    );
    run.input(Input::Key(Key::Escape));
    assert!(!secret_sheet_up(&run));
    assert_eq!(run.page(), keys_page);
    // Settings opened from the sidebar and left by Back: Forward would reopen it.
    let settings = Press::App(faraday_online::Press::Open(Page::Settings(
        faraday_settings::Page::Settings,
    )));
    run.touch_where(&|p| *p == settings);
    let settings_page = run.page();
    assert_ne!(settings_page, keys_page);
    run.input(Input::Back);
    on_the_gpg_keys_page(&mut run);
    assert_eq!(run.page(), keys_page);
    // Exported again: the sheet comes up, and the mouse's Forward leaves the key's page.
    run.touch_where(&|p| *p == gpg(faraday_gpg::Press::ExportRevocation));
    assert!(secret_sheet_up(&run));
    run.input(Input::Forward);
    assert_eq!(run.page(), settings_page);
    assert!(!secret_sheet_up(&run), "the sheet left with its page");
    assert!(run.runtime.seen().kept.iter().all(|k| !k.secret));
    // Back on the vault pages: the sheet is up again with them.
    run.input(Input::Back);
    assert!(secret_sheet_up(&run), "the sheet is up again with its page");
}

/// Invariant: A sheet the Demo opens over a page stands in the window less the strip: every control it draws is wholly above the strip's top.
/// Regression: The Demo lays a sheet out at the whole window's height, so its buttons fall under the strip, hidden and out of reach.
/// Owner: app
#[test]
fn a_sheet_over_the_demos_page_draws_its_controls_above_the_strip() {
    let mut run = Run::start();
    let samples = strip(faraday_strip::Press::Menu(faraday_strip::Menu::Samples));
    let top = run
        .runtime
        .hits()
        .iter()
        .filter(|h| h.press == samples)
        .map(|h| h.rect.y)
        .min()
        .expect("the strip is drawn");
    open_remove_every_key_sheet(&mut run);
    // The strip's stick pills stay live over a sheet and are not the sheet's controls.
    let sheet: Vec<_> = run
        .runtime
        .hits()
        .iter()
        .filter(|h| h.layer > 0 && !matches!(h.press, Press::App(faraday_online::Press::Strip(_))))
        .collect();
    assert!(!sheet.is_empty(), "the sheet is up");
    assert!(
        sheet.iter().all(|h| h.rect.y + h.rect.h <= top),
        "a control of the sheet is under the strip at {top}"
    );
}

/// The press the Demo makes of one of Guide's.
fn guide(is: impl Fn(&faraday_guide_sheet::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Guide(g))) if is(g)
        )
    }
}

/// Invariant: In Faraday Demo on a window that holds the pane, the ? on the top app bar opens Guide as the pane with its close button, and the close button puts it away.
/// Regression: Guide's pane drawn for the device app only, so the Demo's ? opens a guide nothing shows.
/// Owner: app
#[test]
fn the_demos_question_mark_opens_the_pane_and_its_close_puts_it_away() {
    let mut run = Run::start_at(1920, 1080, 160);
    let touch_where = |run: &mut Run, is: &dyn Fn(&Press) -> bool| {
        run.after_the_slide();
        let hit = run
            .runtime
            .hits()
            .iter()
            .find(|h| is(&h.press))
            .expect("the control is drawn");
        let at = faraday_port::values::Point {
            x: hit.rect.x + hit.rect.w / 2,
            y: hit.rect.y + hit.rect.h / 2,
        };
        run.fixtures.input(&[Scripted::Touch(at)]);
        run.settle();
        run.after_the_slide();
    };
    let drawn =
        |run: &Run, is: &dyn Fn(&Press) -> bool| run.runtime.hits().iter().any(|h| is(&h.press));
    let opens = guide(|p| matches!(p, faraday_guide_sheet::Press::Open(_)));
    let closes = guide(|p| matches!(p, faraday_guide_sheet::Press::Close));
    assert!(!drawn(&run, &closes));
    touch_where(&mut run, &opens);
    assert!(drawn(&run, &closes), "the pane's close button");
    touch_where(&mut run, &closes);
    assert!(!drawn(&run, &closes), "the pane is away");
}

/// Invariant: In Faraday Demo, Restore's Custom path on Keys takes the path typed with the keyboard and Enter: the row's Clear is then drawn, and Clear puts the standard path back.
/// Regression: Restore's field takes no keys by the route from the root in the Demo, so a custom path can be typed on the device and not in the Demo.
/// Owner: app
#[test]
fn restores_custom_path_is_typed_in_the_demo() {
    use faraday_port::event::{Input, Key};
    let restore = |p: faraday_restore::Press| {
        Press::App(faraday_online::Press::Device(
            faraday_device::Press::Wallets(faraday_wallets_area::Press::Restore(
                faraday_present::FlowPress::Own(p),
            )),
        ))
    };
    let mut run = Run::start();
    use faraday_present::Pressed as _;
    run.touch(&Press::App(faraday_online::Press::StartMenu));
    run.touch_where(&|p: &Press| p.kind() == "faraday-home.Restore");
    run.touch_where(&|p: &Press| {
        *p == restore(faraday_restore::Press::Vault(
            faraday_present::vault_first::VaultPress::No,
        ))
    });
    run.touch_where(&|p: &Press| *p == restore(faraday_restore::Press::Kind(0)));
    run.touch_where(&|p: &Press| *p == restore(faraday_restore::Press::Seeds));
    run.touch_where(&|p: &Press| *p == restore(faraday_restore::Press::CustomPath));
    for c in "/5".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.input(Input::Key(Key::Enter));
    let clear = restore(faraday_restore::Press::ClearPath);
    assert!(
        !run.draws_where(&|p: &Press| *p == restore(faraday_restore::Press::UseTyped)),
        "Enter takes the path"
    );
    run.touch_where(&|p: &Press| *p == clear);
    assert!(!run.draws_where(&|p: &Press| *p == clear));
}

/// Invariant: In Faraday Demo a name typed in a stick file's Rename popup on Files goes into its field and Enter renames the file on the stick.
/// Regression: The Demo's root sent Enter on Files to the focus ring, so Enter in the Rename popup did nothing in Faraday Demo while the device renamed.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn enter_in_a_stick_files_rename_popup_renames_it_in_the_demo() {
    use faraday_port::event::{Input, Key};
    use faraday_present::Pressed as _;
    struct Kit(std::path::PathBuf);
    impl Drop for Kit {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let kit = Kit(std::env::temp_dir().join(format!("demo-product-rename-{}", std::process::id())));
    std::fs::create_dir_all(kit.0.join("stick")).expect("the kit folder");
    std::fs::write(kit.0.join("stick").join("note.txt"), b"note").expect("the file");
    let mut fixtures = Fixtures::demo(&kit.0);
    fixtures.display_of(1024, 600, 170);
    let demo = Demo::new(DemoOptions {
        text: None,
        transfer: false,
    });
    let runtime = Runtime::new(demo, Arc::new(NoWake), Workers::Inline);
    let mut run = Run {
        runtime,
        fixtures,
        last: Vec::new(),
    };
    run.settle();
    let stick = faraday_port::storage::StickId(faraday_port::Text::of("stick"));
    run.fixtures.input(&[Scripted::Stick(stick, true)]);
    run.settle();
    run.runtime.record_ink(true);
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Device(faraday_device::Page::FILES),
    )));
    run.touch_where(&|p| p.kind() == "faraday-stick-visit.Menu");
    run.touch_where(&|p| p.kind() == "faraday-stick-visit.Rename");
    for _ in 0..4 {
        run.input(Input::Key(Key::Backspace));
    }
    for c in "memo".chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    assert!(
        run.draws_where(&|p| p.kind() == "faraday-stick-visit.RenameGo"),
        "the popup is up"
    );
    run.input(Input::Key(Key::Enter));
    for _ in 0..5 {
        run.fixtures.advance(100);
        run.settle();
    }
    assert!(
        !run.draws_where(&|p| p.kind() == "faraday-stick-visit.RenameGo"),
        "Enter closes the popup"
    );
    let said = faraday_port::Text::fill(faraday_strings::EN.rename_done, &["note.txt", "memo.txt"]);
    let texts = faraday_app_test::ink_texts(run.runtime.seen().ink);
    assert!(
        texts.iter().any(|t| t == said.as_str()),
        "Enter renamed the file on the stick: {texts:?}"
    );
}
