//! What the device composite does with an area's reveal and scan and the answers to them.

use faraday_app_test::{TestView, seen};
use faraday_forms::Form;
use faraday_kernel::{AtLock, Carried, Ctx, Feature, FlowMsg, Gate};
use faraday_key_making::{Press as Making, Way};
use faraday_keygen::{Own, Press as KeyPress, Start};
use faraday_text::secret::SecretText;

use crate::{CameraChild, Device, Msg, Out, State};

mod convert_scan;
mod decode_scan;
mod key_copy;
mod krux_contents;
mod lock_write;
mod sweep_scan;
mod vault_changed;
mod vault_offers;
mod word_list_keys;

/// Runs a message and every message it queues, as the runtime does, and gives what went up.
fn settle(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Vec<Out> {
    let mut outs = Vec::new();
    let mut waiting = vec![msg];
    while let Some(msg) = waiting.pop() {
        let fx = seen(Device::update(state, msg, cx));
        outs.extend(fx.outs);
        waiting.extend(fx.thens);
    }
    outs
}

fn keys(m: faraday_keys_area::Msg) -> Msg {
    Msg::Keys(m)
}

/// New key at the step where the made words wait to be shown.
fn new_key_made(state: &mut State, cx: &Ctx<'_>) {
    let own = |own| keys(faraday_keys_area::Msg::KeyGen(FlowMsg::Own(own)));
    let making = |p| own(Own::Press(KeyPress::Making(p)));
    let _ = settle(
        state,
        own(Own::Press(KeyPress::Start(
            Start::Make(Form::Words).index(),
        ))),
        cx,
    );
    let _ = settle(state, making(Making::Words(12)), cx);
    // This device's generator: the one way whose words stay behind Show words.
    let _ = settle(state, making(Making::Way(Way::Device.index())), cx);
    let _ = settle(
        state,
        keys(faraday_keys_area::Msg::KeyGen(FlowMsg::Forward)),
        cx,
    );
    let _ = settle(state, making(Making::Draw), cx);
    let drawn = faraday_key_making::Msg::Drawn(Ok(faraday_port::bytes::Bytes::new(vec![9; 32])));
    let _ = settle(state, own(Own::Making(drawn)), cx);
    let _ = settle(
        state,
        keys(faraday_keys_area::Msg::KeyGen(FlowMsg::Forward)),
        cx,
    );
}

fn show() -> Msg {
    keys(faraday_keys_area::Msg::KeyGen(FlowMsg::Own(Own::Press(
        KeyPress::Making(Making::Show),
    ))))
}

fn shown(state: &State) -> bool {
    state.keys().keygen().inner().words_shown()
}

/// New key with Show pressed while a device is held: the Devices sheet holds the press, and the
/// gate it holds is the one the answer will carry.
fn show_held(state: &mut State, cx: &Ctx<'_>) -> Gate {
    new_key_made(state, cx);
    let outs = settle(state, show(), cx);
    assert!(matches!(outs.as_slice(), [Out::Front(_)]));
    assert!(!shown(state));
    state
        .devices()
        .waiting()
        .expect("the sheet holds the press")
}

fn understood() -> Msg {
    Msg::Devices(faraday_devices::Press::Understood.into())
}

/// Invariant: A Show on New key is answered by the device check into New key, not up to the root, and a lock, a page left or the sheet's Cancel between the press and the answer drops the answer.
/// Regression: The device composite sent every answer of the device check up to the root, so the words never showed; or kept the ask across a lock, a page left or a Cancel, so a late answer showed them.
/// Owner: app
#[expect(
    clippy::disallowed_methods,
    reason = "the test makes a vault owner's gate to see it go up"
)]
#[test]
fn the_device_checks_answer_to_an_area_goes_back_into_it() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let _ = show_held(&mut state, &cx);
    // The person's I understand lets the press through.
    let outs = settle(&mut state, understood(), &cx);
    assert!(!outs.iter().any(|o| matches!(o, Out::Top(_))));
    assert!(shown(&state));
    // A gate of the vault owner's goes up to the root as it did.
    let vault = Gate::of_vaults(0).expect("a vault gate");
    let up = settle(&mut state, Msg::Cleared(vault), &cx);
    assert!(matches!(
        up.as_slice(),
        [Out::Top(faraday_kernel::Top::Cleared(g))] if *g == vault
    ));
    // Between the ask and the answer: a lock, New key's page left (the message the product sends
    // for it) and the Devices sheet's Cancel (what Back sends over it). The answer then goes
    // up as nobody's, and does not reach the area even if it comes by another way.
    for between in 0..3 {
        let mut state = Device::start(&mut Carried::empty(), &cx).0;
        let gate = show_held(&mut state, &cx);
        match between {
            0 => state.at_lock(),
            1 => {
                let _ = settle(&mut state, keys(faraday_keys_area::Msg::Left), &cx);
            }
            _ => {
                let _ = settle(&mut state, Msg::devices_away(), &cx);
            }
        }
        let outs = settle(&mut state, Msg::Cleared(gate), &cx);
        assert!(matches!(outs.as_slice(), [Out::Top(_)]));
        assert!(!shown(&state));
        let _ = settle(&mut state, keys(faraday_keys_area::Msg::Cleared(gate)), &cx);
        assert!(!shown(&state));
    }
}

/// Invariant: The Lock sheet coming up over the Devices sheet ends the press that waited under it: its late answer shows nothing.
/// Regression: The ask survived the Lock sheet replacing the Devices sheet, so the area kept a record that no sheet could answer.
/// Owner: app
#[test]
fn a_lock_sheet_over_the_devices_sheet_ends_the_ask() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let gate = show_held(&mut state, &cx);
    let lock = Msg::Power(faraday_power::Msg::Show(faraday_power::Which::LockAsk));
    let _ = settle(&mut state, lock, &cx);
    let _ = settle(&mut state, keys(faraday_keys_area::Msg::Cleared(gate)), &cx);
    assert!(!shown(&state));
}

/// Invariant: A scan Add a key asked for fills Add a key's line, and a lock or a page left between the ask and the text drops it.
/// Regression: The device composite dropped the area's scan, so no text ever came back; or kept the ask across a lock or a page left, so a scan nobody waited for landed in Add a key.
/// Owner: app
#[test]
fn a_scan_add_a_key_asked_for_fills_its_line() {
    let view = TestView::device();
    let cx = view.ctx();
    let text = || SecretText::of("xprv-scanned");
    let open_form = |state: &mut State| {
        let form = faraday_keys_area::Msg::AddKey(faraday_add_key::Msg::Form(Form::Xprv.code()));
        let _ = settle(state, keys(form), &cx);
    };
    // Add a key draws no Scan yet: the ask is the message its press will send, lifted by the
    // area (`Out::Scan`) and routed here as the composite routes it.
    let ready = |state: &mut State| {
        open_form(state);
        let ask = keys(faraday_keys_area::Msg::Asked(faraday_keys_area::Ask::Scan(
            faraday_keys_area::Asker::AddKey,
            faraday_kernel::ScanFor::AddKey,
        )));
        let outs = settle(state, ask, &cx);
        assert!(matches!(outs.as_slice(), [Out::Camera(true)]));
    };
    let read = |state: &mut State| {
        settle(
            state,
            Msg::Scan(faraday_scan::Msg::Read(faraday_scan::Kind::Text, text())),
            &cx,
        )
    };
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    ready(&mut state);
    assert!(!state.keys().add_key().typed());
    let _ = read(&mut state);
    assert!(state.keys().add_key().typed());
    // A lock, and a page left, between the ask and the text; the form is shown again after, so
    // only the dropped ask keeps the text out.
    for lock in [true, false] {
        let mut state = Device::start(&mut Carried::empty(), &cx).0;
        ready(&mut state);
        if lock {
            state.at_lock();
        } else {
            let _ = settle(&mut state, keys(faraday_keys_area::Msg::Left), &cx);
        }
        open_form(&mut state);
        // Each record is dropped on its own: the composite's (reverting its wipe in `update` or
        // `at_lock` leaves one) and the area's (an answer sent to the area directly lands nowhere).
        assert!(state.waiting.scanned().is_none());
        let _ = settle(
            &mut state,
            keys(faraday_keys_area::Msg::Scanned(text())),
            &cx,
        );
        assert!(!state.keys().add_key().typed());
        let _ = read(&mut state);
        assert!(!state.keys().add_key().typed());
    }
}

/// Invariant: A backup the last build carried that does not read is named in a notice the device passes on at start, so the person is told it was dropped.
/// Regression: The device composite throws away what the wallets area tells at start, so a backup in progress is gone with nothing said.
/// Owner: app
#[test]
fn a_kept_backup_that_does_not_read_is_named_at_the_device_start() {
    let view = TestView::device();
    let cx = view.ctx();
    let body = "version\t3\nflow\tgpg\t0\t0\t0\t\t\t1\nplan\tzz\t\t0\t0\tp\n";
    let mut bad = Carried::from_carry(
        faraday_port::storage::Carry {
            inbox: Vec::new(),
            outbox: Vec::new(),
            kept: vec![(
                faraday_text::Text::of("backup_flow.kept"),
                faraday_port::bytes::Bytes::new(body.as_bytes().to_vec()),
            )],
        },
        false,
    )
    .0;
    let (_, fx) = Device::start(&mut bad, &cx);
    assert_eq!(seen(fx).notes.len(), 1);
    let (_, fx) = Device::start(&mut Carried::empty(), &cx);
    assert!(seen(fx).notes.is_empty());
}

