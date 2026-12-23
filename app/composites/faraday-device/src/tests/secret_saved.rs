//! What the Secret out sheet says of a save, from the hold that sends the secret out: why the
//! session refused it, on the sheet with the secret still there, and where a saved one went.

use faraday_app_test::{TestView, changed, hold_done, seen};
use faraday_kernel::session::{Change, Done as Session};
use faraday_kernel::{AnyChange, Carried, Done, Feature, FileId, Line};
use faraday_keys::Refusal;
use faraday_strings::EN;

use super::{secret_sheet_offer, secrets_press, settle};
use crate::{Device, Msg, State};

/// The secret on the sheet, sent past its hold, and each answer the session gives in turn: a write
/// takes the next of `writes`, a removal the next of `removals`. The notes told meanwhile.
fn sent_out(
    view: &TestView,
    more: &[&str],
    writes: Vec<Result<FileId, Refusal>>,
    removals: Vec<Result<(), Refusal>>,
) -> (State, Vec<String>) {
    let cx = view.ctx();
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    let mut out = secret_sheet_offer();
    for name in more {
        let bytes = faraday_port::bytes::Bytes::new(b"abandon abandon able".to_vec());
        out.also.push((faraday_text::Text::of(name), bytes));
    }
    let _ = settle(
        &mut state,
        Msg::Secrets(faraday_secrets::Msg::Offer(out)),
        &cx,
    );
    let _ = settle(
        &mut state,
        secrets_press(faraday_secrets::Press::Unprotected),
        &cx,
    );
    let mut fx = seen(Device::update(
        &mut state,
        secrets_press(faraday_secrets::Press::Hold),
        &view.ctx_holding(&hold_done()),
    ));
    let (mut writes, mut removals) = (writes.into_iter(), removals.into_iter());
    let mut said = Vec::new();
    let mut changes = std::mem::take(&mut fx.changes);
    while !changes.is_empty() {
        let (change, reply) = changed(changes.remove(0));
        let answer = match change {
            AnyChange::Session(Change::PutOutbox(_)) => {
                Session::PutOutbox(writes.next().expect("an answer for each write"))
            }
            AnyChange::Session(Change::RemoveFile(_)) => {
                Session::RemoveFile(removals.next().expect("an answer for each removal"))
            }
            _ => panic!("a save sends writes and removals alone"),
        };
        let (msg, _) = reply(Done::Session(answer));
        let fx = seen(Device::update(&mut state, msg, &cx));
        changes.extend(fx.changes);
        for note in &fx.notes {
            said.push(view.showing(|_, show| match note.words(show) {
                Line::Fixed(s) => s.to_string(),
                Line::Filled(t) => t.as_str().to_string(),
            }));
        }
    }
    (state, said)
}

/// The text of the sheets drawn over the page, as one line.
fn sheet_says(state: &State, view: &TestView) -> String {
    view.showing(|view, show| {
        crate::over(state, view, show)
            .into_iter()
            .flat_map(|(_, over)| {
                faraday_app_test::texts_of((1000, 3000), |ui| {
                    <crate::Over<'_> as faraday_present::Drawn<crate::Press>>::draw(&over, ui);
                })
            })
            .collect::<Vec<_>>()
            .join(" ")
    })
}

/// Invariant: A save the session refuses leaves the secret on the Secret out sheet with the session's reason drawn on it, and nothing is told as saved.
/// Regression: The sheet came back as it was with no reason, so the person took the secret for saved.
/// Owner: app
#[test]
fn a_refused_save_says_why_on_the_sheet() {
    let view = TestView::device();
    let (state, said) = sent_out(&view, &[], vec![Err(Refusal::SecretNotHeld)], Vec::new());
    assert!(state.secrets().out().is_some());
    let sheet = sheet_says(&state, &view);
    assert!(
        sheet.contains(EN.wallet_file_secret_not_held),
        "the reason is on the sheet: {sheet}"
    );
    assert!(said.is_empty(), "{said:?}");
}

/// Invariant: A finished save says where the secret went: the file by its name, the shares of a set by their number, waiting for the medium unprotected; and it says when an earlier file of the same name could not be removed.
/// Regression: The sheet closed with nothing said, so the person did not know that a secret waits unprotected, or that an older copy of it is left.
/// Owner: app
#[test]
fn a_finished_save_says_where_the_secret_waits() {
    let id = FileId::minted(78);
    let view = TestView::device();
    let (state, said) = sent_out(&view, &[], vec![Ok(id)], Vec::new());
    assert!(state.secrets().out().is_none());
    assert_eq!(said, ["seed.txt waits for the stick, unprotected"]);

    let (_, said) = sent_out(
        &view,
        &["seed-2.txt"],
        vec![Ok(id), Ok(FileId::minted(79))],
        Vec::new(),
    );
    assert_eq!(
        said,
        ["2 shares wait for the stick, one file each, unprotected"]
    );

    let view = TestView::device().with_outbox_named("seed.txt");
    let (_, said) = sent_out(&view, &[], vec![Ok(id)], vec![Err(Refusal::Unfinished)]);
    assert_eq!(
        said,
        [format!(
            "seed.txt waits for the stick, unprotected. {}",
            EN.secrets_old_stays
        )]
    );
}
