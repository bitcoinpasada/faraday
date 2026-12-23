//! New key for Make a new wallet's single key backed up as codex32 shares, and the codex32
//! worksheet's identifier, as a person meets them on the device: the slot's Start offers the
//! ways of adding a key already held beside Make codex32 shares, and one of them fills the slot;
//! New key from Tools holding entries asks before the slot takes it over; and the Identifier card
//! names the set of the strings typed into Add a key, of the backup in progress or of an open
//! vault's record, that carries the identifier typed.

use faraday_codex_shares::Press as S;
use faraday_forms::Form;
use faraday_key_making::{Press as M, Way};
use faraday_keygen::{Press as P, Start};
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_present::Pressed as _;
use faraday_strings::EN;

use super::create_codex32::{on_keys, on_keys_from, sheet};
use super::{KeysPress, Run, create_press, has, open_keys_page};
use crate::{AppPress, Page, Press};

/// The wide display and the Pi's panel.
const SIZES: [(u16, u16, u16); 2] = [(1280, 800, 160), (480, 640, 286)];

/// A press on New key's page.
fn keygen(p: FlowPress<faraday_keygen::Step, P>) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Keys(
        KeysPress::KeyGen(p),
    )))
}

/// A choice on New key's Start card.
fn start(choice: Start) -> Press {
    keygen(FlowPress::Own(P::Start(choice.index())))
}

/// The Keys card's New key for the single key's slot.
fn new_key() -> Press {
    create_press(faraday_create::Press::KeyOnCard(0))
}

/// Whether `press` is drawn, scrolled to as a person scrolls to it.
fn offers(run: &mut Run, press: &Press) -> bool {
    run.scroll_to(press);
    has(run, press)
}

fn tap(run: &mut Run, press: &Press) {
    run.scroll_to(press);
    assert!(
        has(run, press),
        "{} is not drawn on {:?}: {:?}",
        press.kind(),
        run.page(),
        run.texts()
    );
    run.touch(press);
    run.rest();
}

fn typing(run: &mut Run, text: &str) {
    for c in text.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
}

fn shows(run: &Run, want: &str) -> bool {
    run.texts().iter().any(|t| t.contains(want))
}

/// Home, where its destination is drawn.
fn home(run: &mut Run) {
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    if has(run, &home) {
        run.touch(&home);
        run.rest();
    }
}

/// Make codex32 shares from Tools' New key, on the Identifier card with `id` typed.
fn identifier_typed(run: &mut Run, id: &str) {
    open_keys_page(run, faraday_kernel::Tool::NewKey);
    tap(run, &start(Start::Make(Form::Codex32)));
    assert!(has(run, &sheet(S::Next)), "the codex32 cards are up");
    tap(run, &sheet(S::Next));
    typing(run, id);
}

/// Whether the worksheet stands on its Identifier card: Continue, where it is drawn, pressed,
/// the Entropy card's ways are not drawn.
fn still_on_identifier(run: &mut Run) -> bool {
    if offers(run, &sheet(S::Next)) {
        tap(run, &sheet(S::Next));
    }
    !has(run, &sheet(S::Way(0)))
}

