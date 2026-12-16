//! The scan sheet: its title, the camera's picture with the line and bar over it or the read
//! card in its place, and the foot with Scan again, Cancel or Done and the ways over. A control
//! is drawn only where its press does something.

use faraday_organisms::content::{Block, Content, Organism};
use faraday_organisms::session_pane::{self, CameraModel, ReadModel, ScanBody, ScanModel};
use faraday_organisms::sheet::{self, CodeDialogModel, DialogModel, SheetModel};
use faraday_organisms::viewfinder::{Corner, ViewfinderModel};
use faraday_organisms::{
    BODY_M, ButtonModel, ButtonsModel, CautionModel, CautionSize, Close, FieldModel, FlowText,
    Icon, Laid, Offered, RowModel, SegmentedRowModel, Segments, Shown, Style, Ui,
};
use faraday_port::values::Anchor;

use crate::model::{CardView, Foot, QrSheet, Sheet};
use crate::{Model, Press, Scan};

/// Keys the scroll of the Qr sheet's codes and choices: the sheet's own anchor.
const QR_SCROLL: Anchor = crate::ANCHORS[1];

/// Keys the scroll of the scan sheet: its title, and the picture or the card.
pub(crate) const SCROLL: Anchor = Anchor {
    scope: "scan.Scan",
    n: 2,
};

/// Where the pane's scan reports whether another sheet came over the page.
const COVER: Anchor = Anchor {
    scope: "scan.Pane",
    n: 3,
};

/// The camera's picture with its line, bar and the button that enlarges it.
fn finder<'a>(s: &'a Sheet<'_>) -> ViewfinderModel<'a, Press> {
    let mut m = ViewfinderModel::new(Shown::plain(&s.state));
    m.picture = s.picture;
    m.seen = s.seen;
    m.parts = s.parts;
    m.enlarged = s.enlarged;
    m.corner = s.corner.as_ref().map(|(tip, press)| Corner {
        icon: Icon::Enlarge,
        tip: Shown::plain(*tip),
        press: press.clone(),
    });
    m
}

/// The scan in the session pane's place `at` (the box the page's template reported): the pane's
/// card holds the title, the picture with Paste and Cancel or the read card with its ways, the
/// page beside it live. Escape and Back end it, and a sheet drawn over the page lays that fact
/// for the scan to end by.
fn pane(s: &Sheet<'_>, ui: &mut Ui<'_, Press>, at: (f32, f32, f32, f32)) {
    ui.close(Close::Press(Press::Cancel));
    let free = !ui.sheets_drawn();
    ui.laid(COVER, Laid::Room(free), |l| match l {
        Laid::Room(false) => Press::Covered,
        _ => Press::Room(true),
    });
    let body = match &s.card {
        // The read card: Scan again and Cancel or Done are its leaves, the ways over stand above.
        Some(c) => {
            let (leaves, ways) = s.foot.split_at(2.min(s.foot.len()));
            ScanBody::Read(Box::new(ReadModel {
                card: Content(card(c)),
                ways: ButtonsModel::row(buttons(ways)),
                leaves: ButtonsModel::row(buttons(leaves)),
            }))
        }
        None => ScanBody::Camera(Box::new(CameraModel {
            finder: finder(s),
            ways: ButtonsModel::row(buttons(&s.foot)),
        })),
    };
    let model = ScanModel {
        title: Shown::plain(&s.title),
        body,
    };
    session_pane::draw_scan(&model, ui, at, SCROLL);
}

fn buttons<'a>(foot: &'a [Foot]) -> Vec<ButtonModel<'a, Press>> {
    foot.iter()
        .map(|f| ButtonModel {
            label: Shown::plain(&f.label),
            style: f.style,
            offered: f.offered.clone(),
            chosen: false,
            icon: None,
        })
        .collect()
}

fn para<'a>(text: Shown<'a>) -> Block<'a, Press> {
    Block::Para(FlowText {
        runs: vec![(text, false)],
        role: BODY_M,
    })
}

/// The read card: what was read, the facts that say which one, the text behind its eye.
fn card<'a>(c: &'a CardView<'a>) -> Vec<Block<'a, Press>> {
    // What was read: a secret kind is in the warning tone (`main`'s read card).
    let mut blocks = if c.secret {
        vec![
            para(Shown::plain(c.label)),
            Block::Caution(CautionModel {
                text: Shown::plain(c.kind),
                size: CautionSize::Body,
            }),
        ]
    } else {
        vec![Block::Fact {
            label: Shown::plain(c.label),
            value: Shown::plain(c.kind),
            mono: false,
        }]
    };
    for fact in &c.facts {
        blocks.push(para(Shown::plain(fact)));
    }
    if let Some((text, shown)) = c.masked {
        // The text sits in a field that takes no typing, as `main`'s secret field did.
        blocks.push(Block::Field(FieldModel {
            keys: faraday_organisms::KeyFn::root(faraday_organisms::Typing::Private),
            edit: None,
            label: None,
            text: if shown {
                Shown::secret(text)
            } else {
                Shown::plain(c.mask)
            },
            focused: false,
            error: None,
            offered: Offered::No,
        }));
        blocks.push(Block::Buttons(vec![ButtonModel {
            label: Shown::plain(c.eye),
            style: Style::Text,
            offered: faraday_organisms::Offered::Yes(Press::Eye),
            chosen: false,
            icon: Some(if shown { Icon::EyeOff } else { Icon::Eye }),
        }]));
    }
    for line in [c.not_kept, c.stick_in].into_iter().flatten() {
        blocks.push(para(Shown::plain(line)));
    }
    blocks
}

