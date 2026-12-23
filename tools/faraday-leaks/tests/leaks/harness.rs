//! What every leak flow shares: the device product run whole on the small panel, a person's
//! touches and keys in, the scan armed over the flow's own thread, and the answer of the scan.

use std::path::Path;
use std::sync::Arc;

use faraday_device::PublishedPress;
use faraday_device_product::{AppPress, Device, Page, Press};
use faraday_fixture_adapters::{Fixtures, Scripted};
use faraday_leak_scan::Leak;
use faraday_port::event::{Event, Input, Key};
use faraday_port::values::Point;
use faraday_port::{Adapters, Waker};
use faraday_present::Pressed as _;
use faraday_runtime::{Phase, Runtime, Workers};

struct NoWake;

impl Waker for NoWake {
    fn wake(&self) {}
}

/// The device's runtime on a 480 by 640 display at 286 dpi, which is the small panel, run with
/// `Workers::Inline` so every job runs on the flow's own thread (05 §9).
pub struct Run {
    /// Boxed, so that what the model holds inline is in a block the scan reads too.
    pub runtime: Box<Runtime<Device>>,
    pub fixtures: Fixtures,
    /// Where the wheel turns: the right-hand part of the display, where a wide layout's pane is.
    pub wheel_at: Point,
}

impl Run {
    /// The small panel's width on a tall display, where Explore's eyes are drawn (on the 640 high
    /// panel Explore has no scrolling region and its eyes are never a hit).
    pub fn tall() -> Run {
        Run::start_at(480, 2400, 286)
    }

    /// The product on a display of `width` by `height` pixels at `dpi`, started with the scan
    /// armed over this thread, so every block the run keeps is listed from the first.
    pub fn start_at(width: u16, height: u16, dpi: u16) -> Run {
        Run::start_with(width, height, dpi, None)
    }

    /// The tall display with the test vault already in the session's files, as a lock leaves the
    /// Outbox.
    pub fn tall_with_vault() -> Run {
        Run::tall_with(faraday_testkit::test_vault().unwrap_or_default())
    }

    /// The tall display with the vault `file` in the session's files, as a lock leaves the Outbox.
    pub fn tall_with(file: Vec<u8>) -> Run {
        Run::start_with(
            480,
            2400,
            286,
            Some(faraday_port::storage::Carry {
                inbox: Vec::new(),
                outbox: vec![(
                    faraday_text::Text::of("test.kdbx"),
                    faraday_port::bytes::Bytes::new(file),
                )],
                kept: Vec::new(),
            }),
        )
    }

    /// The tall display with what a lock left, `carry`.
    pub fn tall_carrying(carry: faraday_port::storage::Carry) -> Run {
        Run::start_with(480, 2400, 286, Some(carry))
    }

    /// The tall display with the fixture sticks of folder `kit` (a stick plugged in at the start
    /// for each folder in it).
    pub fn tall_with_sticks(kit: &Path) -> Run {
        Run::start_kit(kit, 480, 2400, 286, None)
    }

    fn start_with(
        width: u16,
        height: u16,
        dpi: u16,
        carry: Option<faraday_port::storage::Carry>,
    ) -> Run {
        Run::start_kit(Path::new(""), width, height, dpi, carry)
    }

    fn start_kit(
        kit: &Path,
        width: u16,
        height: u16,
        dpi: u16,
        carry: Option<faraday_port::storage::Carry>,
    ) -> Run {
        Leak::arm();
        let mut fixtures = Fixtures::device(kit);
        fixtures.display_of(width, height, dpi);
        if let Some(carry) = carry {
            fixtures.carrying(carry);
        }
        let runtime = Box::new(Runtime::new(Device, Arc::new(NoWake), Workers::Inline));
        let wheel_at = Point {
            x: i32::from(width) * 3 / 4,
            y: i32::from(height) / 2,
        };
        let mut run = Run {
            runtime,
            fixtures,
            wheel_at,
        };
        // No flow looks at a picture: the scan is of the blocks, a painted frame's pixels are no
        // form it looks for, and painting is most of a run's time.
        run.runtime.leave_unpainted(true);
        run.settle();
        run
    }