/// The presses Decode's page leaves, on the signing page the composite presents.
fn decode_hits(view: &TestView, state: &State) -> Vec<faraday_decode::DecodePress> {
    let hits = view.showing(|v, s| {
        let body = crate::body(
            state,
            crate::Page::Signing(faraday_signing_area::Page::Decode),
            v,
            s,
        );
        faraday_app_test::hits_of((1000, 30000), |ui| {
            <crate::Body<'_> as faraday_present::Drawn<crate::Press>>::draw(&body, ui);
        })
    });
    hits.into_iter()
        .filter_map(|h| match h.press {
            crate::Press::Signing(faraday_signing_area::Press::Decode(
                faraday_present::FlowPress::Own(p),
            )) => Some(p),
            _ => None,
        })
        .collect()
}

/// Whether Decode's field is drawn on the signing page the composite presents.
fn decode_field(view: &TestView, state: &State) -> bool {
    decode_hits(view, state)
        .iter()
        .any(|p| matches!(p, faraday_decode::DecodePress::Field(_)))
}

fn decode_press(press: faraday_decode::DecodePress) -> Msg {
    Msg::Signing(faraday_signing_area::Msg::Decode(
        faraday_decode::Press::Own(press).into(),
    ))
}

/// Invariant: A message for the signing area reaches Decode through the device composite, and the page the composite presents shows it; a lock wipes what Decode holds.
/// Regression: The device composite's signing arm was a `todo!()`, so any message for the signing area panicked and its pages could not be opened.
/// Owner: app
#[test]
fn a_signing_message_reaches_decode_and_a_lock_wipes_it() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    assert!(!decode_field(&view, &state));
    let _ = settle(
        &mut state,
        decode_press(faraday_decode::DecodePress::TypeIt),
        &cx,
    );
    let typed = SecretText::of("0100");
    let _ = settle(
        &mut state,
        Msg::Signing(faraday_signing_area::Msg::Decode(
            faraday_decode::Msg::pasted(typed),
        )),
        &cx,
    );
    assert!(decode_field(&view, &state));
    state.at_lock();
    assert!(!decode_field(&view, &state));
}

/// Invariant: Decode's scan goes through the device composite to the scan feature and what it read comes back to the signing area once, its transaction taken apart; an answer nobody asked for is dropped.
/// Regression: The device composite recorded no asker for the signing area, so a scanned transaction was dropped or went to another area.
/// Owner: app
#[test]
fn a_scan_the_signing_area_asked_is_answered_to_it_once() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let shown =
        |state: &State| decode_hits(&view, state).contains(&faraday_decode::DecodePress::Another);
    let tx = "0100000001c997a5e56e104102fa209c6a852dd90660a20b2d9c352423edce25857fcd3704000000004847304402204e45e16932b8af514961a1d3a1a25fdf3f4f7732e9d624c6c61548ab5fb8cd410220181522ec8eca07de4860a4acdd12909d831cc56cbbac4622082221a8768d1d0901ffffffff0200ca9a3b00000000434104ae1a62fe09c5f51b13905f07f06b99a2f7159b2225f374cd378d71302fa28414e7aab37397f554a7df5f142c21c1b7303b8a0626f1baded5c72a704f7e6cd84cac00286bee0000000043410411db93e1dcdb8a016b49840f8c53bc1eb68a382e97b1482ecad7b148a6909a5cb2e0eaddfb84ccf9744464f82e160bfa9b8b64f9d4c03f999b8643f656b412a3ac00000000";
    let _ = settle(&mut state, Msg::Scanned(SecretText::of(tx)), &cx);
    assert!(!shown(&state));
    let _ = settle(
        &mut state,
        decode_press(faraday_decode::DecodePress::Scan),
        &cx,
    );
    let _ = settle(&mut state, Msg::Scanned(SecretText::of(tx)), &cx);
    assert!(shown(&state));
    let _ = settle(
        &mut state,
        decode_press(faraday_decode::DecodePress::Another),
        &cx,
    );
    assert!(!shown(&state));
    let _ = settle(&mut state, Msg::Scanned(SecretText::of(tx)), &cx);
    assert!(!shown(&state));
}

/// Invariant: What the signing area asks of the composite is lifted as the keys area's is: its page opens as the device's own page and its ending goes up.
/// Regression: The signing area's `Out::Open` was lost or opened a page of another area, so a Decode result's Back left the person on the wrong page.
/// Owner: app
#[test]
fn the_signing_areas_page_and_ending_go_up() {
    use crate::update::signing_out;
    use faraday_kernel::{Ending, Route};
    use faraday_signing_area::{Out as S, Page as P};
    assert!(matches!(
        signing_out(S::Open(P::NonceCheck)),
        Route::Up(Out::Open(crate::Page::Signing(P::NonceCheck)))
    ));
    assert!(matches!(
        signing_out(S::Leave(Ending::Left)),
        Route::Up(Out::Leave(Ending::Left))
    ));
}

/// Invariant: What the tools area asks of the composite is lifted as the keys area's is: its page opens as the device's own page, its ending and sample go up, and a scan it asks is recorded for the tools area before it goes to the scan feature.
/// Regression: The tools area's `Out` arms were left out, so a Tools page that opened a tool, asked for a sample or for a scan did nothing, or its scan's answer went to another area.
/// Owner: app
#[test]
fn the_tools_areas_page_sample_and_scan_go_up() {
    use crate::update::tools_out;
    use faraday_kernel::{Ending, Route, SampleAsk, ScanFor};
    use faraday_tools_area::{Out as T, Page as P};
    assert!(matches!(
        tools_out(T::Open(P::Lightning)),
        Route::Up(Out::Open(crate::Page::Tools(P::Lightning)))
    ));
    assert!(matches!(
        tools_out(T::Leave(Ending::Left)),
        Route::Up(Out::Leave(Ending::Left))
    ));
    assert!(matches!(
        tools_out(T::Sample(SampleAsk::Spend)),
        Route::Up(Out::Sample(SampleAsk::Spend))
    ));
    assert!(matches!(
        tools_out(T::Scan(ScanFor::Psbt)),
        Route::To(Msg::AreaAsked(
            crate::Area::Tools,
            crate::Ask::Scan(ScanFor::Psbt)
        ))
    ));
}

/// Invariant: A tool another area holds, asked for from Tools or Check, opens that area's page, and a tool with no page of its own opens nothing.
/// Regression: The `Go` of a tool was dropped or sent to a wrong area, so a tile of the Tools catalog or a Check row that belongs to another area did nothing or opened another page.
/// Owner: app
#[test]
fn a_tool_another_area_holds_opens_its_page() {
    use crate::update::{checks_out, tools_out};
    use faraday_kernel::{Route, Tool};
    assert!(matches!(
        tools_out(faraday_tools_area::Out::Go(Tool::Decode)),
        Route::Up(Out::Open(crate::Page::Signing(
            faraday_signing_area::Page::Decode
        )))
    ));
    assert!(matches!(
        checks_out(faraday_checks_area::Out::Go(Tool::CreateWallet)),
        Route::Up(Out::Open(crate::Page::Wallets(
            faraday_wallets_area::Page::Create
        )))
    ));
    // The catalogue's Scan is the bar's: the scan sheet, on anything the camera reads.
    assert!(matches!(
        tools_out(faraday_tools_area::Out::Go(Tool::Scan)),
        Route::To(Msg::AreaAsked(
            crate::Area::Home,
            crate::Ask::Scan(faraday_kernel::ScanFor::Home)
        ))
    ));
}

/// Invariant: A press on a wallet's Add a key opens Add a key and a press on the Backups row opens the backups list; Add a key is refused while a stick is in the way, and Backups never is.
/// Regression: The session pane's Add a key or Backups answered nothing, opened another page, or Add a key went through with keys unable to load.
/// Owner: app
#[test]
fn the_session_panes_add_a_key_and_backups_open_their_pages() {
    use faraday_present::SessionPress as S;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = State::start(&mut Carried::empty(), &cx).0;
    let opened = |outs: &[Out]| match outs {
        [Out::Open(page)] => Some(*page),
        _ => None,
    };
    assert!(matches!(
        opened(&settle(&mut state, Msg::Session(S::AddKey), &cx)),
        Some(crate::Page::Keys(faraday_keys_area::Page::Entry))
    ));
    assert!(matches!(
        opened(&settle(&mut state, Msg::Session(S::Backups), &cx)),
        Some(crate::Page::Wallets(faraday_wallets_area::Page::Backups))
    ));
    assert!(Device::refuses(&state, &Msg::Session(S::AddKey), &cx.view).is_none());
    let stuck = TestView::device()
        .with_selftest_passed()
        .with_stick_attached();
    assert!(Device::refuses(&state, &Msg::Session(S::AddKey), &stuck.ctx().view).is_some());
    assert!(Device::refuses(&state, &Msg::Session(S::Backups), &stuck.ctx().view).is_none());
}

