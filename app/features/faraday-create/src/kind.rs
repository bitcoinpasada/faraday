//! The kinds a wallet can be made as, and what each fixes: its keys, its path, its descriptor
//! (`main`'s `create.rs`, `NewKind` and `BackupForm`). No wording: a kind's name and line are
//! `present`'s.

use faraday_bip::keys::{MultisigScriptType, Network, ScriptType};
use faraday_bip::policy::{PolicyKey, Template, WalletPolicy, Wrapper};
use faraday_kernel::Public;
use faraday_keys::Spec;
use faraday_text::{Text, text};

/// BIP-341's unspendable internal key.
const NUMS: &str = "50929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// The most keys a multisig has.
pub const MOST_KEYS: usize = 15;
/// The fewest keys a multisig has.
pub const LEAST_KEYS: usize = 2;
/// The highest account: a hardened step is below 2^31.
pub const MOST_ACCOUNT: u32 = u32::MAX >> 1;

/// The kinds a wallet can be made as.
#[derive(Public, Copy, PartialEq, Eq, Default)]
pub enum NewKind {
    /// `wpkh`, BIP-84.
    #[default]
    NativeSegwit,
    /// `tr`, BIP-86.
    Taproot,
    /// `sh(wpkh)`, BIP-49.
    NestedSegwit,
    /// `pkh`, BIP-44.
    Legacy,
    /// `wsh(sortedmulti)`, BIP-48 type 2.
    Multi,
    /// `sh(wsh(sortedmulti))`, BIP-48 type 1.
    MultiNested,
    /// `sh(sortedmulti)`, at m/45'.
    MultiLegacy,
    /// `tr(NUMS, sortedmulti_a)`, at m/48'/0'/0'/3' (coin type 1 on a test network).
    TapMulti,
    /// MuSig2: every key signs one Taproot key together, `tr(musig(…)/<0;1>/*)` over the keys'
    /// Taproot accounts (BIP-327, 328, 390).
    MuSig,
}

/// How a single key made for the wallet is backed up: the Backup card's answer (F240), which
/// fixes what its slot's New key makes.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum BackupForm {
    /// BIP-39 words.
    Words,
    /// Codex32 shares, k of n.
    Codex32,
}

impl BackupForm {
    /// The forms, by their place in the Backup card's list.
    pub const ALL: [BackupForm; 2] = [BackupForm::Words, BackupForm::Codex32];

    /// The forms the Backup card offers: codex32 where Make codex32 shares is (`main`'s
    /// `codex32::MAKE_OFFERED`, true).
    #[must_use]
    pub fn offered() -> Vec<BackupForm> {
        BackupForm::ALL.to_vec()
    }

    /// The form at this place in [`BackupForm::ALL`], when it is one offered.
    #[must_use]
    pub fn at(index: u8) -> Option<BackupForm> {
        let form = *BackupForm::ALL.get(usize::from(index))?;
        BackupForm::offered().contains(&form).then_some(form)
    }

    /// Its place in [`BackupForm::ALL`].
    #[must_use]
    pub fn index(self) -> u8 {
        match self {
            BackupForm::Words => 0,
            BackupForm::Codex32 => 1,
        }
    }
}

/// The number a kept flow wrote for Single key, backup in shares, a kind since folded into
/// Single key with a codex32 backup (F240).
pub const OLD_SHARES_CODE: u8 = 10;

/// The kind and the Backup card's answer a kept number names: a kind's own
/// ([`NewKind::from_code`]), or [`OLD_SHARES_CODE`].
#[must_use]
pub fn from_kept_code(code: u8) -> Option<(NewKind, Option<BackupForm>)> {
    if code == OLD_SHARES_CODE {
        return Some((NewKind::NativeSegwit, Some(BackupForm::Codex32)));
    }
    NewKind::from_code(code).map(|k| (k, None))
}

impl NewKind {
    /// Every kind, by its place on the Kind card's rows: a new kind is added at the end.
    pub const ALL: [NewKind; 9] = [
        NewKind::NativeSegwit,
        NewKind::Taproot,
        NewKind::NestedSegwit,
        NewKind::Legacy,
        NewKind::Multi,
        NewKind::MultiNested,
        NewKind::MultiLegacy,
        NewKind::TapMulti,
        NewKind::MuSig,
    ];

    /// Make a new wallet's Kind rows, by place in [`NewKind::ALL`], in the order shown: who
    /// signs, Single key then Multisig, then the address types and MuSig2 behind More kinds.
    pub const ROWS: [usize; 9] = [0, 4, 1, 2, 3, 5, 6, 7, 8];

    /// How many of [`NewKind::ROWS`] show before More kinds.
    pub const FIRST_ROWS: usize = 2;

