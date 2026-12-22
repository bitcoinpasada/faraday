//! Restore from the share files in Files with the share sheets an open vault keeps.

use faraday_app_test::{Seen, TestView, changed, seen, test_compute};
use faraday_kernel::session::{self, Done};
use faraday_kernel::shared::{AnyChange, Changed, Done as Reply, vaults};
use faraday_kernel::{Edits, Feature, FileId, FlowMsg, Notice, route};
use faraday_keys::job::StretchJob;
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_port::bytes::Bytes;
use faraday_present::ShowFlow;
use faraday_strings::EN;
use faraday_text::secret::SecretText;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use super::{DESCRIPTION, KEY, KEY_B, KEY_C, ORDINARY, noted, share, started};
use crate::vault_sheets::FromVaults;
use crate::{Msg, Out, Own, Restore, State, Step};

/// The open vaults of a test.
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
fn open_vaults(each: Vec<Vec<Record>>) -> Open {
    let file = faraday_testkit::test_vault().expect("the test vault");
    let mut store = OpenVaults::default();
    for records in each {
        let pass = SecretText::of(faraday_testkit::VAULT_PASSPHRASE);
        let stretched = StretchJob::open(file.clone(), pass).run(test_compute());
        let Ok((id, _)) = store.adopt(stretched) else {
            panic!("the vault opens");
        };
        for record in records {
            store.insert(id, record);
        }
    }
    Open(store)
}

