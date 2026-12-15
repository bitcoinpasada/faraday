//! BitLocker on Windows (`docs/STARTER.md` §6, F49), from WMI's answers
//! as recorded (`tests/windows/*.wmi`): what the elevated copy asks of
//! `Win32_EncryptableVolume` and in what order, what it refuses, and
//! what it tells the window over its pipe. Suspend sets a count of three
//! times Windows starts; Resume turns protection back on; the key is
//! read for the sheet and nothing on the computer changes. None of it
//! calls Windows, so it runs on any system.

use std::fs;
use std::io::Cursor;
use std::path::Path;

use faraday_port::Text;
use faraday_port::system::{Protection, Reason, RecoveryKey, StickFault};

use crate::windows::bitlocker::{self, Answer, Order, Recorded, Verb};

const KEY: &str = "205568-492019-108251-336446-650375-210331-584155-047520";
const ID2: &str = "{0F1E2D3C-4B5A-4968-8776-655443322110}";
const KEY2: &str = "111111-222222-333333-444444-555555-666666-777777-888888";
const ID: &str = "{6A0E1F2C-3B4D-4E5F-8A9B-0C1D2E3F4A5B}";
const C: &str = r"\\?\Volume{1b2c3d4e-0000-4000-8000-00000000000c}\";
const E: &str = r"\\?\Volume{1b2c3d4e-0000-4000-8000-00000000000e}\";
const PIPE: &str = r"\\.\pipe\faraday-starter-1f2e-3d4c";

fn recorded(name: &str) -> Recorded {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/windows")
        .join(name);
    let text = fs::read_to_string(&path).expect("a recorded answer");
    Recorded::parse(&text).expect("a well-formed recording")
}

fn key() -> RecoveryKey {
    bitlocker::recovery_key("C:", ID, KEY).expect("a key")
}

/// Whether `a` and `b` are the same keys with the same IDs; never printed when they are not.
fn same(a: &[RecoveryKey], b: &[RecoveryKey]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| a.drive == b.drive && a.id == b.id && a.key.ct_eq(&b.key))
}

/// Whether `a` and `b` say the same.
fn told(a: &Answer, b: &Answer) -> bool {
    match (a, b) {
        (Answer::Key(a), Answer::Key(b)) => same(std::slice::from_ref(a), std::slice::from_ref(b)),
        (Answer::State(p, n), Answer::State(q, m)) => (p, n) == (q, m),
        (Answer::Done(a), Answer::Done(b)) => a == b,
        _ => false,
    }
}

/// Invariant: Reading the recovery key changes nothing on the computer.
/// Regression: reading the key suspended protection or added a protector.
/// Owner: adapter
#[test]
fn the_key_is_read_for_the_sheet_and_nothing_changes() {
    let mut wmi = recorded("pro.wmi");
    let read = bitlocker::read_key(&mut wmi, "C:").expect("a key");
    assert!(same(&read, &[key()]));
    assert_eq!(
        wmi.log,
        [
            "volumes".to_string(),
            format!("GetKeyProtectors {C} KeyProtectorType=u32:3"),
            format!("GetKeyProtectorNumericalPassword {C} VolumeKeyProtectorID=str:{ID}"),
        ]
    );
}

