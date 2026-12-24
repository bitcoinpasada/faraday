//! The flows of what is made: a key's words, rolls, shares, a found passphrase, Secure Boot keys, a
//! backup's copy and files, a scan key let out. The eleven take about 35 s added up in a debug
//! build, none over 6 s.

use faraday_bip::bip39::Language;
use faraday_device::Press as D;
use faraday_device_product::{AppPress, Press};
use faraday_keys_area::Press as K;
use faraday_present::{FlowPress as F, Pressed as _};
use faraday_wallets_area::Press as W;

use crate::flows::{code_bits, contents, lines, unlocked};
use crate::harness::{self, Run, keys};

/// Twelve words no one has published, so no caution comes up for them.
const WORDS: &str =
    "leader kingdom glass bitter cart office mammal goose muscle enlist again crucial";

/// The entropy those words are, in hex.
const ENTROPY: &str = "7e8f558b8b62313321ab24918958129a";

/// The silent payments scan key of those words, worked out outside Faraday from BIP-352's paths and
/// BIP-392's form (Python's standard library, with its own secp256k1).
const SCAN_KEY: &str = "spscan1qee83n3csd9sermjpfjask4ar3a76x3n68682pjdxcweq7lk6xpksys9dtjlgg64q7gw9mfqghczcl6u723qlgr7hd77x3y7yvr94c33u3hmx8v";

/// Watches for `words` as the app may hold them: the text, the numbers of the words on the list as
/// a `Mnemonic` keeps them, and the entropy they stand for.
fn watch_words(words: &str) {
    let numbers: Vec<u16> = words
        .split(' ')
        .filter_map(|w| Language::English.index_of(w))
        .collect();
    assert_eq!(numbers.len(), words.split(' ').count(), "words of the list");
    let stored: Vec<u8> = numbers.iter().flat_map(|n| n.to_ne_bytes()).collect();
    let bits: Vec<bool> = numbers
        .iter()
        .flat_map(|n| (0..11).rev().map(move |b| (n >> b) & 1 == 1))
        .collect();
    let entropy: Vec<u8> = bits[..numbers.len() * 32 / 3]
        .chunks_exact(8)
        .map(|byte| byte.iter().fold(0, |v, bit| (v << 1) | u8::from(*bit)))
        .collect();
    harness::watch(&[words.as_bytes(), &stored, &entropy]);
}

/// The words a card draws, each after its place, in the order of their places.
fn words_drawn(run: &Run) -> String {
    let texts = lines(run);
    let mut drawn: Vec<(u8, &str)> = texts
        .iter()
        .zip(texts.iter().skip(1))
        .filter_map(|(place, word)| Some((place.parse().ok()?, word.as_str())))
        .filter(|(_, word)| Language::English.index_of(word).is_some())
        .collect();
    drawn.sort_unstable();
    drawn.dedup();
    let words: Vec<&str> = drawn.into_iter().map(|(_, word)| word).collect();
    words.join(" ")
}

/// Any control by what the runtime calls it.
fn kind(name: &'static str) -> impl Fn(&Press) -> bool {
    move |p| p.kind() == name
}

/// The flow's Continue, as its container draws it.
fn forward(run: &mut Run) {
    run.bring_where(kind("faraday-present.Forward"));
    run.rest();
}

/// The flow's Cancel, from the bar or its More, and the yes where the flow asks first.
fn cancel(run: &mut Run) {
    let cancel = kind("faraday-present.Cancel");
    if !run.draws_where(&cancel) {
        run.touch_where(|p| *p == Press::App(AppPress::More));
        run.rest();
    }
    run.touch_where(&cancel);
    run.rest();
    let sure = kind("faraday-present.CancelSure");
    if run.draws_where(&sure) {
        run.touch_where(&sure);
        run.rest();
    }
}

/// A press of the wallets area's page.
fn wallets(is: impl Fn(&W) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::App(AppPress::Device(D::Wallets(w))) if is(w))
}

/// A press of the Secret out sheet.
fn secrets(press: faraday_secrets::Press) -> impl Fn(&Press) -> bool {
    harness::device(D::Secrets(press))
}

/// The Secret out sheet's Save without encryption, and the hold after it.
fn save_unprotected(run: &mut Run) {
    run.bring_where(secrets(faraday_secrets::Press::Unprotected));
    run.rest();
    harness::hold_where(run, secrets(faraday_secrets::Press::Hold));
}

/// New key opened from Tools, 12 words chosen and made the way `way`.
fn new_key(run: &mut Run, way: faraday_key_making::Way) {
    use faraday_key_making::Press as M;
    use faraday_keygen::Press as P;
    harness::open_tool(run, faraday_kernel::Tool::NewKey);
    let way = way.index();
    run.bring_where(keys(|k| matches!(k, K::KeyGen(F::Own(P::Start(0))))));
    run.rest();
    run.bring_where(keys(|k| {
        matches!(k, K::KeyGen(F::Own(P::Making(M::Words(12)))))
    }));
    run.rest();
    run.bring_where(keys(
        move |k| matches!(k, K::KeyGen(F::Own(P::Making(M::Way(w)))) if *w == way),
    ));
    run.rest();
}

