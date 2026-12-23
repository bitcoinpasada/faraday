//! The updates of a load: the sheet's presses, the job that works the keys out, the session's
//! answers and what is said when it is done. `main`'s `load_sheet_act`, `vault_load_record`,
//! `pass_seed_try`, `load_job::start`, `loaded` and `vault_load_wallets`.

use std::collections::BTreeSet;

use faraday_kernel::session::{AddKept, AddLoaded, Loaded, WalletSource};
use faraday_kernel::{Ctx, Effects, Job, WalletId};
use faraday_keys::Refusal;
use faraday_keys::job::{KeysJob, KeysLoaded};
use faraday_keys::vault::VaultId;
use faraday_pass_field::{Kind, State as PassField};
use faraday_text::Text;
use faraday_vault::records::{field, kind};

use crate::load::{Load, PassSeed, PassSeeds, Run};
use crate::said::{Said, Why};
use crate::state::{Prompt, State};
use crate::{LOAD, Msg, Out};

/// The vault a load press is for: the sheet's, else the one shown.
fn vault_of(state: &State, sheet: bool) -> Option<VaultId> {
    if sheet {
        state.loads.sheet.as_ref().map(|l| l.vault)
    } else {
        state.current()
    }
}

/// Costs what [`Load::open`] costs. The Load sheet of vault `id`, none where the session holds all
/// it keeps.
fn sheet_of(state: &State, id: VaultId, cx: &Ctx<'_>) -> Option<Load> {
    let version = cx.view.vaults.open().version(id);
    let found: &[_] = match state.place.found.vault {
        Some((v, ver)) if v == id && ver == version => &state.place.found.keys,
        _ => &[],
    };
    let s = &faraday_strings::EN;
    Load::open(cx.compute, &cx.view, id, &state.place.each, found, s)
}

/// Costs what [`Load::open`] costs, and what [`start`] costs for a vault of one wallet. A vault
/// was kept: its Load sheet is offered when it holds something the session lacks. One wallet set
/// to load at unlock, and nothing else, leaves nothing to ask: it loads under the sheet, which
/// closes by itself, and the person stays in the vault (F280).
pub(crate) fn offer(state: &mut State, id: VaultId, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    // A vault with nothing to load leaves another vault's sheet as it is (`main`'s
    // `load_sheet_offer` returns false and shows nothing).
    if let Some(sheet) = sheet_of(state, id, cx) {
        let alone = sheet.alone(&cx.view);
        state.loads.sheet = Some(sheet);
        state.loads.here = false;
        if !alone.is_empty() {
            return start(state, cx, &alone, Start::sheet());
        }
    }
    Effects::none()
}

/// Costs what [`offer`] costs. The Load sheet of a vault the import just unlocked, over the page
/// the import is on: the vault's own page is not the one shown.
pub(crate) fn offer_imported(state: &mut State, id: VaultId, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let fx = offer(state, id, cx);
    state.loads.here = state.load_sheet_of(id);
    fx
}

/// Costs what [`Load::open`] costs. The Load sheet of vault `id` over the page that asked for it
/// (`main`'s vault panel on Spend from a backup), everything in it ticked, since a spend needs the
/// wallet and its seeds both; it always asks, for a vault of one wallet too. Where the vault holds
/// nothing the session lacks no sheet comes, and one up from before for another vault goes.
pub(crate) fn offer_here(state: &mut State, id: VaultId, cx: &Ctx<'_>) {
    state.loads.sheet = sheet_of(state, id, cx);
    state.loads.here = state.loads.sheet.is_some();
    if let Some(sheet) = state.loads.sheet.as_mut() {
        sheet.ticked = sheet
            .view(&cx.view)
            .tickable_records()
            .into_iter()
            .collect();
    }
}

/// No stick is in and the self-test has passed. A press that needs it waits under the Pull sheet
/// (`waits_for_the_stick`); this is the backstop behind it, and what a stick's arrival is read by.
pub(crate) fn may_load(view: &faraday_kernel::View<'_>) -> bool {
    view.facts.may_load_keys()
}

