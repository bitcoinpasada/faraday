//! Check a signer run whole (`docs/SIGNER-CHECK.md` §3, §5, §11): opened from the Check page and
//! from a file's ⋮ in Files, the cards closed on the pair Files holds, the Result's verdict and
//! findings, and Swap, each by a drawn press.

use std::path::Path;
use std::sync::Arc;

use faraday_fixture_adapters::Fixtures;
use faraday_present::Pressed as _;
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

/// Sample Spending's unsigned spend on regtest, and its return signed by the "abandon … about"
/// key with a nonce RFC 6979 does not give (`tools/vectors/psbt/`).
const DEMO_SENT: &str = include_str!("../../../../../tools/vectors/psbt/demo-regtest.psbt");
const RANDOM_NONCE: &str =
    include_str!("../../../../../tools/vectors/psbt/signer-random-nonce.psbt");
/// The master fingerprint of BIP-39's "abandon … about", the key that signed `RANDOM_NONCE`.
/// A fee bump's original and its replacement as Bitcoin Core made them: the change's key is the
/// "abandon" one, not loaded.
const BUMP_ORIGINAL: &str =
    include_str!("../../../../../tools/vectors/psbt/bump-core-original.psbt");
const BUMP_REPLACEMENT: &str =
    include_str!("../../../../../tools/vectors/psbt/bump-core-replacement.psbt");
const ABANDON_FP: [u8; 4] = [0x73, 0xc5, 0xda, 0x0a];

fn filled(template: &str, values: &[&str]) -> String {
    faraday_text::Text::fill(template, values)
        .as_str()
        .to_owned()
}

/// Turns the wheel over the page (down for a positive `dy`) until a line `is` takes is drawn, as
/// a person scrolls.
fn scrolled_to(run: &mut Run, dy: i16, is: impl Fn(&str) -> bool) -> bool {
    for _ in 0..40 {
        if run.texts().iter().any(|t| is(t)) {
            return true;
        }
        run.input(faraday_port::event::Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 300 },
            dx: 0,
            dy,
        });
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
    }
    run.texts().iter().any(|t| is(t))
}

fn on_page(run: &Run, page: faraday_device::Page) -> bool {
    let a = faraday_device::anchor(page);
    run.page() == (a.scope, a.n)
}

const SIGNER_PAGE: faraday_device::Page =
    faraday_device::Page::Signing(faraday_signing_area::Page::SignerCheck);
const ENTRY_PAGE: faraday_device::Page = faraday_device::Page::Keys(faraday_keys_area::Page::Entry);

/// The Result of the pair signed elsewhere, then its key's row pressed: Add a key for that seed.
/// The seed step of the pair signed elsewhere, on Testnet: the key that signed is the
/// "abandon … about" sample, which Mainnet refuses whatever way it comes in.
fn at_the_seed_step() -> Run {
    let mut run = on_testnet(with_files(
        SMALL,
        &[("sent.psbt", DEMO_SENT), ("returned.psbt", RANDOM_NONCE)],
        &[],
    ));
    open_from_check(&mut run);
    let none = filled(EN.signer_nonces_none, &["73c5da0a"]);
    assert!(
        scrolled_to(&mut run, 40, |t| t == none),
        "the Result names the key not loaded: {:?}",
        run.texts()
    );
    run.touch(&signer(faraday_decode::SignerPress::LoadSeed(ABANDON_FP)));
    run.watch_text();
    assert!(on_page(&run, ENTRY_PAGE), "Load the seed opens Add a key");
    assert!(
        shows(&run, &filled(EN.signer_seed_of, &["73c5da0a"])),
        "{:?}",
        run.texts()
    );
    run
}

