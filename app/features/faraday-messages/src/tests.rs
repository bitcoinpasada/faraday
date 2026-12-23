//! Messages' rules: what Sign a message refuses before the key is used, what Check a signed
//! message makes of a text, and what a lock leaves.

use faraday_app_test::{TestView, test_compute, with_show};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{self, FileView, KeyView, WaitingItem, WalletSource, WalletView};
use faraday_kernel::{AtLock, Ctx, Edits, FlowMsg, KeyId, StepFlow, WalletId, route};
use faraday_keys::Keys;
use faraday_organisms::content::Block;
use faraday_port::Text;
use faraday_present::ShowFlow;
use faraday_testkit::{kits, test_seeds};
use faraday_text::secret::SecretText;

use crate::{CheckFlow, CheckOwn, Format, Outcome, SignFlow, SignOwn, SignRefusal, Verdict};

mod file_offers;
mod outbox;

/// A session with keys, wallets and held keys, which the test view's own does not give.
pub(crate) struct Session {
    pub(crate) keys: Keys,
    pub(crate) wallets: Vec<WalletView>,
    pub(crate) held: Vec<(KeyId, Fingerprint, Text)>,
    pub(crate) waiting: Vec<WaitingItem>,
    pub(crate) inbox: Vec<FileView>,
    pub(crate) outbox: Vec<FileView>,
}