/// Invariant: The words New key makes, and the digits they are made from, are not live in any block once the flow is cancelled; the generator's words are drawn only while their eye is open, and are not live after a lock with them on show.
/// Regression: The making put aside by Cancel or a lock kept the entries or the words, or the words shown stayed on the screen after their eye closed.
/// Owner: app
#[test]
fn new_key_words_and_entries() {
    use faraday_key_making::{Press as M, Way};
    use faraday_keygen::Press as P;
    let mut run = Run::tall();
    run.fixtures.randomness([0x5a; 32]);
    new_key(&mut run, Way::Hex);
    harness::watch(&[ENTROPY.as_bytes()]);
    run.typed_at_once(ENTROPY);
    harness::held_now("the digits typed", 0);
    forward(&mut run);
    run.ink(true);
    assert_eq!(
        words_drawn(&run),
        WORDS,
        "the words made are drawn: {:?}",
        lines(&run)
    );
    run.ink(false);
    // The digits stay with the words: what the words add is seen beside them.
    let digits = harness::copies();
    watch_words(WORDS);
    harness::held_now("the words made", digits.saturating_sub(1));
    cancel(&mut run);
    harness::nothing_live("the words and their digits after Cancel");

    new_key(&mut run, Way::Device);
    let show = keys(|k| matches!(k, K::KeyGen(F::Own(P::Making(M::Show)))));
    let draw = keys(|k| matches!(k, K::KeyGen(F::Own(P::Making(M::Draw)))));
    if run.draws_where(&draw) {
        run.touch_where(&draw);
        run.rest();
    }
    if !run.draws_where(&show) {
        forward(&mut run);
    }
    run.ink(true);
    assert_eq!(words_drawn(&run), "", "the generator's words start hidden");
    run.bring_where(&show);
    harness::understood(&mut run);
    run.rest();
    let made = words_drawn(&run);
    assert_eq!(
        made.split(' ').count(),
        12,
        "the eye draws the words: {:?}",
        lines(&run)
    );
    watch_words(&made);
    drop(made);
    run.bring_where(&show);
    run.rest();
    assert_eq!(words_drawn(&run), "", "the words are hidden again");
    run.bring_where(&show);
    run.rest();
    assert_ne!(words_drawn(&run), "", "the words are on show at the lock");
    run.ink(false);
    harness::held_now("the generator's words", 0);
    harness::lock(&mut run);
    harness::nothing_live("the generator's words after a lock");
}

/// Invariant: A silent payments scan key offered on the Secret out sheet, alone or in its descriptor, is not live in any block once the sheet is cancelled; put in the open vault and let out to a file, it is after a lock in that file of the Outbox alone.
/// Regression: The sheet, the page or the vaults kept the scan key after the sheet was put away or after the lock.
/// Owner: app
#[test]
fn silent_scan_key_out() {
    use faraday_silent::Press as S;
    let mut run = Run::tall_with_vault();
    run.fixtures.randomness_from([0x5a; 32]);
    unlocked(&mut run);
    harness::add_key(&mut run, WORDS);
    harness::open_tool(&mut run, faraday_kernel::Tool::Silent);
    let own = |f: fn(&S) -> bool| wallets(move |w| matches!(w, W::Silent(F::Own(s)) if f(s)));
    run.bring_where(own(|s| matches!(s, S::Key(_))));
    run.rest();
    forward(&mut run);
    harness::watch(&[SCAN_KEY.as_bytes()]);
    for out in [own(|s| *s == S::ScanOut), own(|s| *s == S::DescriptorOut)] {
        run.bring_where(out);
        run.rest();
        harness::held_now("the scan key on the sheet", 0);
        run.bring_where(secrets(faraday_secrets::Press::Cancel));
        run.rest();
        harness::nothing_live("the scan key after the sheet's Cancel");
    }
    run.bring_where(own(|s| *s == S::ScanVault));
    run.rest();
    harness::held_now("the scan key in the open vault", 0);
    let in_the_vault = harness::copies();
    run.bring_where(own(|s| *s == S::ScanOut));
    run.rest();
    save_unprotected(&mut run);
    harness::held_now("the scan key's file in the Outbox", in_the_vault);
    harness::lock(&mut run);
    harness::only_in_the_outbox(
        &mut run,
        "the scan key after a lock",
        &["spscan-bf459b98.txt"],
        SCAN_KEY.as_bytes().to_vec(),
    );
}

/// Invariant: The passphrase Vanity found is drawn only while its eye is open, and the key it makes, its passphrase the key's own with what was found after it, is not live in any block after a lock.
/// Regression: The search, the find or the key added of it kept the passphrase after the lock, or it stayed on the screen after its eye closed.
/// Owner: app
#[test]
fn vanity_passphrase_found() {
    use faraday_vanity::Press as V;
    /// The key's own passphrase, and that with the first character that makes its first native
    /// SegWit address start `bc1qq`, worked out outside Faraday (BIP-39, BIP-32 and BIP-84 in
    /// Python's standard library). A character alone is no form to look for in memory.
    const OWN: &str = "Quartz7Lantern";
    const ADDED: &str = "j";
    const FOUND: &str = "Quartz7Lanternj";
    let mut run = Run::tall();
    run.fixtures.randomness_from([0x5a; 32]);
    harness::add_key_with_passphrase(&mut run, WORDS, OWN);
    harness::open_tool(&mut run, faraday_kernel::Tool::Vanity);
    let own = |f: fn(&V) -> bool| keys(move |k| matches!(k, K::Vanity(F::Own(v)) if f(v)));
    for press in [
        own(|v| matches!(v, V::Key(_))),
        own(|v| *v == V::Dial(0)),
        own(|v| *v == V::Script(2)),
    ] {
        run.bring_where(press);
        run.rest();
    }
    run.typed("q");
    run.input(faraday_port::event::Input::Key(
        faraday_port::event::Key::Enter,
    ));
    run.rest();
    harness::watch(&[FOUND.as_bytes()]);
    let show = own(|v| *v == V::Show);
    let drawn = |run: &Run| lines(run).iter().any(|l| l == ADDED);
    run.ink(true);
    assert!(!drawn(&run), "what was found starts hidden");
    run.bring_where(&show);
    harness::understood(&mut run);
    run.rest();
    assert!(drawn(&run), "the eye draws what was found");
    run.bring_where(&show);
    run.rest();
    assert!(!drawn(&run), "what was found is hidden again");
    run.ink(false);
    run.bring_where(own(|v| *v == V::Use));
    run.rest();
    harness::held_now("the found passphrase, of the key added", 0);
    harness::lock(&mut run);
    harness::nothing_live("the found passphrase after a lock");
}

