//! What a spend's PSBT and the session make of it: the one cut of a refresh between the work that
//! reads them ([`worked_out`]) and the moves that keep the answer in the state
//! ([`crate::work::Work::take`]) (`main`'s `signing/fresh.rs`). Public data and verdicts, no key.

use crate::problem::Cause;
use faraday_kernel::{Ctx, Edits, WalletId};
use faraday_psbt::{Inspection, MusigSessionView, Psbt};

use crate::held::Held;
use crate::register::KeyRow;
use crate::spend::{Signing, Spending};
use crate::table::Pays;

/// A spend read anew: everything that is a function of its PSBT and the session.
pub(crate) struct Fresh {
    /// What the session was when the spend was read.
    pub(crate) edits: Edits,
    /// The PSBT as read, after any aggregation.
    pub(crate) psbt: Psbt,
    pub(crate) inspection: Inspection,
    pub(crate) refused: Option<Cause>,
    pub(crate) signing: Signing,
    /// The loaded wallet the transaction spends from.
    pub(crate) wallet: Option<usize>,
    /// That wallet's handle.
    pub(crate) wallet_id: Option<WalletId>,
    /// Why the transaction cannot be finished now; none once every input can be finalised.
    pub(crate) unfinished: Option<Cause>,
    /// The keys of that wallet, as Review's key block says them.
    pub(crate) key_rows: Vec<KeyRow>,
    /// The wallet each output pays into, one per output.
    pub(crate) pays: Vec<Option<Pays>>,
    /// What the transaction's id is before and after signing.
    pub(crate) txid: crate::txid::TxidSays,
}

/// Costs an inspection, the aggregation of a MuSig2 round, a second inspection when it gained a
/// signature, `Spending::signing`, `wallet_for`, a finalize of a copy and `txid::says`. Reads `spend` and the
/// session as they are, and finishes the transaction in `spend` when it has the signatures.
pub(crate) fn worked_out(
    cx: &Ctx<'_>,
    held: &Held<'_>,
    spend: &mut Spending,
    view: Option<&MusigSessionView>,
) -> Fresh {
    let edits = cx.view.session.edits();
    let mut inspection = held.inspect(cx, &spend.psbt);
    // Every participant's partial signature is in the file: aggregated whenever the spend is read
    // anew, whichever way it came to be (a file opened before its wallet was registered, a
    // Collect), and read again if it gained one.
    if spend.aggregate_musig(cx, &inspection) {
        inspection = held.inspect(cx, &spend.psbt);
    }
    let refused = spend.refused();
    let signing = spend.signing(cx, held, Some(&inspection), view);
    let wallet = held.wallet_for(cx, &spend.psbt);
    let wallet_id = wallet.and_then(|w| held.id(w));
    let unfinished = match spend.finished {
        Some(_) => None,
        None => spend.finish().err(),
    };
    let txid = crate::txid::says(&spend.psbt, spend.finished.as_ref().map(|f| &f.tx));
    // Every key of a wallet of several keys, as Review shows them: what the keys loaded here say
    // of each, never the wallet's Check step (F286; `main`'s `KeyChecks::apply`), as
    // `Rows::of_descriptor` does. The person's ticks are the wallet's, read while drawing.
    let key_rows = wallet
        .and_then(|w| cx.view.session.wallets().get(w))
        .filter(|w| w.policy.keys().len() > 1)
        .map(|w| crate::register::key_rows(cx, held, &w.policy, false))
        .unwrap_or_default();
    let pays = inspection
        .outputs
        .iter()
        .map(|o| o.own.as_ref().and_then(|own| held.pays(own)))
        .collect();
    Fresh {
        edits,
        psbt: spend.psbt.clone(),
        inspection,
        refused,
        signing,
        wallet,
        wallet_id,
        unfinished,
        key_rows,
        pays,
        txid,
    }
}