/// Invariant: What the files area asks of the composite goes to the device check or the scan feature, recorded for the files area: its reveal is asked of the device check and no other area's answer is taken for it.
/// Regression: The files area's `Out` arms were left out, so a Files page that asked for a reveal or a scan did nothing, or its ask was recorded for another area.
/// Owner: app
#[test]
fn the_files_areas_asks_are_recorded_for_it() {
    use crate::update::files_out;
    use faraday_files_area::Out as F;
    use faraday_kernel::{Gate, Route, ScanFor};
    assert!(matches!(
        files_out(F::Scan(ScanFor::Psbt)),
        Route::To(Msg::AreaAsked(
            crate::Area::Files,
            crate::Ask::Scan(ScanFor::Psbt)
        ))
    ));
    let gate = Gate::app(1);
    assert!(matches!(
        files_out(F::Reveal(gate)),
        Route::To(Msg::AreaAsked(crate::Area::Files, crate::Ask::Reveal(g))) if g == gate
    ));
}

/// Invariant: What the checks area asks of the composite is lifted as the keys area's is: its page opens as the device's own page, and a scan it asks is recorded for the checks area before it goes to the scan feature.
/// Regression: The checks area's `Out` arms were left out, so a Check page that opened another page or asked for a scan did nothing, or its scan's answer went to another area.
/// Owner: app
#[test]
fn the_checks_areas_page_and_scan_go_up() {
    use crate::update::checks_out;
    use faraday_checks_area::{Out as C, Page as P};
    use faraday_kernel::{Route, ScanFor};
    assert!(matches!(
        checks_out(C::Open(P::SeedCheck)),
        Route::Up(Out::Open(crate::Page::Checks(P::SeedCheck)))
    ));
    assert!(matches!(
        checks_out(C::Scan(ScanFor::Psbt)),
        Route::To(Msg::AreaAsked(
            crate::Area::Checks,
            crate::Ask::Scan(ScanFor::Psbt)
        ))
    ));
}

fn begin_check(for_check: bool) -> Msg {
    Msg::Checks(faraday_checks_area::Msg::begin(for_check))
}

fn check_press(press: faraday_checks_area::Press) -> Msg {
    Msg::Press(crate::Press::Checks(press))
}

/// Invariant: A message for the checks area reaches it through the device composite, and what it asks comes up as the device's own page: a seed check begun, or a row pressed, opens its page, and Check an address opens the wallets area's page.
/// Regression: The device composite's checks arms were switched off, so every message for the checks area was dropped and no Check row opened anything.
/// Owner: app
#[test]
fn a_checks_message_reaches_the_area_and_its_pages_open() {
    use faraday_checks_area::{Page as C, Press as P};
    use faraday_kernel::Tool;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let outs = settle(&mut state, begin_check(true), &cx);
    assert!(matches!(
        outs.as_slice(),
        [Out::Open(crate::Page::Checks(C::MultisigCheck))]
    ));
    let outs = settle(&mut state, check_press(P::Check(Tool::SeedCheck)), &cx);
    assert!(matches!(
        outs.as_slice(),
        [Out::Open(crate::Page::Checks(C::SeedCheck))]
    ));
    let outs = settle(&mut state, check_press(P::Check(Tool::CheckAddress)), &cx);
    assert!(matches!(
        outs.as_slice(),
        [Out::Open(crate::Page::Wallets(
            faraday_wallets_area::Page::CheckAddress
        ))]
    ));
}

/// Invariant: The Check page the device composite presents draws its rows, the seed checks' and Check an address among them, and each press of a row is the checks area's.
/// Regression: The Check page's rows of the seed checks and Check an address were left out of the grid, so the device presented a page without them.
/// Owner: app
#[test]
fn the_check_page_draws_through_the_device_composite() {
    use faraday_app_test::{hits_of, with_show};
    use faraday_checks_area::Press as P;
    use faraday_kernel::Tool;
    let view = TestView::device();
    let cx = view.ctx();
    let state = Device::start(&mut Carried::empty(), &cx).0;
    let presses: Vec<crate::Press> = with_show(|show| {
        let body = crate::body(&state, crate::Page::CHECK, &cx.view, show);
        hits_of((1000, 30000), |ui| {
            <crate::Body<'_> as faraday_present::Drawn<crate::Press>>::draw(&body, ui);
        })
        .into_iter()
        .map(|hit| hit.press)
        .collect()
    });
    for tool in [Tool::SeedCheck, Tool::MultisigCheck, Tool::CheckAddress] {
        assert!(presses.contains(&crate::Press::Checks(P::Check(tool))));
    }
}

/// Invariant: A scan the seed checks asked for goes through the device composite and its answer comes back to them: the key is read and held, and a lock wipes it.
/// Regression: The device composite sent a scan's answer for the checks area nowhere, or its lock did not reach the area, so a key read for a check was dropped or stayed for the next person.
/// Owner: app
#[test]
fn a_scanned_seed_reaches_the_seed_checks_and_a_lock_wipes_it() {
    use faraday_app_test::{hits_of, with_show};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let started = || {
        let mut state = Device::start(&mut Carried::empty(), &cx).0;
        let _ = settle(&mut state, begin_check(false), &cx);
        state
    };
    // The press that turns the camera on is the card's Scan: found among those it draws.
    let drawn: Vec<crate::Press> = with_show(|show| {
        let state = started();
        let body = crate::body(
            &state,
            crate::Page::Checks(faraday_checks_area::Page::SeedCheck),
            &cx.view,
            show,
        );
        hits_of((1000, 30000), |ui| {
            <crate::Body<'_> as faraday_present::Drawn<crate::Press>>::draw(&body, ui);
        })
        .into_iter()
        .map(|hit| hit.press)
        .collect()
    });
    let mut scanning = None;
    for press in drawn {
        let mut state = started();
        let outs = settle(&mut state, Msg::Press(press), &cx);
        if outs.iter().any(|o| matches!(o, Out::Camera(true))) {
            scanning = Some(state);
            break;
        }
    }
    let mut state = scanning.expect("the seed card draws a Scan press");
    let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
    let _ = settle(&mut state, Msg::Scanned(SecretText::of(words)), &cx);
    assert!(state.checks.holds().typed);
    state.at_lock();
    assert!(!state.checks.holds().kept);
}

/// Invariant: Type the words instead on a scan the seed checks asked for ends the scan and puts the seed checks on their typed words; with no scan waiting it changes nothing.
/// Regression: The scan's Type the words instead reached no area, so the scan ended and the card stayed on the ways in, or the words way opened for a scan nobody had asked for.
/// Owner: app
#[test]
fn type_the_words_instead_puts_the_seed_checks_on_their_words() {
    use faraday_app_test::{hits_of, with_show};
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let started = || {
        let mut state = Device::start(&mut Carried::empty(), &cx).0;
        let _ = settle(&mut state, begin_check(false), &cx);
        state
    };
    let words_field = |state: &State| -> bool {
        with_show(|show| {
            let body = crate::body(
                state,
                crate::Page::Checks(faraday_checks_area::Page::SeedCheck),
                &cx.view,
                show,
            );
            hits_of((1000, 30000), |ui| {
                <crate::Body<'_> as faraday_present::Drawn<crate::Press>>::draw(&body, ui);
            })
            .into_iter()
            .any(|hit| {
                matches!(
                    hit.press,
                    crate::Press::Checks(faraday_checks_area::Press::SeedChecks(
                        faraday_present::FlowPress::Own(faraday_seed_checks::Press::WordsField)
                    ))
                )
            })
        })
    };
    let drawn: Vec<crate::Press> = with_show(|show| {
        let state = started();
        let body = crate::body(
            &state,
            crate::Page::Checks(faraday_checks_area::Page::SeedCheck),
            &cx.view,
            show,
        );
        hits_of((1000, 30000), |ui| {
            <crate::Body<'_> as faraday_present::Drawn<crate::Press>>::draw(&body, ui);
        })
        .into_iter()
        .map(|hit| hit.press)
        .collect()
    });
    let type_words = Msg::Scan(faraday_scan::Msg::Press(faraday_scan::Press::WordsInstead));
    // No scan waits: the press is dropped.
    let mut idle = started();
    let _ = settle(&mut idle, type_words, &cx);
    assert!(!words_field(&idle));
    let mut scanning = None;
    for press in drawn {
        let mut state = started();
        let outs = settle(&mut state, Msg::Press(press), &cx);
        if outs.iter().any(|o| matches!(o, Out::Camera(true))) {
            scanning = Some(state);
            break;
        }
    }
    let mut state = scanning.expect("the seed card draws a Scan press");
    assert!(!words_field(&state));
    let type_words = Msg::Scan(faraday_scan::Msg::Press(faraday_scan::Press::WordsInstead));
    let outs = settle(&mut state, type_words, &cx);
    assert!(
        outs.iter().any(|o| matches!(o, Out::Camera(false))),
        "the camera is off"
    );
    assert!(
        words_field(&state),
        "the seed checks stand on their typed words"
    );
}