/// A press of the sheet or of a record's own Load.
pub(crate) fn pressed(state: &mut State, press: crate::Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    use crate::Press as P;
    match press {
        P::LoadTick(r) => tick(state, r, cx),
        P::LoadPassphrase(r, n) => {
            if let Some(load) = state.loads.sheet.as_mut() {
                let view = load.view(&cx.view);
                let known = view
                    .cards
                    .iter()
                    .flat_map(|c| c.seeds.iter())
                    .chain(view.keys.iter())
                    .any(|s| s.record == r && n < s.passphrases.len());
                if known {
                    load.choice.insert(r, n);
                }
            }
        }
        P::LoadTickAll => {
            if let Some(load) = state.loads.sheet.as_mut() {
                let view = load.view(&cx.view);
                if view.any_ticked() {
                    load.ticked.clear();
                } else {
                    load.ticked.extend(view.tickable_records());
                }
            }
        }
        P::LoadTicked => {
            if !may_load(&cx.view) || state.loads.run.is_some() {
                return Effects::none();
            }
            let Some(load) = state.loads.sheet.as_ref() else {
                return Effects::none();
            };
            let view = load.view(&cx.view);
            if !view.any_ticked() {
                return Effects::none();
            }
            let set = view.to_load();
            return start(state, cx, &set, Start::sheet());
        }
        P::LoadNotNow => state.loads.sheet = None,
        P::Load => return load_selected(state, cx),
        P::LoadRow(id, i, version) => return load_row(state, (id, i, version), cx),
        P::LoadWithPassphrase => prompt_selected(state, cx),
        // The prompt takes a press only on its key's own page, where it is drawn (A13).
        P::Pass(_) | P::PassLoad if !state.prompt_shown() => {}
        P::PassCancel if !state.prompt_shown() && state.loads.pass_seeds.is_none() => {}
        P::Pass(p) => {
            if let Some(prompt) = state.loads.prompt.as_mut() {
                let _ = faraday_pass_field::update(
                    &mut prompt.pass,
                    faraday_pass_field::Msg::Press(p),
                    cx,
                );
            }
        }
        P::PassLoad => return load_with_passphrase(state, cx),
        // The sheet of seeds closes with its field, and nothing typed is kept (`main`'s
        // `pass_seeds_close`).
        P::PassCancel => {
            state.loads.prompt = None;
            state.loads.pass_seeds = None;
        }
        P::PassOther => {
            if let Some(p) = state.loads.pass_seeds.as_mut() {
                p.picked = None;
                state.loads.prompt = None;
            }
        }
        P::SeedPick(k) => return seed_picked(state, k, cx),
        P::OpenKey | P::BackUp | P::Convert => return opens(state, press, cx),
        P::OpenWallet => return open_wallet(state, cx),
        _ => {}
    }
    Effects::none()
}

/// A tick on a wallet's card or a key of the Keys card.
fn tick(state: &mut State, r: usize, cx: &Ctx<'_>) {
    let Some(load) = state.loads.sheet.as_mut() else {
        return;
    };
    let view = load.view(&cx.view);
    if !view.tickable_records().contains(&r) {
        return;
    }
    // A card's own tick replaces its seeds' ticks alone.
    for c in view.cards.iter().filter(|c| c.record == r) {
        for s in &c.seeds {
            load.ticked.remove(&s.record);
        }
    }
    let was = view.cards.iter().any(|c| c.record == r && c.ticked)
        || view.keys.iter().any(|k| k.record == r && k.ticked);
    if was {
        load.ticked.remove(&r);
    } else {
        load.ticked.insert(r);
    }
}

/// What a load starts with.
#[derive(Clone, Default)]
pub(crate) struct Start {
    sheet: bool,
    open: bool,
    wanted: Vec<faraday_bip::keys::Fingerprint>,
    policy: Option<faraday_bip::policy::WalletPolicy>,
    wallet_name: Text,
    from_seeds: bool,
}

impl Start {
    fn sheet() -> Start {
        Start {
            sheet: true,
            ..Start::default()
        }
    }
}