/// The characters of a codex32 string after its `ms1` as the values they stand for.
fn codex32_values(characters: &str) -> Vec<u8> {
    const LIST: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    characters
        .chars()
        .filter_map(|c| LIST.find(c).and_then(|at| u8::try_from(at).ok()))
        .collect()
}

/// Invariant: The characters typed for codex32 shares and the shares they make are not live in any block once the worksheet is cancelled and discarded, nor after a lock with the shares made.
/// Regression: The worksheet put away, or a lock, left the entries or the strings.
/// Owner: app
#[test]
fn codex32_shares_made() {
    use faraday_codex_shares::Press as S;
    /// BIP 93's second vector: shares A and C of the set `name`, 2 of 3, the share D they make and
    /// the secret they share.
    const SHARES: [&str; 4] = [
        "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
        "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn",
        "ms12namedll4f8jlh4e5vdvuldlfxu2jhdnlsm97xvenrxeg",
        "ms12names6xqguzttxkeqnjsjzv4jv3nz5k3kwgsphuh6evw",
    ];
    let sheet = |f: fn(&S) -> bool| keys(move |k| matches!(k, K::CodexShares(s) if f(s)));
    let next = |run: &mut Run| {
        run.bring_where(sheet(|s| *s == S::Next));
        run.rest();
    };
    let mut run = Run::tall();
    run.fixtures.randomness_from([0x5a; 32]);
    let codex32 = faraday_keygen::Start::Make(faraday_forms::Form::Codex32).index();
    for ends in ["Cancel and Discard", "a lock"] {
        harness::open_tool(&mut run, faraday_kernel::Tool::NewKey);
        run.bring_where(keys(move |k| {
            matches!(k, K::KeyGen(F::Own(faraday_keygen::Press::Start(i))) if *i == codex32)
        }));
        run.rest();
        next(&mut run);
        run.typed("name");
        next(&mut run);
        run.bring_where(sheet(|s| *s == S::Way(1)));
        run.rest();
        next(&mut run);
        for share in &SHARES[..2] {
            run.typed_at_once(&share[9..35]);
        }
        // The shares are made as the last character is typed.
        for share in SHARES {
            harness::watch(&[share.as_bytes()]);
        }
        harness::held_now("the shares made", 0);
        if ends != "a lock" {
            let made = harness::copies();
            for share in SHARES {
                harness::watch(&[&codex32_values(&share[9..35])]);
            }
            harness::held_now("the characters typed", made);
        }
        next(&mut run);
        harness::held_now("the shares on the review", 0);
        if ends == "a lock" {
            harness::lock(&mut run);
        } else {
            let cancel = sheet(|s| *s == S::Cancel);
            if !run.draws_where(&cancel) {
                run.touch_where(|p| *p == Press::App(AppPress::More));
                run.rest();
            }
            run.bring_where(&cancel);
            run.rest();
            run.bring_where(sheet(|s| *s == S::Discard));
            run.rest();
        }
        harness::nothing_live(&format!("the shares and their characters after {ends}"));
    }
}

/// Invariant: A secret read by a page's scan stands on the scanner's card and is not live in any block once the scan is cancelled, nor after a lock with the card up.
/// Regression: The scanner kept the text it read after its Cancel or the lock.
/// Owner: app
#[test]
fn scanned_secret_on_its_card() {
    use faraday_scan::Press as S;
    /// A one-time code's setup, which Decode has no use for: its card offers a vault.
    const CODE: &str = "otpauth://totp/Example:ann?secret=JBSWY3DPEHPK3PXPJBSWY3DP&issuer=Example";
    let mut run = Run::tall();
    run.fixtures.camera(&["Camera"]);
    run.rest();
    let checks = |p: &Press| {
        *p == Press::App(AppPress::Open(faraday_device_product::Page::Device(
            faraday_device::Page::Checks(faraday_checks_area::Page::Check),
        )))
    };
    let cancel = harness::device(D::Scan(S::Cancel));
    harness::watch(&[b"JBSWY3DPEHPK3PXPJBSWY3DP"]);
    for ends in ["the scan's Cancel", "a lock"] {
        if ends == "the scan's Cancel" {
            if run.draws_where(checks) {
                run.touch_where(checks);
            } else {
                run.touch_where(harness::device(D::Home(faraday_home::Press::Place(
                    faraday_home::Place::Check,
                ))));
            }
            run.rest();
            run.bring_where(harness::device(D::Checks(
                faraday_checks_area::Press::Check(faraday_kernel::Tool::Decode),
            )));
            run.rest();
        }
        run.bring_where(harness::device(D::Signing(
            faraday_signing_area::Press::Decode(F::Own(faraday_decode::DecodePress::Scan)),
        )));
        run.rest();
        assert!(run.fixtures.camera_running(), "the camera reads");
        run.fixtures.camera_code(CODE.as_bytes());
        run.settle();
        run.rest();
        assert!(
            !run.fixtures.camera_running(),
            "the code stands on its card"
        );
        harness::held_now("the code read", 0);
        if ends == "a lock" {
            harness::lock(&mut run);
        } else {
            run.bring_where(&cancel);
            run.rest();
        }
        harness::nothing_live(&format!("the code read after {ends}"));
    }
}