/// Invariant: Every recovery key of the drive reaches the window with its own ID, or none does.
/// Regression: only the first recovery key was read, so the person could keep one Windows does not ask for (main a687c8692).
/// Owner: adapter
#[test]
fn every_recovery_password_is_read_each_with_its_id_and_all_reach_the_window() {
    let second = bitlocker::recovery_key("C:", ID2, KEY2).expect("a key");
    let mut wmi = recorded("two-passwords.wmi");
    let read = bitlocker::read_key(&mut wmi, "C:").expect("both keys");
    let both = [key(), second];
    assert!(same(&read, &both));
    assert_eq!(wmi.made("GetKeyProtectorNumericalPassword"), 2);
    let mut wire = Vec::new();
    assert!(bitlocker::run(
        &mut recorded("two-passwords.wmi"),
        Verb::Key,
        "C:",
        &mut wire
    ));
    let reply = bitlocker::reply(&mut Cursor::new(wire)).expect("a reply");
    assert!(same(&reply.keys, &both));
    // One of them not read is none read: the second one's recorded read is
    // missing, refused with a nonzero return, or its password malformed.
    let text = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/windows/two-passwords.wmi"),
    )
    .expect("a recorded answer");
    let read_of_second =
        |l: &str| l.contains("GetKeyProtectorNumericalPassword") && l.contains(ID2);
    let edited = |edit: &dyn Fn(&str) -> Option<String>| {
        let text: String = text
            .lines()
            .filter_map(|l| {
                if read_of_second(l) {
                    edit(l)
                } else {
                    Some(l.to_string())
                }
            })
            .map(|l| format!("{l}\n"))
            .collect();
        Recorded::parse(&text).expect("a well-formed recording")
    };
    let read_of = |code: u32| Reason::BitLocker {
        call: Text::of("GetKeyProtectorNumericalPassword"),
        code,
    };
    // No recording of it: Windows answers WBEM_E_NOT_FOUND.
    assert_eq!(
        bitlocker::read_key(&mut edited(&|_| None), "C:").map(|k| k.len()),
        Err(read_of(0x8004_1002))
    );
    // A nonzero return, 0x80310000.
    let refused = |l: &str| Some(l.replace("-> 0 ", "-> 2150694912 "));
    assert_eq!(
        bitlocker::read_key(&mut edited(&refused), "C:").map(|k| k.len()),
        Err(read_of(0x8031_0000))
    );
    // A NumericalPassword that is not eight groups of six digits.
    let malformed = |l: &str| Some(l.replace(KEY2, "111111-222222"));
    assert_eq!(
        bitlocker::read_key(&mut edited(&malformed), "C:").map(|k| k.len()),
        Err(read_of(0))
    );
}

/// Invariant: A drive with no recovery key is told so and is not given one.
/// Regression: the Starter added a recovery key the person did not ask for.
/// Owner: adapter
#[test]
fn a_drive_without_a_recovery_password_is_not_given_one() {
    let mut wmi = recorded("no-password.wmi");
    assert_eq!(
        bitlocker::read_key(&mut wmi, "C:").map(|k| k.len()),
        Err(Reason::NoRecoveryKey)
    );
    assert_eq!(wmi.made("ProtectKeyWithNumericalPassword"), 0);
    assert_eq!(wmi.made("GetKeyProtectorNumericalPassword"), 0);
    assert_eq!(wmi.made("DisableKeyProtectors"), 0);
}

/// Invariant: Suspending lasts three starts of Windows and touches the drive Windows starts from alone.
/// Regression: the count was given under a name Windows does not know, so suspending failed (main 63c1b7eea).
/// Owner: adapter
#[test]
fn suspend_is_for_three_times_windows_starts_on_operating_system_volumes_only() {
    let mut wmi = recorded("pro-suspend.wmi");
    assert_eq!(bitlocker::suspend(&mut wmi, "C:"), Ok(()));
    let disables: Vec<&String> = wmi
        .log
        .iter()
        .filter(|l| l.starts_with("DisableKeyProtectors"))
        .collect();
    assert_eq!(
        disables,
        [&format!("DisableKeyProtectors {C} DisableCount=u32:3")]
    );
    // The key is not read to suspend.
    assert_eq!(wmi.made("GetKeyProtectorNumericalPassword"), 0);
    assert_eq!(
        bitlocker::state(&mut wmi, "C:"),
        (Protection::Suspended, Some(3))
    );
}