/// Costs the store read into a job and a parse of each wallet record in `set`. A load of the
/// records `set` names of the vault: its keys are stretched in a job, and its wallets come in
/// once the keys are in (no job for wallets alone).
fn start(state: &mut State, cx: &Ctx<'_>, set: &BTreeSet<usize>, how: Start) -> Effects<Msg, Out> {
    if !may_load(&cx.view) || state.loads.run.is_some() {
        return Effects::none();
    }
    let Some(id) = vault_of(state, how.sheet) else {
        return Effects::none();
    };
    let store = cx.view.vaults.open();
    // What is ticked is places in the vault as the sheet was worked out: changed since, none is
    // loaded, and the sheet goes.
    if how.sheet
        && state
            .loads
            .sheet
            .as_ref()
            .is_some_and(|l| l.version != store.version(id))
    {
        state.loads.sheet = None;
        return Effects::none().note(Said::LoadChanged);
    }
    let mut wallets = Vec::new();
    for (i, r) in store.records(id).of(kind::WALLET) {
        if !set.contains(&i) {
            continue;
        }
        let Some(text) = r.public_text(field::WALLET) else {
            continue;
        };
        if let Ok(policy) = faraday_intake::wallet::read_wallet(cx.compute, text) {
            let name = match r.public_text(field::WALLET_NAME) {
                Some(n) if !n.trim().is_empty() => Text::of(n),
                _ => Text::of(faraday_strings::EN.vaults_wallet),
            };
            wallets.push((policy, name));
        }
    }
    let chosen = state
        .loads
        .sheet
        .as_ref()
        .filter(|_| how.sheet)
        .map(|l| l.choice.clone())
        .unwrap_or_default();
    let job = store.load_job(cx.compute, cx.view.mode.network, id, set, &chosen);
    begin(state, cx, id, job, wallets, how)
}

fn begin(
    state: &mut State,
    cx: &Ctx<'_>,
    id: VaultId,
    job: KeysJob,
    wallets: Vec<(faraday_bip::policy::WalletPolicy, Text)>,
    how: Start,
) -> Effects<Msg, Out> {
    state.loads.n = state.loads.n.wrapping_add(1);
    let n = state.loads.n;
    let empty = job.is_empty();
    state.loads.run = Some(Run {
        n,
        vault: id,
        version: cx.view.vaults.open().version(id),
        wallets,
        sheet: how.sheet,
        open: how.open,
        wanted: how.wanted,
        policy: how.policy,
        wallet_name: how.wallet_name,
        from_seeds: how.from_seeds,
        key_fp: None,
        wallet_refused: None,
        keys_in: 0,
        wallets_in: 0,
        waiting: 0,
        refused: None,
        opened: None,
    });
    if empty {
        return add_wallets(state, cx);
    }
    Effects::none().job(Job::new(LOAD, (job, n), work).heavy())
}

fn work((job, n): (KeysJob, u32), c: &faraday_crypto::work::Compute) -> Msg {
    Msg::Worked(n, Box::new(job.run(c)))
}

/// The job's answer, on the main thread. Dropped, and wiped, where the vault is no longer open as
/// it was or the load is not the one asked for.
pub(crate) fn worked(
    state: &mut State,
    n: u32,
    loaded: KeysLoaded,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let still = state.loads.run.as_ref().is_some_and(|r| {
        r.n == n
            && (!r.sheet || state.loads.sheet.as_ref().map(|l| l.vault) == Some(r.vault))
            && cx.view.vaults.open().version(r.vault) == r.version
            && state.place.each.iter().any(|e| e.0 == r.vault)
    });
    if !still {
        if state.loads.run.as_ref().is_some_and(|r| r.n == n) {
            state.loads.run = None;
        }
        return Effects::none();
    }
    let Some(run) = state.loads.run.as_ref() else {
        return Effects::none();
    };
    // A passphrase typed for a wallet's missing key loads only a key the wallet lacks, the whole
    // of it at the wallet's path and not its fingerprint alone; any other
    // key it gives loads nothing and the field says which it gave (`pass_seed_try`).
    if run.from_seeds {
        let got = loaded.fingerprints();
        let whole = run.policy.as_ref().is_some_and(|w| loaded.is_key_of(w));
        if let Some(fp) = got.iter().find(|f| !whole || !run.wanted.contains(f)) {
            let said = Said::NotAKey {
                got: *fp,
                wallet: run.wallet_name.clone(),
            };
            state.loads.run = None;
            seed_again(state);
            return Effects::none().note(said);
        }
    }
    Effects::none().change(AddLoaded(loaded), n, Msg::Added)
}

/// The session's answer to the keys.
pub(crate) fn added(
    state: &mut State,
    n: u32,
    done: Result<Loaded, Refusal>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let medium = cx.view.facts.medium;
    let Some(run) = state.loads.run.as_mut().filter(|r| r.n == n) else {
        return Effects::none();
    };
    match done {
        Ok(l) => {
            run.keys_in = l.keys.len();
            run.key_fp = l
                .keys
                .last()
                .and_then(|k| cx.view.session.key(*k))
                .map(|k| k.fingerprint);
            run.refused = l.refused.first().map(|e| Why::of(e, medium));
        }
        Err(e) => run.refused = Some(Why::of(&e, medium)),
    }
    add_wallets(state, cx)
}

