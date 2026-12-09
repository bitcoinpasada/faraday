//! A wallet's card in Faraday Demo: a sample loaded, its card's What you can do drawn and pressed;
//! a cosigner's holder named on the chart of a wallet from a vault, and the vault keeping it.

use faraday_fixture_adapters::Scripted;
use faraday_port::event::{Input, Key};

use super::{Run, contents, strip};
use crate::Press;

impl Run {
    /// Half a second of frames after the last input.
    fn rest(&mut self) {
        for _ in 0..5 {
            self.fixtures.advance(100);
            self.settle();
        }
    }

    /// The lines of text the frame draws now.
    #[expect(
        clippy::disallowed_methods,
        reason = "the product test reads the text the page drew"
    )]
    fn texts_now(&mut self) -> Vec<String> {
        self.runtime.record_ink(true);
        self.rest();
        faraday_app_test::ink_texts(self.runtime.seen().ink)
    }

    fn typed(&mut self, text: &str) {
        self.fixtures
            .input(&[Scripted::Text(faraday_text::Text::of(text))]);
        self.rest();
    }

    /// `text` typed key by key, as a keyboard types it.
    fn keys(&mut self, text: &str) {
        for c in text.chars() {
            self.input(Input::Key(Key::Char(c)));
        }
        self.rest();
    }
}

/// The page wheeled to its foot.
fn to_the_foot(run: &mut Run) {
    for _ in 0..12 {
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 1000, y: 320 },
            dx: 0,
            dy: 40,
        });
    }
    run.rest();
}

/// A press of the wallets feature that `is`.
fn wallets(is: impl Fn(&faraday_wallets::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Wallets(w)
            ))) if is(w)
        )
    }
}

/// The wallet and the act of a press of the card's What you can do.
fn act_of(p: &Press) -> Option<(faraday_kernel::WalletId, faraday_wallets::Act)> {
    match p {
        Press::App(faraday_online::Press::Device(faraday_device::Press::Wallets(
            faraday_wallets_area::Press::Wallets(faraday_wallets::Press::Act { wallet, act }),
        ))) => Some((*wallet, *act)),
        _ => None,
    }
}

/// Invariant: In Faraday Demo the card of a sample wallet loaded draws What you can do, and its Remove from session takes that wallet out of the session: nothing drawn is for it after.
/// Regression: The Demo's route dropped the card's presses, so its What you can do was drawn and did nothing.
/// Owner: app
#[test]
fn a_sample_wallets_card_removes_it_in_the_demo() {
    let mut run = Run::start_at(1366, 768, 160);
    run.touch(&strip(faraday_strip::Press::Menu(
        faraday_strip::Menu::Samples,
    )));
    run.touch(&strip(faraday_strip::Press::Load));
    let on_card = |run: &Run| run.runtime.hits().iter().find_map(|h| act_of(&h.press));
    if on_card(&run).is_none() {
        run.touch_where(&|p: &Press| {
            matches!(
                p,
                Press::App(faraday_online::Press::Device(
                    faraday_device::Press::Wallets(faraday_wallets_area::Press::Wallets(
                        faraday_wallets::Press::Open(_)
                    ))
                ))
            )
        });
    }
    let (wallet, _) = on_card(&run).expect("the card draws What you can do");
    to_the_foot(&mut run);
    let texts = run.texts_now();
    assert!(
        texts
            .iter()
            .any(|t| t == faraday_strings::EN.wallets_remove_from_session),
        "Remove from session is drawn above the strip: {texts:?}"
    );
    run.touch_where(&|p: &Press| act_of(p) == Some((wallet, faraday_wallets::Act::Remove)));
    run.rest();
    let for_it = |p: &Press| {
        matches!(
            p,
            Press::App(faraday_online::Press::Device(faraday_device::Press::Wallets(
                faraday_wallets_area::Press::Wallets(
                    faraday_wallets::Press::Act { wallet: w, .. } | faraday_wallets::Press::Open(w)
                )
            ))) if *w == wallet
        )
    };
    let texts = run.texts_now();
    assert!(
        !run.runtime.hits().iter().any(|h| for_it(&h.press)),
        "the wallet is gone: {texts:?}"
    );
}

/// The Savings vault (test key 1, the Savings wallet and a plan kept for it) opened in the Demo,
/// all its Load sheet offers loaded, and the Savings card open from Wallets start: its first key
/// is held here, the other two are a cosigner's.
fn savings_from_a_vault() -> Run {
    let mut run = Run::with_a_vault(faraday_testkit::savings_vault().unwrap_or_default());
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Vaults(faraday_kernel::vaults::Page::Vaults),
    )));
    run.touch_where(&|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::List(
                faraday_vault_list::Press::Open(_)
            ))
        )
    });
    run.typed("test vault");
    run.touch_where(&|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    // Load ticked, with every record the sheet ticks at first.
    run.touch_where(&contents(|c| {
        matches!(c, faraday_vault_contents::Press::LoadTicked)
    }));
    run.rest();
    run.touch_where(&|p| {
        *p == Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
            faraday_device::Page::Wallets(faraday_wallets_area::Page::WalletsStart),
        )))
    });
    run.rest();
    run.touch_where(&wallets(|w| matches!(w, faraday_wallets::Press::Open(_))));
    run.rest();
    run
}

fn holder(p: &Press) -> bool {
    wallets(|w| {
        matches!(
            w,
            faraday_wallets::Press::Chart {
                field: faraday_wallets::Field::Holder(_),
                ..
            }
        )
    })(p)
}

/// Invariant: In Faraday Demo, with a vault open that keeps the wallet's plan, Name its holder is on each cosigner's key and not on the key held here; its sheet's Escape and Cancel keep nothing, and Save keeps the name in the vault: the sheet opened again on that key shows it.
/// Regression: Save closed the sheet as if the name were kept and kept it nowhere, or Name its holder was offered on a key held here.
/// Owner: app
#[test]
fn name_its_holder_on_a_cosigners_key_is_kept_by_the_vault() {
    let mut run = savings_from_a_vault();
    // The chart is under the card: wheeled to.
    for _ in 0..20 {
        if run.draws_where(&holder) {
            break;
        }
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 600, y: 320 },
            dx: 0,
            dy: 40,
        });
        run.rest();
    }
    // Up off the strip at the window's foot.
    to_the_foot(&mut run);
    let holders = run
        .runtime
        .hits()
        .iter()
        .filter(|h| holder(&h.press))
        .count();
    // Of Savings' three keys, test key 1 is held here: it has none.
    assert_eq!(holders, 2, "the two cosigners' keys");
    let save = wallets(|w| matches!(w, faraday_wallets::Press::ChartSave));
    let cancel = wallets(|w| matches!(w, faraday_wallets::Press::ChartCancel));
    for escape in [true, false] {
        run.touch_where(&holder);
        run.rest();
        assert!(run.draws_where(&save), "the chart's sheet is up");
        run.keys("Bob");
        if escape {
            run.input(Input::Key(Key::Escape));
        } else {
            run.touch_where(&cancel);
        }
        run.rest();
        assert!(!run.draws_where(&save), "the sheet is put away");
    }
    run.touch_where(&holder);
    run.rest();
    assert!(
        !run.texts_now().iter().any(|t| t == "Bob"),
        "nothing was kept"
    );
    run.keys("Ada");
    run.touch_where(&save);
    run.rest();
    assert!(!run.draws_where(&save), "Save puts the sheet away");
    run.touch_where(&holder);
    run.rest();
    let texts = run.texts_now();
    assert!(
        texts.iter().any(|t| t == "Ada"),
        "the vault kept the name: {texts:?}"
    );
}
