//! The kinds of wallet Restore offers, and the quorum a multisig starts at (`main`'s
//! `create::NewKind`, the rows Restore's Kind card shares with Make a new wallet).

use faraday_bip::keys::{MultisigScriptType, Network, ScriptType};
use faraday_kernel::Public;
use faraday_keys::Spec;
use faraday_strings::Strings;
use faraday_text::{Text, text};

/// What the wallet is: a single key or several, and the script it pays to.
#[derive(Public, Copy, PartialEq, Eq, Default)]
pub enum Kind {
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
    /// `tr(NUMS, sortedmulti_a)`.
    TapMulti,
    /// MuSig2: every key signs one Taproot key together.
    MuSig,
}

/// The most keys a wallet of any kind has.
pub const MAX_KEYS: u8 = 15;

impl Kind {
    /// Every kind, in `main`'s order; a press on a Kind row names its place here.
    pub const ALL: [Kind; 9] = [
        Kind::NativeSegwit,
        Kind::Taproot,
        Kind::NestedSegwit,
        Kind::Legacy,
        Kind::Multi,
        Kind::MultiNested,
        Kind::MultiLegacy,
        Kind::TapMulti,
        Kind::MuSig,
    ];

    /// The Kind card's rows, by place in [`Kind::ALL`], in the order shown: who signs first, then
    /// the address types and MuSig2 behind More kinds.
    const ROWS: [usize; 9] = [0, 4, 1, 2, 3, 5, 6, 7, 8];

    /// How many rows show before More kinds.
    const FIRST: usize = 2;

    /// The rows shown: each one's place in [`Kind::ALL`] and its kind.
    pub(crate) fn rows(more: bool) -> Vec<(u8, Kind)> {
        let shown = if more {
            &Self::ROWS[..]
        } else {
            &Self::ROWS[..Self::FIRST]
        };
        shown
            .iter()
            .filter_map(|&i| {
                Self::ALL
                    .get(i)
                    .map(|k| (u8::try_from(i).unwrap_or(u8::MAX), *k))
            })
            .collect()
    }

    /// Whether it has more than one key.
    #[must_use]
    pub fn multi(self) -> bool {
        matches!(
            self,
            Kind::Multi | Kind::MultiNested | Kind::MultiLegacy | Kind::TapMulti | Kind::MuSig
        )
    }

    /// Whether every key must sign: MuSig2, n of n.
    #[must_use]
    pub fn all_sign(self) -> bool {
        self == Kind::MuSig
    }

