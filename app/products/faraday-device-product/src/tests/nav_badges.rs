//! What waits, on the navigation (DESIGN §4.8): the Files badge with the Inbox's count, or its dot
//! for a stick not visited; the Wallets badge with the wallets that need something; the Vaults
//! badge with the vaults open; and, on the expanded rail alone, the number of flows in progress on
//! their tab. Each is read off the ink the frame drew inside the destination's own box, after a
//! person's presses.
//! ("999+" past 999 is the badge molecule's own: `a_badge_writes_its_count_and_past_999_the_wording_for_many`.)

#![cfg(test)]

use std::path::Path;

use faraday_create::NewKind;
use faraday_files_area::{FilesPress, Offer};
use faraday_fixture_adapters::Fixtures;
use faraday_port::storage::Carry;
use faraday_present::{FlowPress, Pressed as _};
use faraday_templates::screen::{Nav, nav_of};
use faraday_vault_contents::Press as Contents;

use super::{
    AppPress, Kit, ORDINARY, Page, Press, Run, contents, create_flow, create_press, files_press,
    files_press_visit, go_to, has, in_make_a_wallet, key_typed_on, open_the_vault, receive_address,
    spend_press, vanity_finds_on_passphrase, vanity_press, vanity_searched, vanity_searched_on,
    with_the_vault, with_typed_at,
};

/// A phone-size window: the navigation bar at its foot (the small panel's 480 by 640 has the Pi's
/// menu instead, which carries no badge).
const BAR: (u16, u16, u16) = (400, 800, 160);
const SIDEBAR: (u16, u16, u16) = (1366, 768, 96);

fn destination(page: Page) -> Press {
    Press::App(AppPress::Open(page))
}

fn files() -> Press {
    destination(Page::Device(faraday_device::Page::FILES))
}

fn wallets() -> Press {
    destination(Page::Device(faraday_device::Page::WALLETS))
}

fn vaults() -> Press {
    destination(Page::Vaults(faraday_vaults::Page::Vaults))
}

pub(super) fn home() -> Press {
    destination(Page::Device(faraday_device::Page::Home))
}

/// The box of the destination's control, a few pixels wider: a badge sits on its icon's corner.
fn box_of(run: &Run, press: &Press) -> (i32, i32, i32, i32) {
    let hit = run
        .runtime
        .hits()
        .iter()
        .filter(|h| h.press == *press)
        .max_by_key(|h| h.layer)
        .unwrap_or_else(|| panic!("the destination is not drawn"));
    let m = 6;
    (
        hit.rect.x - m,
        hit.rect.y - m,
        hit.rect.w + 2 * m,
        hit.rect.h + 2 * m,
    )
}

/// The counts drawn on the destination: its badge and, on the expanded rail, its flows' badge.
fn counts(run: &Run, press: &Press) -> Vec<String> {
    faraday_app_test::ink_in(run.runtime.seen().ink, box_of(run, press))
        .0
        .into_iter()
        .filter(|t| t.chars().all(|c| c.is_ascii_digit()) || t.as_str() == "999+")
        .collect()
}

/// Whether the destination wears the dot.
fn dotted(run: &Run, press: &Press) -> bool {
    faraday_app_test::dots_in(run.runtime.seen().ink, box_of(run, press)) > 0
}

fn started(kit: &Kit, size: (u16, u16, u16)) -> Run {
    assert_eq!(nav_of(size.0, size.1, size.2, 1.0), Nav::Bar);
    let mut run = Run::start_kit(&kit.0, size.0, size.1, size.2);
    run.watch_text();
    run
}

#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn kit(tag: &str, stick: &str, files: &[(&str, &[u8])]) -> Kit {
    let dir = std::env::temp_dir().join(format!(
        "device-product-badges-{tag}-{}",
        std::process::id()
    ));
    let folder = dir.join(stick);
    std::fs::create_dir_all(&folder).expect("the kit folder");
    for (name, body) in files {
        std::fs::write(folder.join(name), body).expect("the file");
    }
    Kit(dir)
}