/// The scan sheet: its title, the read card or the camera's picture, and the foot. A dialog over
/// the page on a wide panel, the small panel's sheet on a small one; Back, Escape and a press
/// beside it are its Cancel.
fn sheet(s: &Sheet<'_>, ui: &mut Ui<'_, Press>) {
    if s.pane
        && !s.enlarged
        && let Some(at) = ui.session_pane_box()
    {
        return pane(s, ui, at);
    }
    let mut blocks = vec![Block::Headline(Shown::plain(&s.title))];
    match &s.card {
        Some(c) => blocks.extend(card(c)),
        None => {
            blocks.push(Block::Part(Organism::Viewfinder(finder(s))));
            blocks.extend(faraday_present::never_real_seed(s.never_real));
            // Which camera, where more than one is listed: a pick of rows, the one read chosen.
            if !s.cameras.is_empty() {
                blocks.push(Block::Rows(
                    s.cameras
                        .iter()
                        .map(|c| {
                            let mut row = RowModel::pick(
                                Shown::plain(&c.name),
                                Shown::plain(""),
                                Offered::Yes(c.press.clone()),
                            );
                            row.chosen = c.chosen;
                            row
                        })
                        .collect(),
                ));
            }
        }
    }
    let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
    // Enlarged, the picture takes the window (Escape and Back put it back); else a dialog over
    // the page, where a press beside it is its Cancel.
    let (beside, close) = if s.enlarged {
        (None, Close::Press(Press::PutBack))
    } else {
        (Some(Press::Cancel), Close::Press(Press::Cancel))
    };
    let dialog = DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(blocks),
            foot: ButtonsModel::row(buttons(&s.foot)),
            beside,
            close,
            scroll: SCROLL,
        },
        want: 0.0,
    };
    if s.enlarged {
        sheet::full_screen_dialog(&dialog, ui, (0.0, w, h));
    } else if s.card.is_none() {
        // The picture is as large as the window holds with the title and the ways in in view.
        sheet::dialog_picture(&dialog, ui, (0.0, w, h));
    } else {
        sheet::dialog(&dialog, ui, (0.0, w, h));
    }
}

/// The Qr sheet: its title, what the codes are, a caution, whether scanning is safe, the code
/// itself, the text it holds whole and the choices, with Done at its foot. A dialog over the page
/// on a wide panel, the small panel's sheet on a small one; Back and Escape are its Done.
fn qr_sheet(s: &QrSheet<'_>, ui: &mut Ui<'_, Press>) {
    let mut blocks = vec![Block::Headline(Shown::plain(if ui.compact {
        &s.counted
    } else {
        &s.title
    }))];
    // On a small panel the line of what the codes are gives way to the code.
    if !ui.compact {
        blocks.push(Block::Fact {
            label: Shown::plain(""),
            value: Shown::plain(&s.subtitle),
            mono: false,
        });
    }
    if let Some(c) = s.caution {
        blocks.push(para(Shown::plain(c)));
    }
    blocks.push(para(Shown::plain(s.tag)));
    let above = core::mem::take(&mut blocks);
    if let Some(whole) = s.whole {
        blocks.push(Block::Fact {
            label: Shown::plain(""),
            value: Shown::plain(whole),
            mono: true,
        });
    }
    for row in &s.rows {
        blocks.push(Block::Segmented(SegmentedRowModel {
            label: None,
            segments: Segments {
                items: row
                    .items
                    .iter()
                    .map(|(l, p)| (Shown::plain(*l), p.clone()))
                    .collect(),
                chosen: row.chosen,
            },
            label_beside: false,
            dim: false,
        }));
    }
    let foot = s
        .png
        .iter()
        .chain([&s.done])
        .map(|f| ButtonModel {
            label: Shown::plain(&f.label),
            style: f.style,
            offered: f.offered.clone(),
            chosen: false,
            icon: None,
        })
        .collect();
    let dialog = CodeDialogModel {
        above,
        code: s.code,
        next_at: s.next_at,
        below: blocks,
        foot: ButtonsModel::row(foot),
        beside: Some(Press::QrDone),
        close: Close::Press(Press::QrDone),
        scroll: QR_SCROLL,
    };
    let (w, h) = (ui.c.width() as f32 / ui.f, ui.c.height() as f32 / ui.f);
    sheet::dialog_code(dialog, ui, (0.0, w, h));
}

impl faraday_present::Page for Scan {
    type Press = Press;

    fn draw(model: &Model<'_>, ui: &mut Ui<'_, Press>) {
        match model {
            Model::Closed => {}
            Model::Scan(s) => sheet(s, ui),
            Model::Qr(s) => qr_sheet(s, ui),
        }
    }
}
