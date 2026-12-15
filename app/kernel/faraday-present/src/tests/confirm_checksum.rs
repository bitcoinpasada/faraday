//! The wallet confirmation sheet's checksum row (`docs/WALLETS.md` §3.5), read from two setup
//! files of one wallet in their makers' formats: Sparrow's descriptor file, one descriptor with its
//! checksum (the form of Sparrow's own test file `descriptor-multipath.txt`), and Coldcard's
//! multisig setup file, which carries none. Both hold the public keys of Practice's 2-of-3 savings
//! sample (`core/faraday-samples`), whose seeds are public test seeds; no one's wallet.

use faraday_app_test::TestView;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{Confirm, WalletSource};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_strings::EN;
use faraday_text::Text;

use crate::confirm::{WalletConfirm, dialog, given_checksum};

/// Sparrow's descriptor file of the savings sample: one line, the descriptor and its checksum.
const SPARROW: &str = "wsh(sortedmulti(2,[9a6a2580/48h/1h/0h/2h]tpubDFZk17LmJpm9HZWfxoggu7yC1KeUm26JA2gCHnCXdo9oVPnpGZb9ErVXmiRiDMBgTiQ9oNdC3TDE4PvVy7eMvubhZqkcrPyCkiZvzWBVqrr/<0;1>/*,[5d388376/48h/1h/0h/2h]tpubDFcsPThm5auRC835VVQsJ4U3cwqobwd2NUsMBHh7ngRtyRVFtKcWrWMUK5jQ6nFmUVfC5aLckrGaPSkRkxDYZL2Qxf3weKxbYb4uSvdc5fb/<0;1>/*,[cf2e083d/48h/1h/0h/2h]tpubDFUzvqxLm1V5MSw6HUgSCEWVUVfzFUtPD9hbnCg1uWKdUX9PqYpBqLvcBgDCWfDWZKUMQeczGQyccANPFYyK9nhTcszQGCZrKXDzVacHUzh/<0;1>/*))#6kjg6089
";

/// The checksum Sparrow's file gives.
const SPARROW_CHECKSUM: &str = "6kjg6089";

/// Coldcard's multisig setup file of the same wallet: its comment head, name, quorum, path,
/// script form and one `fingerprint: key` line a cosigner.
const COLDCARD: &str = "# Coldcard Multisig setup file (created on 9A6A2580)
#
Name: savings
Policy: 2 of 3
Derivation: m/48'/1'/0'/2'
Format: P2WSH

9A6A2580: tpubDFZk17LmJpm9HZWfxoggu7yC1KeUm26JA2gCHnCXdo9oVPnpGZb9ErVXmiRiDMBgTiQ9oNdC3TDE4PvVy7eMvubhZqkcrPyCkiZvzWBVqrr
5D388376: tpubDFcsPThm5auRC835VVQsJ4U3cwqobwd2NUsMBHh7ngRtyRVFtKcWrWMUK5jQ6nFmUVfC5aLckrGaPSkRkxDYZL2Qxf3weKxbYb4uSvdc5fb
CF2E083D: tpubDFUzvqxLm1V5MSw6HUgSCEWVUVfzFUtPD9hbnCg1uWKdUX9PqYpBqLvcBgDCWfDWZKUMQeczGQyccANPFYyK9nhTcszQGCZrKXDzVacHUzh
";

/// The sheet of `policy`, read from `text`, as a flow or Files makes it: the wallet held back,
/// the checksum the text gave passed in.
fn sheet(view: &TestView, policy: WalletPolicy, text: &str) -> WalletConfirm {
    let cx = view.ctx();
    let confirm = Confirm {
        policy,
        name: None,
        source: WalletSource::Named(Text::of("setup.txt")),
    };
    WalletConfirm::of(&cx, confirm).with_given(given_checksum(text))
}

/// The sheet's rows as drawn: each key's headline, then each fact as its label and value.
fn drawn(view: &TestView, sheet: &WalletConfirm) -> Vec<String> {
    view.showing(|_, show| {
        let d = dialog(sheet, show.strings(), Offered::Yes(()), ());
        let mut out = Vec::new();
        for block in d.sheet.body.0 {
            match block {
                Block::Rows(rows) => {
                    out.extend(rows.iter().map(|r| r.headline.as_str().to_owned()))
                }
                Block::Fact { label, value, .. } => {
                    out.push(format!("{}: {}", label.as_str(), value.as_str()))
                }
                _ => {}
            }
        }
        out
    })
}

/// The third key's row as the sheet heads it, before its fingerprint and path.
fn third_key() -> Text {
    Text::fill(EN.mscheck_key, &["3"])
}

/// The checksum row as [`drawn`] reads it: its label, then `checksum` in `template`.
fn checksum_row(template: &str, checksum: &str) -> String {
    format!(
        "{}: {}",
        EN.mscheck_checksum,
        Text::fill(template, &[checksum]).as_str()
    )
}

/// Invariant: A wallet read from Sparrow's descriptor file, which gives its checksum, comes in on a confirmation sheet whose checksum row is that checksum, as given, with "holds".
/// Regression: The sheet shows the parsed wallet's own checksum labelled "worked out here, none given" even where the setup gave one that held.
/// Owner: app
#[test]
fn a_sparrow_descriptor_file_shows_its_own_checksum_as_holding() {
    let view = TestView::device();
    let policy =
        WalletPolicy::parse_any(view.ctx().compute, SPARROW.trim()).expect("Sparrow's file");
    let own = Text::of(policy.checksum());
    let sheet = sheet(&view, policy, SPARROW);
    let shown = drawn(&view, &sheet);
    assert!(
        shown.iter().any(|l| l.starts_with(third_key().as_str())),
        "{shown:?}"
    );
    assert!(
        shown.contains(&checksum_row(EN.mscheck_checksum_holds, SPARROW_CHECKSUM)),
        "{shown:?}"
    );
    for c in [SPARROW_CHECKSUM, own.as_str()] {
        assert!(
            !shown.contains(&checksum_row(EN.mscheck_checksum_worked_out, c)),
            "{shown:?}"
        );
    }
}

/// Invariant: A wallet read from Coldcard's multisig setup file, which carries no checksum, comes in on a confirmation sheet whose checksum row is the wallet's own, labelled "worked out here, none given", never "holds".
/// Regression: The file's `#` comment head, or its last key, is taken for a checksum the setup gave, and the sheet says it holds.
/// Owner: app
#[test]
fn a_coldcard_setup_file_shows_the_checksum_worked_out_here() {
    let view = TestView::device();
    let policy =
        faraday_bip::multisig_config::parse(view.ctx().compute, COLDCARD).expect("Coldcard's file");
    let own = Text::of(policy.checksum());
    assert_eq!(given_checksum(COLDCARD), None);
    let sheet = sheet(&view, policy, COLDCARD);
    let shown = drawn(&view, &sheet);
    assert!(
        shown.iter().any(|l| l.starts_with(third_key().as_str())),
        "{shown:?}"
    );
    assert!(
        shown.contains(&checksum_row(EN.mscheck_checksum_worked_out, own.as_str())),
        "{shown:?}"
    );
    assert!(
        !shown.contains(&checksum_row(EN.mscheck_checksum_holds, own.as_str())),
        "{shown:?}"
    );
}