/// Invariant: A file copied from a stick into the Inbox puts its count on the Files destination, and the badge is not there while the Inbox holds nothing.
/// Regression: Every destination was built with no badge, so what the Inbox held was nowhere on the navigation.
/// Owner: app
#[test]
fn files_carries_the_count_of_the_files_the_inbox_holds() {
    let kit = kit("inbox", "stick", &[("a.txt", b"one")]);
    let mut run = started(&kit, BAR);
    run.touch(&files());
    run.rest();
    assert!(
        counts(&run, &files()).is_empty() && !dotted(&run, &files()),
        "nothing in the Inbox: no badge"
    );
    run.touch_where(files_press_visit(|p| {
        matches!(p, faraday_stick_visit::Press::Copy(_))
    }));
    run.rest();
    run.touch(&home());
    run.rest();
    assert_eq!(
        counts(&run, &files()),
        vec!["1".to_string()],
        "the file brought in is the Inbox's one"
    );
}

/// Invariant: A boot stick holding files, put in at the start, shows its import's list on Files and Files wears a dot, which stays after Later takes the person Home; opening Files again, which is the visit, takes the dot away, and it stays away while the stick stays in.
/// Regression: No badge was drawn, so a stick attached and not visited showed nowhere on the navigation; and the dot went the moment Files opened by itself for the list.
/// Owner: app
#[test]
fn files_wears_a_dot_for_a_stick_not_visited_until_files_is_opened() {
    let kit = kit("dot", "boot", &[("notes.txt", b"words")]);
    let mut run = started(&kit, BAR);
    assert!(
        dotted(&run, &files()),
        "the list is up, the stick waits for its visit: a dot on Files"
    );
    assert!(counts(&run, &files()).is_empty(), "a dot carries no count");
    run.touch_where(|p| p.kind() == "faraday-boot-import.Later");
    run.rest();
    assert!(dotted(&run, &files()), "Later is not the visit");
    run.touch(&files());
    run.rest();
    run.touch(&home());
    run.rest();
    assert!(
        !dotted(&run, &files()),
        "Files was opened with the stick in: no dot"
    );
}

/// Invariant: A boot stick holding nothing but the settings file has nothing to visit, so Files wears no dot for it.
/// Regression: The dot would stand for a stick whose first look is its whole visit.
/// Owner: app
#[test]
fn a_boot_stick_holding_only_the_settings_file_gives_no_dot() {
    let kit = kit("settings", "boot", &[("faraday-settings.txt", b"")]);
    let run = started(&kit, BAR);
    assert!(!dotted(&run, &files()));
}

/// Invariant: Wallets wears the number of wallets that need something, here a wallet whose key is held for its backup, and none before one does.
/// Regression: The count of wallets that need something was never drawn on Wallets.
/// Owner: app
#[test]
fn wallets_carries_the_count_of_wallets_that_need_something() {
    use faraday_vanity::Press as P;
    let mut run = with_typed_at(BAR, ORDINARY);
    run.watch_text();
    assert!(counts(&run, &wallets()).is_empty());
    // A find over a key with a passphrase of its own is added as a key held for its backup, with
    // its wallet: one wallet needs its backup, then two.
    vanity_finds_on_passphrase(&mut run, 0);
    run.touch(&vanity_press(P::Use));
    run.touch(&home());
    run.rest();
    assert_eq!(counts(&run, &wallets()), vec!["1".to_string()]);
    vanity_finds_on_passphrase(&mut run, 1);
    run.touch(&vanity_press(P::Use));
    run.touch(&home());
    run.rest();
    assert_eq!(
        counts(&run, &wallets()),
        vec!["2".to_string()],
        "each wallet of a key held for its backup is counted"
    );
}

/// Invariant: Vaults carries how many vaults are open: none before one is unlocked, one after.
/// Regression: The count of open vaults had no place on the navigation.
/// Owner: app
#[test]
fn vaults_carries_the_count_of_vaults_open() {
    let mut run = with_the_vault(BAR);
    run.watch_text();
    assert!(counts(&run, &vaults()).is_empty(), "no vault is open yet");
    run.touch(&vaults());
    open_the_vault(&mut run);
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.rest();
    // The Load sheet over the page offered what the vault holds: Not now puts it away.
    if run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))) {
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
        run.rest();
    }
    assert_eq!(counts(&run, &vaults()), vec!["1".to_string()]);
}

