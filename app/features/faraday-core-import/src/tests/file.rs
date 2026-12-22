//! What a wallet file is taken for: which descriptors go to Wallets, and what of a damaged file
//! does not.

use faraday_app_test::test_compute;
use faraday_core_wallet::{Failure, Fault, OutputType, Wallet};
use faraday_text::Text;

use super::*;
use crate::pairs::{Kind, active_pairs};
use crate::result::{MAX_LINES, failed_lines};

/// The wallet `bytes` reads as, no passphrase given.
fn wallet(bytes: &[u8]) -> Wallet {
    let name = Text::of("plain-wallet.dat");
    match faraday_core_wallet::read_file(
        test_compute(),
        &name,
        bytes,
        &[] as &[Text],
        Network::Regtest,
        None,
    ) {
        Ok(w) => w,
        Err(why) => panic!("{}", why.message().as_str()),
    }
}

/// The plain wallet with the first letter of every descriptor's checksum changed.
fn damaged() -> Vec<u8> {
    let mut bytes = PLAIN.to_vec();
    for at in 4..bytes.len() {
        if &bytes[at - 4..at] == b"/*)#" {
            bytes[at] = if bytes[at] == b'q' { b'p' } else { b'q' };
        }
    }
    bytes
}

/// Invariant: Each output type Bitcoin Core marks active is one pair, from the oldest type to Taproot: its active receive descriptor, then the active change one of the same type; a descriptor not marked active is in none.
/// Regression: A receive descriptor is paired with another type's change, or an inactive descriptor is taken as the wallet's.
/// Owner: app
#[test]
fn the_pairs_are_the_active_descriptors_of_one_type() {
    let mut w = wallet(PLAIN);
    let listed = |w: &Wallet, internal, t| {
        let a = w
            .active
            .iter()
            .find(|a| a.internal == internal && a.output_type == t);
        a.and_then(|a| w.descriptor(&a.id))
            .map(|d| d.listed.clone())
    };
    let types = [
        (Kind::Legacy, OutputType::Legacy),
        (Kind::P2shSegwit, OutputType::P2shSegwit),
        (Kind::Segwit, OutputType::Bech32),
        (Kind::Taproot, OutputType::Bech32m),
    ];
    w.active.reverse();
    let pairs = active_pairs(&w);
    assert_eq!(pairs.len(), types.len());
    for (pair, (kind, t)) in pairs.iter().zip(types) {
        assert_eq!(pair.kind, kind);
        let halves = [false, true].map(|internal| listed(&w, internal, t).unwrap());
        assert_ne!(halves[0].as_str(), halves[1].as_str());
        assert_eq!(pair.texts.len(), 2);
        for (sent, half) in pair.texts.iter().zip(&halves) {
            assert_eq!(bare(sent), bare(half));
        }
    }

    // No longer active: the receive one takes its pair with it, the change one leaves it alone.
    w.active
        .retain(|a| a.output_type != OutputType::Legacy || a.internal);
    w.active
        .retain(|a| a.output_type != OutputType::Bech32m || !a.internal);
    let left: Vec<_> = active_pairs(&w)
        .iter()
        .map(|p| (p.kind, p.texts.len()))
        .collect();
    assert_eq!(
        left,
        [(Kind::P2shSegwit, 2), (Kind::Segwit, 2), (Kind::Taproot, 1)]
    );
}

fn bare(text: &Text) -> &str {
    text.as_str().split('#').next().unwrap()
}

/// Invariant: Take adds the pair pressed and no other, and the wallet's change addresses are the file's own, not its receive ones.
/// Regression: Every row sent the first pair, or the wallet's change was derived on the receive branch.
/// Owner: app
#[test]
fn take_sends_the_pair_pressed() {
    let view = view();
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    read(&mut state, &cx, PLAIN);
    let c = test_compute();
    let mut scripts = Vec::new();
    for i in 0..active_pairs(state.inner().wallet().unwrap()).len() {
        let receive = active_pairs(state.inner().wallet().unwrap())[i].texts[0].clone();
        let mut fx = press(&mut state, &cx, Press::Take(i));
        let (any, reply) = changed(fx.changes.pop().unwrap());
        let AnyChange::Session(session::Change::AddWallet(add)) = any else {
            panic!("a wallet added");
        };
        let own = faraday_intake::wallet::read_wallet(c, &receive);
        let own = own.unwrap_or_else(|_| panic!("a descriptor"));
        let at = |change| add.policy.script_at(c, change, 3).unwrap().to_hex_string();
        assert_eq!(
            at(false),
            own.script_at(c, false, 3).unwrap().to_hex_string()
        );
        scripts.push([at(false), at(true)]);
        let id = WalletId::minted(7);
        let done = Done::Session(session::Done::AddWallet(Ok(id)));
        let _ = send(&mut state, &cx, reply(done).0);
    }
    // The fourth address of each half of the first pair, worked out from the file's key apart
    // from Faraday.
    let pkh = |hash| format!("76a914{hash}88ac");
    assert_eq!(
        scripts[0],
        [
            pkh("376d80648b342299afc84fbf30750783b89f08e7"),
            pkh("f2ebac20614c4795271b67b0f2cdbaf85ee52332"),
        ]
    );
}