/// Invariant: Opening Explore from a tile tells the wallets area it is shown beside opening its page, and Sign a message asked of the wallets area opens the signing area's page.
/// Regression: Explore opened without being told, so it drew only its head; the wallets area's Go was dropped, so Sign a message on a found address did nothing.
/// Owner: app
#[test]
fn explore_is_told_it_is_shown_and_the_wallets_area_can_open_a_tool() {
    use crate::update::{checks_out, wallets_out};
    use faraday_kernel::{Route, Tool};
    let explore = faraday_wallets_area::Page::Explore;
    assert!(matches!(
        checks_out(faraday_checks_area::Out::Go(Tool::Explore)),
        Route::To(Msg::Wallets(faraday_wallets_area::Msg::Show(p))) if p == explore
    ));
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let outs = settle(
        &mut state,
        Msg::Wallets(faraday_wallets_area::Msg::Show(explore)),
        &cx,
    );
    assert!(matches!(
        outs.as_slice(),
        [Out::Open(crate::Page::Wallets(p))] if *p == explore
    ));
    // Sign a message is told it is shown (it begins afresh), and the device adds the page's
    // opening beside that message.
    assert!(matches!(
        wallets_out(faraday_wallets_area::Out::Go(Tool::SignMessage)),
        Route::To(Msg::Signing(faraday_signing_area::Msg::Show(
            faraday_signing_area::Page::Message
        )))
    ));
    let outs = settle(
        &mut state,
        Msg::Signing(faraday_signing_area::Msg::Show(
            faraday_signing_area::Page::Message,
        )),
        &cx,
    );
    assert!(matches!(
        outs.as_slice(),
        [Out::Open(crate::Page::Signing(
            faraday_signing_area::Page::Message
        ))]
    ));
}

/// Invariant: What the camera reads for the vault owner's ask goes up to the root once, with the ticket the vault owner asked with and as secret text; a read nobody asked for, a second read, and one after a lock go nowhere.
/// Regression: The composite had no area for the vault owner, so a paperkey's scan was read and dropped, or an answer went to another area's ask.
/// Owner: app
#[test]
fn what_the_camera_reads_for_the_vault_owner_goes_up_with_its_ticket() {
    use faraday_kernel::{ScanFor, Top, Waiting};
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let ticket = Waiting::default().begin();
    let read = |text: &str| Msg::Scanned(SecretText::of(text));
    // Nobody asked: nothing goes up.
    assert!(settle(&mut state, read("00 04 ff"), &cx).is_empty());
    let _ = settle(
        &mut state,
        Msg::AreaAsked(
            crate::Area::Vaults(ticket),
            crate::Ask::Scan(ScanFor::Paperkey),
        ),
        &cx,
    );
    let up = settle(&mut state, read("00 04 ff"), &cx);
    let [Out::Top(Top::ScanRead(t, text))] = up.as_slice() else {
        panic!("the read goes up once")
    };
    assert_eq!(*t, ticket);
    assert_eq!(text.as_str(), "00 04 ff");
    // The ask was answered: a second read has no asker.
    assert!(settle(&mut state, read("00 04 ff"), &cx).is_empty());
    // An ask then a lock: the late read has no asker.
    let _ = settle(
        &mut state,
        Msg::AreaAsked(
            crate::Area::Vaults(ticket),
            crate::Ask::Scan(ScanFor::Paperkey),
        ),
        &cx,
    );
    state.at_lock();
    assert!(settle(&mut state, read("00 04 ff"), &cx).is_empty());
}

/// Invariant: The vault owner's answer to the unlock the import asked for goes down to the Files area with its ticket and answer, which is the area that asked.
/// Regression: The device composite dropped the answer, so the import waited for ever on a vault the owner had opened or refused.
/// Owner: app
#[test]
fn the_vault_owners_unlock_answer_goes_down_to_the_files_area() {
    use faraday_kernel::Waiting;
    use faraday_kernel::feature::UnlockAnswer;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let ticket = Waiting::default().begin();
    let fx = seen(Device::update(
        &mut state,
        Msg::UnlockAnswered(ticket, UnlockAnswer::Wrong),
        &cx,
    ));
    assert!(matches!(
        fx.thens.as_slice(),
        [Msg::Files(faraday_files_area::Msg::UnlockAnswered(t, UnlockAnswer::Wrong))] if *t == ticket
    ));
}

/// Invariant: The stick visit's outs the files area passes up reach the device as `main` did, by what a person sees: a stick that came in shows the Files page, one that came in over something a lock loses raises Power's Lock sheet, and the visit's Lock begins the lock, or asks first with the sheet where the process holds something a lock loses.
/// Regression: The files area's visit outs had no arm in the device, so a stick plugged in opened nothing, an unclean process was never offered Lock and the Lock button did nothing.
/// Owner: app
#[test]
fn the_stick_visits_outs_show_the_page_and_ask_the_lock() {
    use crate::update::files_out;
    use faraday_files_area::Out as F;
    use faraday_kernel::{Holds, Route, Top};
    let to = |out| match files_out(out) {
        Route::To(msg) => msg,
        _ => panic!("the out is a message of the device's"),
    };
    assert!(matches!(files_out(F::Show), Route::Up(Out::Visit)));

    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let _ = settle(&mut state, to(F::LockFirst), &cx);
    assert!(matches!(
        state.power().sheet(),
        Some(faraday_power::Which::Stick { scan: false })
    ));
    // The pull closes the sheet the stick raised, and leaves a Lock the person asked for.
    let _ = settle(&mut state, Msg::StickPulled, &cx);
    assert!(state.power().sheet().is_none());
    let asked = Msg::Power(faraday_power::Msg::Show(faraday_power::Which::LockAsk));
    let _ = settle(&mut state, asked, &cx);
    let _ = settle(&mut state, Msg::StickPulled, &cx);
    assert!(matches!(
        state.power().sheet(),
        Some(faraday_power::Which::LockAsk)
    ));

    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let outs = settle(&mut state, to(F::Lock), &cx);
    assert!(outs.iter().any(|o| matches!(o, Out::Top(Top::Lock(_)))));
    assert!(state.power().sheet().is_none());

    let holding = TestView::device().with_holds(Holds {
        asks_first: faraday_kernel::Losses::one(faraday_kernel::Loss::new("test.loss", |s| {
            s.flow_loss_key_nowhere
        })),
        ..Holds::NONE
    });
    let cx = holding.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let outs = settle(&mut state, to(F::Lock), &cx);
    assert!(!outs.iter().any(|o| matches!(o, Out::Top(Top::Lock(_)))));
    assert!(matches!(
        state.power().sheet(),
        Some(faraday_power::Which::LockAsk)
    ));
}

/// Invariant: Spend from a backup's Lock locks at once with nothing to lose and asks first where something is, its Power off asks on the Power sheet, and its Copy files in opens a stick's visit.
/// Regression: The three asks had no arm, so the last card of Spend from a backup drew a Lock and a Power off that did nothing.
/// Owner: app
#[test]
fn spend_from_a_backups_lock_power_off_and_stick_reach_their_owners() {
    use crate::update::wallets_out;
    use faraday_kernel::{Holds, Route, Top};
    use faraday_wallets_area::Out as W;
    let to = |out| match wallets_out(out) {
        Route::To(msg) => msg,
        _ => panic!("the out is a message of the device's"),
    };
    assert!(matches!(
        wallets_out(W::Visit),
        Route::To(Msg::Files(faraday_files_area::Msg::StickVisit(
            faraday_stick_visit::Msg::Visit(faraday_stick_visit::Origin::Elsewhere)
        )))
    ));

    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let _ = settle(&mut state, to(W::PowerOff), &cx);
    assert!(matches!(
        state.power().sheet(),
        Some(faraday_power::Which::Power)
    ));

    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let outs = settle(&mut state, to(W::LockAsk), &cx);
    assert!(outs.iter().any(|o| matches!(o, Out::Top(Top::Lock(_)))));

    let holding = TestView::device().with_holds(Holds {
        asks_first: faraday_kernel::Losses::one(faraday_kernel::Loss::new("test.loss", |s| {
            s.flow_loss_key_nowhere
        })),
        ..Holds::NONE
    });
    let cx = holding.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let outs = settle(&mut state, to(W::LockAsk), &cx);
    assert!(!outs.iter().any(|o| matches!(o, Out::Top(Top::Lock(_)))));
    assert!(matches!(
        state.power().sheet(),
        Some(faraday_power::Which::LockAsk)
    ));
}

/// What the caution draws that a person can press: the foot's buttons and the hold.
fn caution_offers(view: &TestView) -> Vec<crate::PublishedPress> {
    use faraday_organisms::Offered;
    use faraday_organisms::content::Block;
    view.showing(|v, s| {
        let Some((_, dialog)) = crate::published::sheet(v, s) else {
            return Vec::new();
        };
        let mut offers = Vec::new();
        for block in &dialog.sheet.body.0 {
            if let Block::Hold(hold) = block
                && let Offered::Yes(crate::Press::Published(p)) = &hold.offered
            {
                offers.push(p.clone());
            }
        }
        for button in &dialog.sheet.foot.items {
            if let Offered::Yes(crate::Press::Published(p)) = &button.offered {
                offers.push(p.clone());
            }
        }
        offers
    })
}

/// How many changes a press on the caution sends to the session.
fn caution_changes(view: &TestView, press: crate::PublishedPress) -> usize {
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    seen(Device::update(&mut state, Msg::Published(press), &cx))
        .changes
        .len()
}

/// Invariant: The caution offers a public sample Remove alone, a key written online the hold and Remove, and any other published key Keep and Remove.
/// Regression: A sample could be kept, or a key written online was kept by a press, or Keep was missing for a key published otherwise.
/// Owner: app
#[test]
fn the_caution_offers_what_the_key_may_take() {
    use crate::PublishedPress::{Hold, Keep, Remove};
    let on = || TestView::device();
    assert!(caution_offers(&on()) == Vec::new());
    assert!(caution_offers(&on().with_published_key(true, false)) == vec![Remove]);
    assert!(caution_offers(&on().with_published_key(false, true)) == vec![Hold, Remove]);
    assert!(caution_offers(&on().with_published_key(false, false)) == vec![Keep, Remove]);
}