/// The wallets of the load come in, after its keys, through the session's named way (F254): every
/// refusal before the sheet stands.
fn add_wallets(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(run) = state.loads.run.as_mut() else {
        return Effects::none();
    };
    let wallets = std::mem::take(&mut run.wallets);
    run.waiting = wallets.len();
    let n = run.n;
    if wallets.is_empty() {
        return finish(state, cx);
    }
    let from = vault_name(state, state.loads.run.as_ref().map(|r| r.vault));
    let mut fx = Effects::none();
    for (policy, name) in wallets {
        fx = fx.change(
            AddKept {
                policy,
                name: Some(name.clone()),
                source: WalletSource::Vault(from.clone()),
            },
            (n, name),
            kept_msg,
        );
    }
    fx
}

fn kept_msg((n, name): (u32, Text), done: Result<WalletId, Refusal>) -> Msg {
    Msg::Kept(n, name, done)
}

fn vault_name(state: &State, id: Option<VaultId>) -> Text {
    id.and_then(|id| state.place.each.iter().find(|e| e.0 == id))
        .map(|e| e.1.clone())
        .unwrap_or_default()
}

/// The session's answer to a wallet of the load.
pub(crate) fn kept(
    state: &mut State,
    n: u32,
    name: Text,
    done: Result<WalletId, Refusal>,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let medium = cx.view.facts.medium;
    let Some(run) = state.loads.run.as_mut().filter(|r| r.n == n) else {
        return Effects::none();
    };
    run.waiting = run.waiting.saturating_sub(1);
    match done {
        Ok(id) => {
            run.wallets_in += 1;
            run.opened = Some(id);
        }
        // A kept MuSig2 wallet two of whose keys are one seed's, or a wallet with a loaded key's
        // fingerprint and another xpub, is left out, and the note says why; any other refusal is
        // silent (`silent_refused`).
        Err(e @ (Refusal::MuSigOneSeed | Refusal::NotYourKey(_) | Refusal::NotBackedUp(_))) => {
            run.wallet_refused = Some((name, Why::of(&e, medium)));
        }
        Err(_) => {}
    }
    if run.waiting == 0 {
        finish(state, cx)
    } else {
        Effects::none()
    }
}

/// The load is done: the sheet closes, a wallet it was asked to open is opened, and the note says
/// what came in or why not.
fn finish(state: &mut State, _cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(run) = state.loads.run.take() else {
        return Effects::none();
    };
    // Only the sheet the load was for closes: another vault's, offered meanwhile, is the person's
    // to answer.
    if run.sheet && state.loads.sheet.as_ref().map(|l| l.vault) == Some(run.vault) {
        state.loads.sheet = None;
    }
    // The passphrase asked on the page the load ends on goes; one typed on another key's page is
    // kept (A13).
    if state.prompt_shown() || state.loads.prompt.as_ref().is_some_and(|p| p.for_wallet) {
        state.loads.prompt = None;
    }
    if run.from_seeds {
        if run.keys_in > 0 {
            state.loads.pass_seeds = None;
        } else {
            seed_again(state);
        }
    }
    let from = vault_name(state, Some(run.vault));
    let (keys, wallets) = (run.keys_in, run.wallets_in);
    let said = match (run.wallet_refused, run.refused) {
        (Some((name, why)), _) => Some(Said::Refused {
            wallet: Some(name),
            why,
            keys,
            wallets,
            from,
        }),
        (None, Some(why)) if keys == 0 && wallets == 0 => Some(Said::Refused {
            wallet: None,
            why,
            keys,
            wallets,
            from,
        }),
        (None, _) if keys == 1 && wallets == 0 && run.key_fp.is_some() => {
            run.key_fp.map(Said::KeyLoaded)
        }
        (None, _) if keys + wallets > 0 && !run.open => Some(Said::Loaded {
            keys,
            wallets,
            from,
        }),
        _ => None,
    };
    let mut fx = Effects::none();
    if let Some(said) = said {
        fx = fx.note(said);
    }
    // The sheet's load is told once, after its last wallet is in: the page under it goes on.
    if run.sheet && keys + wallets > 0 {
        fx = fx.out(Out::Loaded(run.vault));
    }
    if run.open
        && let Some(id) = run.opened
    {
        fx = fx.out(Out::OpenWallet(id));
    }
    fx
}

/// The key or wallet record on the page, with its vault.
fn selected(state: &State, cx: &Ctx<'_>) -> Option<(VaultId, usize, u8)> {
    let id = state.shown()?;
    let i = state.place.item?;
    let k = cx.view.vaults.open().records(id).get(i)?.kind();
    Some((id, i, k))
}

