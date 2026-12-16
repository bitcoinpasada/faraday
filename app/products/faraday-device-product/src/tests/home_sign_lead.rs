//! A PSBT in the Inbox, as its binary bytes or as the base64 text a wallet writes (wrapped in
//! lines too), is filed as a PSBT by the one reading of what arrives, so Home leads to signing it
//! alike: the small panel's Sign lead and the wide session pane's Sign row.

use super::decode_ways::with_inbox_bytes;
use super::{AppPress, Press, Run, session_press};

/// A PSBT of Bitcoin Core's fee bump tests, in base64 (`tools/vectors/psbt/`).
const PSBT: &str = include_str!("../../../../../tools/vectors/psbt/bump-core-original.psbt");

/// The small panel, whose Home leads with the job, and a wide window, whose session pane lists it.
const SMALL: (u16, u16, u16) = (480, 640, 286);
const WIDE: (u16, u16, u16) = (1280, 800, 96);

/// The PSBT's three spellings: base64 on one line, base64 wrapped at 64 characters, and binary.
fn spellings() -> [(&'static str, Vec<u8>); 3] {
    let text = PSBT.trim();
    let wrapped: String = text
        .as_bytes()
        .chunks(64)
        .map(|c| format!("{}\n", String::from_utf8_lossy(c)))
        .collect();
    let raw = faraday_bip::base64::decode(text)
        .expect("the vector is base64")
        .to_vec();
    [
        ("base64", format!("{text}\n").into_bytes()),
        ("wrapped base64", wrapped.into_bytes()),
        ("binary", raw),
    ]
}

/// Home's Sign lead on the small panel.
fn sign_lead(p: &Press) -> bool {
    matches!(
        p,
        Press::App(AppPress::Device(faraday_device::Press::Home(
            faraday_home::Press::Sign(_)
        )))
    )
}

/// The session pane's Sign row.
fn sign_row(p: &Press) -> bool {
    matches!(
        session_press(p),
        Some(faraday_present::SessionPress::Sign(_))
    )
}

/// Home opened and its Sign touched, the lead's or the pane's row's: the way to sign a PSBT whose
/// wallet is not loaded, which Files offers no Sign for.
pub(super) fn sign_from_home(run: &mut Run) {
    super::home(run);
    run.rest();
    run.touch_where(|p| sign_lead(p) || sign_row(p));
    run.rest();
}

/// Invariant: A PSBT in the Inbox as base64 text, on one line or wrapped, gets Home's Sign as the binary PSBT does: the small panel's Sign lead and the wide session pane's Sign row are drawn, and a touch on either goes where it goes for the binary PSBT (the lead leaves Home).
/// Regression: A base64 PSBT in the Inbox did not get Home's Sign lead while the binary PSBT did (owner, 2026-12-14).
/// Owner: app
#[test]
fn a_base64_psbt_in_the_inbox_leads_to_sign_as_a_binary_one_does() {
    for (size, is) in [(SMALL, sign_lead as fn(&Press) -> bool), (WIDE, sign_row)] {
        let mut opened = Vec::new();
        for (spelled, body) in spellings() {
            let mut run: Run = with_inbox_bytes(size, &[("pay.psbt", body)]);
            run.rest();
            let home = run.page();
            assert!(
                run.draws_where(is),
                "{spelled} at {size:?}: Home offers Sign on the PSBT"
            );
            run.touch_where(is);
            run.rest();
            if size == SMALL {
                assert_ne!(run.page(), home, "{spelled}: the Sign lead left Home");
            }
            opened.push((spelled, run.page()));
        }
        let binary = opened[opened.len() - 1].1;
        for (spelled, page) in &opened {
            assert_eq!(
                *page, binary,
                "{spelled} at {size:?}: Sign opened what it opens for the binary PSBT"
            );
        }
    }
}

/// Invariant: The wide session pane lists the Inbox's PSBTs fewest signatures first, a base64 PSBT's signatures counted as a binary one's are: a signed PSBT in base64 that came first is drawn after an unsigned one that came after it.
/// Regression: The session counted signatures in a binary PSBT only, so a signed base64 PSBT counted none and stood first, as if no one had signed it.
/// Owner: app
#[test]
fn a_base64_psbts_signatures_count_in_the_session_panes_order() {
    let signed = include_str!("../../../../../tools/vectors/psbt/signer-core-signed.psbt");
    let bare = faraday_bip::base64::decode(
        include_str!("../../../../../tools/vectors/psbt/demo-regtest.psbt").trim(),
    )
    .expect("the vector is base64")
    .to_vec();
    let mut run: Run = with_inbox_bytes(
        WIDE,
        &[
            ("signed.psbt", signed.as_bytes().to_vec()),
            ("bare.psbt", bare),
        ],
    );
    run.watch_text();
    run.rest();
    let texts = run.texts();
    let at = |name: &str| {
        texts
            .iter()
            .position(|t| t.contains(name))
            .unwrap_or_else(|| panic!("{name} is drawn: {texts:?}"))
    };
    assert!(
        at("bare.psbt") < at("signed.psbt"),
        "the unsigned PSBT stands first: {texts:?}"
    );
}
