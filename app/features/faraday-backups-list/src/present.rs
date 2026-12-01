use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_present::Present;
use faraday_text::Text;

use crate::area::Area;
use crate::entries::{Known, entries};
use crate::facts::{Facts, Waiting};
use crate::lines::record_lines;
use crate::{BackupsList, Model, Refusal, State};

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

/// A day as the vault keeps a date: `YYYY-MM-DD`.
fn today_of(unix: u64) -> Text {
    let (y, m, d) =
        faraday_crypto::date::civil_from_days(i64::try_from(unix / 86_400).unwrap_or(0));
    Text::of(&format!("{y:04}-{m:02}-{d:02}"))
}

impl Present for BackupsList {
    type Model<'s> = Model<'s>;

    /// The loaded wallets, each with the map its record keeps. The open vaults' wallets, the
    /// plans they keep, the locked vaults' summaries, the last visit's receipt and the ages are
    /// the composite's to give (`Facts`): none is read from the view yet.
    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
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
        let today = view.clock.checked().map_or_else(Text::default, today_of);
        let age = crate::facts::ages(today, faraday_plan::age::Interval::default());
        let facts = Facts {
            medium: view.facts.medium,
            tz_min: i16::try_from(view.clock.offset_secs / 60).unwrap_or(0),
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
        let at = area.at().min(entries.len().saturating_sub(1));
        Model::of(entries, at)
    }
}
