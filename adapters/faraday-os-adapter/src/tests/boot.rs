//! Restart from the stick on Linux (`docs/STARTER.md` §3.1): `efibootmgr`'s
//! listing as recorded (`tests/efibootmgr/`), and the command lines the
//! Starter runs, through a fake `pkexec`, `efibootmgr` and `systemctl`
//! in a temporary directory that is the whole `PATH`. Each fake writes
//! its arguments, one `[…]` each, to a log beside it; no real one is ever
//! run.

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use faraday_port::Text;
use faraday_port::system::Reason;

use super::scratch::Scratch;
use crate::linux::boot::{
    self, Entry, Tools, Trusted, entries, entry_exists, faraday_entries, free_number, plan,
    remove_entry,
};

const SEVERAL: &str = include_str!("../../tests/efibootmgr/several.txt");
const FARADAY: &str = include_str!("../../tests/efibootmgr/faraday-verbose.txt");
const ONE: &str = include_str!("../../tests/efibootmgr/one.txt");
const TWO_STALE: &str = include_str!("../../tests/efibootmgr/faraday-two-stale.txt");

/// The boot partition GUID `FARADAY`'s entry names, and one it does not.
const GUID: &str = "46617261-6461-792d-5374-69636b000001";
const OTHER_GUID: &str = "46617261-6461-792d-5374-69636b0000ff";

/// Writes its arguments to `<name>.log`, then does what the files
/// beside it say.
const LOG: &str = r#"d=$(dirname "$0"); n=$(basename "$0")
for a in "$@"; do printf '[%s]' "$a"; done >> "$d/$n.log"; echo >> "$d/$n.log"
"#;

const PKEXEC: &str = r#"[ -f "$d/pkexec-exit" ] && exit "$(cat "$d/pkexec-exit")"
exec "$@"
"#;

const EFIBOOTMGR: &str = r#"if [ $# -eq 0 ]; then
  cat "$d/plain-listing.txt"; exit 0
fi
if [ "$1" = "-v" ]; then
  [ -f "$d/list-fails" ] && { echo "EFI variables are not supported on this system." >&2; exit 2; }
  cat "$d/listing.txt"; exit 0
fi
[ -f "$d/write-fails" ] && { echo "Could not set BootNext: Invalid argument" >&2; exit 5; }
exit 0
"#;

/// A directory holding the fakes `programs` and the listing.
fn fakes(name: &str, listing: &str, programs: &[&str]) -> Scratch {
    let dir = Scratch::new(&format!("boot-{name}"));
    fs::write(dir.join("listing.txt"), listing).expect("listing");
    // Without `-v` only the labels are listed, as efibootmgr 17 does.
    fs::write(
        dir.join("plain-listing.txt"),
        "BootOrder: 0000\nBoot0000* Windows Boot Manager\n",
    )
    .expect("plain listing");
    for p in programs {
        let body = match *p {
            "pkexec" => PKEXEC,
            "efibootmgr" => EFIBOOTMGR,
            _ => "exit 0\n",
        };
        let file = dir.join(p);
        fs::write(&file, format!("#!/bin/sh\n{LOG}{body}")).expect("fake");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).expect("mode");
    }
    dir
}

const ALL: [&str; 3] = ["pkexec", "efibootmgr", "systemctl"];