/// Invariant: A suspension Windows refuses leaves every drive protected as it was.
/// Regression: one of two Windows drives stayed suspended after the other was refused.
/// Owner: adapter
#[test]
fn a_refused_suspension_is_a_managed_computers_and_leaves_nothing_half_done() {
    let mut wmi = recorded("managed.wmi");
    assert_eq!(
        bitlocker::suspend(&mut wmi, "C:"),
        Err(Reason::Managed(2_150_694_970))
    );
    assert_eq!(bitlocker::state(&mut wmi, "C:"), (Protection::On, None));

    // Two Windows installations: the one suspended is resumed again when
    // the other is refused.
    let mut wmi = recorded("two-systems.wmi");
    assert_eq!(
        bitlocker::suspend(&mut wmi, "C:"),
        Err(Reason::Managed(2_150_694_970))
    );
    assert!(wmi.log.contains(&format!("EnableKeyProtectors {C}")));
    assert!(!wmi.log.contains(&format!("EnableKeyProtectors {E}")));

    // Said yes, and protected again when read back: refused too.
    let mut wmi = recorded("undone.wmi");
    assert_eq!(bitlocker::suspend(&mut wmi, "C:"), Err(Reason::Managed(0)));
    assert!(wmi.log.contains(&format!("EnableKeyProtectors {C}")));
}

/// Invariant: A drive already suspended is left as it is, and Resume protects it again.
/// Regression: suspending again replaced the count the person had set.
/// Owner: adapter
#[test]
fn a_drive_already_suspended_is_left_as_it_is_and_resume_turns_it_on() {
    let mut wmi = recorded("control-panel.wmi");
    assert_eq!(bitlocker::suspend(&mut wmi, "C:"), Ok(()));
    assert_eq!(wmi.made("DisableKeyProtectors"), 0);
    let mut wmi = recorded("control-panel.wmi");
    assert_eq!(bitlocker::resume(&mut wmi, "C:"), Ok(()));
    assert_eq!(wmi.made("EnableKeyProtectors"), 1);
}

/// Invariant: A drive that is not encrypted is told so and nothing is changed on it.
/// Regression: suspending it was answered with a Windows error number.
/// Owner: adapter
#[test]
fn a_drive_not_encrypted_has_no_key_and_nothing_to_suspend() {
    let mut wmi = recorded("not-encrypted.wmi");
    assert_eq!(
        bitlocker::read_key(&mut wmi, "C:").map(|k| k.len()),
        Err(Reason::NotEncrypted)
    );
    assert_eq!(
        bitlocker::suspend(&mut wmi, "C:"),
        Err(Reason::NotEncrypted)
    );
    assert_eq!(wmi.made("DisableKeyProtectors"), 0);
    assert_eq!(wmi.made("GetKeyProtectors"), 0);
}

/// Invariant: Resume protects the drive again and says so only once Windows confirms it.
/// Regression: Resume was told as done while protection stayed off.
/// Owner: adapter
#[test]
fn resume_enables_the_suspended_system_volume_and_reads_it_back() {
    let mut wmi = recorded("pro-resume.wmi");
    assert_eq!(bitlocker::resume(&mut wmi, "C:"), Ok(()));
    assert_eq!(wmi.made("EnableKeyProtectors"), 1);
    assert!(wmi.log.contains(&format!("EnableKeyProtectors {C}")));
    assert_eq!(bitlocker::state(&mut wmi, "C:"), (Protection::On, None));
}

/// How Resume ends on a computer that answers `text`, as the elevated copy tells the window, and
/// how many drives it asked Windows to protect.
fn resumed(text: &str) -> (Result<(), Reason>, usize) {
    let mut wmi = Recorded::parse(text).expect("a well-formed recording");
    let mut wire = Vec::new();
    let done = bitlocker::run(&mut wmi, Verb::Resume, "C:", &mut wire);
    let reply = bitlocker::reply(&mut Cursor::new(wire)).expect("a reply");
    let end = reply.done.expect("how it ended");
    assert_eq!(done, end.is_ok());
    (end, wmi.made("EnableKeyProtectors"))
}

/// Invariant: Resume is not told as done when Windows did not say whether the drive is protected.
/// Regression: a suspended drive whose state could not be read was passed over and told as resumed.
/// Owner: adapter
#[test]
fn resume_is_refused_when_the_drives_protection_cannot_be_read() {
    let drive = format!("volume {C} C: type 0 protection 0\n");
    let status = format!("call {C} GetConversionStatus -> 2150694912\n");
    assert_eq!(
        resumed(&format!("{drive}{status}")),
        (Err(Reason::NotRead), 0)
    );
    // Windows gives the status as unknown.
    assert_eq!(
        resumed(&format!("volume {C} C: type 0 protection 2\n")),
        (Err(Reason::NotRead), 0)
    );
}

