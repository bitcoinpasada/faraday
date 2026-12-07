//! Decode's rules (`main`'s `decode/mod.rs`): a transaction taken apart as facts, never as text.
//! The words are `present`'s (A30). Nothing here holds a secret: a transaction is public data.

use faraday_bip::bitcoin::{Address, Script, Transaction, TxOut, Txid, Wtxid};
use faraday_bip::keys::Network;
use faraday_crypto::work::Compute;
use faraday_kernel::session::WalletView;
use faraday_kernel::{Public, WalletId};
use faraday_psbt::Psbt;
use faraday_psbt::transaction::money_total;
use faraday_text::Text;

/// Where a decoded transaction came from: the answer the Transaction step shows.
#[derive(Public)]
pub enum Source {
    /// Typed or pasted text.
    Typed,
    /// A scan's answer.
    Scanned,
    /// A held file, by its name.
    File(Text),
}

/// What kind of script an output pays to.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum ScriptKind {
    P2wpkh,
    P2wsh,
    P2tr,
    P2sh,
    P2pkh,
    OpReturn,
    Other,
}

/// The loaded wallet an output pays: which, change or receive, and the index.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) struct Ours {
    pub wallet: WalletId,
    pub change: bool,
    pub index: u32,
}

/// One input, as decoded.
pub(crate) struct DecodedInput {
    pub outpoint: (Txid, u32),
    pub sequence: u32,
    /// The amount it spends, when the source says.
    pub amount: Option<u64>,
    /// The witness items.
    pub witness: Vec<Vec<u8>>,
    /// The scriptSig's length in bytes.
    pub script_sig: usize,
}

/// One output, as decoded.
pub(crate) struct DecodedOutput {
    pub amount: u64,
    /// What the row's headline says: its address on the session's network in groups of four, or,
    /// where the script has none (a pay-to-key, an OP_RETURN, a bare multisig), the hex of its
    /// script. Worked out when the transaction is decoded, never while drawing.
    pub head: Text,
    pub kind: ScriptKind,
    pub ours: Option<Ours>,
}

/// Where the amounts going in came from: a PSBT whose unsigned transaction is exactly this one.
pub(crate) enum AmountsFrom {
    /// This PSBT, by where it came from.
    Psbt(Source),
    /// No PSBT of this transaction is here.
    None,
    /// PSBTs of this transaction state different amounts: none is used.
    Disagree,
}

/// A transaction taken apart.
pub(crate) struct Decoded {
    pub source: Source,
    pub txid: Txid,
    pub wtxid: Wtxid,
    pub version: i32,
    pub locktime: u32,
    /// Bytes, virtual bytes, weight units.
    pub size: (usize, usize, u64),
    pub inputs: Vec<DecodedInput>,
    pub outputs: Vec<DecodedOutput>,
    /// The fee: only when every input's amount is stated.
    pub fee: Option<u64>,
    pub amounts_from: AmountsFrom,
    /// The whole transaction: its outputs are looked up again when the session's wallets
    /// change.
    pub tx: Transaction,
}

/// Why a transaction is not decoded.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Refused {
    /// An output, or the outputs' total, is over the most money there is.
    OutputsOverMaxMoney,
    /// An amount stated for an input, or the stated amounts' total, is.
    InputsOverMaxMoney,
}

/// Whether `unsigned`, a PSBT's unsigned transaction, is exactly `tx` with its signatures taken
/// off: the same version, locktime, inputs (each the output it spends and its sequence) and
/// outputs.
pub(crate) fn same_unsigned(unsigned: &Transaction, tx: &Transaction) -> bool {
    unsigned.version == tx.version
        && unsigned.lock_time == tx.lock_time
        && unsigned.output == tx.output
        && unsigned.input.len() == tx.input.len()
        && unsigned
            .input
            .iter()
            .zip(&tx.input)
            .all(|(a, b)| a.previous_output == b.previous_output && a.sequence == b.sequence)
}

fn script_kind(s: &Script) -> ScriptKind {
    if s.is_p2wpkh() {
        ScriptKind::P2wpkh
    } else if s.is_p2wsh() {
        ScriptKind::P2wsh
    } else if s.is_p2tr() {
        ScriptKind::P2tr
    } else if s.is_p2sh() {
        ScriptKind::P2sh
    } else if s.is_p2pkh() {
        ScriptKind::P2pkh
    } else if s.is_op_return() {
        ScriptKind::OpReturn
    } else {
        ScriptKind::Other
    }
}

/// The most addresses of a wallet looked through for one an output pays.
const LOOK_THROUGH: u32 = 100;

/// Costs an address derivation per address tried. The loaded wallet `address` belongs to.
pub(crate) fn ours_of(
    c: &Compute,
    wallets: &[WalletView],
    network: Network,
    address: &Address,
) -> Option<Ours> {
    wallets.iter().find_map(|w| {
        w.policy
            .find_address(c, network, address, LOOK_THROUGH)
            .map(|(change, index)| Ours {
                wallet: w.id,
                change,
                index,
            })
    })
}

