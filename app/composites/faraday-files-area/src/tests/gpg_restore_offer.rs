//! A public key's Restore from its paperkey in its file's menu.

use faraday_app_test::{TestView, changed};
use faraday_kernel::session::{self, FileKind};
use faraday_kernel::shared::Done;
use faraday_port::bytes::Bytes;

use super::{press, refused, send, sheet_presses, start};
use crate::{FilesPress, Offer, Press};

/// Invariant: Restore from its paperkey stands in a public key's menu in Practice as on the device; in Practice its press is refused and the menu stays, and on the device it goes up.
/// Regression: Practice left the line out of the menu, so a person trying Faraday did not learn a key is restored from there.
/// Owner: app
#[test]
fn a_public_keys_restore_is_refused_in_practice_not_left_out() {
    let (cert, _) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    for (view, practice) in [(TestView::device(), false), (TestView::demo(), true)] {
        let view = view.with_inbox_file("restored.asc", FileKind::Gpg);
        let id = view.ctx().view.session.inbox()[0].id;
        let mut state = start(&view);
        let mut fx = press(&mut state, &view, FilesPress::Menu(id));
        let (_, reply) = changed(fx.changes.remove(0));
        let read = session::Done::ReadFile(Ok(Bytes::new(cert.clone())));
        let _ = send(&mut state, &view, reply(Done::Session(read)).0);
        let restore = FilesPress::Offer(Offer::RestoreGpg(id));
        let line = Press::Files(restore.clone());
        assert!(sheet_presses(&state, &view).contains(&line));
        let fx = press(&mut state, &view, restore);
        assert_eq!(refused(&fx), practice);
        assert_eq!(fx.outs.is_empty(), practice);
        assert_eq!(sheet_presses(&state, &view).contains(&line), practice);
    }
}
