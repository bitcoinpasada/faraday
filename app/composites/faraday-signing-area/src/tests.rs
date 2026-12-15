//! What the signing composite does with its children's messages, notices and scans.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Carried, Feature, Notice, ScanFor};
use faraday_text::secret::SecretText;

use crate::{Body, Msg, Out, Page, Signing, State, body};

/// The presses Decode's page leaves, as the composite draws it.
fn decode_hits(view: &TestView, state: &State) -> Vec<faraday_decode::DecodePress> {
    use faraday_present::Drawn as _;
    let hits = view.showing(|v, s| {
        let body = body(state, Page::Decode, v, s);
        faraday_app_test::hits_of((480, 3000), |ui| body.draw(ui))
    });
    hits.into_iter()
        .filter_map(|h| match h.press {
            crate::Press::Decode(faraday_present::FlowPress::Own(p)) => Some(p),
            _ => None,
        })
        .collect()
}

/// Whether Decode's field is drawn on the page the composite draws.
fn field(view: &TestView, state: &State) -> bool {
    decode_hits(view, state)
        .iter()
        .any(|p| matches!(p, faraday_decode::DecodePress::Field(_)))
}

/// Whether Decode's page shows a transaction taken apart: its Another is drawn, which the
/// Transaction card has not.
fn shown(view: &TestView, state: &State) -> bool {
    decode_hits(view, state).contains(&faraday_decode::DecodePress::Another)
}

fn decode(press: faraday_decode::DecodePress) -> Msg {
    Msg::Decode(faraday_decode::Press::Own(press).into())
}

/// Invariant: A message for Decode reaches it: Type it opens the field on the page the composite draws.
/// Regression: The composite dropped what it was sent for Decode, so a press on its page did nothing and the page stayed on the files.
/// Owner: app
#[test]
fn a_message_reaches_decode() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    assert!(!field(&view, &state));
    let _ = Signing::update(&mut state, decode(faraday_decode::DecodePress::TypeIt), &cx);
    assert!(field(&view, &state));
}

/// Invariant: A lock wipes the text typed into Decode's field: the field is not held or drawn after.
/// Regression: The composite's lock did not reach Decode, so a mistyped transaction or key stayed in the field for the next person.
/// Owner: app
#[test]
fn a_lock_wipes_what_decode_holds() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    let _ = Signing::update(&mut state, decode(faraday_decode::DecodePress::TypeIt), &cx);
    let typed = faraday_text::secret::SecretText::of("0100");
    let _ = Signing::update(
        &mut state,
        Msg::Decode(faraday_decode::Msg::pasted(typed)),
        &cx,
    );
    assert!(field(&view, &state));
    state.at_lock();
    assert!(!field(&view, &state));
}

/// Whether Check a signed message's page, as the composite draws it, shows a checked result: its Another control is drawn, which the Pick card has not.
fn check_page_shows_a_result(view: &TestView, state: &State) -> bool {
    use faraday_present::Drawn as _;
    let hits = view.showing(|v, s| {
        let body = body(state, Page::CheckMessage, v, s);
        faraday_app_test::hits_of((480, 3000), |ui| body.draw(ui))
    });
    hits.iter().any(|h| {
        h.press
            == crate::Press::Messages(faraday_messages::Press::Check(
                faraday_present::FlowPress::Own(faraday_messages::CheckPress::Another),
            ))
    })
}

