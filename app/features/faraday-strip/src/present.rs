use faraday_kernel::medium::Words;
use faraday_kernel::{Line, Refused, SelfTest, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{Head, HeadTone, SheetModel};
use faraday_organisms::{
    ButtonModel, ButtonsModel, CautionModel, CautionSize, Icon, Offered, RowModel, Shown, Style,
};
use faraday_organisms_online::strip::{AidsModel, Fold, StripModel};
use faraday_organisms_online::{PREVIEW_PIXELS, PREVIEW_SIZES};
use faraday_port::Text;
use faraday_port::storage::StickId;
use faraday_present::{Present, offer};
use faraday_samples::SAMPLES;
use faraday_samples::types::PASSPHRASE;
use faraday_strings::Strings;

use crate::labels::{key_kind, key_name, wallet_kind, wallet_name};
use crate::rows::{on, tickable};
use crate::state::Row;
use crate::sticks::pills;
use crate::{Menu, Model, Msg, Pick, Press, Refusal, SAMPLES_SHEET, State, Strip};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::NotPractice => Line::Fixed(s.published_sample_line),
            Refusal::SelfTest => Line::Fixed(s.vault_load_after_selftest),
            Refusal::Stick(medium) => Line::Filled(Text::fill(
                s.stick_keys_keys_load,
                &[show.medium(*medium).noun()],
            )),
            Refusal::NoneTicked => Line::Fixed(s.samples_none_ticked),
            Refusal::Busy => Line::Fixed(s.working_samples),
        }
    }
}

impl Refused for Refusal {}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, Strip>(state, &Msg::Press(press.clone()), press, view)
}

/// The names of the Size menu's rows, the window itself first, then each of the sizes.
fn size_names(s: &Strings) -> [&'static str; 10] {
    [
        s.settings_preview_this_window,
        s.settings_preview_pi,
        s.settings_preview_narrow,
        s.settings_preview_half,
        s.settings_preview_7in,
        s.settings_preview_7in_portrait,
        s.settings_preview_10in,
        s.settings_preview_10in_portrait,
        s.settings_preview_desktop,
        s.settings_preview_monitor,
    ]
}

/// The Size menu's rows as shown, each its name and the resolution in pixels of the screen it
/// stands for ([`PREVIEW_PIXELS`]; This window's is the window's own, where the window has said
/// it), and the Size button's choice among them.
fn size_rows(s: &Strings, view: &View<'_>) -> Vec<String> {
    let window = view.facts.display.preview.map_or((0, 0), |p| p.window);
    let pixels = std::iter::once(window).chain(PREVIEW_PIXELS);
    size_names(s)
        .into_iter()
        .zip(pixels)
        .map(|(name, (w, h))| {
            if w == 0 || h == 0 {
                name.to_owned()
            } else {
                Text::fill(
                    s.host_size_resolution,
                    &[name, &w.to_string(), &h.to_string()],
                )
                .as_str()
                .to_owned()
            }
        })
        .collect()
}

fn button<'s>(
    state: &State,
    view: &View<'_>,
    label: Shown<'s>,
    style: Style,
    press: Press,
    chosen: bool,
) -> ButtonModel<'s, Press> {
    ButtonModel {
        label,
        style,
        offered: gate(state, view, press),
        chosen,
        icon: None,
    }
}