impl session::Read for Session {
    fn keys(&self) -> &Keys {
        &self.keys
    }
    fn key(&self, id: KeyId) -> Option<KeyView<'_>> {
        let (_, fingerprint, name) = self.held.iter().find(|(k, _, _)| *k == id)?;
        Some(KeyView {
            fingerprint: *fingerprint,
            name,
            held: true,
            sample: false,
            made_online: false,
        })
    }
    fn wallets(&self) -> &[WalletView] {
        &self.wallets
    }
    fn wallet(&self, id: WalletId) -> Option<&WalletView> {
        self.wallets.iter().find(|w| w.id == id)
    }
    fn waiting(&self) -> &[WaitingItem] {
        &self.waiting
    }
    fn inbox(&self) -> &[FileView] {
        &self.inbox
    }
    fn outbox(&self) -> &[FileView] {
        &self.outbox
    }
    fn seeded(&self) -> bool {
        true
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

const SAVINGS: u32 = 0;
pub(crate) const SPENDING: u32 = 1;
pub(crate) const NESTED: u32 = 2;

/// The test wallets on testnet: Savings (2 of 3), Spending (native SegWit over test seed 1) and
/// a nested SegWit one over the same key. Key one is loaded unless `loaded` is empty.
pub(crate) fn session(loaded: &[usize], held: bool) -> Session {
    let c = test_compute();
    let mut keys = Keys::on(Network::Testnet, true);
    let mut fingerprints = Vec::new();
    for &n in loaded {
        let seed = test_seeds()[n];
        if let Ok(fp) = keys.add_words(c, seed.words, seed.name, None) {
            fingerprints.push(fp);
        }
    }
    let kits = kits();
    let policy = |d: &str| WalletPolicy::parse_any(c, d).ok();
    let spending = kits[1].descriptor.clone();
    let nested = format!("sh({spending})");
    let mut wallets = Vec::new();
    for (n, d) in [
        (SAVINGS, kits[0].descriptor.clone()),
        (SPENDING, spending),
        (NESTED, nested),
    ] {
        if let Some(policy) = policy(&d) {
            wallets.push(WalletView {
                id: WalletId::minted(n),
                name: Text::of("wallet"),
                policy,
                source: WalletSource::Made,
                checked: true,
                network: Network::Testnet,
                ticks: Vec::new(),
            });
        }
    }
    let mut held_keys = Vec::new();
    let mut waiting = Vec::new();
    if held && let Some(fp) = fingerprints.first() {
        held_keys.push((KeyId::minted(0), *fp, Text::of("held")));
        waiting.push(WaitingItem::Held(KeyId::minted(0)));
    }
    Session {
        keys,
        wallets,
        held: held_keys,
        waiting,
        inbox: Vec::new(),
        outbox: Vec::new(),
    }
}

/// The key of test seed 1 is the one the Spending wallet is over.
pub(crate) const OF_SPENDING: usize = 0;

pub(crate) fn with_cx<R>(s: &Session, f: impl FnOnce(&Ctx<'_>) -> R) -> R {
    let tv = TestView::demo();
    let mut cx = tv.ctx();
    cx.view.session = s;
    f(&cx)
}

pub(crate) fn wallet(n: u32) -> WalletId {
    WalletId::minted(n)
}

/// Invariant: A wallet is picked to sign a message only when it is a single key whose key is loaded and is not held for its backup; every other wallet is refused with its own reason, and an unknown one is refused as such.
/// Regression: A multisig, a wallet whose key is not here or one whose key waits for its backup is picked and a message is signed for it, or the person is told the wrong reason.
/// Owner: app
#[test]
fn a_wallet_is_picked_only_when_it_can_sign() {
    let ready = session(&[OF_SPENDING], false);
    with_cx(&ready, |cx| {
        let flow = SignFlow::new();
        let why = |n| flow.refuses(&SignOwn::Wallet(wallet(n)), &cx.view);
        assert_eq!(why(SAVINGS), Some(SignRefusal::NotSingleKey));
        assert_eq!(why(SPENDING), None);
        assert_eq!(why(9), Some(SignRefusal::NoSuchWallet));
    });
    let absent = session(&[], false);
    with_cx(&absent, |cx| {
        let flow = SignFlow::new();
        assert_eq!(
            flow.refuses(&SignOwn::Wallet(wallet(SPENDING)), &cx.view),
            Some(SignRefusal::KeyNotHeld)
        );
    });
    let waiting = session(&[OF_SPENDING], true);
    with_cx(&waiting, |cx| {
        let flow = SignFlow::new();
        assert_eq!(
            flow.refuses(&SignOwn::Wallet(wallet(SPENDING)), &cx.view),
            Some(SignRefusal::WaitsBackup)
        );
    });
}

/// Invariant: Sign is refused with no wallet, no message or a key that waits for its backup, and a nested SegWit wallet is moved off BIP-322 at the pick, where the Format press is refused; a press that passes every rule asks the session owner, and never shows a signature before the answer.
/// Regression: Sign goes on with a held key or an empty message, a nested SegWit wallet is left on BIP-322, or a signature is reported that was not made (main 711e31f9c, 4598a2dca).
/// Owner: app
#[test]
fn sign_runs_every_rule_before_the_key() {
    let ready = session(&[OF_SPENDING], false);
    with_cx(&ready, |cx| {
        let mut flow = SignFlow::new();
        assert_eq!(
            flow.refuses(&SignOwn::Sign, &cx.view),
            Some(SignRefusal::NoneChosen)
        );
        let _ = flow.own(SignOwn::Wallet(wallet(SPENDING)), cx);
        assert_eq!(
            flow.refuses(&SignOwn::Sign, &cx.view),
            Some(SignRefusal::NotWritten)
        );
        let _ = flow.own(SignOwn::Scanned(SecretText::of("Hello World")), cx);
        assert_eq!(flow.refuses(&SignOwn::Sign, &cx.view), None);
        let asked = faraday_app_test::seen(flow.own(SignOwn::Sign, cx));
        assert_eq!(asked.changes.len(), 1);
        assert!(flow.signature().is_none());
    });
    with_cx(&ready, |cx| {
        let mut flow = SignFlow::new();
        let _ = flow.own(SignOwn::Wallet(wallet(NESTED)), cx);
        // A nested SegWit wallet does not open on BIP-322, and cannot be moved to it.
        assert_eq!(flow.format(), Format::Bip137);
        assert_eq!(
            flow.refuses(&SignOwn::Format(Format::Bip322), &cx.view),
            Some(SignRefusal::FormatNotAllowed)
        );
    });
    with_cx(&ready, |cx| {
        // A wallet that is no longer single-key when Sign is pressed is refused as `main` words it.
        let mut flow = SignFlow::new();
        let _ = flow.own(SignOwn::Wallet(wallet(SAVINGS)), cx);
        let _ = flow.own(SignOwn::Scanned(SecretText::of("Hello World")), cx);
        assert_eq!(
            flow.refuses(&SignOwn::Sign, &cx.view),
            Some(SignRefusal::MessagesAre)
        );
    });
    let waiting = session(&[OF_SPENDING], true);
    with_cx(&waiting, |cx| {
        let mut flow = SignFlow::new();
        let _ = flow.own(SignOwn::Wallet(wallet(SPENDING)), cx);
        let _ = flow.own(SignOwn::Scanned(SecretText::of("Hello World")), cx);
        assert_eq!(
            flow.refuses(&SignOwn::Sign, &cx.view),
            Some(SignRefusal::WaitsBackup)
        );
    });
}

/// Invariant: Sign a message is offered for the single-key wallets whose key is loaded and not waiting for its backup, and begins on the first of them or on the wallet asked for.
/// Regression: A wallet waiting for its backup, a multisig or one with no key here is pre-selected (main 4f5e3bdd8).
/// Owner: app
#[test]
fn sign_begins_on_an_offered_wallet() {
    let ready = session(&[OF_SPENDING], false);
    with_cx(&ready, |cx| {
        let mut flow = SignFlow::new();
        let _ = flow.own(
            SignOwn::Begin {
                wallet: None,
                of_key: None,
            },
            cx,
        );
        assert_eq!(flow.chosen().map(|c| c.0), Some(wallet(SPENDING)));
        let _ = flow.own(
            SignOwn::Begin {
                wallet: Some(wallet(SAVINGS)),
                of_key: None,
            },
            cx,
        );
        assert_eq!(flow.chosen().map(|c| c.0), Some(wallet(SPENDING)));
    });
    let waiting = session(&[OF_SPENDING], true);
    with_cx(&waiting, |cx| {
        let mut flow = SignFlow::new();
        let _ = flow.own(
            SignOwn::Begin {
                wallet: None,
                of_key: None,
            },
            cx,
        );
        assert_eq!(flow.chosen(), None);
    });
}

const TREZOR_ADDRESS: &str = "bc1qannfxke2tfd4l7vhepehpvt05y83v3qsf6nfkk";
const TREZOR_MESSAGE: &str = "This is an example of a signed message.";
const TREZOR_SIGNATURE_HEX: &str = "28b55d7600d9e9a7e2a49155ddf3cfdb8e796c207faab833010fa41fb7828889bc47cf62348a7aaa0923c0832a589fab541e8f12eb54fb711c90e2307f0f66b194";

pub(crate) fn trezor(message: &str) -> Text {
    let bytes = faraday_crypto::hex::decode_exact::<65>(TREZOR_SIGNATURE_HEX).unwrap_or([0; 65]);
    faraday_psbt::message::signed_text(
        TREZOR_ADDRESS,
        &faraday_psbt::base64::encode(&bytes),
        message,
    )
}

/// The value of the fact `label` on Check's card, as drawn.
fn card_fact(flow: &CheckFlow, cx: &Ctx<'_>, label: &str) -> Option<String> {
    with_show(|show| {
        let content = <CheckFlow as ShowFlow>::card(flow, &cx.view, show);
        content.0.iter().find_map(|b| {
            if let Block::Fact {
                label: l, value, ..
            } = b
                && l.as_str() == label
            {
                Some(value.as_str().to_string())
            } else {
                None
            }
        })
    })
}

fn checked(flow: &CheckFlow) -> Option<&crate::Report> {
    match flow.shown()?.1 {
        Outcome::Checked(report) => Some(report),
        Outcome::NotSigned => None,
    }
}

fn main_session() -> Session {
    let mut s = session(&[], false);
    s.keys = Keys::on(Network::Mainnet, true);
    s.wallets.clear();
    s
}

/// Invariant: A signed message a scan read is checked like one that came by file and stands as a scan, not under a file's name.
/// Regression: The scan's answer reached Check a signed message under a name worded by its parent, so a scan was unnamed or the name was fixed in English when it was taken.
/// Owner: app
#[test]
fn a_scanned_signed_message_is_checked_and_stands_as_a_scan() {
    let s = main_session();
    with_cx(&s, |cx| {
        let mut flow = CheckFlow::new();
        let _ = flow.own(CheckOwn::Scanned(trezor(TREZOR_MESSAGE)), cx);
        assert_eq!(
            checked(&flow).map(|r| r.verdict),
            Some(Verdict::Valid(Format::Bip137))
        );
        assert!(matches!(flow.shown(), Some((crate::Source::Scanned, _))));
    });
}

/// Invariant: A signed message whose address is of another network than the loaded one is "not signed", with no verdict and no wallet.
/// Regression: A mainnet address on testnet reads as a signed message and is verified or matched to a wallet.
/// Owner: app
#[test]
fn a_signed_message_of_another_network_is_not_checked() {
    let testnet = session(&[OF_SPENDING], false);
    with_cx(&testnet, |cx| {
        let mut flow = CheckFlow::new();
        let _ = flow.own(
            CheckOwn::Brought {
                name: Text::of("m.txt"),
                text: trezor(TREZOR_MESSAGE),
            },
            cx,
        );
        assert!(matches!(
            flow.shown().map(|s| s.1),
            Some(Outcome::NotSigned)
        ));
    });
}

/// Invariant: The address of a checked message is looked for in each wallet's change addresses as well as its receive ones, and the wallet, chain and index found are given whether or not the signature holds.
/// Regression: The wallet line is missing for an address of the person's own wallet, or names a wallet for an address that is not one of theirs.
/// Owner: app
#[test]
fn the_signing_address_is_found_among_the_wallets() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let policy = &s.wallets[SPENDING as usize].policy;
        let net = s.keys.network();
        let address = |change, index| policy.address_at(cx.compute, net, change, index);
        let junk = faraday_psbt::base64::encode(&[7u8; 65]);
        let text = |a: &str| faraday_psbt::message::signed_text(a, &junk, "Hello");
        let mut flow = CheckFlow::new();
        let change = address(true, 3).map(|a| a.to_string()).unwrap_or_default();
        let _ = flow.own(
            CheckOwn::Brought {
                name: Text::of("m"),
                text: text(&change),
            },
            cx,
        );
        let found = checked(&flow).and_then(|r| r.found);
        assert_eq!(
            found.map(|f| (f.wallet, f.change, f.index)),
            Some((wallet(SPENDING), true, 3))
        );
        assert!(matches!(
            checked(&flow).map(|r| r.verdict),
            Some(Verdict::Refused(_))
        ));
    });
}