    /// Carries every event and effect until the runtime is quiet and a frame is drawn.
    pub fn settle(&mut self) {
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
        let _ = self.runtime.frame();
    }

    /// Lets the frames after the last input draw.
    pub fn rest(&mut self) {
        self.fixtures.advance(500);
        self.settle();
    }

    /// Whether the top layer draws a control whose press `is`.
    pub fn draws_where(&self, is: impl Fn(&Press) -> bool) -> bool {
        let hits = self.runtime.hits();
        let top = hits.iter().map(|h| h.layer).max();
        hits.iter().any(|h| Some(h.layer) == top && is(&h.press))
    }

    /// Touches the control of the top layer whose press `is`.
    #[track_caller]
    pub fn touch_where(&mut self, is: impl Fn(&Press) -> bool) {
        let top = self.runtime.hits().iter().map(|h| h.layer).max();
        let rect = self
            .runtime
            .hits()
            .iter()
            .find(|h| Some(h.layer) == top && is(&h.press))
            .map(|h| h.rect);
        let Some(rect) = rect else {
            panic!("the control is not on the screen: {}", self.on_screen());
        };
        let at = Point {
            x: rect.x + rect.w / 2,
            y: rect.y + rect.h / 2,
        };
        self.fixtures.input(&[Scripted::Touch(at)]);
        self.settle();
        self.after_the_slide();
    }

    /// The controls and the text on the screen, for the message of a press that found nothing.
    pub fn on_screen(&mut self) -> String {
        self.ink(true);
        let hits = self.runtime.hits().iter();
        let hits: Vec<_> = hits
            .map(|h| format!("{}@{}", h.press.kind(), h.layer))
            .collect();
        let texts = faraday_app_test::ink_texts(self.runtime.seen().ink);
        format!("{hits:?} {texts:?}")
    }

    /// Waits as a person waits for a pane or a sheet that slides in to stand still before looking
    /// at it or pressing in it (it takes 600 ms; F352 point 3).
    pub fn after_the_slide(&mut self) {
        for _ in 0..8 {
            if !self.runtime.seen().sliding {
                return;
            }
            self.fixtures.advance(100);
            self.settle();
        }
    }

    /// Wheels the page down, then back up, until a control whose press `is` is drawn, then touches it.
    #[track_caller]
    pub fn bring_where(&mut self, is: impl Fn(&Press) -> bool) {
        self.wheel_to(&is);
        self.touch_where(is);
    }

    /// Wheels the page down, then back up, until a control whose press `is` is drawn.
    pub fn wheel_to(&mut self, is: impl Fn(&Press) -> bool) {
        for step in 0..120 {
            if self.runtime.hits().iter().any(|h| is(&h.press)) {
                break;
            }
            self.input(Input::Wheel {
                at: self.wheel_at,
                dx: 0,
                dy: if step < 40 { 40 } else { -40 },
            });
            for _ in 0..4 {
                self.fixtures.advance(100);
                self.settle();
            }
        }
    }

    pub fn input(&mut self, input: Input) {
        for effect in self.runtime.event(Event::Input(input)) {
            self.fixtures.carry(effect);
        }
        self.settle();
        self.after_the_slide();
    }

