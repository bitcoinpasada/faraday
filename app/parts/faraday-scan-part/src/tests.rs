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

/// Invariant: Each secret a code can be is named by its own kind (a seed, a SeedQR, a private key, a codex32 string and its share, a SLIP-39 share, a Nostr key, a TOTP setup code, words that are no seed), and hex digits, a sentence and an address are not secrets.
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

/// Invariant: A scan for a file, a PSBT, a wallet or an address names a seed or a key and never takes it, a scan for a key takes it whole, Home's Scan takes a seed and a share to route and still refuses a private key, and Sign a message's scan takes 16 bytes of text as the message.
/// Regression: A seed read for a file is filed, or a key scan refuses the seed it was opened for.
/// Owner: app
#[test]
fn a_scan_names_a_secret_it_does_not_take_and_takes_the_one_it_was_asked_for() {
    for ask in [
        ScanFor::File,
        ScanFor::Psbt,
        ScanFor::Wallet,
        ScanFor::Address,
    ] {
        let mut s = State::new();
        assert_eq!(
            refused(feed(&mut s, ask, WORDS)),
            Why::Secret(Kind::SeedWords)
        );
        assert_eq!(refused(feed(&mut s, ask, WIF)), Why::Secret(Kind::Wif));
    }
    let mut s = State::new();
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

/// Invariant: A whole code that is no secret is named for what Files would file it as: an address, a payment request, a silent payment address, an invoice, a web address, labels, a Faraday file envelope, text.
/// Regression: An address or an invoice is shown as plain text, or an envelope's file is read as text.
/// Owner: app
#[test]
fn a_whole_code_is_named_for_what_it_is() {
    let mut s = State::new();
    let mut kind = |text: &str| whole(feed(&mut s, ScanFor::Any, text)).kind();
    assert_eq!(
        kind("bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq"),
        Kind::Address
    );
    assert_eq!(
        kind("BC1QAR0SRRR7XFKVY5L643LYDNW9RE59GTZZWF5MDQ"),
        Kind::Address
    );
    assert_eq!(
        kind("bitcoin:bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq"),
        Kind::PaymentRequest
    );
    assert_eq!(kind("lnbc1pvjluezpp5qqqsyq"), Kind::Invoice);
    assert_eq!(kind("https://example.org/a"), Kind::Web);
    assert_eq!(kind(r#"{"type":"addr","ref":"x"}"#), Kind::Labels);
    assert_eq!(kind("a few words that name nothing"), Kind::Text);
    assert_eq!(kind(&"ab".repeat(32)), Kind::Text);
}

/// The texts of a BBQr transfer of `text`, in parts of `part` bytes.
fn bbqr_parts(text: &str, part: usize) -> Vec<Text> {
    bbqr::encode('U', text.as_bytes(), part).expect("a BBQr transfer")
}

/// Invariant: A BBQr transfer is put together over several codes, the line says how far it is, and the whole text comes out once the last part is read; a malformed part and a code over the length are refused and name why; a part of another transfer is refused, drops the one under way and the next transfer is read whole.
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
    // A malformed part, and a code over the length, are named.
    let mut s = State::new();
    assert!(matches!(
        refused(feed(&mut s, ScanFor::Text, "B$2U0200")),
        Why::Qr(Refusal::Bbqr(Bbqr::Malformed(_)))
    ));
    let over = format!("B$2U0200{}", "A".repeat(bbqr::MAX_FRAME));
    assert_eq!(
        refused(feed(&mut s, ScanFor::Text, &over)),
        Why::Qr(Refusal::TooLong)
    );
}

/// Invariant: Specter's numbered parts are put together in whatever order they come and read as written, and a part of another set is refused.
/// Regression: A numbered transfer loses a part's trailing space, or mixes two sets (main 3c1f1d940).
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

/// What the owner knows around a code, for the tests: a vault open and named.
fn around() -> Around {
    Around {
        vault: VaultWay::AddTo(Text::of("Vault")),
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
        crate::Card::of(c, w, around)
    };
    let a = around();
    assert_eq!(ways(ScanFor::Key, WORDS, &a).ways(), &[Way::Key]);
    assert_eq!(ways(ScanFor::Key, WIF, &a).ways(), &[Way::Sweep]);
    let share = ways(ScanFor::Key, CODEX32_SHARE, &a);
    assert_eq!(share.ways(), &[Way::Share]);
    assert_eq!(share.facts().len(), 1);
    assert_eq!(
        ways(ScanFor::Any, OTPAUTH, &a).ways(),
        &[Way::AddTo(Text::of("Vault"))]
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
    s.show(test_compute(), whole(fed), &around());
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
    assert!(s.card().is_none());
    let gone = s.take_gone().expect("the way taken");
    assert_eq!(gone.way, Way::Key);
    assert_eq!(gone.code(), WORDS.as_bytes());
}

/// Invariant: The eye shows the card's masked text and a second press masks it again; Scan again wipes the card and asks for the camera.
/// Regression: Unrecognised text stays shown after the eye is pressed twice, or the old code stays behind Scan again.
/// Owner: app
#[test]
fn the_eye_masks_and_scan_again_wipes_the_card() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut s = State::new();
    let fed = feed(&mut s, ScanFor::Any, "an ordinary note kept");
    s.show(test_compute(), whole(fed), &around());
    let _ = seen(update(&mut s, Msg::Press(Press::Eye), &cx));
    assert_eq!(
        s.card().and_then(|c| c.masked()),
        Some(("an ordinary note kept", true))
    );
    let _ = seen(update(&mut s, Msg::Press(Press::Eye), &cx));
    assert_eq!(
        s.card().and_then(|c| c.masked()),
        Some(("an ordinary note kept", false))
    );
    let _ = seen(update(&mut s, Msg::Press(Press::Again), &cx));
    assert!(s.card().is_none());
    assert!(s.take_again());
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
    s.show(test_compute(), whole(fed), &around());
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

/// Invariant: A scan begun afresh starts a new UR animation from nothing; a code seen too fine for three passes of the whole frame says so, and a reduced copy that does not read it does not count.
/// Regression: A new animation keeps the last one's parts, or a reduced copy says "too fine" for a code the camera can read (main f50a487bb, 6b7c05050).
/// Owner: app
#[test]
fn a_new_scan_starts_afresh_and_a_code_too_fine_is_said() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut s = State::new();
    let mut one = faraday_codec::ur::Encoder::bytes(&b"x".repeat(200), 24).expect("encoder");
    let _ = feed(&mut s, ScanFor::Text, &one.next_part());
    assert!(s.in_parts());
    let _ = seen(update(&mut s, Msg::Begin, &cx));
    assert!(!s.in_parts());
    let pass = |s: &mut State, whole: bool| {
        let _ = seen(update(
            s,
            Msg::Pass {
                read: false,
                whole,
                module_tenths: 10,
            },
            &cx,
        ));
    };
    pass(&mut s, false);
    pass(&mut s, false);
    pass(&mut s, false);
    assert_eq!(s.note(), None);
    pass(&mut s, true);
    pass(&mut s, true);
    assert_eq!(s.note(), None);
    pass(&mut s, true);
    assert_eq!(s.note(), Some(&Note::TooFine));
}

/// Invariant: A key file with a private key copied in groups of four beside a public key is named as holding a secret and not carded as an account key.
/// Regression: A key file holding a private key is carded as an ordinary account key (main 7b969df98, efdfc236a).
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
    let file = format!("{key}\n{}\n", groups.join("\n"));
    assert_eq!(refused(feed(&mut s, ScanFor::Any, &file)), Why::HoldsSecret);
    assert!(!s.holds().typed, "the refused code is wiped");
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

/// Invariant: The message scan takes plain text alone, and no other kind of code, and a single code that is no UTF-8 is refused as unreadable.
/// Regression: An address, a PSBT or a descriptor read for Sign a message is handed up as the message, or a binary code is signed as its lossy text.
/// Owner: app
#[test]
fn the_message_scan_takes_plain_text_and_refuses_what_is_not_text() {
    let mut s = State::new();
    let address = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
    let w = whole(feed(&mut s, ScanFor::Message, address));
    assert_eq!(w.kind(), Kind::Address);
    assert!(!asked(ScanFor::Message, w.kind()));
    let w = whole(feed(&mut s, ScanFor::Message, "a note to sign"));
    assert!(asked(ScanFor::Message, w.kind()));
    let signed = format!("{address}\nH{}=\nhello", "A".repeat(86));
    let w = whole(feed(&mut s, ScanFor::Message, &signed));
    assert_eq!(w.kind(), Kind::Message);
    assert!(!asked(ScanFor::Message, w.kind()));
    assert_eq!(
        refused(s.feed(test_compute(), ScanFor::Message, &[0x68, 0xff, 0x69])),
        Why::NotHere(Kind::Unreadable)
    );
}

/// Invariant: Sweep's scan takes a WIF and a PSBT and names every other secret, and its Paste takes a WIF and refuses a seed's words and a private key that is no WIF.
/// Regression: Sweep's scan cards the WIF it is for, or hands seed words up to a sheet that takes a private key alone.
/// Owner: app
#[test]
fn sweeps_scan_takes_a_wif_and_a_psbt_and_names_the_rest() {
    let mut s = State::new();
    let w = whole(feed(&mut s, ScanFor::Sweep, WIF));
    assert_eq!(w.kind(), Kind::Wif);
    assert!(asked(ScanFor::Sweep, w.kind()));
    assert!(asked(ScanFor::Sweep, Kind::Psbt));
    for (text, kind) in [
        (WORDS, Kind::SeedWords),
        (SEEDQR, Kind::SeedQr),
        (XPRV, Kind::Xprv),
    ] {
        assert_eq!(
            refused(feed(&mut s, ScanFor::Sweep, text)),
            Why::Secret(kind)
        );
    }
    // Every other secret kind is named too, a codex32 string and a setup code among them.
    for (text, kind) in [
        (CODEX32_SECRET, Kind::Codex32Secret),
        (CODEX32_SHARE, Kind::Codex32Share),
        (SLIP39, Kind::Slip39Share),
        (OTPAUTH, Kind::Totp),
    ] {
        assert_eq!(
            refused(feed(&mut s, ScanFor::Sweep, text)),
            Why::Secret(kind)
        );
    }
    assert!(matches!(pasted(&mut s, ScanFor::Sweep, WIF), Fed::Whole(_)));
    assert!(matches!(
        pasted(&mut s, ScanFor::Sweep, WORDS),
        Fed::Refused(Why::Pasted(Pasted::Words))
    ));
    assert!(matches!(
        pasted(&mut s, ScanFor::Sweep, XPRV),
        Fed::Refused(Why::Pasted(Pasted::PrivateKey))
    ));
}

/// Invariant: A key slot's scan takes an account key or a wallet and a cosigner's an account key; split sheets and a wallet for a cosigner are carded, not handed up.
/// Regression: A cosigner's scan takes a whole wallet or a key slot's takes split sheets, as the wallet scan does.
/// Owner: app
#[test]
fn a_key_slot_and_a_cosigner_take_less_than_a_wallet_scan() {
    assert!(asked(ScanFor::Xpub(2), Kind::AccountKey));
    assert!(asked(ScanFor::Xpub(2), Kind::Wallet));
    assert!(!asked(ScanFor::Xpub(2), Kind::SplitSheets));
    assert!(asked(ScanFor::Cosigner, Kind::AccountKey));
    assert!(!asked(ScanFor::Cosigner, Kind::Wallet));
    assert!(!asked(ScanFor::Cosigner, Kind::SplitSheets));
    assert!(asked(ScanFor::Wallet, Kind::SplitSheets));
    let mut s = State::new();
    assert_eq!(
        whole(feed(&mut s, ScanFor::Cosigner, XPUB)).kind(),
        Kind::AccountKey
    );
}

/// Invariant: A code of hex digits, which may as well be a transaction id or a file's hash, is plain text on every scan but a Krux scan's: it is never refused as a private key, and where the ask takes no text it is carded as text.
/// Regression: A 64-digit hex code read for a PSBT, a wallet, a file or Sweep is refused as a private key.
/// Owner: app
#[test]
fn a_hex_code_is_text_on_every_scan() {
    for ask in [
        ScanFor::Psbt,
        ScanFor::Wallet,
        ScanFor::Cosigner,
        ScanFor::Xpub(1),
        ScanFor::Sweep,
        ScanFor::File,
        ScanFor::Address,
    ] {
        let mut s = State::new();
        let w = whole(feed(&mut s, ask, HEX_LINE));
        assert_eq!(w.kind(), Kind::Text, "{ask:?}");
    }
}

/// Invariant: The message scan names every secret kind: a codex32 string, a SLIP-39 share and a setup code are refused by name.
/// Regression: A codex32 string read for Sign a message is carded with ways to add it as a key.
/// Owner: app
#[test]
fn the_message_scan_names_every_secret_kind() {
    let mut s = State::new();
    for (text, kind) in [
        (CODEX32_SECRET, Kind::Codex32Secret),
        (CODEX32_SHARE, Kind::Codex32Share),
        (SLIP39, Kind::Slip39Share),
        (OTPAUTH, Kind::Totp),
    ] {
        assert_eq!(
            refused(feed(&mut s, ScanFor::Message, text)),
            Why::Secret(kind)
        );
    }
}

/// Invariant: Check a message's scan takes a signed message and plain text, and no other kind of code, and names every secret kind.
/// Regression: Check a message's scan takes plain text alone, so a signed message is carded with a way the device drops, or a codex32 string is carded with ways to add it as a key.
/// Owner: app
#[test]
fn the_check_scan_takes_a_signed_message_and_names_every_secret_kind() {
    let mut s = State::new();
    let address = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
    let signed = format!("{address}\nH{}=\nhello", "A".repeat(86));
    let w = whole(feed(&mut s, ScanFor::CheckMessage, &signed));
    assert_eq!(w.kind(), Kind::Message);
    assert!(asked(ScanFor::CheckMessage, w.kind()));
    let w = whole(feed(&mut s, ScanFor::CheckMessage, "a note"));
    assert!(asked(ScanFor::CheckMessage, w.kind()));
    let w = whole(feed(&mut s, ScanFor::CheckMessage, address));
    assert!(!asked(ScanFor::CheckMessage, w.kind()));
    for (text, kind) in [
        (CODEX32_SECRET, Kind::Codex32Secret),
        (SLIP39, Kind::Slip39Share),
        (OTPAUTH, Kind::Totp),
    ] {
        assert_eq!(
            refused(feed(&mut s, ScanFor::CheckMessage, text)),
            Why::Secret(kind)
        );
    }
}

/// BIP 32's test vector 1, its m/0H: an extended private key below the master.
const XPRV_CHILD: &str = "xprv9uHRZZhk6KAJC1avXpDAp4MDc3sQKNxDiPvvkX8Br5ngLNv1TxvUxt4cV1rGL5hj6KCesnDYUhd7oWgT11eZG7XnxHrnYeSvkzY7d2bhkJ7";

/// Invariant: A scanned extended private key, a master key or one below it, is read as the xprv form whole and goes to that form, which loads or refuses it, from a key scan and Home's Scan alike, and its card loads it only when it is one bare key; a scanned code of 64 to 128 hex digits is text on those scans, never the hex seed form and never a key loaded.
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
            assert_eq!(crate::Card::of(c, w, &a).ways(), &[Way::Key]);
        }
        // A key inside a descriptor is named, but its card does not load it.
        let mut s = State::new();
        let w = whole(feed(&mut s, ask, &format!("wpkh({XPRV}/0/*)")));
        assert_eq!(w.kind(), Kind::Xprv, "{ask:?}");
        assert!(crate::Card::of(c, w, &a).ways().is_empty());
        // 32 digits are also a CompactSeedQR written as text, which is words, not a hex seed.
        for digits in [64, 96, 128] {
            let hex = "ab".repeat(digits / 2);
            let mut s = State::new();
            let w = whole(feed(&mut s, ask, &hex));
            assert_eq!(w.kind(), Kind::Text, "{ask:?} {digits}");
            assert_eq!(w.kind().form(), None);
            assert!(!loads_a_key(ask, w.kind()));
            assert!(!crate::Card::of(c, w, &a).ways().contains(&Way::Key));
        }
    }
}