/// Invariant: A scan of a signed message is answered to the page that asked, once: a Check a signed message scan brings Check's checked result, a Sign a message scan leaves Check as it was, and leaving the pages ends the ask.
/// Regression: A scan of a signed message reached Sign a message (or the reverse), or an answer that came after the person left the pages was still taken.
/// Owner: app
#[test]
fn a_message_scan_is_answered_to_its_page_once_and_ends_when_the_pages_are_left() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    // The signature of a published example: Trezor's, for its address and message.
    let signed = SecretText::of(
        "bc1qannfxke2tfd4l7vhepehpvt05y83v3qsf6nfkk\nILVddgDZ6afipJFV3fPP2455bCB/qrgzAQ+kH7eCiIm8R89iNIp6qgkjwIMqWJ+rVB6PEutU+3EckOIwfw9msZQ=\nThis is an example of a signed message.",
    );
    assert!(!check_page_shows_a_result(&view, &state));

    // Sign a message's scan does not reach Check.
    let fx = Signing::update(&mut state, Msg::Asked(ScanFor::Message), &cx);
    assert!(matches!(
        seen(fx).outs.as_slice(),
        [Out::Scan(ScanFor::Message)]
    ));
    let _ = Signing::update(&mut state, Msg::Scanned(signed.clone()), &cx);
    assert!(!check_page_shows_a_result(&view, &state));

    // Check's scan brings its result, once.
    let _ = Signing::update(&mut state, Msg::Asked(ScanFor::CheckMessage), &cx);
    let _ = Signing::update(&mut state, Msg::Scanned(signed.clone()), &cx);
    assert!(check_page_shows_a_result(&view, &state));
    let _ = Signing::update(&mut state, Msg::Show(Page::CheckMessage), &cx);
    let _ = Signing::update(
        &mut state,
        Msg::Messages(faraday_messages::Msg::Check(faraday_kernel::FlowMsg::Own(
            faraday_messages::CheckOwn::Another,
        ))),
        &cx,
    );
    assert!(!check_page_shows_a_result(&view, &state));
    let _ = Signing::update(&mut state, Msg::Scanned(signed.clone()), &cx);
    assert!(
        !check_page_shows_a_result(&view, &state),
        "the answer was taken once"
    );

    // Leaving the pages ends an ask.
    let _ = Signing::update(&mut state, Msg::Asked(ScanFor::CheckMessage), &cx);
    let _ = Signing::notice(&mut state, &Notice::Hide, &cx);
    let _ = Signing::notice(&mut state, &Notice::Left, &cx);
    let _ = Signing::update(&mut state, Msg::Scanned(signed), &cx);
    assert!(!check_page_shows_a_result(&view, &state));
}

/// Invariant: A message scanned at Sign a message's Message card fills its field: the card the composite draws shows the scanned text, and Check a signed message is left as it was.
/// Regression: The composite sent a scanned message on as plain text Sign's field did not take, or dropped it, so the message signed was not the one scanned.
/// Owner: app
#[test]
fn a_message_scanned_at_sign_fills_its_field() {
    let spending = faraday_testkit::kits()
        .into_iter()
        .find(|k| k.id == "spending")
        .expect("the Spending kit");
    let view = TestView::device_on(faraday_bip::keys::Network::Testnet)
        .with_selftest_passed()
        .with_key(faraday_testkit::test_seeds()[0])
        .with_loaded_wallet(spending);
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    let _ = Signing::update(&mut state, Msg::Show(Page::Message), &cx);
    let id = cx.view.session.wallets()[0].id;
    let _ = Signing::update(
        &mut state,
        Msg::Messages(faraday_messages::Msg::Sign(faraday_kernel::FlowMsg::Own(
            faraday_messages::SignOwn::Wallet(id),
        ))),
        &cx,
    );
    let _ = Signing::update(&mut state, Msg::Asked(ScanFor::Message), &cx);
    let _ = Signing::update(
        &mut state,
        Msg::Scanned(SecretText::of("scanned words")),
        &cx,
    );
    let texts = view.showing(|v, s| {
        use faraday_present::Drawn as _;
        let body = body(&state, Page::Message, v, s);
        faraday_app_test::texts_of((480, 3000), |ui| body.draw(ui))
    });
    assert!(
        texts.iter().any(|t| t.contains("scanned words")),
        "the Message card holds the scanned text: {texts:?}"
    );
    assert!(!check_page_shows_a_result(&view, &state));
}

/// Invariant: Each message page draws its own flow, whichever page the area was last told of: Back or Forward to Sign a message after Check a signed message draws Sign's cards.
/// Regression: Both pages drew the flow of the page last shown by a tile, so Back from Check a signed message showed Check's cards on Sign a message's page.
/// Owner: app
#[test]
fn a_message_page_draws_its_own_flow_after_the_other_was_shown() {
    use faraday_messages::Model as M;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    let _ = Signing::update(&mut state, Msg::Show(Page::CheckMessage), &cx);
    let draws = |page| {
        view.showing(|v, s| match body(&state, page, v, s) {
            Body::Message(M::Sign(_)) | Body::CheckMessage(M::Sign(_)) => "sign",
            Body::Message(M::Check(_)) | Body::CheckMessage(M::Check(_)) => "check",
            _ => "other",
        })
    };
    assert_eq!(draws(Page::Message), "sign");
    assert_eq!(draws(Page::CheckMessage), "check");
}