/// Begins Make a new wallet by Home's tile, answers its Vault question No and chooses its kind:
/// the flow is in progress.
fn begin_a_wallet(run: &mut Run) {
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    run.touch(&create_press(faraday_create::Press::Vault(
        faraday_present::vault_first::VaultPress::No,
    )));
    run.rest();
    let kind = create_press(faraday_create::Press::Kind(NewKind::NativeSegwit.index()));
    run.scroll_to(&kind);
    run.touch(&kind);
    run.rest();
}

/// Invariant: On the expanded rail a flow in progress is a number on its tab, which goes when the flow is cancelled; the rail and the phone's bar carry none.
/// Regression: The number of flows in progress was never drawn, so a flow left by another page showed nowhere.
/// Owner: app
#[test]
fn a_flow_in_progress_is_a_number_on_its_tab_on_the_expanded_rail_only() {
    let mut run = Run::start_at(SIDEBAR.0, SIDEBAR.1, SIDEBAR.2);
    run.watch_text();
    assert!(counts(&run, &wallets()).is_empty());
    begin_a_wallet(&mut run);
    assert!(in_make_a_wallet(&mut run), "Make a new wallet is open");
    run.touch(&home());
    run.rest();
    assert_eq!(
        counts(&run, &wallets()),
        vec!["1".to_string()],
        "the wallet being made is the tab's one flow"
    );
    // Make a new wallet again resumes it: Cancel ends it.
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Make,
    ))));
    run.rest();
    run.touch(&create_flow(FlowPress::Cancel));
    run.rest();
    if has(&run, &create_flow(FlowPress::CancelSure)) {
        run.touch(&create_flow(FlowPress::CancelSure));
        run.rest();
    }
    assert!(
        counts(&run, &wallets()).is_empty(),
        "the flow was cancelled: its number is gone"
    );
}

/// Invariant: A flow in progress is no number on the navigation rail or the phone's bar, where it keeps its chips.
/// Regression: The rail drew the flows' badge in the primary colour, which the spec gives to the expanded rail alone in the badge orange.
/// Owner: app
#[test]
fn the_rail_and_the_bar_carry_no_flows_number() {
    let rail = [
        (1024, 600, 170),
        (800, 600, 160),
        (1280, 800, 160),
        (1024, 768, 160),
        (900, 600, 160),
    ]
    .into_iter()
    .find(|&(w, h, d)| nav_of(w, h, d, 1.0) == Nav::Rail)
    .expect("a display with the rail");
    for size in [rail, BAR] {
        let mut run = Run::start_at(size.0, size.1, size.2);
        run.watch_text();
        begin_a_wallet(&mut run);
        run.touch(&home());
        run.rest();
        assert!(
            counts(&run, &wallets()).is_empty(),
            "no flows number at {size:?}"
        );
    }
}

/// Invariant: Create a vault is one flow in progress under Vaults on the expanded rail while its form stands, and its number goes with Cancel.
/// Regression: Make a new vault was never counted, so Vaults showed no flow while its form was open.
/// Owner: app
#[test]
fn a_vault_being_made_is_a_number_on_the_vaults_tab_until_it_is_cancelled() {
    let mut run = Run::at_new_vault(SIDEBAR.0, SIDEBAR.1, SIDEBAR.2);
    run.watch_text();
    assert_eq!(
        counts(&run, &vaults()),
        vec!["1".to_string()],
        "the form is open: one flow under Vaults"
    );
    run.touch(&Press::Vaults(faraday_vaults::Press::List(
        faraday_vault_list::Press::Flow(FlowPress::Cancel),
    )));
    run.rest();
    assert!(
        counts(&run, &vaults()).is_empty(),
        "Cancel ended the form: its number is gone"
    );
}

/// A second stick in the kit's folder, holding one file.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn add_a_stick(kit: &Kit, stick: &str, file: &str) {
    let folder = kit.0.join(stick);
    std::fs::create_dir_all(&folder).expect("the second stick");
    std::fs::write(folder.join(file), b"more").expect("the file");
}

