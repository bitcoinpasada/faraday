//! The scanner sheet's state: a code read is named, refused or put together as `main`'s scanner
//! did, and the card, its ways and a lock behave as a person using the scanner would notice.

use faraday_app_test::{TestView, seen, test_compute};
use faraday_kernel::{AtLock, ScanFor};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_qr::bbqr::{self, Error as Bbqr};
use faraday_qr::{Refusal, specter};

use crate::{
    Around, Fed, Kind, Msg, Note, Pasted, Press, State, VaultWay, Way, Which, Whole, Why, asked,
    secret_kind, update,
};

/// BIP 39's first test vector.
const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                     abandon abandon about";
/// A checksum that fails: twelve times the first word.
const BAD_WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                         abandon abandon abandon";
const SEEDQR: &str = "000000000000000000000000000000000000000000000003";
/// BIP 32's first test vector, the master private key.
const XPRV: &str = "xprv9s21ZrQH143K3QTDL4LXw2F7HEK3wJUD2nW2nRk4stbPy6cq3jPPqjiChkVvvNKmPGJxWUtg6LnF5kejMRNNU3TGtRBeJgk33yuGBxrMPHi";
const WIF: &str = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";
const NSEC: &str = "nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5";
/// BIP 93's test vector 1 (the secret) and vector 2's second string (a share).
const CODEX32_SECRET: &str = "ms10testsxxxxxxxxxxxxxxxxxxxxxxxxxx4nzvca9cmczlw";
const CODEX32_SHARE: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
/// A published SLIP-39 share (20 words).
const SLIP39: &str = "shadow pistol academic always adequate wildlife fancy gross oasis cylinder mustang wrist rescue view short owner flip making coding armed";
/// A hex seed line: 32 bytes written as 64 hex digits.
const XPUB: &str = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
const HEX_LINE: &str = "abababababababababababababababababababababababababababababababab";
/// An aezeed LND's own code made (`tools/vectors/aezeed`).
const AEZEED: &str = "ability liquid travel stem barely drastic pact cupboard apple thrive morning oak feature tissue couch old math inform success suggest drink motion know royal";
const OTPAUTH: &str = "otpauth://totp/Mail:me?secret=JBSWY3DPEHPK3PXP&issuer=Mail";

fn feed(state: &mut State, ask: ScanFor, text: &str) -> Fed {
    state.feed(test_compute(), ask, text.as_bytes())
}

fn whole(fed: Fed) -> Whole {
    match fed {
        Fed::Whole(w) => w,
        other => panic!("expected a whole code, got {other:?}"),
    }
}

