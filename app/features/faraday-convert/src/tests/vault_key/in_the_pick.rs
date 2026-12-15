//! Convert's From pick inside Your choices (F351 point 5): an open vault's key the session does
//! not hold is one of its rows, after the loaded keys, and the From card keeps no list of its own.

use super::*;

/// A row of the From step's pick: its head, its line and the flow's press with whether it is live.
type Row = (String, String, Option<(Press, bool)>);

/// Each row of the From step's pick.
fn picked(c: &Convert, v: &TestView) -> Vec<Row> {
    let cx = v.ctx();
    faraday_app_test::with_show(|show| {
        faraday_present::pick_of(c, StepFlow::at(c), &cx.view, show)
            .map(|p| {
                p.groups()
                    .iter()
                    .flat_map(|g| g.rows())
                    .map(|row| {
                        let press = match row.offered() {
                            Offered::Yes(FlowPress::Own(p)) => Some((p.clone(), true)),
                            Offered::Refused(FlowPress::Own(p), _) => Some((p.clone(), false)),
                            _ => None,
                        };
                        (
                            row.head().as_str().to_string(),
                            row.line().as_str().to_string(),
                            press,
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// Whether the open step's card draws a list of choices of its own.
fn card_lists(c: &Convert, v: &TestView) -> bool {
    let cx = v.ctx();
    faraday_app_test::with_show(|show| {
        c.card(&cx.view, show)
            .0
            .iter()
            .any(|b| matches!(b, Block::Choose(_)))
    })
}

/// Invariant: At From, a key of an open vault that the session does not hold is a row of the step's pick inside Your choices, named by its fingerprint and label with the vault it is in as its line, its press loading that key; with a stick in the row stays and is refused; a key the session already holds is listed once, as the loaded key; the From card draws no list of keys of its own.
/// Regression: The open vaults' keys are drawn as a list in the From card again, beside the pick, or lost from the pick, or listed twice once the key is loaded.
/// Owner: app
#[test]
fn an_open_vaults_key_is_a_row_of_the_from_pick_not_of_the_card() {
    let v = with_vault();
    let c = opened_flow(&v);
    let fp = about();
    let head = format!("{fp} \u{b7} Cold");
    let line = faraday_text::Text::fill(faraday_strings::EN.convert_from_vault, &["Vault A"]);
    let rows = picked(&c, &v);
    assert!(
        rows.iter().any(|(h, l, p)| *h == head
            && l.as_str() == line.as_str()
            && *p == Some((Press::VaultKey(fp), true))),
        "the vault's key is a live row of the pick"
    );
    assert!(
        !card_lists(&c, &v),
        "the From card lists no keys of its own"
    );

    let stuck = with_vault().with_stick_attached();
    assert!(
        picked(&c, &stuck)
            .iter()
            .any(|(h, _, p)| *h == head && *p == Some((Press::VaultKey(fp), false))),
        "with a stick in the row stays, refused"
    );

    let held = with_vault().with_key(seed(ABOUT));
    let rows = picked(&c, &held);
    assert!(
        rows.iter()
            .all(|(_, _, p)| !matches!(p, Some((Press::VaultKey(_), _)))),
        "a key the session holds is no vault row"
    );
    assert_eq!(
        rows.iter()
            .filter(|(_, _, p)| matches!(p, Some((Press::Key(k), true)) if *k == fp))
            .count(),
        1,
        "the held key is listed once, as the loaded key"
    );
}