/// The process after a lock, on the same kit: it starts from what the lock kept.
fn after_a_lock(kit: &Kit, size: (u16, u16, u16), locked: &Run) -> Run {
    let kept = locked.fixtures.kept().expect("the lock kept the carry");
    let again = |files: &faraday_port::storage::Files| -> faraday_port::storage::Files {
        files
            .iter()
            .map(|(name, bytes)| {
                (
                    name.clone(),
                    faraday_port::bytes::Bytes::new(bytes.expose().clone()),
                )
            })
            .collect()
    };
    let mut fixtures = Fixtures::device(&kit.0);
    fixtures.display_of(size.0, size.1, size.2);
    fixtures.carrying(Carry {
        inbox: again(&kept.inbox),
        outbox: again(&kept.outbox),
        kept: again(&kept.kept),
    });
    let mut run = Run::start_with(fixtures, size.0, size.1);
    run.watch_text();
    run
}

/// Visits the kit's stick on the small panel, holds a key and presses the menu's Lock.
fn visited_then_locked(kit: &Kit) -> Run {
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    run.touch_where(|p| p.kind() == "faraday-boot-import.Later");
    run.rest();
    // The key's page is left for Files: the look at Files in which Later put the list away is
    // not the visit, this one is.
    let mut run = key_typed_on(run, ORDINARY);
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    super::lock_truth::press_lock(&mut run);
    let sealing = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Power(
                faraday_power::Press::Lock | faraday_power::Press::LockWithoutSealing
            )))
        )
    };
    if run.draws_where(sealing) {
        run.touch_where(sealing);
    }
    assert!(run.fixtures.kept().is_some(), "the lock went ahead");
    run
}

/// Invariant: With the boot stick still in after a lock, Files opens on it, the stick's files drawn and the import's list not shown again.
/// Regression: The first look at the boot stick was taken again by every process, so after a lock the person was left on Home.
/// Owner: app
#[test]
fn after_a_lock_files_opens_on_the_boot_stick_still_in() {
    let kit = kit("still-in", "boot", &[("notes.txt", b"words")]);
    let locked = visited_then_locked(&kit);
    let mut run = after_a_lock(&kit, BAR, &locked);
    run.rest();
    let files = faraday_device::anchor(faraday_device::Page::FILES);
    assert_eq!(run.page(), (files.scope, files.n), "{:?}", run.texts());
    assert!(
        run.texts().iter().any(|t| t.contains("notes.txt")),
        "the stick's file is on the page: {:?}",
        run.texts()
    );
    assert!(
        !run.draws_where(|p| p.kind() == "faraday-boot-import.Tick"),
        "the import's list is not shown again"
    );
}

/// Invariant: A stick visited before a lock wears no dot on Files in the next process while it stays in, and a different stick put in across the lock opens Files on its visit.
/// Regression: The dot stood for every stick again after each lock, so one already visited was announced as new.
/// Owner: app
#[test]
fn a_stick_visited_before_a_lock_wears_no_dot_after_it_and_another_is_visited() {
    let same = kit("seen-lock", "boot", &[("notes.txt", b"words")]);
    let locked = visited_then_locked(&same);
    let mut run = after_a_lock(&same, BAR, &locked);
    run.rest();
    assert!(
        !dotted(&run, &files()),
        "the stick seen before the lock is not new"
    );
    // Another stick beside it, which was not there before the lock.
    let other = kit("seen-other", "boot", &[("notes.txt", b"words")]);
    add_a_stick(&other, "other", "more.txt");
    let mut run = after_a_lock(&other, BAR, &locked);
    run.rest();
    let shown = faraday_device::anchor(faraday_device::Page::FILES);
    assert_eq!(
        run.page(),
        (shown.scope, shown.n),
        "a stick not seen before the lock is visited: {:?}",
        run.texts()
    );
}