/// Invariant: Decode's Scan is asked up through the composite and its answer comes back to Decode once, its transaction taken apart; an answer with no scan asked is dropped.
/// Regression: The composite carried the ask up but nothing back, so a scanned transaction never reached Decode.
/// Owner: app
#[test]
fn a_scan_answer_comes_back_to_decode_once() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    let tx = "0100000001c997a5e56e104102fa209c6a852dd90660a20b2d9c352423edce25857fcd3704000000004847304402204e45e16932b8af514961a1d3a1a25fdf3f4f7732e9d624c6c61548ab5fb8cd410220181522ec8eca07de4860a4acdd12909d831cc56cbbac4622082221a8768d1d0901ffffffff0200ca9a3b00000000434104ae1a62fe09c5f51b13905f07f06b99a2f7159b2225f374cd378d71302fa28414e7aab37397f554a7df5f142c21c1b7303b8a0626f1baded5c72a704f7e6cd84cac00286bee0000000043410411db93e1dcdb8a016b49840f8c53bc1eb68a382e97b1482ecad7b148a6909a5cb2e0eaddfb84ccf9744464f82e160bfa9b8b64f9d4c03f999b8643f656b412a3ac00000000";
    // Nothing asked: the answer is dropped.
    let _ = Signing::update(&mut state, Msg::Scanned(SecretText::of(tx)), &cx);
    assert!(!shown(&view, &state));
    // Decode's Scan goes up as the composite's own, then the answer reaches Decode.
    let fx = Signing::update(&mut state, decode(faraday_decode::DecodePress::Scan), &cx);
    let then = seen(fx).thens;
    assert!(matches!(then.as_slice(), [Msg::DecodeAsked(ScanFor::Psbt)]));
    let fx = Signing::update(&mut state, Msg::DecodeAsked(ScanFor::Psbt), &cx);
    assert!(matches!(
        seen(fx).outs.as_slice(),
        [Out::Scan(ScanFor::Psbt)]
    ));
    let _ = Signing::update(&mut state, Msg::Scanned(SecretText::of(tx)), &cx);
    assert!(shown(&view, &state));
    // The answer was taken once: Another puts the result away, and the same answer again is dropped.
    let _ = Signing::update(
        &mut state,
        decode(faraday_decode::DecodePress::Another),
        &cx,
    );
    assert!(!shown(&view, &state));
    let _ = Signing::update(&mut state, Msg::Scanned(SecretText::of(tx)), &cx);
    assert!(!shown(&view, &state));
}

/// Invariant: What Decode is sent, a press included, is withheld from a log and a replay at the composite, as the text it may carry is.
/// Regression: The composite's Decode variant was public, so Decode's withheld message read as public one level up.
/// Owner: app
#[test]
fn what_decode_is_sent_is_never_public() {
    use faraday_kernel::Message;
    assert!(
        Msg::Decode(faraday_decode::Msg::pasted(SecretText::of("0100")))
            .public()
            .is_none()
    );
}

/// The presses Check a signer's page leaves, as the composite draws it.
fn signer_hits(view: &TestView, state: &State) -> Vec<faraday_decode::SignerPress> {
    use faraday_present::Drawn as _;
    let hits = view.showing(|v, s| {
        let body = body(state, Page::SignerCheck, v, s);
        faraday_app_test::hits_of((480, 3000), |ui| body.draw(ui))
    });
    hits.into_iter()
        .filter_map(|h| match h.press {
            crate::Press::Signer(faraday_present::FlowPress::Own(p)) => Some(p),
            _ => None,
        })
        .collect()
}