/// The strip: the mode's name, the stick pills (folded into "Sticks · N" where the window is
/// narrow), Samples where it is on and Size, with the open menu's rows; and More, for the aids of
/// the screen on show, which the frame hosts into the bar ([`Model::host`]).
fn bar<'s>(state: &State, view: &View<'s>, s: &'static Strings) -> StripModel<'s, Press> {
    let names = size_rows(s, view);
    let pills = pills(view, s);
    let sticks: Vec<_> = pills
        .iter()
        .map(|p| {
            button(
                state,
                view,
                Shown::made(p.label.clone()),
                Style::Tonal,
                Press::Stick(StickId(p.folder.clone())),
                p.inserted,
            )
        })
        .collect();
    let marks = pills.iter().map(|p| p.mark).collect();
    let fold = (!pills.is_empty()).then(|| Fold {
        button: button(
            state,
            view,
            Shown::plain(s.host_sticks_short),
            Style::Tonal,
            Press::Menu(Menu::Sticks),
            state.menu() == Some(Menu::Sticks),
        ),
        labels: (1..=pills.len())
            .map(|k| Shown::made(Text::fill(s.stick_pill_more, &[&k.to_string()])))
            .collect(),
        short: Shown::plain(s.host_sticks_short),
    });
    let mut controls = Vec::new();
    if on(view) {
        controls.push(button(
            state,
            view,
            Shown::plain(s.samples_pill_short),
            Style::Tonal,
            Press::Menu(Menu::Samples),
            state.menu() == Some(Menu::Samples),
        ));
    }
    // The window's own word is the truth where it offers a preview: a lock builds the strip again
    // and the preview stands.
    let chosen = view
        .facts
        .display
        .preview
        .map_or_else(|| state.preview(), |p| p.chosen);
    let now = chosen.map_or(0, |size| {
        PREVIEW_SIZES
            .iter()
            .position(|p| *p == size)
            .map_or(0, |at| at + 1)
    });
    let current = names
        .get(now)
        .map_or(s.settings_preview_this_window, String::as_str);
    let size = |label: Shown<'s>| {
        button(
            state,
            view,
            label,
            Style::Tonal,
            Press::Menu(Menu::Size),
            state.menu() == Some(Menu::Size),
        )
    };
    let menu = match state.menu_drawn() {
        Some(Menu::Size) => names
            .iter()
            .enumerate()
            .map(|(at, name)| {
                let size = at
                    .checked_sub(1)
                    .and_then(|n| PREVIEW_SIZES.get(n))
                    .copied();
                button(
                    state,
                    view,
                    Shown::made(Text::of(name)),
                    Style::Text,
                    Press::Size(size),
                    at == now,
                )
            })
            .collect(),
        Some(Menu::Sticks) => pills
            .iter()
            .map(|p| {
                button(
                    state,
                    view,
                    Shown::made(p.label.clone()),
                    Style::Text,
                    Press::Stick(StickId(p.folder.clone())),
                    p.inserted,
                )
            })
            .collect(),
        _ => Vec::new(),
    };
    StripModel {
        head: Shown::plain(if view.mode.practice { s.mode_demo } else { "" }),
        sticks,
        marks,
        fold,
        controls,
        size: size(Shown::made(Text::fill(s.host_size, &[current]))),
        size_short: size(Shown::plain(s.host_size_short)),
        menu,
        menu_at_fold: state.menu_drawn() == Some(Menu::Sticks),
        scroll: state.scroll(),
        pan: Box::new(Press::Scroll),
        scroll_key: state.scrolled(),
        focus: state.focused(),
        drop: state.dragged(),
        menu_open: matches!(
            state.menu(),
            Some(Menu::Size | Menu::Sticks | Menu::More | Menu::Rolls)
        ),
        menu_away: match state.menu() {
            Some(menu @ (Menu::Size | Menu::Sticks | Menu::More | Menu::Rolls)) => {
                match gate(state, view, Press::Menu(menu)) {
                    Offered::Yes(p) => Some(p),
                    _ => None,
                }
            }
            _ => None,
        },
        aids: AidsModel {
            buttons: Vec::new(),
            lines: Vec::new(),
            more: Some(button(
                state,
                view,
                Shown::plain(s.host_more),
                Style::Tonal,
                Press::Menu(Menu::More),
                state.menu() == Some(Menu::More),
            )),
            more_drawn: state.menu_drawn() == Some(Menu::More),
            die: None,
            rolls: Some(button(
                state,
                view,
                Shown::plain(""),
                Style::Tonal,
                Press::Menu(Menu::Rolls),
                state.menu() == Some(Menu::Rolls),
            )),
            choices: Vec::new(),
            rolls_drawn: state.menu_drawn() == Some(Menu::Rolls),
        },
    }
}

