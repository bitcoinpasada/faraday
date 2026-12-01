//! What kind of wallet a spend is from, which decides its steps (`main`'s `wallet::Kind`, `step`
//! and `Kind::steps`), and how many signatures it needs.

use faraday_bip::keys::ScriptType;
use faraday_bip::policy::{Template, WalletPolicy, Wrapper};
use faraday_kernel::Public;

/// The flow's steps, in the order they may appear. `main`'s `wallet::step` numbers.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// Which wallet the transaction spends from.
    Wallet,
    /// The wallet's first addresses, to compare with the online wallet.
    Check,
    /// The transaction in sentences, with its checks.
    Transaction,
    /// The transaction id, before anyone signs.
    Txid,
    /// Which keys sign here and which elsewhere.
    Signers,
    /// Signing with the keys held here.
    Sign,
    /// Signatures arriving from other devices.
    Collect,
    /// The signed PSBT and the finished transaction.
    Finish,
    /// Which way a wallet with several paths is spent.
    Path,
    /// MuSig2's first round: everyone's nonces.
    Nonces,
}

impl Step {
    /// Every step, in the order of `main`'s numbers.
    pub const ALL: [Step; 10] = [
        Step::Wallet,
        Step::Check,
        Step::Transaction,
        Step::Txid,
        Step::Signers,
        Step::Sign,
        Step::Collect,
        Step::Finish,
        Step::Path,
        Step::Nonces,
    ];

    /// The step's place in `main`'s numbering (and in `Done`).
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Step::Wallet => 0,
            Step::Check => 1,
            Step::Transaction => 2,
            Step::Txid => 3,
            Step::Signers => 4,
            Step::Sign => 5,
            Step::Collect => 6,
            Step::Finish => 7,
            Step::Path => 8,
            Step::Nonces => 9,
        }
    }
}

/// What kind of wallet a policy describes, which decides the steps of its flows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// One key: `pkh`, `sh(wpkh)`, `wpkh` or `tr` key path.
    Single(ScriptType),
    /// `multi` or `sortedmulti`, in `sh`, `wsh` or `sh(wsh)`.
    Multi(Wrapper),
    /// `tr` with an unspendable key and one `multi_a` or `sortedmulti_a` leaf.
    TapMulti,
    /// A `wsh` or `sh(wsh)` miniscript: spending paths with conditions.
    Miniscript,
    /// A `tr` with a key path and a tree of leaves.
    Tree,
    /// MuSig2: one aggregate key, every participant signs in two rounds.
    MuSig,
    /// Silent payments (BIP-352): nothing to spend from yet.
    Silent,
    /// Anything else this build reads but has no flow for.
    Other,
}

impl Kind {
    /// The kind a policy describes.
    #[must_use]
    pub fn of(policy: &WalletPolicy) -> Kind {
        if policy.silent().is_some() {
            return Kind::Silent;
        }
        if policy.tapscript_quorum().is_some() {
            return Kind::TapMulti;
        }
        match policy.template() {
            Template::Single { script } => Kind::Single(script),
            Template::Multi { wrapper, .. } => Kind::Multi(wrapper),
            Template::Miniscript { .. } => Kind::Miniscript,
            Template::Tree => Kind::Tree,
            Template::MuSig => Kind::MuSig,
            _ => Kind::Other,
        }
    }

    /// Whether more than one key can take part.
    #[must_use]
    pub fn has_cosigners(self) -> bool {
        !matches!(self, Kind::Single(_) | Kind::Silent | Kind::Other)
    }

    /// The steps of a spend from a wallet of this kind: Wallet, Transaction, Check, Signers,
    /// Sign, Signatures for this transaction, Finish, with Path and Nonces where the kind needs
    /// them. The transaction's id is a row of the Transaction card's table, not a step of its
    /// own.
    #[must_use]
    pub fn steps(self) -> Vec<Step> {
        let mut v = vec![Step::Wallet];
        if matches!(self, Kind::Miniscript | Kind::Tree) {
            v.push(Step::Path);
        }
        v.push(Step::Transaction);
        v.push(Step::Check);
        if self.has_cosigners() {
            v.push(Step::Signers);
        }
        if self == Kind::MuSig {
            v.push(Step::Nonces);
        }
        v.push(Step::Sign);
        if self.has_cosigners() {
            v.push(Step::Collect);
        }
        v.push(Step::Finish);
        v
    }
}

/// How many signatures a spend from `policy` needs (`main`'s `needed`, the quorum's `m`): the
/// stated quorum where the script has one, every participant of a MuSig2 wallet, one otherwise.
#[must_use]
pub fn needed(policy: &WalletPolicy) -> usize {
    if let Some((m, _)) = policy
        .quorum()
        .or_else(|| policy.tapscript_quorum())
        .or_else(|| policy.leaf_quorum())
    {
        return m;
    }
    match policy.template() {
        Template::MuSig => policy.keys().len().max(1),
        _ => 1,
    }
}

/// Whether a pass over this transaction may open a MuSig2 round, which draws secret nonces: any
/// such input is one, since what the pass does with it is decided only as it signs (`main`'s
/// `spend_opens_round`).
#[must_use]
pub fn opens_round(inspection: &faraday_psbt::Inspection) -> bool {
    inspection.inputs.iter().any(|i| i.musig.is_some())
}
