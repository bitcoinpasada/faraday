//! Restore's open slot, pressed as drawn: a way in over the slot opens Add a key for it, the seed
//! typed there comes back to the slot, and the wallet made from it goes through Check to Done
//! (`docs/WALLETS.md` §2, §11: Restore).

use faraday_port::event::{Input, Key};
use faraday_present::{FlowPress, Pressed as _};
use faraday_strings::EN;

use super::{ORDINARY, Run, go_to, has, home_press};
use crate::{AppPress, Press};

/// The page Restore draws on.
const RESTORE: (&str, u32) = ("restore.Restore", 0);

/// A press of Restore's own controls.
pub(super) fn restore(p: faraday_restore::Press) -> Press {
    Press::App(AppPress::Device(faraday_device::Press::Wallets(
        faraday_wallets_area::Press::Restore(FlowPress::Own(p)),
    )))
}

/// Type the words over the open slot.
pub(super) fn words_way() -> Press {
    restore(faraday_restore::Press::Ways(faraday_ways_in::Press::Form(
        faraday_forms::Form::Words.code(),
    )))
}

/// Restore opened as [`opened`] opens it, its Vault question answered No: on Kind.
fn open_restore(run: &mut Run) {
    opened(run);
    let no = restore(faraday_restore::Press::Vault(
        faraday_present::vault_first::VaultPress::No,
    ));
    assert!(has(run, &no), "Restore asks the vault first");
    run.touch(&no);
    run.rest();
}

/// Home's Restore where Home draws it (the wide window's bar), else Restore's tile on the Tools
/// catalog.
pub(super) fn opened(run: &mut Run) {
    let home = home_press(faraday_home::Press::Restore);
    if has(run, &home) {
        run.touch(&home);
    } else {
        go_to(
            run,
            faraday_device::Page::Tools(faraday_tools_area::Page::Catalog),
            faraday_home::Place::Tools,
        );
        run.touch(&Press::App(AppPress::Device(faraday_device::Press::Tools(
            faraday_tools_area::Press::Catalog(faraday_kernel::Tool::RestoreWallet),
        ))));
    }
    run.rest();
    assert_eq!(run.page(), RESTORE, "Restore opens");
}

/// Restore opened on a panel of `size`, a single key of native SegWit chosen and I have the
/// seed pressed: on Keys, its one slot open.
pub(super) fn at_the_slot(size: (u16, u16, u16)) -> Run {
    let mut run = Run::start_at(size.0, size.1, size.2);
    run.watch_text();
    open_restore(&mut run);
    run.touch(&restore(faraday_restore::Press::Kind(0)));
    run.rest();
    run.touch(&restore(faraday_restore::Press::Seeds));
    run.rest();
    run
}

/// `words` typed on Add a key and its Add pressed.
pub(super) fn add_words(run: &mut Run, words: &str) {
    for c in words.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    run.touch_where(|p| p.kind() == "faraday-add-key.Add");
    run.rest();
}

/// The container's Continue, on whatever card it stands.
pub(super) fn onward(run: &mut Run) {
    run.touch_where(|p| p.kind() == "faraday-present.Forward");
    run.rest();
}

/// A page's anchor as the runtime names the page it stands on.
fn at(anchor: faraday_port::values::Anchor) -> (&'static str, u32) {
    (anchor.scope, anchor.n)
}

/// The descriptor's checksum Check's summary row shows for the wallet made: the text that starts
/// with `#` (the session names a restored wallet with no name of its own, so the checksum is what
/// tells it apart).
fn checksum(run: &Run) -> String {
    let texts = run.texts();
    texts
        .iter()
        .flat_map(|t| t.split_whitespace())
        .find(|w| w.starts_with('#'))
        .map(String::from)
        .unwrap_or_else(|| panic!("Check shows the descriptor's checksum: {texts:?}"))
}