/// Invariant: A Keep or a Hold that the caution does not offer for the key that waits sends nothing to the session: a sample takes neither, a key written online is kept by the hold alone, and any other published key by Keep alone; Remove and what is offered send one change.
/// Regression: A press of Keep kept a key written online without the hold, or Keep or the hold kept a sample, or the hold kept a key not written online (main 4ee099fea).
/// Owner: app
#[test]
fn a_keep_or_hold_the_caution_does_not_offer_does_nothing() {
    use crate::PublishedPress::{Hold, Keep, Remove};
    let on = || TestView::device();
    let sample = on().with_published_key(true, false);
    assert_eq!(caution_changes(&sample, Keep), 0);
    assert_eq!(caution_changes(&sample, Hold), 0);
    assert_eq!(caution_changes(&sample, Remove), 1);
    let online = on().with_published_key(false, true);
    assert_eq!(caution_changes(&online, Keep), 0);
    assert_eq!(caution_changes(&online, Hold), 1);
    assert_eq!(caution_changes(&online, Remove), 1);
    let other = on().with_published_key(false, false);
    assert_eq!(caution_changes(&other, Hold), 0);
    assert_eq!(caution_changes(&other, Keep), 1);
    // Nothing waits: no press sends anything.
    assert_eq!(caution_changes(&on(), Remove), 0);
}

fn secret_sheet_offer() -> faraday_secrets::SecretOut {
    faraday_secrets::SecretOut::new(
        "seed.txt",
        faraday_port::bytes::Bytes::new(b"abandon abandon about".to_vec()),
        "a seed",
        "all of it",
    )
}

/// The presses the Secret out sheet draws now.
fn secret_presses(state: &State, cx: &Ctx<'_>) -> Vec<crate::Press> {
    use faraday_app_test::{hits_of, with_show};
    with_show(|show| {
        crate::over(state, &cx.view, show)
            .into_iter()
            .flat_map(|(_, over)| {
                hits_of((1000, 30000), |ui| {
                    <crate::Over<'_> as faraday_present::Drawn<crate::Press>>::draw(&over, ui);
                })
                .into_iter()
                .map(|hit| hit.press)
            })
            .collect()
    })
}

fn secrets_press(press: faraday_secrets::Press) -> Msg {
    Msg::Press(crate::Press::Secrets(press))
}

/// Invariant: A secret a feature offers opens the Secret out sheet over the page, and Unprotected then the held hold puts the file in the Outbox marked secret under the name it was offered with; the sheet ends once the Outbox has taken it, and nothing of the secret stays in the composite.
/// Regression: A secret offered to the device was dropped with no sheet, or its Save never reached the Outbox, or the sheet and its secret stayed after the save.
/// Owner: app
#[test]
fn a_secret_offered_opens_the_sheet_and_its_save_goes_to_the_outbox() {
    use faraday_kernel::AnyChange;
    use faraday_kernel::session::Change;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    assert!(secret_presses(&state, &cx).is_empty());

    let _ = settle(
        &mut state,
        Msg::Secrets(faraday_secrets::Msg::Offer(secret_sheet_offer())),
        &cx,
    );
    assert!(state.secrets().out().is_some());
    let unprotected = crate::Press::Secrets(faraday_secrets::Press::Unprotected);
    assert!(secret_presses(&state, &cx).contains(&unprotected));

    // Unprotected asks for the hold, which is what the sheet then draws; nothing is sent yet.
    let fx = seen(Device::update(
        &mut state,
        secrets_press(faraday_secrets::Press::Unprotected),
        &cx,
    ));
    assert!(fx.changes.is_empty());
    assert!(
        secret_presses(&state, &cx).contains(&crate::Press::Secrets(faraday_secrets::Press::Hold))
    );

    // The hold's press with no hold held to its end (a press sent by anything but the hold) puts
    // nothing.
    let fx = seen(Device::update(
        &mut state,
        secrets_press(faraday_secrets::Press::Hold),
        &cx,
    ));
    assert!(fx.changes.is_empty());
    let hold = faraday_app_test::hold_done();
    let mut fx = seen(Device::update(
        &mut state,
        secrets_press(faraday_secrets::Press::Hold),
        &view.ctx_holding(&hold),
    ));
    assert_eq!(fx.changes.len(), 1);
    let (any, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let AnyChange::Session(Change::PutOutbox(put)) = any else {
        panic!("a write to the Outbox");
    };
    assert_eq!(&*put.name, "seed.txt");
    assert!(matches!(put.admit, faraday_kernel::session::Admit::Held(_)));
    // Until the Outbox answers, the secret stays on the sheet.
    assert!(state.secrets().out().is_some());
    let (msg, _) = reply(faraday_kernel::Done::Session(
        faraday_kernel::session::Done::PutOutbox(Ok(faraday_kernel::FileId::minted(1))),
    ));
    let _ = settle(&mut state, msg, &cx);
    assert!(state.secrets().out().is_none() && state.secrets().plain().is_none());
    assert!(!AtLock::holds(&state).typed);
    assert!(secret_presses(&state, &cx).is_empty());
}

/// Invariant: The Secret out sheet of a seed with a codex32 set, a vault open, ticks Keep its codex32 set; Save into the vault writes the seed's record with the set while it is ticked and without it once its press unticks it.
/// Regression: The secret sheet's Save into asked nothing, so a seed's codex32 set always went into the vault with it (main's `secret_keeps`).
/// Owner: app
#[test]
fn the_secret_sheets_save_into_leaves_out_what_was_unticked() {
    use faraday_kernel::AnyChange;
    use faraday_kernel::vaults::Change;
    use faraday_vault::records::field;
    const SET: [&str; 2] = [
        "MS12NAMEA320ZYXWVUTSRQPNMLKJHGFEDCAXRPP870HKKQRM",
        "MS12NAMECACDEFGHJKLMNPQRSTUVWXYZ023FTR2GDZMPY6PN",
    ];
    /// One open vault, the current one.
    struct Shelf(
        faraday_keys::vault::OpenVaults,
        faraday_keys::vault::VaultId,
    );
    impl faraday_kernel::vaults::Read for Shelf {
        fn open(&self) -> &faraday_keys::vault::OpenVaults {
            &self.0
        }
        fn current(&self) -> Option<faraday_keys::vault::VaultId> {
            Some(self.1)
        }
        fn edits(&self) -> faraday_kernel::Edits {
            faraday_kernel::Edits::NONE
        }
    }
    for untick in [false, true] {
        let mut store = faraday_keys::vault::OpenVaults::default();
        let file = faraday_testkit::test_vault().expect("the test vault");
        let Ok((vault, _)) = store.unlock(
            faraday_app_test::test_compute(),
            file,
            faraday_testkit::VAULT_PASSPHRASE,
        ) else {
            panic!("the vault opens")
        };
        let view = TestView::device()
            .with_selftest_passed()
            .with_codex32_key(&SET)
            .with_vaults(Box::new(Shelf(store, vault)));
        let cx = view.ctx();
        let mut state = Device::start(&mut Carried::empty(), &cx).0;
        let key = cx.view.session.key_ids()[0];
        let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
        let mut out = secret_sheet_offer();
        out.keep = faraday_kernel::Keep::Key {
            key,
            fp,
            left: Vec::new(),
        };
        let _ = settle(
            &mut state,
            Msg::Secrets(faraday_secrets::Msg::Offer(out)),
            &cx,
        );
        let tick = || faraday_secrets::Press::Field(field::KEY_CODEX32);
        assert!(secret_presses(&state, &cx).contains(&crate::Press::Secrets(tick())));
        if untick {
            let _ = settle(&mut state, secrets_press(tick()), &cx);
        }
        let mut fx = seen(Device::update(
            &mut state,
            secrets_press(faraday_secrets::Press::Vault),
            &cx,
        ));
        assert_eq!(fx.changes.len(), 1, "untick {untick}");
        let (any, _) = faraday_app_test::changed(fx.changes.remove(0));
        let AnyChange::Vaults(Change::Put(put)) = any else {
            panic!("a save into the vault");
        };
        assert_eq!(put.record.field(field::KEY_CODEX32).is_some(), !untick);
    }
}

/// Invariant: Cancel on the Secret out sheet and a lock each leave nothing of the secret in the device composite: no secret waits, no ask for the hold, and the composite holds no secret on its way.
/// Regression: The device composite kept the offered secret in its state after the sheet closed or after a lock, where a later screen or the next person could reach it.
/// Owner: app
#[test]
fn a_closed_or_locked_sheet_leaves_no_secret_in_the_composite() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let offer = |state: &mut State| {
        let _ = settle(
            state,
            Msg::Secrets(faraday_secrets::Msg::Offer(secret_sheet_offer())),
            &cx,
        );
        let _ = settle(
            state,
            secrets_press(faraday_secrets::Press::Unprotected),
            &cx,
        );
        assert!(AtLock::holds(&*state).typed);
        assert!(state.secrets().plain().is_some());
    };
    offer(&mut state);
    let _ = settle(
        &mut state,
        secrets_press(faraday_secrets::Press::Cancel),
        &cx,
    );
    assert!(state.secrets().out().is_none() && state.secrets().plain().is_none());
    assert!(!AtLock::holds(&state).typed);
    assert!(secret_presses(&state, &cx).is_empty());

    offer(&mut state);
    AtLock::at_lock(&mut state);
    assert!(state.secrets().out().is_none() && state.secrets().plain().is_none());
    assert!(!AtLock::holds(&state).typed);
    assert!(secret_presses(&state, &cx).is_empty());
}