fn refused(fed: Fed) -> Why {
    match fed {
        Fed::Refused(why) => why,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// Invariant: Each secret a code can be is named by its own kind (a seed, a SeedQR, a private key, a codex32 string and its share, a SLIP-39 share, a Nostr key, a silent payments spend key, an LND aezeed, a seed's `ur:` code, a TOTP setup code, vault entries, words that are no seed), and hex digits, a sentence and an address are not secrets.
/// Regression: A seed is filed as text, or an ordinary line is called a key.
/// Owner: app
#[test]
fn each_secret_a_code_can_be_is_named_by_its_kind() {
    let c = test_compute();
    for (text, kind) in [
        (WORDS, Kind::SeedWords),
        (BAD_WORDS, Kind::BadChecksum),
        (SEEDQR, Kind::SeedQr),
        (XPRV, Kind::Xprv),
        (WIF, Kind::Wif),
        (NSEC, Kind::Nostr),
        (CODEX32_SECRET, Kind::Codex32Secret),
        (CODEX32_SHARE, Kind::Codex32Share),
        (SLIP39, Kind::Slip39Share),
        (OTPAUTH, Kind::Totp),
        (AEZEED, Kind::Aezeed),
        ("sp(spspend1qexample)", Kind::SpendKey),
        ("UR:CRYPTO-SEED/OYADGD", Kind::UrSeed),
        ("Title: Mail\nPassword: hunter2", Kind::Entries),
    ] {
        assert_eq!(secret_kind(c, text.as_bytes()), Some(kind), "{text}");
    }
    // A CompactSeedQR is 16 bytes no text kind took.
    assert_eq!(secret_kind(c, &[0xFA; 16]), Some(Kind::CompactSeedQr));
    for text in [
        "lunch at noon",
        "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq",
        &"ab".repeat(32),
    ] {
        assert_eq!(secret_kind(c, text.as_bytes()), None, "{text}");
    }
}

/// Invariant: A scan for a file names a seed or a key and never takes it, a scan for a key takes it whole, Home's Scan takes a seed and a share to route and still refuses a private key, and Sign a message's scan takes 16 bytes of text as the message.
/// Regression: A seed read for a file is filed, or a key scan refuses the seed it was opened for.
/// Owner: app
#[test]
fn a_scan_names_a_secret_it_does_not_take_and_takes_the_one_it_was_asked_for() {
    let mut s = State::new();
    for (text, kind) in [(WORDS, Kind::SeedWords), (WIF, Kind::Wif)] {
        let why = refused(feed(&mut s, ScanFor::File, text));
        assert_eq!(why, Why::Secret(kind));
    }
    assert_eq!(
        whole(feed(&mut s, ScanFor::Key, WORDS)).kind(),
        Kind::SeedWords
    );
    assert_eq!(whole(feed(&mut s, ScanFor::Key, WIF)).kind(), Kind::Wif);
    // Spend from a backup's scan routes a seed, a share and an xprv; a WIF is named and refused.
    for (text, kind) in [
        (WORDS, Kind::SeedWords),
        (CODEX32_SHARE, Kind::Codex32Share),
        (XPRV, Kind::Xprv),
    ] {
        assert_eq!(whole(feed(&mut s, ScanFor::Any, text)).kind(), kind);
    }
    assert_eq!(
        refused(feed(&mut s, ScanFor::Any, WIF)),
        Why::Secret(Kind::Wif)
    );
    // Sixteen bytes of text that no kind takes are a message, but a key written as text is not.
    let sixteen = "sixteen letters!";
    assert_eq!(sixteen.len(), 16);
    assert_eq!(
        whole(feed(&mut s, ScanFor::Message, sixteen)).kind(),
        Kind::Text
    );
    assert_eq!(
        refused(feed(&mut s, ScanFor::Message, XPRV)),
        Why::Secret(Kind::Xprv)
    );
}

/// Invariant: A whole code that is no secret is named for what it is, in the capitals a code is often made in too: an address, a payment request, a silent payment address, an invoice, a web address, labels, a file in Faraday's envelope, hex digits as text, text.
/// Regression: An address or an invoice in capitals is shown as plain text, a hash is taken for a key, or an envelope's file is read as what is inside it.
/// Owner: app
#[test]
fn a_whole_code_is_named_for_what_it_is() {
    let packed = faraday_qr::envelope::pack("a.txt", b"bc1q", "file").expect("an envelope");
    let envelope = String::from_utf8(packed).expect("text");
    let mut s = State::new();
    for (text, kind) in [
        ("BC1QAR0SRRR7XFKVY5L643LYDNW9RE59GTZZWF5MDQ", Kind::Address),
        (
            "BITCOIN:BC1QAR0SRRR7XFKVY5L643LYDNW9RE59GTZZWF5MDQ",
            Kind::PaymentRequest,
        ),
        ("SP1QQGSTE7K9HX0QFTG6QMWLKQ", Kind::SilentAddress),
        ("LNBC1PVJLUEZPP5QQQSYQ", Kind::Invoice),
        ("https://example.org/a", Kind::Web),
        (r#"{"type":"addr","ref":"x"}"#, Kind::Labels),
        (envelope.as_str(), Kind::File),
        (HEX_LINE, Kind::Text),
        ("a few words that name nothing", Kind::Text),
    ] {
        let read = whole(feed(&mut s, ScanFor::Any, text)).kind();
        assert_eq!(read, kind, "{text}");
    }
}

/// The texts of a BBQr transfer of `text`, in parts of `part` bytes.
fn bbqr_parts(text: &str, part: usize) -> Vec<Text> {
    bbqr::encode('U', text.as_bytes(), part).expect("a BBQr transfer")
}

/// Invariant: A BBQr transfer is put together over several codes, the line says how far it is, and the whole text comes out once the last part is read; a part read twice counts once; a part of another transfer is refused, drops the one under way and the next transfer is read whole.
/// Regression: A transfer in parts is lost between codes, a part of another transfer is mixed in, or a refused set leaves the scan stuck.
/// Owner: app
#[test]
fn a_bbqr_transfer_is_put_together_and_refuses_what_does_not_belong() {
    let long = "the quick brown fox jumps over the lazy dog ".repeat(12);
    let parts = bbqr_parts(&long, 120);
    assert!(parts.len() >= 3, "{}", parts.len());
    let mut s = State::new();
    assert!(matches!(
        feed(&mut s, ScanFor::Text, &parts[0]),
        Fed::Waiting
    ));
    assert!(s.in_parts());
    assert!(matches!(
        s.note(),
        Some(Note::Progress(p)) if p.what == Which::Bbqr && p.have == 1 && p.total == parts.len()
    ));
    let _ = feed(&mut s, ScanFor::Text, &parts[0]);
    assert!(matches!(s.note(), Some(Note::Progress(p)) if p.have == 1));
    // A part of another transfer is refused and the one under way is dropped.
    let other = bbqr_parts(&"another text, a different one ".repeat(20), 100);
    assert_eq!(
        refused(feed(&mut s, ScanFor::Text, &other[1])),
        Why::Qr(Refusal::Bbqr(Bbqr::OtherTransfer))
    );
    assert!(!s.in_parts());
    // The next good transfer is read, to its end.
    let mut last = Fed::Waiting;
    for p in &other {
        last = feed(&mut s, ScanFor::Text, p);
    }
    assert_eq!(
        whole(last).bytes(),
        "another text, a different one ".repeat(20).as_bytes()
    );
    // The first transfer, read again from its start, is whole too.
    let mut last = Fed::Waiting;
    for p in &parts {
        last = feed(&mut s, ScanFor::Text, p);
    }
    assert_eq!(whole(last).bytes(), long.as_bytes());
}

/// Invariant: A transfer read in part counts as a secret on its way for as long as its parts are kept, camera or none, since what it is cannot be told yet; a lock drops them.
/// Regression: The parts kept after the camera closed counted as nothing held, so the process read clean and a stick was handed out over them (main a12df9536).
/// Owner: app
#[test]
fn a_transfer_read_in_part_is_held_as_a_secret() {
    use faraday_kernel::AtLock;
    let mut s = State::new();
    assert!(!s.holds().typed);
    let parts = bbqr_parts(&"the quick brown fox ".repeat(20), 120);
    let _ = feed(&mut s, ScanFor::Any, &parts[0]);
    assert!(s.holds().typed);
    s.hide();
    assert!(s.holds().typed, "a hide keeps the parts");
    s.at_lock();
    assert!(!s.holds().any());
}

/// Invariant: Specter's numbered parts are put together in whatever order they come and read as written, white space at a cut included.
/// Regression: A numbered transfer is trimmed part by part, and loses the space at a cut (main 3c1f1d940).
/// Owner: app
#[test]
fn numbered_parts_are_put_together() {
    let text = "descriptor text that is cut into numbered parts, spaces kept at the cut ";
    let parts = specter::encode(text, 20);
    assert!(parts.len() >= 3);
    let mut s = State::new();
    let mut last = Fed::Waiting;
    for p in parts.iter().rev() {
        last = feed(&mut s, ScanFor::Text, p);
    }
    assert_eq!(whole(last).bytes(), text.as_bytes());
}

/// Invariant: A UR in parts is read to its end and comes out whole; a part of another message starts that message in place of the one being read, and a text that starts as a UR and is no part of one is refused and leaves the message being read as it was.
/// Regression: A new UR animation keeps the previous one's parts, or a stray text empties the one being read (main 6b7c05050).
/// Owner: app
#[test]
fn a_ur_in_parts_is_read_and_a_new_message_replaces_the_old() {
    let message = "ur bytes text carried in parts ".repeat(8);
    let mut one = faraday_codec::ur::Encoder::bytes(message.as_bytes(), 24).expect("encoder");
    let mut two = faraday_codec::ur::Encoder::bytes(
        b"another message entirely, in parts too, longer than one",
        24,
    )
    .expect("encoder");
    let mut s = State::new();
    assert!(matches!(
        feed(&mut s, ScanFor::Text, &one.next_part()),
        Fed::Waiting
    ));
    let first = match s.note() {
        Some(Note::Progress(p)) => p.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(first.what, Which::Ur);
    // Not a part of a UR: refused, and the first message stays.
    assert_eq!(
        refused(feed(&mut s, ScanFor::Text, "ur:bytes/not-a-part")),
        Why::NotAPart
    );
    assert!(s.in_parts());
    // A part of another message starts that one.
    assert!(matches!(
        feed(&mut s, ScanFor::Text, &two.next_part()),
        Fed::Waiting
    ));
    assert_eq!(s.note(), Some(&Note::NewUr));
    let mut last = Fed::Waiting;
    for _ in 0..200 {
        last = feed(&mut s, ScanFor::Text, &two.next_part());
        if matches!(last, Fed::Whole(_)) {
            break;
        }
    }
    assert_eq!(
        whole(last).bytes(),
        b"another message entirely, in parts too, longer than one"
    );
}

/// The vault file the tests' owner holds.
fn file() -> faraday_kernel::FileId {
    faraday_kernel::FileId::minted(3)
}

/// What the owner knows around a code, for the tests: a vault's file held, and named.
fn around() -> Around {
    Around {
        vault: VaultWay::Unlock(file(), Text::of("Vault")),
        vault_open: true,
        signs_messages: true,
        ..Around::none()
    }
}

/// Invariant: The read card names the ways over for what was read: a seed loads, a share goes to its form with a line saying which share, a private key sweeps, a setup code goes into the open vault or makes one first, text can be kept, noted in an open vault and signed as a message, and text is masked behind an eye.
/// Regression: A card offers a way that does not take what was read, or shows unrecognised text unmasked (main 87ac43fd0).
/// Owner: app
#[test]
fn the_card_offers_the_ways_that_take_what_was_read() {
    let c = test_compute();
    let mut s = State::new();
    let mut ways = |ask: ScanFor, text: &str, around: &Around| {
        let w = whole(feed(&mut s, ask, text));
        crate::Card::of(c, w, text.as_bytes().to_vec(), around.clone())
    };
    let a = around();
    assert_eq!(ways(ScanFor::Key, WORDS, &a).ways(), &[Way::Key]);
    assert_eq!(ways(ScanFor::Key, WIF, &a).ways(), &[Way::Sweep]);
    let share = ways(ScanFor::Key, CODEX32_SHARE, &a);
    assert_eq!(share.ways(), &[Way::Share]);
    assert_eq!(share.facts().len(), 1);
    assert_eq!(
        ways(ScanFor::Any, OTPAUTH, &a).ways(),
        &[Way::Unlock(file(), Text::of("Vault"))]
    );
    let none = Around {
        vault: VaultWay::Make,
        ..around()
    };
    let made = ways(ScanFor::Any, OTPAUTH, &none);
    assert_eq!(made.ways(), &[Way::MakeVault]);
    assert!(made.not_kept());
    let text = ways(ScanFor::Any, "an ordinary note kept", &a);
    assert_eq!(text.ways(), &[Way::Keep, Way::Note, Way::SignMessage]);
    assert_eq!(text.masked(), Some(("an ordinary note kept", false)));
    // The seed check never loads a key line.
    let check = Around {
        seed_check: true,
        ..around()
    };
    assert!(ways(ScanFor::Key, XPRV, &check).ways().is_empty());
    assert_eq!(ways(ScanFor::Key, XPRV, &a).ways(), &[Way::Key]);
}

/// Invariant: A setup code's card says its issuer and account and never its secret, and a PSBT's how many inputs it spends and the wallet they are of.
/// Regression: The card said a kind alone, so two setup codes or two PSBTs could not be told apart before one was taken.
/// Owner: app
#[test]
fn the_card_says_which_setup_code_or_psbt_it_is() {
    use crate::Fact;
    let facts = |code: &[u8]| {
        let w = whole(State::new().feed(test_compute(), ScanFor::Wallet, code));
        let around = Around {
            spends_from: Some(Text::of("Savings")),
            ..around()
        };
        let card = crate::Card::of(test_compute(), w, code.to_vec(), around);
        card.facts().to_vec()
    };
    let setup = "otpauth://totp/Bank:ann?secret=JBSWY3DPEHPK3PXP&issuer=Bank";
    assert_eq!(
        facts(setup.as_bytes()),
        [Fact::Totp(Text::of("Bank"), Text::of("ann"))]
    );
    let psbt = include_str!("../../../../tools/vectors/psbt/bump-core-original.psbt").trim();
    let line = facts(psbt.as_bytes());
    assert!(matches!(
        line.as_slice(),
        [Fact::Psbt(1.., Some(wallet))] if wallet.as_str() == "Savings"
    ));
}

/// Invariant: A flow's scan for one public kind puts a seed on the card, whose way loads it with its bytes as read (a CompactSeedQR's entropy too), and names a secret that has no way over.
/// Regression: A seed read at a spend's PSBT scan was refused on the line, or a CompactSeedQR carded there reached the seed sheet with its bytes changed.
/// Owner: app
#[test]
fn a_flows_scan_for_one_kind_cards_a_seed() {
    let entropy: Vec<u8> = (0..16).map(|n| 0xf0 | n).collect();
    for ask in [
        ScanFor::Psbt,
        ScanFor::Wallet,
        ScanFor::Xpub(1),
        ScanFor::Address,
        ScanFor::Invoice,
    ] {
        for code in [WORDS.as_bytes(), &entropy] {
            let w = whole(State::new().feed(test_compute(), ask, code));
            assert_eq!(w.bytes(), code);
            let card = crate::Card::of(test_compute(), w, code.to_vec(), around());
            assert_eq!(card.ways(), &[Way::Key]);
        }
        let electrum =
            "wild father tree among universe such mobile favorite target dynamic credit identify";
        let fed = feed(&mut State::new(), ask, electrum);
        assert!(matches!(fed, Fed::Refused(_)), "{ask:?}");
    }
}

/// Invariant: Text is signed as a message by the code's own bytes, white space at its ends kept, and a code whose own bytes are no text is offered no signing, whatever was read of it.
/// Regression: The card took the text as read, trimmed and with each bad byte replaced, so a message other than the one scanned was signed.
/// Owner: app
#[test]
fn a_message_is_the_codes_own_bytes() {
    let sign = |code: &[u8]| {
        let mut s = State::new();
        let w = whole(s.feed(test_compute(), ScanFor::Psbt, code));
        s.show(test_compute(), w, around());
        let at = s
            .card()?
            .ways()
            .iter()
            .position(|w| *w == Way::SignMessage)?;
        let view = TestView::device().with_selftest_passed();
        let _ = seen(update(&mut s, Msg::Press(Press::Go(at)), &view.ctx()));
        s.take_gone().map(|gone| gone.own().to_vec())
    };
    let own = b"an ordinary note kept \n";
    assert_eq!(sign(own).as_deref(), Some(&own[..]));
    assert_eq!(sign(b"an ordinary note kept \xff"), None);
}

/// Invariant: A Krux code said not to be encrypted keeps the ways text has around it: a note in the open vault, a message to sign.
/// Regression: The code was carded again as if nothing stood around it, with Keep in Files alone.
/// Owner: app
#[test]
fn a_code_said_not_encrypted_keeps_the_ways_around_it() {
    let sealed = faraday_testkit::krux_code(b"inside", "krux test", b"id").expect("it is sealed");
    let text = faraday_codec::kef::base43_encode(&sealed);
    let mut s = State::new();
    let w = whole(s.feed(test_compute(), ScanFor::Psbt, text.as_bytes()));
    s.show(test_compute(), w, around());
    let view = TestView::device().with_selftest_passed();
    assert_eq!(
        s.card().map(crate::Card::ways),
        Some(&[Way::NotEncrypted, Way::Open][..])
    );
    let _ = seen(update(&mut s, Msg::Press(Press::Go(0)), &view.ctx()));
    assert_eq!(
        s.card().map(crate::Card::ways),
        Some(&[Way::Keep, Way::Note, Way::SignMessage][..])
    );
}

fn code(text: &str) -> Bytes {
    Bytes::new(text.as_bytes().to_vec())
}

/// Invariant: A way over that loads a key is not taken while a stick is in: the card stays and says nothing; with the stick out it is taken and the code goes with it. Scan again is refused while a stick is in.
/// Regression: A seed is loaded or the camera turned on while a stick is attached (main 12f84b7ea, 3c1f1d940).
/// Owner: app
#[test]
fn a_key_is_not_loaded_nor_the_camera_turned_on_with_a_stick_in() {
    let mut s = State::new();
    let fed = feed(&mut s, ScanFor::Key, WORDS);
    s.show(test_compute(), whole(fed), around());
    let stick = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    let cx = stick.ctx();
    let _ = seen(update(&mut s, Msg::Press(Press::Go(0)), &cx));
    assert!(s.card().is_some());
    assert!(s.take_gone().is_none());
    let _ = seen(update(&mut s, Msg::Press(Press::Again), &cx));
    assert!(s.card().is_some());
    assert!(!s.take_again());
    let out = TestView::device().with_selftest_passed();
    let cx = out.ctx();
    let _ = seen(update(&mut s, Msg::Press(Press::Go(0)), &cx));
    let gone = s.take_gone().expect("the way taken");
    assert_eq!(gone.way, Way::Key);
    assert_eq!(gone.code(), WORDS.as_bytes());
}

/// Invariant: Text on the card shown by its eye goes behind it again when the idle warning hides secrets, the card still standing.
/// Regression: The hide reaches a secret kind's card alone, and text that may be a secret stays on the screen.
/// Owner: app
#[test]
fn a_hide_shuts_the_cards_eye() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut s = State::new();
    let fed = feed(&mut s, ScanFor::Any, "an ordinary note kept");
    s.show(test_compute(), whole(fed), around());
    let shown = |s: &State| s.card().and_then(|c| c.masked()).map(|(_, open)| open);
    let _ = seen(update(&mut s, Msg::Press(Press::Eye), &cx));
    assert_eq!(shown(&s), Some(true));
    s.hide();
    assert_eq!(shown(&s), Some(false));
}

/// Invariant: A lock drops the scan whole: the card and the code on it, the last single code, the parts of a transfer under way and the line, and the scan holds nothing after it.
/// Regression: A seed read by the scanner is still in the app's state after a lock (main f50a487bb).
/// Owner: app
#[test]
fn a_lock_drops_what_the_scan_holds() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut s = State::new();
    let fed = feed(&mut s, ScanFor::Key, WORDS);
    s.show(test_compute(), whole(fed), around());
    let parts = bbqr_parts(&"a transfer under way ".repeat(20), 100);
    let _ = seen(update(
        &mut s,
        Msg::Code {
            code: code(&parts[0]),
            ask: ScanFor::Text,
        },
        &cx,
    ));
    assert!(s.in_parts());
    assert!(s.card().is_some());
    assert!(s.holds().typed);
    s.at_lock();
    assert!(s.card().is_none());
    assert!(!s.in_parts());
    assert!(s.read().progress().is_none());
    assert_eq!(s.holds(), faraday_kernel::Holds::NONE);
}

/// Invariant: A scan begun afresh starts a new transfer from nothing: the parts and the line of the one before are gone.
/// Regression: A new animation keeps the last one's parts (main f50a487bb).
/// Owner: app
#[test]
fn a_new_scan_starts_afresh() {
    let view = TestView::device();
    let mut s = State::new();
    let mut one = faraday_codec::ur::Encoder::bytes(&b"x".repeat(200), 24).expect("encoder");
    let _ = feed(&mut s, ScanFor::Text, &one.next_part());
    let _ = feed(&mut s, ScanFor::Text, &bbqr_parts(&"y".repeat(400), 100)[0]);
    assert!(s.in_parts());
    let _ = seen(update(&mut s, Msg::Begin, &view.ctx()));
    assert!(!s.in_parts());
    assert_eq!(s.note(), None);
}

/// Invariant: A code is said to be too fine once three passes of the whole frame in a row see it so and read nothing; a reduced copy does not count, and a pass that reads or sees it large enough starts the count again.
/// Regression: A reduced copy, fine because it is small, says "too fine" for a code the camera can read (main f50a487bb, 6b7c05050).
/// Owner: app
#[test]
fn a_code_is_too_fine_after_three_whole_passes_in_a_row() {
    let view = TestView::device();
    let said = |passes: &[(bool, bool, u16)]| {
        let mut s = State::new();
        for &(read, whole, module_tenths) in passes {
            let pass = Msg::Pass {
                read,
                whole,
                module_tenths,
            };
            let _ = seen(update(&mut s, pass, &view.ctx()));
        }
        s.note() == Some(&Note::TooFine)
    };
    let (fine, reduced, read, large) = (
        (false, true, 10),
        (false, false, 10),
        (true, false, 10),
        (false, true, 40),
    );
    assert!(said(&[fine, reduced, fine, fine]));
    assert!(!said(&[reduced, reduced, reduced, fine, fine]));
    assert!(!said(&[fine, fine, read, fine]));
    assert!(!said(&[fine, fine, large, fine]));
}

/// Invariant: A public key with a secret beside it, in any form Faraday names (a private key copied in groups of four, a Nostr key, a WIF, an aezeed, an Electrum seed a word a line), is the secret whole: a scan names it as holding one and holds nothing of it after, and a file of it is one with a secret.
/// Regression: A key file holding a private key is carded as an ordinary account key, or one with a Nostr key beside it is filed as public and kept over a lock (main 7b969df98, efdfc236a).
/// Owner: app
#[test]
fn a_file_with_secret_text_beside_it_is_named_not_carded() {
    let key = "xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";
    let groups: Vec<&str> = XPRV
        .as_bytes()
        .chunks(4)
        .filter_map(|g| std::str::from_utf8(g).ok())
        .collect();
    let mut s = State::new();
    // LND's own aezeed and an Electrum seed fail BIP-39's checksum; a Nostr key and a WIF are one
    // line.
    let nsec = "nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5";
    let wif = "L1aW4aubDFB7yfras2S1mN3bqg9nwySY8nkoLmJebSLD5BWv3ENZ";
    let electrum =
        "wild father tree among universe such mobile favorite target dynamic credit identify";
    for beside in [
        groups.join("\n"),
        nsec.to_owned(),
        format!("my other key: {nsec}"),
        format!("WIF: {wif}"),
        AEZEED.to_owned(),
        electrum.replace(' ', "\n"),
    ] {
        let file = format!("{key}\n{beside}\n");
        for ask in [ScanFor::Any, ScanFor::Psbt, ScanFor::Xpub(1)] {
            assert_eq!(
                refused(feed(&mut s, ask, &file)),
                Why::HoldsSecret,
                "{beside}"
            );
            assert!(!s.holds().typed, "the refused code is wiped");
        }
        assert_eq!(
            crate::classify(test_compute(), "key.txt", file.as_bytes()),
            faraday_kernel::session::FileKind::KeyWithSecret,
            "so a file brought by a stick is held as one: {beside}"
        );
    }
    assert_eq!(
        whole(feed(&mut s, ScanFor::Any, key)).kind(),
        Kind::AccountKey
    );
}

fn pasted(s: &mut State, ask: ScanFor, text: &str) -> Fed {
    s.paste(test_compute(), ask, text.as_bytes())
}

/// Invariant: Paste says nothing when the clipboard is empty; refuses and names a seed's words, a SeedQR, a private key and a share on a scan that loads no seed, and only a private key on one that does; a seed pasted as words in capitals and with extra white space is taken as scanned words.
/// Regression: A pasted seed reaches a flow that takes none, or a scanner that loads a seed refuses the words a person pasted.
/// Owner: app
#[test]
fn paste_refuses_a_secret_by_name_and_takes_a_seed_where_one_is_loaded() {
    let mut s = State::new();
    assert!(matches!(pasted(&mut s, ScanFor::Any, "  \n"), Fed::Waiting));
    assert_eq!(s.note(), Some(&Note::NothingToPaste));
    let refused = |fed: Fed| match fed {
        Fed::Refused(Why::Pasted(p)) => Some(p),
        _ => None,
    };
    assert_eq!(
        refused(pasted(&mut s, ScanFor::File, WORDS)),
        Some(Pasted::Words)
    );
    assert_eq!(
        refused(pasted(&mut s, ScanFor::File, SEEDQR)),
        Some(Pasted::SeedQr)
    );
    assert_eq!(
        refused(pasted(&mut s, ScanFor::File, CODEX32_SHARE)),
        Some(Pasted::Share)
    );
    for ask in [ScanFor::File, ScanFor::Key, ScanFor::Any] {
        assert_eq!(refused(pasted(&mut s, ask, WIF)), Some(Pasted::PrivateKey));
        assert_eq!(refused(pasted(&mut s, ask, XPRV)), Some(Pasted::PrivateKey));
    }
    let shouted = format!("  {}\n", WORDS.to_uppercase().replace(' ', "  "));
    let Fed::Whole(w) = pasted(&mut s, ScanFor::Key, &shouted) else {
        panic!("a seed pasted on a key scan is taken");
    };
    assert_eq!(w.bytes(), WORDS.as_bytes());
    assert_eq!(w.kind(), Kind::SeedWords);
    assert!(matches!(
        pasted(&mut s, ScanFor::Address, "a note"),
        Fed::Whole(_)
    ));
}

/// Invariant: A scan for a file or an address never takes a secret of any kind into its flow: a codex32 string or share, a SLIP-39 share, a setup code, seed words beside a note, and a share inside other text are each refused by name or carded with their ways.
/// Regression: A scan for a file or an address hands a share, a setup code or a seed up to the asker as plain text.
/// Owner: app
#[test]
fn a_file_or_address_scan_takes_no_secret_of_any_kind() {
    let words_beside = format!("# my seed\n{WORDS}");
    let sig = format!("H{}=", "A".repeat(86));
    // A signed message (address, signature, message) whose body is a share.
    let share_inside =
        format!("bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq\n{sig}\n{CODEX32_SHARE}");
    for ask in [ScanFor::File, ScanFor::Address] {
        for text in [
            CODEX32_SECRET,
            CODEX32_SHARE,
            SLIP39,
            OTPAUTH,
            words_beside.as_str(),
            share_inside.as_str(),
        ] {
            let mut s = State::new();
            match feed(&mut s, ask, text) {
                Fed::Refused(_) => {}
                Fed::Whole(w) => assert!(
                    !asked(ask, w.kind()),
                    "{ask:?} would take {:?} of {text:?}",
                    w.kind()
                ),
                Fed::Waiting => panic!("{text:?} waits"),
            }
        }
    }
}

/// Invariant: Paste on Sweep's scan takes a WIF, and refuses a seed's words and a private key that is no WIF.
/// Regression: Sweep's Paste refuses the key it is for, as every other scan's does, or takes any private key.
/// Owner: app
#[test]
fn sweeps_paste_takes_a_wif_and_no_other_secret() {
    let mut s = State::new();
    let taken = whole(pasted(&mut s, ScanFor::Sweep, WIF));
    assert_eq!(taken.kind(), Kind::Wif);
    for (text, why) in [(WORDS, Pasted::Words), (XPRV, Pasted::PrivateKey)] {
        let got = refused(pasted(&mut s, ScanFor::Sweep, text));
        assert_eq!(got, Why::Pasted(why));
    }
}

/// BIP 32's test vector 1, its m/0H: an extended private key below the master.
const XPRV_CHILD: &str = "xprv9uHRZZhk6KAJC1avXpDAp4MDc3sQKNxDiPvvkX8Br5ngLNv1TxvUxt4cV1rGL5hj6KCesnDYUhd7oWgT11eZG7XnxHrnYeSvkzY7d2bhkJ7";

/// Invariant: A scanned extended private key, a master key or one below it, is read as the xprv form whole and goes to that form, which loads or refuses it, from a key scan and Home's Scan alike, and its card loads it only when it is one bare key; a scanned code of 64 hex digits is text on those scans, never the hex seed form and never a key loaded.
/// Regression: A scanned xprv is loaded by the seed path or refused before its form can name why, or 64 hex digits (a transaction id, a file hash) are taken as a master seed (main 5d815e0ec).
/// Owner: app
#[test]
fn a_scanned_xprv_goes_to_its_form_and_hex_is_never_a_seed() {
    use crate::{Route, loads_a_key};
    use faraday_forms::Form;

    let c = test_compute();
    let a = around();
    for ask in [ScanFor::Key, ScanFor::Any] {
        for xprv in [XPRV, XPRV_CHILD] {
            let mut s = State::new();
            let w = whole(feed(&mut s, ask, xprv));
            assert_eq!(w.kind(), Kind::Xprv, "{ask:?}");
            assert_eq!(w.kind().route(), Route::Line(Form::Xprv));
            assert!(!w.kind().seed());
            assert!(loads_a_key(ask, w.kind()), "{ask:?}");
            assert_eq!(
                crate::Card::of(c, w, Vec::new(), a.clone()).ways(),
                &[Way::Key]
            );
        }
        // A key inside a descriptor is named, but its card does not load it.
        let mut s = State::new();
        let w = whole(feed(&mut s, ask, &format!("wpkh({XPRV}/0/*)")));
        assert_eq!(w.kind(), Kind::Xprv, "{ask:?}");
        assert!(
            crate::Card::of(c, w, Vec::new(), a.clone())
                .ways()
                .is_empty()
        );
        let mut s = State::new();
        let w = whole(feed(&mut s, ask, HEX_LINE));
        assert_eq!(w.kind(), Kind::Text, "{ask:?}");
        assert!(!loads_a_key(ask, w.kind()));
        assert!(
            !crate::Card::of(c, w, Vec::new(), a.clone())
                .ways()
                .contains(&Way::Key)
        );
    }
}

/// Invariant: A paperkey's code in its raw form goes up to Scan the paperkey byte for byte as read, one that does not check included, and every other scan names it a paperkey and keeps nothing.
/// Regression: The code was read as text, which changed each byte that is no UTF-8, so a right paperkey was refused by its CRC and Files' scan did not name it.
/// Owner: app
#[test]
fn a_raw_paperkey_goes_up_as_read_and_only_to_its_own_scan() {
    let raw = include_bytes!("../../../../tools/vectors/paperkey/faraday-key.raw");
    let mut wrong = raw.to_vec();
    wrong[40] ^= 1;
    let mut s = State::new();
    for code in [raw.as_slice(), &wrong] {
        let w = whole(s.feed(test_compute(), ScanFor::Paperkey, code));
        assert_eq!(w.bytes(), code);
    }
    for ask in [ScanFor::File, ScanFor::Home] {
        let why = refused(s.feed(test_compute(), ask, raw));
        assert_eq!(why, Why::Secret(Kind::Paperkey));
    }
}

/// Invariant: A Compact SeedQR goes up as the bytes the camera read, to a scan that loads a seed and to a backup copy's check: entropy that is no text, and entropy that is text with white space at its edges.
/// Regression: The code goes up as its lossy or trimmed text, so another seed is loaded or a right copy never matches.
/// Owner: app
#[test]
fn a_compact_seedqr_goes_up_as_the_bytes_read() {
    // A 12-word seed's Compact SeedQR, worked out from the BIP-39 word list outside Faraday
    // ("leader kingdom glass bitter cart office mammal goose muscle enlist again crucial").
    let binary = [
        0x7e, 0x8f, 0x55, 0x8b, 0x8b, 0x62, 0x31, 0x33, 0x21, 0xab, 0x24, 0x91, 0x89, 0x58, 0x12,
        0x9a,
    ];
    let text = b" 14 characters \n";
    assert_eq!(text.len(), 16);
    for ask in [ScanFor::Key, ScanFor::Home, ScanFor::CheckCopy] {
        for code in [&binary, text] {
            let w = whole(State::new().feed(test_compute(), ask, code));
            assert_eq!(w.kind(), Kind::CompactSeedQr, "{ask:?}");
            assert_eq!(w.bytes(), code, "{ask:?}");
        }
    }
}

/// The CBOR of the account key `XPUB`'s key is at `m/48h/0h/0h/2h` of `9a6a2580`, as SeedSigner
/// shows one.
fn account_cbor() -> Vec<u8> {
    use faraday_bip::bitcoin::bip32::{ChildNumber, DerivationPath, Xpub};
    let path: DerivationPath = "48h/0h/0h/2h".parse().expect("a path");
    let steps: Vec<ChildNumber> = path.into_iter().copied().collect();
    let mut xpub: Xpub = XPUB.parse().expect("a key");
    xpub.depth = 4;
    xpub.parent_fingerprint = [1, 2, 3, 4].into();
    xpub.child_number = steps[3];
    faraday_qr::registry::account_cbor([0x9a, 0x6a, 0x25, 0x80], &steps, &xpub, false)
}

/// Invariant: A `ur:crypto-account` code of one account key is a code Faraday shows as public, in either case; the same code with a private key in it, or with a name beside the key that the reader passes over, is not, and neither is a seed's code, words in a `ur:bytes` code, a type the scanner does not read, or a part of a longer code.
/// Regression: The code was asked for as plain text, which no `ur:` text is, so the Outbox refused the picture of a key's own account code.
/// Owner: app
#[test]
fn a_ur_is_public_only_as_one_account_key() {
    let public = |text: &str| crate::public_code(test_compute(), text.as_bytes());
    let ur = |kind: &str, cbor: &[u8]| faraday_codec::ur::encode_single(kind, cbor);
    let cbor = account_cbor();
    let own = ur("crypto-account", &cbor);
    assert!(public(&own));
    assert!(public(&own.to_ascii_uppercase()), "as a code holds it");

    // The key's map: its tag, four members, then member 3, the key's 33 bytes.
    let map = cbor
        .windows(7)
        .position(|w| w == [0xd9, 0x01, 0x2f, 0xa4, 0x03, 0x58, 0x21])
        .expect("the key's map");
    let mut private = cbor.clone();
    private[map + 7] = 0;
    assert!(!public(&ur("crypto-account", &private)), "a private key");
    // The map is the last thing in the code: a name (member 9) goes at its end.
    let mut named = cbor.clone();
    named[map + 3] = 0xa5;
    named.extend([0x09, 0x78, WORDS.len() as u8]);
    named.extend(WORDS.as_bytes());
    let read = faraday_qr::registry::read("crypto-account", &named);
    assert!(
        matches!(read, Ok(Some(_))),
        "the reader passes the name over"
    );
    assert!(!public(&ur("crypto-account", &named)), "a seed as its name");

    let mut seed = vec![0xa1, 0x01, 0x50];
    seed.extend([7; 16]);
    assert!(!public(&ur("crypto-seed", &seed)));
    let mut words = vec![0x58, WORDS.len() as u8];
    words.extend(WORDS.as_bytes());
    assert!(!public(&ur("bytes", &words)));
    assert!(!public(&ur("crypto-other", &cbor)), "a type not read");
    let mut parts = faraday_codec::ur::Encoder::bytes(&b"x".repeat(200), 24).expect("encoder");
    assert!(!public(&parts.next_part()), "a part");
}

/// Invariant: A PGP public key and a detached signature, as GnuPG armours them, are codes Faraday shows as public; a private key block, a block with text after it and a public key whose user ID is a seed's words are not.
/// Regression: The Outbox refused the picture of a GPG key's or a signature's own code, so Save picture wrote nothing.
/// Owner: app
#[test]
fn a_pgp_public_key_and_a_signature_are_public_codes() {
    use faraday_crypto::Zeroizing;
    let public = |bytes: &[u8]| crate::public_code(test_compute(), bytes);
    assert!(public(include_bytes!(
        "../../../../tools/vectors/paperkey/gpg-default.asc"
    )));
    assert!(public(include_bytes!(
        "../../../../tools/vectors/release-sums/SHA256SUMS.asc"
    )));
    let named = |user: &str| {
        let made = faraday_keys::gpg::create(
            &Zeroizing::new([0x11; 32]),
            &Zeroizing::new([0x22; 32]),
            1_700_000_000,
            Text::of(user),
            0,
        );
        faraday_pgp::armor(faraday_pgp::Armor::PublicKey, &made.certificate)
    };
    let own = named("Ann <ann@example.org>");
    assert!(public(own.as_bytes()));
    let private = own.replace("PUBLIC KEY", "PRIVATE KEY");
    assert!(!public(private.as_bytes()), "a private key block");
    let more = format!("{}\nA line after the block.\n", own.as_str());
    assert!(!public(more.as_bytes()), "text after the block");
    assert!(!public(named(WORDS).as_bytes()), "a seed as the user ID");
}

/// Invariant: A code is public when it is an address or a payment request whose checksum holds and that says nothing secret beside it, in either kind of address: a key or a seed's words after their first letters, in a label, in a parameter no reader knows or over two parameters, is none.
/// Regression: `bitcoin:` or `sp1` before a key made the code public, so its picture went to the Outbox with no hold.
/// Owner: app
#[test]
fn a_key_behind_an_addresss_first_letters_is_no_public_code() {
    let c = test_compute();
    let public = |text: &str| crate::public_code(c, text.as_bytes());
    let address = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4";
    let silent = "sp1qqgste7k9hx0qftg6qmwlkqtwuy6cycyavzmzj85c6qdfhjdpdjtdgqjuexzk6murw56suy3e0rd2cgqvycxttddwsvgxe2usfpxumr70xc9pkqwv";
    for text in [
        address.to_owned(),
        silent.to_owned(),
        format!("bitcoin:{address}"),
        format!("bitcoin:?sp={silent}"),
        format!("bitcoin:{address}?amount=0.1&label=Rent%20for%20May&wallet=Savings"),
    ] {
        assert!(public(&text), "{text}");
    }
    let hex = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    let plus = WORDS.split_whitespace().collect::<Vec<_>>().join("+");
    let (half, rest) = plus.split_at(48);
    for text in [
        format!("bitcoin:{XPRV}"),
        format!("bitcoin:{WIF}"),
        format!("bitcoin:{hex}"),
        format!("bitcoin:{WORDS}"),
        format!("sp1{XPRV}"),
        format!("bitcoin:{address}?label={WIF}"),
        format!("bitcoin:{address}?message={hex}"),
        format!("bitcoin:{address}?label={plus}"),
        format!("bitcoin:{address}?label={half}&message={rest}"),
        format!("bitcoin:{address}?x={NSEC}"),
        format!("bitcoin:{address}?{WIF}="),
        format!("{}q", &address[..address.len() - 1]),
    ] {
        assert!(!public(&text), "{text}");
    }
}

/// Invariant: Transfer's Receive alone keeps what no scan reads: a private key's and a seed's `ur:` code as the CBOR it carried and marked a secret, a type Faraday does not read as its CBOR, and a file with secret text beside a key marked a secret; every other asker refuses each of them as it did.
/// Regression: A private `crypto-hdkey` or `ur:seed` was saved to Downloads without the hold once its CBOR no longer showed a key (main 620d45068).
/// Owner: app
#[test]
fn receive_keeps_what_every_other_scan_refuses_and_marks_a_secret() {
    let ur = |kind: &str, cbor: &[u8]| faraday_codec::ur::encode_single(kind, cbor);
    let mut seed = vec![0xa1, 0x01, 0x50];
    seed.extend([7; 16]);
    let mut private = account_cbor();
    let map = private
        .windows(7)
        .position(|w| w == [0xd9, 0x01, 0x2f, 0xa4, 0x03, 0x58, 0x21])
        .expect("the key's map");
    private[map + 7] = 0;
    let groups: Vec<&str> = XPRV
        .as_bytes()
        .chunks(4)
        .filter_map(|g| std::str::from_utf8(g).ok())
        .collect();
    let beside = format!("{XPUB}\n{}\n", groups.join("\n"));
    let cases = [
        (ur("crypto-seed", &seed), "cbor", true),
        (ur("crypto-account", &private), "cbor", true),
        (ur("crypto-other", &[0x01]), "cbor", false),
        (Text::of(&beside), "txt", true),
    ];
    for (code, ext, secret) in &cases {
        let kept = whole(feed(&mut State::new(), ScanFor::Transfer, code));
        assert_eq!(
            (kept.ext(), kept.secret()),
            (*ext, *secret),
            "{}",
            code.as_str()
        );
        for ask in [ScanFor::Home, ScanFor::Any, ScanFor::File, ScanFor::Wallet] {
            let _ = refused(feed(&mut State::new(), ask, code));
        }
    }
}

/// Invariant: The read card of a Krux code names its version, its id and its count, whatever the count; one above what Krux writes is said to be.
/// Regression: The line about a high count took the version's place, so the card of such a code did not say which version it is.
/// Owner: app
#[test]
fn a_krux_codes_card_names_its_version_at_any_count() {
    use crate::Fact;
    let mut code = faraday_testkit::krux_code(b"inside", "krux test", b"id").expect("it is sealed");
    let facts = |code: &[u8]| {
        let whole = whole(State::new().feed(test_compute(), ScanFor::Any, code));
        crate::Card::of(test_compute(), whole, code.to_vec(), around())
            .facts()
            .to_vec()
    };
    let [
        Fact::KruxVersion(20, _),
        Fact::KruxId(id),
        Fact::KruxCount(_),
    ] = &facts(&code)[..]
    else {
        panic!("{:?}", facts(&code))
    };
    // The header is the id's length, the id, the version and three bytes of the count.
    code[4..7].copy_from_slice(&[0x09, 0x27, 0xc0]);
    assert_eq!(
        facts(&code),
        [
            Fact::KruxVersionId(20, id.clone()),
            Fact::KruxCount(600_000),
            Fact::KruxHigh
        ]
    );
}

/// Invariant: What a Krux code held is a file for Files only where it is public and no address on chain: an account key, an invoice, a silent payments address, labels and a web address are, and an address, a payment request to one, plain text, a private key, a code still sealed, and an account key or a link with a secret beside it are not.
/// Regression: An export with a seed or a private key beside its account key has the kind of a plain key, and was put in Files with the secret in it.
/// Owner: app
#[test]
fn only_a_public_kind_a_code_held_is_a_file() {
    let c = test_compute();
    let sealed = faraday_testkit::krux_code(b"inside", "krux test", b"id").expect("it is sealed");
    let with_wif = format!("{XPUB}\n{WIF}\n");
    let with_words = format!("{XPUB}\n{WORDS}\n");
    // A private key written in groups of four, which no line shows whole.
    let groups: Vec<&str> = XPRV
        .as_bytes()
        .chunks(4)
        .filter_map(|g| std::str::from_utf8(g).ok())
        .collect();
    let with_groups = format!("{XPUB}\n{}\n", groups.join("\n"));
    for held in [
        XPUB,
        "lnbc1pvjluezpp5qqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqypqdpl2pkx2ctnv5sxxmmwwd5kgetjypeh2ursdae8g6twvus8g6rfwvs8qun0dfjkxaq",
        "sp1qqgste7k9hx0qftg6qmwlkqtwuy6cycyavzmzj85c6qdfhjdpdjtdgqjuexzk6murw56suy3e0rd2cgqvycxttddwsvgxe2usfpxumr70xc9pkqwv",
        r#"{"type":"addr","ref":"bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq","label":"rent"}"#,
        "https://example.com/watch",
    ] {
        let file = crate::opened_file(c, held.as_bytes()).expect(held);
        assert_eq!(file.data.expose(), held.as_bytes());
    }
    let link = format!("https://example.com/watch\n{WORDS}\n");
    for held in [
        "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq".as_bytes(),
        "bitcoin:bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq?amount=0.1".as_bytes(),
        b"a plain note of no kind",
        link.as_bytes(),
        WIF.as_bytes(),
        XPRV.as_bytes(),
        WORDS.as_bytes(),
        &sealed,
        with_wif.as_bytes(),
        with_words.as_bytes(),
        with_groups.as_bytes(),
    ] {
        assert!(
            crate::opened_file(c, held).is_none(),
            "{:?}",
            crate::opened_kind(c, held)
        );
    }
}

/// Invariant: A picture's codes are files only where every one is read to its end: a transfer whose parts are all there is one file, an address is passed over, and a part that no other completes, a part of another transfer among whole ones, a seed and a share make it none.
/// Regression: A second UR replaced the one under way without a word, so a picture with a part of a seed's code beside a wallet's was kept across a lock as all public.
/// Owner: app
#[test]
fn a_picture_is_files_only_where_every_code_is_read_to_its_end() {
    let files = |codes: &[&str]| {
        let codes: Vec<Vec<u8>> = codes.iter().map(|t| t.as_bytes().to_vec()).collect();
        crate::picture_files(test_compute(), &codes).map(|f| f.len())
    };
    let ur = |text: &[u8]| {
        let mut encoder = faraday_codec::ur::Encoder::bytes(text, 24).expect("encoder");
        [(); 3].map(|()| encoder.next_part())
    };
    let one = ur(b"a public text carried in three parts, sixty bytes or so long");
    let two = ur(b"b another text carried in three parts, sixty bytes or so too");
    let single = faraday_codec::ur::encode_single("bytes", b"\x43abc");
    let address = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
    assert_eq!(files(&[&one[1], &one[0], address, &one[2]]), Some(1));
    assert_eq!(files(&[&one[0], &one[1]]), None, "a part missing");
    assert_eq!(files(&[&one[0], &single]), None, "a whole one replaces it");
    let mixed = [&one[0], &two[0], &two[1], &two[2]].map(|t| t.as_str());
    assert_eq!(files(&mixed), None, "another in parts replaces it");
    for secret in [WORDS, SLIP39, "sixteen letters!"] {
        assert_eq!(files(&[XPUB, secret]), None, "{secret}");
    }
}

/// Invariant: A printed sheet's text holds a secret where a line has one, or a seed's words or a SLIP-39 share run over its lines however they are cut; a sheet of a split wallet holds none, and text that is no sheet is taken as one that does.
/// Regression: A share printed four words to a line, or a seed one numbered word to a line, is passed as public and printed with no hold.
/// Owner: app
#[test]
fn a_secret_cut_over_a_sheets_lines_is_found() {
    let sheet = |lines: &str| {
        let text = format!("faraday-sheet 1\nkind: share\nname: Joint\n{lines}\n");
        crate::sheet_holds_secret(test_compute(), &text)
    };
    let cut = |text: &str, n: usize| {
        let words: Vec<&str> = text.split_whitespace().collect();
        let lines: Vec<String> = words.chunks(n).map(|c| c.join(" ")).collect();
        lines.join("\n")
    };
    let numbered: Vec<String> = (1..)
        .zip(WORDS.split(' '))
        .map(|(n, w)| format!("{n}. {w}"))
        .collect();
    assert!(!sheet(&format!(
        "line: Policy: 2 of 3\nline: 0F056943: {XPUB}"
    )));
    for secret in [
        format!("note: {WIF}"),
        cut(SLIP39, 7),
        cut(SLIP39, 4),
        numbered.join("\n"),
    ] {
        assert!(sheet(&secret), "{secret}");
    }
    assert!(crate::sheet_holds_secret(test_compute(), "a plain text"));
}
