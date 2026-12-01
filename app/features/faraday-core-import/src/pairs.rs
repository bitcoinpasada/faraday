//! The active pairs of a wallet read: what Take sends to Wallets, and how the Result names them
//! (`main`'s `tool.rs` `active_pairs`, `descriptor_label`, `TYPE_ORDER`).

use faraday_core_wallet::{OutputType, Wallet};
use faraday_port::Text;

/// What a receive descriptor is, named from its script: one key under `pkh`, `sh(wpkh)`, `wpkh`
/// or `tr`, any other script (a multisig under `wsh` or `sh`) as a script. The slot Core marks
/// it active in does not say: Core marks a `wsh` descriptor active as Native SegWit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Legacy,
    P2shSegwit,
    Segwit,
    Taproot,
    Script,
}

pub(crate) fn kind_of(text: &str) -> Kind {
    if text.starts_with("pkh(") {
        Kind::Legacy
    } else if text.starts_with("sh(wpkh(") {
        Kind::P2shSegwit
    } else if text.starts_with("wpkh(") {
        Kind::Segwit
    } else if text.starts_with("tr(") {
        Kind::Taproot
    } else {
        Kind::Script
    }
}

/// An active receive descriptor of one output type and the active change descriptor of the same
/// type, as Take sends them.
pub(crate) struct Pair {
    pub(crate) kind: Kind,
    /// Receive first, then change when there is one; each as Core lists it, the checksum cut.
    pub(crate) texts: Vec<Text>,
}

/// The output types in the order the pairs are offered.
const TYPE_ORDER: [OutputType; 4] = [
    OutputType::Legacy,
    OutputType::P2shSegwit,
    OutputType::Bech32,
    OutputType::Bech32m,
];

/// For each output type, in order, the active receive descriptor and the active change one of
/// the same type. An inactive descriptor is never taken.
pub(crate) fn active_pairs(w: &Wallet) -> Vec<Pair> {
    let text = |internal: bool, t: OutputType| {
        let a = w
            .active
            .iter()
            .find(|a| a.internal == internal && a.output_type == t)?;
        let d = w.descriptor(&a.id)?;
        Some(Text::of(d.listed.split('#').next().unwrap_or(&d.listed)))
    };
    TYPE_ORDER
        .into_iter()
        .filter_map(|t| {
            let receive = text(false, t)?;
            let kind = kind_of(&receive);
            let mut texts = vec![receive];
            texts.extend(text(true, t));
            Some(Pair { kind, texts })
        })
        .collect()
}
