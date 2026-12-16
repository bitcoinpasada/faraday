//! Generate with dice on Make a new vault in Faraday Demo, whose computer rolls the dice too
//! (`docs/DEMO.md` §5.2, §14; `main`'s `roller_offered`).

use faraday_randomness::{Act, Pad, PerClick};
use faraday_strings::EN;
use faraday_vault_list::{CreatePress, Press as List};

use super::Run;
use crate::Press;

fn create(p: CreatePress) -> Press {
    Press::Vaults(faraday_vaults::Press::List(List::Flow(
        faraday_present::FlowPress::Own(p),
    )))
}

/// Invariant: In Faraday Demo's Practice the computer rolls the dice of Generate with dice: five a click make a word, and Use fills the public passphrase in place of it, whose strength is not said.
/// Regression: The Demo offered no roller on Make a new vault, or put the rolled words in a vault of the public passphrase.
/// Owner: app
#[test]
fn the_computers_dice_make_a_word_and_the_public_passphrase_stands_in() {
    let mut fixtures = faraday_fixture_adapters::Fixtures::demo(std::path::Path::new(""));
    fixtures.display_of(1024, 600, 170);
    fixtures.randomness([7; 32]);
    let mut run = Run::start_fixtures(fixtures);
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Vaults(faraday_kernel::vaults::Page::Vaults),
    )));
    run.rest();
    let press = |run: &mut Run, p: Press| {
        // The wheel turned over the card, which Your choices stands beside, and on until the
        // control stands clear of the page's foot.
        let wheel = |run: &mut Run| {
            run.input(faraday_port::event::Input::Wheel {
                at: faraday_port::values::Point { x: 300, y: 320 },
                dx: 0,
                dy: 60,
            });
            run.rest();
        };
        let drawn = run.draws_where(&|q| *q == p);
        for _ in 0..40 {
            if run.draws_where(&|q| *q == p) {
                break;
            }
            wheel(run);
        }
        if !drawn {
            wheel(run);
        }
        run.touch_where(&|q| *q == p);
        run.rest();
    };
    press(
        &mut run,
        Press::Vaults(faraday_vaults::Press::List(List::Create)),
    );
    press(&mut run, create(CreatePress::Dice(0)));
    let use_words = create(CreatePress::Pad(Pad::Use));
    for act in [Act::Per(PerClick::Five), Act::Roll] {
        press(&mut run, create(CreatePress::Pad(Pad::Roller(act))));
    }
    for _ in 0..20 {
        run.rest();
    }
    assert!(
        !run.texts_now().iter().any(|t| t == EN.vault_no_word_yet),
        "a word is rolled: {:?}",
        run.texts_now()
    );
    press(&mut run, use_words);
    let texts = run.texts_now();
    assert!(
        !texts
            .iter()
            .any(|t| t.contains("bits from dice") || t == EN.vault_no_passphrase),
        "the public passphrase: {texts:?}"
    );
}
