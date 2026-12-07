//! Check a signer run whole (`docs/SIGNER-CHECK.md` §3, §5, §11): opened from the Check page and
//! from a file's ⋮ in Files, the cards closed on the pair Files holds, the Result's verdict and
//! findings, and Swap, each by a drawn press.

use std::path::Path;
use std::sync::Arc;

use faraday_fixture_adapters::Fixtures;
use faraday_runtime::{Runtime, Workers};
use faraday_strings::EN;

use super::{NoWake, Run};
use crate::{AppPress, Device, Press};

/// The PSBT sent to Bitcoin Core, and Core's return with its signature (`tools/vectors/psbt/`).
const SENT: &str = include_str!("../../../../../tools/vectors/psbt/signer-core-sent.psbt");
const SIGNED: &str = include_str!("../../../../../tools/vectors/psbt/signer-core-signed.psbt");
/// Core's return with output 0 one sat less: T7, and Core's signature no longer verifies (S1).
const OUTPUT_CHANGED: &str =
    include_str!("../../../../../tools/vectors/psbt/signer-output-changed.psbt");

/// The product on a `width` by `height` display with `inbox` From the stick and `outbox` For the
/// stick, as a lock leaves them.
fn with_files(
    (width, height, dpi): (u16, u16, u16),
    inbox: &[(&str, &str)],
    outbox: &[(&str, &str)],
) -> Run {
    let files = |list: &[(&str, &str)]| {
        list.iter()
            .map(|(name, body)| {
                (
                    faraday_text::Text::of(name),
                    faraday_port::bytes::Bytes::new(body.as_bytes().to_vec()),
                )
            })
            .collect()
    };
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(width, height, dpi);
    fixtures.carrying(faraday_port::storage::Carry {
        inbox: files(inbox),
        outbox: files(outbox),
        kept: Vec::new(),
    });
    let runtime = Runtime::new(Device, Arc::new(NoWake), Workers::Inline);
    let mut run = Run {
        runtime,
        fixtures,
        last: Vec::new(),
        size: (width, height),
    };
    run.settle();
    run
}

/// The small panel, whose Home is the menu of places.
const SMALL: (u16, u16, u16) = (480, 640, 286);

/// The press of Check a signer's own control `p`.
fn signer(p: faraday_decode::SignerPress) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Signing(
        faraday_signing_area::Press::Signer(faraday_present::FlowPress::Own(p)),
    )))
}

/// Home's Check place, then the Check page's Check a signer row.
fn open_from_check(run: &mut Run) {
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Check),
    ))));
    run.touch(&Press::App(AppPress::Device(
        faraday_device::Press::Checks(faraday_checks_area::Press::Check(
            faraday_kernel::Tool::SignerCheck,
        )),
    )));
    run.watch_text();
    let page = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::SignerCheck,
    ));
    assert_eq!(run.page(), (page.scope, page.n), "Check a signer is open");
}

fn shows(run: &Run, want: &str) -> bool {
    run.texts().iter().any(|t| t.contains(want))
}

/// Invariant: With two PSBTs of one unsigned transaction in Files, their signature counts differing, Check a signer opened from the Check page closes its cards on them, the one with fewer as Sent, and its Result reads "Only signatures were added" for a return that only added a signature (SIGNER-CHECK §3 "Which is which", §5).
/// Regression: The Check page's Check a signer opened nothing of its own (its tool was not wired), and the page it named drew Decode's landing.
/// Owner: app
#[test]
fn check_a_signer_closes_on_the_pair_files_holds_and_finds_only_signatures_added() {
    let mut run = with_files(
        (480, 640, 286),
        &[("signed.psbt", SIGNED), ("sent.psbt", SENT)],
        &[],
    );
    open_from_check(&mut run);
    assert!(
        shows(&run, EN.signer_only_signatures),
        "the Result does not read clean: {:?}",
        run.texts()
    );
    assert!(!shows(&run, EN.signer_one_finding));
}

/// Invariant: Swap on a clean Result checks the pair again the other way, and that is never clean: the signatures read as removed and nothing as added (SIGNER-CHECK §3 Swap, §9.2).
/// Regression: Swap exchanged the cards and kept the result made for the other order.
/// Owner: app
#[test]
fn swap_checks_the_pair_again_and_is_not_clean() {
    let mut run = with_files(SMALL, &[("sent.psbt", SENT), ("signed.psbt", SIGNED)], &[]);
    open_from_check(&mut run);
    assert!(shows(&run, EN.signer_only_signatures));
    run.touch(&signer(faraday_decode::SignerPress::Swap));
    run.watch_text();
    assert!(
        !shows(&run, EN.signer_only_signatures),
        "a swapped pair still reads clean: {:?}",
        run.texts()
    );
    assert!(shows(&run, EN.signer_s_none_added), "{:?}", run.texts());
}

/// Invariant: A return whose output was changed is another unsigned transaction spending the same input: the Result leads with the fee bump, which says more than the fee changed, and never reads clean (SIGNER-CHECK §11.5, COMPARE §3).
/// Regression: A return whose transaction was changed read as clean.
/// Owner: app
#[test]
fn a_changed_output_is_not_clean() {
    let mut run = with_files(
        SMALL,
        &[("sent.psbt", SENT), ("changed.psbt", OUTPUT_CHANGED)],
        &[],
    );
    open_from_check(&mut run);
    // Two unsigned transactions: no default pair, so each card is chosen by its row, the first
    // listed on each (Sent lists sent.psbt first; Returned lists only changed.psbt).
    for slot in [faraday_decode::Slot::Sent, faraday_decode::Slot::Returned] {
        run.touch_where(move |p: &Press| {
            matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Signing(
                    faraday_signing_area::Press::Signer(faraday_present::FlowPress::Own(
                        faraday_decode::SignerPress::Pick(s, _)
                    ))
                ))) if *s == slot
            )
        });
    }
    run.watch_text();
    let texts = run.texts();
    assert!(!shows(&run, EN.signer_only_signatures), "{texts:?}");
    assert!(
        shows(&run, EN.bump_more_changed),
        "the fee bump does not say more than the fee changed: {texts:?}"
    );
}

/// Invariant: Files' ⋮ Check a signer on a PSBT opens the flow with that file as Returned and, where Files holds the one other PSBT of its transaction with fewer signatures, takes that as Sent and runs the check (SIGNER-CHECK §3 From Files, §11.2).
/// Regression: Files' Check a signer handed the file to Decode, which took it apart instead of checking it.
/// Owner: app
#[test]
fn files_check_a_signer_takes_the_file_as_returned() {
    let mut run = with_files(SMALL, &[("signed.psbt", SIGNED), ("sent.psbt", SENT)], &[]);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Files),
    ))));
    let files = |is: fn(&faraday_files_area::FilesPress) -> bool| {
        move |p: &Press| {
            matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Files(
                    faraday_files_area::Press::Files(f)
                ))) if is(f)
            )
        }
    };
    run.touch_where(files(|f| {
        matches!(f, faraday_files_area::FilesPress::Menu(_))
    }));
    run.touch_where(files(|f| {
        matches!(
            f,
            faraday_files_area::FilesPress::Offer(faraday_files_area::Offer::CheckSigner(_))
        )
    }));
    run.watch_text();
    let page = faraday_device::anchor(faraday_device::Page::Signing(
        faraday_signing_area::Page::SignerCheck,
    ));
    assert_eq!(run.page(), (page.scope, page.n));
    assert!(
        shows(&run, EN.signer_only_signatures),
        "the file was not checked against its Sent: {:?}",
        run.texts()
    );
}
