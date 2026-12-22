//! The names a vault's file carries for other KeePass apps (`docs/VAULT.md` §7): a group for each
//! kind of item, and a title for each item that has no name of its own.

#![expect(
    clippy::disallowed_methods,
    reason = "test: records of test secrets are made to be put into a vault, and its file is read back"
)]

use faraday_app_test::{TestView, seen};
use faraday_kernel::vaults::{Change, Put};
use faraday_kernel::{AnyChange, ChangeId, route};
use faraday_keys::{Part, Reveal};
use faraday_strings::EN;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use super::plan_seals::lock;
use super::{opened_of, start};
use crate::{Msg, Vaults};

/// Invariant: a vault the app seals names the group of each kind of item, and titles a key, a note, a passphrase and a codex32 share that have no name of their own, in the file itself, where any KeePass app reads them.
/// Regression: the vault owner's store was made with no names, so every group and every such item of a saved vault showed blank in KeePass.
/// Owner: app
#[test]
fn a_sealed_vaults_groups_and_items_are_named_in_its_file() {
    let view = TestView::device()
        .with_selftest_passed()
        .with_seeded()
        .with_key(faraday_testkit::test_seeds()[0]);
    let cx = view.ctx();
    let fp = cx.view.session.keys().info(0).expect("a key").fingerprint;
    let key = cx
        .view
        .session
        .keys()
        .key_record(
            cx.compute,
            0,
            None,
            false,
            &[],
            Reveal::VaultEntry(Part::Words),
        )
        .expect("the key's record")
        .release();
    let words = key.field(field::KEY).expect("its words");
    let policy = faraday_testkit::kits()[0].descriptor.clone();
    let records = [
        Record::new(kind::KEY).with(field::KEY, words),
        Record::new(kind::WALLET)
            .with(field::WALLET, policy.as_bytes())
            .with(field::WALLET_NAME, b"Savings"),
        Record::new(kind::NOTE).with(field::NOTE, b"in the drawer"),
        Record::new(kind::PASSPHRASE)
            .with(field::PASSPHRASE_KEY, &fp.0)
            .with(field::PASSPHRASE, b"hidden"),
        Record::new(kind::CODEX32_SHARE)
            .with(
                field::CODEX32_STRING,
                b"ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
            )
            .with(field::CODEX32_KEY, &fp.0),
    ];
    let mut state = start(&view);
    let opened = Box::new(opened_of("a.kdbx", 1, 1));
    let _ = seen(route::<Vaults>(&mut state, Msg::Opened(opened), &cx));
    let vault = Some(state.open.each()[0].id);
    for (n, record) in (10..).zip(records) {
        let put = AnyChange::Vaults(Change::Put(Put {
            vault,
            record,
            also: false,
        }));
        let id = ChangeId { generation: 0, n };
        let _ = seen(route::<Vaults>(&mut state, Msg::Given(id, put), &cx));
    }
    let [(_, _, file)] = &lock(&mut state, &cx)[..] else {
        unreachable!("one vault sealed");
    };

    let read = faraday_vault::file::open(cx.compute, file, "abc").expect("opens");
    let named: Vec<(String, String)> = read
        .document()
        .root()
        .groups()
        .flat_map(|g| {
            g.entries().map(|e| {
                let title = e.field("Title").map_or("", |t| t.value());
                (g.name().to_owned(), title.to_owned())
            })
        })
        .collect();
    let of = |group: &str, title: &str| (group.to_owned(), title.to_owned());
    let hex = faraday_keys::fp_text(fp);
    let titled = |title: &str, hole: &str| title.replace(hole, &hex);
    assert_eq!(
        named,
        [
            of(
                EN.vault_group_keys,
                &titled(EN.vault_title_key, "{fingerprint}")
            ),
            of(EN.vault_group_wallets, "Savings"),
            of(EN.vault_group_notes, EN.vault_title_note),
            of(
                EN.vault_group_passphrases,
                &titled(EN.vault_title_passphrase, "{for}")
            ),
            of(
                EN.vault_group_shares,
                &titled(EN.vault_title_share, "{for}")
            ),
        ]
    );
}
