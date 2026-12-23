//! The camera path as a whole: the scan sheet (`app/features/faraday-scan`)
//! asked for one kind of scan on the test support's device on testnet
//! (`tools/faraday-app-test`), the input's lines sent to it as codes of the
//! camera's stream, then the same text pasted as Faraday Demo's clipboard
//! gives it. Each code goes to the scan part
//! (`app/parts/faraday-scan-part`): the UR and BBQr assemblers, the
//! numbered parts, the secret checks and the classifier, all of it before
//! any confirmation. A scan that a code ended is asked for again, so the
//! next line is read too.
//!
//! The first byte picks what the scan is asked for.

#![no_main]

use faraday_app_test::{TestView, answer, seen};
use faraday_bip::keys::Network;
use faraday_kernel::{Carried, Ctx, Feature, ScanFor, route};
use faraday_port::bytes::Bytes;
use faraday_port::camera::Started;
use faraday_port::{Answer, AskId};
use faraday_scan::{Beside, Msg, Out, Press, Scan, State};
use faraday_text::secret::SecretText;
use libfuzzer_sys::fuzz_target;

/// Lines sent from one input.
const LINES: usize = 64;

fn asked(n: u8) -> ScanFor {
    match n % 23 {
        0 => ScanFor::Psbt,
        1 => ScanFor::Key,
        2 => ScanFor::Wallet,
        3 => ScanFor::Address,
        4 => ScanFor::Message,
        5 => ScanFor::CheckMessage,
        6 => ScanFor::Text,
        7 => ScanFor::Krux,
        8 => ScanFor::File,
        9 => ScanFor::Any,
        10 => ScanFor::Sweep,
        11 => ScanFor::Cosigner,
        12 => ScanFor::Xpub(1),
        13 => ScanFor::Entries,
        14 => ScanFor::Paperkey,
        15 => ScanFor::CheckCopy,
        16 => ScanFor::ToolText,
        17 => ScanFor::Invoice,
        18 => ScanFor::OtsHeader,
        19 => ScanFor::OtsFileHash,
        20 => ScanFor::MultisigSetup,
        21 => ScanFor::GpgPublic,
        _ => ScanFor::SeedCompare,
    }
}

/// The scan asked for, and the stream it reads named, as the camera names it.
fn open(state: &mut State, cx: &Ctx<'_>, ask: ScanFor, stream: AskId) {
    for request in seen(route::<Scan>(state, Msg::Ask(ask), cx)).asks {
        let started = answer(request, Answer::Camera(Ok(Started { stream })));
        let _ = route::<Scan>(state, started, cx);
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((&first, rest)) = data.split_first() else {
        return;
    };
    let ask = asked(first);
    let view = TestView::device_on(Network::Testnet).with_selftest_passed();
    let cx = view.ctx();
    let mut state = Scan::start(&mut Carried::empty(), &cx).0;
    let mut stream = AskId {
        generation: 1,
        n: 1,
    };
    open(&mut state, &cx, ask, stream);
    for line in rest.split(|&b| b == b'\n').take(LINES) {
        let code = Msg::Code {
            stream,
            code: Bytes::new(line.to_vec()),
        };
        let outs = seen(route::<Scan>(&mut state, code, &cx)).outs;
        let off = outs.iter().any(|o| matches!(o, Out::Camera(false)));
        // The parent's answer puts the code on the read card, which reads what it is.
        for out in outs {
            if let Out::Card(ticket, whole) = out {
                let card = Msg::Card(ticket, whole, Beside::default());
                let _ = route::<Scan>(&mut state, card, &cx);
            }
        }
        if off {
            stream.n += 1;
            open(&mut state, &cx, ask, stream);
        }
    }
    // Paste asks the clipboard, which the device has none of: Faraday Demo's.
    if let Ok(text) = std::str::from_utf8(rest) {
        let demo = TestView::demo().with_selftest_passed();
        let cx = demo.ctx();
        let mut state = Scan::start(&mut Carried::empty(), &cx).0;
        let _ = route::<Scan>(&mut state, Msg::Ask(ask), &cx);
        for request in seen(route::<Scan>(&mut state, Msg::Press(Press::Paste), &cx)).asks {
            let pasted = answer(request, Answer::Clipboard(Ok(SecretText::of(text))));
            let _ = route::<Scan>(&mut state, pasted, &cx);
        }
    }
});