/// Invariant: Type the words over Restore's open slot opens Add a key for the slot; the seed added there comes back to Restore, which fills the slot, offers Make the wallet, and makes the wallet: Check shows its first addresses, It matches opens Done, and Done's Wallets opens the Wallets page on the wallet made (its descriptor's checksum). On the small panel and a wide window.
/// Regression: The slot's ask of Add a key is dropped by the device, or Add a key's key ends its page and never reaches the slot, so a wallet cannot be restored from its seeds on the device.
/// Owner: app
#[test]
fn a_seed_typed_for_the_slot_fills_it_and_the_wallet_is_made() {
    for size in [(480, 640, 286), (1600, 700, 160)] {
        let mut run = at_the_slot(size);
        assert_eq!(run.page(), RESTORE);
        // The ways in stand under the pick and the path rows: scrolled to, as a person does.
        run.scroll_to(&words_way());
        assert!(
            has(&run, &words_way()),
            "the open slot draws Type the words"
        );
        run.touch(&words_way());
        run.rest();
        assert_ne!(run.page(), RESTORE, "Add a key opens for the slot");
        add_words(&mut run, ORDINARY);
        assert_eq!(run.page(), RESTORE, "the key goes back to Restore");
        assert!(
            !has(&run, &words_way()),
            "the slot is filled: no way in over it"
        );
        onward(&mut run);
        assert!(
            run.texts().iter().any(|t| t == EN.restore_first_addresses),
            "Check shows the wallet's first addresses"
        );
        let made = checksum(&run);
        onward(&mut run);
        let wallets = restore(faraday_restore::Press::Then(faraday_restore::Then::Wallets));
        assert!(has(&run, &wallets), "Done offers Wallets");
        run.touch(&wallets);
        run.rest();
        assert_eq!(
            run.page(),
            at(faraday_wallets::ANCHORS[1]),
            "Wallets opens its page"
        );
        // The chart stands under the card's What you can do: it is scrolled into view.
        run.scroll_where(|p| {
            matches!(
                p,
                Press::App(AppPress::Device(faraday_device::Press::Wallets(
                    faraday_wallets_area::Press::Wallets(faraday_wallets::Press::PublicFiles(_))
                )))
            )
        });
        run.rest();
        assert_eq!(
            checksum(&run),
            made,
            "the Wallets page stands on the wallet restored"
        );
    }
}

/// Invariant: Done's Back up this wallet opens Back up begun on the wallet restored, a single key's quick paper backup up on Make a copy, and Another wallet from these seeds opens Make a new wallet.
/// Regression: Done's Back up or Another is dropped, swapped or sent to another page, so the wallet just restored cannot be backed up or a sibling made from its seeds.
/// Owner: app
#[test]
fn dones_back_up_and_another_open_their_pages() {
    for (then, page) in [
        (faraday_restore::Then::BackUp, faraday_backup::ANCHORS[0]),
        (faraday_restore::Then::Another, faraday_create::ANCHORS[0]),
    ] {
        let mut run = at_the_slot((480, 640, 286));
        run.touch(&words_way());
        run.rest();
        add_words(&mut run, ORDINARY);
        onward(&mut run);
        onward(&mut run);
        let press = restore(faraday_restore::Press::Then(then));
        assert!(has(&run, &press), "Done offers its way on");
        run.touch(&press);
        run.rest();
        assert_eq!(run.page(), at(page), "Done's way on opens its page");
        if then == faraday_restore::Then::BackUp {
            // Back up draws its card only over a wallet it was begun on, and the one held is the
            // wallet restored: a single key backed up as words opens on the quick paper backup
            // (`docs/BACKUP-FLOW.md` §19.8).
            assert!(
                run.texts().iter().any(|t| t == EN.quick_write_title),
                "Back up is begun on the wallet restored: {:?}",
                run.texts()
            );
        }
    }
}