/// Invariant: Resume is not told as done when Windows lists no drive it starts from.
/// Regression: with only a data drive listed, or none, there was nothing to do and that was told as done.
/// Owner: adapter
#[test]
fn resume_is_refused_when_no_windows_drive_is_listed() {
    assert_eq!(resumed(""), (Err(Reason::NotRead), 0));
    assert_eq!(
        resumed(&format!("volume {E} E: type 1 protection 1\n")),
        (Err(Reason::NotRead), 0)
    );
}

/// Invariant: Resume is told as done only when the drive is there to be read back as protected.
/// Regression: a drive missing from the second listing was taken as protected.
/// Owner: adapter
#[test]
fn resume_is_refused_when_the_drive_is_gone_from_the_read_back() {
    let (end, asked) = resumed(&format!(
        "volume {C} C: type 0 protection 0\n\
         call {C} GetConversionStatus -> 0 ConversionStatus=u32:1\n\
         call {C} EnableKeyProtectors -> 0\n\
         then\n\
         volume {E} E: type 1 protection 1\n"
    ));
    assert!(matches!(end, Err(Reason::BitLocker { .. })), "{end:?}");
    assert_eq!(asked, 1);
}

/// Invariant: Resume on a drive that is not encrypted says so, and on a protected one is done.
/// Regression: a drive with no BitLocker on it was told as resumed.
/// Owner: adapter
#[test]
fn resume_tells_a_drive_not_encrypted_from_one_already_protected() {
    let mut wmi = recorded("not-encrypted.wmi");
    assert_eq!(bitlocker::resume(&mut wmi, "C:"), Err(Reason::NotEncrypted));
    assert_eq!(
        resumed(&format!("volume {C} C: type 0 protection 1\n")),
        (Ok(()), 0)
    );
}

/// Invariant: The elevated copy takes the three BitLocker steps and nothing else.
/// Regression: an argument the Starter does not send was taken by a program with administrator rights.
/// Owner: adapter
#[test]
fn the_elevated_copy_reads_back_the_step_it_was_started_with() {
    for verb in [Verb::Key, Verb::Suspend, Verb::Resume] {
        let o = Order {
            verb,
            pipe: PIPE.into(),
        };
        assert_eq!(Order::parse(&o.args()), Ok(o));
    }
    let bad = |a: &[&str]| {
        let a: Vec<String> = a.iter().map(|s| s.to_string()).collect();
        Order::parse(&a).is_err()
    };
    assert!(bad(&["--bitlocker", "key"]));
    assert!(bad(&["--bitlocker", "show-key", "--pipe", PIPE]));
    assert!(bad(&["--bitlocker", "format", "--pipe", PIPE]));
    assert!(bad(&[
        "--bitlocker",
        "suspend",
        "--pipe",
        r"\\.\pipe\other"
    ]));
    assert!(bad(&[
        "--bitlocker",
        "suspend",
        "--pipe",
        PIPE,
        "--pipe",
        PIPE
    ]));
    assert!(bad(&[
        "--bitlocker",
        "resume",
        "--pipe",
        PIPE,
        "--volume",
        C
    ]));
    assert!(bad(&["--write", "suspend", "--pipe", PIPE]));
}