/// Invariant: New key for Make a new wallet's single key backed up as codex32 shares offers on its Start, beside Make codex32 shares and with no BIP-39 words to make, the ways of adding a key already held; Type the words opens Add a key's words form for the slot, and the words typed and added fill the slot: Make a new wallet's page is up again and goes on to its Check. At a wide window and on the Pi's panel.
/// Regression: The slot's Start offered Make codex32 shares alone, so a key the person already held could not fill a codex32-backed wallet's slot from New key as `main` let it (`held_offered`); or a held way opened a bare Add a key that forgot the slot.
/// Owner: app
#[test]
fn a_codex32_slots_start_takes_a_key_you_have_for_the_slot() {
    for size in SIZES {
        let mut run = on_keys(size);
        tap(&mut run, &new_key());
        assert!(has(&run, &sheet(S::Next)), "the codex32 cards are up");
        run.input(Input::Back);
        run.rest();
        assert!(!has(&run, &sheet(S::Next)), "New key's Start at {size:?}");
        assert!(offers(&mut run, &start(Start::Make(Form::Codex32))));
        assert!(
            !offers(&mut run, &start(Start::Make(Form::Words))),
            "no other way of making the key"
        );
        assert!(
            offers(&mut run, &start(Start::Scan)),
            "Scan a SeedQR at {size:?}"
        );
        let words = start(Start::Type(Form::Words));
        assert!(offers(&mut run, &words), "Type the words at {size:?}");
        tap(&mut run, &words);
        typing(&mut run, super::ORDINARY);
        run.touch_where(|p| p.kind() == "faraday-add-key.Add");
        run.rest();
        let create = faraday_create::ANCHORS[0];
        assert_eq!(
            run.page(),
            (create.scope, create.n),
            "Make a new wallet is up again at {size:?}: {:?}",
            run.texts()
        );
        let descriptor = create_press(faraday_create::Press::Descriptor);
        assert!(
            offers(&mut run, &descriptor),
            "the wallet is made, on its Check at {size:?}: {:?}",
            run.texts()
        );
    }
}

/// Invariant: Back from Add a key, opened by Type the words on New key's Start for a codex32-backed wallet's slot, shows that Start again, still the slot's: no BIP-39 words to make, and Make codex32 shares there opens the cards for the slot, whose Cancel is back on the wallet. At a wide window and on the Pi's panel.
/// Regression: Back from Add a key left the slot behind, on a New key that made any key for the session or on a bare page, so the wallet still asked for its key.
/// Owner: app
#[test]
fn back_from_add_a_key_for_a_slot_is_the_slots_start() {
    for size in SIZES {
        let mut run = on_keys(size);
        tap(&mut run, &new_key());
        run.input(Input::Back);
        run.rest();
        tap(&mut run, &start(Start::Type(Form::Words)));
        assert!(
            !has(&run, &start(Start::Type(Form::Words))),
            "Add a key is up at {size:?}"
        );
        run.input(Input::Back);
        run.rest();
        assert!(
            !offers(&mut run, &start(Start::Make(Form::Words))),
            "still the slot's Start at {size:?}"
        );
        tap(&mut run, &start(Start::Make(Form::Codex32)));
        tap(&mut run, &sheet(S::Cancel));
        let create = faraday_create::ANCHORS[0];
        assert_eq!(
            run.page(),
            (create.scope, create.n),
            "the wallet at {size:?}"
        );
    }
}

/// Invariant: New key's Start for Make a new wallet's single key offers Krux code, which opens Add a key's Krux code form; the key of the code scanned there fills the slot, as words typed there do.
/// Regression: The form forgot what Add a key was begun for, so the code's key was loaded and Make a new wallet still asked for one; or the row opened a form with no way to a code (main 30d954098).
/// Owner: app
#[test]
fn a_slots_start_takes_the_key_of_a_krux_code() {
    let mut run = on_keys_from(Run::start_cameras(480, 640, 286, &["Camera"]));
    tap(&mut run, &new_key());
    run.input(Input::Back);
    run.rest();
    let krux = start(Start::Type(Form::Krux));
    assert!(offers(&mut run, &krux), "Krux code");
    tap(&mut run, &krux);
    super::krux_sheet::scanned_on_the_form(&mut run);
    let descriptor = create_press(faraday_create::Press::Descriptor);
    assert!(
        offers(&mut run, &descriptor),
        "the wallet is made, on its Check: {:?}",
        run.texts()
    );
}

