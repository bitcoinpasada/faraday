use faraday_kernel::{Clock, Show, View};
use faraday_plan::age::Interval;
use faraday_present::Present;
use faraday_strings::EN;
use faraday_text::Text;

use crate::area::Area;
use crate::entries::{Known, entries};
use crate::facts::{Facts, Waiting, ages};
use crate::gather::Visit;
use crate::lines::{no_plan_kept_lines, record_lines};
use crate::{BackupsList, Model, State, Ways};

/// The record of a loaded wallet's backup: its own, by id; else a record kept before ids were
/// written, where the wallet is the only loaded one of its checksum.
fn record_of<'a>(
    area: &'a Area,
    view: &View<'_>,
    id: &str,
    sum: &str,
) -> Option<&'a crate::Record> {
    if let Some(r) = area.record(id) {
        return Some(r);
    }
    let alone = view
        .session
        .wallets()
        .iter()
        .filter(|w| w.policy.checksum() == sum)
        .count()
        <= 1;
    area.record_of_sum(sum).filter(|r| alone && r.id.is_empty())
}

/// The person's local day as the vault keeps a date, `YYYY-MM-DD`: the Unix time moved by the
/// time zone (minutes east of UTC), not the UTC day.
pub(crate) fn today_of(unix: u64, zone_min: i16) -> Text {
    let local = i64::try_from(unix)
        .unwrap_or(i64::MAX)
        .saturating_add(i64::from(zone_min) * 60);
    let (y, m, d) = faraday_crypto::date::civil_from_days(local.div_euclid(86_400));
    Text::of(&format!("{y:04}-{m:02}-{d:02}"))
}

/// Today (empty where the clock is not checked) and the zone, from the time-zone setting; Set the
/// time's correction is already in the clock's reading and is not a zone.
pub(crate) fn when(clock: &Clock, zone_min: Option<i16>) -> (Text, i16) {
    let zone = zone_min.unwrap_or(0);
    let today = clock
        .checked()
        .map_or_else(Text::default, |t| today_of(t, zone));
    (today, zone)
}

impl Present for BackupsList {
    type Model<'s> = Model<'s>;

    /// The page with no way in built and no stick visit; the composite draws it through [`page`].
    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        page(state, Ways::default(), &Visit::default(), view, show)
    }
}

/// Every wallet known, each with the map its record keeps or the plan an open vault does, the
/// dates of its checks read against its own interval; and the ways in built. `visit` is what the
/// last stick visit left, which the parent holds.
pub fn page<'s>(
    state: &'s State,
    ways: Ways,
    visit: &Visit,
    view: &View<'s>,
    _show: &Show<'s>,
) -> Model<'s> {
    let outbox: Vec<Waiting> = view
        .session
        .outbox()
        .iter()
        .map(|f| Waiting {
            name: f.name.clone(),
            secret: f.secret,
        })
        .collect();
    let keys = crate::gather::session_keys(view);
    let vaults = crate::gather::vaults(view, visit, &keys);
    let (today, tz_min) = when(&view.clock, view.settings.zone_min);
    let area = state.area();
    // A wallet's map, its places' dates read against its own interval.
    let lines = |id: &str, sum: &str| {
        let read = state.read(id);
        let age = ages(today.clone(), read.map(|r| r.interval));
        let facts = Facts {
            medium: view.facts.medium,
            tz_min,
            outbox: &outbox,
            receipt: visit.receipt.as_ref(),
            age: &age,
            vaults: &vaults,
            keys: &keys,
        };
        let record = record_of(area, view, id, sum).or_else(|| read?.plan.as_ref())?;
        let (names, notes) = read.map_or((&[][..], &[][..]), |r| (&r.names[..], &r.notes[..]));
        Some(record_lines(&facts, area, record, names, notes))
    };
    let loaded: Vec<Known> = view
        .session
        .wallets()
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let id = w.policy.id().to_hex();
            let sum = Text::of(w.policy.checksum());
            Known {
                lines: lines(&id, &sum),
                sum,
                id,
                name: w.name.clone(),
                shape: faraday_kernel::session::kind_line(&w.policy, &EN),
                wallet: Some(i),
            }
        })
        .collect();
    let from_vaults: Vec<Known> = state
        .reads()
        .iter()
        .map(|r| Known {
            lines: lines(&r.id, &r.sum),
            sum: r.sum.clone(),
            id: r.id.clone(),
            name: r.name.clone(),
            shape: r.shape.clone(),
            wallet: None,
        })
        .collect();
    // A wallet known only from a locked vault: its wait is not known here, so 12 months (`main`).
    let age = ages(today.clone(), Some(Interval::default()));
    let facts = Facts {
        medium: view.facts.medium,
        tz_min,
        outbox: &outbox,
        receipt: visit.receipt.as_ref(),
        age: &age,
        vaults: &vaults,
        keys: &keys,
    };
    let mut entries = entries(&facts, area, loaded, from_vaults);
    // No record is written by a backup yet: a wallet no open vault keeps a plan of may have one
    // the app does not know of, so none is said not to exist.
    for e in entries.iter_mut().filter(|e| e.lines.is_none()) {
        e.lines = Some(no_plan_kept_lines());
    }
    let mut model = Model::of(entries, area.at(), ways).opened(area.open());
    if let Some(e) = model.entries.get(model.at) {
        let loaded = e.wallet.and_then(|i| view.session.wallets().get(i));
        model.wallet = loaded.map(|w| w.id);
        model.part_way = loaded.is_some_and(|w| view.facts.backups.part_way(w));
        model.unlock = vaults
            .summaries
            .iter()
            .find(|s| e.unlock.is_some() && s.holds_wallet_id(&e.id))
            .map(|s| (s.file, s.name.clone()));
    }
    model
}
