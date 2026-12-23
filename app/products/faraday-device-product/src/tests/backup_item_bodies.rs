//! What Back up's copy item leaves in the plan a vault keeps (the words alone, the date a copy
//! was checked), read out of the vault the lock sealed; and Show the descriptor's body. By drawn
//! presses and the fixture's camera.
//!
//! Each walk makes a wallet by its presses, so it takes over a second.

#![cfg(test)]

use faraday_backup::Press as B;
use faraday_backup::board::{BoardPress, Chip, Ready, Thing, Verb, Zone};
use faraday_plan::Item;
use faraday_port::event::{Input, Key};
use faraday_strings::EN;

use super::backup_copy_scan::{hex, scan_reads};
use super::backup_flow_way_in::lock_now;
use super::backup_kef_paper::{board, own, press};
use super::backup_key_sticks::vaults_kept;
use super::backup_vault_save::at_the_plan_from;
use super::coins_moved::{on_testnet_at, the_card_from_the_vault};
use super::electrum_copy::{backs_up, seek};
use super::{
    AppPress, ORDINARY, Page, Press, Run, back_up_continue, back_ups_plan_on, has, settings_page,
    with_a_vault_given,
};

const WIDE: (u16, u16, u16) = (1366, 768, 96);

/// A 12-word seed that is not the tests', as a CompactSeedQR.
const ANOTHERS: &str = "e5600610f324f1fefab75c44ca71f7a5";

/// An empty vault open, a camera listed, a wallet made on a typed key, and Back up's plan of paper
/// and a vault, `plan` pressed on its board; then the checklist, on the copy item with the
/// seed's words typed back.
fn words_typed_back(run: Run, plan: &[BoardPress]) -> Run {
    let mut run = at_the_plan_from(run);
    run.watch_text();
    for p in [
        BoardPress::Plan(Ready::PaperAndVault),
        BoardPress::Customize,
    ]
    .iter()
    .chain(plan)
    {
        press(&mut run, &board(*p));
    }
    press(&mut run, &back_up_continue());
    press(&mut run, &own(B::Open(Item::Templates)));
    // Print them; then Check my copy.
    press(&mut run, &back_up_continue());
    press(&mut run, &back_up_continue());
    run.typed(ORDINARY);
    run.input(Input::Key(Key::Enter));
    run.rest();
    run
}

fn with_an_empty_vault() -> Run {
    let vault = faraday_testkit::empty_vault("Home", 0x31).expect("a vault");
    with_a_vault_given(vault, WIDE, Some([7; 32]))
}

/// The lines of the plan kept in the one vault a lock pressed on `run` seals.
fn the_plan_sealed(run: &mut Run) -> Vec<String> {
    lock_now(run);
    let vaults = vaults_kept(run);
    assert_eq!(vaults.len(), 1, "one vault is kept");
    let mut plans = vaults[0].iter().filter_map(|l| l.strip_prefix("plan "));
    let plan = plans.next().expect("the vault keeps the plan");
    assert!(plans.next().is_none(), "one plan");
    plan.split("; ").map(String::from).collect()
}

/// Invariant: Keep the words only, pressed after three scans of a SeedQR copy that did not match, ends the copy item, and the plan in the vault that Save into then writes keeps the words at that place, with the grid begun there marked drawn in part and no whole SeedQR.
/// Regression: The plan's edit stood on the page alone, so the vault's plan went on naming a SeedQR that was never drawn whole, or nothing said a part of the seed was still on that paper.
/// Owner: app
#[test]
fn keep_the_words_only_is_what_the_vaults_plan_says() {
    let mut run = with_an_empty_vault();
    run.fixtures.camera(&["Camera"]);
    run.settle();
    let mut run = words_typed_back(run, &[BoardPress::Form(Zone::Paper(0), Thing::Seed(0), 1)]);
    for _ in 0..3 {
        scan_reads(&mut run, &hex(ANOTHERS));
        assert!(run.shows_text(EN.read_another_seed), "{:?}", run.texts());
    }
    press(&mut run, &own(B::CopyKeepWords));
    assert!(!has(&run, &own(B::CopyScan)), "no scan is asked");
    // On to the vault's item, and Save into.
    let vault = own(B::Open(Item::Vault(0)));
    if has(&run, &vault) {
        press(&mut run, &vault);
    } else {
        press(&mut run, &back_up_continue());
    }
    press(&mut run, &back_up_continue());
    let plan = the_plan_sealed(&mut run);
    let paper: Vec<_> = plan
        .iter()
        .filter(|l| l.starts_with("spot place0 "))
        .collect();
    assert_eq!(paper.len(), 1, "{plan:?}");
    let words = faraday_plan::what_code(faraday_plan::What::words(0));
    let seedqr = faraday_plan::what_code(faraday_plan::What::seed_qr(0));
    let holds = |code: &str| paper[0].split(' ').any(|w| w == code);
    assert!(holds(&words) && !holds(&seedqr), "{plan:?}");
    assert!(plan.iter().any(|l| l == "part 0 0"), "{plan:?}");
}