/// Invariant: A PSBT scanned for Check a signer's Sent card, binary as a code, goes to that card and nowhere else: the Returned card opens, Decode shows nothing, and nothing goes to Files or Spend (SIGNER-CHECK §3).
/// Regression: The composite handed a signer's binary scan to Decode, or dropped it, so the card stayed empty.
/// Owner: app
#[test]
fn a_psbt_scanned_for_check_a_signer_reaches_its_card_only() {
    use faraday_decode::{SignerPress, Slot};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    let _ = Signing::update(
        &mut state,
        Msg::Decode(faraday_decode::Msg::signer_open()),
        &cx,
    );
    assert!(signer_hits(&view, &state).contains(&SignerPress::Scan(Slot::Sent)));
    let fx = Signing::update(
        &mut state,
        Msg::Press(crate::Press::Signer(faraday_present::FlowPress::Own(
            SignerPress::Scan(Slot::Sent),
        ))),
        &cx,
    );
    let then = seen(fx).thens;
    assert!(matches!(
        then.as_slice(),
        [Msg::DecodeAsked(ScanFor::CheckSent)]
    ));
    let fx = Signing::update(&mut state, Msg::DecodeAsked(ScanFor::CheckSent), &cx);
    assert!(matches!(
        seen(fx).outs.as_slice(),
        [Out::Scan(ScanFor::CheckSent)]
    ));
    let sent = include_bytes!("../../../../core/faraday-samples/data/signer-sent.psbt");
    let fx = Signing::update(
        &mut state,
        Msg::ScannedCode(faraday_port::bytes::Bytes::new(sent.to_vec())),
        &cx,
    );
    assert!(seen(fx).outs.is_empty(), "the scan went past the card");
    let hits = signer_hits(&view, &state);
    assert!(
        hits.contains(&SignerPress::Scan(Slot::Returned)),
        "the Sent card did not take the scan"
    );
    assert!(!shown(&view, &state), "Decode took the scan");
}

/// Spend's page as the composite draws it at `size`: its presses and its texts.
fn spend_frame(view: &TestView, state: &State, size: (u16, u16)) -> (Vec<SpendPress>, Vec<String>) {
    use faraday_present::Drawn as _;
    view.showing(|v, s| {
        let body = body(state, Page::Spend, v, s);
        let hits = faraday_app_test::hits_of(size, |ui| body.draw(ui));
        let texts = faraday_app_test::texts_of(size, |ui| body.draw(ui));
        let presses = hits
            .into_iter()
            .filter_map(|h| match h.press {
                crate::Press::Spend(p) => Some(p),
                _ => None,
            })
            .collect();
        (presses, texts)
    })
}

type SpendPress = faraday_present::FlowPress<faraday_spend::Step, faraday_spend::Press>;

/// `msg` through the composite, and every message it sends itself after it; what went up and
/// the changes asked.
fn run(
    state: &mut State,
    view: &TestView,
    msg: Msg,
) -> (Vec<Out>, Vec<faraday_kernel::ChangeFor<Msg>>) {
    let cx = view.ctx();
    let mut queue = vec![msg];
    let (mut outs, mut changes) = (Vec::new(), Vec::new());
    while let Some(m) = queue.pop() {
        let fx = seen(Signing::update(state, m, &cx));
        outs.extend(fx.outs);
        changes.extend(fx.changes);
        queue.extend(fx.thens);
    }
    (outs, changes)
}

/// The drawn press `want` on Spend's page at `size`, through the composite.
fn spend_touch(
    state: &mut State,
    view: &TestView,
    size: (u16, u16),
    want: SpendPress,
) -> (Vec<Out>, Vec<faraday_kernel::ChangeFor<Msg>>) {
    let (hits, texts) = spend_frame(view, state, size);
    assert!(hits.contains(&want), "drawn at {size:?}: {texts:?}");
    run(state, view, Msg::Press(crate::Press::Spend(want)))
}

/// The Savings spend offered to the composite and taken by its drawn Continues to Collect.
fn at_collect(view: &TestView, size: (u16, u16)) -> State {
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    offer_savings(&mut state, view);
    to_collect(&mut state, view, size);
    state
}

/// The Savings spend, unsigned, offered as "spend.psbt".
fn offer_savings(state: &mut State, view: &TestView) {
    let (unsigned, _) = faraday_testkit::spend().expect("the Savings spend");
    let _ = run(
        state,
        view,
        Msg::Spend(faraday_kernel::FlowMsg::Own(faraday_spend::Own::Offer {
            name: faraday_text::Text::of("spend.psbt"),
            bytes: faraday_port::bytes::Bytes::new(unsigned),
        })),
    );
}

/// The open spend taken by its drawn Continues to Signers, and Collect a signature touched.
fn to_collect(state: &mut State, view: &TestView, size: (u16, u16)) {
    let collect = SpendPress::Open(faraday_spend::Step::Collect);
    for _ in 0..10 {
        let (hits, _) = spend_frame(view, state, size);
        if hits.contains(&collect) {
            let _ = spend_touch(state, view, size, collect.clone());
            return;
        }
        let _ = spend_touch(state, view, size, SpendPress::continue_hit());
    }
    panic!("Collect a signature was never drawn");
}

