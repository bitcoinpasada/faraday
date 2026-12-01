//! The kinds of wallet Restore offers, and the quorum a multisig starts at (`main`'s
//! `create::NewKind`, the rows Restore's Kind card shares with Make a new wallet).

use faraday_kernel::Public;
use faraday_strings::Strings;
use faraday_text::Text;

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
}
