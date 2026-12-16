//! The How blocks of the guide as the guide's sheet draws them (`docs/CRYPTO-LEARN.md` §8.4): the
//! nine fields of each block, in order, the Code entries with the release put before each and the
//! last cross-check run. One place builds them, for the device's How tab and the Starter's
//! Cryptography sheet alike.

use faraday_organisms::Shown;
use faraday_organisms::guide;
use faraday_organisms::how::{
    self, Construction, Field, FieldBody, HowBlock, HowModel, Kind, Part,
};
use faraday_strings::Strings;
use faraday_text::Text;

fn line(l: &faraday_guide::block::Line) -> how::Line<'static> {
    how::Line {
        text: Shown::plain(l.text),
        kind: match l.kind {
            faraday_guide::block::Kind::Plain => Kind::Plain,
            faraday_guide::block::Kind::Mono => Kind::Mono,
            faraday_guide::block::Kind::Warn => Kind::Warn,
        },
    }
}

fn construction(c: &faraday_guide::construction::Construction) -> Construction<'static> {
    use faraday_guide::construction::Item as I;
    Construction {
        title: Shown::plain(c.title),
        sections: c
            .sections
            .iter()
            .map(|p| how::Section {
                heading: Shown::plain(p.heading),
                items: p
                    .items
                    .iter()
                    .map(|it| match it {
                        I::Para(t) => how::Item::Para(Shown::plain(*t)),
                        I::Table(t) => how::Item::Table(how::Table {
                            head: t.head.iter().map(|h| Shown::plain(*h)).collect(),
                            rows: t
                                .rows
                                .iter()
                                .map(|r| r.iter().map(|c| Shown::plain(*c)).collect())
                                .collect(),
                        }),
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// The last passing run of the block's cross-check area, as the tab states it.
fn run(b: &faraday_guide::Block, s: &Strings) -> Text {
    match b.cross_check {
        faraday_guide::block::CrossCheck::Area(a) => {
            Text::fill(s.how_cc_seed_cases, &[a.seed, &a.cases.to_string()])
        }
        faraday_guide::block::CrossCheck::Not(_) => Text::default(),
    }
}

fn lines(all: &[faraday_guide::block::Line]) -> FieldBody<'static> {
    FieldBody::Lines(all.iter().map(line).collect())
}

fn field<'s>(label: &'static str, body: FieldBody<'s>) -> Field<'s> {
    Field {
        label: Shown::plain(label),
        body,
    }
}

/// The How blocks as the sheet draws them: the nine fields of each block, in order, then the
/// constructions that follow it. `release` is the build's release, put before each Code entry;
/// `pane` is whether the blocks are drawn in the supporting pane's look; `id` keys the blocks'
/// kept heights in the motion store.
#[must_use]
pub fn how_body(
    blocks: &[&'static faraday_guide::Block],
    release: &str,
    s: &'static Strings,
    pane: bool,
    id: faraday_port::values::Anchor,
) -> HowModel<'static> {
    let mut parts = Vec::new();
    for (at, b) in blocks.iter().enumerate() {
        let one = [faraday_guide::block::Line {
            text: b.action,
            kind: faraday_guide::block::Kind::Plain,
        }];
        let cross = match b.cross_check {
            faraday_guide::block::CrossCheck::Not(why) => how::Cross::Not(Shown::plain(why)),
            faraday_guide::block::CrossCheck::Area(a) => {
                let part = |label: &'static str, all: &[faraday_guide::block::Line]| {
                    (Shown::plain(label), all.iter().map(line).collect())
                };
                how::Cross::Area {
                    heading: Shown::plain(s.how_cc_area),
                    area: Shown::plain(a.area),
                    parts: vec![
                        part(s.how_cc_code, a.code),
                        part(s.how_cc_second, a.second),
                        part(s.how_cc_vectors, a.vectors),
                        part(s.how_cc_random, a.random),
                        part(s.how_cc_differences, a.differences),
                        part(s.how_cc_when, a.when),
                        (
                            Shown::plain(s.how_cc_last_run),
                            vec![how::Line {
                                text: Shown::made(run(b, s)),
                                kind: Kind::Mono,
                            }],
                        ),
                    ],
                }
            }
        };
        let mut code: Vec<how::Line<'static>> = b
            .code
            .iter()
            .map(|c| how::Line {
                text: Shown::made(Text::fill(s.how_code_entry, &[release, c.file, c.function])),
                kind: Kind::Mono,
            })
            .collect();
        code.push(how::Line {
            text: Shown::plain(s.how_repository),
            kind: Kind::Mono,
        });
        parts.push(Part::Block(HowBlock {
            name: Shown::plain(b.name),
            fields: vec![
                field(s.how_field_action, lines(&one)),
                field(s.how_field_standards, lines(b.standards)),
                field(s.how_field_implementation, lines(b.implementation)),
                field(s.how_field_checked, lines(b.checked)),
                field(
                    s.how_field_crosscheck,
                    FieldBody::Cross {
                        independence: b.independence.iter().map(line).collect(),
                        outcome: cross,
                    },
                ),
                Field {
                    label: Shown::plain(s.how_field_code),
                    body: FieldBody::Lines(code),
                },
                field(s.how_field_secret, lines(b.secret)),
                field(s.how_field_limits, lines(b.limits)),
                field(s.how_field_own_calls, lines(b.own_calls)),
            ],
        }));
        for c in faraday_guide::how::constructions_after_block(blocks, at) {
            parts.push(Part::Construction(construction(c)));
        }
    }
    HowModel {
        parts,
        look: guide::how_look(pane),
        id,
        target: None,
    }
}
