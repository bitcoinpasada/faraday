//! New key's This device: its bytes as `docs/OWN-RANDOMNESS.md` §2.3 makes them, against the
//! known answers in `tools/vectors/own-randomness/vectors.json`.

use faraday_app_test::{TestView, seen};
use faraday_kernel::session::{self, Change, DrawDevice};
use faraday_kernel::{Done, Feature};
use faraday_port::bytes::EntropyBytes;

use super::{entropy, give, started};
use crate::random::{Mix, Random};
use crate::{Msg, Session};

const VECTORS: &str = include_str!("../../../../../tools/vectors/own-randomness/vectors.json");

/// The hex string of `key` in the first object after `within` in the vectors file.
fn known(within: &str, key: &str) -> [u8; 32] {
    let from = VECTORS.find(within).expect("the section is in the file");
    let rest = &VECTORS[from..];
    let field = format!("\"{key}\": \"");
    let start = rest.find(&field).expect("the key is in the section") + field.len();
    let hex = &rest[start..start + 64];
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex");
    }
    out
}

/// The dice of the vectors, 1 to 6, as the person rolls them: their commitment.
fn dice_commitment() -> [u8; 32] {
    faraday_crypto::sha256(b"123456")
}

/// Invariant: This device's bytes are its pooled answer as it is with nothing added, and SHA-256("faraday device own" ‖ answer ‖ acc) once dice were added, the document's known answers; never hashed as another draw is.
/// Regression: New key's This device took a pooled answer hashed as "faraday fresh" ‖ "new key", which the document's known answers and an outside reproduction of them do not give.
/// Owner: app
#[test]
fn this_devices_bytes_are_the_documents_known_answers() {
    let answer = known("\"seed_answer\"", "seed_answer");

    let mut plain = Random::default();
    assert!(plain.arrived(&[2; 32]));
    assert!(!plain.arrived(&answer));
    let got = plain.take(Mix::Device, 32).map(|b| b.expose().clone());
    assert_eq!(got, Some(answer.to_vec()), "nothing added");

    let mut own = Random::default();
    assert!(own.own_add(session::OwnSource::Dice, 6, &dice_commitment()));
    assert!(own.arrived(&[2; 32]));
    assert!(!own.arrived(&answer));
    let got = own.take(Mix::Device, 32).map(|b| b.expose().clone());
    assert_eq!(
        got,
        Some(known("\"dice\": {", "device_own").to_vec()),
        "the dice added"
    );
}

/// Invariant: This device's draw asked before the seed is in waits, and is answered with the answer mixed as "faraday device own" once the system's answers come.
/// Regression: A device draw kept waiting was served as a "faraday fresh" draw, so its bytes changed with when it was pressed.
/// Owner: app
#[test]
fn this_devices_draw_before_the_seed_is_served_as_this_device() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let mut state = started(&view);
    let _ = give(
        &mut state,
        &cx,
        1,
        Change::AddOwn(session::AddOwn {
            source: session::OwnSource::Dice,
            n: 6,
            commitment: EntropyBytes::new(dice_commitment()),
        }),
    );
    let fx = give(&mut state, &cx, 2, Change::DrawDevice(DrawDevice));
    assert!(fx.dones.is_empty(), "nothing is drawn before the seed");

    let answer = known("\"seed_answer\"", "seed_answer");
    let _ = seen(Session::update(
        &mut state,
        Msg::Entropy(Ok(entropy(2))),
        &cx,
    ));
    let mut sent = entropy(0);
    sent.bytes = EntropyBytes::new(answer);
    let fx = seen(Session::update(&mut state, Msg::Entropy(Ok(sent)), &cx));
    match fx.dones.as_slice() {
        [(_, Done::Session(session::Done::Draw(Ok(bytes))))] => {
            assert_eq!(
                bytes.expose().as_slice(),
                known("\"dice\": {", "device_own")
            );
        }
        _ => panic!("the device's draw was not answered once"),
    }
}