/// An address or an id in groups of four, so a long one wraps.
pub(crate) fn grouped(s: &str) -> Text {
    let mut out = Text::with_room(s.len() + s.len() / 4);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && i % 4 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Costs an address derivation per wallet. One output, as the session's wallets and network see
/// it.
fn output_of(c: &Compute, o: &TxOut, wallets: &[WalletView], network: Network) -> DecodedOutput {
    let address = Address::from_script(
        &o.script_pubkey,
        faraday_bip::bitcoin::Network::from(network),
    )
    .ok();
    let ours = address
        .as_ref()
        .and_then(|a| ours_of(c, wallets, network, a));
    DecodedOutput {
        amount: o.value.to_sat(),
        head: match &address {
            Some(a) => grouped(&a.to_string()),
            None => faraday_crypto::hex::encode_string(o.script_pubkey.as_bytes()),
        },
        kind: script_kind(&o.script_pubkey),
        ours,
    }
}

/// Costs what `decode` costs for the outputs: each output looked up again, for the wallets the
/// session holds now and its network.
pub(crate) fn relook(c: &Compute, decoded: &mut Decoded, wallets: &[WalletView], network: Network) {
    decoded.outputs = decoded
        .tx
        .output
        .iter()
        .map(|o| output_of(c, o, wallets, network))
        .collect();
}

/// Costs an address derivation per output address and wallet. Takes `tx` apart. `prevouts` are
/// the outputs its inputs spend, in order, where the source states them.
///
/// Refused when an output or the outputs' total is over 21,000,000 BTC, as Bitcoin Core's
/// `CheckTransaction` refuses it, or an amount stated for an input or the total of those stated
/// is, as its `CheckTxInputs` does: so the totals and the fee shown never overflow.
pub(crate) fn decode(
    c: &Compute,
    tx: &Transaction,
    prevouts: &[Option<TxOut>],
    wallets: &[WalletView],
    network: Network,
    source: Source,
) -> Result<Decoded, Refused> {
    let paid_out = money_total(tx.output.iter().map(|o| o.value))
        .map_err(|_| Refused::OutputsOverMaxMoney)?
        .to_sat();
    let stated = || (0..tx.input.len()).map(|i| prevouts.get(i).and_then(|p| p.as_ref()));
    let paid_in = money_total(stated().flatten().map(|o| o.value))
        .map_err(|_| Refused::InputsOverMaxMoney)?;
    let paid_in = stated().all(|o| o.is_some()).then_some(paid_in.to_sat());
    let inputs = tx
        .input
        .iter()
        .enumerate()
        .map(|(i, txin)| DecodedInput {
            outpoint: (txin.previous_output.txid, txin.previous_output.vout),
            sequence: txin.sequence.0,
            amount: prevouts
                .get(i)
                .and_then(|p| p.as_ref())
                .map(|o| o.value.to_sat()),
            witness: txin.witness.iter().map(<[u8]>::to_vec).collect(),
            script_sig: txin.script_sig.len(),
        })
        .collect();
    let outputs = tx
        .output
        .iter()
        .map(|o| output_of(c, o, wallets, network))
        .collect();
    Ok(Decoded {
        source,
        txid: tx.compute_txid(),
        wtxid: tx.compute_wtxid(),
        version: tx.version.0,
        locktime: tx.lock_time.to_consensus_u32(),
        size: (tx.total_size(), tx.vsize(), tx.weight().to_wu()),
        inputs,
        outputs,
        fee: paid_in.and_then(|i| i.checked_sub(paid_out)),
        amounts_from: AmountsFrom::None,
        tx: tx.clone(),
    })
}

/// The outputs a PSBT's inputs spend, in order, as far as it says.
pub(crate) fn prevouts_of(psbt: &Psbt) -> Vec<Option<TxOut>> {
    faraday_psbt::verify::spent_outputs(psbt.inner())
}

/// The amounts `tx`'s inputs spend, from every PSBT in `psbts` (name and PSBT) whose unsigned
/// transaction is exactly `tx`. An input's amount is used when no two of them state different
/// ones for it (one that states none does not count), and the first that states one is named.
/// Where two disagree, none is used.
pub(crate) fn amounts_in(
    tx: &Transaction,
    psbts: &[(Source, &Psbt)],
) -> (Vec<Option<TxOut>>, AmountsFrom) {
    let mut amounts: Vec<Option<TxOut>> = vec![None; tx.input.len()];
    let mut name: Option<&Source> = None;
    for (from, psbt) in psbts {
        if !same_unsigned(psbt.unsigned_tx(), tx) {
            continue;
        }
        for (have, got) in amounts.iter_mut().zip(prevouts_of(psbt)) {
            match (have.as_ref(), got) {
                (Some(a), Some(b)) if *a != b => {
                    return (Vec::new(), AmountsFrom::Disagree);
                }
                (None, Some(b)) => {
                    *have = Some(b);
                    name.get_or_insert(from);
                }
                _ => {}
            }
        }
    }
    match name {
        Some(name) => (amounts, AmountsFrom::Psbt(name.clone())),
        None => (Vec::new(), AmountsFrom::None),
    }
}

/// What a file or typed text reads as.
pub(crate) enum Read {
    /// A PSBT, in version 0.
    Psbt(Psbt),
    /// A finished transaction.
    Transaction(Transaction),
}

/// Costs a PSBT parse. The PSBT in `data` (bytes or base64 text, version 0 or 2; one with a
/// silent payment field (BIP-375) is refused, as everywhere on the device), or the transaction
/// (bytes, or hex); `None` for anything else. `typed` is text typed, pasted or scanned: a
/// transaction is then only hex (text that is not hex is no transaction, whatever its bytes).
pub(crate) fn read(c: &Compute, data: &[u8], typed: bool) -> Option<Read> {
    if let Some(p) = Psbt::read(c, data) {
        return Some(Read::Psbt(p));
    }
    if typed {
        let Ok(t) = core::str::from_utf8(data).map(str::trim) else {
            return None;
        };
        if t.is_empty() || !t.len().is_multiple_of(2) || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
    }
    faraday_psbt::transaction::read_raw(data).map(Read::Transaction)
}