/// Whether the drawn Collect card says a key's signature is in and verified.
fn verified(view: &TestView, state: &State) -> bool {
    spend_frame(view, state, (1600, 1100))
        .1
        .iter()
        .any(|t| t == faraday_strings::EN.step_verified)
}

/// The demo session holding the Savings wallet and one of its keys.
fn savings_view() -> TestView {
    TestView::demo()
        .with_key(faraday_testkit::test_seeds()[0])
        .with_loaded_wallet(faraday_testkit::kits()[0].clone())
}

/// Collect's Scan a copy, touched where it is drawn: the camera is asked for a PSBT.
fn scan_a_copy(state: &mut State, view: &TestView, size: (u16, u16)) {
    let (outs, _) = spend_touch(
        state,
        view,
        size,
        SpendPress::Own(faraday_spend::Press::ScanCopy),
    );
    assert!(matches!(outs.as_slice(), [Out::Scan(ScanFor::Psbt)]));
}

/// Invariant: A cosigner's copy scanned on Collect's Scan a copy, as text (base64) or as a binary code, is merged into the spend and the cosigner's key reads Verified.
/// Regression: The composite dropped Spend's scan answer (or gave it to Decode), so a copy by camera never reached the spend.
/// Owner: app
#[test]
fn a_cosigners_copy_scanned_on_collect_is_merged() {
    let view = savings_view();
    let (_, cosigned) = faraday_testkit::spend().expect("the Savings spend");
    let text = faraday_spend::read_psbt(&view.ctx(), &cosigned)
        .expect("a PSBT")
        .to_base64();
    let size = (1600, 1100);
    let mut state = at_collect(&view, size);
    assert!(!verified(&view, &state));
    scan_a_copy(&mut state, &view, size);
    let _ = run(&mut state, &view, Msg::Scanned(SecretText::of(&text)));
    assert!(verified(&view, &state), "the scanned text merged");

    let mut state = at_collect(&view, size);
    scan_a_copy(&mut state, &view, size);
    let code = faraday_port::bytes::Bytes::new(cosigned);
    let _ = run(&mut state, &view, Msg::ScannedCode(code));
    assert!(verified(&view, &state), "the scanned code merged");
}

/// Invariant: A scanned copy of another transaction is refused, the refusal naming it "Scanned", and the spend stays as it was: no key reads Verified.
/// Regression: A scanned PSBT of another transaction is merged, or refused with no word of why (main 412040f8b).
/// Owner: app
#[test]
fn a_scanned_copy_of_another_transaction_is_refused() {
    let view = savings_view();
    let other = faraday_testkit::unsigned(&faraday_testkit::kits()[1]).expect("another spend");
    let text = faraday_spend::read_psbt(&view.ctx(), &other)
        .expect("a PSBT")
        .to_base64();
    let mut state = at_collect(&view, (1600, 1100));
    scan_a_copy(&mut state, &view, (1600, 1100));
    let _ = run(&mut state, &view, Msg::Scanned(SecretText::of(&text)));
    let said = faraday_text::Text::fill(
        faraday_strings::EN.wallet_psbt_other_transaction,
        &[faraday_strings::EN.decode_scanned_source],
    );
    let texts = spend_frame(&view, &state, (1600, 1100)).1;
    assert!(texts.iter().any(|t| t.contains(said.as_str())), "{texts:?}");
    assert!(!verified(&view, &state));
}