    /// The rows as shown: the first two, or with `more` every one.
    #[must_use]
    pub fn rows(more: bool) -> Vec<NewKind> {
        let shown = if more {
            &NewKind::ROWS[..]
        } else {
            &NewKind::ROWS[..NewKind::FIRST_ROWS]
        };
        shown.iter().map(|&i| NewKind::ALL[i]).collect()
    }

    /// The kind at this place in [`NewKind::ALL`].
    #[must_use]
    pub fn at(index: u8) -> Option<NewKind> {
        NewKind::ALL.get(usize::from(index)).copied()
    }

    /// Its place in [`NewKind::ALL`].
    #[must_use]
    pub fn index(self) -> u8 {
        NewKind::ALL
            .iter()
            .position(|k| *k == self)
            .map_or(0, |i| u8::try_from(i).unwrap_or(0))
    }

    /// The kind's number in a flow kept across a lock, which never changes: 8 was a kind since
    /// removed (F127) and is read as none, 10 a kind since folded into Single key
    /// ([`OLD_SHARES_CODE`]).
    #[must_use]
    pub fn code(self) -> u8 {
        match self {
            NewKind::MuSig => 9,
            k => k.index(),
        }
    }

    /// The kind a kept number names ([`NewKind::code`]).
    #[must_use]
    pub fn from_code(code: u8) -> Option<NewKind> {
        match code {
            0..=7 => NewKind::at(code),
            9 => Some(NewKind::MuSig),
            _ => None,
        }
    }

    /// The kind a wallet of this policy is, when it is one Create makes.
    #[must_use]
    pub fn of(policy: &WalletPolicy) -> Option<NewKind> {
        Some(match policy.template() {
            Template::Single { script } => match script {
                ScriptType::NativeSegwit => NewKind::NativeSegwit,
                ScriptType::Taproot => NewKind::Taproot,
                ScriptType::NestedSegwit => NewKind::NestedSegwit,
                ScriptType::Legacy => NewKind::Legacy,
            },
            Template::Multi { wrapper, .. } => match wrapper {
                Wrapper::Wsh => NewKind::Multi,
                Wrapper::ShWsh => NewKind::MultiNested,
                Wrapper::Sh => NewKind::MultiLegacy,
            },
            Template::Tree if policy.tapscript_quorum().is_some() => NewKind::TapMulti,
            Template::MuSig => NewKind::MuSig,
            _ => return None,
        })
    }

    /// Whether it has more than one key.
    #[must_use]
    pub fn multi(self) -> bool {
        matches!(
            self,
            NewKind::Multi
                | NewKind::MultiNested
                | NewKind::MultiLegacy
                | NewKind::TapMulti
                | NewKind::MuSig
        )
    }

    /// Whether every key must sign: MuSig2, n of n.
    #[must_use]
    pub fn all_sign(self) -> bool {
        self == NewKind::MuSig
    }

    /// The path a key of this kind is taken at, from its master, on `network`.
    #[must_use]
    pub fn path(self, network: Network) -> Text {
        let c = network.coin_type();
        match self {
            NewKind::NativeSegwit => text!("m/84'/{c}'/0'"),
            NewKind::Taproot => text!("m/86'/{c}'/0'"),
            NewKind::NestedSegwit => text!("m/49'/{c}'/0'"),
            NewKind::Legacy => text!("m/44'/{c}'/0'"),
            NewKind::Multi => text!("m/48'/{c}'/0'/2'"),
            NewKind::MultiNested => text!("m/48'/{c}'/0'/1'"),
            NewKind::MultiLegacy => Text::of("m/45'"),
            NewKind::TapMulti => text!("m/48'/{c}'/0'/3'"),
            NewKind::MuSig => text!("m/86'/{c}'/0'"),
        }
    }

    /// Whether the kind can take BIP-87's path, `m/87'/coin'/account'`, in place of its own: the
    /// four multisig kinds Create makes with a descriptor, whose script the descriptor says.
    #[must_use]
    pub fn has_bip87(self) -> bool {
        matches!(
            self,
            NewKind::Multi | NewKind::MultiNested | NewKind::MultiLegacy | NewKind::TapMulti
        )
    }

    /// The kind's path with `account` in place of 0: the account is BIP-44's third step,
    /// BIP-48's too, or with `bip87` and a kind that [`NewKind::has_bip87`], BIP-87's
    /// `m/87'/coin'/account'`. `m/45'` has none and stays as it is.
    #[must_use]
    pub fn path_with(self, network: Network, account: u32, bip87: bool) -> Text {
        if bip87 && self.has_bip87() {
            return text!("m/87'/{}'/{account}'", network.coin_type());
        }
        let path = self.path(network);
        let mut steps: Vec<Text> = path.split('/').map(Text::of).collect();
        if steps.len() >= 4 {
            steps[3] = text!("{account}'");
        }
        let mut out = Text::new();
        for (i, step) in steps.iter().enumerate() {
            if i > 0 {
                out.push('/');
            }
            out.push_str(step);
        }
        out
    }