/// Invariant: Add a key opened for Restore's slot is left by Back or by Escape back to Restore with the slot still open, and the slot asks again: the seed then typed fills it.
/// Regression: Leaving Add a key opened for a slot strands the person off Restore, or ends the slot's ask so the next press of a way in reaches nothing.
/// Owner: app
#[test]
fn back_or_escape_from_the_slots_add_a_key_returns_to_the_open_slot() {
    let mut run = at_the_slot((480, 640, 286));
    for out in [Input::Back, Input::Key(Key::Escape)] {
        run.touch(&words_way());
        run.rest();
        assert_ne!(run.page(), RESTORE, "Add a key opens for the slot");
        run.input(out);
        run.rest();
        assert_eq!(run.page(), RESTORE, "leaving Add a key returns to Restore");
        run.scroll_to(&words_way());
        assert!(has(&run, &words_way()), "the slot is still open");
    }
    run.touch(&words_way());
    run.rest();
    add_words(&mut run, ORDINARY);
    assert_eq!(run.page(), RESTORE);
    assert!(!has(&run, &words_way()), "the slot is filled");
}

/// The two seeds beside `ORDINARY` the multisig restores take: BIP-39 words of the first 16 bytes of
/// SHA-256("restore-seed-2") and of SHA-256("restore-seed-3"), as embit 0.8 writes them.
const SECOND: &str = "case holiday inch day canyon tiger race gauge note matter era raccoon";
const THIRD: &str = "soap bachelor virus depend salon farm coach federal erase cabbage size legend";

/// A wallet restored through the drawn presses on a wide window, where Check's three addresses
/// stand on one screen: the kind at `kind`'s place
/// (behind More kinds where it is not among the first rows), the Account stepper's + pressed
/// `up` times, each of `seeds` typed into the open slot, and Make the wallet pressed. It ends on
/// Check.
fn restored(kind: u8, up: u32, seeds: &[&str]) -> Run {
    let mut run = Run::start_at(1600, 700, 160);
    run.watch_text();
    open_restore(&mut run);
    let pick = restore(faraday_restore::Press::Kind(kind));
    if !has(&run, &pick) {
        run.touch(&restore(faraday_restore::Press::MoreKinds));
        run.rest();
    }
    run.touch(&pick);
    run.rest();
    let multi = seeds.len() > 1;
    if !multi {
        run.touch(&restore(faraday_restore::Press::Seeds));
        run.rest();
    }
    if up > 0 {
        run.touch(&restore(faraday_restore::Press::Account(None)));
        run.rest();
        let more = restore(faraday_restore::Press::Account(Some(
            faraday_restore::Count::More,
        )));
        for _ in 0..up {
            run.touch(&more);
            run.rest();
        }
    }
    if multi {
        // Quorum, at 2 of 3, goes on to Description, whose I have the seed opens the slots.
        onward(&mut run);
        run.touch(&restore(faraday_restore::Press::Seeds));
        run.rest();
    }
    for seed in seeds {
        run.touch(&words_way());
        run.rest();
        add_words(&mut run, seed);
        assert_eq!(run.page(), RESTORE, "the key goes back to Restore");
    }
    onward(&mut run);
    run
}

/// Check draws each of `addresses`, the first receive addresses, in order.
fn shows_addresses(run: &Run, addresses: [&str; 3]) {
    // An address is drawn in groups of four and wraps, so the texts are read run together.
    let texts = run.texts();
    let joined: String = texts.concat().split_whitespace().collect();
    let places: Vec<_> = addresses.iter().map(|a| joined.find(a)).collect();
    assert!(
        places.iter().all(Option::is_some) && places.windows(2).all(|w| w[0] < w[1]),
        "Check shows {addresses:?} in order: {texts:?}"
    );
}

