//! The device check: what of a machine, a screen or a USB device is held, and what a press that
//! would show a secret waits for.

use super::*;
use crate::{Kind, screen_external, usb_kind, usb_name, virtual_machine};

/// A HID interface: 1 is a keyboard's protocol, 2 a mouse's.
fn hid(protocol: u8) -> Interface {
    Interface {
        class: 3,
        subclass: 1,
        protocol,
    }
}

fn other(class: u8) -> Interface {
    Interface {
        class,
        subclass: 0,
        protocol: 0,
    }
}

fn device(ids: (u16, u16), maker: &str, name: &str, interfaces: Vec<Interface>) -> UsbDevice {
    UsbDevice {
        port: Text::of("1-4"),
        vendor: ids.0,
        product: ids.1,
        manufacturer: Text::of(maker),
        name: Text::of(name),
        interfaces,
    }
}

/// Runs `msg` with a stick in.
fn with_stick(state: &mut State, msg: Msg) -> Seen<Msg, Out> {
    let view = TestView::device().with_sticks(vec![stick()]);
    seen(route::<Devices>(state, msg, &view.ctx()))
}

/// Runs a reveal and the ask it sends after its hide: the gate cleared, and whether it hid.
fn reveal(state: &mut State, gate: Gate) -> (Option<Gate>, bool) {
    let first = run(state, Msg::Reveal(gate));
    let hid = first.outs.iter().any(|o| matches!(o, Out::Hide));
    let mut answer = cleared(&first.outs);
    for then in first.thens {
        answer = answer.or(cleared(&run(state, then).outs));
    }
    (answer, hid)
}

/// Invariant: A USB device is a KVM by its name or as a Linux gadget with a keyboard and a disk, a receiver by its ID or as a keyboard or mouse that names itself one, Logitech's Bolt apart; a hub, a wired keyboard, a stick and a wireless network card are none.
/// Regression: An IP-KVM that gives no name is passed over, or a computer's own hub holds every secret.
/// Owner: app
#[test]
fn a_usb_device_is_told_by_its_name_its_id_and_what_it_does() {
    let kbd_disk = || vec![hid(1), hid(2), other(8)];
    for (is, d) in [
        (
            Some(Kind::Kvm),
            device((0x1d6b, 0x0104), "", "", kbd_disk()),
        ),
        (
            None,
            device((0x1d6b, 0x0104), "", "", vec![hid(2), other(8)]),
        ),
        (None, device((0x1d6b, 0x0104), "", "", vec![hid(1)])),
        (
            None,
            device((0x1d6b, 2), "Linux", "xHCI Host", vec![other(9)]),
        ),
        (None, device((0x413c, 0x2113), "Dell", "KB216", kbd_disk())),
        (
            Some(Kind::Kvm),
            device((0x0557, 0x2419), "ATEN", "CS1924 KVM Switch", vec![hid(1)]),
        ),
        (
            Some(Kind::BoltReceiver),
            device((0x046d, 0xc548), "Logitech", "USB Receiver", vec![hid(1)]),
        ),
        (
            Some(Kind::Receiver),
            device((0x046d, 0xc52b), "", "", vec![]),
        ),
        (
            Some(Kind::Receiver),
            device((0x1234, 0x5678), "Acme", "2.4G Dongle", vec![hid(1)]),
        ),
        (
            None,
            device(
                (0x0bda, 0x8179),
                "Realtek",
                "Wireless NIC",
                vec![other(255)],
            ),
        ),
        (
            None,
            device((0x0781, 0x5581), "SanDisk", "Ultra", vec![other(8)]),
        ),
    ] {
        assert!(
            usb_kind(&d) == is,
            "{:04x}:{:04x} {}",
            d.vendor,
            d.product,
            d.name.as_str()
        );
    }
}

