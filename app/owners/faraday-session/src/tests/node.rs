//! `ReadNode`: Lightning node key's aezeed and `hsm_secret` file read by the session, against
//! Core Lightning's own `lightning-hsmtool` vectors and LND's aezeed package's.

use faraday_app_test::{TestView, seen, work};
use faraday_bip::keys::Network;
use faraday_kernel::session::{self, Change, FileKind, NodeFrom, NodeRefusal, ReadNode};
use faraday_kernel::{AtLock, Ctx, Done, Feature, FileBox, FileId, Notice};
use faraday_keys::lightning::Node;
use faraday_text::Text;
use faraday_text::secret::SecretText;

use super::{give, id, started};
use crate::{Session, State};

/// LND's aezeed made at the production cost (`tools/reference/aezeed`), the one the keys' own
/// test and the samples list use; its node is a published sample's, which Mainnet refuses.
const LND: &str = "above judge emerge veteran reform crunch system all snap please shoulder vault \
    hurt city quarter cover enlist swear success suggest drink wagon enrich body";
/// That aezeed's node id on the test network (coin type 1), as LND's own keychain gives it
/// (`tools/reference/aezeed/README.md` §3).
const LND_TESTNET_ID: &str = "0226594d21c0862a11168ab07cdbc15e7c7af5ee561b741259e311f1614f4df3b7";
/// The plain `hsm_secret` of 32 0x01 bytes, as Core Lightning's own test of `lightning-hsmtool
/// encrypt` writes it, and its node id.
const ONES_ID: &str = "026f61d7ee82f937f9697f4f3e44bfaaa25849cc4f526b3a57326130eba6346002";
/// That secret sealed by libsodium under `test_password`, as `lightning-hsmtool encrypt` seals it.
const ONES_SEALED: &str = "2c9ac8c7092b7c78712ceb9178be048d98c4a5871ae4eea739d8aa473e0fd750242028ee9acd86ecc6131d72cbc725c6efda4fb84ff06ba6c9b8eba2bfad6001a618eab8d79b30b911";

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

fn id_of(node: &Node) -> String {
    faraday_crypto::hex::encode_string(node.public())
        .as_str()
        .to_owned()
}

fn held(state: &mut State, name: &str, bytes: Vec<u8>) -> FileId {
    state.files.add(
        FileBox::Inbox,
        Text::of(name),
        faraday_port::bytes::Bytes::new(bytes),
        FileKind::Other,
    )
}

fn aezeed(words: &str, pass: &str) -> Change {
    Change::ReadNode(ReadNode {
        from: NodeFrom::Aezeed {
            words: SecretText::of(words),
            passphrase: SecretText::of(pass),
        },
    })
}

fn file(file: FileId, pass: Option<&str>) -> Change {
    Change::ReadNode(ReadNode {
        from: NodeFrom::File {
            file,
            passphrase: pass.map(SecretText::of),
        },
    })
}

/// The read given and its job, if any, run to its end as the runtime does: the answer.
fn answered(state: &mut State, cx: &Ctx<'_>, n: u32, change: Change) -> Result<Node, NodeRefusal> {
    let mut fx = give(state, cx, n, change);
    if fx.jobs.is_empty() {
        return match fx.dones.pop() {
            Some((_, Done::Session(session::Done::ReadNode(answer)))) => answer,
            _ => panic!("the read was not answered"),
        };
    }
    assert!(
        fx.dones.is_empty(),
        "nothing is answered before the job ends"
    );
    let (_, msg) = work(fx.jobs.remove(0));
    let mut fx = seen(Session::update(state, msg, cx));
    match fx.dones.pop() {
        Some((i, Done::Session(session::Done::ReadNode(answer)))) if i == id(n) => answer,
        _ => panic!("the read was not answered"),
    }
}

fn device(network: Network) -> TestView {
    TestView::device_on(network).with_selftest_passed()
}

/// Invariant: A plain `hsm_secret` file in Files is read as a job of the session and gives the node id Core Lightning's own `lightning-hsmtool` test has for it; the file stays held.
/// Regression: The file is read outside a job, read through the feature, gives another node, or is taken out of Files.
/// Owner: app
#[test]
fn a_plain_hsm_secret_file_gives_core_lightnings_node() {
    let view = device(Network::Testnet);
    let cx = view.ctx();
    let mut state = started(&view);
    let f = held(&mut state, "hsm_secret", vec![1u8; 32]);
    let node = answered(&mut state, &cx, 1, file(f, None)).unwrap_or_else(|_| panic!("no node"));
    assert_eq!(id_of(&node), ONES_ID);
    assert!(state.files.size_of(f).is_some());
}

