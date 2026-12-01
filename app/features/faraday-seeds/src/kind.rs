//! The kinds of wallet the seeds make: `main`'s `create::NewKind`, the part the typed seeds need
//! (its paths, its descriptors, how many keys it takes and whether every key signs).

use faraday_bip::keys::Network;
use faraday_kernel::Public;
use faraday_text::Text;

/// BIP-341's NUMS point, the internal key of a Taproot multisig no key of which can spend alone.
const NUMS: &str = "0250929b74c1a04954b78b4b6035e97a5e078a5a0f28ec96d547bfee9ace803ac0";

/// The kinds a wallet of one key can be.
pub const SINGLE: [NewKind; 4] = [
    NewKind::NativeSegwit,
    NewKind::Taproot,
    NewKind::NestedSegwit,
    NewKind::Legacy,
];

/// The kinds a wallet of several keys can be.
pub const MULTI: [NewKind; 4] = [
    NewKind::Multi,
    NewKind::MultiNested,
    NewKind::MultiLegacy,
    NewKind::TapMulti,
];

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
    /// `tr(NUMS, sortedmulti_a)`, at m/48'/coin'/0'/3'.
    TapMulti,
    /// MuSig2: every key signs one Taproot key together (BIP-327, 328, 390).
    MuSig,
}

impl NewKind {
    /// Whether it has more than one key.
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
    pub fn all_sign(self) -> bool {
        self == NewKind::MuSig
    }

    /// The most keys a wallet of this kind has.
    pub fn max_keys(self) -> usize {
        15
    }

    /// The path a key of this kind is taken at, from its master, on `network`.
    pub fn path(self, network: Network) -> Text {
        let c = network.coin_type();
        Text::of(&match self {
            NewKind::NativeSegwit => format!("m/84'/{c}'/0'"),
            NewKind::Taproot | NewKind::MuSig => format!("m/86'/{c}'/0'"),
            NewKind::NestedSegwit => format!("m/49'/{c}'/0'"),
            NewKind::Legacy => format!("m/44'/{c}'/0'"),
            NewKind::Multi => format!("m/48'/{c}'/0'/2'"),
            NewKind::MultiNested => format!("m/48'/{c}'/0'/1'"),
            NewKind::MultiLegacy => "m/45'".to_string(),
            NewKind::TapMulti => format!("m/48'/{c}'/0'/3'"),
        })
    }

    /// The kind's path with account `account` in place of 0: the account is BIP-44's third
    /// step, BIP-48's too. `m/45'` has none and stays as it is.
    pub fn path_at(self, network: Network, account: u32) -> Text {
        let path = self.path(network);
        let mut steps: Vec<String> = path.split('/').map(str::to_string).collect();
        if steps.len() >= 4 {
            steps[3] = format!("{account}'");
        }
        Text::of(&steps.join("/"))
    }

    /// The descriptor over these keys.
    pub fn descriptor(self, m: usize, keys: &[impl AsRef<str>]) -> Text {
        let list = keys
            .iter()
            .map(|k| format!("{}/<0;1>/*", k.as_ref()))
            .collect::<Vec<_>>()
            .join(",");
        let plain = keys
            .iter()
            .map(AsRef::as_ref)
            .collect::<Vec<&str>>()
            .join(",");
        Text::of(&match self {
            NewKind::NativeSegwit => format!("wpkh({list})"),
            NewKind::Taproot => format!("tr({list})"),
            NewKind::NestedSegwit => format!("sh(wpkh({list}))"),
            NewKind::Legacy => format!("pkh({list})"),
            NewKind::Multi => format!("wsh(sortedmulti({m},{list}))"),
            NewKind::MultiNested => format!("sh(wsh(sortedmulti({m},{list})))"),
            NewKind::MultiLegacy => format!("sh(sortedmulti({m},{list}))"),
            NewKind::TapMulti => format!("tr({NUMS},sortedmulti_a({m},{list}))"),
            // BIP-390: the wallet's derivation is on the aggregate, not on each participant.
            NewKind::MuSig => format!("tr(musig({plain})/<0;1>/*)"),
        })
    }
}

/// A derivation path as typed, `m/48'/0'/0'/2'`, `48h/0h/0h/2h` or with spaces, as
/// `m/48'/0'/0'/2'`; `None` when a step is not a number below 2^31.
pub fn normal_path(text: &str) -> Option<Text> {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let t = t.trim_start_matches(['m', 'M']).trim_start_matches('/');
    let mut out = String::from("m");
    for step in t.split('/').filter(|s| !s.is_empty()) {
        let (num, hard) = match step.strip_suffix(['\'', 'h', 'H']) {
            Some(n) => (n, true),
            None => (step, false),
        };
        let n: u32 = num.parse().ok()?;
        if n >= 1 << 31 {
            return None;
        }
        out.push_str(&format!("/{n}{}", if hard { "'" } else { "" }));
    }
    Some(Text::of(&out))
}