/// Invariant: A lock while Collect's scan or its read of a held copy is in flight leaves nothing of the spend drawn, and the answer that comes after is dropped: a spend opened again on the same PSBT does not take it.
/// Regression: A copy asked for before a lock is merged into the next spend opened after it.
/// Owner: app
#[test]
fn a_lock_drops_collects_scan_and_read_in_flight() {
    let size = (1600, 1100);
    let view =
        savings_view().with_inbox_file("cosigner.psbt", faraday_kernel::session::FileKind::Psbt);
    let (_, cosigned) = faraday_testkit::spend().expect("the Savings spend");

    let mut state = at_collect(&view, size);
    scan_a_copy(&mut state, &view, size);
    state.at_lock();
    let (hits, _) = spend_frame(&view, &state, size);
    assert!(
        !hits
            .iter()
            .any(|h| matches!(h, SpendPress::Own(faraday_spend::Press::ScanCopy))),
        "the spend is gone"
    );
    offer_savings(&mut state, &view);
    to_collect(&mut state, &view, size);
    let code = faraday_port::bytes::Bytes::new(cosigned.clone());
    let _ = run(&mut state, &view, Msg::ScannedCode(code));
    assert!(!verified(&view, &state), "the scan asked before the lock");

    let mut state = at_collect(&view, size);
    let copy = SpendPress::Own(faraday_spend::Press::CollectFile(
        faraday_kernel::FileId::minted(100),
    ));
    let (_, changes) = spend_touch(&mut state, &view, size, copy.clone());
    assert_eq!(changes.len(), 1, "the copy is read");
    state.at_lock();
    let (hits, _) = spend_frame(&view, &state, size);
    assert!(!hits.contains(&copy), "the spend is gone");
    offer_savings(&mut state, &view);
    to_collect(&mut state, &view, size);
    for change in changes {
        let (_, reply) = faraday_app_test::changed(change);
        let (msg, _) = reply(faraday_kernel::shared::Done::Session(
            faraday_kernel::shared::session::Done::TakeFile(Ok(faraday_port::bytes::Bytes::new(
                cosigned.clone(),
            ))),
        ));
        let _ = run(&mut state, &view, msg);
    }
    assert!(!verified(&view, &state), "the read asked before the lock");
}