/// Invariant: Where a vault keeps the wallet's plan, the copy whose words were typed back is dated in that plan: at once where the plan keeps the words at one place; where it keeps them at two, only once Which copy was this? is answered, at the place named and no other.
/// Regression: The answer was kept with the backup's marks alone, so the Backups list never said when that copy was last checked; or the first place was dated whichever copy was named.
/// Owner: app
#[test]
fn a_copy_checked_is_dated_in_the_vaults_plan_at_its_place() {
    let two = [
        BoardPress::Customize,
        BoardPress::Menu(Chip::Placed(Zone::Paper(0), Thing::Seed(0))),
        BoardPress::MenuVerb(Verb::Copy),
        BoardPress::MenuTo(Zone::Paper(1)),
    ];
    for (edits, place) in [(&two[..0], 0), (&two[..], 1)] {
        let vault = faraday_testkit::shares_plan_vault().expect("a vault with a plan");
        let run = with_a_vault_given(vault, WIDE, None);
        let mut run = with_the_time_set(on_testnet_at(run, Some([7; 32]), WIDE));
        the_card_from_the_vault(&mut run);
        run.wheel_until(&backs_up, 40);
        run.touch_where(backs_up);
        run.rest();
        for p in edits {
            press(&mut run, &board(*p));
        }
        press(&mut run, &back_up_continue());
        press(&mut run, &own(B::Open(Item::Templates)));
        press(&mut run, &back_up_continue());
        press(&mut run, &back_up_continue());
        run.typed(faraday_testkit::test_seeds()[0].words);
        run.input(Input::Key(Key::Enter));
        run.rest();
        let which = own(B::CopyWhich(place));
        let asked = seek(&mut run, &|p| *p == which);
        assert_eq!(asked, place == 1, "{:?}", run.texts());
        if place == 1 {
            press(&mut run, &which);
        }
        let plan = the_plan_sealed(&mut run);
        let dated: Vec<_> = plan.iter().filter(|l| l.starts_with("checked ")).collect();
        let words = faraday_plan::what_code(faraday_plan::What::words(0));
        let at = format!("checked place{place} {} 20", words.as_str());
        assert_eq!(dated.len(), 1, "{plan:?}");
        assert!(dated[0].starts_with(&at), "{plan:?}");
    }
}

/// `run` with the time checked on Settings' Set the time, as a date needs.
fn with_the_time_set(mut run: Run) -> Run {
    use faraday_settings::Press as S;
    run.touch(&Press::App(AppPress::Open(Page::Settings(
        faraday_settings::Page::Settings,
    ))));
    run.rest();
    assert_eq!(run.page(), settings_page());
    press(&mut run, &Press::Settings(S::OpenSetTime));
    press(&mut run, &Press::Settings(S::ZoneList(true)));
    run.touch_where(|p| matches!(p, Press::Settings(S::Zone(_))));
    run.touch(&Press::Settings(S::Keep));
    run.rest();
    run
}

/// Invariant: Show the descriptor's item draws the wallet's descriptor row; its press opens the wallet's code on the code sheet and the item reads Shown.
/// Regression: The item opened to its title alone, with no way to show the code and so no way to be done.
/// Owner: app
#[test]
fn show_the_descriptor_opens_the_wallets_code() {
    let mut run = back_ups_plan_on(Run::start_at(1366, 768, 96));
    for p in [BoardPress::Software] {
        let p = board(p);
        assert!(seek(&mut run, &|q| *q == p), "{:?}", run.texts());
        run.touch(&p);
        run.rest();
    }
    press(&mut run, &back_up_continue());
    press(&mut run, &own(B::Open(Item::Templates)));
    press(&mut run, &back_up_continue());
    press(&mut run, &back_up_continue());
    run.typed(ORDINARY);
    run.input(Input::Key(Key::Enter));
    run.rest();
    // Each item in turn is passed by Continue until Show the descriptor's.
    let show = own(B::ShowDescriptor);
    for _ in 0..4 {
        if has(&run, &show) {
            break;
        }
        press(&mut run, &back_up_continue());
    }
    assert!(run.shows_text(EN.backup_not_shown), "{:?}", run.texts());
    press(&mut run, &show);
    let sheet = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Scan(_)))
        )
    };
    assert!(run.draws_where(sheet), "the code sheet: {:?}", run.texts());
    run.input(Input::Back);
    run.rest();
    assert!(
        run.shows_text(EN.backup_shown) && !run.shows_text(EN.backup_not_shown),
        "the item reads Shown: {:?}",
        run.texts()
    );
}
