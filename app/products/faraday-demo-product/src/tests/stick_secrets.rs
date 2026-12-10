//! With a stick in, nothing of a key is entered or shown in Faraday Demo, as on the device: a
//! stick put in while New key's dice are being rolled takes no further roll and draws neither the
//! roll just made nor Words so far, and once it is pulled the rolls count again (SECURITY-MODEL,
//! "A stick plugged in while a vault is open"; FLOWS, "A making's entries and its working count
//! as secrets").

use std::sync::Arc;

use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_key_making::{Press as M, Way};
use faraday_keygen::Press as P;
use faraday_present::FlowPress;
use faraday_present::Pressed as _;
use faraday_runtime::{Runtime, Workers};
use faraday_strings::EN;

use super::{NoWake, Run};
use crate::{Demo, DemoOptions, Press};

/// The wide display and the Pi's panel.
const SIZES: [(u16, u16, u16); 2] = [(1280, 800, 160), (480, 640, 286)];

/// The kit folder with one empty stick in it; it goes when the test ends, failed or not.
struct Kit(std::path::PathBuf);

impl Kit {
    #[expect(
        clippy::disallowed_methods,
        reason = "the fixture stick is a folder the test makes and takes away"
    )]
    fn with_an_empty_stick(size: (u16, u16, u16)) -> Kit {
        let dir = std::env::temp_dir().join(format!(
            "demo-product-stick-secrets-{}-{}",
            std::process::id(),
            size.0
        ));
        std::fs::create_dir_all(dir.join("stick")).expect("the kit folder");
        Kit(dir)
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
impl Drop for Kit {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn stick() -> faraday_port::storage::StickId {
    faraday_port::storage::StickId(faraday_port::Text::of("stick"))
}

/// The Demo with the kit's stick at hand, not plugged in, on a display of `size`.
#[expect(
    clippy::disallowed_methods,
    reason = "the test reads the text the page drew"
)]
fn demo_with_a_stick_at_hand(kit: &Kit, size: (u16, u16, u16)) -> Run {
    let mut fixtures = Fixtures::demo(&kit.0);
    fixtures.display_of(size.0, size.1, size.2);
    let demo = Demo::new(DemoOptions {
        text: None,
        transfer: false,
    });
    let mut run = Run {
        runtime: Runtime::new(demo, Arc::new(NoWake), Workers::Inline),
        fixtures,
        last: Vec::new(),
    };
    run.settle();
    plug(&mut run, false);
    run.runtime.record_ink(true);
    run
}

fn rest(run: &mut Run) {
    for _ in 0..6 {
        run.fixtures.advance(100);
        run.settle();
    }
}

/// The stick put in, or pulled.
fn plug(run: &mut Run, put_in: bool) {
    run.fixtures.input(&[Scripted::Stick(stick(), put_in)]);
    run.settle();
    rest(run);
}

/// A press on New key's page.
fn new_key(p: FlowPress<faraday_keygen::Step, P>) -> Press {
    Press::App(faraday_online::Press::Device(faraday_device::Press::Keys(
        faraday_keys_area::Press::KeyGen(p),
    )))
}

fn making(m: M) -> Press {
    new_key(FlowPress::Own(P::Making(m)))
}

/// New key opened from Home's Tools, by drawn hits, twelve words of dice on buttons.
fn open_new_key_on_dice(run: &mut Run) {
    run.touch_where(&|p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
                faraday_home::Press::Place(faraday_home::Place::Tools)
            )))
        ) || *p
            == Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
                faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
            )))
    });
    assert!(
        reach(run, &|p| {
            *p == Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
                faraday_tools_area::Press::Catalog(faraday_kernel::Tool::NewKey),
            )))
        }),
        "New key's tile: {:?}",
        run.runtime
            .hits()
            .iter()
            .map(|h| h.press.kind())
            .collect::<Vec<_>>()
    );
    rest(run);
    for m in [
        new_key(FlowPress::Own(P::Start(0))),
        making(M::Words(12)),
        making(M::Way(Way::DiceWords.index())),
        making(M::Typing(false)),
    ] {
        assert!(reach(run, &|p| *p == m), "{:?}", m.kind());
        rest(run);
    }
}

/// The wheel turned over the page, down then up, until a control whose press `is` is drawn, and
/// that control touched; false where it is drawn nowhere.
fn reach(run: &mut Run, is: &dyn Fn(&Press) -> bool) -> bool {
    for dy in [40, -40] {
        for _ in 0..30 {
            if run.draws_where(is) {
                run.touch_where(is);
                return true;
            }
            for x in [240, 640, 1000] {
                run.input(faraday_port::event::Input::Wheel {
                    at: faraday_port::values::Point { x, y: 320 },
                    dx: 0,
                    dy,
                });
            }
            rest(run);
        }
    }
    false
}

/// Every line of text drawn, the page turned from its top to its foot.
fn all_texts(run: &mut Run) -> Vec<String> {
    let wheel = |run: &mut Run, dy: i16| {
        for x in [240, 900] {
            run.input(faraday_port::event::Input::Wheel {
                at: faraday_port::values::Point { x, y: 320 },
                dx: 0,
                dy,
            });
        }
        rest(run);
    };
    for _ in 0..20 {
        wheel(run, -40);
    }
    let mut seen = faraday_app_test::ink_texts(run.runtime.seen().ink);
    for _ in 0..30 {
        wheel(run, 8);
        seen.extend(faraday_app_test::ink_texts(run.runtime.seen().ink));
    }
    seen
}