/// Invariant: Leaving the page that offered a secret takes the Secret out sheet off the screen (nothing of it drawn or pressed) and keeps its secret until a lock, which wipes it.
/// Regression: The composite's own notice of a left page wiped the sheet's secret, so the person coming back had to make it again (A13); or the sheet stayed drawn over the next page (the app's own path to it is `Msg::SecretsLeft`, tested in the device product).
/// Owner: app
#[test]
fn leaving_the_page_keeps_the_secret_off_the_screen_until_a_lock() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let _ = settle(
        &mut state,
        Msg::Secrets(faraday_secrets::Msg::Offer(secret_sheet_offer())),
        &cx,
    );
    assert!(state.secrets().out().is_some());
    let _ = seen(Device::notice(
        &mut state,
        &faraday_kernel::Notice::Left,
        &cx,
    ));
    assert!(state.secrets().out().is_some() && state.secrets_away());
    assert!(!state.secrets_open() && secret_presses(&state, &cx).is_empty());
    assert!(AtLock::holds(&state).typed);
    AtLock::at_lock(&mut state);
    assert!(state.secrets().out().is_none() && !AtLock::holds(&state).typed);
}

/// Invariant: An ask for the hold with no secret waiting opens the plain sheet, and Cancel closes it.
/// Regression: The composite dropped an ask for the hold while no sheet was open, so a plan's or a vault save's unprotected ask never came up.
/// Owner: app
#[test]
fn an_ask_for_the_hold_opens_the_sheet_with_no_secret_waiting() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let _ = settle(
        &mut state,
        Msg::Secrets(faraday_secrets::Msg::AskPlain(faraday_secrets::Plain {
            name: faraday_text::Text::of("plan"),
            on: faraday_text::Text::of("stick"),
            keep: faraday_text::Text::of("stick"),
            then: faraday_secrets::Then::Lock,
        })),
        &cx,
    );
    assert!(state.secrets().plain().is_some());
    assert!(!secret_presses(&state, &cx).is_empty());
    let _ = settle(
        &mut state,
        secrets_press(faraday_secrets::Press::Cancel),
        &cx,
    );
    assert!(state.secrets().plain().is_none());
    assert!(secret_presses(&state, &cx).is_empty());
}

/// What a set's files going out carry: the facts of a Seed XOR set of key `[1; 4]`.
fn secret_of_a_set() -> faraday_secrets::SecretOut {
    let mut out = secret_sheet_offer();
    out.made = Some(faraday_kernel::session::RecordSet {
        key: faraday_bip::keys::Fingerprint([1; 4]),
        made: faraday_kernel::session::SetMade::Xor(faraday_vault::xor::XorFacts {
            parts: vec![[2; 4], [3; 4]],
        }),
    });
    out
}

/// Invariant: A secret the keys area offers (Convert's Save) opens the Secret out sheet; the set's facts it carries are recorded on their key once the files are in the Outbox, and not when the sheet is cancelled.
/// Regression: The keys area's secret was dropped at the composite, or the set was recorded as soon as it was offered (so a cancelled save left a record of files nobody kept), or never recorded.
/// Owner: app
#[test]
fn a_set_is_recorded_when_its_files_are_written_and_not_when_cancelled() {
    use faraday_kernel::AnyChange;
    use faraday_kernel::session::Change;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    // Cancelled: nothing is recorded, and nothing of the facts waits.
    let route =
        crate::update::keys_out(faraday_keys_area::Out::Secret(Box::new(secret_of_a_set())));
    let faraday_kernel::Route::To(offer) = route else {
        panic!("the secret goes to the sheet");
    };
    let _ = settle(&mut state, offer, &cx);
    assert!(state.secrets().out().is_some());
    let fx = seen(Device::update(
        &mut state,
        secrets_press(faraday_secrets::Press::Cancel),
        &cx,
    ));
    assert!(fx.changes.is_empty());
    assert!(!AtLock::holds(&state).typed);
    assert!(matches!(
        state.recording,
        crate::recording::Recording::Nothing
    ));

    // A page left takes the sheet off the screen and keeps the facts it waits with, until a lock
    // (A13).
    let route =
        crate::update::keys_out(faraday_keys_area::Out::Secret(Box::new(secret_of_a_set())));
    let faraday_kernel::Route::To(offer) = route else {
        panic!("the secret goes to the sheet");
    };
    let _ = settle(&mut state, offer, &cx);
    assert!(matches!(
        state.recording,
        crate::recording::Recording::Set(_)
    ));
    let _ = seen(Device::notice(
        &mut state,
        &faraday_kernel::Notice::Left,
        &cx,
    ));
    assert!(state.secrets_away());
    assert!(matches!(
        state.recording,
        crate::recording::Recording::Set(_)
    ));

    // Written: the Outbox's answer ends the sheet and sends the record.
    let route =
        crate::update::keys_out(faraday_keys_area::Out::Secret(Box::new(secret_of_a_set())));
    let faraday_kernel::Route::To(offer) = route else {
        panic!("the secret goes to the sheet");
    };
    let _ = settle(&mut state, offer, &cx);
    let _ = settle(
        &mut state,
        secrets_press(faraday_secrets::Press::Unprotected),
        &cx,
    );
    let mut fx = seen(Device::update(
        &mut state,
        secrets_press(faraday_secrets::Press::Hold),
        &view.ctx_holding(&faraday_app_test::hold_done()),
    ));
    let (_, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let (msg, _) = reply(faraday_kernel::Done::Session(
        faraday_kernel::session::Done::PutOutbox(Ok(faraday_kernel::FileId::minted(1))),
    ));
    let mut fx = seen(Device::update(&mut state, msg, &cx));
    assert_eq!(fx.changes.len(), 1);
    let (any, _) = faraday_app_test::changed(fx.changes.remove(0));
    let AnyChange::Session(Change::RecordSet(record)) = any else {
        panic!("the set is recorded");
    };
    assert_eq!(record.key.0, [1; 4]);
}

/// Invariant: A press on the Secret out sheet while none is open does nothing: no answer is set, nothing is sent to the session and no sheet comes up.
/// Regression: A stale press (the sheet put away as it was pressed) set the part's no-vault answer or sent a save with nothing on the sheet.
/// Owner: app
#[test]
fn a_press_with_no_sheet_open_does_nothing() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    for press in [
        faraday_secrets::Press::Vault,
        faraday_secrets::Press::Hold,
        faraday_secrets::Press::Unprotected,
        faraday_secrets::Press::Cancel,
    ] {
        let fx = seen(Device::update(&mut state, secrets_press(press), &cx));
        assert!(fx.changes.is_empty() && fx.outs.is_empty() && fx.thens.is_empty());
        assert!(state.secrets().answer().is_none());
        assert!(state.secrets().out().is_none() && state.secrets().plain().is_none());
    }
    assert!(secret_presses(&state, &cx).is_empty());
}