/// A stick in the port, holding nothing.
fn a_stick() -> faraday_port::storage::StickInfo {
    faraday_port::storage::StickInfo {
        id: faraday_port::storage::StickId(faraday_text::Text::of("one")),
        label: faraday_text::Text::of("FIRST"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: Default::default(),
    }
}

/// The Savings session (`savings_view`), a stick in or not, and these files in the Outbox.
fn finish_view(stick: bool, outbox: &[&str]) -> TestView {
    let mut view = savings_view();
    for name in outbox {
        view = view.with_outbox_named(name);
    }
    if stick {
        view = view.with_sticks(vec![a_stick()]);
    }
    view
}

/// The Outbox puts among `changes` answered as an owner would, the file given handle `200 + n`
/// for the `n`th: the names they went out under.
fn put_all(
    state: &mut State,
    view: &TestView,
    changes: Vec<faraday_kernel::ChangeFor<Msg>>,
) -> Vec<String> {
    use faraday_kernel::shared::{AnyChange, Done, session};
    let mut names = Vec::new();
    for change in changes {
        let (any, reply) = faraday_app_test::changed(change);
        let AnyChange::Session(session::Change::PutOutbox(put)) = any else {
            continue;
        };
        names.push(put.name.as_str().to_string());
        let n = u32::try_from(names.len()).unwrap_or(0);
        let id = faraday_kernel::FileId::minted(200 + n);
        let (msg, _) = reply(Done::Session(session::Done::PutOutbox(Ok(id))));
        let _ = run(state, view, msg);
    }
    names
}

/// The Savings spend signed by both its keys offered to the composite, taken by its drawn
/// Continues to Finish, and its results put in the Outbox by Finish's drawn Make again, as an
/// owner would: the names they went out under, the finished transaction's first.
fn at_finish(view: &TestView, size: (u16, u16)) -> (State, [String; 2]) {
    use faraday_spend::{Press as P, Step};
    let cx = view.ctx();
    let mut state = Signing::start(&mut Carried::empty(), &cx).0;
    let signed = faraday_testkit::spend_complete().expect("the Savings spend, signed");
    let _ = run(
        &mut state,
        view,
        Msg::Spend(faraday_kernel::FlowMsg::Own(faraday_spend::Own::Offer {
            name: faraday_text::Text::of("pay.psbt"),
            bytes: faraday_port::bytes::Bytes::new(signed),
        })),
    );
    let tx_out = SpendPress::Own(P::TxToOutbox);
    for _ in 0..10 {
        let (hits, texts) = spend_frame(view, &state, size);
        if hits.contains(&tx_out) {
            break;
        }
        // Sign has nothing to do on a spend signed already: Finish is opened from the summary.
        let on = [SpendPress::continue_hit(), SpendPress::Open(Step::Finish)]
            .into_iter()
            .find(|p| hits.contains(p))
            .unwrap_or_else(|| panic!("no way on: {texts:?}"));
        let _ = spend_touch(&mut state, view, size, on);
    }
    // Finish reached, both results go out on the transaction's Make again.
    let (_, changes) = spend_touch(&mut state, view, size, tx_out);
    let mut names = put_all(&mut state, view, changes);
    names.sort_by_key(|n| !n.ends_with(".txn"));
    match names.as_slice() {
        [tx, signed] if tx.ends_with(".txn") && signed.ends_with(".psbt") => {
            let names = [tx.clone(), signed.clone()];
            (state, names)
        }
        _ => panic!("both results put: {names:?}"),
    }
}

/// Invariant: Finish's drawn Write, pressed with a stick in, sends the finished transaction to the stick and then reads Writing, offering no second press, while the file waits; once the file leaves the Outbox it is a Written row and Write is offered for the signed PSBT; with both gone Write reads Written and neither Remove nor Make again is drawn. A stick pulled while it writes leaves Write dimmed with each file waiting for a stick, and Write is offered again once a stick is in.
/// Regression: Write stays offered while the visit writes and a second press writes the transaction again; Finish offers Make again for a written transaction, which puts it back for the next stick; or Write stays Writing forever after the stick is pulled.
/// Owner: app
#[test]
fn finishs_drawn_write_says_writing_then_written() {
    use faraday_spend::Press as P;
    use faraday_strings::EN;
    let write = SpendPress::Own(P::Write);
    let gone_rows = [
        P::RemoveSigned,
        P::RemoveTx,
        P::SignedToOutbox,
        P::TxToOutbox,
    ]
    .map(SpendPress::Own);
    // Wide, where Finish's take-away stands in the frame; at 480x640 it is below the fold.
    let size = (1600, 1100);
    let (mut state, [tx, signed]) = at_finish(&finish_view(true, &[]), size);
    let (tx, signed) = (tx.as_str(), signed.as_str());
    let both = finish_view(true, &[signed, tx]);
    let (outs, _) = spend_touch(&mut state, &both, size, write.clone());
    assert!(
        matches!(outs.as_slice(), [Out::Write(n)] if n.as_str() == tx),
        "the transaction goes first"
    );
    let (hits, texts) = spend_frame(&both, &state, size);
    assert!(!hits.contains(&write), "a second press is offered");
    assert!(texts.iter().any(|t| t == EN.take_away_writing), "{texts:?}");

    // The transaction was written and left the Outbox.
    let signed_left = finish_view(true, &[signed]);
    let (hits, texts) = spend_frame(&signed_left, &state, size);
    assert!(
        hits.contains(&write),
        "Write for the signed PSBT: {texts:?}"
    );
    assert!(
        !hits.contains(&SpendPress::Own(P::TxToOutbox)),
        "Make again of a written transaction"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains(EN.pull_line_written_checked)),
        "{texts:?}"
    );
    let (outs, _) = spend_touch(&mut state, &signed_left, size, write.clone());
    assert!(matches!(outs.as_slice(), [Out::Write(n)] if n.as_str() == signed));

    let none_left = finish_view(true, &[]);
    let (hits, texts) = spend_frame(&none_left, &state, size);
    assert!(!hits.contains(&write), "{texts:?}");
    assert!(
        !gone_rows.iter().any(|g| hits.contains(g)),
        "Remove or Make again of a written result: {texts:?}"
    );
    let written = texts
        .iter()
        .filter(|t| *t == EN.pull_line_written_checked)
        .count();
    assert_eq!(
        written, 3,
        "two Written rows and Write reading Written: {texts:?}"
    );

    // The stick pulled while the transaction is written.
    let (mut state, _) = at_finish(&finish_view(true, &[]), size);
    let _ = spend_touch(&mut state, &both, size, write.clone());
    let pulled = finish_view(false, &[signed, tx]);
    let _ = Signing::notice(
        &mut state,
        &Notice::Facts(faraday_kernel::FactsChanged::Sticks),
        &pulled.ctx(),
    );
    let (hits, texts) = spend_frame(&pulled, &state, size);
    assert!(!hits.contains(&write), "Write with no stick: {texts:?}");
    assert!(
        !texts.iter().any(|t| t == EN.take_away_writing),
        "still Writing with the stick pulled: {texts:?}"
    );
    let waiting = faraday_text::Text::fill(EN.files_waiting_medium, &[EN.medium_a_stick_inline]);
    assert_eq!(
        texts.iter().filter(|t| *t == waiting.as_str()).count(),
        2,
        "each file waits for a stick: {texts:?}"
    );
    let (hits, texts) = spend_frame(&both, &state, size);
    assert!(
        hits.contains(&write),
        "Write again with a stick in: {texts:?}"
    );
}