/// What `program` was run with, one line per run.
fn log(dir: &Path, program: &str) -> Vec<String> {
    fs::read_to_string(dir.join(format!("{program}.log")))
        .map(|s| s.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// Only `dir`, and the user who made it (the fakes' owner).
fn trusted(dir: &Path) -> Trusted {
    Trusted {
        dirs: vec![dir.to_path_buf()],
        uid: fs::metadata(dir).expect("folder").uid(),
    }
}

fn restart_with(dir: &Path, device: &str, guid: &str) -> Result<(), Reason> {
    boot::restart_from_stick(&Tools::find(&trusted(dir))?, device, guid)
}

fn restart(dir: &Path, device: &str) -> Result<(), Reason> {
    restart_with(dir, device, GUID)
}

fn efibootmgr(dir: &Path) -> String {
    dir.join("efibootmgr").display().to_string()
}

/// Invariant: efibootmgr's listing gives each boot entry with its number, ignores the other lines, and finds the first free number, naming no Faraday stick entry where there is none.
/// Regression: BootNext's line was read as an entry, so a free number was taken for used.
/// Owner: adapter
#[test]
fn the_listing_gives_each_entry_and_ignores_the_other_lines() {
    let found = entries(SEVERAL);
    assert_eq!(
        found.iter().map(|e| e.num).collect::<Vec<_>>(),
        vec![0x0000, 0x0001, 0x0002, 0x2001, 0x2002]
    );
    assert_eq!(
        found[0],
        Entry {
            num: 0,
            label: String::from("Windows Boot Manager"),
            guid: None,
        }
    );
    // BootNext names 0003, which is not an entry: it is free.
    assert!(faraday_entries(SEVERAL).is_empty());
    assert_eq!(free_number(SEVERAL), Some(3));
    assert_eq!(free_number(ONE), Some(1));
    assert!(faraday_entries(ONE).is_empty());
}

/// Invariant: A Faraday stick entry is found by its label, whatever device path follows it.
/// Regression: the device path after the tab was read into the label, so the entry was not found.
/// Owner: adapter
#[test]
fn an_existing_faraday_stick_entry_is_found_by_its_label() {
    assert_eq!(faraday_entries(FARADAY), vec![0x0004]);
    // `-v`'s device path after the tab is not part of the label.
    assert_eq!(entries(FARADAY)[2].label, "Faraday stick");
}

/// Invariant: An entry names its partition's GUID in lower case, whatever case the firmware printed, and a listing with no device paths names none.
/// Regression: an entry printed with an upper-case GUID was taken for another stick's.
/// Owner: adapter
#[test]
fn an_entry_names_its_partition_guid_in_lower_case() {
    assert_eq!(entries(FARADAY)[2].guid.as_deref(), Some(GUID));
    // The plain listing has no device paths.
    assert!(entries(SEVERAL).iter().all(|e| e.guid.is_none()));
    let upper = "Boot0004  Faraday stick\tHD(1,GPT,46617261-6461-792D-5374-69636B000001,0x800,0x1)/File(x)\n";
    assert_eq!(entries(upper)[0].guid.as_deref(), Some(GUID));
}

/// Invariant: An entry is reused only when it names this stick's boot partition by GUID; an entry for another stick is left, a new one is made for this one, and a stick with no GUID is refused.
/// Regression: restart from the stick reused an entry that named another stick, and one restart changed other sticks' entries (main 1927556c7, main 0ea78ac6f).
/// Owner: adapter
#[test]
fn an_entry_for_another_stick_is_not_used_and_one_for_this_stick_is() {
    let kept = plan(FARADAY, "/dev/sdc", GUID).expect("plan");
    assert_eq!(kept, vec!["--bootnext", "0004"]);
    // Any case of the same GUID is the same partition.
    let upper = plan(FARADAY, "/dev/sdc", &GUID.to_ascii_uppercase()).expect("plan");
    assert_eq!(upper, vec!["--bootnext", "0004"]);

    let other = plan(FARADAY, "/dev/sdc", OTHER_GUID).expect("plan");
    assert_eq!(other[..3], ["--create-only", "--bootnum", "0002"]);

    // The one that matches is used; the other is left alone.
    let two = plan(
        TWO_STALE,
        "/dev/sdc",
        "46617261-6461-792d-5374-69636b000002",
    )
    .expect("plan");
    assert_eq!(two, vec!["--bootnext", "0005"]);

    assert_eq!(plan(FARADAY, "/dev/sdc", ""), Err(Reason::NoStick));
}

/// Invariant: With no entry for the stick one password prompt creates it, sets BootNext and the computer restarts, the listing read as the person.
/// Regression: the password was asked twice, once to create the entry and once for BootNext (main 0ea78ac6f).
/// Owner: adapter
#[test]
fn with_no_entry_one_pkexec_creates_it_sets_bootnext_and_the_computer_restarts() {
    let dir = fakes("create", SEVERAL, &ALL);
    assert_eq!(restart(&dir, "/dev/sdb"), Ok(()));
    let e = efibootmgr(&dir);
    assert_eq!(
        log(&dir, "pkexec"),
        vec![format!(
            "[{e}][--create-only][--bootnum][0003][--disk][/dev/sdb][--part][1]\
             [--loader][\\EFI\\BOOT\\BOOTX64.EFI][--label][Faraday stick][--bootnext][0003]"
        )]
    );
    // Read as the person, then written through pkexec.
    assert_eq!(log(&dir, "efibootmgr").len(), 2);
    assert_eq!(log(&dir, "systemctl"), vec!["[reboot]"]);
}

/// Invariant: An entry naming another stick is left as it is, and one prompt creates the new entry for this stick.
/// Regression: a restart from one stick replaced the entry another stick still used (main 1927556c7).
/// Owner: adapter
#[test]
fn an_entry_naming_another_stick_is_left_and_one_pkexec_creates_the_new_one() {
    let dir = fakes("stale", TWO_STALE, &ALL);
    assert_eq!(restart_with(&dir, "/dev/sdc", OTHER_GUID), Ok(()));
    let e = efibootmgr(&dir);
    assert_eq!(
        log(&dir, "pkexec"),
        vec![format!(
            "[{e}][--create-only][--bootnum][0002][--disk][/dev/sdc][--part][1]\
             [--loader][\\EFI\\BOOT\\BOOTX64.EFI][--label][Faraday stick][--bootnext][0002]"
        )]
    );
    assert_eq!(log(&dir, "systemctl"), vec!["[reboot]"]);
}

/// Invariant: A tool is run as root only from a system folder, owned by root and writable by no one else.
/// Regression: a tool the person could replace was run as root (main 0ea78ac6f).
/// Owner: adapter
#[test]
fn a_program_not_owned_by_the_trusted_owner_or_writable_by_others_is_not_run() {
    let dir = fakes("untrusted", SEVERAL, &ALL);
    let mine = trusted(&dir);
    assert!(Tools::find(&mine).is_ok());
    let not_mine = Trusted {
        uid: mine.uid + 1,
        ..mine.clone()
    };
    assert_eq!(
        Tools::find(&not_mine),
        Err(Reason::Missing(Text::of("efibootmgr")))
    );
    for mode in [0o775, 0o757] {
        fs::set_permissions(dir.join("efibootmgr"), fs::Permissions::from_mode(mode))
            .expect("mode");
        assert_eq!(
            Tools::find(&mine),
            Err(Reason::Missing(Text::of("efibootmgr")))
        );
    }
}

const PATH_CHILD: &str = "FARADAY_TEST_PATH_CHILD";

/// Invariant: Run as the child of the test below, with `PATH` set to the folder of fakes: the system lookup finds nothing in it.
/// Regression: the tools were found on PATH (main 0ea78ac6f).
/// Owner: adapter
#[test]
fn path_child_finds_nothing_in_the_fakes_folder() {
    // Does nothing but as the child of the test below, which sets the path.
    if std::env::var_os(PATH_CHILD).is_none() {
        return;
    }
    let dir = PathBuf::from(std::env::var_os("PATH").expect("PATH"));
    if let Ok(found) = Tools::find(&Trusted::system()) {
        for p in [found.pkexec, found.efibootmgr, found.systemctl] {
            assert!(!p.starts_with(&dir), "{}", p.display());
        }
    }
}

/// Invariant: The person's search path is never consulted for the tools run as root: a fake earlier on the path is not taken.
/// Regression: the tools were found on PATH, so a program the person's account could put there ran as root (main 0ea78ac6f).
/// Owner: adapter
#[test]
fn a_fake_earlier_on_the_path_is_not_taken_by_the_system_lookup() {
    let dir = fakes("home-folder", SEVERAL, &ALL);
    // The path is set on a child process: this one's environment is left alone.
    let inner = format!(
        "{}::path_child_finds_nothing_in_the_fakes_folder",
        module_path!().split_once("::").map_or("", |(_, rest)| rest)
    );
    let out = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args(["--exact", &inner, "--test-threads=1"])
        .env("PATH", dir.as_os_str())
        .env(PATH_CHILD, "1")
        .output()
        .expect("run the test binary");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{text}");
    assert!(
        text.contains("1 passed"),
        "the inner test did not run: {text}"
    );
}

/// Invariant: An existing entry for the stick is reused and only BootNext is set, in one prompt.
/// Regression: a second Faraday stick entry was made at every restart.
/// Owner: adapter
#[test]
fn an_existing_entry_is_reused_and_only_bootnext_is_set() {
    let dir = fakes("reuse", FARADAY, &ALL);
    assert_eq!(restart(&dir, "/dev/sdc"), Ok(()));
    let e = efibootmgr(&dir);
    assert_eq!(
        log(&dir, "pkexec"),
        vec![format!("[{e}][--bootnext][0004]")]
    );
    assert_eq!(log(&dir, "systemctl"), vec!["[reboot]"]);
}

/// Invariant: A missing tool restarts nothing and says which one.
/// Regression: a computer without pkexec restarted without BootNext, so it booted its own system.
/// Owner: adapter
#[test]
fn a_missing_program_restarts_nothing_and_says_which() {
    for (missing, programs) in [
        ("efibootmgr", ["pkexec", "systemctl"]),
        ("pkexec", ["efibootmgr", "systemctl"]),
    ] {
        let dir = fakes(&format!("missing-{missing}"), SEVERAL, &programs);
        assert_eq!(
            restart(&dir, "/dev/sdb"),
            Err(Reason::Missing(Text::of(missing)))
        );
        assert!(log(&dir, "efibootmgr").is_empty());
        assert!(log(&dir, "systemctl").is_empty());
    }
}

/// Invariant: A declined or dismissed password restarts nothing and says it was declined.
/// Regression: a dismissed password prompt was reported as a failure of efibootmgr.
/// Owner: adapter
#[test]
fn a_declined_password_restarts_nothing() {
    for code in ["126", "127"] {
        let dir = fakes(&format!("declined-{code}"), SEVERAL, &ALL);
        fs::write(dir.join("pkexec-exit"), code).expect("exit code");
        assert_eq!(restart(&dir, "/dev/sdb"), Err(Reason::Declined));
        assert_eq!(log(&dir, "pkexec").len(), 1);
        // Only the listing ran; nothing was written.
        assert_eq!(log(&dir, "efibootmgr"), vec!["[-v]"]);
        assert!(log(&dir, "systemctl").is_empty());
    }
}

/// Invariant: A failing efibootmgr, reading or writing, restarts nothing and says its own words.
/// Regression: a failed BootNext still restarted the computer.
/// Owner: adapter
#[test]
fn efibootmgr_failing_restarts_nothing_and_says_its_words() {
    let dir = fakes("write-fails", SEVERAL, &ALL);
    fs::write(dir.join("write-fails"), "").expect("flag");
    assert_eq!(
        restart(&dir, "/dev/sdb"),
        Err(Reason::BootEntry(Text::of(
            "Could not set BootNext: Invalid argument"
        )))
    );
    assert!(log(&dir, "systemctl").is_empty());

    let dir = fakes("list-fails", SEVERAL, &ALL);
    fs::write(dir.join("list-fails"), "").expect("flag");
    assert_eq!(
        restart(&dir, "/dev/sdb"),
        Err(Reason::BootEntry(Text::of(
            "EFI variables are not supported on this system."
        )))
    );
    assert!(log(&dir, "pkexec").is_empty());
    assert!(log(&dir, "systemctl").is_empty());
}

/// Invariant: Only a plain device name reaches the command line of a program run as root.
/// Regression: a device name with a space or `..` in it was passed on to efibootmgr.
/// Owner: adapter
#[test]
fn only_a_plain_device_name_reaches_the_command_line() {
    let dir = fakes("device", SEVERAL, &ALL);
    for device in ["/dev/sdb --bootnext 0000", "/dev/../sdb", "sdb", "/dev/"] {
        assert_eq!(restart(&dir, device), Err(Reason::NoStick));
    }
    assert!(log(&dir, "efibootmgr").is_empty());
    assert!(log(&dir, "pkexec").is_empty());
}

/// Invariant: Uninstall removes the Faraday stick entries of the firmware and nothing else, asks no password when there is none, and there is none without efibootmgr.
/// Regression: uninstall asked for a password with no entry to remove.
/// Owner: adapter
#[test]
fn uninstall_removes_the_faraday_stick_entry_and_nothing_else() {
    let dir = fakes("uninstall", FARADAY, &ALL);
    assert_eq!(remove_entry(&trusted(&dir)), Ok(()));
    let e = efibootmgr(&dir);
    assert_eq!(
        log(&dir, "pkexec"),
        vec![format!("[{e}][--delete-bootnum][--bootnum][0004]")]
    );

    // No entry: no password asked.
    let dir = fakes("uninstall-none", SEVERAL, &ALL);
    assert_eq!(remove_entry(&trusted(&dir)), Ok(()));
    assert!(log(&dir, "pkexec").is_empty());

    // No efibootmgr: there can be no entry.
    let dir = fakes("uninstall-no-efibootmgr", FARADAY, &["pkexec"]);
    assert_eq!(remove_entry(&trusted(&dir)), Ok(()));
    assert!(log(&dir, "pkexec").is_empty());
}

/// Invariant: A declined password on uninstall leaves the entry and says why.
/// Regression: a declined password failed the whole uninstall.
/// Owner: adapter
#[test]
fn uninstall_declined_leaves_the_entry_and_says_why() {
    let dir = fakes("uninstall-declined", FARADAY, &ALL);
    fs::write(dir.join("pkexec-exit"), "126").expect("exit code");
    assert_eq!(remove_entry(&trusted(&dir)), Err(Reason::Declined));
    assert_eq!(log(&dir, "efibootmgr"), vec!["[-v]"]);
}

/// Invariant: Home knows whether the entry is there from the listing read as the person, with no password.
/// Regression: Home asked for a password to look at the boot entries.
/// Owner: adapter
#[test]
fn home_knows_the_entry_from_the_listing_read_as_the_person() {
    let dir = fakes("exists", FARADAY, &ALL);
    assert!(entry_exists(&trusted(&dir)));
    // Read without a password: pkexec never ran.
    assert!(log(&dir, "pkexec").is_empty());
    assert!(!entry_exists(&trusted(&fakes(
        "exists-none",
        SEVERAL,
        &ALL
    ))));
    assert!(!entry_exists(&trusted(&fakes(
        "exists-no-efibootmgr",
        FARADAY,
        &["pkexec"]
    ))));
    let dir = fakes("exists-list-fails", FARADAY, &ALL);
    fs::write(dir.join("list-fails"), "").expect("flag");
    assert!(!entry_exists(&trusted(&dir)));
}

/// Invariant: Removing the entry from Home asks one password, and a declined one keeps the entry.
/// Regression: removing the entry asked once for each stale entry.
/// Owner: adapter
#[test]
fn removing_the_entry_from_home_asks_once_and_declined_keeps_it() {
    let dir = fakes("home-remove", FARADAY, &ALL);
    assert_eq!(remove_entry(&trusted(&dir)), Ok(()));
    assert_eq!(log(&dir, "pkexec").len(), 1);
    let dir = fakes("home-remove-declined", FARADAY, &ALL);
    fs::write(dir.join("pkexec-exit"), "127").expect("exit code");
    assert_eq!(remove_entry(&trusted(&dir)), Err(Reason::Declined));
    assert!(entry_exists(&trusted(&dir)));
}