/// Make a new wallet of one key opened from Home where no key is held, its backup in words: on
/// its key's card.
fn new_wallet(run: &mut Run) {
    use faraday_create::Press as C;
    harness::home(run);
    run.touch_where(harness::device(D::Home(faraday_home::Press::Make)));
    for press in [
        C::Vault(faraday_present::vault_first::VaultPress::No),
        C::Kind(faraday_create::NewKind::NativeSegwit.index()),
        C::Backup(faraday_forms::Form::Words.code()),
    ] {
        run.rest();
        run.bring_where(wallets(
            |w| matches!(w, W::Create(F::Own(c)) if *c == press),
        ));
    }
    run.rest();
}

/// Each press of Back up's board, in order.
fn board(run: &mut Run, presses: &[faraday_backup::board::BoardPress]) {
    use faraday_backup::Press as B;
    for (at, press) in presses.iter().enumerate() {
        let is = wallets(|w| matches!(w, W::Backup(F::Own(B::Board(b))) if **b == *press));
        run.wheel_to(&is);
        if !run.draws_where(&is) {
            panic!("press {at} of the board is not drawn: {}", run.on_screen());
        }
        run.touch_where(&is);
        run.rest();
    }
}

/// Invariant: The entries, the words and the passphrase of a key made on Make a new wallet's card are not live in any block once the creation is cancelled, nor after a lock with them on show.
/// Regression: The card put aside by Cancel, or a lock, left the making's entries, its words or its passphrase pair.
/// Owner: app
#[test]
fn create_key_on_its_card() {
    use faraday_create::Press as C;
    use faraday_key_making::{Press as M, Way};
    use faraday_pass_field::{Press as Pass, Which};
    const TYPED: &str = "Card4711Made";
    /// Fifty rolls, whose SHA-256 is the entropy.
    const ROLLS: &str = "35261436512463152436165243615243516243651243561423";
    let mut run = Run::tall();
    run.fixtures.randomness_from([0x5a; 32]);
    let own = |press: C| wallets(move |w| matches!(w, W::Create(F::Own(c)) if *c == press));
    for (way, entries, ends) in [
        (Way::DiceHashed, ROLLS, "Cancel"),
        (Way::Hex, ENTROPY, "a lock"),
    ] {
        new_wallet(&mut run);
        run.bring_where(own(C::Making(M::Words(12))));
        run.rest();
        if !run.draws_where(own(C::Making(M::Way(way.index())))) {
            run.bring_where(own(C::OtherWays));
            run.rest();
        }
        run.bring_where(own(C::Making(M::Way(way.index()))));
        run.rest();
        let values: Vec<u8> = entries.bytes().map(|b| b - b'0').collect();
        if way == Way::DiceHashed {
            harness::watch(&[&values]);
        }
        drop(values);
        harness::watch(&[entries.as_bytes()]);
        run.typed_at_once(entries);
        harness::held_now("the entries", 0);
        run.bring_where(own(C::Making(M::Finish)));
        run.rest();
        run.ink(true);
        let made = words_drawn(&run);
        assert_eq!(
            made.split(' ').count(),
            12,
            "the words made are drawn: {:?}",
            lines(&run)
        );
        run.ink(false);
        // The entries stay beside the words, in the block that holds the page.
        let entered = harness::copies();
        watch_words(&made);
        drop(made);
        harness::held_now("the words made", entered.saturating_sub(1));
        run.bring_where(own(C::AddPassphrase));
        run.rest();
        let made = harness::copies();
        harness::watch(&[TYPED.as_bytes()]);
        run.bring_where(own(C::Pass(Pass::Box(Which::First))));
        run.typed(TYPED);
        harness::held_now("the passphrase typed", made);
        if ends == "a lock" {
            harness::press_lock(&mut run);
        } else {
            cancel(&mut run);
        }
        harness::nothing_live(&format!("the key made on the card after {ends}"));
    }
}

/// Settings' Set the time answered, where a press opened it: a zone chosen and the time kept.
fn keep_the_time(run: &mut Run) {
    use faraday_settings::Press as S;
    let settings = |f: fn(&S) -> bool| move |p: &Press| matches!(p, Press::Settings(s) if f(s));
    run.bring_where(settings(|s| *s == S::ZoneList(true)));
    run.touch_where(settings(|s| matches!(s, S::Zone(_))));
    run.bring_where(settings(|s| *s == S::Keep));
    run.rest();
}

/// Watches the three private keys of the one Secure Boot record in the vault files `files`: sixteen
/// bytes in the middle of each, its own numbers, past the public ones its certificate prints too.
fn watch_private_keys<'f>(files: impl Iterator<Item = &'f [u8]>) {
    let private: Vec<Vec<u8>> = files
        .flat_map(|file| faraday_testkit::secure_boot_private(file).unwrap_or_default())
        .collect();
    assert_eq!(private.len(), 3, "an owner's three private keys");
    for key in &private {
        let at = key.len() / 2;
        harness::watch(&[&key[at..at + 16]]);
    }
}