    /// Characters typed on the keyboard, one key each.
    pub fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.input(Input::Key(Key::Char(c)));
        }
        self.rest();
    }

    /// Characters typed on the keyboard faster than a frame is drawn, for a long row of entries
    /// that all go to one place: a frame for each is what a flow's time goes to.
    pub fn typed_at_once(&mut self, text: &str) {
        let keys: Vec<Scripted> = text.chars().map(|c| Scripted::Key(Key::Char(c))).collect();
        self.fixtures.input(&keys);
        self.settle();
        self.rest();
    }

    /// Turns the ink record on or off. A flow reads it to know a reveal was reached, and turns it
    /// off before the scan: the record is a copy of what was drawn. The page is drawn again at
    /// once, so what is read is this page's, and none of the record is left once it is off.
    pub fn ink(&mut self, on: bool) {
        self.runtime.record_ink(on);
        // Asks for a frame too: turning the record on or off does not.
        self.runtime.leave_unpainted(true);
        self.rest();
    }

    /// Whether the last frame drew a line of text holding `text`.
    pub fn shows(&self, text: &str) -> bool {
        faraday_app_test::ink_texts(self.runtime.seen().ink)
            .iter()
            .any(|line| line.contains(text))
    }

    /// Whether the product ended its process (a Lock does).
    pub fn ended(&self) -> bool {
        self.runtime.phase() == Phase::Ended
    }
}

/// A press of the device composite's page.
pub fn device(press: faraday_device::Press) -> impl Fn(&Press) -> bool {
    move |p| *p == Press::App(AppPress::Device(press.clone()))
}

/// A press of the keys area's page.
pub fn keys(is: impl Fn(&faraday_keys_area::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::App(AppPress::Device(faraday_device::Press::Keys(k))) if is(k))
}

/// The Tools tile of `tool`, wheeled into view and touched.
#[track_caller]
pub fn open_tool(run: &mut Run, tool: faraday_kernel::Tool) {
    let rail = |p: &Press| matches!(p, Press::App(AppPress::Open(Page::Device(d))) if *d == faraday_device::Page::TOOLS);
    if run.draws_where(rail) {
        run.touch_where(rail);
    } else {
        run.touch_where(device(faraday_device::Press::Home(
            faraday_home::Press::Place(faraday_home::Place::Tools),
        )));
    }
    run.bring_where(device(faraday_device::Press::Tools(
        faraday_tools_area::Press::Catalog(tool),
    )));
    run.rest();
}

/// `words` typed on Add a key and added; the Published words caution that a published key opens
/// is answered with Keep, which the flows' published test secrets need.
pub fn add_key(run: &mut Run, words: &str) {
    open_tool(run, faraday_kernel::Tool::AddKey);
    run.typed(words);
    run.touch_where(|p| p.kind() == "faraday-add-key.Add");
    run.rest();
    if run.draws_where(device(faraday_device::Press::Published(
        PublishedPress::Keep,
    ))) {
        run.touch_where(device(faraday_device::Press::Published(
            PublishedPress::Keep,
        )));
    }
    run.rest();
}

/// `words` added with `passphrase` typed in the passphrase field, twice, with the eye opened once
/// between (a passphrase typed on the keyboard waits for the eye).
pub fn add_key_with_passphrase(run: &mut Run, words: &str, passphrase: &str) {
    open_tool(run, faraday_kernel::Tool::AddKey);
    run.typed(words);
    let pass = |press| {
        device(faraday_device::Press::Keys(
            faraday_keys_area::Press::AddKey(faraday_add_key::Press::Pass(press)),
        ))
    };
    run.touch_where(pass(faraday_pass_field::Press::Box(
        faraday_pass_field::Which::First,
    )));
    run.typed(passphrase);
    run.touch_where(pass(faraday_pass_field::Press::Eye));
    run.touch_where(pass(faraday_pass_field::Press::Box(
        faraday_pass_field::Which::Again,
    )));
    run.typed(passphrase);
    run.touch_where(|p| p.kind() == "faraday-add-key.Add");
    run.rest();
    answer_published(run);
}

/// A key added from one line of the form `form` (an extended private key, a hex seed).
pub fn add_line_key(run: &mut Run, form: faraday_forms::Form, line: &str) {
    typed_in_the_form(run, form, line);
    run.touch_where(|p| p.kind() == "faraday-add-key.Recover");
    answer_published(run);
}