/// Invariant: The recovery key reaches the window as it was read, with its own ID, and both ends' buffers are wiped.
/// Regression: the key was sent without the ID Windows shows at its recovery screen (main 70162b5b3).
/// Owner: adapter
#[test]
fn the_pipe_message_carrying_the_key_round_trips_and_is_wiped() {
    let answers = [
        Answer::Key(key()),
        Answer::State(Protection::Suspended, Some(3)),
        Answer::State(Protection::On, None),
        Answer::Done(Ok(())),
        Answer::Done(Err(Reason::Managed(2_150_694_970))),
        Answer::Done(Err(Reason::NoAdmin)),
        Answer::Done(Err(Reason::NoRecoveryKey)),
        Answer::Done(Err(Reason::BitLocker {
            call: Text::of("GetKeyProtectors"),
            code: 0x8004_1003,
        })),
        Answer::Done(Err(Reason::NotStick {
            device: Text::of("Disk 2"),
            fault: StickFault::Partitions(3),
        })),
    ];
    let mut wire = Vec::new();
    let mut scratch = Vec::new();
    for a in &answers {
        bitlocker::send(&mut wire, a, &mut scratch).expect("sent");
        // What was sent is not left in the sender's buffer.
        assert!(scratch.iter().all(|&b| b == 0), "{a:?}");
    }
    let mut r = Cursor::new(wire);
    let mut buf = vec![0u8; bitlocker::MAX_LINE];
    for a in &answers {
        let got = bitlocker::next(&mut r, &mut buf).expect("a line");
        assert!(told(&got.expect("an answer"), a), "{a:?}");
        // Nor in the reader's.
        assert!(buf.iter().all(|&b| b == 0), "{a:?}");
    }
    assert!(bitlocker::next(&mut r, &mut buf).is_none());
    // A key line that is not a key is refused.
    for bad in [
        format!("key\tC:\t{ID}\t205568-492019\n"),
        format!("key\tC\t{ID}\t{KEY}\n"),
        format!("key\tC:\t{KEY}\n"),
        format!("key\tC:\tnot-an-id\t{KEY}\n"),
        String::from("key\n"),
    ] {
        let mut r = Cursor::new(bad.into_bytes());
        assert!(matches!(bitlocker::next(&mut r, &mut buf), Some(Err(_))));
        assert!(buf.iter().all(|&b| b == 0));
    }
    let long = format!("state\t{}\n", "x".repeat(bitlocker::MAX_LINE));
    let mut r = Cursor::new(long.into_bytes());
    assert!(matches!(bitlocker::next(&mut r, &mut buf), Some(Err(_))));
}

/// Invariant: What a BitLocker step did, and the state it left the drive in, reach the window.
/// Regression: a refused suspension was told as done.
/// Owner: adapter
#[test]
fn the_elevated_copys_whole_step_reaches_the_window_as_it_was_answered() {
    let mut wire = Vec::new();
    assert!(bitlocker::run(
        &mut recorded("pro.wmi"),
        Verb::Key,
        "C:",
        &mut wire
    ));
    let reply = bitlocker::reply(&mut Cursor::new(wire)).expect("a reply");
    assert!(same(&reply.keys, &[key()]));
    assert_eq!(reply.state, Some((Protection::On, None)));
    assert_eq!(reply.done, Some(Ok(())));

    let mut wire = Vec::new();
    assert!(bitlocker::run(
        &mut recorded("pro-suspend.wmi"),
        Verb::Suspend,
        "C:",
        &mut wire
    ));
    let reply = bitlocker::reply(&mut Cursor::new(wire)).expect("a reply");
    assert_eq!(reply.state, Some((Protection::Suspended, Some(3))));
    assert!(reply.keys.is_empty());

    let mut wire = Vec::new();
    assert!(!bitlocker::run(
        &mut recorded("managed.wmi"),
        Verb::Suspend,
        "C:",
        &mut wire
    ));
    let reply = bitlocker::reply(&mut Cursor::new(wire)).expect("a reply");
    assert_eq!(reply.done, Some(Err(Reason::Managed(2_150_694_970))));
    assert_eq!(reply.state, Some((Protection::On, None)));
}

/// Invariant: A protection state Windows does not give is not known, never off.
/// Regression: an unreadable state was shown as not encrypted.
/// Owner: adapter
#[test]
fn an_unreadable_protection_is_not_known() {
    assert_eq!(bitlocker::shell_protection(None), Protection::Unknown);
    assert_eq!(bitlocker::shell_protection(Some(0)), Protection::Unknown);
    // 2 is not trusted as "not encrypted".
    assert_eq!(bitlocker::shell_protection(Some(2)), Protection::Unknown);
    assert_eq!(bitlocker::shell_protection(Some(1)), Protection::On);
    assert_eq!(bitlocker::shell_protection(Some(5)), Protection::Suspended);
    assert_eq!(bitlocker::drive_of(r"C:\Windows"), "C:");
    assert_eq!(bitlocker::drive_of(r"d:\WINDOWS"), "D:");
    assert_eq!(bitlocker::drive_of(""), "C:");
}