/// The product started again in Testnet with what `run` carries: Settings' Testnet asks the
/// Lock sheet, its Lock keeps the carry and the mode, and the next process starts from them.
fn on_testnet(mut run: Run) -> Run {
    use faraday_port::storage::{Carry, Files};
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
    run.touch(&Press::Settings(faraday_settings::Press::ModeAsk(
        faraday_settings::ModeAsked::Testnet,
    )));
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Power(
        faraday_power::Press::Lock,
    ))));
    let kept = run.fixtures.kept().expect("the lock kept the carry");
    let again = |files: &Files| -> Files {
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
    let carry = Carry {
        inbox: again(&kept.inbox),
        outbox: again(&kept.outbox),
        kept: again(&kept.kept),
    };
    let mut fixtures = Fixtures::device(Path::new(""));
    fixtures.display_of(SMALL.0, SMALL.1, SMALL.2);
    fixtures.carrying(carry);
    let mut next = Run {
        runtime: Runtime::new(Device, Arc::new(NoWake), Workers::Inline),
        fixtures,
        last: Vec::new(),
        size: (SMALL.0, SMALL.1),
    };
    next.settle();
    next
}

/// Invariant: Words that make another fingerprint than the one Load the seed names are refused with "Fingerprint {x}: not {fp}" and load nothing; Escape goes back to the Result, which still offers the seed step.
/// Regression: The seed step took any seed as given, so a wrong seed loaded and the check ran against a key that never signed.
/// Owner: app
#[test]
fn the_seed_step_refuses_words_of_another_key_and_escape_goes_back() {
    let mut run = at_the_seed_step();
    for c in super::PUBLISHED.chars() {
        run.input(faraday_port::event::Input::Key(
            faraday_port::event::Key::Char(c),
        ));
    }
    run.rest();
    run.touch_where(|p| p.kind() == "faraday-add-key.Add");
    run.watch_text();
    assert!(on_page(&run, ENTRY_PAGE), "a wrong seed stays on its page");
    assert!(!super::caution_up(&run), "no key was loaded");
    // "Fingerprint {got}: not 73c5da0a", whatever the words typed make.
    let (head, rest) = EN.signer_wrong_seed.split_once("{}").expect("two values");
    let tail = filled(rest, &["73c5da0a"]);
    assert!(
        scrolled_to(&mut run, -40, |t| t.starts_with(head)
            && t.ends_with(&tail)
            && t.len() > head.len() + tail.len()),
        "the wrong seed is named: {:?}",
        run.texts()
    );
    // The first Escape leaves the words box and the page stays; the next is the way back.
    run.input(faraday_port::event::Input::Key(
        faraday_port::event::Key::Escape,
    ));
    run.watch_text();
    assert!(
        on_page(&run, ENTRY_PAGE),
        "Escape in the box stays on the page"
    );
    run.input(faraday_port::event::Input::Key(
        faraday_port::event::Key::Escape,
    ));
    run.watch_text();
    assert!(on_page(&run, SIGNER_PAGE), "Escape goes back to the Result");
    let none = filled(EN.signer_nonces_none, &["73c5da0a"]);
    assert!(
        scrolled_to(&mut run, 40, |t| t == none),
        "the key is still not loaded: {:?}",
        run.texts()
    );
}

/// Invariant: A PSBT For the stick is listed beside those From the stick: with the sent one in the Outbox and the signed one in the Inbox, the cards close on the pair and the Result reads clean (SIGNER-CHECK §3, §11.3).
/// Regression: The flow read only the Inbox's files, so a PSBT saved for the stick was never offered as Sent.
/// Owner: app
#[test]
fn a_psbt_for_the_stick_is_listed_and_paired() {
    let mut run = with_files(SMALL, &[("signed.psbt", SIGNED)], &[("sent.psbt", SENT)]);
    open_from_check(&mut run);
    assert!(
        shows(&run, EN.signer_only_signatures),
        "the pair across the two boxes is not checked: {:?}",
        run.texts()
    );
}

/// Invariant: Done on the Result goes back to the page the flow was opened from (F77).
/// Regression: Done left the person on the Result, or on Home rather than the Check page.
/// Owner: app
#[test]
fn done_returns_to_the_check_page() {
    let mut run = with_files(SMALL, &[("sent.psbt", SENT), ("signed.psbt", SIGNED)], &[]);
    open_from_check(&mut run);
    // Done is the flow container's own button on the last card.
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    assert!(
        on_page(
            &run,
            faraday_device::Page::Checks(faraday_checks_area::Page::Check)
        ),
        "Done goes back to the Check page"
    );
}

