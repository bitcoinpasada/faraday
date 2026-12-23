//! A wallet's card in Faraday Demo: a sample loaded, its card's What you can do drawn and pressed;
//! a cosigner's holder named on the chart of a wallet from a vault, and the vault keeping it; a
//! recovery wallet's spend paths, and I moved every coin kept by the vault (`docs/BACKUP-FLOW.md`
//! §18.4).

use faraday_fixture_adapters::Scripted;
use faraday_port::event::{Input, Key};

use super::Run;
use crate::Press;

impl Run {
    /// Half a second of frames after the last input.
    pub(super) fn rest(&mut self) {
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
    pub(super) fn texts_now(&mut self) -> Vec<String> {
        self.runtime.record_ink(true);
        self.rest();
        faraday_app_test::ink_texts(self.runtime.seen().ink)
    }

    pub(super) fn typed(&mut self, text: &str) {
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

/// The Savings vault (test key 1, the Savings wallet and a plan kept for it) opened in the Demo,
/// all its Load sheet offers loaded, and the Savings card open from Wallets start: its first key
/// is held here, the other two are a cosigner's.
fn savings_from_a_vault() -> Run {
    from_a_vault(faraday_testkit::savings_vault().unwrap_or_default())
}

/// The vault `file` (under the test passphrase) opened in the Demo, all its Load sheet offers
/// loaded, and its one wallet's card open from Wallets start.
fn from_a_vault(file: Vec<u8>) -> Run {
    let mut run = Run::with_a_vault(file);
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
    // A vault of one wallet and its seeds loads them with nothing asked.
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

/// The texts the page draws from where it stands to its foot, the wheel turned a step at a time,
/// and whether a control whose press `is` was drawn on the way; the page is then wheeled back to
/// its head.
fn through(run: &mut Run, is: &dyn Fn(&Press) -> bool) -> (Vec<String>, bool) {
    let mut texts = Vec::new();
    let mut drawn = false;
    for _ in 0..16 {
        texts.extend(run.texts_now());
        drawn |= run.draws_where(is);
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 600, y: 320 },
            dx: 0,
            dy: 40,
        });
    }
    texts.extend(run.texts_now());
    drawn |= run.draws_where(is);
    // Back to the page's head, where a press wheels down to what it wants.
    for _ in 0..16 {
        run.input(Input::Wheel {
            at: faraday_port::values::Point { x: 600, y: 320 },
            dx: 0,
            dy: -40,
        });
    }
    run.rest();
    (texts, drawn)
}

/// The card's I moved every coin, drawn whatever it reads.
fn moved(p: &Press) -> bool {
    wallets(|w| matches!(w, faraday_wallets::Press::Moved(_)))(p)
}

/// Invariant: In Faraday Demo, a wallet whose recovery path waits 52 560 blocks states each spend path and Move each coin within about 328 days on its card; with a vault open that keeps its plan, I moved every coin says "Coins moved today" and Coins last moved then reads today, with where the wait ends.
/// Regression: The card had no Spend paths group, so a person with a timelocked recovery path was never told to move coins before the heir's keys could spend them, nor could they date it.
/// Owner: app
#[test]
fn a_recovery_wallets_card_states_its_paths_and_keeps_coins_moved() {
    use faraday_strings::EN;
    let mut run = from_a_vault(faraday_testkit::inheritance_vault().unwrap_or_default());
    let (texts, offered) = through(&mut run, &moved);
    let key = |n: &str| faraday_strings::fill(EN.wallet_paths_key, &[n]);
    for want in [
        EN.wallet_paths_heading.to_string(),
        key("1"),
        EN.wallet_paths_any_time.to_string(),
        key("2"),
        faraday_strings::fill(EN.wallet_paths_blocks, &["52 560", "365"]),
        EN.wallet_paths_move_within.to_string(),
        faraday_strings::fill(EN.wallet_paths_within_about, &["328"]),
        EN.wallet_coins_i_moved.to_string(),
    ] {
        assert!(texts.contains(&want), "{want} is drawn: {texts:?}");
    }
    assert!(offered, "I moved every coin is drawn");
    assert!(
        !texts.iter().any(|t| t == EN.wallet_coins_last_moved),
        "no date is kept yet"
    );
    run.touch_where(&moved);
    let texts = run.texts_now();
    assert!(
        texts.iter().any(|t| t == EN.chart_edit_moved),
        "the vault kept it: {texts:?}"
    );
    let (texts, _) = through(&mut run, &moved);
    assert!(
        texts.iter().any(|t| t == EN.wallet_coins_last_moved)
            && texts.iter().any(
                |t| *t == faraday_strings::fill(EN.wallet_coins_moved_about, &["today", "365"])
            ),
        "Coins last moved reads today: {texts:?}"
    );
}

/// Invariant: In Faraday Demo, only a wallet with a relative wait states spend paths on its card: one with no wait has no Spend paths group.
/// Regression: The group is drawn for every wallet, so a multisig with no recovery path is told of a wait.
/// Owner: app
#[test]
fn only_a_wallet_with_a_wait_states_spend_paths() {
    use faraday_strings::EN;
    use faraday_strip::{Menu, Pick, Press as Strip};
    // Tall enough that the samples sheet shows every row.
    let mut run = Run::start_at(1024, 3000, 96);
    run.touch(&super::strip(Strip::Menu(Menu::Samples)));
    // The Savings sample (a 2-of-3 with no wait) and the Inheritance one (52 560 blocks).
    for i in [0, 8] {
        run.touch(&super::strip(Strip::Tick(Pick::Wallet(i))));
        run.rest();
    }
    run.touch(&super::strip(Strip::Load));
    run.rest();
    let to_wallets = Press::App(faraday_online::Press::Open(faraday_online::Page::Device(
        faraday_device::Page::Wallets(faraday_wallets_area::Page::WalletsStart),
    )));
    run.touch_where(&|p| *p == to_wallets);
    run.rest();
    let cards: Vec<Press> = run
        .runtime
        .hits()
        .iter()
        .filter(|h| wallets(|w| matches!(w, faraday_wallets::Press::Open(_)))(&h.press))
        .map(|h| h.press.clone())
        .collect();
    assert_eq!(cards.len(), 2, "both wallets are listed");
    let mut stated = 0;
    for card in cards {
        run.touch_where(&|p| *p == to_wallets);
        run.rest();
        run.touch(&card);
        run.rest();
        let (texts, _) = through(&mut run, &moved);
        stated += usize::from(texts.iter().any(|t| t == EN.wallet_paths_heading));
    }
    assert_eq!(stated, 1, "the recovery wallet's card alone");
}