/// Invariant: A single native SegWit key restored at account 1, through the Account row's stepper, is the wallet at m/84'/0'/1': Check shows the first three receive addresses Bitcoin Core gives for that descriptor.
/// Regression: Restore takes the seed's key at account 0 whatever the Account row says, so the wallet made is not the person's and its addresses do not match.
/// Owner: app
#[test]
fn a_single_key_at_account_1_gives_cores_addresses() {
    // Bitcoin Core 31.1 `deriveaddresses "wpkh(<ORDINARY's master xprv>/84h/0h/1h/0/*)" [0,2]`,
    // the xprv from embit 0.8's BIP-39 and BIP-32.
    let run = restored(0, 1, &[ORDINARY]);
    shows_addresses(
        &run,
        [
            "bc1q824n65h2juetfzv6lfun8mn94ct33p6r0mmmde",
            "bc1qntk03ha8lu74f8dyh2qmqpk33cy6zju0d0cusc",
            "bc1q4vdw2k39upza9wlw9gsd2gr5x0xc9evy2ke0k8",
        ],
    );
}

/// Invariant: A 2-of-3 multisig restored from three seeds is the standard descriptor of its kind over the three keys at the kind's path and account (BIP-48 type 2 and type 1, m/45' with no Account row, Taproot's tr(NUMS, sortedmulti_a) at BIP-48 type 3): Check shows the first three receive addresses Bitcoin Core gives for that descriptor.
/// Regression: Restore swaps the BIP-48 script types, takes the keys at account 0 whatever the Account row says, writes the key count where the quorum goes, or draws an Account row for m/45', so the wallet made is not the one the cosigners hold.
/// Owner: app
#[test]
fn a_2_of_3_multisig_of_each_kind_gives_cores_addresses() {
    // Bitcoin Core 31.1 `deriveaddresses` over [0,2] of each descriptor below, `<k>` each seed's
    // master xprv from embit 0.8's BIP-39 and BIP-32, every key `<k>/<path>/0/*`.
    let cases: [(u8, u32, [&str; 3]); 5] = [
        // wsh(sortedmulti(2, ...48h/0h/0h/2h))
        (
            4,
            0,
            [
                "bc1qwjdp4ag548cx70vdrcafh7p6hp5axg0v9wc370nyhh5l98aksmtsspddae",
                "bc1qd997cvel4w5thgashemf3qg9wdff55m9uxwy4lld6rkuujn0u34qd27z4p",
                "bc1qkhtmtjyduv8n6gr3vlqf6w5f7538cfpg0qw7946hu4x758kwwvhquunx82",
            ],
        ),
        // wsh(sortedmulti(2, ...48h/0h/1h/2h))
        (
            4,
            1,
            [
                "bc1qrlgcpdvvkk0x9arrm7vf2tf807wmpvxtvmg56cse8ddxc54qvzgq5kt84t",
                "bc1qwv6twgm2s6djp7t7v0xt8a989dkatr8wfesu7lgl97q2m2u3s5qss7jftg",
                "bc1q0p8ycvj93asx3we9a57zlprkeqjjm8fujd8uvh5kak4jy6lfmjjszfeyeg",
            ],
        ),
        // sh(wsh(sortedmulti(2, ...48h/0h/0h/1h)))
        (
            5,
            0,
            [
                "37c7m7NXqdF2SLZ6sG4wJHwhXmvVgCsERi",
                "3HehXGC2aECYrRdrpy2g2YjEbf27dpno22",
                "3Hrmmn7iAWBs35htifKYDDcSaNjVusuuPg",
            ],
        ),
        // sh(sortedmulti(2, ...45h))
        (
            6,
            0,
            [
                "3AUMB8oa6dP9GUsGetc9JyLki1y4t8Wqqn",
                "3C9F7RRoBZRpE1NtFhYzSaFuMQpURNc8Mj",
                "38YrHsTop87rNvy9qF6s2XmC4WLKU7Nk89",
            ],
        ),
        // tr(50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0,
        //    sortedmulti_a(2, ...48h/0h/0h/3h))
        (
            7,
            0,
            [
                "bc1p5y4g5sj22qtdcady8uckthhla7dhjgpyc97jzv0lgzfhurum73ash88k7r",
                "bc1p40ulksce9fh45heaqarevqt5avzhkr5w60m427yqlmg6vchpr3lsqezsu4",
                "bc1pd7qjy2r5fl3w8e0sn5848ju5zyfnv7n0cza73m3jk5retar8as5q44wp4u",
            ],
        ),
    ];
    for (kind, up, addresses) in cases {
        let run = restored(kind, up, &[ORDINARY, SECOND, THIRD]);
        shows_addresses(&run, addresses);
    }
    // m/45' has no account: its Quorum, whole on a wide window, draws no Account row.
    let mut run = Run::start_at(1600, 700, 160);
    open_restore(&mut run);
    run.touch(&restore(faraday_restore::Press::MoreKinds));
    run.rest();
    run.touch(&restore(faraday_restore::Press::Kind(6)));
    run.rest();
    assert!(
        !has(&run, &restore(faraday_restore::Press::Account(None))),
        "m/45' draws no Account row"
    );
    assert!(
        has(
            &run,
            &restore(faraday_restore::Press::Signatures(
                faraday_restore::Count::More
            ))
        ),
        "the Quorum card is up"
    );
}