    /// Whether the kind's path has an account to choose: every kind but `m/45'`.
    #[must_use]
    pub fn has_account(self) -> bool {
        self != NewKind::MultiLegacy
    }

    /// Which key text this kind is at `account` on `network`: its script's account key, or its
    /// path.
    ///
    /// # Errors
    /// The path does not parse; none of the kinds' own paths fails.
    pub fn spec(self, network: Network, account: u32) -> Result<Spec, Text> {
        Ok(match self {
            NewKind::NativeSegwit => Spec::Single(ScriptType::NativeSegwit, account),
            // A MuSig2 participant's key is its Taproot account.
            NewKind::Taproot | NewKind::MuSig => Spec::Single(ScriptType::Taproot, account),
            NewKind::NestedSegwit => Spec::Single(ScriptType::NestedSegwit, account),
            NewKind::Legacy => Spec::Single(ScriptType::Legacy, account),
            NewKind::Multi => Spec::Multisig(MultisigScriptType::NativeSegwit, account),
            NewKind::MultiNested => Spec::Multisig(MultisigScriptType::NestedSegwit, account),
            NewKind::MultiLegacy | NewKind::TapMulti => Spec::Path(
                self.path_with(network, account, false)
                    .parse()
                    .map_err(|e| text!("{e}"))?,
            ),
        })
    }

    /// The descriptor over these keys.
    #[must_use]
    pub fn descriptor(self, m: usize, keys: &[impl AsRef<str>]) -> Text {
        let mut list = Text::new();
        let mut plain = Text::new();
        for (i, k) in keys.iter().enumerate() {
            if i > 0 {
                list.push(',');
                plain.push(',');
            }
            list.push_str(&text!("{}/<0;1>/*", k.as_ref()));
            plain.push_str(k.as_ref());
        }
        let list = list.as_str();
        match self {
            NewKind::NativeSegwit => text!("wpkh({list})"),
            NewKind::Taproot => text!("tr({list})"),
            NewKind::NestedSegwit => text!("sh(wpkh({list}))"),
            NewKind::Legacy => text!("pkh({list})"),
            NewKind::Multi => text!("wsh(sortedmulti({m},{list}))"),
            NewKind::MultiNested => text!("sh(wsh(sortedmulti({m},{list})))"),
            NewKind::MultiLegacy => text!("sh(sortedmulti({m},{list}))"),
            NewKind::TapMulti => text!("tr({NUMS},sortedmulti_a({m},{list}))"),
            // BIP-390: the wallet's derivation is on the aggregate, not on each participant.
            NewKind::MuSig => text!("tr(musig({})/<0;1>/*)", plain.as_str()),
        }
    }
}

/// The account a wallet's keys are at: the third step of its first key's path, BIP-44's and
/// BIP-48's account; 0 for a key with no such step.
#[must_use]
pub fn account_of(policy: &WalletPolicy) -> u32 {
    use faraday_bip::bitcoin::bip32::ChildNumber;
    policy
        .keys()
        .first()
        .and_then(PolicyKey::path)
        .and_then(|p| p.into_iter().nth(2).copied())
        .map_or(0, |c| match c {
            ChildNumber::Hardened { index } | ChildNumber::Normal { index } => index,
        })
}

/// Whether a wallet's own keys are at BIP-87's path (purpose 87).
#[must_use]
pub fn bip87_of(policy: &WalletPolicy) -> bool {
    policy.keys().first().is_some_and(bip87_key)
}

/// Whether one key's own origin path is at BIP-87's purpose (87').
#[must_use]
pub fn bip87_key(key: &PolicyKey) -> bool {
    use faraday_bip::bitcoin::bip32::ChildNumber;
    key.path().and_then(|p| p.into_iter().next().copied())
        == Some(ChildNumber::Hardened { index: 87 })
}

/// A wallet's quorum, `m` of `n`: the threshold of a multisig, every key of a MuSig2 wallet,
/// one of one for a single key (`main`'s `Session::quorum`).
#[must_use]
pub fn quorum_of(policy: &WalletPolicy) -> (usize, usize) {
    let n = policy.keys().len();
    match policy.template() {
        Template::Multi { threshold, .. } => (threshold, n),
        Template::Single { .. } => (1, 1),
        Template::MuSig => (n, n),
        _ => policy.tapscript_quorum().unwrap_or((1, n)),
    }
}
