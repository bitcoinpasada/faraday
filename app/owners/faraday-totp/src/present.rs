use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content, EmptyModel};
use faraday_organisms::{ButtonModel, Offered, RowModel, Shown, Style};
use faraday_present::{Present, offer};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::state::{Code, Row};
use crate::{Model, Msg, Press, Refusal, State, Totp};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for Refusal {}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, Totp>(state, &Msg::Press(press.clone()), press, view)
}

fn button<'s>(
    state: &State,
    view: &View<'_>,
    label: &'static str,
    style: Style,
    press: Press,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: gate(state, view, press),
        chosen: false,
        icon: None,
    }
}

/// A zone offset, minutes east of UTC, as `+02:00`: the sign always written.
fn offset_text(zone_min: i16) -> Text {
    let sign = if zone_min < 0 { '-' } else { '+' };
    let abs = zone_min.unsigned_abs();
    Text::formatted(format_args!("{sign}{:02}:{:02}", abs / 60, abs % 60))
}

/// The time of day in the person's zone, `hh:mm:ss`.
fn time_of_day(unix_secs: u64, zone_min: i16) -> Text {
    let local = i64::try_from(unix_secs)
        .unwrap_or(i64::MAX)
        .saturating_add(i64::from(zone_min) * 60);
    let s = u64::try_from(local).unwrap_or(0) % 86_400;
    Text::formatted(format_args!(
        "{:02}:{:02}:{:02}",
        s / 3600,
        (s / 60) % 60,
        s % 60
    ))
}

/// The line under a row's code: its title, its account, its vault's name where more than one is
/// open and, for a code, the seconds it has left.
fn line(r: &Row, s: &Strings) -> Text {
    let title = if r.title.is_empty() {
        s.codes_entry
    } else {
        r.title.as_str()
    };
    let left = match &r.code {
        Code::Code { left, .. } => Some(Text::fill(
            s.codes_seconds,
            &[Text::formatted(format_args!("{left}")).as_str()],
        )),
        _ => None,
    };
    let parts: Vec<&str> = [
        Some(title),
        Some(r.account.as_str()),
        Some(r.vault_name.as_str()),
        left.as_ref().map(Text::as_str),
    ]
    .into_iter()
    .flatten()
    .filter(|p| !p.is_empty())
    .collect();
    Text::joined(&parts, " · ")
}

/// The share of its period a code has left, 0 to 1: the bar under its row.
fn share_left(r: &Row) -> Option<f32> {
    match &r.code {
        Code::Code { left, period, .. } => Some((*left as f32 / (*period).max(1) as f32).min(1.0)),
        _ => None,
    }
}

fn row<'s>(
    state: &State,
    view: &View<'_>,
    s: &'static Strings,
    r: &'s Row,
    at: usize,
) -> RowModel<'s, Press> {
    let (headline, supporting) = match &r.code {
        Code::Code { grouped, .. } => (Shown::secret(grouped.as_str()), line(r, s)),
        Code::Hotp => (Shown::plain(s.codes_hotp), line(r, s)),
        Code::Unreadable => (Shown::plain(s.codes_unreadable), line(r, s)),
        Code::NoClock => (Shown::plain(s.codes_set_the_time_first), line(r, s)),
        // Taken off the screen: the title only, until a press brings the codes back.
        Code::Hidden => (
            Shown::made(Text::of(if r.title.is_empty() {
                s.codes_entry
            } else {
                r.title.as_str()
            })),
            Text::joined(
                &[r.account.as_str(), r.vault_name.as_str()]
                    .into_iter()
                    .filter(|p| !p.is_empty())
                    .collect::<Vec<_>>(),
                " · ",
            ),
        ),
    };
    RowModel {
        headline,
        supporting: Shown::made(supporting),
        trailing: None,
        offered: gate(state, view, Press::Row(at)),
        chosen: false,
        whole: false,
        chevron: false,
    }
}

impl Present for Totp {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let mut blocks = Vec::new();
        blocks.push(Block::Heading(Shown::plain(s.codes_totp_codes)));
        // The top row: the person's local time and zone, and Set the time.
        let zone = view.settings.zone_min.unwrap_or(0);
        blocks.push(Block::Fact {
            label: Shown::made(Text::fill(s.codes_now_utc, &[offset_text(zone).as_str()])),
            value: match view.clock.known() {
                Some(now) => Shown::made(time_of_day(now, zone)),
                None => Shown::plain(s.codes_not_known),
            },
            mono: false,
        });
        blocks.push(Block::Buttons(vec![button(
            state,
            view,
            s.codes_set_the_time,
            Style::Tonal,
            Press::SetTime,
        )]));
        let p = &state.place;
        let shown = state.visible();
        // The search box is there only with rows or a query.
        if !state.held.rows.is_empty() || !p.query_text().is_empty() {
            blocks.push(Block::Field(faraday_present::text_field_model(
                &p.query.read(0),
                Some(Shown::plain(s.codes_search)),
                p.typing,
                gate(state, view, Press::Search),
                Press::SearchAt,
                faraday_organisms::KeyFn::new(
                    faraday_organisms::Typing::Public(faraday_organisms::PublicField::Search),
                    Press::SearchKey,
                ),
            )));
            if !p.query_text().is_empty() {
                blocks.push(Block::Buttons(vec![button(
                    state,
                    view,
                    s.vault_search_clear,
                    Style::Text,
                    Press::SearchClear,
                )]));
            }
        }
        if !p.cleared {
            blocks.push(Block::Heading(Shown::plain(s.codes_waiting_for_the_check)));
            blocks.push(Block::Buttons(vec![button(
                state,
                view,
                s.codes_show_the_codes,
                Style::Tonal,
                Press::Show,
            )]));
        } else if shown.is_empty() {
            // Add an entry, under the list, is the way that starts it; Scan a setup code is not
            // drawn while the vaults' scan has no route (`Out::ScanAsked` is taken by no product).
            blocks.push(Block::Empty(EmptyModel {
                line: Shown::plain(if p.query.is_empty() {
                    s.codes_no_totp_entries
                } else {
                    s.codes_search_none
                }),
                ways: Vec::new(),
            }));
        } else {
            let rows = shown
                .iter()
                .enumerate()
                .filter_map(|(at, i)| {
                    let r = state.held.rows.get(*i)?;
                    Some((row(state, view, s, r, at), share_left(r)))
                })
                .collect();
            blocks.push(Block::Counted(rows));
        }
        // Under the list: Add an entry, once the device check has answered. Scan a setup code is
        // left out until a product draws the scan sheet.
        if p.cleared {
            blocks.push(Block::Buttons(vec![button(
                state,
                view,
                s.codes_add_an_entry,
                Style::Tonal,
                Press::Add,
            )]));
        }
        let open = state.place.typing || !state.place.query_text().is_empty();
        Model(Content(blocks), open.then_some(Press::SearchAway))
    }
}