/// Keys' typed field: what is in it erased, `text` typed, and Enter or its button pressed.
fn path_typed(run: &mut Run, text: &str, enter: bool) {
    let change = restore(faraday_restore::Press::CustomPath);
    run.scroll_to(&change);
    run.touch(&change);
    run.rest();
    for _ in 0..24 {
        run.input(Input::Key(Key::Backspace));
    }
    for c in text.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.rest();
    if enter {
        run.input(Input::Key(Key::Enter));
    } else {
        let take = restore(faraday_restore::Press::UseTyped);
        run.scroll_to(&take);
        run.touch(&take);
    }
    run.rest();
}

/// Invariant: A wallet restored at a custom path typed on Keys (Change, then the path, by Use this path or by Enter) is the wallet over the seeds' keys at that path: a single native SegWit key at m/0'/7 and a 2-of-3 native SegWit multisig at m/45'/0'/3' each show on Check the first three receive addresses Bitcoin Core gives, and Check's line names the path, with the account where the path has a third step.
/// Regression: The path typed is shown and the wallet made at the kind's standard path, so its addresses are not the person's, or Check names a path the wallet was not made at.
/// Owner: app
#[test]
fn a_custom_path_gives_cores_addresses() {
    // Bitcoin Core 31.1 `deriveaddresses` over [0,2], each seed's master key from its BIP-39
    // words by Python's standard library (PBKDF2, HMAC-SHA512), on regtest with the HRP written
    // `bc`: `wpkh(<ORDINARY>/0h/7/0/*)` and `wsh(sortedmulti(2,<k>/45h/0h/3h/0/*, …))` over
    // ORDINARY, SECOND and THIRD.
    let single = [
        "bc1qs0pncdjv6mlxgy80kz0lnle9zf852r0nglfmve",
        "bc1qhdr5nmxctv7a249m9af5mxzmtqaf9l3e75asvy",
        "bc1qsys6u94llam00w9nc5szgfnqpv9q6gru0ldtqu",
    ];
    let multi = [
        "bc1qaknkz9m7sgff3t6thgdn8hcqyg5dw05ksxp30hfjc7ntgh0wpjqq0msl7k",
        "bc1qyw5z2vefjd2a38rxf6q6zvluzjmt4tj9y7c8sw72rx7ydcgtx07quwgj9u",
        "bc1qfr3kc4e70v8q45zzn5fmz0sj4flpmcydfhl4j6h3v8spdp2qa7zqzd8cgz",
    ];
    let mut run = Run::start_at(1600, 700, 160);
    run.watch_text();
    open_restore(&mut run);
    run.touch(&restore(faraday_restore::Press::Kind(0)));
    run.touch(&restore(faraday_restore::Press::Seeds));
    run.rest();
    path_typed(&mut run, "m/0'/7", false);
    run.touch(&words_way());
    run.rest();
    add_words(&mut run, ORDINARY);
    onward(&mut run);
    shows_addresses(&run, single);
    let line = faraday_text::Text::fill(
        EN.restore_made_from_seed_path,
        &[EN.create_single_key_native, "m/0'/7"],
    );
    assert!(run.texts().iter().any(|t| t == line.as_str()), "{line:?}");
    let mut run = Run::start_at(1600, 700, 160);
    run.watch_text();
    open_restore(&mut run);
    run.touch(&restore(faraday_restore::Press::Kind(4)));
    onward(&mut run);
    run.touch(&restore(faraday_restore::Press::Seeds));
    run.rest();
    path_typed(&mut run, "45h/0h/3h", true);
    for seed in [ORDINARY, SECOND, THIRD] {
        run.touch(&words_way());
        run.rest();
        add_words(&mut run, seed);
    }
    onward(&mut run);
    shows_addresses(&run, multi);
    let line = faraday_text::Text::fill(
        EN.restore_made_from_seed,
        &[EN.create_multisig_native, "3", "m/45'/0'/3'"],
    );
    assert!(run.texts().iter().any(|t| t == line.as_str()), "{line:?}");
}