/// Invariant: The private keys of a Secure Boot record leave no copy behind their sheet or the enrolment files they sign, and rolls entered on Add randomness are not live in any block once cleared or added; after a lock with the vault open and rolls on the page, neither is.
/// Regression: The keys sheet kept the private keys it signed with, or Add randomness kept the batch after Clear, Add or the lock.
/// Owner: app
#[test]
fn secure_boot_record_and_own_rolls() {
    use faraday_kernel::session::OwnSource;
    use faraday_randomness::Press as R;
    use faraday_secure_boot::Press as B;
    const ROLLS: &str = "352614365124631524361652";
    let file = faraday_testkit::secure_boot_vault().unwrap_or_default();
    let mut run = Run::tall_with(file.clone());
    run.fixtures.randomness_from([0x5a; 32]);
    unlocked(&mut run);
    let sheet = |f: fn(&B) -> bool| keys(move |k| matches!(k, K::SecureBoot(b) if f(b)));
    let own = |f: fn(&R) -> bool| keys(move |k| matches!(k, K::Randomness(r) if f(r)));
    run.bring_where(contents(|c| {
        matches!(c, faraday_vault_contents::Press::Kind(5))
    }));
    run.rest();
    run.bring_where(contents(|c| {
        matches!(c, faraday_vault_contents::Press::Item(_))
    }));
    run.rest();

    let rolls: Vec<u8> = ROLLS.bytes().map(|b| b - b'0').collect();
    harness::watch(&[ROLLS.as_bytes(), &rolls]);
    drop(rolls);
    run.bring_where(sheet(|b| *b == B::Randomness));
    run.rest();
    run.bring_where(own(|r| *r == R::Source(OwnSource::Dice)));
    run.rest();
    for ends in [own(|r| *r == R::Clear), own(|r| *r == R::Add)] {
        run.typed_at_once(ROLLS);
        harness::held_now("the rolls", 0);
        run.bring_where(ends);
        run.rest();
        harness::nothing_live("the rolls cleared or added");
    }
    run.input(faraday_port::event::Input::Back);
    run.rest();

    watch_private_keys(std::iter::once(&file[..]));
    drop(file);
    harness::held_now("the open vault's private keys", 0);
    let in_the_vault = harness::copies();
    let enrol = sheet(|b| *b == B::Enrol);
    harness::hold_where(&mut run, &enrol);
    keep_the_time(&mut run);
    harness::hold_where(&mut run, &enrol);
    harness::no_more_than("the private keys after they signed", in_the_vault);

    run.bring_where(sheet(|b| *b == B::Randomness));
    run.rest();
    let another = own(|r| *r == R::Another);
    if run.draws_where(&another) {
        run.touch_where(&another);
        run.rest();
    } else {
        run.bring_where(own(|r| *r == R::Source(OwnSource::Dice)));
        run.rest();
    }
    run.typed_at_once(ROLLS);
    harness::held_now("the rolls at the lock", in_the_vault);
    harness::lock(&mut run);
    harness::nothing_live("the private keys and the rolls after a lock");
}

/// The Secure Boot keys flow a lock left at its Vaults card, walked by presses until the owner's
/// keys are made and in the open vault. The same randomness each time makes the same keys.
fn secure_boot_keys_made() -> Run {
    use faraday_backup_flow::{Entry, Press as B};
    let mut run = Run::tall_carrying(faraday_port::storage::Carry {
        inbox: Vec::new(),
        outbox: vec![(
            faraday_text::Text::of("test.kdbx"),
            faraday_port::bytes::Bytes::new(faraday_testkit::test_vault().unwrap_or_default()),
        )],
        kept: vec![faraday_backup_flow::test_support::kept_secure_boot_at_vaults()],
    });
    run.fixtures.randomness([7; 32]);
    let own = |f: fn(&B) -> bool| wallets(move |w| matches!(w, W::BackupFlow(F::Own(b)) if f(b)));
    run.bring_where(own(|b| matches!(b, B::UseFile(..))));
    run.typed(faraday_testkit::VAULT_PASSPHRASE);
    run.bring_where(own(|b| matches!(b, B::Unlock(_))));
    run.rest();
    forward(&mut run);
    run.bring_where(own(|b| {
        matches!(b, B::Entry(Entry::Name) | B::EntryAt(Entry::Name, _))
    }));
    run.rest();
    run.typed("Test owner");
    forward(&mut run);
    keep_the_time(&mut run);
    forward(&mut run);
    run
}

/// Invariant: An owner's Secure Boot keys made on the backup flow's Make card, written into the open vault, leave no private key live in any block after a lock.
/// Regression: The job's answer, the flow or the vaults kept the private keys made after the lock.
/// Owner: app
#[test]
fn secure_boot_keys_made_here() {
    // What is made is known only from the vault a first walk seals at its lock; the second walk
    // makes the same keys, with the scan looking for them.
    let mut first = secure_boot_keys_made();
    harness::lock(&mut first);
    let carry = first.fixtures.kept().expect("the lock kept the vault");
    let vaults = carry.outbox.iter();
    let vaults = vaults.filter(|(name, _)| name.as_str().ends_with(".kdbx"));
    watch_private_keys(vaults.map(|(_, bytes)| &bytes.expose()[..]));
    harness::nothing_live("the private keys made, after a lock");
    drop(first);
    let mut run = secure_boot_keys_made();
    harness::held_now("the private keys made", 0);
    harness::lock(&mut run);
    harness::nothing_live("the private keys made, after a lock");
}