/// Invariant: New key's Scan a SeedQR for Make a new wallet's single key fills the slot with the key of the SeedQR read, once the seed sheet is answered.
/// Regression: The code read on New key's Scan was dropped with nothing said, so the person scanned again and again and the slot stayed empty (main's `keygen_scanned`).
/// Owner: app
#[test]
fn a_slots_scan_takes_the_key_of_a_seedqr() {
    let mut run = on_keys_from(Run::start_cameras(480, 640, 286, &["Camera"]));
    tap(&mut run, &new_key());
    run.input(Input::Back);
    run.rest();
    tap(&mut run, &start(Start::Scan));
    assert!(run.fixtures.camera_running(), "Scan a SeedQR");
    run.fixtures
        .camera_sees_qr(super::home_scan::SEEDQR.as_bytes());
    run.rest();
    run.touch_where(super::home_scan::seed_sheet(|s| {
        *s == faraday_seeds::Press::Plain
    }));
    run.rest();
    let descriptor = create_press(faraday_create::Press::Descriptor);
    assert!(
        offers(&mut run, &descriptor),
        "the wallet is made, on its Check: {:?}",
        run.texts()
    );
}

/// New key from Tools making BIP-39 words by coin flips, five flips typed in, then Make a new
/// wallet's Keys card for a single key backed up as codex32 shares, and its New key pressed.
fn slot_over_entries(size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_at(size.0, size.1, size.2);
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::NewKey);
    tap(&mut run, &start(Start::Make(Form::Words)));
    tap(&mut run, &keygen(FlowPress::Own(P::Making(M::Words(12)))));
    let coins = Way::Coins.index();
    tap(&mut run, &keygen(FlowPress::Own(P::Making(M::Way(coins)))));
    // Typed, as on a window with a keyboard; the small panel's pad takes the same keys.
    typing(&mut run, "10110");
    home(&mut run);
    let mut run = on_keys_from(run);
    tap(&mut run, &new_key());
    run
}

/// Invariant: Make a new wallet's New key for a codex32-backed single key, pressed while New key from Tools holds entries, asks first and opens nothing: Keep leaves New key from Tools with its five flips in; Discard drops them and opens the codex32 cards for the slot, whose New key offers the ways of a key already held. At a wide window and on the Pi's panel.
/// Regression: New key begun for the slot dropped a New key from Tools with entries in it without asking, so the person's flips were lost to a press on another page (`main`'s `keygen_reopen_asks`).
/// Owner: app
#[test]
fn the_slot_asks_before_new_key_from_tools_loses_its_entries() {
    let sure = keygen(FlowPress::CancelSure);
    let not = keygen(FlowPress::CancelNot);
    for size in SIZES {
        let mut run = slot_over_entries(size);
        assert!(has(&run, &sure), "the ask is up at {size:?}");
        assert!(!has(&run, &sheet(S::Next)), "no codex32 card yet");
        tap(&mut run, &not);
        assert!(!has(&run, &sure), "the ask is down");
        assert!(
            shows(&run, "5 of 128 flips"),
            "New key from Tools still holds its flips at {size:?}: {:?}",
            run.texts()
        );

        let mut run = slot_over_entries(size);
        tap(&mut run, &sure);
        assert!(
            has(&run, &sheet(S::Next)),
            "Discard opens the codex32 cards for the slot at {size:?}"
        );
        run.input(Input::Back);
        run.rest();
        assert!(
            offers(&mut run, &start(Start::Type(Form::Words))),
            "New key stands for the slot"
        );
    }
}

/// BIP 93's second vector's data characters: 26 of share A, then 26 of share C.
const CHARS: &str = "320zyxwvutsrqpnmlkjhgfedcaacdefghjklmnpqrstuvwxyz023";

/// Make codex32 shares from its Tools tile, a set `cash` whose first characters are typed.
fn worksheet_begun(mut run: Run, typed: &str) -> Run {
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::MakeCodex32);
    tap(&mut run, &sheet(S::Next));
    typing(&mut run, "cash");
    tap(&mut run, &sheet(S::Next));
    tap(&mut run, &sheet(S::Way(1)));
    tap(&mut run, &sheet(S::Next));
    typing(&mut run, typed);
    run
}

/// Whether the characters after `typed` finish the set, the last of them and none before it: only
/// where those before are still in, and nothing was typed beside them.
fn rest_finishes(run: &mut Run, typed: &str) -> bool {
    let (rest, last) = CHARS[typed.len()..].split_at(CHARS.len() - typed.len() - 1);
    let done = |run: &mut Run| {
        if offers(run, &sheet(S::Next)) {
            tap(run, &sheet(S::Next));
        }
        offers(run, &sheet(S::Tab(0)))
    };
    typing(run, rest);
    let early = done(run);
    typing(run, last);
    !early && done(run)
}