/// Core's return with an input proprietary pair added: P3 (`tools/vectors/psbt/`).
const PROPRIETARY: &str =
    include_str!("../../../../../tools/vectors/psbt/signer-proprietary-added.psbt");

/// Invariant: Change on a card the default closed, in Your choices' sheet on the small panel, opens that card again with its list, the Result put away; picking the file again checks the pair again (SIGNER-CHECK §3 "Which is which").
/// Regression: Change on a closed card left the Result standing, or the card opened with nothing to pick.
/// Owner: app
#[test]
fn change_opens_the_card_again_and_a_pick_checks_again() {
    let mut run = with_files(SMALL, &[("sent.psbt", SENT), ("signed.psbt", SIGNED)], &[]);
    open_from_check(&mut run);
    assert!(shows(&run, EN.signer_only_signatures));
    // On the small panel Your choices is a sheet the bar's button opens.
    let flow = |p| {
        Press::App(AppPress::Device(faraday_device::Press::Signing(
            faraday_signing_area::Press::Signer(p),
        )))
    };
    run.touch(&flow(faraday_present::FlowPress::ChoicesOpen));
    run.touch(&flow(faraday_present::FlowPress::Open(
        faraday_decode::SignerStep::Sent,
    )));
    run.watch_text();
    assert!(
        !shows(&run, EN.signer_only_signatures),
        "the Result still stands: {:?}",
        run.texts()
    );
    let pick = move |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Signing(
                faraday_signing_area::Press::Signer(faraday_present::FlowPress::Own(
                    faraday_decode::SignerPress::Pick(faraday_decode::Slot::Sent, _)
                ))
            )))
        )
    };
    assert!(
        run.runtime.hits().iter().any(|h| pick(&h.press)),
        "the Sent card lists nothing to pick: {:?}",
        run.texts()
    );
    run.touch_where(pick);
    run.watch_text();
    assert!(
        shows(&run, EN.signer_only_signatures),
        "the pick did not check again: {:?}",
        run.texts()
    );
}

/// Whether the lines drawn, read in order, hold a line `template` makes whose values after the
/// first (where it is) are all numbers.
fn sized(texts: &[String], template: &str) -> bool {
    let all = texts.join(" ");
    let pieces: Vec<&str> = template.split("{}").collect();
    let Some(start) = all.find(pieces[1]) else {
        return false;
    };
    let mut rest = &all[start + pieces[1].len()..];
    for piece in &pieces[2..] {
        let end = if piece.is_empty() {
            rest.find(' ').unwrap_or(rest.len())
        } else {
            match rest.find(piece) {
                Some(end) => end,
                None => return false,
            }
        };
        if rest[..end].trim().parse::<u64>().is_err() {
            return false;
        }
        rest = &rest[end + piece.len()..];
    }
    true
}

/// Invariant: A Returned that adds a proprietary pair gives the P3 finding, naming the pair by its prefix's, subtype's and value's sizes, never its content (SIGNER-CHECK §6.6).
/// Regression: The proprietary pair was not found, or its finding named no sizes.
/// Owner: app
#[test]
fn a_proprietary_pair_added_is_found_with_its_sizes() {
    let mut run = with_files(
        SMALL,
        &[("sent.psbt", SENT), ("proprietary.psbt", PROPRIETARY)],
        &[],
    );
    open_from_check(&mut run);
    let mut found = false;
    for _ in 0..40 {
        if sized(&run.texts(), EN.signer_p_proprietary_added) {
            found = true;
            break;
        }
        run.input(faraday_port::event::Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 300 },
            dx: 0,
            dy: 40,
        });
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
    }
    assert!(found, "no P3 with its sizes: {:?}", run.texts());
}