/// Invariant: A sealed `hsm_secret` read with no passphrase asks for one before any work; under `test_password` it gives the node Core Lightning sealed; under another passphrase it is refused as the file's own refusal.
/// Regression: A sealed file is stretched under an empty passphrase, a wrong passphrase gives some node, or the right one is refused.
/// Owner: app
#[test]
fn a_sealed_file_asks_for_its_passphrase() {
    let view = device(Network::Testnet);
    let cx = view.ctx();
    let mut state = started(&view);
    let f = held(&mut state, "hsm_secret", unhex(ONES_SEALED));
    let asked = give(&mut state, &cx, 1, file(f, None));
    assert!(asked.jobs.is_empty(), "no stretch before the passphrase");
    assert!(matches!(
        asked.dones.as_slice(),
        [(i, Done::Session(session::Done::ReadNode(Err(NodeRefusal::Asks))))] if *i == id(1)
    ));
    let node = answered(&mut state, &cx, 2, file(f, Some("test_password")))
        .unwrap_or_else(|_| panic!("the sealed file did not open"));
    assert_eq!(id_of(&node), ONES_ID);
    assert!(matches!(
        answered(&mut state, &cx, 3, file(f, Some("wrong"))),
        Err(NodeRefusal::File(_))
    ));
}

/// Invariant: A file no longer held is answered `Gone`; with a stick in the way the read is refused before any work.
/// Regression: A removed file reads stale bytes, or a stick attached lets a key be read.
/// Owner: app
#[test]
fn a_gone_file_or_a_stick_reads_nothing() {
    let view = device(Network::Testnet);
    let cx = view.ctx();
    let mut state = started(&view);
    let f = held(&mut state, "hsm_secret", vec![1u8; 32]);
    assert!(state.files.remove(faraday_app_test::test_compute(), f));
    assert!(matches!(
        answered(&mut state, &cx, 1, file(f, None)),
        Err(NodeRefusal::Gone)
    ));
    let stick = TestView::device_on(Network::Testnet)
        .with_selftest_passed()
        .with_stick_attached();
    let cx = stick.ctx();
    let f = held(&mut state, "hsm_secret", vec![1u8; 32]);
    let fx = give(&mut state, &cx, 2, file(f, None));
    assert!(fx.jobs.is_empty());
    assert!(matches!(
        fx.dones.as_slice(),
        [(
            _,
            Done::Session(session::Done::ReadNode(Err(NodeRefusal::Refused(_))))
        )]
    ));
}

/// Invariant: LND's aezeed words are read as a job into a node key, and on Mainnet its published sample node is refused; a count other than 24 and a word off the list are answered before any job with which.
/// Regression: The aezeed's node is taken on Mainnet though it is a published sample's, or a bad word list starts a stretch.
/// Owner: app
#[test]
fn an_aezeed_is_read_into_a_node_and_its_sample_refused_on_mainnet() {
    let view = device(Network::Testnet);
    let cx = view.ctx();
    let mut state = started(&view);
    match answered(&mut state, &cx, 1, aezeed(LND, "")) {
        Ok(node) => assert_eq!(id_of(&node), LND_TESTNET_ID),
        Err(_) => panic!("LND's aezeed was refused on the test network"),
    }
    let short = LND.rsplit_once(' ').map_or(LND, |(a, _)| a);
    assert!(matches!(
        answered(&mut state, &cx, 2, aezeed(short, "")),
        Err(NodeRefusal::Count(23))
    ));
    let off = LND.replacen("above", "zzzz", 1);
    assert!(matches!(
        answered(&mut state, &cx, 3, aezeed(&off, "")),
        Err(NodeRefusal::NotInList(1))
    ));
    let main = device(Network::Mainnet);
    let cx = main.ctx();
    let mut state = started(&main);
    assert!(matches!(
        answered(&mut state, &cx, 4, aezeed(LND, "")),
        Err(NodeRefusal::Aezeed(_))
    ));
}

/// The refusal line of a read that did not give a node, `None` for any other answer.
fn refusal(r: Result<Node, NodeRefusal>) -> Option<String> {
    match r {
        Err(NodeRefusal::Aezeed(line)) => Some(line.as_str().to_owned()),
        _ => None,
    }
}

