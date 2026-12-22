//! The backup model test: Back up, the wallet's backup flow, the vault owner and the session driven
//! together in orders of ordinary steps, and what they say held against what the vaults and the
//! sticks hold, read by the test itself.

mod look;
mod machine;
mod read;
mod root;

use faraday_backup::board::{BoardPress, Ready};
use faraday_backup::{Msg as BackMsg, Own};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::KeyInput;
use faraday_kernel::{FlowMsg, WalletId};
use faraday_plan::Item;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_wallets_area::Msg as AreaMsg;

use machine::Machine;
use root::Do;

fn back(own: Own) -> AreaMsg {
    AreaMsg::Backup(FlowMsg::Own(own))
}

/// Invariant: A key made here, planned on paper and in a vault, saved, locked and written is on the stick, and the test's own reader finds it there.
/// Regression: The model drove no step of a backup to its end, so a rule it held was never asked.
/// Owner: app
#[test]
fn a_backup_goes_from_its_plan_to_its_stick() {
    let home = faraday_testkit::empty_vault("Home", 0x31).expect("a vault");
    let mut m = Machine::start(&[("home.kdbx", home)], &["one", "two"]);
    let kit = faraday_testkit::kits()
        .into_iter()
        .find(|k| k.name == "Spending")
        .expect("a kit");
    let seed = faraday_testkit::test_seeds()[0];
    m.act(Do::AddKey(KeyInput::Words(SecretText::of(seed.words)), None));
    let key = m.look().keys[0].0;
    m.act(Do::Hold(key));
    let policy = WalletPolicy::parse_any(faraday_app_test::test_compute(), &kit.descriptor);
    m.act(Do::AddWallet(Box::new(policy.expect("a wallet")), Text::of("W")));
    let t = std::time::Instant::now();
    m.unlock("home.kdbx");
    println!("unlock {:?}", t.elapsed());
    let look = m.look();
    println!(
        "keys {:?} wallets {:?} open {} {}",
        look.keys, look.wallets, look.open.len(), kit.name
    );
    println!("told {:?}", root::take_told());
    let wallet: WalletId = look.wallets[0].0;
    m.area(back(Own::Begin {
        wallet,
        from: faraday_backup::From::Wallet,
    }));
    m.area(back(Own::Board(BoardPress::Plan(Ready::PaperAndVault))));
    m.area(back(Own::Checklist));
    let show = |m: &mut Machine, at: &str| {
        let l = m.look();
        println!(
            "{at}: rows {:?} open {:?} keys {:?} vaults {:?} told {:?} flow {:?}",
            l.said.rows,
            l.said.open,
            l.keys,
            l.open.iter().map(|o| &o.holds).collect::<Vec<_>>(),
            root::take_told(),
            l.flow.map(|f| (f.step, f.sticks, f.held, f.lacks))
        );
    };
    show(&mut m, "checklist");
    for _ in 0..12 {
        let l = m.look();
        let Some(&(item, _)) = l.said.rows.iter().find(|r| !r.1) else {
            break;
        };
        m.area(back(Own::Open(item)));
        match item {
            Item::Copy(i) => m.area(back(Own::Copied { seed: i })),
            _ => m.area(AreaMsg::Backup(BackMsg::Forward)),
        }
        let t = std::time::Instant::now();
        if !m.ended() {
            show(&mut m, &format!("{item:?}"));
        }
        if m.ended() {
            println!("locked");
            m.next_process();
            println!("process {:?}", t.elapsed());
            show(&mut m, "after");
            m.area(AreaMsg::Show(faraday_wallets_area::Page::BackupFlow));
            m.stick(0, true);
            show(&mut m, "stick in");
            m.area(AreaMsg::BackupFlow(FlowMsg::Forward));
            show(&mut m, "stick taken");
            m.stick(0, false);
            m.stick(1, true);
            m.area(AreaMsg::BackupFlow(FlowMsg::Forward));
            show(&mut m, "stick two");
            m.stick(1, false);
            m.area(AreaMsg::BackupFlow(FlowMsg::Forward));
            show(&mut m, "stick end");
            break;
        }
    }
    let held = |words: &str| {
        let files = m.sticks.iter().flat_map(|s| s.1.values());
        let mut vaults = files.filter_map(|b| read::file(b));
        vaults.any(|(_, holds)| {
            let is = |k: &read::Kept| matches!(k, read::Kept::Key { words: Some(w), .. } if w == words);
            holds.iter().any(is)
        })
    };
    assert!(held(seed.words));
}