/// Invariant: A lock empties the message typed for signing, even one that is itself a seed, and what the flows held is nothing after it.
/// Regression: A message typed in Sign a message, which may be a seed, is still held after a lock.
/// Owner: app
#[test]
fn a_lock_empties_the_message_and_the_check() {
    let s = session(&[OF_SPENDING], false);
    with_cx(&s, |cx| {
        let mut state = crate::State {
            page: crate::Page::Message,
            sign: <SignFlow as faraday_kernel::Feature>::start(
                &mut faraday_kernel::Carried::empty(),
                cx,
            )
            .0,
            check: <CheckFlow as faraday_kernel::Feature>::start(
                &mut faraday_kernel::Carried::empty(),
                cx,
            )
            .0,
        };
        let words = "bacon ".repeat(24);
        let _ = route::<SignFlow>(
            &mut state.sign,
            FlowMsg::Own(SignOwn::Scanned(SecretText::of(&words))),
            cx,
        );
        let _ = route::<CheckFlow>(
            &mut state.check,
            FlowMsg::Own(CheckOwn::Brought {
                name: Text::of("m"),
                text: trezor(TREZOR_MESSAGE),
            }),
            cx,
        );
        assert!(!state.sign.inner().message().is_empty());
        assert!(state.check.inner().shown().is_some());
        state.at_lock();
        assert!(state.sign.inner().message().is_empty());
        assert!(state.check.inner().shown().is_none());
        assert_eq!(state.holds(), faraday_kernel::Holds::NONE);
    });
}