/// Invariant: A USB device is named by its maker and product, the maker once and without its company form, and by its IDs when it gives neither.
/// Regression: The sheet names a device with no strings by nothing, so the person cannot tell which one to pull.
/// Owner: app
#[test]
fn a_usb_device_is_named_so_a_person_can_find_it() {
    let name = |maker, name| usb_name(&device((0x046d, 0xc548), maker, name, vec![]));
    assert_eq!(
        name("Logitech, Inc.", "USB Receiver").as_str(),
        "Logitech USB Receiver"
    );
    assert_eq!(name("Logitech", "logitech Bolt").as_str(), "logitech Bolt");
    assert_eq!(name("", "Bolt").as_str(), "Bolt");
    assert_eq!(name("Logitech", " ").as_str(), "Logitech");
    assert!(name("", "").as_str().contains("046d:c548"));
}

/// Invariant: A virtual machine is known by its firmware's maker or product, and any other by the processor's hypervisor flag; a real computer is none, a Microsoft one included.
/// Regression: A virtual machine that hides the flag, or one of an unknown maker, is taken for a real computer and its host sees every secret.
/// Owner: app
#[test]
fn a_virtual_machine_is_known_by_its_firmware_or_the_flag() {
    let named = |maker, product| virtual_machine(false, Some(maker), Some(product));
    for (maker, product) in [
        ("QEMU", "Standard PC"),
        ("Acme", "QEMU"),
        ("VMware, Inc.", "x"),
        ("innotek GmbH", "x"),
        ("Oracle", "VirtualBox"),
        ("Microsoft Corporation", "Virtual Machine"),
        ("Xen", "x"),
        ("Parallels International", "x"),
    ] {
        assert!(named(maker, product).is_some(), "{maker} {product}");
    }
    assert!(named("Microsoft Corporation", "Surface Pro 9").is_none());
    assert!(named("LENOVO", "20XW").is_none());
    assert!(virtual_machine(true, Some("Acme"), Some("Cloud")).is_some());
    assert!(virtual_machine(true, None, None).is_some());
}

/// Invariant: In a virtual machine the Devices sheet is up from the start, before any device is told; a product that does not hold back input watches nothing and holds nothing, and a press that would show a secret goes on.
/// Regression: The first screen shows over a virtual machine with nothing said, or Faraday Demo asks about the computer it runs on.
/// Owner: app
#[test]
fn a_virtual_machine_is_held_from_the_start_only_where_the_check_applies() {
    let view = TestView::device().with_machine(|m| m.hypervisor = true);
    let (state, fx) = Devices::start(&mut Carried::empty(), &view.ctx());
    let fx = seen(fx);
    assert!(state.devices_up() && state.hiding() && fronted(&fx.outs));
    assert!(matches!(fx.orders.as_slice(), [Order::WatchDevices(true)]));

    let view = TestView::demo().with_machine(|m| m.hypervisor = true);
    let (mut state, fx) = Devices::start(&mut Carried::empty(), &view.ctx());
    let fx = seen(fx);
    assert!(!state.devices_up() && !state.hiding());
    assert!(fx.outs.is_empty() && fx.orders.is_empty());
    assert_eq!(
        reveal(&mut state, Gate::app(1)),
        (Some(Gate::app(1)), false)
    );
}

/// A TV maker's screen that names itself no TV, fed as `input` (the EDID's byte 20).
fn tv_makers_monitor(input: u8) -> Edid {
    let Edid(mut e) = edid("Example 27");
    e[8..10].copy_from_slice(&[0x4c, 0x2d]);
    e[20] = input;
    Edid(e)
}