/// A key added from its codex32 `string`, which Add share takes and the strings of its set in the
/// open vaults complete.
pub fn add_codex32_key(run: &mut Run, string: &str) {
    typed_in_the_form(run, faraday_forms::Form::Codex32, string);
    run.touch_where(|p| p.kind() == "faraday-add-key.Part");
    answer_published(run);
}

/// Add a key opened on the form `form`, with `line` typed in it.
fn typed_in_the_form(run: &mut Run, form: faraday_forms::Form, line: &str) {
    open_tool(run, faraday_kernel::Tool::AddKey);
    let ways = |press| {
        device(faraday_device::Press::Keys(
            faraday_keys_area::Press::AddKey(faraday_add_key::Press::Ways(press)),
        ))
    };
    let form_press = ways(faraday_ways_in::Press::Form(form.code()));
    if !run.draws_where(&form_press) {
        run.touch_where(ways(faraday_ways_in::Press::OtherForms));
        run.rest();
    }
    run.touch_where(form_press);
    run.typed(line);
}

fn answer_published(run: &mut Run) {
    let keep = device(faraday_device::Press::Published(PublishedPress::Keep));
    if run.draws_where(&keep) {
        run.touch_where(&keep);
    }
    run.rest();
}

/// The Devices sheet's I understand, which lets the first secret of the session show.
pub fn understood(run: &mut Run) {
    if run.draws_where(device(faraday_device::Press::Devices(
        faraday_devices::Press::Understood,
    ))) {
        run.touch_where(device(faraday_device::Press::Devices(
            faraday_devices::Press::Understood,
        )));
    }
}

/// The lock of an idle device: no input, minutes pass, and the device locks itself and ends the
/// product. The menu's Lock is drawn only on the small panel, where the tall layout the eyes need
/// is not; the idle lock is the same lock (`Top::Lock`). It waits while work is under way that a lock
/// would lose: [`press_lock`].
pub fn lock(run: &mut Run) {
    for _ in 0..120 {
        if run.ended() {
            break;
        }
        run.fixtures.advance(60_000);
        run.settle();
    }
    assert!(run.ended(), "the idle lock did not end the product");
}

/// The bar's menu's Lock, and the Lock sheet's where it asks first: for work the idle lock waits
/// for (a key being made, a backup under way).
pub fn press_lock(run: &mut Run) {
    use faraday_power::Press as P;
    let lock = |p: &Press| *p == Press::App(AppPress::Lock);
    for menu in [AppPress::PowerMenu, AppPress::More] {
        let menu = Press::App(menu);
        if !run.draws_where(lock) && run.draws_where(|p| *p == menu) {
            run.touch_where(|p| *p == menu);
            run.rest();
        }
    }
    run.touch_where(lock);
    run.rest();
    for sure in [P::Lock, P::LockWithoutSealing] {
        let sure = device(faraday_device::Press::Power(sure));
        if !run.ended() && run.draws_where(&sure) {
            run.touch_where(&sure);
            run.rest();
        }
    }
    if !run.ended() {
        panic!("Lock did not end the product: {}", run.on_screen());
    }
}

/// Names the forms of the secret the flow plants: the scan looks for each.
pub fn watch(forms: &[&[u8]]) {
    for form in forms {
        Leak::watch(form);
    }
}

/// The scan's answer: no live block of the flow's thread holds a watched form. After a Lock the
/// run stays alive (its phase is ended and the runtime has dropped the model): dropping it would
/// free every block and prove nothing.
#[track_caller]
pub fn nothing_live(what: &str) {
    assert!(!Leak::live(), "{what}: a copy of the secret is live");
}

/// How many live blocks hold a watched form now: the store's own copy of what it keeps, and any
/// the page still holds. A flow takes it before a reveal and compares it after.
pub fn copies() -> usize {
    Leak::copies()
}