/// Invariant: Only a drive that is wholly decrypted is told as not encrypted.
/// Regression: a suspended drive was told as not encrypted.
/// Owner: adapter
#[test]
fn only_a_fully_decrypted_unprotected_volume_is_not_encrypted() {
    let mut wmi = recorded("not-encrypted.wmi");
    assert_eq!(bitlocker::state(&mut wmi, "C:"), (Protection::None, None));
    // Not listed: not known, and no key to read.
    let mut wmi = recorded("not-encrypted.wmi");
    assert_eq!(
        bitlocker::state(&mut wmi, "Z:"),
        (Protection::Unknown, None)
    );
    assert_eq!(
        bitlocker::read_key(&mut wmi, "Z:").map(|k| k.len()),
        Err(Reason::NotRead)
    );
    // Protection off with conversion not at 0: suspended.
    let mut wmi = recorded("suspended-converted.wmi");
    assert_eq!(bitlocker::state(&mut wmi, "C:").0, Protection::Suspended);
    assert_eq!(wmi.made("GetKeyProtectors"), 0);
    // No system volume listed: nothing to suspend is not "not encrypted".
    let mut wmi = recorded("data-only.wmi");
    assert_eq!(bitlocker::suspend(&mut wmi, "C:"), Err(Reason::NotRead));
}

// The following three tests are against `tests/windows/vm-on.wmi` and
// `vm-suspended.wmi`: real `Win32_EncryptableVolume` answers from the
// Windows 11 Pro test virtual machine, not hand-made ones. On a real
// machine, `GetSuspendCount` on a protected (not suspended) volume
// answers with a failing `ReturnValue` (2147942450, 0x80070032) rather
// than the hand-made files' 0, and the removable FAT volume D: (not
// encrypted) answers it with another failing `ReturnValue` (2150694952,
// 0x80310028) too. `vm-suspended.wmi` was recorded after the 0.1.2
// Starter's suspension, which had no count.

/// Invariant: A protected drive of a real Windows 11 reads as protected.
/// Regression: its failing suspend count made the state not known.
/// Owner: adapter
#[test]
fn a_real_protected_drive_reads_as_protected() {
    // `ProtectionStatus` 1 is read as protected without `GetSuspendCount`
    // even being asked, so its failing `ReturnValue` changes nothing.
    let mut wmi = recorded("vm-on.wmi");
    assert_eq!(bitlocker::state(&mut wmi, "C:"), (Protection::On, None));
    assert_eq!(wmi.made("GetSuspendCount"), 0);
}

/// Invariant: A drive of a real Windows 11 suspended until resumed reads so and is left so.
/// Regression: a suspension with no count read as protected.
/// Owner: adapter
#[test]
fn a_real_suspended_drive_reads_as_suspended_until_resumed_and_is_left_as_it_is() {
    // `ProtectionStatus` 0 with `ConversionStatus` 1 is suspended, and
    // `SuspendCount` 0 is until resumed.
    let mut wmi = recorded("vm-suspended.wmi");
    assert_eq!(
        bitlocker::state(&mut wmi, "C:"),
        (Protection::Suspended, Some(0))
    );
    // Suspending it again changes nothing.
    let mut wmi = recorded("vm-suspended.wmi");
    assert_eq!(bitlocker::suspend(&mut wmi, "C:"), Ok(()));
    assert_eq!(wmi.made("DisableKeyProtectors"), 0);
}

/// Invariant: An unencrypted removable drive of a real Windows 11 reads as not encrypted.
/// Regression: its failing suspend count made the state not known.
/// Owner: adapter
#[test]
fn a_real_unencrypted_removable_drive_reads_as_not_encrypted() {
    let mut wmi = recorded("vm-on.wmi");
    assert_eq!(bitlocker::state(&mut wmi, "D:").0, Protection::None);
    let mut wmi = recorded("vm-suspended.wmi");
    assert_eq!(bitlocker::state(&mut wmi, "D:").0, Protection::None);
}