/// Invariant: A seed shown on Back up's copy item, as words or as its SeedQR, is drawn only while it is shown: not once hidden, nor once the item is left; no copy beyond the session's own is live once it is hidden, and none after a lock with the SeedQR on show.
/// Regression: The copy item kept the words or the code it was lent after they were hidden, or after the lock.
/// Owner: app
#[test]
fn backup_copy_item_shows_the_seed() {
    use faraday_backup::Press as B;
    use faraday_backup::board::{BoardPress, Thing, Zone};
    use faraday_plan::Item;
    /// The words' numbers on the list, four digits each: their SeedQR.
    const DIGITS: &str = "101209810791018202801228107708041164059800370419";
    let mut run = Run::tall();
    run.fixtures.randomness_from([0x5a; 32]);
    harness::add_key(&mut run, WORDS);
    // Make a wallet beside the key held opens with the key in its slot.
    harness::home(&mut run);
    run.bring_where(kind("faraday-present.MakeWallet"));
    run.rest();
    let own = |f: fn(&B) -> bool| wallets(move |w| matches!(w, W::Backup(F::Own(b)) if f(b)));
    // Make the wallet, It matches, Back up now.
    let plan = own(|b| matches!(b, B::Quick(faraday_backup::QuickPress::Plan)));
    for _ in 0..3 {
        forward(&mut run);
    }
    run.bring_where(&plan);
    run.rest();
    board(
        &mut run,
        &[
            BoardPress::Customize,
            BoardPress::Form(Zone::Paper(0), Thing::Seed(0), 1),
        ],
    );
    forward(&mut run);
    let show = own(|b| *b == B::CopyShow);
    let copy = own(|b| *b == B::Open(Item::Copy(0)));
    let row = own(|b| matches!(b, B::Open(_)));
    let to_the_copy = |run: &mut Run| {
        for _ in 0..8 {
            if run.draws_where(&show) {
                return;
            }
            if run.draws_where(&copy) {
                run.touch_where(&copy);
                run.rest();
            } else if run.draws_where(&row) {
                run.touch_where(&row);
                run.rest();
            } else {
                forward(run);
            }
        }
        panic!("the checklist does not reach the copy item");
    };
    to_the_copy(&mut run);

    harness::watch(&[WORDS.as_bytes()]);
    let kept = harness::copies();
    let drawn = |run: &Run| lines(run).iter().any(|l| l.contains("crucial"));
    run.ink(true);
    assert!(!drawn(&run), "the seed starts hidden");
    run.bring_where(&show);
    harness::understood(&mut run);
    run.rest();
    assert!(drawn(&run), "Show the seed draws its words");
    run.ink(false);
    harness::held_now("the words shown", kept);
    run.bring_where(&show);
    run.rest();
    harness::no_more_than("the words hidden", kept);
    run.bring_where(&show);
    run.rest();
    harness::held_now("the words shown again", kept);
    run.ink(true);
    run.input(faraday_port::event::Input::Back);
    run.rest();
    assert!(!drawn(&run), "the words are drawn after the item was left");
    to_the_copy(&mut run);
    assert!(!drawn(&run), "the words are drawn on the item opened again");
    run.ink(false);

    harness::watch(&[DIGITS.as_bytes(), &code_bits(DIGITS)]);
    let kept = harness::copies();
    run.bring_where(own(|b| *b == B::CopySeedQr));
    harness::understood(&mut run);
    run.rest();
    harness::held_now("the SeedQR shown", kept);
    harness::press_lock(&mut run);
    harness::nothing_live("the seed copied by hand after a lock");
}

/// What the last process's lock kept, for the next to start with.
fn kept_by(run: &Run) -> faraday_port::storage::Carry {
    let kept = run.fixtures.kept().expect("the lock kept the vault");
    let again = |files: &faraday_port::storage::Files| -> faraday_port::storage::Files {
        files
            .iter()
            .map(|(name, bytes)| {
                let bytes = faraday_port::bytes::Bytes::new(bytes.expose().clone());
                (name.clone(), bytes)
            })
            .collect()
    };
    faraday_port::storage::Carry {
        inbox: again(&kept.inbox),
        outbox: again(&kept.outbox),
        kept: again(&kept.kept),
    }
}

/// The device started on the test network, which the wallet of `vault` is of, with that vault in
/// its Outbox: the network chosen in Settings, the lock that follows, and the vault brought in
/// again, as a change of mode keeps no file.
fn on_testnet_with(vault: Vec<u8>) -> Run {
    use faraday_settings::{ModeAsked, Part, Press as S};
    let settings = |f: fn(&S) -> bool| move |p: &Press| matches!(p, Press::Settings(s) if f(s));
    let mut run = Run::tall_with(vault.clone());
    let page = |p: &Press| {
        matches!(
            p,
            Press::App(AppPress::Open(faraday_device_product::Page::Settings(_)))
        )
    };
    if run.draws_where(page) {
        run.touch_where(page);
    } else {
        run.touch_where(harness::device(D::Home(faraday_home::Press::Place(
            faraday_home::Place::Settings,
        ))));
    }
    run.rest();
    for mode in [
        settings(|s| *s == S::OpenCard(Part::Mode)),
        settings(|s| *s == S::ModeSheet),
    ] {
        if run.draws_where(mode) {
            run.touch_where(mode);
            run.rest();
        }
    }
    run.bring_where(settings(|s| *s == S::ModeAsk(ModeAsked::Testnet)));
    run.touch_where(harness::device(D::Power(faraday_power::Press::Lock)));
    run.rest();
    assert!(run.ended(), "the change of network locks the device");
    let name = faraday_text::Text::of("test.kdbx");
    let carry = faraday_port::storage::Carry {
        outbox: vec![(name, faraday_port::bytes::Bytes::new(vault))],
        ..kept_by(&run)
    };
    drop(run);
    Run::tall_carrying(carry)
}