    /// The kind's name.
    pub(crate) fn name(self, s: &Strings) -> &'static str {
        match self {
            Kind::NativeSegwit => s.create_single_key_native,
            Kind::Taproot => s.create_single_key_taproot,
            Kind::NestedSegwit => s.create_single_key_nested,
            Kind::Legacy => s.create_single_key_legacy,
            Kind::Multi => s.create_multisig_native,
            Kind::MultiNested => s.create_multisig_nested,
            Kind::MultiLegacy => s.create_multisig_legacy,
            Kind::TapMulti => s.create_multisig_taproot,
            Kind::MuSig => s.create_all_keys_musig2,
        }
    }

    /// The name of the kind's row: the first two rows say who signs, the others their full name.
    pub(crate) fn row_name(self, s: &Strings) -> &'static str {
        match self {
            Kind::NativeSegwit => s.create_kind_single,
            Kind::Multi => s.create_kind_multi,
            other => other.name(s),
        }
    }

    /// The second line of the kind's row: a fact of the row, with the counts held now.
    pub(crate) fn row_line(self, s: &Strings, (m, n): (u8, u8)) -> Text {
        match self {
            Kind::NativeSegwit => Text::of(s.create_single_key_line),
            Kind::Multi => Text::fill(
                s.create_multisig_line,
                &[&Text::num(u64::from(n)), &Text::num(u64::from(m))],
            ),
            Kind::Taproot => Text::of(s.create_bc1p_addresses),
            Kind::NestedSegwit => Text::of(s.create_3_addresses),
            Kind::Legacy => Text::of(s.create_1_addresses),
            Kind::MultiNested => Text::of(s.create_multisig_nested_line),
            Kind::MultiLegacy => Text::of(s.create_multisig_legacy_line),
            Kind::TapMulti => Text::of(s.create_multisig_taproot_line),
            Kind::MuSig => Text::of(s.create_every_key_signs),
        }
    }

    /// A majority of `n` keys: where a multisig starts, and where a new count puts the quorum.
    pub(crate) fn majority(n: u8) -> u8 {
        n / 2 + 1
    }

    /// Whether the kind's path has an account to choose: every kind but `m/45'`.
    #[must_use]
    pub fn has_account(self) -> bool {
        self != Kind::MultiLegacy
    }

    /// The kind's standard path at `account` on `network`, the path Make a new wallet takes a key
    /// at (`main`'s `NewKind::path_with`, without BIP-87): BIP-44's third step is the account, and
    /// BIP-48's too; `m/45'` has none.
    #[must_use]
    pub fn path(self, network: Network, account: u32) -> Text {
        let c = network.coin_type();
        let a = account;
        match self {
            Kind::NativeSegwit => text!("m/84'/{c}'/{a}'"),
            Kind::Taproot | Kind::MuSig => text!("m/86'/{c}'/{a}'"),
            Kind::NestedSegwit => text!("m/49'/{c}'/{a}'"),
            Kind::Legacy => text!("m/44'/{c}'/{a}'"),
            Kind::Multi => text!("m/48'/{c}'/{a}'/2'"),
            Kind::MultiNested => text!("m/48'/{c}'/{a}'/1'"),
            Kind::MultiLegacy => Text::of("m/45'"),
            Kind::TapMulti => text!("m/48'/{c}'/{a}'/3'"),
        }
    }

    /// Which key text a seed gives for this kind at `account` on `network`: its script's account
    /// key, or the key at its path.
    ///
    /// # Errors
    /// The path does not parse; none of the kinds' own paths fails.
    pub fn spec(self, network: Network, account: u32) -> Result<Spec, Text> {
        Ok(match self {
            Kind::NativeSegwit => Spec::Single(ScriptType::NativeSegwit, account),
            // A MuSig2 participant's key is its Taproot account.
            Kind::Taproot | Kind::MuSig => Spec::Single(ScriptType::Taproot, account),
            Kind::NestedSegwit => Spec::Single(ScriptType::NestedSegwit, account),
            Kind::Legacy => Spec::Single(ScriptType::Legacy, account),
            Kind::Multi => Spec::Multisig(MultisigScriptType::NativeSegwit, account),
            Kind::MultiNested => Spec::Multisig(MultisigScriptType::NestedSegwit, account),
            Kind::MultiLegacy | Kind::TapMulti => Spec::Path(
                self.path(network, account)
                    .parse()
                    .map_err(|e| text!("{e}"))?,
            ),
        })
    }

    /// The descriptor Make a new wallet writes over these key texts, `m` of them signing (`main`'s
    /// `NewKind::descriptor`).
    #[must_use]
    pub fn descriptor(self, m: u8, keys: &[Text]) -> Text {
        let mut list = Text::new();
        let mut plain = Text::new();
        for (i, k) in keys.iter().enumerate() {
            if i > 0 {
                list.push(',');
                plain.push(',');
            }
            list.push_str(&text!("{}/<0;1>/*", k.as_str()));
            plain.push_str(k.as_str());
        }
        let list = list.as_str();
        match self {
            Kind::NativeSegwit => text!("wpkh({list})"),
            Kind::Taproot => text!("tr({list})"),
            Kind::NestedSegwit => text!("sh(wpkh({list}))"),
            Kind::Legacy => text!("pkh({list})"),
            Kind::Multi => text!("wsh(sortedmulti({m},{list}))"),
            Kind::MultiNested => text!("sh(wsh(sortedmulti({m},{list})))"),
            Kind::MultiLegacy => text!("sh(sortedmulti({m},{list}))"),
            Kind::TapMulti => {
                let mut nums = Text::new();
                for b in faraday_bip::tapmulti::NUMS {
                    nums.push_str(&text!("{b:02x}"));
                }
                text!("tr({},sortedmulti_a({m},{list}))", nums.as_str())
            }
            // BIP-390: the wallet's derivation is on the aggregate, not on each participant.
            Kind::MuSig => text!("tr(musig({})/<0;1>/*)", plain.as_str()),
        }
    }
}
