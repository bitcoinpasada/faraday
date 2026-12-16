//! A vault file's menu in Files: Unlock, View contents, Load wallet with keys and Lock, each drawn
//! only in its state as the vault owner reads the file, and each press sending its own out.

use std::cell::Cell;

use faraday_app_test::{TestView, seen};
use faraday_kernel::session::FileKind;
use faraday_kernel::vaults::FileIs;
use faraday_kernel::{Carried, Ctx, Edits, Feature, FileId, route};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_strings::EN;

use crate::{Files, FilesPress, Msg, Offer, Out, Press, State};

/// The vault owner as Files reads it: the one file `.1` is what `.2` says, every other locked.
struct Vault(OpenVaults, FileId, Cell<FileIs>);

impl faraday_kernel::vaults::Read for Vault {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<VaultId> {
        None
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
    fn file_is(&self, file: FileId) -> FileIs {
        if file == self.1 {
            self.2.get()
        } else {
            FileIs::Locked
        }
    }
}

/// The view's one Inbox file, read with `vault` as the vault owner.
fn with<'a>(view: &'a TestView, vault: &'a Vault) -> Ctx<'a> {
    let mut cx = view.ctx();
    cx.view.vaults = vault;
    cx
}

fn offers(cx: &Ctx<'_>) -> Vec<Offer> {
    crate::offers::inbox(&cx.view, &cx.view.session.inbox()[0])
}

/// The press of `offer` on the file's menu: whether it was refused, and the offers sent up.
fn press(state: &mut State, cx: &Ctx<'_>, offer: Offer) -> (bool, Vec<Offer>) {
    let fx = seen(route::<Files>(
        state,
        Msg::Press(Press::Files(FilesPress::Offer(offer))),
        cx,
    ));
    let refused = !fx.refused.is_empty();
    let sent = fx
        .outs
        .into_iter()
        .filter_map(|o| match o {
            Out::Open(offer) => Some(offer),
            _ => None,
        })
        .collect();
    (refused, sent)
}

/// Invariant: A vault file offers Unlock while no vault open now came from it and no stick is in, nothing while a stick is in, and, while a vault open now came from it, View contents, Load wallet with keys only while that vault keeps a wallet chosen to load at unlock that the session lacks (counted in its words), and Lock.
/// Regression: A vault file's menu offered nothing, or Unlock for a vault already open, or Load wallet with keys with nothing left to load (main 33d5be32b).
/// Owner: app
#[test]
fn a_vault_file_offers_what_its_vault_state_allows() {
    let view = TestView::device().with_inbox_file("v.kdbx", FileKind::Vault);
    let stick = TestView::device()
        .with_inbox_file("v.kdbx", FileKind::Vault)
        .with_stick_attached();
    let id = view.ctx().view.session.inbox()[0].id;
    let vault = Vault(OpenVaults::default(), id, Cell::new(FileIs::Locked));
    assert_eq!(offers(&with(&view, &vault)), vec![Offer::Unlock(id)]);
    assert!(offers(&with(&stick, &vault)).is_empty());
    vault.2.set(FileIs::Open { unloaded: 0 });
    assert_eq!(
        offers(&with(&view, &vault)),
        vec![Offer::ViewContents(id), Offer::Lock(id)]
    );
    vault.2.set(FileIs::Open { unloaded: 3 });
    assert_eq!(
        offers(&with(&view, &vault)),
        vec![
            Offer::ViewContents(id),
            Offer::LoadWithKeys(id, 3),
            Offer::Lock(id)
        ]
    );
    assert_eq!(
        crate::offers::label(Offer::LoadWithKeys(id, 3), 0).as_str(),
        faraday_strings::fill(EN.vault_load_wallets, &["3"]).as_str()
    );
    assert_eq!(
        crate::offers::label(Offer::LoadWithKeys(id, 1), 0).as_str(),
        EN.vault_load_wallet_keys
    );
}

/// Invariant: Each line a vault file's menu draws sends its own out for that file, and a line it does not draw in the vault's state (Unlock of an open vault's file, View contents or Lock of a locked one, Load wallet with keys with another count) is refused and sends nothing.
/// Regression: A press of a vault file's line was taken whatever the vault's state, so Unlock reached a vault already open and Lock asked a lock with no vault open from the file.
/// Owner: app
#[test]
fn a_vault_files_line_is_taken_only_in_its_state() {
    let view = TestView::device().with_inbox_file("v.kdbx", FileKind::Vault);
    let id = view.ctx().view.session.inbox()[0].id;
    let vault = Vault(OpenVaults::default(), id, Cell::new(FileIs::Locked));
    let cx = with(&view, &vault);
    let mut state = Files::start(&mut Carried::empty(), &cx).0;
    assert_eq!(
        press(&mut state, &cx, Offer::Unlock(id)),
        (false, vec![Offer::Unlock(id)])
    );
    for undrawn in [Offer::ViewContents(id), Offer::Lock(id)] {
        assert_eq!(press(&mut state, &cx, undrawn), (true, Vec::new()));
    }
    vault.2.set(FileIs::Open { unloaded: 2 });
    for drawn in [
        Offer::ViewContents(id),
        Offer::LoadWithKeys(id, 2),
        Offer::Lock(id),
    ] {
        assert_eq!(press(&mut state, &cx, drawn), (false, vec![drawn]));
    }
    for undrawn in [Offer::Unlock(id), Offer::LoadWithKeys(id, 1)] {
        assert_eq!(press(&mut state, &cx, undrawn), (true, Vec::new()));
    }
}