/// Invariant: On the small panel, Keys' typed field is left by Back, or by a second Escape after the first leaves its line, with Restore still on Keys and nothing taken; a path that is none, taken by Enter, stands in the row with "Type a derivation path" on Restore's refusal line in place of Make the wallet, which is not offered, and Clear goes back to the standard path with Make offered again.
/// Regression: Back over the open field leaves Restore and loses the slots, Escape in the line leaves Restore, a second Escape keeps a half-typed path, or a path that is none is taken as a guessed one or leaves Make pressable.
/// Owner: app
#[test]
fn the_typed_path_is_left_by_back_or_escape_and_a_bad_one_refuses_make() {
    let mut run = at_the_slot((480, 640, 286));
    let take = restore(faraday_restore::Press::UseTyped);
    let clear = restore(faraday_restore::Press::ClearPath);
    for out in [Input::Back, Input::Key(Key::Escape)] {
        let change = restore(faraday_restore::Press::CustomPath);
        run.scroll_to(&change);
        run.touch(&change);
        run.rest();
        for c in "m/1'".chars() {
            run.input(Input::Key(Key::Char(c)));
        }
        run.rest();
        assert!(has(&run, &take), "the field is open");
        // Back leaves at once; Escape first leaves the typed line, the field stays open, and the
        // next Escape leaves the field.
        run.input(out);
        run.rest();
        if out == Input::Key(Key::Escape) {
            assert_eq!(run.page(), RESTORE, "Escape stays on Restore");
            assert!(has(&run, &take), "Escape leaves the line, not the field");
            run.input(out);
            run.rest();
        }
        assert_eq!(run.page(), RESTORE, "{out:?} stays on Restore");
        assert!(!has(&run, &take), "{out:?} closes the field");
        assert!(!has(&run, &clear), "{out:?} takes nothing");
        run.scroll_to(&words_way());
        assert!(has(&run, &words_way()), "the slot is still open");
    }
    // With the slot filled Make the wallet would be offered; the path that is none stands for it.
    run.touch(&words_way());
    run.rest();
    add_words(&mut run, ORDINARY);
    path_typed(&mut run, "m", true);
    assert!(has(&run, &clear), "the path typed stands in the row");
    // Restore's refusal line says why in place of Make the wallet, which is not offered.
    assert!(
        run.texts().iter().any(|t| t == EN.seeds_type_a_derivation),
        "{:?}",
        run.texts()
    );
    assert!(!run.draws_where(|p| p.kind() == "faraday-present.Forward"));
    run.scroll_to(&clear);
    run.touch(&clear);
    run.rest();
    assert!(!has(&run, &clear));
    assert!(run.draws_where(|p| p.kind() == "faraday-present.Forward"));
}