/// The Back up of the kept plan's wallet begun, its vault open: the plan's board.
fn at_the_kept_plan(run: &mut Run) {
    run.touch_where(|p| {
        *p == Press::App(AppPress::Open(faraday_device_product::Page::Device(
            faraday_device::Page::Wallets(faraday_wallets_area::Page::WalletsStart),
        )))
    });
    run.rest();
    run.bring_where(wallets(|w| {
        matches!(w, W::Wallets(faraday_wallets::Press::Open(_)))
    }));
    run.rest();
    run.bring_where(wallets(|w| {
        matches!(
            w,
            W::Wallets(faraday_wallets::Press::Act {
                act: faraday_wallets::Act::BackUp,
                ..
            })
        )
    }));
    run.rest();
}

/// The kept plan's wallet opened from its vault, its Back up begun, and the checklist's item of the
/// seeds' files opened; `seedqr`, with the seed copied on paper as a SeedQR too, which the
/// checklist has done first.
fn at_the_seeds_files(run: &mut Run, seedqr: bool) {
    use faraday_backup::Press as B;
    use faraday_backup::board::{BoardPress, Chip, Thing, Zone};
    unlocked(run);
    at_the_kept_plan(run);
    let item = |item| wallets(move |w| matches!(w, W::Backup(F::Own(B::Open(i))) if *i == item));
    if seedqr {
        board(
            run,
            &[
                BoardPress::Customize,
                BoardPress::OpenList,
                BoardPress::Chip(Chip::List(Thing::Seed(0))),
                BoardPress::MenuTo(Zone::Paper(0)),
                BoardPress::Form(Zone::Paper(0), Thing::Seed(0), 1),
            ],
        );
    }
    forward(run);
    if seedqr {
        // The template printed, then the copy's words typed back.
        run.bring_where(item(faraday_plan::Item::Templates));
        run.rest();
        forward(run);
        forward(run);
        run.typed_at_once(&["bacon"; 24].join(" "));
    }
    let seeds = item(faraday_plan::Item::SeedFiles);
    let make = faraday_strings::EN.item_action_make;
    run.ink(true);
    for _ in 0..4 {
        if lines(run).iter().any(|l| l == make) {
            break;
        }
        if run.draws_where(&seeds) {
            run.touch_where(&seeds);
            run.rest();
        } else {
            forward(run);
        }
    }
    assert!(
        lines(run).iter().any(|l| l == make),
        "the seeds' files are to make: {:?}",
        lines(run)
    );
    run.ink(false);
}

