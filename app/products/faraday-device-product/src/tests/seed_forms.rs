//! Check a seed's Seed card (My seed makes my wallet) takes a seed every way a person holds one,
//! pressed as drawn on the device: codex32 strings typed and read by the camera, a set an open
//! vault finishes, and a key loaded here. The strings are BIP 93's second test vector; the
//! fingerprints were worked out outside Faraday (BIP-32's master key in Python's standard
//! library, with its own secp256k1).

use faraday_forms::Form;
use faraday_port::event::{Input, Key};
use faraday_present::FlowPress;
use faraday_seed_checks::{Account, Press as SeedPress};

use super::{KeysPress, ORDINARY, Run, go_to, has, open_keys_page, with_typed_at};
use crate::{AppPress, Page, Press};

/// The Pi's panel and a wide window.
const SIZES: [(u16, u16, u16); 2] = [(480, 640, 286), (1280, 800, 160)];

/// BIP 93's second vector: shares A and C of the 2-of-n set `name`, and its key's fingerprint.
const SHARE_A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
const SHARE_C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";
const SET_KEY: &str = "fab6868a";

/// A press of the seed check's own.
pub(super) fn seed(is: impl Fn(&SeedPress) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Checks(
                faraday_checks_area::Press::SeedChecks(FlowPress::Own(own))
            ))) if is(own)
        )
    }
}