/// Invariant: Check a signed message draws the signed text with each hidden or direction character marked, so a person reads the statement the signature covers: a right-to-left override is shown as a mark, not drawn raw.
/// Regression: The text is drawn raw, so a hidden character reorders or hides part of what a valid signature covers.
/// Owner: app
#[test]
fn a_checked_message_is_drawn_with_hidden_characters_marked() {
    let s = main_session();
    with_cx(&s, |cx| {
        let mut flow = CheckFlow::new();
        let message = "I owe Bob 1 BTC\u{202E}CTB 01";
        let _ = flow.own(
            CheckOwn::Brought {
                name: Text::of("m.txt"),
                text: trezor(message),
            },
            cx,
        );
        let drawn = card_fact(&flow, cx, faraday_strings::EN.check_message);
        let marked = format!(
            "I owe Bob 1 BTC{}CTB 01",
            faraday_text_field::visible::HIDDEN_MARK
        );
        assert_eq!(drawn, Some(marked));
    });
}

/// Invariant: A text is taken as the message to sign only where the field holds it whole and no message typed waits for its signature.
/// Regression: A text over the field's most was dropped by the field, and the flow opened empty.
/// Owner: app
#[test]
fn a_text_that_would_be_lost_is_not_taken_to_sign() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = <crate::Messages as faraday_kernel::Feature>::start(
        &mut faraday_kernel::Carried::empty(),
        &cx,
    )
    .0;
    let text = |n: usize| SecretText::of(&"a".repeat(n));
    assert!(state.takes_text(&text(100_000)).is_ok());
    assert!(matches!(
        state.takes_text(&text(100_001)),
        Err(SignRefusal::TooLong)
    ));
    let _ = faraday_app_test::seen(route::<crate::Messages>(
        &mut state,
        crate::Msg::sign_text(text(3)),
        &cx,
    ));
    assert!(matches!(
        state.takes_text(&text(5)),
        Err(SignRefusal::Typed)
    ));
}
