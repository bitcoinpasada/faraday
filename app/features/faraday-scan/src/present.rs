use faraday_kernel::{Facts, Line, Refused, ScanFor, Show, View, Worded};
use faraday_organisms::Style;
use faraday_present::{Present, offer};
use faraday_scan_part::{Card, Way};
use faraday_strings::EN;
use faraday_text::Text;

use crate::model::{CardView, Foot, Sheet};
use crate::{Model, Msg, Press, Refusal, Scan, State, label, way};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match self {
            Refusal::StickIn => Line::Fixed(EN.read_need_no_stick),
        }
    }
}

impl Refused for Refusal {}

/// The scanner is titled for what its opener asked for.
fn title(ask: ScanFor) -> &'static str {
    match ask {
        ScanFor::Psbt => EN.scan_title_psbt,
        ScanFor::Key => EN.scan_scan_a_seedqr,
        ScanFor::Wallet => EN.scan_title_description,
        ScanFor::Address => EN.scan_title_address,
        ScanFor::Message => EN.message_scan_title,
        ScanFor::Text => EN.scan_scan_your_copy,
        ScanFor::File => EN.scan_scan_what_you,
        ScanFor::Any => EN.scan_scan_a_qr_code,
    }
}

fn stick_in(facts: &Facts) -> bool {
    facts.sticks.attached || !facts.sticks.listed.is_empty()
}

/// The ways over, the last filled; one that loads a key is dimmed (offered with the refusal)
/// while a stick is in.
fn ways(state: &State, view: &View<'_>, card: &Card) -> Vec<Foot> {
    let last = card.ways().len().saturating_sub(1);
    card.ways()
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let press = Press::Go(i);
            Foot {
                label: way(w, &EN),
                style: if i == last {
                    Style::Filled
                } else {
                    Style::Tonal
                },
                offered: offer::<Press, Scan>(state, &Msg::Press(press.clone()), press, view),
            }
        })
        .collect()
}

impl Present for Scan {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        let Some(ask) = state.ask else {
            return Model::Closed;
        };
        let read = state.read();
        let on = |label: &'static str, style, press: Press| Foot {
            label: Text::of(label),
            style,
            offered: offer::<Press, Scan>(state, &Msg::Press(press.clone()), press, view),
        };
        match read.card() {
            Some(card) => {
                let (kind, secret) = (card.kind(), card.masked());
                let mut foot = vec![
                    on(EN.read_again, Style::Text, Press::Again),
                    on(
                        if card.filed().is_some() {
                            EN.scan_done
                        } else {
                            EN.scan_cancel
                        },
                        Style::Outlined,
                        Press::Cancel,
                    ),
                ];
                foot.extend(ways(state, view, card));
                Model::Scan(Sheet {
                    title: title(ask),
                    state: Text::new(),
                    parts: None,
                    card: Some(CardView {
                        label: EN.read_label,
                        kind: label(kind, &EN),
                        facts: card
                            .facts()
                            .iter()
                            .map(|f| crate::fact(f, &EN))
                            .collect(),
                        masked: secret,
                        not_kept: card.not_kept(),
                        stick_in: stick_in(view.facts)
                            && card.ways().iter().any(Way::loads_a_key),
                    }),
                    foot,
                })
            }
            None => {
                // The line inside the picture: what the scan last said, else what the camera
                // is doing.
                let line = match read.note() {
                    Some(note) => crate::note(note, &EN),
                    None if state.stream.is_none() => Text::of(EN.scan_starting_the_camera),
                    None => Text::of(EN.scan_hold_the_code),
                };
                Model::Scan(Sheet {
                    title: title(ask),
                    state: line,
                    parts: read.parts_read(),
                    card: None,
                    foot: {
                        let mut foot = Vec::new();
                        // Paste only where the shell has a clipboard.
                        if state.pastes() && view.facts.abilities.clipboard {
                            foot.push(on(EN.scan_paste, Style::Outlined, Press::Paste));
                        }
                        foot.push(on(EN.scan_cancel, Style::Outlined, Press::Cancel));
                        foot
                    },
                })
            }
        }
    }
}