/// Invariant: A file's offer the Files area sends up opens the feature that takes the file: Decode, Check a signer, a signed message's Check and a text file's Sign this message open their page and are given the file, Check an address and Read a wallet file open their page and then choose the file on it, the Found panel's Load of a seed several files make goes back to Files, and an offer no feature takes is not drawn by the Files area (`routed`) and routes nowhere.
/// Regression: The device dropped every offer of a file's menu, so Decode, Check a signer, Check an address and Read a wallet file did nothing for a file of the Inbox.
/// Owner: app
#[test]
fn a_file_offer_reaches_the_feature_that_takes_the_file() {
    use crate::update::{files_out, offer_route};
    use faraday_files_area::Offer;
    use faraday_kernel::Route;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let id = faraday_kernel::FileId::minted(7);
    // The Files area's out reaches the device's own message for the offer.
    assert!(matches!(
        files_out(faraday_files_area::Out::Open(Offer::Decode(id))),
        Route::To(Msg::Offered(Offer::Decode(f))) if f == id
    ));
    // Decode and Check a signer open their page and are given the file.
    for (offer, page) in [
        (Offer::Decode(id), faraday_signing_area::Page::Decode),
        (
            Offer::CheckSigner(id),
            faraday_signing_area::Page::SignerCheck,
        ),
    ] {
        let fx = seen(Device::update(&mut state, Msg::Offered(offer), &cx));
        assert!(matches!(fx.outs.as_slice(), [Out::Open(p)] if *p == crate::Page::Signing(page)));
        assert!(matches!(
            fx.thens.as_slice(),
            [Msg::Signing(faraday_signing_area::Msg::Decode(_))]
        ));
    }
    // Sign opens Spend and gives it the file.
    let fx = seen(Device::update(
        &mut state,
        Msg::Offered(Offer::Sign(id)),
        &cx,
    ));
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Open(p)] if *p == crate::Page::Signing(faraday_signing_area::Page::Spend)
    ));
    assert!(matches!(
        fx.thens.as_slice(),
        [Msg::Signing(faraday_signing_area::Msg::Spend(_))]
    ));
    // A signed message's Check and a text file's Sign this message open their page and give
    // Messages the file.
    for (offer, page) in [
        (
            Offer::CheckMessage(id),
            faraday_signing_area::Page::CheckMessage,
        ),
        (Offer::SignMessage(id), faraday_signing_area::Page::Message),
    ] {
        let fx = seen(Device::update(&mut state, Msg::Offered(offer), &cx));
        assert!(matches!(fx.outs.as_slice(), [Out::Open(p)] if *p == crate::Page::Signing(page)));
        assert!(matches!(
            fx.thens.as_slice(),
            [Msg::Signing(faraday_signing_area::Msg::Messages(_))]
        ));
    }
    // Check an address and Read a wallet file open their page, then choose the file on it.
    for (offer, page) in [
        (
            Offer::CheckAddress(id),
            faraday_wallets_area::Page::CheckAddress,
        ),
        (
            Offer::ReadWallet(id),
            faraday_wallets_area::Page::CoreWallet,
        ),
    ] {
        let fx = seen(Device::update(&mut state, Msg::Offered(offer), &cx));
        assert!(matches!(fx.outs.as_slice(), [Out::Open(p)] if *p == crate::Page::Wallets(page)));
        assert!(matches!(fx.thens.as_slice(), [Msg::Wallets(_)]));
    }
    // The Found panel's Load of a seed several files make goes back to Files, on its own page.
    let fx = seen(Device::update(
        &mut state,
        Msg::Offered(Offer::LoadTogether(id, faraday_bip::keys::Fingerprint([1; 4]))),
        &cx,
    ));
    assert!(fx.outs.is_empty());
    assert!(matches!(
        fx.thens.as_slice(),
        [Msg::Files(faraday_files_area::Msg::LoadTogether(f))] if *f == id
    ));
    // The area draws exactly the offers the device routes.
    for offer in [
        Offer::Sign(id),
        Offer::Decode(id),
        Offer::CheckSigner(id),
        Offer::LoadWallet(id),
        Offer::SpendFromBackup(id),
        Offer::UseKey(id),
        Offer::LoadKey(id),
        Offer::Restore(id),
        Offer::RestoreGpg(id),
        Offer::SpendFromWords(id),
        Offer::CheckBackup(id),
        Offer::RestoreShares,
        Offer::CheckMessage(id),
        Offer::SignMessage(id),
        Offer::CheckSetup(id),
        Offer::CheckAddress(id),
        Offer::OpenCode(id),
        Offer::ReadWallet(id),
        Offer::AddToVault(id),
        Offer::ShowQr(id),
        Offer::BackUp(id),
        Offer::MakeWallet(id, faraday_bip::keys::Fingerprint([1; 4])),
        Offer::MakeWatchOnly(id),
        Offer::Unlock(id),
        Offer::ViewContents(id),
        Offer::LoadWithKeys(id, 2),
        Offer::Lock(id),
        Offer::LoadTogether(id, faraday_bip::keys::Fingerprint([1; 4])),
    ] {
        // A vault file's lines go up to the vault owner instead (`vault_ask`), never both ways.
        let up = crate::update::vault_ask(offer).is_some();
        assert!(!(up && offer_route(offer).is_some()));
        assert_eq!(offer.routed(), offer_route(offer).is_some() || up);
    }
}

/// Invariant: With a stick in, a file's offer that takes its seed or key (Load, Restore, Check a backup, Open code, Spend from the words, a seed made a wallet) waits under the Pull sheet and goes on once the stick is out; one that takes no secret goes on at once.
/// Regression: The offer opened its page with the stick in and was refused there, so the press had to be made again.
/// Owner: app
#[test]
fn an_offer_that_takes_a_secret_waits_for_the_stick_to_be_pulled() {
    use faraday_files_area::Offer;
    use faraday_port::storage::{StickId, StickInfo, StickMake};
    let quiet = TestView::device();
    let with = TestView::device().with_sticks(vec![StickInfo {
        id: StickId(faraday_text::Text::of("a")),
        label: faraday_text::Text::of("a"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: StickMake::default(),
    }]);
    let id = faraday_kernel::FileId::minted(7);
    let mut state = Device::start(&mut Carried::empty(), &with.ctx()).0;
    for offer in [
        Offer::LoadKey(id),
        Offer::Restore(id),
        Offer::CheckBackup(id),
        Offer::OpenCode(id),
        Offer::SpendFromWords(id),
        Offer::MakeWallet(id, faraday_bip::keys::Fingerprint([1; 4])),
    ] {
        let fx = seen(Device::update(&mut state, Msg::Offered(offer), &with.ctx()));
        assert!(fx.outs.is_empty(), "no page opens yet");
        assert!(matches!(
            fx.thens.as_slice(),
            [Msg::Files(faraday_files_area::Msg::StickVisit(
                faraday_stick_visit::Msg::Pull
            ))]
        ));
        let fx = seen(Device::update(&mut state, Msg::Resume, &quiet.ctx()));
        assert!(matches!(fx.thens.as_slice(), [Msg::Offered(o)] if *o == offer));
    }
    let shares = Msg::Offered(Offer::RestoreShares);
    let fx = seen(Device::update(&mut state, shares, &with.ctx()));
    assert!(matches!(fx.thens.as_slice(), [Msg::RestoreShares]));
}

/// Invariant: The camera of a scan or of camera randomness is told to the stick visit, so a stick put in while it is on opens neither Files nor the Lock sheet over the camera, an off from the child that does not hold it changes nothing, and Files opens once the holder turns it off.
/// Regression: The composite sent the camera up only and never to the stick visit, so a stick put in during a scan opened Files over the scanner.
/// Owner: app
#[test]
fn a_stick_put_in_while_the_camera_is_on_opens_nothing_until_it_is_off() {
    use faraday_kernel::{FactsChanged, Notice, Route};
    use faraday_port::storage::{StickId, StickInfo, StickMake};
    let stick = StickInfo {
        id: StickId(faraday_text::Text::of("a")),
        label: faraday_text::Text::of("a"),
        boot: false,
        serial: None,
        files: Vec::new(),
        vaults: Vec::new(),
        make: StickMake::default(),
    };
    // Both ways the camera comes on reach the one message that tells the visit.
    assert!(matches!(
        crate::update::keys_out(faraday_keys_area::Out::Camera(true)),
        Route::To(Msg::Camera(CameraChild::Keys, true))
    ));
    assert!(matches!(
        crate::update::scan_out(faraday_scan::Out::Camera(true)),
        Route::To(Msg::Camera(CameraChild::Scan, true))
    ));
    let quiet = TestView::device();
    let with = TestView::device().with_sticks(vec![stick]);
    let mut state = Device::start(&mut Carried::empty(), &quiet.ctx()).0;
    let opened = |outs: &[Out]| outs.iter().any(|o| matches!(o, Out::Visit));
    let on = settle(
        &mut state,
        Msg::Camera(CameraChild::Scan, true),
        &quiet.ctx(),
    );
    assert!(on.iter().any(|o| matches!(o, Out::Camera(true))));
    let fx = seen(Device::notice(
        &mut state,
        &Notice::Facts(FactsChanged::Sticks),
        &with.ctx(),
    ));
    let mut outs = fx.outs;
    for then in fx.thens {
        outs.extend(settle(&mut state, then, &with.ctx()));
    }
    assert!(!opened(&outs), "Files opened over the camera");
    let stray = settle(
        &mut state,
        Msg::Camera(CameraChild::Keys, false),
        &with.ctx(),
    );
    assert!(
        !opened(&stray),
        "an off from a child that holds no camera opened Files"
    );
    let off = settle(
        &mut state,
        Msg::Camera(CameraChild::Scan, false),
        &with.ctx(),
    );
    assert!(opened(&off), "Files did not open once the camera was off");
}

/// Invariant: A scan an area asked for opens the scan feature's sheet, and the composite draws it with the scan's own presses and a way out.
/// Regression: The composite's `Over::Scan` arm was a `todo!()`, so drawing the scan's sheet panicked and ended the session on the device.
/// Owner: app
#[test]
fn the_scan_sheet_draws_through_the_device_composite() {
    use faraday_app_test::{hits_of, with_show};
    use faraday_present::Present as _;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let form = faraday_keys_area::Msg::AddKey(faraday_add_key::Msg::Form(Form::Xprv.code()));
    let _ = settle(&mut state, keys(form), &cx);
    let ask = keys(faraday_keys_area::Msg::Asked(faraday_keys_area::Ask::Scan(
        faraday_keys_area::Asker::AddKey,
        faraday_kernel::ScanFor::AddKey,
    )));
    let _ = settle(&mut state, ask, &cx);
    let drawn = with_show(|show| {
        let model = faraday_scan::Scan::present(&state.scan, &cx.view, show);
        assert!(!matches!(model, faraday_scan::Model::Closed));
        let over = crate::Over::Scan(model);
        hits_of((480, 640), |ui| {
            <crate::Over<'_> as faraday_present::Drawn<crate::Press>>::draw(&over, ui);
        })
        .len()
    });
    assert!(drawn > 0);
}

/// Invariant: Every tool the kernel says is wired, and Tools has a tile for, is routed to something when pressed.
/// Regression: A tool set wired without a route in the device's tool routing was drawn live and its press dropped, a tile that does nothing.
/// Owner: app
#[test]
fn every_wired_tool_with_a_tile_is_routed() {
    for tool in faraday_tools_area::TILES
        .iter()
        .copied()
        .filter(|t| t.wired())
    {
        assert!(
            !matches!(crate::update::go(tool), faraday_kernel::Route::Drop),
            "{tool:?} is wired and dropped"
        );
    }
}

fn typed(c: char) -> Msg {
    Msg::Find(faraday_present::SearchPress::Key(
        faraday_port::values::Typed {
            key: faraday_port::event::Key::Char(c),
            by: faraday_port::event::KeyBy::Hardware,
        },
    ))
}

/// Invariant: The one search holds what is typed up to 40 characters and no control character, Backspace and the x take it away, and it lists the guide words that hold every word typed and none for a word that matches no guide word.
/// Regression: The search lists every guide word whatever is typed, holds more than 40 characters, keeps a control character, or leaves the words found after the x.
/// Owner: app
#[test]
fn the_one_search_holds_what_is_typed_and_finds_guide_words() {
    use faraday_present::SearchPress as S;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let words = |state: &State| {
        view.showing(|_, show| {
            crate::find_model(state, show, Vec::new())
                .found
                .iter()
                .filter(|f| matches!(f.press, S::Word(_)))
                .count()
        })
    };
    let _ = settle(&mut state, typed('\n'), &cx);
    assert_eq!(state.find().as_str(), "");
    for c in faraday_guide::glossary()[0].word.chars() {
        let _ = settle(&mut state, typed(c), &cx);
    }
    assert!(words(&state) >= 1);
    assert!(words(&state) < faraday_guide::glossary().len());
    let _ = settle(&mut state, Msg::Find(S::Clear), &cx);
    assert_eq!(words(&state), 0);
    for _ in 0..45 {
        let _ = settle(&mut state, typed('q'), &cx);
    }
    assert_eq!(state.find().as_str().chars().count(), 40);
    assert_eq!(words(&state), 0, "no glossary word holds forty q");
    assert!(state.find_focused());
}

/// Invariant: A backup under way that the last build carried (a key that waits for its backup) is named through the device composite as what a lock changing the mode would lose, and a device with none names nothing.
/// Regression: The device's state does not pass the backup flow's `lost_by_move` up, so the session moves an empty session to another network and drops a backup under way with no sheet.
/// Owner: app
#[test]
fn a_backup_under_way_is_what_the_device_would_lose_by_a_move() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut held = Carried::from_carry(
        faraday_port::storage::Carry {
            inbox: Vec::new(),
            outbox: Vec::new(),
            kept: vec![(
                faraday_text::Text::of("backup_flow.holds"),
                faraday_port::bytes::Bytes::new(b"gpg\taa\tone\t\t\n".to_vec()),
            )],
        },
        false,
    )
    .0;
    let named = |state: &State| {
        AtLock::lost_by_move(state)
            .iter()
            .any(|l| l.name() == "backup.key")
    };
    let (state, _) = Device::start(&mut held, &cx);
    assert!(named(&state));
    let (state, _) = Device::start(&mut Carried::empty(), &cx);
    assert!(!named(&state));
}

