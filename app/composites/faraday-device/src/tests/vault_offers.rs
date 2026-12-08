//! What the device composite does with a vault file's lines in Files: Unlock, View contents and
//! Load wallet with keys go up to the vault owner on that file, and Lock is the app's Lock.

use faraday_app_test::{TestView, seen};
use faraday_files_area::Offer;
use faraday_kernel::feature::VaultAsk;
use faraday_kernel::session::FileKind;
use faraday_kernel::{Carried, Feature, FileId, Top};

use crate::{Device, Msg, Out};

/// Invariant: Unlock, View contents and Load wallet with keys of a vault file in Files, and Add to vault once its sheet said yes, go up to the vault owner as one ask naming that file, the name Files shows it under and what is asked, with nothing else sent; a line for a file no longer in Files asks nothing; Lock asks the app's Lock, which asks first.
/// Regression: The device could only send `Out::Vaults`, which shows the list, so a vault file's line opened no vault, or opened the vault of another file.
/// Owner: app
#[test]
fn a_vault_files_line_reaches_the_vault_owner_on_that_file() {
    let view = TestView::device().with_inbox_file("v.kdbx", FileKind::Vault);
    let cx = view.ctx();
    let id = cx.view.session.inbox()[0].id;
    let mut state = Device::start(&mut Carried::empty(), &cx).0;
    for (offer, want) in [
        (Offer::Unlock(id), VaultAsk::Unlock),
        (Offer::ViewContents(id), VaultAsk::ViewContents),
        (Offer::LoadWithKeys(id, 2), VaultAsk::LoadWithKeys),
        (Offer::AddToVault(id), VaultAsk::Add),
    ] {
        let fx = seen(Device::update(&mut state, Msg::Offered(offer), &cx));
        assert!(fx.thens.is_empty());
        assert!(matches!(
            fx.outs.as_slice(),
            [Out::Top(Top::VaultFile(f, name, ask))]
                if *f == id && name.as_str() == "v.kdbx" && *ask == want
        ));
    }
    let gone = FileId::minted(999);
    let fx = seen(Device::update(
        &mut state,
        Msg::Offered(Offer::Unlock(gone)),
        &cx,
    ));
    assert!(fx.outs.is_empty() && fx.thens.is_empty());
    let fx = seen(Device::update(
        &mut state,
        Msg::Offered(Offer::Lock(id)),
        &cx,
    ));
    assert!(fx.outs.is_empty());
    assert!(matches!(
        fx.thens.as_slice(),
        [Msg::Power(faraday_power::Msg::Lock { asks_first: true })]
    ));
}