/// Invariant: Make a new wallet's New key for a codex32-backed single key, pressed while Make codex32 shares from Tools holds typed characters, asks first: Keep going leaves the worksheet, whose remaining characters finish the set; Discard opens the codex32 cards fresh for the slot, whose Cancel is back on the wallet. At a wide window and on the Pi's panel.
/// Regression: The slot's worksheet took the place of the one from Tools without asking, so the characters a person had worked out and typed were lost to a press on another page (`main`'s `keygen_holds_entries`).
/// Owner: app
#[test]
fn the_slot_asks_before_the_worksheet_from_tools_loses_its_characters() {
    let begun = &CHARS[..5];
    for size in SIZES {
        let over = || {
            let mut run = worksheet_begun(Run::start_at(size.0, size.1, size.2), begun);
            home(&mut run);
            let mut run = on_keys_from(run);
            tap(&mut run, &new_key());
            assert!(
                has(&run, &sheet(S::Discard)) && shows(&run, EN.flow_cancel_key_title),
                "the ask is up at {size:?}: {:?}",
                run.texts()
            );
            run
        };
        let mut run = over();
        tap(&mut run, &sheet(S::Keep));
        assert!(!has(&run, &sheet(S::Discard)), "the ask is down");
        assert!(rest_finishes(&mut run, begun), "nothing was lost");

        let mut run = over();
        tap(&mut run, &sheet(S::Discard));
        let split = sheet(S::Split(0));
        assert!(offers(&mut run, &split), "fresh cards at {size:?}");
        tap(&mut run, &sheet(S::Cancel));
        let create = faraday_create::ANCHORS[0];
        assert_eq!(run.page(), (create.scope, create.n), "the slot's cards");
    }
}

/// Invariant: With characters typed, Make codex32 shares' Cancel and Back from its first card ask before they go; over the ask Back is Keep going, a character typed changes nothing, and Discard leaves New key on its Start.
/// Regression: Cancel, or one Back too many, dropped a worksheet half filled from paper with nothing asked (`main`'s `flow_cancel`).
/// Owner: app
#[test]
fn the_worksheet_asks_before_cancel_or_back_loses_its_characters() {
    let begun = &CHARS[..5];
    let discard = sheet(S::Discard);
    let mut run = worksheet_begun(Run::start_at(480, 640, 286), begun);
    tap(&mut run, &sheet(S::Cancel));
    assert!(has(&run, &discard), "Cancel asks: {:?}", run.texts());
    typing(&mut run, "q");
    run.input(Input::Back);
    run.rest();
    assert!(!has(&run, &discard), "Back is Keep going");
    assert!(rest_finishes(&mut run, begun), "nothing was lost or typed");

    let mut run = worksheet_begun(Run::start_at(480, 640, 286), begun);
    for _ in 0..4 {
        assert!(!has(&run, &discard), "a card back loses nothing");
        run.input(Input::Back);
        run.rest();
    }
    assert!(has(&run, &discard), "Back from the first card asks");
    tap(&mut run, &discard);
    assert!(!has(&run, &sheet(S::Next)), "the worksheet is away");
    assert!(
        offers(&mut run, &start(Start::Make(Form::Codex32))),
        "New key's Start"
    );
}

/// Shares A of a 2-of-3 set `hand`, as written by a person who made the set by hand.
const HAND_A: &str = "ms12handannnnnnnnnnnnnnnnnnnnnnnnnnz469mdue22sgh";

