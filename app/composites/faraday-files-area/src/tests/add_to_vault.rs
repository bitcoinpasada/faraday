//! Add to vault in Files: the press opens the file's confirmation sheet, and only the sheet's
//! **Add to vault** sends the file up to the vault owner.

use faraday_app_test::{TestView, hits_of, seen};
use faraday_kernel::session::FileKind;
use faraday_kernel::{Carried, Ctx, Edits, Feature, route};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_present::Drawn;

use crate::{Files, FilesPress, Msg, Offer, Out, Over, Press, State, over};

/// A vault open now: Add to vault is offered while one is.
struct Open(OpenVaults, VaultId);

impl faraday_kernel::vaults::Read for Open {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<VaultId> {
        Some(self.1)
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

/// The presses of `p`: whether refused, and the offers sent up.
fn go(state: &mut State, cx: &Ctx<'_>, p: FilesPress) -> (bool, Vec<Offer>) {
    let fx = seen(route::<Files>(state, Msg::Press(Press::Files(p)), cx));
    let sent = fx
        .outs
        .into_iter()
        .filter_map(|o| match o {
            Out::Open(offer) => Some(offer),
            _ => None,
        })
        .collect();
    (!fx.refused.is_empty(), sent)
}

/// Invariant: With a vault open, Add to vault on a text file opens its confirmation sheet and sends nothing; the sheet draws Cancel; its Add to vault sends that file up once; Cancel sends nothing; and Add to vault with no sheet up is refused.
/// Regression: Add to vault was offered and the press did nothing, or kept a file with no confirmation first (the owner's 2026-12-02 plan asks first, on its own sheet).
/// Owner: app
#[test]
fn add_to_vault_asks_first_on_its_sheet() {
    let (store, vault) = faraday_testkit::open_vault_of(Vec::new()).expect("a vault");
    let vaults = Open(store, vault);
    let view = TestView::device().with_inbox_file("note.txt", FileKind::Text);
    let mut cx = view.ctx();
    cx.view.vaults = &vaults;
    let id = cx.view.session.inbox()[0].id;
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    let drawn = |state: &State| -> Vec<Press> {
        view.showing(|_, show| {
            let sheets = over(state, &cx.view, show);
            hits_of((480, 640), |ui| {
                for (_, sheet) in &sheets {
                    <Over<'_> as Drawn<Press>>::draw(sheet, ui);
                }
            })
            .into_iter()
            .map(|h| h.press)
            .collect()
        })
    };

    assert!(
        crate::offers::inbox(&cx.view, &cx.view.session.inbox()[0])
            .contains(&Offer::AddToVault(id))
    );
    let (refused, sent) = go(&mut state, &cx, FilesPress::Offer(Offer::AddToVault(id)));
    assert!(!refused && sent.is_empty(), "the press asks first");
    assert_eq!(state.menus.adding, Some(id));
    assert!(drawn(&state).contains(&Press::Files(FilesPress::Close)));
    let (refused, sent) = go(&mut state, &cx, FilesPress::AddGo);
    assert!(!refused);
    assert_eq!(sent, vec![Offer::AddToVault(id)]);
    assert_eq!(state.menus.adding, None);
    let (refused, sent) = go(&mut state, &cx, FilesPress::AddGo);
    assert!(refused && sent.is_empty(), "no sheet, no add");

    let _ = go(&mut state, &cx, FilesPress::Offer(Offer::AddToVault(id)));
    let (_, sent) = go(&mut state, &cx, FilesPress::Close);
    assert!(sent.is_empty());
    assert_eq!(state.menus.adding, None);
}