/// Invariant: The words of the key Load the seed names load it and bring the person back to the Result, made again with that key: "Nonces recomputed" counts its signature, none reproduced, the S6 finding for that input and key is drawn, the verdict no longer reads "Only signatures were added", and the key's row is gone (SIGNER-CHECK §12 "The same pass").
/// Regression: The key loaded left the person on Add a key, or the Result was not made again and still asked for the seed, or it was made again without S6 and still called the pair clean.
/// Owner: app
#[test]
fn the_seed_that_makes_the_fingerprint_loads_and_the_result_counts_its_nonce() {
    let mut run = at_the_seed_step();
    for c in super::SEED_WORDS.chars() {
        run.input(faraday_port::event::Input::Key(
            faraday_port::event::Key::Char(c),
        ));
    }
    run.rest();
    run.touch_where(|p| p.kind() == "faraday-add-key.Add");
    run.watch_text();
    assert!(
        on_page(&run, SIGNER_PAGE),
        "the key loaded goes back to the Result"
    );
    let counted = filled(EN.signer_nonces_of, &["0", "1"]);
    assert!(
        scrolled_to(&mut run, 40, |t| t == counted),
        "the Result is not made again with the key: {:?}",
        run.texts()
    );
    // The line wraps over several drawn runs, so it is read as the lines in order.
    let s6 = filled(EN.signer_s_not_reproduced, &["Input 0", "73c5da0a"]);
    for _ in 0..40 {
        if run.texts().join(" ").contains(&s6) {
            break;
        }
        run.input(faraday_port::event::Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 300 },
            dx: 0,
            dy: 20,
        });
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
    }
    assert!(
        run.texts().join(" ").contains(&s6),
        "the Result made again does not carry S6: {:?}",
        run.texts()
    );
    assert!(
        !shows(&run, EN.signer_only_signatures),
        "the verdict still reads clean: {:?}",
        run.texts()
    );
    assert!(
        !run.draws_where(|p| *p == signer(faraday_decode::SignerPress::LoadSeed(ABANDON_FP))),
        "the key's row is still drawn"
    );
}

/// Invariant: A key only the fee bump names, not among the loaded seeds, is offered as Load {fp}; pressing it opens Add a key with no fingerprint to match, and the key's words bring the person back to the Result, where the row is gone (SIGNER-CHECK §12, COMPARE §3.4 U2).
/// Regression: Load {fp} opened Add a key as the seed step (demanding a fingerprint match), or its Add left the person off the Result, or the row stayed drawn after the key loaded.
/// Owner: app
#[test]
fn load_a_key_the_fee_bump_names_adds_it_and_returns_to_the_result() {
    let mut run = on_testnet(with_files(
        SMALL,
        &[
            ("original.psbt", BUMP_ORIGINAL),
            ("replacement.psbt", BUMP_REPLACEMENT),
        ],
        &[],
    ));
    open_from_check(&mut run);
    // Two unsigned transactions: no default pair, so each card is chosen by its row, the first
    // listed on each.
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
    let load = signer(faraday_decode::SignerPress::LoadKey(ABANDON_FP));
    for _ in 0..40 {
        if run.draws_where(|p| *p == load) {
            break;
        }
        run.input(faraday_port::event::Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 300 },
            dx: 0,
            dy: 40,
        });
        for _ in 0..4 {
            run.fixtures.advance(100);
            run.settle();
        }
    }
    assert!(
        run.draws_where(|p| *p == load),
        "the Result offers no Load {{fp}}: {:?}",
        run.texts()
    );
    run.touch(&load);
    run.watch_text();
    assert!(on_page(&run, ENTRY_PAGE), "Load {{fp}} opens Add a key");
    assert!(
        !shows(&run, &filled(EN.signer_seed_of, &["73c5da0a"])),
        "Load {{fp}} opened the seed step, which matches a fingerprint: {:?}",
        run.texts()
    );
    for c in super::SEED_WORDS.chars() {
        run.input(faraday_port::event::Input::Key(
            faraday_port::event::Key::Char(c),
        ));
    }
    run.rest();
    run.touch_where(|p| p.kind() == "faraday-add-key.Add");
    run.watch_text();
    assert!(
        on_page(&run, SIGNER_PAGE),
        "the key loaded goes back to the Result: {:?}",
        run.texts()
    );
    for _ in 0..40 {
        if !run.draws_where(|p| *p == load) {
            break;
        }
        run.input(faraday_port::event::Input::Wheel {
            at: faraday_port::values::Point { x: 240, y: 300 },
            dx: 0,
            dy: 40,
        });
        run.settle();
    }
    assert!(
        !run.draws_where(|p| *p == load),
        "the key's row is still drawn"
    );
}