/// Invariant: Before a secret the person is reminded that the screen may be a TV where nothing settles it: a TV maker's screen on a computer without a panel of its own or fed over HDMI, a Pi's, or one with no EDID; a laptop's own panel, another maker's monitor and a TV held by its name bring no reminder.
/// Regression: A laptop whose HDMI output carries a TV maker's screen is taken for its own panel, and a secret shows on a TV with nothing said.
/// Owner: app
#[test]
fn the_tv_reminder_comes_where_nothing_settles_the_screen() {
    const HDMI: u8 = 0x82;
    const PANEL: u8 = 0xa5;
    let (laptop, desktop) = (Some(10), Some(3));
    for (reminds, chassis, screen) in [
        (true, desktop, Some(tv_makers_monitor(PANEL))),
        (true, laptop, Some(tv_makers_monitor(HDMI))),
        (false, laptop, Some(tv_makers_monitor(PANEL))),
        (true, None, Some(tv_makers_monitor(PANEL))),
        (false, desktop, Some(edid("Monitor"))),
        (false, desktop, Some(edid("Samsung TV"))),
        (true, laptop, None),
    ] {
        let told = format!("{chassis:?}, a screen {}", screen.is_some());
        let mut m = machine();
        m.chassis = chassis;
        m.screen = screen;
        let check = DeviceCheck::machine(true, &m);
        assert_eq!(check.reminders().contains(&Reminder::Tv), reminds, "{told}");
    }
    assert!(screen_external(desktop) && !screen_external(laptop));
}

/// Invariant: A screen swapped in that may be a TV is reminded of again, though the reminder was gone on from for the one before it, and the secrets on show go off the screen.
/// Regression: I understand for one screen covers every screen after it, so a TV put in the middle of a session shows what is on the screen.
/// Owner: app
#[test]
fn a_screen_swapped_in_is_reminded_of_again() {
    let mut state = state_on(&machine());
    let _ = run(&mut state, Msg::Screen(Some(tv_makers_monitor(0x82))));
    let _ = run(&mut state, Msg::Reveal(Gate::app(1)));
    let out = run(&mut state, Msg::Press(Press::Understood)).outs;
    assert_eq!(cleared(&out), Some(Gate::app(1)));
    let out = run(&mut state, Msg::Screen(Some(tv_makers_monitor(0x82)))).outs;
    assert!(out.iter().any(|o| matches!(o, Out::Hide)));
    assert_eq!(reveal(&mut state, Gate::app(2)).0, None);
}

/// Invariant: Continue anyway lets through the devices the sheet named and no other: one let through is not asked about when it is told again, and one that arrives after Continue anyway was pressed must be asked about first.
/// Regression: A second KVM plugged in while the hold is pressed is let through unseen, or the first is asked about at every change of the USB devices.
/// Owner: app
#[test]
fn only_what_the_sheet_named_is_let_through() {
    let kvm = || usb("PiKVM", 3, 0x1d6b, 0x0104);
    let second = || UsbDevice {
        port: Text::of("1-3"),
        ..kvm()
    };
    let mut state = state_on(&machine());
    let _ = run(&mut state, Msg::Usb(vec![kvm()]));
    let _ = run(&mut state, Msg::Press(Press::Continue));
    let out = run(&mut state, Msg::Usb(vec![kvm(), second()])).outs;
    assert!(out.iter().any(|o| matches!(o, Out::Hide)));
    let _ = run(&mut state, Msg::Press(Press::LetThrough));
    assert_eq!(state.check().held().len(), 2);

    let _ = run(&mut state, Msg::Press(Press::Continue));
    let _ = run(&mut state, Msg::Press(Press::LetThrough));
    assert!(!state.check().holding() && !state.devices_up());
    let out = run(&mut state, Msg::Usb(vec![second(), kvm()])).outs;
    assert!(out.is_empty() && !state.check().holding());
}

/// Invariant: A hold that lets a device through with a press waiting goes on from the reminders the sheet listed with it; with none waiting they were not listed, and the next press that would show a secret still waits for them.
/// Regression: A KVM let through at start takes the receiver's reminder with it, so it is never shown.
/// Owner: app
#[test]
fn a_let_through_covers_a_reminder_only_where_the_sheet_listed_it() {
    let both = || {
        vec![
            usb("PiKVM", 3, 0x1d6b, 0x0104),
            usb("Wireless Receiver", 3, 0x046d, 0xc52b),
        ]
    };
    for waiting in [false, true] {
        let mut state = state_on(&machine());
        let _ = run(&mut state, Msg::Usb(both()));
        if waiting {
            let _ = run(&mut state, Msg::Reveal(Gate::app(1)));
        }
        let _ = run(&mut state, Msg::Press(Press::Continue));
        let out = run(&mut state, Msg::Press(Press::LetThrough)).outs;
        assert_eq!(cleared(&out), waiting.then_some(Gate::app(1)));
        let (answer, _) = reveal(&mut state, Gate::app(2));
        assert_eq!(answer, waiting.then_some(Gate::app(2)));
    }
}