/// One list of the sheet: a row for each sample, its name and what it is, ticked once chosen; a
/// row the session holds stands ticked and takes no press.
fn rows<'s>(
    state: &State,
    view: &View<'_>,
    of: &[Row],
    name: impl Fn(usize) -> Option<(Text, Text)>,
    pick: fn(u8) -> Pick,
) -> Block<'s, Press> {
    let rows = of
        .iter()
        .enumerate()
        .filter_map(|(at, r)| {
            let at = u8::try_from(at).ok()?;
            let (head, kind) = name(r.sample)?;
            Some(RowModel {
                headline: Shown::made(head),
                supporting: Shown::made(kind),
                trailing: None,
                offered: if r.loaded {
                    Offered::No
                } else {
                    gate(state, view, Press::Tick(pick(at)))
                },
                chosen: r.ticked || r.loaded,
                whole: false,
                chevron: false,
            })
        })
        .collect();
    Block::Rows(rows)
}

/// The Load samples sheet: the passphrase of the samples, Select all, the wallets and keys with a
/// tick each, and Not now and Load ticked at the foot.
fn sheet<'s>(state: &State, view: &View<'s>, s: &'static Strings) -> SheetModel<'s, Press> {
    let mut body = vec![Block::Fact {
        label: Shown::plain(s.samples_password),
        value: Shown::plain(PASSPHRASE),
        mono: true,
    }];
    let stick_in = view.facts.stick_in();
    if matches!(view.facts.selftest, SelfTest::Passed) && stick_in {
        body.push(Block::Caution(CautionModel {
            text: Shown::made(Text::fill(
                s.pull_medium_to_reason,
                &[
                    Words::of(s, view.facts.medium).noun(),
                    s.pull_what_load_samples,
                ],
            )),
            size: CautionSize::Body,
        }));
    }
    let all = if state.any_ticked() {
        s.samples_unselect_all
    } else {
        s.samples_select_all
    };
    body.push(Block::Buttons(vec![button(
        state,
        view,
        Shown::plain(all),
        Style::Text,
        Press::All,
        false,
    )]));
    body.push(Block::Heading(Shown::plain(s.samples_wallets)));
    body.push(rows(
        state,
        view,
        state.wallets(),
        |i| {
            let w = SAMPLES.wallets.get(i)?;
            Some((wallet_name(s, w), wallet_kind(s, w)))
        },
        Pick::Wallet,
    ));
    body.push(Block::Heading(Shown::plain(s.samples_keys)));
    body.push(rows(
        state,
        view,
        state.keys(),
        |i| {
            let k = SAMPLES.keys.get(i).filter(|k| tickable(k))?;
            Some((key_name(s, k), key_kind(s, k)))
        },
        Pick::Key,
    ));
    SheetModel {
        head: Some(Head {
            icon: Icon::Info.into(),
            tone: HeadTone::Plain.paint(),
            title: Shown::plain(s.samples_title),
        }),
        body: Content(body),
        foot: ButtonsModel::row(vec![
            button(
                state,
                view,
                Shown::plain(s.samples_not_now),
                Style::Text,
                Press::NotNow,
                false,
            ),
            button(
                state,
                view,
                Shown::plain(s.samples_load),
                Style::Filled,
                Press::Load,
                false,
            ),
        ]),
        beside: Some(Press::NotNow),
        close: faraday_organisms::Close::Press(Press::NotNow),
        scroll: SAMPLES_SHEET,
    }
}

impl Present for Strip {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let open = state.menu() == Some(Menu::Samples) && on(view);
        Model {
            bar: bar(state, view, s),
            sheet: open.then(|| sheet(state, view, s)),
        }
    }
}