/// "Load into session" on a key's page.
fn load_selected(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match selected(state, cx) {
        Some((_, i, kind::KEY)) => start(state, cx, &BTreeSet::from([i]), Start::default()),
        _ => Effects::none(),
    }
}

/// A key's or a wallet's row's own Load in the list (`main`'s `vault_load_press`): the record
/// loads alone, a wallet without opening its page, and the row is not selected. Only while the
/// vault it was drawn from is the one shown, unchanged since (its version), and the list still
/// shows the record (its kind and the search).
fn load_row(
    state: &mut State,
    (id, i, version): (VaultId, usize, u64),
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let store = cx.view.vaults.open();
    let shown = state.shown() == Some(id)
        && store.version(id) == version
        && crate::kinds::items(store, id, state.place.category, state.place.query_text())
            .contains(&i);
    match store.records(id).get(i).map(|r| r.kind()) {
        Some(kind::KEY | kind::WALLET) if shown => {
            start(state, cx, &BTreeSet::from([i]), Start::default())
        }
        _ => Effects::none(),
    }
}

/// "Open in Wallets" on a wallet's page: the record's wallet comes in with no sheet (it is the
/// person's own, sealed by them: F254), and Wallets opens on it.
pub(crate) fn open_wallet(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match selected(state, cx) {
        Some((_, i, kind::WALLET)) => start(
            state,
            cx,
            &BTreeSet::from([i]),
            Start {
                open: true,
                ..Start::default()
            },
        ),
        _ => Effects::none(),
    }
}

/// "Load with a passphrase" on a key's page: a field to type its passphrase in.
fn prompt_selected(state: &mut State, cx: &Ctx<'_>) {
    if !may_load(&cx.view) {
        return;
    }
    let Some((vault, record, kind::KEY)) = selected(state, cx) else {
        return;
    };
    let key = state
        .place
        .found
        .of(vault, cx.view.vaults.open().version(vault), record)
        .filter(|k| k.2.is_some())
        .map(|k| k.3);
    let stored = cx
        .view
        .vaults
        .open()
        .records(vault)
        .get(record)
        .is_some_and(|r| r.has(field::KEY_PASSPHRASE));
    if key.is_some() && !stored {
        state.loads.prompt = Some(Prompt {
            pass: PassField::new(Kind::Bip39, faraday_pass_field::Where::VaultPrompt),
            vault,
            record,
            version: cx.view.vaults.open().version(vault),
            key,
            for_wallet: false,
        });
    }
}

/// Load with the passphrase typed: the key it gives loads only where the load allows it; the
/// passphrase is taken at the press and never kept. The key is named by its place, so where the
/// vault changed since, nothing is loaded and that is said; the sheet of seeds, whose list is as
/// old, closes with it.
fn load_with_passphrase(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if !may_load(&cx.view) || state.loads.run.is_some() {
        return Effects::none();
    }
    let Some(prompt) = state.loads.prompt.take() else {
        return Effects::none();
    };
    if prompt.pass.is_empty() {
        state.loads.prompt = Some(prompt);
        return Effects::none();
    }
    if cx.view.vaults.open().version(prompt.vault) != prompt.version {
        if prompt.for_wallet {
            state.loads.pass_seeds = None;
        }
        return Effects::none().note(Said::LoadChanged);
    }
    let (wanted, policy, wallet_name, from_seeds) = match state.loads.pass_seeds.as_ref() {
        Some(p) => (
            p.missing.clone(),
            Some(p.policy.clone()),
            p.wallet_name.clone(),
            true,
        ),
        None => (Vec::new(), None, Text::new(), false),
    };
    let store = cx.view.vaults.open();
    let Some(mut job) = store.passphrase_job(
        cx.compute,
        cx.view.mode.network,
        prompt.vault,
        prompt.record,
        prompt.pass.secret().as_str(),
    ) else {
        return Effects::none();
    };
    if let Some(policy) = policy.as_ref() {
        job.check_at(policy);
    }
    // The field is wiped as it drops; what the job holds wipes with the job.
    drop(prompt.pass);
    begin(
        state,
        cx,
        prompt.vault,
        job,
        Vec::new(),
        Start {
            wanted,
            policy,
            wallet_name,
            from_seeds,
            ..Start::default()
        },
    )
}