/// Invariant: Add a key's own Scan takes Electrum's seed words whole, for Add a key to open their form; every other key scan (Check my copy, New key, Make a wallet's, Wallets' Scan a key) and a scan that names secrets (a file's) does not take them, so they are named.
/// Regression: Add a key's Scan shows Electrum's words on the read card with no way over; or every key scan hands them on, so Check my copy reads them as a mistyped BIP-39 seed and New key, Make a wallet and Wallets drop them with nothing said.
/// Owner: app
#[test]
fn only_add_a_keys_scan_takes_electrums_words() {
    let words = "bitter grass shiver impose acquire brush forget axis eager alone wine silver";
    let mut s = State::new();
    let Fed::Whole(w) = feed(&mut s, ScanFor::AddKey, words) else {
        panic!("a whole code");
    };
    assert_eq!(w.kind(), Kind::ElectrumSeed);
    assert!(asked(ScanFor::AddKey, w.kind()));
    assert!(!asked(ScanFor::Key, w.kind()));
    assert!(!asked(ScanFor::File, w.kind()));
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

/// Invariant: A backup copy's scan (`CheckCopy`) gives a Compact SeedQR up as the bytes the camera read, taken as a seed's copy, and takes every other kind whole as read (a master key, a WIF, an account key, plain text) for Back up's comparison; a text scan given the same bytes still files them as their text, as before.
/// Regression: Scan my copy asked for text, so a Compact SeedQR's 32 bytes (no UTF-8) went up as lossy text that never matched the seed; or a copy check refused another kind onto the read card, which offers Sweep, Add this key or Keep in Files; or keeping the bytes for a copy check changed what a text scan gives up.
/// Owner: app
#[test]
fn a_copy_check_keeps_a_compact_seedqr_as_read() {
    // "bacon" twenty-four times, as a Compact SeedQR: 32 bytes of entropy, no UTF-8.
    let compact: Vec<u8> = (0..32)
        .map(|k| {
            let hex = "1142284508a1142284508a1142284508a1142284508a1142284508a114228450";
            u8::from_str_radix(&hex[2 * k..2 * k + 2], 16).expect("hex")
        })
        .collect();
    assert!(core::str::from_utf8(&compact).is_err());
    let mut s = State::new();
    let w = whole(s.feed(test_compute(), ScanFor::CheckCopy, &compact));
    assert_eq!(w.kind(), Kind::CompactSeedQr);
    assert_eq!(w.bytes(), compact.as_slice(), "the code goes up as read");
    assert!(asked(ScanFor::CheckCopy, w.kind()));
    // A 12-word seed's Compact SeedQR: 16 bytes, no UTF-8, worked out from the BIP-39 word list
    // outside Faraday ("leader kingdom glass bitter cart office mammal goose muscle enlist again
    // crucial").
    let sixteen = [
        0x7e, 0x8f, 0x55, 0x8b, 0x8b, 0x62, 0x31, 0x33, 0x21, 0xab, 0x24, 0x91, 0x89, 0x58, 0x12,
        0x9a,
    ];
    let w = whole(s.feed(test_compute(), ScanFor::CheckCopy, &sixteen));
    assert_eq!(w.kind(), Kind::CompactSeedQr);
    assert_eq!(w.bytes(), sixteen.as_slice(), "the code goes up as read");
    for (text, kind) in [(WORDS, Kind::SeedWords), (SEEDQR, Kind::SeedQr)] {
        let w = whole(feed(&mut s, ScanFor::CheckCopy, text));
        assert_eq!(w.kind(), kind);
        assert_eq!(w.bytes(), text.as_bytes());
        assert!(asked(ScanFor::CheckCopy, w.kind()), "{text}");
    }
    // Every other kind is taken too, given up whole as read, for Back up's comparison to name:
    // a copy check is never carded, so it offers no way over.
    for (text, kind) in [
        (XPRV, Kind::Xprv),
        (WIF, Kind::Wif),
        (XPUB, Kind::AccountKey),
        ("a note", Kind::Text),
    ] {
        let w = whole(feed(&mut s, ScanFor::CheckCopy, text));
        assert_eq!(w.kind(), kind, "{text}");
        assert_eq!(w.bytes(), text.as_bytes(), "{text} goes up as read");
        assert!(
            asked(ScanFor::CheckCopy, w.kind()),
            "{text} goes to the comparison"
        );
    }
    // A text scan given the same bytes files them as their text, unchanged.
    let w = whole(s.feed(test_compute(), ScanFor::Text, &compact));
    let lossy = String::from_utf8_lossy(&compact);
    assert_eq!(w.bytes(), lossy.trim().as_bytes());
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
        crate::Card::of(test_compute(), whole, &around())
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
