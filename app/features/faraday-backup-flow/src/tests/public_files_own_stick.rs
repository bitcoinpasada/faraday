//! Which stick carries a wallet's public files (`main`'s `public_stick_at` and `public_clash`):
//! the plan Back up hands over at Lock and write never puts them beside a secret file.

use faraday_app_test::test_compute;
use faraday_bip::policy::WalletId;
use faraday_plan::{Answers, At, Seed, Shape, Spot, Tag, What};
use faraday_text::Text;

use crate::handed::Handed;
use crate::kind::Kind;
use crate::plan::{PublicOn, Target};
use crate::{BackupFlow, Marked};

fn t(s: &str) -> Text {
    Text::of(s)
}

/// A single-key wallet whose plan keeps the wallet's description and the files in `files` on the
/// stick of files, handed over at Lock and write.
pub(super) fn handed(files: Vec<(What, Tag)>) -> Handed {
    let shape = Shape {
        m: 1,
        paths: Vec::new(),
        keys: 1,
        splits: false,
        seeds: vec![Seed {
            name: t("b2e35a7d"),
            here: true,
            shares: false,
            passphrase: true,
            electrum: false,
        }],
        vaults: 0,
        seed_alone_fails: false,
        text_files: false,
        silent: false,
        said: false,
    };
    let mut answers = Answers::defaults(&shape);
    let mut holds = vec![(What::Wallet, Tag::Public)];
    holds.extend(files);
    answers.map = Some(vec![Spot {
        at: At::Files,
        holds,
    }]);
    Handed {
        shape,
        answers,
        checksum: t("qwer1234"),
        id: WalletId::from_hex(&"ab".repeat(32)).expect("hex"),
        same: t(&"ab".repeat(16)),
        name: t("Savings"),
        held: Vec::new(),
        base: Vec::new(),
        shares: Vec::new(),
        opens: Vec::new(),
        public: Vec::new(),
        seed_files: Vec::new(),
        stick_files: Vec::new(),
        marks: Marked::default(),
    }
}

/// The stick the flow writes the public files to.
fn public_target(f: &BackupFlow) -> Option<Target> {
    f.public_slot()
        .and_then(|k| f.slots.get(k))
        .map(|s| s.target)
}

/// Invariant: Where the plan keeps a secret file (a passphrase's file) on the stick of files with the wallet's description, the public files go on a stick of their own and the stick of files is still written; with only the description there, the stick of files carries them.
/// Regression: Only a seed's words file kept the public files off the stick of files, so a passphrase's file went to the online computer with the public files, or Lock and write was accepted for a plan its Write then refused after the lock.
/// Owner: app
#[test]
fn a_secret_on_the_stick_of_files_sends_the_public_files_to_their_own_stick() {
    let c = test_compute();
    let mut f = BackupFlow::new(Kind::Wallet);
    assert!(f.take_wallet(handed(vec![(What::PassphraseFile(0), Tag::Secret)]), c));
    assert!(f.plan.public_on == PublicOn::Own);
    assert_eq!(public_target(&f), Some(Target::Public));
    assert!(
        f.slots.iter().any(|s| s.target == Target::Files),
        "the stick of files is still written"
    );
    // With no secret file there, the stick of files carries the public files.
    let mut g = BackupFlow::new(Kind::Wallet);
    assert!(g.take_wallet(handed(Vec::new()), c));
    assert!(g.plan.public_on == PublicOn::Files);
    assert_eq!(public_target(&g), Some(Target::Files));
}