/// The refusal line of a Convert read (`ReadAezeed`) the keys refused, `None` for any other
/// answer.
fn hold_refusal(
    state: &mut State,
    cx: &Ctx<'_>,
    n: u32,
    words: &str,
    pass: &str,
) -> Option<String> {
    let mut fx = give(
        state,
        cx,
        n,
        Change::ReadAezeed(session::ReadAezeed {
            words: SecretText::of(words),
            passphrase: SecretText::of(pass),
        }),
    );
    assert!(!fx.jobs.is_empty(), "the read runs as a job");
    let (_, msg) = work(fx.jobs.remove(0));
    let mut fx = seen(Session::update(state, msg, cx));
    match fx.dones.pop() {
        Some((
            _,
            Done::Session(session::Done::ReadAezeed(Err(session::AezeedRefusal::Refused(line)))),
        )) => Some(line.as_str().to_owned()),
        _ => None,
    }
}

/// No line a person reads carries the aezeed decoder's own error names.
fn no_debug_name(line: &str) -> bool {
    !["Passphrase", "Checksum", "Version(", "Kdf"]
        .iter()
        .any(|name| line.contains(name))
}

/// Invariant: LND's aezeed with a passphrase other than its own is refused with the line "Wrong passphrase, or not an aezeed", and with one word swapped for another on the list with "A word is wrong, or two words are in the wrong order", both for the Lightning read and for Convert's; neither line names the decoder's error.
/// Regression: A wrong passphrase or a mistyped word gives a node, or its refusal reaches the card as the decoder's bare error name (`Passphrase`, `Checksum`), alone or after a worded start.
/// Owner: app
#[test]
fn an_aezeed_with_a_wrong_passphrase_or_word_is_refused_in_words() {
    let view = device(Network::Testnet);
    let cx = view.ctx();
    let mut state = started(&view);
    let swapped = LND.replacen("judge", "juice", 1);
    let lines = [
        (
            refusal(answered(
                &mut state,
                &cx,
                1,
                aezeed(LND, "not its passphrase"),
            )),
            faraday_strings::EN.bip_aezeed_passphrase,
        ),
        (
            refusal(answered(&mut state, &cx, 2, aezeed(&swapped, ""))),
            faraday_strings::EN.bip_aezeed_checksum,
        ),
        (
            hold_refusal(&mut state, &cx, 3, LND, "not its passphrase"),
            faraday_strings::EN.bip_aezeed_passphrase,
        ),
        (
            hold_refusal(&mut state, &cx, 4, &swapped, ""),
            faraday_strings::EN.bip_aezeed_checksum,
        ),
    ];
    for (line, worded) in lines {
        let line = line.expect("the keys refuse the read with a line");
        assert_eq!(line, worded);
        assert!(no_debug_name(&line), "{line}");
    }
}

/// Invariant: A newer read answers the one out `Stopped` and the older job's late node is dropped; a lock that stops answers the read out `Stopped`, and after a lock a late result answers nothing.
/// Regression: A stale read's node reaches the page, or a read survives a lock.
/// Owner: app
#[test]
fn a_newer_read_or_a_lock_stops_the_one_out() {
    let view = device(Network::Testnet);
    let cx = view.ctx();
    let mut state = started(&view);
    let f = held(&mut state, "hsm_secret", vec![1u8; 32]);
    let mut first = give(&mut state, &cx, 1, file(f, None));
    let (_, older) = work(first.jobs.remove(0));
    let mut newer = give(&mut state, &cx, 2, file(f, None));
    assert!(matches!(
        newer.dones.as_slice(),
        [(i, Done::Session(session::Done::ReadNode(Err(NodeRefusal::Stopped))))] if *i == id(1)
    ));
    assert!(
        seen(Session::update(&mut state, older, &cx))
            .dones
            .is_empty()
    );
    let (_, late) = work(newer.jobs.remove(0));
    let fx = seen(Session::notice(&mut state, &Notice::LockStopped, &cx));
    assert!(matches!(
        fx.dones.as_slice(),
        [(i, Done::Session(session::Done::ReadNode(Err(NodeRefusal::Stopped))))] if *i == id(2)
    ));
    assert!(
        seen(Session::update(&mut state, late, &cx))
            .dones
            .is_empty()
    );
    let mut third = give(&mut state, &cx, 3, file(f, None));
    let (_, after) = work(third.jobs.remove(0));
    state.at_lock();
    assert!(
        seen(Session::update(&mut state, after, &cx))
            .dones
            .is_empty()
    );
}
