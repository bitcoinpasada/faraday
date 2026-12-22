use faraday_guide::{GuidePage, glossary, guide_groups};
use faraday_kernel::{Show, View};
use faraday_organisms::guide::{
    self, Find, GuideBlockModel, GuideBody, GuideGroup, GuideNone, GuideSection, GuideSheetModel,
    SheetBody, Tab, TabKind, TabsModel,
};
use faraday_organisms::{ButtonModel, FlowText, Offered, RowModel, Shown, Style};
use faraday_present::{Present, how_view, offer};
use faraday_strings::Strings;

use crate::{FIND, GuideSheet, Model, Msg, PaneModel, Press, SCROLL, State, StripModel, TARGET};

/// Whether the page's title or one of its headings holds every word of `find`.
fn found(page: &GuidePage, find: &str) -> bool {
    let heads = page.sections.iter().skip(1).map(|s| s.heading.as_str());
    std::iter::once(page.title.as_str())
        .chain(heads)
        .any(|text| faraday_text::finds(text, find))
}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, GuideSheet>(state, &Msg::Press(press.clone()), press, view)
}

fn row<'s>(
    state: &State,
    view: &View<'_>,
    headline: &'static str,
    press: Press,
) -> RowModel<'s, Press> {
    RowModel {
        headline: Shown::plain(headline),
        supporting: Shown::plain(""),
        trailing: None,
        offered: gate(state, view, press),
        chosen: false,
        whole: false,
        chevron: false,
    }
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

/// A page's text: the lead, the sections, and the words the page's screen uses.
fn page<'s>(
    state: &State,
    view: &View<'_>,
    s: &'static Strings,
    page: &'static GuidePage,
    look: guide::GuideLook,
) -> GuideBlockModel<'s, Press> {
    let to = state.to();
    let sections = page
        .sections
        .iter()
        .map(|section| GuideSection {
            heading: if section.key == page.place {
                Shown::plain("")
            } else {
                Shown::plain(section.heading.as_str())
            },
            paragraphs: section
                .paragraphs
                .iter()
                .map(|para| FlowText {
                    runs: para
                        .iter()
                        .map(|span| (Shown::plain(span.text.as_str()), span.bold))
                        .collect(),
                    role: look.body,
                })
                .collect(),
            target: to == Some(section.key.as_str()),
        })
        .collect();
    let words = (!page.word_ix.is_empty()).then(|| {
        let all = glossary();
        let rows = page
            .word_ix
            .iter()
            .filter_map(|&i| {
                let w = all.get(usize::from(i))?;
                Some(row(state, view, w.word, Press::Word(u32::from(i))))
            })
            .collect();
        (Shown::plain(s.guide_words_here), rows)
    });
    GuideBlockModel {
        look,
        body: GuideBody::Page(guide::GuidePage { sections, words }),
    }
}

/// The contents: the place's page first under Here, then every page under its group's heading,
/// each a one-line row, over the pages Find leaves.
fn contents<'s>(
    state: &'s State,
    view: &View<'_>,
    s: &'static Strings,
    look: guide::GuideLook,
) -> SheetBody<'s, Press> {
    let find = state.find();
    let mut groups = Vec::new();
    if let Some(here) = state.here().filter(|p| found(p, find)) {
        groups.push(GuideGroup {
            heading: Shown::plain(s.guide_here),
            rows: vec![row(state, view, here.title.as_str(), Press::Here)],
        });
    }
    let mut n = 0u32;
    for group in guide_groups() {
        let first = n;
        n += u32::try_from(group.pages.len()).unwrap_or(u32::MAX);
        let rows: Vec<_> = (first..)
            .zip(group.pages.iter())
            .filter(|(_, p)| found(p, find))
            .map(|(i, p)| row(state, view, p.title.as_str(), Press::Page(i)))
            .collect();
        if !rows.is_empty() {
            groups.push(GuideGroup {
                heading: Shown::plain(group.title),
                rows,
            });
        }
    }
    let none = groups.is_empty().then(|| GuideNone {
        line: Shown::plain(s.guide_no_page_matches),
        clear: Shown::plain(s.guide_clear_find),
        offered: gate(state, view, Press::ClearFind),
    });
    SheetBody::Contents {
        find: Find {
            typed: Shown::plain(state.find_text()),
            hint: Shown::plain(s.guide_find),
            offered: gate(state, view, Press::Focus),
            route: Some(guide::FindRoute {
                keys: faraday_organisms::KeyFn::new(
                    faraday_organisms::Typing::Public(faraday_organisms::PublicField::Search),
                    Press::FindKey,
                )
                .of(faraday_organisms::KeyKind::Text),
                // The sheet is the top layer alone. Beside a page, which may have a field of its
                // own, the focus ring says which of the two typing goes to.
                focused: state.sheet() && state.find_focus(),
                anchor: FIND,
            }),
        },
        block: GuideBlockModel {
            look,
            body: GuideBody::Contents { groups, none },
        },
    }
}

impl Present for GuideSheet {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        if !state.open() {
            return Model {
                guide: None,
                pane: None,
                strip: None,
            };
        }
        let s = show.strings();
        let pane = state.pane_shown() && !state.sheet();
        let strip = pane || state.strip_shown();
        let room = state.room();
        let (look, head) = if pane {
            guide::pane_look()
        } else {
            guide::sheet_look()
        };
        let how_on = state.how_on();
        let tabs = state.how_offered().then(|| TabsModel {
            kind: TabKind::Primary,
            items: vec![
                Tab {
                    label: Shown::plain(s.guide_tab_guide),
                    on: !how_on,
                    done: false,
                    offered: gate(state, view, Press::TabGuide),
                },
                Tab {
                    label: Shown::plain(s.guide_tab_how),
                    on: how_on,
                    done: false,
                    offered: gate(state, view, Press::TabHow),
                },
            ],
        });
        let shown_page = state.shown_page();
        let title = shown_page
            .filter(|_| !how_on)
            .map(|p| Shown::plain(p.title.as_str()));
        let body = if how_on {
            SheetBody::How(how_view::how_body(
                &state.how_blocks(),
                state.release(),
                s,
                pane,
                crate::HOW,
            ))
        } else if state.contents() {
            contents(state, view, s, look)
        } else if let Some(p) = shown_page {
            SheetBody::Page(page(state, view, s, p, look))
        } else {
            SheetBody::Page(GuideBlockModel {
                look,
                body: GuideBody::Contents {
                    groups: Vec::new(),
                    none: None,
                },
            })
        };
        let contents_button = (!state.contents() && !how_on)
            .then(|| button(state, view, s.guide_contents, Style::Text, Press::Contents));
        let done = (!room.held && !pane)
            .then(|| button(state, view, s.guide_done, Style::Tonal, Press::Close));
        Model {
            guide: Some(GuideSheetModel {
                held: room.held,
                searching: room.compact && !room.held && state.contents() && state.find_focus(),
                tabs,
                title,
                head,
                body,
                contents: contents_button,
                done,
                beside: (!room.held && !pane).then_some(Press::Close),
                close: faraday_organisms::Close::Press(Press::Close),
                scroll: SCROLL,
                target: Some(TARGET),
            }),
            pane: pane.then(|| PaneModel {
                close: Shown::plain(s.guide_close),
            }),
            strip: strip.then(|| StripModel {
                title: shown_page.map_or(Shown::plain(s.guide_contents), |p| {
                    Shown::plain(p.title.as_str())
                }),
                close: Shown::plain(s.guide_close),
            }),
        }
    }
}
