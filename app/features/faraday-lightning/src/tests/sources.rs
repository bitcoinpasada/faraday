//! Lightning node key's LND aezeed and Core Lightning `hsm_secret` file sources: what the page
//! asks of the session, what it takes back, and what a stale answer, a stick and a lock leave.

use faraday_app_test::{TestView, done, seen};
use faraday_bip::keys::Network;
use faraday_kernel::session::{self, Change, NodeFrom, NodeRefusal};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::vaults;
use faraday_kernel::{AtLock, Ctx, FactsChanged, FileId, FlowMsg, Notice, StepFlow};
use faraday_keys::lightning::Node;
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_port::event::Key;
use faraday_text::secret::SecretText;

use crate::{LightningFlow, LightningOwn, LightningRefusal, LightningStep, NodeSource, Out};

/// Core Lightning's plain `hsm_secret` of 32 0x01 bytes, whose node id its own test names.
fn ones() -> Node {
    let c = faraday_app_test::test_compute();
    faraday_keys::hsm_secret::node_from_file(c, &[1u8; 32], &SecretText::new()).expect("node")
}

/// Open vaults with the one a save goes to.
struct Shelf(OpenVaults, VaultId);

impl vaults::Read for Shelf {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<VaultId> {
        Some(self.1)
    }
    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }
}

fn view() -> TestView {
    TestView::device_on(Network::Testnet)
        .with_selftest_passed()
        .with_inbox_file("hsm_secret", session::FileKind::Other)
}

fn file() -> FileId {
    FileId::minted(100)
}

fn own(
    flow: &mut LightningFlow,
    m: LightningOwn,
    cx: &Ctx<'_>,
) -> faraday_app_test::Seen<FlowMsg<LightningStep, LightningOwn>, Out> {
    seen(flow.own(m, cx))
}

fn type_words(flow: &mut LightningFlow, text: &str, cx: &Ctx<'_>) {
    for c in text.chars() {
        let _ = flow.own(
            LightningOwn::Words(faraday_text_field::Msg::Key(Key::Char(c))),
            cx,
        );
    }
}

fn type_pass(flow: &mut LightningFlow, text: &str, cx: &Ctx<'_>) {
    for c in text.chars() {
        let _ = flow.own(
            LightningOwn::Pass(faraday_pass_field::Msg::Key(
                Key::Char(c),
                faraday_pass_field::By::Screen,
            )),
            cx,
        );
    }
}

/// The file and the passphrase a file's read asks the session for.
fn file_read(
    mut fx: faraday_app_test::Seen<FlowMsg<LightningStep, LightningOwn>, Out>,
) -> (FileId, Option<String>) {
    let (asked, _) = faraday_app_test::changed(fx.changes.remove(0));
    match asked {
        AnyChange::Session(Change::ReadNode(session::ReadNode {
            from: NodeFrom::File { file, passphrase },
        })) => (file, passphrase.map(|p| p.as_str().to_string())),
        _ => panic!("the read of a file is the session's"),
    }
}

/// The session's answer given to the page as the runtime gives it.
fn answer(
    flow: &mut LightningFlow,
    mut fx: faraday_app_test::Seen<FlowMsg<LightningStep, LightningOwn>, Out>,
    a: Result<Node, NodeRefusal>,
    cx: &Ctx<'_>,
) {
    let change = fx.changes.remove(0);
    match done(
        change,
        faraday_kernel::Done::Session(session::Done::ReadNode(a)),
    ) {
        FlowMsg::Own(m) => {
            let _ = flow.own(m, cx);
        }
        _ => panic!("the answer is the page's own message"),
    }
}

