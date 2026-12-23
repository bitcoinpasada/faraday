//! The plan the open vaults keep for the wallet (`docs/WALLETS.md` §5), read when Back up begins:
//! the last saved plan, and whether a vault keeps one for the other key order that this wallet
//! does not read, which no plan is written over (`main`'s `plan_refuses`, `plan_store.rs`). What
//! a vault holds came from a stick: a record that does not read is not a plan.

use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::View;
use faraday_kernel::medium::Words;
use faraday_plan::kept::{Described, answers_in_order, reads_for};
use faraday_plan::text::same_plan;
use faraday_plan::{Answers, Shape};
use faraday_vault::records::{field, kind};

/// What the open vaults keep of the wallet's plan.
#[derive(Default)]
pub(crate) struct Kept {
    /// The last saved plan that reads for the wallet, in the wallet's seed numbers.
    pub answers: Option<Answers>,
    /// Which seeds the first of them gives a passphrase's places, by the wallet's seed numbers: a
    /// seed whose key is not loaded has one where the plan says so.
    pub pass: Vec<bool>,
    /// A vault keeps a plan record of the wallet for the other key order that the wallet does
    /// not read: nothing is written over it, and a Make would be lost with the plan.
    pub other_order: bool,
    /// The places' names of the record the answers came from.
    pub names: Vec<String>,
    /// Two plan records that read for the wallet keep different answers: the plan is kept in
    /// each vault that keeps it, and the copies no longer agree.
    pub differ: bool,
}

/// Costs a parse of each plan record of each open vault. The plan the open vaults keep for
/// `wallet`, which is of `shape`, and whether their copies of it differ.
pub(crate) fn kept(c: &Compute, view: &View<'_>, wallet: &WalletPolicy, shape: &Shape) -> Kept {
    let store = view.vaults.open();
    let mut out = Kept::default();
    // The first record's answers, in the wallet's seed numbers, which every other copy is
    // compared with.
    let mut first: Option<Option<faraday_text::Text>> = None;
    for id in store.ids() {
        for (_, r) in store.records(id).of(kind::PLAN) {
            let Some(d) = r
                .public_text(field::PLAN_WALLET)
                .and_then(|t| Described::read(c, t))
            else {
                continue;
            };
            if !d.is_of(wallet) {
                continue;
            }
            let text = r.public_text(field::PLAN_ANSWERS);
            if !reads_for(&d, text, wallet) {
                out.other_order |= !d.same_keys(wallet);
                continue;
            }
            let in_order = text.and_then(|t| answers_in_order(&d, t, wallet));
            match &first {
                None => first = Some(in_order.clone()),
                Some(f) => {
                    out.differ |= !matches!((f, &in_order), (Some(a), Some(b)) if same_plan(a, b));
                }
            }
            if out.answers.is_none() {
                out.names = r
                    .public_all(field::PLAN_PLACE)
                    .map(|b| String::from_utf8_lossy(b).into_owned())
                    .collect();
                out.pass = in_order
                    .as_deref()
                    .map(Answers::pass_seeds)
                    .unwrap_or_default();
                let mut shape = shape.clone();
                with_passphrases(&mut shape, &out.pass);
                out.answers = in_order.and_then(|t| Answers::from_text(&shape, &t));
            }
        }
    }
    out
}

/// Each seed of `shape` whose key is not loaded has a passphrase where a stored plan says so
/// (`pass`): the plan is read as it was stored, not by a key that is gone.
pub(crate) fn with_passphrases(shape: &mut Shape, pass: &[bool]) {
    for (seed, &has) in shape.seeds.iter_mut().zip(pass) {
        seed.passphrase |= has && !seed.here;
    }
}

/// The plan the chart shows for wallet `id` when no vault keeps one: the answers its Backups
/// record holds, read against the wallet's shape, in the form a save takes (`main`'s
/// `chart_notes_change` saves it with the note). `None` where the wallet is gone or the record
/// holds no plan that reads.
pub fn recorded_plan(
    view: &View<'_>,
    id: faraday_kernel::WalletId,
    answers: &str,
) -> Option<faraday_kernel::vaults::PlanSave> {
    let wallet = view.session.wallet(id)?;
    let shape = crate::shape::shape_of(view, wallet);
    let read = Answers::from_text(&shape, answers)?;
    Some(faraday_kernel::vaults::PlanSave {
        wallet_text: String::from(&*wallet.policy.to_descriptor_checksummed()),
        policy: wallet.policy.clone(),
        held: Vec::new(),
        shape,
        medium: String::from(medium_cap(view.facts.medium)),
        answers: read,
        names: Vec::new(),
        notes: None,
        edits: Vec::new(),
        replaced: Vec::new(),
        flow: Vec::new(),
        left_out: Vec::new(),
    })
}

/// Costs a parse of each plan record of each open vault. The plan the open vaults keep for wallet
/// `id` without the kept old part or share `old` the chart's I destroyed it names, in the form a
/// save takes: each vault's names stay, and its notes on the part go (F285, `main`'s
/// `chart_destroyed`). `None` where no open vault keeps a plan that reads, or it keeps no such
/// part.
pub fn without_old(
    view: &View<'_>,
    c: &Compute,
    id: faraday_kernel::WalletId,
    old: crate::Old,
) -> Option<faraday_kernel::vaults::PlanSave> {
    let wallet = view.session.wallet(id)?;
    let mut shape = crate::shape::shape_of(view, wallet);
    let stored = kept(c, view, &wallet.policy, &shape);
    with_passphrases(&mut shape, &stored.pass);
    let mut answers = stored.answers?;
    let edits: Vec<faraday_plan::Edit> = crate::old::kept(&answers)
        .into_iter()
        .filter(|(o, _)| *o == old)
        .map(|(_, p)| faraday_plan::Edit::Drop(faraday_plan::At::Place(p), old.what()))
        .collect();
    if edits.is_empty() {
        return None;
    }
    old.leave(&mut answers);
    Some(faraday_kernel::vaults::PlanSave {
        wallet_text: String::from(&*wallet.policy.to_descriptor_checksummed()),
        policy: wallet.policy.clone(),
        held: Vec::new(),
        shape,
        medium: String::from(medium_cap(view.facts.medium)),
        answers,
        names: Vec::new(),
        notes: None,
        edits,
        replaced: Vec::new(),
        flow: Vec::new(),
        left_out: Vec::new(),
    })
}

/// The medium's name with a capital, as a plan keeps it for a place's name: public text.
pub(crate) fn medium_cap(medium: faraday_port::values::Medium) -> &'static str {
    Words::of(&faraday_strings::EN, medium).cap()
}