/// The files Back up makes of test key 1 ("bacon" 24 times): its words, and its SeedQR's picture
/// as the kit draws it.
fn seed_files() -> [(&'static str, Vec<u8>); 2] {
    let c = faraday_app_test::test_compute();
    let en = &faraday_strings::EN;
    let words =
        faraday_keys::words::from_seedqr_digits("0138".repeat(24).as_bytes(), Language::English);
    let words = words.unwrap_or_else(|_| panic!("the test key's SeedQR digits"));
    let code = faraday_codec::seedqr::encode_seedqr(c, &words);
    let code = code.unwrap_or_else(|_| panic!("the test key's SeedQR"));
    let title = faraday_text::Text::fill(en.secrets_seed, &["9a6a2580"]);
    let line = faraday_text::Text::fill(en.secrets_words_secret, &["24"]);
    let picture = faraday_draw::picture::labelled_png(c, &code, &title, &[line.as_str()]);
    [
        ("-words.txt", ["bacon"; 24].join(" ").into_bytes()),
        ("-seedqr.png", picture.expose().clone()),
    ]
}

/// The seeds' file of the form at `form` on the Secret out sheet offered, cancelled, offered again
/// and let out, then a lock.
fn seed_file_let_out(form: usize) {
    let mut run = on_testnet_with(faraday_testkit::files_plan_vault().unwrap_or_default());
    run.fixtures.randomness_from([0x5a; 32]);
    at_the_seeds_files(&mut run, form == 1);
    harness::watch(&[&seed_files()[form].1]);
    let kept = harness::copies();
    forward(&mut run);
    harness::held_now("the file on the sheet", kept);
    run.bring_where(secrets(faraday_secrets::Press::Cancel));
    run.rest();
    harness::no_more_than("the file after the sheet's Cancel", kept);
    forward(&mut run);
    // The words alone are one file, with no form to choose.
    let choice = secrets(faraday_secrets::Press::Form(form));
    if form > 0 {
        run.bring_where(&choice);
        run.rest();
    }
    save_unprotected(&mut run);
    harness::held_now("the file in the Outbox", kept);
    harness::press_lock(&mut run);
    let [words, picture] = seed_files();
    let (end, bytes) = if form == 0 { words } else { picture };
    harness::only_in_the_outbox(&mut run, "the seed's file after a lock", &[end], bytes);
}

/// Invariant: A seed's words file offered by Back up on the Secret out sheet leaves no copy once the sheet is cancelled; let out, the words are after a lock in that file of the Outbox alone.
/// Regression: The backup, the sheet or what the lock keeps of the backup held the seed's words beside its file.
/// Owner: app
#[test]
fn backup_seed_words_let_out() {
    seed_file_let_out(0);
}

/// Invariant: The picture of a seed's SeedQR offered by Back up on the Secret out sheet leaves no copy once the sheet is cancelled; let out, it is after a lock in that file of the Outbox alone.
/// Regression: The backup, the sheet or what the lock keeps of the backup held the picture beside its file.
/// Owner: app
#[test]
fn backup_seedqr_picture_let_out() {
    seed_file_let_out(1);
}

/// The kept plan of `vault`, a codex32 string of whose key is `typed` where the vault alone does not
/// load it, walked to Lock and write, the hold of each of its `holds` secret files
/// held, and the lock that asks for: `form` is in the Outbox's file whose name ends with `end` alone.
fn let_out_to_a_stick(vault: Vec<u8>, typed: Option<&str>, holds: usize, end: &str, form: Vec<u8>) {
    use faraday_backup::{PlainPress, Press as B};
    let own = |press: B| wallets(move |w| matches!(w, W::Backup(F::Own(b)) if *b == press));
    let mut run = on_testnet_with(vault);
    run.fixtures.randomness_from([0x5a; 32]);
    unlocked(&mut run);
    // An unlock does not gather the open vaults' codex32 strings yet: one typed has the vault's
    // complete it.
    if let Some(string) = typed {
        harness::add_codex32_key(&mut run, string);
    }
    at_the_kept_plan(&mut run);
    forward(&mut run);
    let templates = own(B::Open(faraday_plan::Item::Templates));
    if run.draws_where(&templates) {
        // The template printed, then the paper copy's words typed back.
        run.touch_where(&templates);
        run.rest();
        forward(&mut run);
        forward(&mut run);
        run.typed_at_once(&["bacon"; 24].join(" "));
    } else {
        // With nothing on paper the list begins at its envelopes.
        run.bring_where(own(B::Open(faraday_plan::Item::Envelopes)));
        run.rest();
    }
    let last = faraday_strings::EN.backup_flow_lock_and_write;
    run.ink(true);
    for _ in 0..5 {
        if lines(&run).iter().any(|l| l == last) {
            break;
        }
        forward(&mut run);
    }
    assert!(
        lines(&run).iter().any(|l| l == last),
        "the plan is at Lock and write: {:?}",
        lines(&run)
    );
    run.ink(false);
    harness::watch(&[&form]);
    let kept = harness::copies();
    forward(&mut run);
    harness::no_more_than("the file before its hold", kept);
    for _ in 0..holds {
        assert!(!run.ended(), "nothing locks before the last hold");
        harness::hold_where(&mut run, own(B::Plain(PlainPress::Hold)));
    }
    for _ in 0..40 {
        if run.ended() {
            break;
        }
        run.settle();
        run.rest();
    }
    if !run.ended() {
        panic!("Lock and write did not lock: {}", run.on_screen());
    }
    harness::only_in_the_outbox(&mut run, "a stick's file after the lock", &[end], form);
}

/// Invariant: A SeedQR's picture and the words that a backup plan keeps on sticks, each let out by its own hold at Lock and write, are after its lock in their files of the Outbox alone.
/// Regression: The backup, its hold or what the lock keeps of the backup held the seed beside the stick's file.
/// Owner: app
#[test]
fn backup_seed_let_out_to_its_sticks() {
    for ((_, form), end) in seed_files().into_iter().zip([".txt", ".png"]) {
        let vault = faraday_testkit::place_seeds_vault().unwrap_or_default();
        let name = if end == ".txt" { "seed" } else { "seedqr" };
        let_out_to_a_stick(vault, None, 2, &format!("{name}-9a6a2580{end}"), form);
    }
}

/// Invariant: A passphrase that a backup plan keeps on a stick, let out by its hold at Lock and write, is after its lock in that file of the Outbox alone.
/// Regression: The backup, its hold or what the lock keeps of the backup held the passphrase beside the stick's file.
/// Owner: app
#[test]
fn backup_passphrase_let_out_to_its_stick() {
    let (vault, passphrase, fp) =
        faraday_testkit::place_passphrase_vault().unwrap_or_else(|e| panic!("the vault: {e:?}"));
    let file = format!("passphrase-{}.txt", fp.to_lowercase());
    let_out_to_a_stick(vault, None, 1, &file, passphrase.as_bytes().to_vec());
}

/// Invariant: A codex32 string that a backup plan keeps on a stick, as text or as its Codex32QR, let out by its own hold at Lock and write, is after its lock in that file of the Outbox alone.
/// Regression: The backup, its hold or what the lock keeps of the backup held the string or its picture beside the stick's file.
/// Owner: app
#[test]
fn backup_codex32_strings_let_out_to_their_sticks() {
    let vault =
        || faraday_testkit::place_strings_vault().unwrap_or_else(|e| panic!("the vault: {e:?}"));
    let (_, [text, drawn]) = vault();
    let c = faraday_app_test::test_compute();
    let picture = faraday_present::wallet_files::codex32qr_png(c, drawn, b'c');
    let picture = picture.expect("the string's Codex32QR").expose().clone();
    for (end, form) in [("-a.txt", text.as_bytes().to_vec()), ("-c.png", picture)] {
        let_out_to_a_stick(vault().0, Some(text), 2, end, form);
    }
}