/// A run at the phone's bar with a single-key wallet in the session and a PSBT spending from it in
/// the Inbox as `spend.psbt` (the wallet is the vanity search's find, as the small panel's twin
/// of this builds it).
fn with_a_wallet_and_a_psbt_at(size: (u16, u16, u16)) -> Run {
    let mut first = vanity_searched('q');
    first.watch_text();
    first.touch(&vanity_press(faraday_vanity::Press::Use));
    first.rest();
    let address = receive_address(&mut first);
    let psbt = faraday_testkit::unsigned_for_address(ORDINARY, &address)
        .expect("the spend is made")
        .expect("an account of the key makes the address");
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(size.0, size.1, size.2);
    fixtures.carrying(Carry {
        inbox: vec![(
            faraday_text::Text::of("spend.psbt"),
            faraday_port::bytes::Bytes::new(psbt),
        )],
        outbox: Vec::new(),
        kept: Vec::new(),
    });
    let run = Run::start_with(fixtures, size.0, size.1);
    let mut run = vanity_searched_on(key_typed_on(run, ORDINARY), 'q');
    run.watch_text();
    run.touch(&vanity_press(faraday_vanity::Press::Use));
    run.rest();
    run
}

/// Invariant: A spend opened from a PSBT file in Files puts a 1 on Wallets while it is under way, and signing it to its Finish takes the 1 away.
/// Regression: Wallets counted a PSBT waiting or a key held for its backup and never a spend begun, so one left for another page showed nowhere.
/// Owner: app
#[test]
fn a_spend_under_way_is_a_number_on_wallets_until_it_is_finished() {
    use faraday_present::FlowPress as F;
    let mut run = with_a_wallet_and_a_psbt_at(BAR);
    run.touch(&home());
    run.rest();
    assert!(
        counts(&run, &wallets()).is_empty(),
        "a wallet and a file in the Inbox need nothing yet: {:?}",
        counts(&run, &wallets())
    );
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
    run.touch_where(files_press(|f| {
        matches!(f, FilesPress::Offer(Offer::Sign(_)))
    }));
    run.rest();
    run.touch(&home());
    run.rest();
    assert_eq!(
        counts(&run, &wallets()),
        vec!["1".to_string()],
        "the spend begun is the wallet's need"
    );
    // The spend goes on from Home, through its steps, to its Finish: from its Sign lead, or, the
    // phone's box naming the flow in progress, its Resume row (the lead gives way to it).
    run.touch_where(|p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Home(
                faraday_home::Press::Sign(_)
            )))
        ) || matches!(
            super::session_press(p),
            Some(faraday_present::SessionPress::Resume(_))
        )
    });
    run.rest();
    let sign = spend_press(|s| matches!(s, F::Own(faraday_spend::Press::SignHere)));
    let forward = spend_press(|s| matches!(s, F::Forward(_)));
    for _ in 0..30 {
        if run.draws_where(&sign) {
            break;
        }
        run.bring_where(&forward);
        run.rest();
    }
    run.bring_where(&sign);
    run.rest();
    run.touch(&home());
    run.rest();
    assert!(
        counts(&run, &wallets()).is_empty(),
        "the spend is signed to its Finish: it needs nothing more"
    );
}

/// Invariant: While a spend of a wallet is under way the session pane's row of that wallet reads "Signatures {n} of {m}", and does not before it is begun.
/// Regression: The pane's wallet rows called the need rule alone, so a spend left for another page showed on the badge's 1 and nowhere in the pane.
/// Owner: app
#[test]
fn a_spend_under_way_is_the_signatures_line_of_its_wallets_row_in_the_pane() {
    let mut run = with_a_wallet_and_a_psbt_at(SIDEBAR);
    run.touch(&home());
    run.rest();
    let signatures = |run: &Run| run.texts().iter().any(|t| t.starts_with("Signatures "));
    assert!(!signatures(&run), "no spend begun: {:?}", run.texts());
    go_to(
        &mut run,
        faraday_device::Page::FILES,
        faraday_home::Place::Files,
    );
    run.rest();
    run.touch_where(files_press(|f| matches!(f, FilesPress::Menu(_))));
    run.touch_where(files_press(|f| {
        matches!(f, FilesPress::Offer(Offer::Sign(_)))
    }));
    run.rest();
    run.touch(&home());
    run.rest();
    assert!(
        signatures(&run),
        "the wallet's row gives its signatures: {:?}",
        run.texts()
    );
}