/// Invariant: Read on LND's aezeed sends its words and passphrase as typed to the session to read, the page is busy until the answer, and the node answered opens the Node card.
/// Regression: The passphrase typed is left out of the read, or the node read never reaches the Node card.
/// Owner: app
#[test]
fn an_aezeed_read_goes_to_the_session_and_its_node_shows() {
    let view = view();
    let cx = view.ctx();
    let mut flow = LightningFlow::new();
    let _ = flow.own(LightningOwn::Pick(NodeSource::Aezeed), &cx);
    assert_eq!(flow.at(), LightningStep::Words);
    type_words(&mut flow, "above judge", &cx);
    type_pass(&mut flow, "test_password", &cx);
    let mut fx = own(&mut flow, LightningOwn::Read, &cx);
    assert!(flow.running());
    assert_eq!(fx.changes.len(), 1);
    let (asked, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let AnyChange::Session(Change::ReadNode(read)) = asked else {
        panic!("the read is the session's")
    };
    let NodeFrom::Aezeed { words, passphrase } = read.from else {
        panic!("an aezeed read")
    };
    assert_eq!(words.as_str(), "above judge");
    assert_eq!(passphrase.as_str(), "test_password");
    let FlowMsg::Own(m) = reply(faraday_kernel::Done::Session(session::Done::ReadNode(Ok(
        ones(),
    ))))
    .0
    else {
        panic!("the page's own message")
    };
    let _ = flow.own(m, &cx);
    assert!(!flow.running());
    assert_eq!(flow.at(), LightningStep::Node);
    assert!(flow.node().is_some());
}

/// Invariant: A file chosen is read first with no passphrase, one typed before for other words gone; where it asks, the page asks for the passphrase alone, and Read sends the file with what is then typed.
/// Regression: A passphrase typed for the words is tried on the file or joined to its own, the file is read under an empty passphrase again, or the passphrase typed never reaches the read.
/// Owner: app
#[test]
fn a_file_that_asks_is_read_again_with_its_passphrase() {
    let view = view();
    let cx = view.ctx();
    let mut flow = LightningFlow::new();
    let _ = flow.own(LightningOwn::Pick(NodeSource::CoreLightning), &cx);
    type_pass(&mut flow, "earlier", &cx);
    let fx = own(&mut flow, LightningOwn::File(file()), &cx);
    assert_eq!(file_read(fx), (file(), None));
    let fx = own(&mut flow, LightningOwn::File(file()), &cx);
    answer(&mut flow, fx, Err(NodeRefusal::Asks), &cx);
    assert_eq!(flow.file(), Some((file(), true)));
    assert_eq!(flow.at(), LightningStep::Words);
    assert!(flow.error().is_none());
    type_pass(&mut flow, "test_password", &cx);
    let fx = own(&mut flow, LightningOwn::Read, &cx);
    assert_eq!(file_read(fx), (file(), Some("test_password".to_string())));
}

/// Invariant: A stick arriving or a lock while a read is out ends the page's wait and drops the file chosen, and the node that comes late is dropped.
/// Regression: The session reads on after a stick arrives, and its node was drawn, or kept, with the stick in the way or after a lock.
/// Owner: app
#[test]
fn a_node_read_across_a_stick_or_a_lock_is_dropped() {
    let view = view();
    let cx = view.ctx();
    let stuck = self::view().with_stick_attached();
    let stick = |flow: &mut LightningFlow| {
        let _ = flow.notice(&Notice::Facts(FactsChanged::Sticks), &stuck.ctx());
    };
    for (way, off) in [
        ("a stick", &stick as &dyn Fn(&mut LightningFlow)),
        ("a lock", &AtLock::at_lock),
    ] {
        let mut flow = LightningFlow::new();
        let _ = flow.own(LightningOwn::Pick(NodeSource::CoreLightning), &cx);
        let fx = own(&mut flow, LightningOwn::File(file()), &cx);
        off(&mut flow);
        assert!(!flow.running(), "{way}");
        assert_eq!(flow.file(), None, "{way}");
        answer(&mut flow, fx, Ok(ones()), &cx);
        assert!(flow.node().is_none(), "{way}");
        assert_eq!(flow.holds(), faraday_kernel::Holds::NONE, "{way}");
    }
}

/// Invariant: A stick arriving takes the node found off the page, which goes back to where its source is given.
/// Regression: A node key stays on show, to be saved or written out, with a stick in the way.
/// Owner: app
#[test]
fn a_stick_arriving_takes_the_node_away() {
    let view = view();
    let cx = view.ctx();
    let mut flow = LightningFlow::new();
    let _ = flow.own(LightningOwn::Pick(NodeSource::Aezeed), &cx);
    let fx = own(&mut flow, LightningOwn::Read, &cx);
    answer(&mut flow, fx, Ok(ones()), &cx);
    assert_eq!(flow.at(), LightningStep::Node);
    let stuck = self::view().with_stick_attached();
    let _ = flow.notice(&Notice::Facts(FactsChanged::Sticks), &stuck.ctx());
    assert!(flow.node().is_none());
    assert_eq!(flow.at(), LightningStep::Words);
}

/// Invariant: Save into the vault sends the node id and private key as one note to the open vault; with no vault open, or no node, Save and Out are refused; Out hands the node key to the secrets sheet as a file, never to the Outbox directly.
/// Regression: The private key is written with no vault open, or goes to the Outbox without the sheet's ask.
/// Owner: app
#[test]
fn save_and_out_carry_the_node_key_only_where_they_may() {
    let view = view();
    let cx = view.ctx();
    let mut flow = LightningFlow::new();
    let _ = flow.own(LightningOwn::Pick(NodeSource::Aezeed), &cx);
    for press in [LightningOwn::Save, LightningOwn::Out] {
        assert_eq!(
            flow.refuses(&press, &cx.view),
            Some(LightningRefusal::NoNode)
        );
    }
    let fx = own(&mut flow, LightningOwn::Read, &cx);
    answer(&mut flow, fx, Ok(ones()), &cx);
    // No vault is open in this view.
    assert_eq!(
        flow.refuses(&LightningOwn::Save, &cx.view),
        Some(LightningRefusal::NoVault)
    );
    assert!(flow.refuses(&LightningOwn::Out, &cx.view).is_none());
    let private = ones()
        .private_hex(faraday_keys::Reveal::LightningKey)
        .expect("the private key");
    let private = format!("\nprivate key {}", private.as_str());
    let out = own(&mut flow, LightningOwn::Out, &cx);
    assert!(
        out.changes.is_empty(),
        "nothing goes to the Outbox without the sheet"
    );
    match out.outs.as_slice() {
        [Out::Secret(secret)] => {
            let text = String::from_utf8_lossy(secret.bytes.expose()).to_string();
            assert!(text.contains(
                "\nnode id 026f61d7ee82f937f9697f4f3e44bfaaa25849cc4f526b3a57326130eba6346002\n"
            ));
            assert!(
                text.contains(&private),
                "the key as Core Lightning's file holds it"
            );
        }
        _ => panic!("the node key goes to the secrets sheet"),
    }
    let (store, id) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    let open = TestView::device_on(Network::Testnet)
        .with_selftest_passed()
        .with_vaults(Box::new(Shelf(store, id)));
    let cx = open.ctx();
    assert!(flow.refuses(&LightningOwn::Save, &cx.view).is_none());
    let mut save = own(&mut flow, LightningOwn::Save, &cx);
    assert_eq!(save.changes.len(), 1, "one note put");
    let record = match faraday_app_test::changed(save.changes.remove(0)).0 {
        AnyChange::Vaults(vaults::Change::Put(put)) => put.record,
        _ => panic!("the node key goes into the vault as a record"),
    };
    assert_eq!(record.kind, faraday_vault::records::kind::NOTE);
    let note = String::from_utf8_lossy(
        record
            .field(faraday_vault::records::field::NOTE)
            .expect("the note's text"),
    )
    .to_string();
    assert!(note.contains(
        "\nnode id 026f61d7ee82f937f9697f4f3e44bfaaa25849cc4f526b3a57326130eba6346002\n"
    ));
    assert!(note.contains(&private));
}

/// Invariant: A read whose words or passphrase were changed while it was out leaves no node: the node that comes is of what was typed before.
/// Regression: Typing on while an aezeed was read drew the earlier words' node over the words now in the field.
/// Owner: app
#[test]
fn a_node_read_of_words_changed_since_is_dropped() {
    let view = view();
    let cx = view.ctx();
    let key = Key::Char('x');
    for changed in [
        LightningOwn::Words(faraday_text_field::Msg::Key(key)),
        LightningOwn::Pass(faraday_pass_field::Msg::Key(
            key,
            faraday_pass_field::By::Screen,
        )),
    ] {
        let mut flow = LightningFlow::new();
        let _ = flow.own(LightningOwn::Pick(NodeSource::Aezeed), &cx);
        type_words(&mut flow, "above judge", &cx);
        let fx = own(&mut flow, LightningOwn::Read, &cx);
        let _ = flow.own(changed, &cx);
        assert!(!flow.running());
        answer(&mut flow, fx, Ok(ones()), &cx);
        assert!(flow.node().is_none());
        assert_eq!(flow.at(), LightningStep::Words);
    }
}

/// Invariant: After a stick stopped the page waiting for a read and the person cancelled, the next read's own answer opens the Node card, whatever the earlier read answers late.
/// Regression: Cancel counted the reads again from one, so the session's word that the earlier read was stopped ended the wait for the new one, and its node was dropped with nothing said.
/// Owner: app
#[test]
fn a_read_after_a_cancel_is_not_ended_by_the_answer_of_the_one_before() {
    let view = view();
    let cx = view.ctx();
    let mut flow = LightningFlow::new();
    let read = |flow: &mut LightningFlow| {
        let _ = flow.own(LightningOwn::Pick(NodeSource::Aezeed), &cx);
        type_words(flow, "above judge", &cx);
        own(flow, LightningOwn::Read, &cx)
    };
    let before = read(&mut flow);
    let stuck = self::view().with_stick_attached();
    let _ = flow.notice(&Notice::Facts(FactsChanged::Sticks), &stuck.ctx());
    let _ = faraday_app_test::discarded(&mut flow);
    let after = read(&mut flow);
    answer(&mut flow, before, Err(NodeRefusal::Stopped), &cx);
    assert!(flow.running(), "the new read is still waited for");
    answer(&mut flow, after, Ok(ones()), &cx);
    assert!(flow.node().is_some());
    assert_eq!(flow.at(), LightningStep::Node);
}

/// Invariant: Typing goes to the box pressed last, and to the words again when another source is picked.
/// Regression: With the passphrase's box pressed for one source, the next source's words were typed into its passphrase.
/// Owner: app
#[test]
fn typing_goes_to_the_box_pressed_last_and_to_the_words_of_a_new_source() {
    use faraday_pass_field::{Press, Which};
    let view = view();
    let cx = view.ctx();
    let mut flow = LightningFlow::new();
    let _ = flow.own(LightningOwn::Pick(NodeSource::CoreLightning), &cx);
    let boxed = || LightningOwn::Pass(faraday_pass_field::Msg::Press(Press::Box(Which::First)));
    let _ = flow.own(boxed(), &cx);
    assert!(flow.pass_focus());
    let words = faraday_text_field::Msg::Press(faraday_text_field::Press::Field);
    let _ = flow.own(LightningOwn::Words(words), &cx);
    assert!(!flow.pass_focus());
    let _ = flow.own(boxed(), &cx);
    let _ = flow.own(LightningOwn::Pick(NodeSource::Aezeed), &cx);
    assert!(!flow.pass_focus());
}
