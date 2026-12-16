//! Back up first and Continue the backup on a key's page open the flow that made that key.

use faraday_app_test::{TestView, seen};
use faraday_kernel::StepFlow;
use faraday_text::Text;

use crate::kind::{Kind, Step};
use crate::sticks::Subject;
use crate::{BackupFlow, Out, Own};

/// A flow of `kind` that made the key known by `id`, at Write with nothing written.
fn made(kind: Kind, id: &str) -> BackupFlow {
    let mut f = BackupFlow::new(kind);
    f.made = true;
    f.step = Step::Write;
    f.subject = Some(Subject {
        id: Text::of(id),
        name: Text::of(id),
    });
    f
}

/// The id of the key of the flow shown.
fn shown(f: &BackupFlow) -> String {
    let subject = f.subject.as_ref().expect("a key made");
    subject.id.as_str().to_owned()
}

/// Invariant: With two flows of one kind, Back up first on a key's page shows the flow that made that key, on its step, for GPG keys and Secure Boot keys alike; every other flow stays beside it with its key still waiting. For a key no flow here made, nothing opens and nothing changes.
/// Regression: Back up first opened the first flow of the kind, so with two sets of Secure Boot keys the person wrote the other set's backup and the key pressed stayed unwritten.
/// Owner: app
#[test]
fn back_up_first_shows_the_flow_that_made_the_key_pressed() {
    let v = TestView::device();
    let cx = v.ctx();
    let keys = [
        (Kind::Gpg, "0a0a", [0x0a, 0x0a]),
        (Kind::Gpg, "0b0b", [0x0b, 0x0b]),
        (Kind::SecureBoot, "0C-0C", [0x0c, 0x0c]),
        (Kind::SecureBoot, "0D-0D", [0x0d, 0x0d]),
    ];
    let mut flows = keys.iter().map(|(kind, id, _)| made(*kind, id));
    let mut f = flows.next().expect("a flow");
    f.beside = flows.collect();
    for (kind, id, bytes) in keys.iter().rev().chain(&keys) {
        let fx = seen(f.own(Own::Resume(*kind, bytes.to_vec()), &cx));
        assert!(matches!(fx.outs[..], [Out::Open]));
        assert_eq!(shown(&f), *id);
        assert!(f.on_screen && f.step == Step::Write);
        for (kind, _, bytes) in &keys {
            let is = f.key_backup(*kind, bytes).expect("the key still waits");
            assert!(!is.all && is.written == 0);
        }
    }
    let before = shown(&f);
    let fx = seen(f.own(Own::Resume(Kind::Gpg, vec![0x0c, 0x0c]), &cx));
    assert!(fx.outs.is_empty(), "no GPG key of that id was made here");
    assert_eq!(shown(&f), before);
}