fn vault(records: Vec<Record>) -> Open {
    open_vaults(vec![records])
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

/// The keys an open vault's sheets know with those in hand, of a wallet still short.
fn known(flow: &State) -> Vec<String> {
    match &flow.inner().from_vaults {
        FromVaults::Short(keys) => keys.iter().map(|k| k.to_lowercase()).collect(),
        _ => Vec::new(),
    }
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
    assert_eq!(flow.inner().pieces.keys().len(), 1, "what the person gave");
    assert_eq!(known(&flow), ["9a6a2580", "5d388376"]);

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
    assert!(known(&flow).is_empty());

    let open = vault(vec![other(), kept("T", &share(&[1]), &mine)]);
    let (flow, _) = restored(&share(&[0]), &open);
    assert_eq!(known(&flow), ["9a6a2580", "5d388376"]);
}

/// The line Description says at its foot.
fn line(flow: &State) -> String {
    let tv = TestView::device();
    tv.showing(|view, show| match flow.inner().failure(view, show) {
        Some(faraday_kernel::Line::Fixed(s)) => s.to_owned(),
        Some(faraday_kernel::Line::Filled(t)) => t.as_str().to_owned(),
        None => String::new(),
    })
}

/// The open vaults became `open`: the flow hears it.
fn vaults_now(flow: &mut State, open: &Open) {
    let tv = TestView::device();
    let mut cx = tv.ctx();
    cx.view.vaults = open;
    let id = open.0.ids().next().expect("a vault");
    let changed = Changed::Vaults(vaults::Changed::Closed(id));
    let _ = <Restore as Feature>::notice(flow, &Notice::Shared(&changed), &cx);
}

/// Invariant: Where opening one of the open vaults alone ends a tie of two wallets, Description says so; where one vault makes both, or the vault that makes one names neither, it does not; closing one of the two takes the wallet left.
/// Regression: The line named two wallets and no way on, or a way that ends nothing, or Restore stood on the tie after the vault that made it had closed.
/// Owner: app
#[test]
fn a_tie_says_the_one_vault_that_ends_it_and_ends_as_a_vault_closes() {
    let (one, two) = (descriptor("cf2e083d"), descriptor("0a0b0c0d"));
    let third = share(&[2]).replace("cf2e083d", "0a0b0c0d");
    let first = || vec![kept("T", &share(&[1, 2]), &one)];
    let other = || vec![kept("T", &share(&[1]), &two), kept("T", &third, &two)];
    let ends = |flow: &State| line(flow).contains(EN.restore_two_wallets_vault);

    let both = || first().into_iter().chain(other()).collect::<Vec<Record>>();
    let (flow, _) = restored(&share(&[0]), &vault(both()));
    assert!(!line(&flow).is_empty() && !ends(&flow));
    // A vault whose record names a third wallet, though its sheet has the first's keys: opened
    // alone, it makes nothing whole.
    let third_ones = vec![kept("T", &share(&[1, 2]), &descriptor("0e0f1011"))];
    let (flow, _) = restored(&share(&[0]), &open_vaults(vec![both(), third_ones]));
    assert!(!line(&flow).is_empty() && !ends(&flow));

    let open = open_vaults(vec![first(), other()]);
    let (mut flow, said) = restored(&share(&[0]), &open);
    assert!(said.is_empty() && ends(&flow), "{said:?}");
    assert_eq!(slots(&flow), None);
    assert_eq!(flow.inner().pieces.keys().len(), 1);
    vaults_now(&mut flow, &vault(first()));
    assert_eq!(slots(&flow), Some(3));
    assert!(line(&flow).is_empty());
}

/// A share sheet named `name` of the 2 of 3 `DESCRIPTION`, with its keys at `which`.
fn sheet_of_ours(name: &str, which: &[usize]) -> String {
    let keys: Vec<&str> = DESCRIPTION.split('[').skip(1).collect();
    let mut s = format!("# Partial\nName: {name}\nPolicy: 2 of 3\nFormat: P2WSH\n");
    for k in which {
        let (origin, key) = keys[*k].split_once(']').expect("an origin");
        let (fp, path) = origin.split_once('/').expect("a path");
        let xpub = key.split('/').next().expect("a key");
        s.push_str(&format!("\nDerivation: m/{path}\n{fp}: {xpub}\n"));
    }
    s
}

/// Invariant: A wallet the vaults made whole stands, with the seed in its slot, when the vault that made it closes and when the person gives the same sheet again; their sheet of another wallet takes it down and its seed counts for none.
/// Regression: Closing the vault took the wallet away on Seeds; or a seed put in for the vaults' wallet was counted for the one after it.
/// Owner: app
#[test]
fn a_vaults_wallet_stands_until_the_person_gives_another_sheet() {
    let tv = TestView::device().with_key(faraday_testkit::TestSeed {
        name: "ordinary",
        words: ORDINARY,
    });
    let open = vault(vec![kept("T", &sheet_of_ours("T", &[1, 2]), DESCRIPTION)]);
    let mut cx = tv.ctx();
    cx.view.vaults = &open;
    let fp = cx
        .view
        .session
        .keys()
        .all()
        .next()
        .expect("the key")
        .fingerprint;
    let mut flow = started(&tv);
    let say = |flow: &mut State, own: Own| {
        let _ = route::<Restore>(flow, FlowMsg::Own(own), &cx);
    };
    let scan = |flow: &mut State, name: &str| {
        let text = SecretText::of(&sheet_of_ours(name, &[0]));
        say(flow, Own::Scanned(text));
    };
    let filled = |flow: &State| {
        let own = flow.inner();
        let seeds = |d: &crate::state::Described| {
            let seeds = d.marks.iter().filter(|m| **m == crate::state::Mark::Seed);
            seeds.count()
        };
        (own.described.as_ref().map(seeds), own.taken.len())
    };
    scan(&mut flow, "T");
    assert_eq!(filled(&flow), (Some(0), 0));
    say(&mut flow, Own::Took(fp));
    assert_eq!(filled(&flow), (Some(1), 1));

    vaults_now(&mut flow, &vault(Vec::new()));
    assert_eq!(filled(&flow), (Some(1), 1));
    let _ = seen(route::<Restore>(
        &mut flow,
        FlowMsg::Open(Step::Description),
        &cx,
    ));
    scan(&mut flow, "T");
    assert_eq!(filled(&flow), (Some(1), 1));
    let _ = seen(route::<Restore>(
        &mut flow,
        FlowMsg::Open(Step::Description),
        &cx,
    ));
    scan(&mut flow, "U");
    assert_eq!(filled(&flow), (None, 0));
    assert_eq!(flow.inner().pieces.keys().len(), 1);
}
