//! The stick visit's Import and sign and Write with the settings row ticked, run whole by drawn
//! presses: Sign's review opens on the PSBT brought in, and the settings file the stick receives
//! is the settings owner's text.

use faraday_fixture_adapters::Scripted;
use faraday_port::storage::StickId;
use faraday_stick_visit::Press as Visit;
use faraday_text::Text;

use super::{
    AppPress, Kit, ORDINARY, Page, Press, Run, chose_appearance, files_press, files_press_visit,
    go_to, key_typed_on, receive_address, vanity_press, vanity_searched, vanity_searched_on,
    with_text,
};

/// A kit of one stick, named `stick`, holding `files`; `tag` keeps each test's folder its own.
#[expect(
    clippy::disallowed_methods,
    reason = "the fixture stick is a folder the test makes and takes away"
)]
fn kit(tag: &str, files: &[(&str, Vec<u8>)]) -> Kit {
    let dir = std::env::temp_dir().join(format!(
        "device-product-visit-routes-{tag}-{}",
        std::process::id()
    ));
    let stick = dir.join("stick");
    std::fs::create_dir_all(&stick).expect("the kit folder");
    for (name, body) in files {
        std::fs::write(stick.join(name), body).expect("the file");
    }
    Kit(dir)
}

fn stick() -> StickId {
    StickId(Text::of("stick"))
}

/// The stick put in, or pulled, and the page at rest.
fn plug(run: &mut Run, put_in: bool) {
    run.fixtures.input(&[Scripted::Stick(stick(), put_in)]);
    run.settle();
    run.rest();
}

/// Files, from wherever the run stands.
fn open_files(run: &mut Run) {
    go_to(run, faraday_device::Page::FILES, faraday_home::Place::Files);
    run.rest();
}

/// The next process, started from what the lock kept, with no stick in.
fn after_the_lock(run: &Run) -> Run {
    let kept = run.fixtures.kept().expect("the lock kept the carry");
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
    let mut fixtures = faraday_fixture_adapters::Fixtures::device(std::path::Path::new(""));
    fixtures.display_of(480, 640, 286);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: again(&kept.inbox),
        outbox: again(&kept.outbox),
        kept: again(&kept.kept),
    });
    let mut next = Run::start_with(fixtures, 480, 640);
    next.watch_text();
    next
}

/// Invariant: With one PSBT on the stick, Import and sign brings it into the Inbox and opens Sign a transaction's review on that file, which moves the empty session to the PSBT's network and restarts there with the review open on it.
/// Regression: The visit's Import and sign asked the parent to open the review, and the Files composite took no such out, so a PSBT brought in this way was never opened for signing.
/// Owner: app
#[test]
fn import_and_sign_opens_the_review_of_the_psbt_it_brought() {
    let testkit = faraday_testkit::kits().remove(1);
    let psbt = faraday_testkit::unsigned(&testkit).expect("the unsigned spend");
    let kit = kit("sign", &[("spend.psbt", psbt)]);
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    open_files(&mut run);
    assert!(
        run.texts()
            .iter()
            .any(|t| t == "Import and sign spend.psbt"),
        "{:?}",
        run.texts()
    );
    run.touch_where(files_press_visit(|p| matches!(p, Visit::CopyLoad)));
    run.rest();
    // The PSBT is of another network than the empty session's: the review's open moves the
    // session there, which restarts the process with the PSBT carried.
    assert_eq!(run.runtime.phase(), faraday_runtime::Phase::Ended);
    let mut next = after_the_lock(&run);
    next.rest();
    let spend = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::Spend,
    ));
    assert_eq!(
        next.page(),
        (spend.scope, spend.n),
        "Sign's review is open: {:?}",
        next.texts()
    );
    assert!(
        next.texts().iter().any(|t| t == "Transaction"),
        "the review shows the PSBT's transaction: {:?}",
        next.texts()
    );
}

/// Invariant: Write with the settings file's row ticked writes the settings file to the stick, once, and its row stands once with a stick in, not once more in Files' own list; nothing is written before the tick and the Write.
/// Regression: The visit's ask for the settings text reached no one, so a changed setting could not be written to a stick from Files.
/// Owner: app
#[test]
fn write_with_the_settings_row_ticked_puts_the_settings_on_the_stick() {
    let kit = kit("settings", &[]);
    let mut run = Run::start_kit(&kit.0, 480, 640, 286);
    run.watch_text();
    // A choice made with the stick out, so it differs from the boot stick's file.
    plug(&mut run, false);
    run.touch(&Press::App(AppPress::Open(Page::Device(
        faraday_device::Page::Home,
    ))));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
    chose_appearance(
        &mut run,
        with_text(faraday_kernel::settings::TextSize::Large),
    );
    plug(&mut run, true);
    open_files(&mut run);
    run.touch_where(files_press(|f| {
        *f == faraday_files_area::FilesPress::Tab(false)
    }));
    run.rest();
    assert!(run.fixtures.written().is_empty(), "nothing is written yet");
    let rows = run
        .texts()
        .iter()
        .filter(|t| *t == faraday_files::SETTINGS_FILE)
        .count();
    assert_eq!(rows, 1, "{:?}", run.texts());
    run.touch_where(files_press_visit(|p| matches!(p, Visit::Settings)));
    run.touch_where(files_press_visit(|p| matches!(p, Visit::Write)));
    run.settle();
    run.rest();
    let wrote: Vec<_> = run
        .fixtures
        .written()
        .iter()
        .map(|(on, name, _)| (on.clone(), name.as_str().to_owned()))
        .collect();
    assert_eq!(
        wrote,
        [(stick(), faraday_files::SETTINGS_FILE.to_owned())],
        "{:?}",
        run.texts()
    );
}