/// Invariant: I understand answers reminders alone: once a device is held under the same sheet it does nothing, and the press stays waiting.
/// Regression: A KVM plugged in while the receiver's reminder shows is gone on from with I understand.
/// Owner: app
#[test]
fn i_understand_never_answers_for_a_held_device() {
    let receiver = usb("Wireless Receiver", 3, 0x046d, 0xc52b);
    let mut state = state_on(&machine());
    let _ = run(&mut state, Msg::Usb(vec![receiver.clone()]));
    let _ = run(&mut state, Msg::Reveal(Gate::app(1)));
    let _ = run(
        &mut state,
        Msg::Usb(vec![receiver, usb("PiKVM", 3, 0x1d6b, 0x0104)]),
    );
    let r = run(&mut state, Msg::Press(Press::Understood));
    assert_eq!(cleared(&r.outs), None);
    assert!(!r.refused.is_empty());
    assert_eq!(state.waiting(), Some(Gate::app(1)));
}

/// Invariant: With a stick in, a press that would show a secret or a code goes unanswered and waits for nothing, a device held or not.
/// Regression: A vault's item is shown, or shown later by itself, while a stick that could take it is in.
/// Owner: app
#[test]
fn nothing_is_shown_with_a_stick_in() {
    for held in [false, true] {
        for gate in [Gate::app(1), Gate::app(1).coded()] {
            for msg in [Msg::Reveal(gate), Msg::Code(gate)] {
                let mut state = state_on(&machine());
                if held {
                    let _ = run(&mut state, Msg::Usb(vec![usb("PiKVM", 3, 0x1d6b, 0x0104)]));
                }
                let r = with_stick(&mut state, msg);
                assert!(r.outs.is_empty() && r.thens.is_empty());
                assert_eq!(state.waiting(), None);
            }
        }
    }
}

/// Invariant: A code is the only secret on the screen (F349): a code coming on hides every other secret first, and the first secret shown after it hides the code; secrets after that hide nothing, nor does one after the page was left.
/// Regression: A seed's words show beside the code of another secret, or every eye hides what the one before it showed.
/// Owner: app
#[test]
fn a_code_is_the_only_secret_on_the_screen() {
    let mut state = state_on(&machine());
    assert_eq!(
        reveal(&mut state, Gate::app(1)),
        (Some(Gate::app(1)), false)
    );
    let code = Gate::app(2).coded();
    assert_eq!(reveal(&mut state, code), (Some(code), true));
    assert_eq!(reveal(&mut state, Gate::app(3)), (Some(Gate::app(3)), true));
    assert_eq!(
        reveal(&mut state, Gate::app(4)),
        (Some(Gate::app(4)), false)
    );

    // One that waited for the check counts as shown once it is let through.
    let _ = run(
        &mut state,
        Msg::Usb(vec![usb("Wireless Receiver", 3, 0x046d, 0xc52b)]),
    );
    assert_eq!(reveal(&mut state, code), (None, true));
    let out = run(&mut state, Msg::Press(Press::Understood)).outs;
    assert_eq!(cleared(&out), Some(code));
    assert_eq!(reveal(&mut state, Gate::app(5)), (Some(Gate::app(5)), true));

    let _ = reveal(&mut state, code);
    let view = TestView::device();
    let _ = Devices::notice(&mut state, &Notice::Left, &view.ctx());
    assert_eq!(
        reveal(&mut state, Gate::app(6)),
        (Some(Gate::app(6)), false)
    );
}