/// A press on a seed of the sheet of seeds. The sheet lists places in the vaults as it was opened:
/// where the seed's vault changed since, no passphrase is asked for, and the sheet goes.
fn seed_picked(state: &mut State, k: usize, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let seeds = state.loads.pass_seeds.as_ref();
    if seeds
        .and_then(|p| p.seeds.get(k))
        .is_some_and(|s| cx.view.vaults.open().version(s.vault) != s.version)
    {
        state.loads.pass_seeds = None;
        state.loads.prompt = None;
        return Effects::none().note(Said::LoadChanged);
    }
    pick_seed(state, k);
    Effects::none()
}

/// A seed of the sheet of seeds with no passphrase is picked: its field comes up.
fn pick_seed(state: &mut State, k: usize) {
    let Some(p) = state.loads.pass_seeds.as_mut() else {
        return;
    };
    let Some(seed) = p.seeds.get(k) else {
        return;
    };
    p.picked = Some(k);
    state.loads.prompt = Some(Prompt {
        pass: PassField::new(Kind::Bip39, faraday_pass_field::Where::VaultPrompt),
        vault: seed.vault,
        record: seed.record,
        version: seed.version,
        key: None,
        for_wallet: true,
    });
}

/// The passphrase typed for the seed picked loaded nothing: its field stands empty for another
/// (`main`'s `pass_seed_try`).
fn seed_again(state: &mut State) {
    if let Some(k) = state.loads.pass_seeds.as_ref().and_then(|p| p.picked) {
        pick_seed(state, k);
    }
}

/// A wallet is short of a key: the seeds the open vaults keep with no passphrase are listed, as
/// the vault owner read them; the only one is picked at once. A lookup.
pub(crate) fn offer_seeds(state: &mut State, wallet: WalletId, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some(w) = cx.view.session.wallet(wallet) else {
        return Effects::none();
    };
    let keys = cx.view.session.keys();
    let held = |fp: faraday_bip::keys::Fingerprint| keys.all().any(|k| k.fingerprint == fp);
    let mut missing = faraday_kernel::shared::session::seeds_of(&w.policy);
    missing.retain(|f| !held(*f));
    let seeds: Vec<PassSeed> = faraday_present::vault_keys::passphrase_seeds(&cx.view)
        .into_iter()
        .map(|row| PassSeed {
            line: faraday_keys::key_line(row.fingerprint, row.label.as_str()),
            vault: row.vault,
            record: row.record,
            version: cx.view.vaults.open().version(row.vault),
            vault_name: row.vault_name,
        })
        .collect();
    let one = seeds.len() == 1;
    put_seeds(state, (w.name.clone(), w.policy.clone()), missing, seeds);
    if one {
        pick_seed(state, 0);
    }
    Effects::none()
}

/// The seeds are listed over the page: a key page's own prompt under the list takes no keys, and
/// is dropped with what was typed in it.
fn put_seeds(
    state: &mut State,
    (wallet_name, policy): (Text, faraday_bip::policy::WalletPolicy),
    missing: Vec<faraday_bip::keys::Fingerprint>,
    seeds: Vec<PassSeed>,
) {
    if seeds.is_empty() {
        return;
    }
    state.loads.drop_prompt();
    state.loads.pass_seeds = Some(PassSeeds {
        wallet_name,
        policy,
        missing,
        seeds,
        picked: None,
    });
}

/// The key's page leads on: Explore, the backup of the wallet it belongs to, Convert. Each is
/// another area's, named by an `Out`.
fn opens(state: &State, press: crate::Press, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let Some((vault, i, kind::KEY)) = selected(state, cx) else {
        return Effects::none();
    };
    let Some(fp) = state
        .place
        .found
        .of(vault, cx.view.vaults.open().version(vault), i)
        .and_then(|k| crate::load::parse_fp(k.1.as_str()))
    else {
        return Effects::none();
    };
    // Only a key the session holds leads on.
    if !cx.view.session.keys().all().any(|k| k.fingerprint == fp) {
        return Effects::none();
    }
    match press {
        crate::Press::OpenKey => Effects::none().out(Out::OpenKey(fp)),
        crate::Press::Convert => Effects::none().out(Out::Convert(fp)),
        crate::Press::BackUp => cx
            .view
            .session
            .wallets()
            .iter()
            .find(|w| w.policy.keys().iter().any(|k| k.fingerprint() == Some(fp)))
            .map_or_else(Effects::none, |w| Effects::none().out(Out::BackUp(w.id))),
        _ => Effects::none(),
    }
}