/// The secret is live now, `more_than` what was live before the page took it: what a flow asks
/// while it is shown or typed, with the ink record off (a copy of its own), so that finding none
/// after says something.
#[track_caller]
pub fn held_now(what: &str, more_than: usize) {
    let now = Leak::copies();
    assert!(
        now > more_than,
        "{what}: {now} copies are live while it is held, {more_than} before: the flow watches nothing"
    );
}

/// The scan's answer after a reveal closed: no more live copies than `before` the reveal. The
/// store keeps its own copy of a key's words, so a reveal's check is that it left none beyond it.
#[track_caller]
pub fn no_more_than(what: &str, before: usize) {
    let now = Leak::copies();
    assert!(
        now <= before,
        "{what}: {now} copies are live, {before} were before the reveal"
    );
}

/// Leaves the page for Home, through the drawn Home entry of the rail or of the bar at the foot,
/// whose place the on-screen keyboard takes while it is up: it is hidden first.
#[track_caller]
pub fn home(run: &mut Run) {
    use faraday_device_product::{AppPress, Page};
    let hide = |p: &Press| *p == Press::App(AppPress::KeyboardHide);
    if run.draws_where(hide) {
        run.touch_where(hide);
        run.rest();
    }
    run.touch_where(|p| *p == Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home))));
    run.rest();
}

/// Brings the control whose press `is` into view, holds it down until its hold is full, and lets go.
#[track_caller]
pub fn hold_where(run: &mut Run, is: impl Fn(&Press) -> bool) {
    use faraday_port::event::TouchPhase;
    run.wheel_to(&is);
    let top = run.runtime.hits().iter().map(|h| h.layer).max();
    let rect = run
        .runtime
        .hits()
        .iter()
        .find(|h| Some(h.layer) == top && is(&h.press))
        .map(|h| h.rect);
    let Some(rect) = rect else {
        panic!("the hold is not on the screen: {}", run.on_screen());
    };
    let at = Point {
        x: rect.x + rect.w / 2,
        y: rect.y + rect.h / 2,
    };
    run.input(Input::Touch {
        at,
        phase: TouchPhase::Down,
    });
    for _ in 0..30 {
        run.fixtures.advance(100);
        run.settle();
    }
    run.input(Input::Touch {
        at,
        phase: TouchPhase::Up,
    });
    run.rest();
}

/// The scan's answer after a lock that keeps a secret's files by design: the Outbox crosses the
/// lock in what the fixtures were given to keep. Of that, only the Outbox's files whose names end
/// with one of `files` hold `form`, and each of those does. Then the fixtures go, with every block
/// of theirs (what was kept, a stick's copy), and what is left is the app's: no watched form is in
/// it.
#[track_caller]
pub fn only_in_the_outbox(run: &mut Run, what: &str, files: &[&str], form: Vec<u8>) {
    let holds = |bytes: &[u8]| bytes.windows(form.len()).any(|at| at == form.as_slice());
    let carry = run.fixtures.kept().expect("the lock kept nothing");
    for (part, kept) in [("Inbox", &carry.inbox), ("notes kept", &carry.kept)] {
        for (name, bytes) in kept {
            assert!(
                !holds(bytes.expose()),
                "{what}: the lock kept it in the {part}, in {}",
                name.as_str()
            );
        }
    }
    for (name, bytes) in &carry.outbox {
        let let_out = files.iter().any(|end| name.as_str().ends_with(end));
        assert_eq!(
            holds(bytes.expose()),
            let_out,
            "{what}: {} in the Outbox the lock kept",
            name.as_str()
        );
    }
    for end in files {
        assert!(
            carry.outbox.iter().any(|(n, _)| n.as_str().ends_with(end)),
            "{what}: no file {end} is in the Outbox the lock kept"
        );
    }
    drop(form);
    run.fixtures = Fixtures::device(Path::new(""));
    nothing_live(what);
}