/// Invariant: An identifier carried by the codex32 string typed into Add a key's form, which is kept when its page is left for Tools, is refused on Make codex32 shares' Identifier card, and the card says the strings in Add a key use it.
/// Regression: The worksheet was not told the identifiers of the strings typed into Add a key, so a set made here could take one and its shares mix with those strings (main d3498f6d9)
/// Owner: app
#[test]
fn the_identifier_of_strings_typed_in_add_a_key_is_refused() {
    let mut run = Run::start_at(1280, 800, 160);
    run.watch_text();
    open_keys_page(&mut run, faraday_kernel::Tool::AddKey);
    // The codex32 chip of Add a key's ways in, among those shown first.
    let code = Form::Codex32.code();
    let codex32 = move |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(KeysPress::AddKey(
                faraday_add_key::Press::Ways(faraday_ways_in::Press::Form(c))
            )))) if *c == code
        )
    };
    run.scroll_where(codex32);
    run.touch_where(codex32);
    run.rest();
    typing(&mut run, HAND_A);
    tap(
        &mut run,
        &Press::App(AppPress::Device(faraday_device::Press::Keys(
            KeysPress::AddKey(faraday_add_key::Press::Part),
        ))),
    );
    identifier_typed(&mut run, "hand");
    assert!(
        shows(&run, EN.codex32_used_in_add_a_key),
        "the card names Add a key's strings: {:?}",
        run.texts()
    );
    assert!(still_on_identifier(&mut run), "Continue is refused");
}

/// Invariant: An identifier carried by a codex32 share record of an open vault is refused on Make codex32 shares' Identifier card, and the card names the vault; another identifier goes on to the Entropy card.
/// Regression: The worksheet was not told the open vaults' codex32 records, so a set made here could take the identifier of a set a vault keeps and its shares mix with that set's (main d3498f6d9)
/// Owner: app
#[test]
fn the_identifier_of_an_open_vaults_share_is_refused() {
    let file = faraday_testkit::codex32_share_vault().unwrap_or_default();
    let mut run = super::with_a_vault(file, (480, 640, 286));
    run.watch_text();
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Vaults),
    ))));
    super::open_the_vault(&mut run);
    run.typed(faraday_testkit::VAULT_PASSPHRASE);
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.after_the_slide();
    identifier_typed(&mut run, "name");
    assert!(
        shows(
            &run,
            &EN.codex32_used_in_vault.replace("{}", "Shares vault")
        ),
        "the card names the vault: {:?}",
        run.texts()
    );
    assert!(still_on_identifier(&mut run), "Continue is refused");
    for _ in 0..4 {
        run.input(Input::Key(Key::Backspace));
    }
    typing(&mut run, "nama");
    tap(&mut run, &sheet(S::Next));
    assert!(has(&run, &sheet(S::Way(0))), "another identifier goes on");
}

/// Invariant: An identifier carried by the codex32 set a backup in progress places is refused on Make codex32 shares' Identifier card, which says this backup plan uses it, also once that set's key is removed and the key itself can no longer be named.
/// Regression: The worksheet was not told the plan's identifiers, so with the key gone a set made here could take the one its strings are being written down under, and shares of the two mix (main d3498f6d9)
/// Owner: app
#[test]
fn the_identifier_of_the_backup_in_progress_is_refused() {
    use super::wallet_card::{act, card};
    let mut run = super::create_codex32::on_the_way_from(on_keys(SIZES[0]), "cash", 1);
    typing(&mut run, CHARS);
    super::create_codex32::locked_in(&mut run, &[None, None, None]);
    tap(&mut run, &sheet(S::Next));
    super::open_wallets(&mut run);
    run.rest();
    run.touch_where(card(|c| matches!(c, faraday_wallets::Press::Open(_))));
    run.rest();
    run.touch_where(act(faraday_wallets::Act::BackUp));
    run.rest();
    home(&mut run);
    run.touch(&Press::App(AppPress::Device(faraday_device::Press::Home(
        faraday_home::Press::Place(faraday_home::Place::Settings),
    ))));
    run.rest();
    tap(&mut run, &super::remove_keys::remove_every());
    run.hold(&super::remove_keys::power(faraday_power::Press::RemoveKeys));
    identifier_typed(&mut run, "cash");
    assert!(
        shows(&run, EN.codex32_used_in_plan),
        "the card names the plan: {:?}",
        run.texts()
    );
    assert!(still_on_identifier(&mut run), "Continue is refused");
}