/// Invariant: A wallet is named from its file: the ending and Core's "-wallet" off, the words apart and each begun in capitals; a file named "wallet" alone keeps that word.
/// Regression: A wallet comes in with no name, or named by the file's ending.
/// Owner: app
#[test]
fn the_wallet_is_named_from_its_file() {
    for (file_name, named) in [
        ("my-old_savings-wallet.dat", "My Old Savings"),
        ("wallet.dat", "Wallet"),
        ("cold.2024.dat", "Cold.2024"),
        ("spend", "Spend"),
    ] {
        let view = TestView::device().with_inbox_file(file_name, FileKind::CoreWallet);
        let cx = ctx(&view);
        let mut state = chosen(&cx);
        read(&mut state, &cx, PLAIN);
        let mut fx = press(&mut state, &cx, Press::Take(0));
        let (any, _) = changed(fx.changes.pop().unwrap());
        let AnyChange::Session(session::Change::AddWallet(add)) = any else {
            panic!("a wallet added");
        };
        assert_eq!(add.name.unwrap().as_str(), named, "{file_name}");
    }
}

/// Invariant: A file with a damaged descriptor is shown as not whole with the record that failed; nothing of it is offered to Wallets, and a press to take it is refused by that record.
/// Regression: The descriptors that still read were offered, so a wallet came in from a damaged file with one of its halves wrong or missing.
/// Owner: app
#[test]
fn nothing_of_a_damaged_file_goes_to_wallets() {
    let view = view();
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    read(&mut state, &cx, &damaged());
    assert_eq!(state.inner().verdict(), Some(Verdict::NotWhole));
    let rows = drawn(&state, &view);
    assert!(!rows.iter().any(|(_, p, _)| matches!(p, Press::Take(_))));
    let failed = state.inner().wallet().unwrap().failures[0].record.clone();
    match refused(&state, &cx, Press::Take(0)) {
        Some(FlowRefusal::Own(Refusal::NotWhole(WhyNotWhole::Record(record, _)))) => {
            assert_eq!(record.as_str(), failed.as_str());
        }
        _ => panic!("refused by the record that failed"),
    }
    let line = refused_line(&mut state, &cx, Press::Take(0));
    let shown = lost(&state, &view);
    assert!(shown.contains(&line.unwrap()), "{shown:?}");
}

/// Invariant: The failed records are listed up to a dozen, then one line says how many more there are, those the reader counted without keeping included.
/// Regression: The records past the list are dropped with nothing said, so a file with hundreds of failures looks like one with twelve.
/// Owner: app
#[test]
fn failures_past_the_list_are_counted() {
    let mut w = wallet(PLAIN);
    let fail = |n: usize| -> Vec<Failure> {
        (0..n)
            .map(|_| Failure {
                record: Text::of("key"),
                fault: Fault::Layout,
            })
            .collect()
    };
    w.failures = fail(MAX_LINES);
    assert_eq!(failed_lines(&EN, &w).len(), MAX_LINES);
    w.failures = fail(MAX_LINES + 2);
    w.failures_more = 30;
    let lines = failed_lines(&EN, &w);
    assert_eq!(lines.len(), MAX_LINES + 1);
    assert!(lines[MAX_LINES].as_str().contains("32"));
}

/// Invariant: A wallet file with a journal of its name beside it in Files is refused, since the file alone is not the whole wallet.
/// Regression: The files beside it were not told to the reader, so a wallet copied while Core was writing it read as whole.
/// Owner: app
#[test]
fn a_file_with_its_journal_beside_it_is_refused() {
    let view = view().with_inbox_file("plain-wallet.dat-journal", FileKind::Other);
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    read(&mut state, &cx, PLAIN);
    assert_eq!(state.inner().at(), Step::File);
    assert!(state.inner().wallet().is_none() && state.inner().refusal().is_some());
}

/// Invariant: Only the wallet files of Files are listed, and a file of another kind sent from elsewhere is refused.
/// Regression: Every file of Files was offered as a wallet to read, a key's or a vault's among them.
/// Owner: app
#[test]
fn only_wallet_files_are_listed_and_chosen() {
    let view = view().with_inbox_file("spend.psbt", FileKind::Psbt);
    let cx = ctx(&view);
    let mut state = started(&cx);
    let files: Vec<_> = drawn(&state, &view)
        .into_iter()
        .filter_map(|(_, p, _)| match p {
            Press::File(id) => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(files, [file()]);
    let psbt = cx.view.session.inbox()[1].id;
    assert!(refused_line(&mut state, &cx, Press::File(psbt)).is_some());
    assert!(!state.inner().file_chosen());
}

/// Invariant: A file read again that is refused takes the Result of the read before it away.
/// Regression: The File card said the file could not be read while the Result still offered its wallet.
/// Owner: app
#[test]
fn a_refused_read_takes_the_result_before_it_away() {
    let view = view();
    let cx = ctx(&view);
    let mut state = chosen(&cx);
    read(&mut state, &cx, PLAIN);
    let _ = send(&mut state, &cx, FlowMsg::Back);
    read(&mut state, &cx, b"no longer a database");
    assert_eq!(state.inner().at(), Step::File);
    let _ = send(&mut state, &cx, FlowMsg::Open(Step::Result));
    assert_eq!(state.inner().at(), Step::File);
}
