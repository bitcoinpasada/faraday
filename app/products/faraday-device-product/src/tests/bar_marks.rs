//! The top app bar's marks and its overflow, pressed through the device product's frame over the
//! fixture adapters as a person presses them: the mark a wireless receiver leaves (`docs/DESIGN.md`
//! §4.1), a flow's Cancel on a compact window that carries the rail, and Home's Start menu.

use faraday_port::event::Input;
use faraday_strings::EN;

use super::{AppPress, Press, Run, Scripted, create_flow, has};

/// A wireless receiver other than Logitech's Bolt, as the adapters' watch tells it.
fn receiver() -> faraday_port::devices::UsbDevice {
    faraday_port::devices::UsbDevice {
        port: faraday_text::Text::of("1-3"),
        vendor: 0x046d,
        product: 0xc52b,
        manufacturer: faraday_text::Text::new(),
        name: faraday_text::Text::of("Wireless Receiver"),
        interfaces: vec![faraday_port::devices::Interface {
            class: 3,
            subclass: 1,
            protocol: 1,
        }],
    }
}

fn mark() -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Devices(
        faraday_devices::Press::ReceiverMark,
    )))
}

/// The toast is up: its first line, which the reminder's long words wrap after, is drawn.
fn reminded(run: &Run) -> bool {
    let first = EN
        .devices_receiver_notice
        .split(' ')
        .next()
        .unwrap_or_default();
    run.texts()
        .iter()
        .any(|t| t.starts_with(first) && EN.devices_receiver_notice.contains(t.as_str()))
}

/// Invariant: While a wireless receiver is attached every window's bar draws the Wireless keyboard mark, none is drawn before it is attached or once it is pulled, and a press on it tells the reminder again as a toast.
/// Regression: The mark's state was read by nothing, so a receiver left no sign on the bar after its reminder was understood (main b111ae501).
/// Owner: app
#[test]
fn a_wireless_receiver_leaves_its_mark_on_the_bar() {
    for size in [(1024, 600, 170), (1920, 1080, 160), (1080, 2400, 420)] {
        let mut run = Run::start_at(size.0, size.1, size.2);
        run.watch_text();
        assert!(!has(&run, &mark()), "no mark before it is attached");
        run.fixtures.input(&[Scripted::Usb(vec![receiver()])]);
        run.settle();
        assert!(has(&run, &mark()), "the mark is drawn at {size:?}");
        while run.sheets() > 0 {
            run.input(Input::Back);
        }
        run.touch(&mark());
        run.fixtures.advance(100);
        run.settle();
        assert!(
            reminded(&run),
            "its press tells the reminder at {size:?}: {:?}",
            run.texts()
        );
        run.fixtures.input(&[Scripted::Usb(vec![])]);
        run.settle();
        assert!(!has(&run, &mark()), "the mark goes with the receiver");
    }
}

/// Invariant: On a compact window that carries the rail a flow's Cancel is not on the bar: the bar draws the ⋮, whose first row is Cancel, and a press on that row does what Cancel does elsewhere.
/// Regression: The frame gave no ⋮ to a compact window with the rail, so Cancel stayed on the bar beside the title (main 07b61adb7).
/// Owner: app
#[test]
fn cancel_is_the_overflows_first_row_on_a_compact_window_with_the_rail() {
    let mut run = Run::start_at(560, 540, 160);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    let page = run.page();
    let cancel = create_flow(faraday_present::FlowPress::Cancel);
    assert!(!has(&run, &cancel), "Cancel is not on the bar");
    let more = Press::App(AppPress::More);
    assert!(has(&run, &more), "the ⋮ is drawn for it");
    run.touch(&more);
    run.after_the_slide();
    assert!(has(&run, &cancel), "Cancel is the menu's row");
    run.touch(&cancel);
    run.rest();
    assert!(
        run.sheets() == 1 || run.page() != page,
        "the flow was left or asks"
    );
}

fn home_way(p: faraday_home::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Home(p)))
}

/// Invariant: On the Pi's panel Home's Start button opens a menu of New wallet, Restore and Spend from a backup instead of beginning a wallet; a row begins that flow, and Escape puts the menu away with the page as it was.
/// Regression: Start's press was New wallet itself, so Restore and Spend from a backup were out of reach there.
/// Owner: app
#[test]
fn start_opens_a_menu_of_the_first_actions() {
    use faraday_home::Press as H;
    let mut run = Run::start_at(359, 480, 160);
    let start = home_way(H::Start);
    assert!(has(&run, &start), "Start is drawn");
    assert!(!has(&run, &home_way(H::Restore)), "no way is a row yet");
    let page = run.page();
    run.touch(&start);
    assert_eq!(run.sheets(), 1, "the menu stands");
    assert_eq!(run.page(), page, "no wallet was begun");
    for way in [H::Make, H::Restore] {
        assert!(has(&run, &home_way(way)), "the way is a row");
    }
    run.input(Input::Key(faraday_port::event::Key::Escape));
    assert_eq!(run.sheets(), 0, "Escape puts it away");
    assert_eq!(run.page(), page);
    run.touch(&start);
    run.touch(&home_way(H::Restore));
    assert_eq!(run.sheets(), 0, "a row puts the menu away");
    assert_ne!(run.page(), page, "and begins the flow");
}

/// Invariant: On a one-column rail window the bar's search keeps the room the bar's actions leave, so where the three pills do not fit beside it the one Start button stands there instead, and its menu begins a way; where they fit the pills stand and no Start does.
/// Regression: The bar's search group was placed in a room that ended at no edge, so the pills ran under the bar's actions and off a 640 dp window while the Start button was never drawn (the commit that fixed it).
/// Owner: app
#[test]
fn the_bar_draws_start_where_the_pills_do_not_fit_beside_the_search() {
    use faraday_home::Press as H;
    let start = Press::App(AppPress::StartMenu);
    for size in [(620, 800, 160), (700, 800, 160)] {
        let mut run = Run::start_at(size.0, size.1, size.2);
        assert!(has(&run, &start), "Start is drawn at {size:?}");
        assert!(
            !has(&run, &home_way(H::Make)),
            "no pill beside it at {size:?}"
        );
        let page = run.page();
        run.touch(&start);
        assert_eq!(run.sheets(), 1, "its menu stands at {size:?}");
        run.touch(&home_way(H::Restore));
        assert_eq!(run.sheets(), 0, "a row puts the menu away");
        assert_ne!(run.page(), page, "and begins the flow at {size:?}");
    }
    for size in [(1000, 800, 160), (1024, 600, 170)] {
        let run = Run::start_at(size.0, size.1, size.2);
        assert!(has(&run, &home_way(H::Make)), "the pills stand at {size:?}");
        assert!(!has(&run, &start), "no Start at {size:?}");
    }
}
