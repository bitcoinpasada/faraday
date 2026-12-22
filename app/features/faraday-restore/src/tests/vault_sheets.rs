//! Restore from the share files in Files with the share sheets an open vault keeps.

use faraday_app_test::{Seen, TestView, changed, seen, test_compute};
use faraday_kernel::session::{self, Done};
use faraday_kernel::shared::{AnyChange, Done as Reply, vaults};
use faraday_kernel::{Edits, FileId, FlowMsg, route};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use super::{KEY, KEY_B, KEY_C, noted, share, started};
use crate::{Msg, Out, Own, Restore, State};

/// One open vault with these records in it.
struct Open(OpenVaults);

impl vaults::Read for Open {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<VaultId> {
        None
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "a test opens its own vault; the owner builds the job in the app"
)]
fn vault(records: Vec<Record>) -> Open {
    let file = faraday_testkit::test_vault().expect("the test vault");
    let mut store = OpenVaults::default();
    let stretched = StretchJob::open(file, SecretText::of(faraday_testkit::VAULT_PASSPHRASE))
        .run(test_compute());
    let Ok((id, _)) = store.adopt(stretched) else {
        panic!("the vault opens");
    };
    for record in records {
        store.insert(id, record);
    }
    Open(store)
}

/// The 2 of 3 `share` splits, its third key under the fingerprint `third`.
fn descriptor(third: &str) -> String {
    let key = |fp: &str, key: &str| format!("[{fp}/48h/0h/0h/2h]{key}/<0;1>/*");
    let keys = [
        key("9a6a2580", KEY),
        key("5d388376", KEY_B),
        key(third, KEY_C),
    ];
    format!("wsh(sortedmulti(2,{}))", keys.join(","))
}

/// A share record of the wallet `name`: its sheet and its description.
fn kept(name: &str, sheet: &str, descriptor: &str) -> Record {
    Record::new(kind::WALLET_SHARE)
        .with(field::SHARE, sheet.as_bytes())
        .with(field::SHARE_WALLET_NAME, name.as_bytes())
        .with(field::SHARE_WALLET, descriptor.as_bytes())
}

/// Files' Restore on one share file that holds `sheet`, with `open` open: the flow after it, and
/// what was said.
fn restored(sheet: &str, open: &Open) -> (State, Vec<String>) {
    let tv = TestView::device();
    let mut cx = tv.ctx();
    cx.view.vaults = open;
    let mut flow = started(&tv);
    let mut say =
        |own: Own| -> Seen<Msg, Out> { seen(route::<Restore>(&mut flow, FlowMsg::Own(own), &cx)) };
    let mut asked = say(Own::Sheets(vec![FileId::minted(100)]));
    let (any, reply) = changed(asked.changes.remove(0));
    assert!(matches!(
        any,
        AnyChange::Session(session::Change::ReadFile(_))
    ));
    let bytes = Bytes::new(sheet.as_bytes().to_vec());
    let msg = reply(Reply::Session(Done::ReadFile(Ok(bytes)))).0;
    let read = seen(route::<Restore>(&mut flow, msg, &cx));
    let said = noted(&tv, &read);
    (flow, said)
}

fn slots(flow: &State) -> Option<usize> {
    let described = flow.inner().described.as_ref();
    described.map(|d| d.policy.keys().len())
}

/// Invariant: Where the share files in Files do not say every key, the sheets an open vault keeps of the same wallet are put with them and the wallet's slots open; a sheet of another wallet in the vault is not, and a wallet still short has the keys of both in hand.
/// Regression: Restore read the files alone, so a wallet whose other sheet was in the vault just unlocked could not be restored from Files, or another wallet's sheet was put with it.
/// Owner: app
#[test]
fn the_sheets_of_an_open_vault_go_with_the_share_files() {
    let whole = descriptor("cf2e083d");
    let other = "wsh(sortedmulti(2,[9a6a2580/48h/0h/0h/2h]KEY/<0;1>/*))".replace("KEY", KEY);
    let another = share(&[1]).replace("Name: T", "Name: U");
    let open = vault(vec![
        kept("U", &another, &other),
        kept("T", &share(&[1]), &whole),
        kept("T", &share(&[2]), &whole),
    ]);
    let (flow, said) = restored(&share(&[0]), &open);
    assert_eq!(slots(&flow), Some(3));
    assert!(said.is_empty(), "{said:?}");

    let open = vault(vec![kept("T", &share(&[1]), &whole)]);
    let (flow, _) = restored(&share(&[0]), &open);
    assert_eq!(slots(&flow), None);
    assert_eq!(flow.inner().pieces.keys().len(), 2);

    let (flow, _) = restored(&share(&[0]), &vault(Vec::new()));
    assert_eq!(flow.inner().pieces.keys().len(), 1);
}

/// Invariant: A sheet of another wallet of the same name, size and script is never put with those in hand: neither where the vault holds that wallet's sheets alone, nor beside the ones of the wallet in hand while it is still short.
/// Regression: The two were told apart by their names, so a key of another wallet stood among the keys in hand and the wallet put together was neither.
/// Owner: app
#[test]
fn another_wallet_of_the_same_name_gives_no_key() {
    let mine = descriptor("cf2e083d");
    // Another 2 of 3 named T, without the key in hand.
    let theirs = mine
        .replace("9a6a2580", "0a0b0c0d")
        .replace("cf2e083d", "0e0f1011");
    let third = share(&[2]).replace("cf2e083d", "0e0f1011");
    let other = || kept("T", &third, &theirs);
    let (flow, _) = restored(&share(&[0]), &vault(vec![other()]));
    assert_eq!(flow.inner().pieces.keys().len(), 1);

    let open = vault(vec![other(), kept("T", &share(&[1]), &mine)]);
    let (flow, _) = restored(&share(&[0]), &open);
    let keys = flow.inner().pieces.keys().iter();
    let had: Vec<String> = keys.map(|k| k.fingerprint().to_lowercase()).collect();
    assert_eq!(had, ["9a6a2580", "5d388376"]);
}

/// Invariant: Where the vaults' sheets make two wallets whole with those in hand, Restore names both and takes neither.
/// Regression: The first of the two was restored, so a person was shown the addresses of a wallet that is not the one they hold the sheet of.
/// Owner: app
#[test]
fn two_wallets_the_sheets_both_make_are_neither_taken() {
    let (one, two) = (descriptor("cf2e083d"), descriptor("0a0b0c0d"));
    let third = share(&[2]).replace("cf2e083d", "0a0b0c0d");
    let open = vault(vec![
        kept("Savings", &share(&[1]), &one),
        kept("Savings", &share(&[2]), &one),
        kept("Travel", &third, &two),
    ]);
    let (flow, said) = restored(&share(&[0]), &open);
    assert_eq!(slots(&flow), None);
    assert_eq!(flow.inner().pieces.keys().len(), 1);
    let named = Text::fill(EN.restore_two_wallets, &["Savings", "Travel"]);
    assert_eq!(said, [named.as_str()]);
}
