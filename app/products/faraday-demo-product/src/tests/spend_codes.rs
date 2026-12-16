//! A spend's signed PSBT handed on as codes in Faraday Demo (`docs/WALLETS.md` §4, `docs/QR.md` §7.1),
//! run whole by drawn presses: the samples loaded, a sample wallet's spend signed by the keys here, and
//! Finish's Show as QR read back off the drawn frames as the next device's camera reads them.

use faraday_app_test::{CodeReader, Given};
use faraday_present::FlowPress as F;
use faraday_spend::Press as S;

use super::Run;
use super::messages_samples::settle;
use crate::Press;

fn device(is: impl Fn(&faraday_device::Press) -> bool) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::App(faraday_online::Press::Device(d)) if is(d))
}

fn spend(is: impl Fn(&F<faraday_spend::Step, S>) -> bool) -> impl Fn(&Press) -> bool {
    device(
        move |d| matches!(d, faraday_device::Press::Signing(faraday_signing_area::Press::Spend(s)) if is(s)),
    )
}

/// Spend's steps gone through by their drawn Continues, Sign here pressed, and the signed PSBT
/// read back off the codes of Finish's Show as QR. The window is 1280 wide, and the code sheet is
/// left up.
pub(super) fn signed_off_its_codes(run: &mut Run) -> Vec<u8> {
    let sign = spend(|s| matches!(s, F::Own(S::SignHere)));
    let forward = spend(|s| matches!(s, F::Forward(_)));
    for _ in 0..30 {
        if run.draws_where(&sign) {
            break;
        }
        run.touch_where(&forward);
        settle(run);
    }
    run.touch_where(&sign);
    settle(run);
    // Collect's own Show as QR, where a key elsewhere signs next; else Finish's.
    run.touch_where(&spend(|s| matches!(s, F::Own(S::QrSigned | S::QrPart))));
    settle(run);
    let done = device(|d| matches!(d, faraday_device::Press::Scan(faraday_scan::Press::QrDone)));
    assert!(run.draws_where(&done), "the code sheet stands");
    let mut reader = CodeReader::default();
    let mut given = Given::Nothing;
    for _ in 0..600 {
        given = reader.read(&run.last, 1280);
        if !matches!(given, Given::Nothing | Given::Part) {
            break;
        }
        run.fixtures.advance(100);
        run.settle();
    }
    assert!(reader.codes() > 1, "several codes in turn");
    let Given::Psbt(bytes) = given else {
        panic!("the codes read back as a PSBT: {given:?}");
    };
    bytes
}

/// Invariant: In Faraday Demo a sample wallet's spend signed by the keys here gives, from Finish's drawn Show as QR, several codes in turn that read back as the signed PSBT.
/// Regression: The Demo's sheet showed only every other code of a set, so the signed PSBT could not be read.
/// Owner: app
#[test]
fn the_demos_signed_psbt_reads_back_off_its_codes() {
    let (unsigned, _) = faraday_testkit::spend().expect("the Savings spend");
    let carry = faraday_port::storage::Carry {
        inbox: vec![(
            faraday_port::Text::of("savings.psbt"),
            faraday_port::bytes::Bytes::new(unsigned),
        )],
        outbox: Vec::new(),
        kept: Vec::new(),
    };
    let mut run = Run::start_with(1280, 3000, 160, Some(carry));
    run.load_samples();
    settle(&mut run);
    let home = faraday_device::Page::Home;
    run.touch(&Press::App(faraday_online::Press::Open(
        faraday_online::Page::Device(home),
    )));
    settle(&mut run);
    run.touch_where(&device(|d| {
        matches!(
            d,
            faraday_device::Press::Home(faraday_home::Press::Session(
                faraday_present::SessionPress::Sign(_)
            ))
        )
    }));
    settle(&mut run);
    let signed = faraday_testkit::read_psbt(&signed_off_its_codes(&mut run)).expect("a PSBT");
    let input = &signed.inputs[0];
    assert!(
        !input.partial_sigs.is_empty() || input.final_script_witness.is_some(),
        "it carries what was signed here"
    );
}
