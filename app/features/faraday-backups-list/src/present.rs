use faraday_kernel::{Clock, Line, Refused, Show, View, Worded};
use faraday_present::Present;
use faraday_text::Text;

use crate::area::Area;
use crate::entries::{Known, entries};
use crate::facts::{Facts, Waiting};
use crate::lines::record_lines;
use crate::{BackupsList, Model, Refusal, State, Ways};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for Refusal {}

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

    /// The page with no way in built; the composite draws it through [`page`].
    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        page(state, Ways::default(), view, show)
    }
}

/// The loaded wallets, each with the map its record keeps, and the ways in built. The open
/// vaults' wallets, the plans they keep, the locked vaults' summaries, the last visit's receipt
/// and the ages are the composite's to give (`Facts`): none is read from the view yet.
pub fn page<'s>(state: &'s State, ways: Ways, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
    {
        let outbox: Vec<Waiting> = view
            .session
            .outbox()
            .iter()
            .map(|f| Waiting {
                name: f.name.clone(),
                secret: f.secret,
            })
            .collect();
        let vaults = crate::facts::Vaults::default();
        let (today, tz_min) = when(&view.clock, view.settings.zone_min);
        // No wallet's wait is read from the session yet, so no check interval is known.
        let age = crate::facts::ages(today, None);
        let facts = Facts {
            medium: view.facts.medium,
            tz_min,
            outbox: &outbox,
            receipt: None,
            age: &age,
            vaults: &vaults,
            keys: &[],
        };
        let area = state.area();
        let loaded: Vec<Known> = view
            .session
            .wallets()
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let id = w.policy.id().to_hex();
                let sum = Text::of(w.policy.checksum());
                let lines = record_of(area, view, &id, &sum)
                    .map(|r| record_lines(&facts, area, r, &[], &[]));
                Known {
                    sum,
                    id,
                    name: w.name.clone(),
                    shape: Text::default(),
                    wallet: Some(i),
                    lines,
                }
            })
            .collect();
        let entries = entries(&facts, area, loaded, Vec::new());
        Model::of(entries, area.at(), ways)
    }
}