/// The rolls counted: the "n of m rolls" line's n, read across the lines it wraps on.
fn rolls(run: &mut Run) -> Option<usize> {
    let texts = all_texts(run);
    let words: Vec<&str> = texts.iter().flat_map(|t| t.split_whitespace()).collect();
    words.windows(4).find_map(|w| {
        (w[1] == "of" && w[3] == "rolls")
            .then(|| w[0].parse().ok())
            .flatten()
    })
}

/// Whether anything of the key is drawn: the roll just made, Words so far or its eye.
fn working_drawn(run: &mut Run) -> bool {
    let texts = all_texts(run);
    texts.iter().any(|t| t.starts_with("Last: "))
        || texts.iter().any(|t| t.starts_with(EN.keygen_words_so_far))
        || run.draws_where(&|p| *p == making(M::Show))
}

/// One roll pressed on the pad, where its key is drawn; false where it is drawn nowhere.
fn roll(run: &mut Run) -> bool {
    let three = making(M::Roll(3));
    let pressed = reach(run, &|p| *p == three);
    rest(run);
    pressed
}

/// Invariant: In Faraday Demo, a stick put in while New key's dice are rolled takes no further roll and draws neither the roll just made nor Words so far; once the stick is pulled a roll counts again and the working is drawn, at a wide display and on the Pi's panel.
/// Regression: With the stick in, the pad took rolls and Words so far showed the words they made, with "Remove the stick to keep working" at the foot.
/// Owner: app
#[test]
fn a_stick_put_in_mid_making_takes_no_roll_and_shows_nothing_in_the_demo() {
    for size in SIZES {
        let kit = Kit::with_an_empty_stick(size);
        let mut run = demo_with_a_stick_at_hand(&kit, size);
        open_new_key_on_dice(&mut run);
        assert!(roll(&mut run), "{size:?}: the pad takes a roll");
        assert_eq!(rolls(&mut run), Some(1), "{size:?}: the first roll counts");
        assert!(
            working_drawn(&mut run),
            "{size:?}: the roll just made is drawn"
        );
        plug(&mut run, true);
        // The Lock sheet the stick raises is put away unanswered; the page stands under "Remove
        // the stick to keep working".
        let away = Press::App(faraday_online::Press::Device(faraday_device::Press::Power(
            faraday_power::Press::Away,
        )));
        run.touch_if_drawn(&|p| *p == away);
        rest(&mut run);
        let _ = roll(&mut run);
        run.fixtures
            .input(&[Scripted::Key(faraday_port::event::Key::Char('4'))]);
        rest(&mut run);
        assert!(
            !working_drawn(&mut run),
            "{size:?}: nothing of the key is drawn"
        );
        assert_eq!(rolls(&mut run), Some(1), "{size:?}: no roll is taken");
        plug(&mut run, false);
        assert!(roll(&mut run), "{size:?}: the pad takes a roll again");
        assert_eq!(rolls(&mut run), Some(2), "{size:?}: a roll counts again");
    }
}

/// What the screen draws now, less the notice a stick's coming or going stands for a while.
fn drawn_now(run: &mut Run) -> Vec<String> {
    rest(run);
    let mut texts = faraday_app_test::ink_texts(run.runtime.seen().ink);
    texts.retain(|t| !t.starts_with("Stick "));
    texts
}

/// "Remove the stick to keep working", the frame's one notice of a stick in the way, is drawn.
fn notice_drawn(run: &mut Run) -> bool {
    let line = faraday_port::Text::fill(EN.notices_remove_medium, &[EN.medium_stick_inline]);
    drawn_now(run).iter().any(|t| t == line.as_str())
}

/// Letters typed on a keyboard, one key at a time.
fn keyboard(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.fixtures
            .input(&[Scripted::Key(faraday_port::event::Key::Char(c))]);
        run.settle();
    }
}

/// Invariant: In Faraday Demo, with a stick in and nothing held, Add a key, a page that takes a secret, stands under the frame's one notice "Remove the stick to keep working" and its word grid takes no key typed; once the stick is pulled the notice goes and a letter goes in, at a wide display and on the Pi's panel.
/// Regression: The notice stood only while the session held something, so a secret page opened with a stick in and nothing held refused every key with nothing saying why.
/// Owner: app
#[test]
fn a_secret_page_opened_with_a_stick_in_stands_under_the_one_notice_in_the_demo() {
    for size in SIZES {
        let kit = Kit::with_an_empty_stick(size);
        let mut run = demo_with_a_stick_at_hand(&kit, size);
        plug(&mut run, true);
        let away = Press::App(faraday_online::Press::Device(faraday_device::Press::Power(
            faraday_power::Press::Away,
        )));
        run.touch_if_drawn(&|p| *p == away);
        rest(&mut run);
        run.touch_where(&|p| {
            matches!(
                p,
                Press::App(faraday_online::Press::Device(faraday_device::Press::Home(
                    faraday_home::Press::Place(faraday_home::Place::Tools)
                )))
            ) || *p
                == Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
                    faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
                )))
        });
        rest(&mut run);
        assert!(
            reach(&mut run, &|p| {
                *p == Press::App(faraday_online::Press::Device(faraday_device::Press::Tools(
                    faraday_tools_area::Press::Catalog(faraday_kernel::Tool::AddKey),
                )))
            }),
            "{size:?}: Add a key's tile"
        );
        assert!(notice_drawn(&mut run), "{size:?}: the notice stands");
        let held = drawn_now(&mut run);
        keyboard(&mut run, "leader");
        assert_eq!(drawn_now(&mut run), held, "{size:?}: the grid takes no key");
        plug(&mut run, false);
        assert!(!notice_drawn(&mut run), "{size:?}: the notice goes");
        let out = drawn_now(&mut run);
        keyboard(&mut run, "leader");
        assert_ne!(
            drawn_now(&mut run),
            out,
            "{size:?}: a letter goes in once it is out"
        );
    }
}
