//! A GPG key made on the Make card: from all the randomness it asked for and nothing less, and
//! where its public key goes.

use faraday_app_test::{TestView, changed, seen, work};
use faraday_kernel::session::{self, Done as SessionDone};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::vaults::{Change as VaultChange, Done as VaultDone};
use faraday_kernel::{Done, FileId, FlowMsg, StepFlow};
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, KeyBy, Typed};
use faraday_text::Text;

use super::make_refused::at_make;
use crate::kind::{Kind, Step};
use crate::{BackupFlow, KeysNotMade, MakeWhy, Out, Own};

fn view() -> TestView {
    TestView::device()
        .with_selftest_passed()
        .with_seeded()
        .with_checked_clock(1_700_000_000)
}

/// A GPG key's flow at Make with a name typed, Make pressed and `n` bytes drawn for it: the flow
/// as it is once every answer it waited for came, and the public files it asked the Outbox to take.
fn made_from(n: usize, view: &TestView) -> (BackupFlow, Vec<Text>) {
    let cx = view.ctx();
    let mut f = at_make(Kind::Gpg);
    let _ = f.own(Own::PublicAt(1), &cx);
    let typed = Typed {
        key: Key::Char('T'),
        by: KeyBy::Hardware,
    };
    let _ = f.own(Own::EntryKey(typed), &cx);
    let mut put = Vec::new();
    let mut todo = vec![
        f.forward(&cx)
            .unwrap_or_else(|_| panic!("Make makes the key")),
    ];
    while let Some(fx) = todo.pop() {
        let fx = seen(fx);
        let mut answers: Vec<_> = fx.jobs.into_iter().map(|j| work(j).1).collect();
        for c in fx.changes {
            let (what, reply) = changed(c);
            let done = match what {
                AnyChange::Session(session::Change::Draw(_)) => {
                    Done::Session(SessionDone::Draw(Ok(Bytes::new(vec![7; n]))))
                }
                AnyChange::Vaults(VaultChange::PutEvery(_)) => {
                    Done::Vaults(VaultDone::PutEvery(Ok(())))
                }
                AnyChange::Session(session::Change::PutOutbox(file)) => {
                    put.push(file.name);
                    Done::Session(SessionDone::PutOutbox(Ok(FileId::minted(1))))
                }
                _ => panic!("the flow asked for something else"),
            };
            answers.push(reply(done).0);
        }
        for m in answers {
            if let FlowMsg::Own(m) = m {
                todo.push(f.own(m, &cx));
            }
        }
    }
    (f, put)
}

/// Invariant: Where the system gave fewer bytes than a GPG key takes, no key is made, and the card says there was no randomness.
/// Regression: A short draw filled part of the key's seeds and left the rest zero, so the key could be guessed.
/// Owner: app
#[test]
fn too_few_random_bytes_make_no_key() {
    let (f, put) = made_from(63, &view());
    assert!(!f.made && put.is_empty());
    assert_eq!(f.step, Step::Make);
    assert!(matches!(f.live.make_why, Some(MakeWhy::NoRandomness)));
}

/// Invariant: A GPG key's public key goes to the Outbox once every vault has the key and waits for the stick the person chose for the public files; where the Outbox holds a file of another kind under its name, that file stays and the public key is not put.
/// Regression: The public key was on no stick's list, or on the first stick whatever the person chose, or it replaced a file of the person's.
/// Owner: app
#[test]
fn the_public_key_waits_for_the_stick_of_the_public_files() {
    let (f, put) = made_from(64, &view());
    assert!(f.made && f.step == Step::Lock);
    assert_eq!(put.len(), 1);
    assert_eq!(f.slots[1].files, put);
    assert!(f.slots[0].files.is_empty());

    let taken = view().with_outbox_named(put[0].as_str());
    let (f, put) = made_from(64, &taken);
    assert!(f.made, "the key is made all the same");
    assert!(put.is_empty());
    assert!(f.slots[1].files.is_empty());
}

/// Invariant: A stick put in after Make was pressed and before the randomness for a GPG key came makes no key: nothing is worked out or written, the person is told to pull it, and with the stick out Make can be pressed again.
/// Regression: The flow looked for a stick only at the press, so a key was made with a stick in.
/// Owner: app
#[test]
fn a_stick_put_in_before_the_randomness_makes_no_key() {
    let out = view();
    let mut f = at_make(Kind::Gpg);
    let typed = Typed {
        key: Key::Char('T'),
        by: KeyBy::Hardware,
    };
    let _ = f.own(Own::EntryKey(typed), &out.ctx());
    let press = |f: &mut BackupFlow| {
        let fx = f.forward(&out.ctx());
        let mut fx = seen(fx.unwrap_or_else(|_| panic!("Make makes the key")));
        let (asked, reply) = changed(fx.changes.remove(0));
        assert!(matches!(
            asked,
            AnyChange::Session(session::Change::Draw(_))
        ));
        let drawn = Bytes::new(vec![7; 64]);
        match reply(Done::Session(SessionDone::Draw(Ok(drawn)))).0 {
            FlowMsg::Own(m) => m,
            _ => panic!("the flow's own answer"),
        }
    };
    let drew = press(&mut f);
    let stick = view().with_stick_attached();
    let fx = seen(f.own(drew, &stick.ctx()));
    assert!(fx.jobs.is_empty() && fx.changes.is_empty());
    assert_eq!(fx.notes.len(), 1, "why is said");
    assert!(!f.made && f.step == Step::Make);
    let drew = press(&mut f);
    assert_eq!(seen(f.own(drew, &out.ctx())).jobs.len(), 1);
}

/// Invariant: Secure Boot keys not made for a stick put in since the press leave the Make card as it was, and why is said.
/// Regression: Only the press looked for a stick, so Secure Boot keys were made with one put in after it.
/// Owner: app
#[test]
fn secure_boot_keys_stopped_by_a_stick_leave_the_make_card() {
    let out = view();
    let mut f = at_make(Kind::SecureBoot);
    let fx = f.forward(&out.ctx());
    let fx = seen(fx.unwrap_or_else(|_| panic!("Make asks for the keys")));
    let by = match fx.outs.as_slice() {
        [Out::MakeSecureBoot { by, .. }] => *by,
        _ => panic!("the keys are asked for"),
    };
    let stopped = Own::KeysMade(by, Box::new(Err(KeysNotMade::PullFirst)));
    let fx = seen(f.own(stopped, &out.ctx()));
    assert!(fx.changes.is_empty());
    assert_eq!(fx.notes.len(), 1, "why is said");
    assert!(!f.made && f.step == Step::Make && f.live.asked.is_none());
}