fn add_key(is: impl Fn(&faraday_add_key::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| {
        matches!(
            p,
            Press::App(AppPress::Device(faraday_device::Press::Keys(KeysPress::AddKey(own))))
                if is(own)
        )
    }
}

fn form(p: &faraday_ways_in::Press) -> bool {
    matches!(p, faraday_ways_in::Press::Form(c) if *c == Form::Codex32.code())
}

/// Presses what `is` picks, scrolled to as a person scrolls to it.
pub(super) fn tap(run: &mut Run, is: impl Fn(&Press) -> bool) {
    run.scroll_where(&is);
    run.touch_where(is);
    run.rest();
}

/// My seed makes my wallet, opened from the Check page: its Seed card.
pub(super) fn at_the_seed_card(run: &mut Run) {
    let home = Press::App(AppPress::Open(Page::Device(faraday_device::Page::Home)));
    if has(run, &home) {
        run.touch(&home);
        run.rest();
    }
    go_to(
        run,
        faraday_device::Page::Checks(faraday_checks_area::Page::Check),
        faraday_home::Place::Check,
    );
    run.rest();
    run.touch(&Press::App(AppPress::Device(
        faraday_device::Press::Checks(faraday_checks_area::Press::Check(
            faraday_kernel::Tool::SeedCheck,
        )),
    )));
    run.rest();
}

/// The Seed card on its codex32 form.
fn at_the_strings(run: &mut Run) {
    at_the_seed_card(run);
    tap(run, seed(|p| matches!(p, SeedPress::Ways(w) if form(w))));
}

/// Whether a line of the page reads `want`, from its top to its foot.
pub(super) fn reads(run: &mut Run, want: &str) -> bool {
    run.page_lines().join(" ").contains(want)
}

/// Invariant: On My seed makes my wallet's codex32 form, one string of a set typed and the other read by the card's own scanner make the set's key: the Account card opens with no passphrase asked, and the Result names the fingerprint BIP 93's seed has. On the Pi's panel and a wide window.
/// Regression: The Seed card took only words and a SeedQR, so a codex32 backup could not be checked against its wallet, and a share its scanner read was refused as no seed.
/// Owner: app
#[test]
fn a_string_typed_and_one_read_by_the_camera_make_the_key() {
    for size in SIZES {
        let mut run = Run::start_cameras(size.0, size.1, size.2, &["Camera"]);
        run.watch_text();
        at_the_strings(&mut run);
        run.typed(SHARE_A);
        run.input(Input::Key(Key::Enter));
        run.rest();
        tap(
            &mut run,
            seed(|p| matches!(p, SeedPress::Ways(faraday_ways_in::Press::Scan))),
        );
        assert!(run.fixtures.camera_running(), "{size:?}: the card's Scan");
        run.fixtures.camera_sees_qr(SHARE_C.as_bytes());
        run.rest();
        tap(
            &mut run,
            seed(|p| *p == SeedPress::Pick(Account::NativeSegwit)),
        );
        assert!(reads(&mut run, SET_KEY), "{size:?}: {:?}", run.page_lines());
    }
}

/// Invariant: A SeedQR and a CompactSeedQR held before the camera on My seed makes my wallet's Scan are its seed: the Passphrase card asks how it loads, and with no passphrase the Result names its key.
/// Regression: The device dropped a code of bytes the Seed card's scanner read, and the card refused a SeedQR's digits as no seed, so Scan a SeedQR read neither form.
/// Owner: app
#[test]
fn either_seedqr_read_by_the_seed_cards_scanner_is_its_seed() {
    for (code, title, plain, _) in super::home_scan::seeds().into_iter().take(2) {
        let mut run = Run::start_cameras(1280, 800, 160, &["Camera"]);
        run.watch_text();
        at_the_seed_card(&mut run);
        tap(
            &mut run,
            seed(|p| matches!(p, SeedPress::Ways(faraday_ways_in::Press::Scan))),
        );
        run.fixtures.camera_sees_qr(&code);
        run.rest();
        tap(&mut run, seed(|p| *p == SeedPress::NoPass));
        tap(
            &mut run,
            seed(|p| *p == SeedPress::Pick(Account::NativeSegwit)),
        );
        let want = faraday_bip::keys::Fingerprint(plain).to_string();
        assert!(reads(&mut run, &want), "{title}: {:?}", run.page_lines());
    }
}

/// Invariant: A key loaded here and picked on My seed makes my wallet's Seed card is checked as it is loaded: the Account card is next, with no passphrase asked, the Result names that key, and Keep this key is not offered for it. On the Pi's panel and a wide window.
/// Regression: The Seed card offered no loaded key, so its wallet could be checked only by typing its words again.
/// Owner: app
#[test]
fn a_loaded_key_is_checked_as_it_is_loaded() {
    for size in SIZES {
        let mut run = with_typed_at(size, ORDINARY);
        run.watch_text();
        at_the_seed_card(&mut run);
        tap(&mut run, seed(|p| matches!(p, SeedPress::Loaded(_))));
        tap(
            &mut run,
            seed(|p| *p == SeedPress::Pick(Account::NativeSegwit)),
        );
        assert!(
            reads(&mut run, "bf459b98"),
            "{size:?}: {:?}",
            run.page_lines()
        );
        assert!(
            !run.draws_where(seed(|p| *p == SeedPress::Keep)),
            "{size:?}: the key is kept already"
        );
    }
}

/// The vault that holds share A unlocked, on a wide window.
fn with_the_shares_vault() -> Run {
    let file = faraday_testkit::codex32_share_vault().unwrap_or_default();
    let mut run = super::with_a_vault(file, (1280, 800, 160));
    run.watch_text();
    run.touch(&Press::App(AppPress::Open(Page::Vaults(
        faraday_vaults::Page::Vaults,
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
    run
}

/// Whether the device says the set's key was added.
fn holds_the_set_key(run: &Run) -> bool {
    let added = faraday_strings::fill(faraday_strings::EN.entry_add_key_added, &[SET_KEY]);
    run.texts().contains(&added)
}

/// Invariant: With an open vault that keeps one string of a set of two, the other string typed is enough: on Add a key the set's key loads as the string goes in, and on My seed makes my wallet the Account card opens and Keep this key loads the same key.
/// Regression: The strings an open vault keeps were not counted, so the form went on asking for a string the device already held; or Keep this key lost the key of a set a vault finished (main 7c45ea8d2)
/// Owner: app
#[test]
fn a_string_typed_is_finished_by_an_open_vaults() {
    let mut run = with_the_shares_vault();
    open_keys_page(&mut run, faraday_kernel::Tool::AddKey);
    tap(
        &mut run,
        add_key(|p| matches!(p, faraday_add_key::Press::Ways(w) if form(w))),
    );
    run.typed(SHARE_C);
    run.input(Input::Key(Key::Enter));
    run.rest();
    assert!(
        holds_the_set_key(&run),
        "Add a key loads it: {:?}",
        run.texts()
    );

    let mut run = with_the_shares_vault();
    at_the_strings(&mut run);
    run.typed(SHARE_C);
    run.input(Input::Key(Key::Enter));
    run.rest();
    tap(
        &mut run,
        seed(|p| *p == SeedPress::Pick(Account::NativeSegwit)),
    );
    tap(&mut run, seed(|p| *p == SeedPress::Keep));
    assert!(
        holds_the_set_key(&run),
        "Keep this key loads it: {:?}",
        run.texts()
    );
}