/// Invariant: A PSBT of another network offered to Spend on an empty device that moves is carried by the device composite at the lock, and the next build, in the network's mode, opens Spend's page with the spend open; a build with no such entry opens nothing.
/// Regression: The signing area does not carry Spend's entry, or the device and the signing area drop what Spend's start tells, so the person ends on Home in the new mode with the transaction they offered gone.
/// Owner: app
#[test]
fn a_psbt_carried_across_a_move_opens_spend_through_the_device() {
    use faraday_bip::keys::Network;
    use faraday_kernel::session::{self, Followed};
    use faraday_kernel::shared::{AnyChange, Done};
    let bytes = faraday_testkit::unsigned(&faraday_testkit::kits()[0]).expect("a testnet spend");
    let view = TestView::device();
    let cx = view.ctx();
    let (mut state, _) = Device::start(&mut Carried::empty(), &cx);
    let offer = Msg::Signing(faraday_signing_area::Msg::Spend(FlowMsg::Own(
        faraday_spend::Own::Offer {
            name: faraday_text::Text::of("spend.psbt"),
            bytes: faraday_port::bytes::Bytes::new(bytes),
        },
    )));
    let mut fx = seen(Device::update(&mut state, offer, &cx));
    let (change, reply) = faraday_app_test::changed(fx.changes.remove(0));
    assert!(matches!(
        change,
        AnyChange::Session(session::Change::Follow(session::Follow(
            Network::Testnet,
            _
        )))
    ));
    let (answer, _) = reply(Done::Session(session::Done::Follow(Ok(Followed::Moves(
        Network::Testnet,
    )))));
    let _ = settle(&mut state, answer, &cx);
    let mut carried = Carried::empty();
    Device::carry(&mut state, &mut carried);

    let moved = TestView::device_on(Network::Testnet);
    let mcx = moved.ctx();
    let spend_page = |outs: &[Out]| {
        outs.iter().any(|o| {
            matches!(
                o,
                Out::Open(crate::Page::Signing(faraday_signing_area::Page::Spend))
            )
        })
    };
    let (after, fx) = Device::start(&mut carried, &mcx);
    assert!(spend_page(&seen(fx).outs));
    assert!(AtLock::holds(&after).session, "the spend is open");
    let (fresh, fx) = Device::start(&mut Carried::empty(), &mcx);
    assert!(!spend_page(&seen(fx).outs));
    assert!(!AtLock::holds(&fresh).session);
}

/// Invariant: A press on a waiting PSBT's Sign in the session pane opens Spend with that file, and a press on a file's row opens Files.
/// Regression: Sign answered nothing, opened another page or gave Spend no file, or a Waiting file's row did nothing.
/// Owner: app
#[test]
fn the_session_panes_sign_opens_the_psbt_in_spend() {
    use faraday_present::SessionPress as S;
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = State::start(&mut Carried::empty(), &cx).0;
    let id = faraday_kernel::FileId::minted(7);
    let fx = seen(Device::update(&mut state, Msg::Session(S::Sign(id)), &cx));
    assert!(matches!(
        fx.thens.as_slice(),
        [Msg::Offered(faraday_files_area::Offer::Sign(f))] if *f == id
    ));
    assert!(matches!(
        settle(&mut state, Msg::Session(S::Sign(id)), &cx).as_slice(),
        [Out::Open(p)] if *p == crate::Page::Signing(faraday_signing_area::Page::Spend)
    ));
    assert!(matches!(
        settle(&mut state, Msg::Session(S::Files), &cx).as_slice(),
        [Out::Open(p)] if *p == crate::Page::FILES
    ));
}

/// Invariant: A secret the vault owner shows as a code opens the code sheet over the page, marked Secret and titled as the owner worded it, holding the text it was given; a lock takes it away.
/// Regression: The device composite had no way for the vault owner to reach the code sheet, so a secret's code was drawn in the vault page, without the sheet's Secret mark.
/// Owner: app
#[test]
fn a_secret_code_the_vault_owner_shows_opens_the_marked_sheet_and_a_lock_takes_it_away() {
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let _ = settle(
        &mut state,
        Msg::SecretCode(
            faraday_text::Text::of("Mail · TOTP secret"),
            SecretText::of("otpauth://totp/Mail:me?secret=JBSWY3DPEHPK3PXP"),
        ),
        &cx,
    );
    assert!(
        state
            .scan
            .qr()
            .is_some_and(|q| q.secret() && q.count() == 1)
    );
    state.at_lock();
    assert!(state.scan.qr().is_none());
}

/// Invariant: One child holds the camera at a time and its facts reach it alone: a scan asked while Add randomness holds the camera takes it (the camera stays on, so nothing goes up and the stick stays held back), a code of another stream does not reach the scan, the scan's own code does and ends it with the camera off, and a late off from Add randomness changes nothing.
/// Regression: The composite dropped every camera fact and kept no holder, so nothing the camera read reached the scan, and an off from one child let a stick through while another's camera ran (main f175411b3).
/// Owner: app
#[test]
fn a_camera_fact_reaches_the_holder_alone_and_a_scan_takes_the_camera() {
    use faraday_port::AskId;
    use faraday_port::bytes::Bytes;
    use faraday_port::event::CameraFact;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let camera = |outs: &[Out]| -> Vec<bool> {
        outs.iter()
            .filter_map(|o| match o {
                Out::Camera(on) => Some(*on),
                _ => None,
            })
            .collect()
    };
    let randomness = keys(faraday_keys_area::Msg::RandomnessCamera(true));
    assert_eq!(camera(&settle(&mut state, randomness, &cx)), vec![true]);
    let ask = Msg::AreaAsked(
        crate::Area::Tools,
        crate::Ask::Scan(faraday_kernel::ScanFor::Text),
    );
    assert_eq!(camera(&settle(&mut state, ask, &cx)), Vec::<bool>::new());
    assert!(state.scan.open(), "the scan is open");
    let stream = AskId {
        generation: 1,
        n: 2,
    };
    let _ = settle(
        &mut state,
        Msg::Scan(faraday_scan::Msg::Streaming(stream)),
        &cx,
    );
    let code = |stream| {
        Msg::CameraFact(CameraFact::Code {
            stream,
            bytes: Bytes::new(b"hello".to_vec()),
        })
    };
    let other = AskId {
        generation: 1,
        n: 1,
    };
    let _ = settle(&mut state, code(other), &cx);
    assert!(
        state.scan.open(),
        "a code of another stream reached the scan"
    );
    let read = settle(&mut state, code(stream), &cx);
    assert!(!state.scan.open(), "the scan's code did not reach it");
    assert_eq!(camera(&read), vec![false], "the camera is off once read");
    let late = keys(faraday_keys_area::Msg::RandomnessCamera(false));
    assert_eq!(camera(&settle(&mut state, late, &cx)), Vec::<bool>::new());
}
