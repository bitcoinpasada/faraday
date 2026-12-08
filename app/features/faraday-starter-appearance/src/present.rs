//! Appearance (`docs/THEMES.md` §14) and About (`docs/STARTER.md` §3.7). A screen declares: the
//! theme chips, the mode and contrast segments and the Text size row are the kit's appearance
//! components; the facts and lines are the menu page's blocks.

use faraday_kernel::settings::{Appearance, Contrast, TextSize, ThemeId};
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    AppearanceModel, ChipsModel, SegmentedRowModel, Segments, Shown, ThemeChip,
};
use faraday_port::Text;
use faraday_present::Present;
use faraday_strings::EN;
use faraday_templates::Theme;
use faraday_templates::menu_page::{Body, MenuPageModel, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};

use crate::{
    ABOUT_SCROLL, APPEARANCE_SCROLL, Model, Page, Press, Refusal, StarterAppearance, State, build,
};

/// The release key's fingerprint, as the README prints it.
const FINGERPRINT: &str = "D1AF A712 ABEF 9010 9A1B  587F F153 6BE0 7E23 4CFD";

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for Refusal {}

impl Present for StarterAppearance {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        let a = view.settings.appearance;
        let (scroll, blocks) = match state.page {
            Page::Appearance => (APPEARANCE_SCROLL, appearance(a)),
            Page::About => (ABOUT_SCROLL, about(a, view)),
        };
        let page = MenuPageModel::new(
            scroll,
            1,
            vec![Section {
                label: None,
                body: Body::Block(Content(blocks)),
            }],
            Panes {
                left: Left::Session(Mode::Page),
                tile: Tile::Fill,
                stacks: false,
                narrow: Narrow::OneColumn,
                tile_scroll: scroll,
            },
        );
        Model { page }
    }
}

/// The scheme an appearance is drawn in: its theme, mode and contrast as the theme table's row
/// (the settings owner's own mapping, `faraday-settings`' `file::scheme`).
fn scheme(a: &Appearance) -> Theme {
    let contrast = match a.contrast {
        Contrast::Standard => 0,
        Contrast::Medium => 1,
        Contrast::High => 2,
    };
    let row = usize::from(a.theme.0) * 6 + usize::from(a.dark) * 3 + contrast;
    Theme::from_row(row).unwrap_or_default()
}

/// The appearance with `theme`'s three parts put in.
fn with_scheme(a: Appearance, theme: Theme) -> Appearance {
    let row = theme.row();
    Appearance {
        theme: ThemeId((row / 6) as u8),
        dark: (row / 3) % 2 == 1,
        contrast: match row % 3 {
            0 => Contrast::Standard,
            1 => Contrast::Medium,
            _ => Contrast::High,
        },
        ..a
    }
}

/// The themes' names, by the theme table's row over six.
fn theme_names() -> [&'static str; 10] {
    [
        EN.ui_cobalt,
        EN.ui_bitcoin_orange,
        EN.ui_lamplight,
        EN.ui_mars,
        EN.ui_forest,
        EN.ui_frost,
        EN.ui_dusk,
        EN.ui_lavender,
        EN.ui_rose,
        EN.ui_monochrome,
    ]
}

/// The Appearance page: the theme chips, then Mode and Contrast, each a choice drawn at once.
fn appearance<'s>(a: Appearance) -> Vec<Block<'s, Press>> {
    let current = scheme(&a);
    let names = theme_names();
    let themes = Theme::all()
        .filter(|t| t.mode == current.mode && t.contrast == current.contrast)
        .map(|t| ThemeChip {
            name: t.name,
            label: Shown::plain(names.get(t.row() / 6).copied().unwrap_or("")),
            press: Press::Choose(with_scheme(a, t)),
        })
        .collect();
    let modes = [(EN.ui_light, false), (EN.ui_dark, true)]
        .into_iter()
        .map(|(name, dark)| (Shown::plain(name), Press::Choose(Appearance { dark, ..a })))
        .collect();
    let contrasts = [
        (EN.ui_contrast_standard, Contrast::Standard),
        (EN.ui_contrast_medium, Contrast::Medium),
        (EN.ui_contrast_high, Contrast::High),
    ]
    .into_iter()
    .map(|(name, contrast)| {
        (
            Shown::plain(name),
            Press::Choose(Appearance { contrast, ..a }),
        )
    })
    .collect();
    vec![Block::Appearance(AppearanceModel {
        labels: [
            Shown::plain(EN.ui_theme_row),
            Shown::plain(EN.ui_mode_row),
            Shown::plain(EN.ui_contrast_row),
        ],
        themes: ChipsModel {
            current,
            items: themes,
            default_mark: Shown::plain(EN.ui_default_theme),
        },
        modes: Segments {
            items: modes,
            chosen: Some(usize::from(a.dark)),
        },
        contrasts: Segments {
            items: contrasts,
            chosen: Some(match a.contrast {
                Contrast::Standard => 0,
                Contrast::Medium => 1,
                Contrast::High => 2,
            }),
        },
        label_beside: true,
    })]
}

fn caution<'s>(text: Shown<'s>) -> Block<'s, Press> {
    Block::Caution(faraday_organisms::CautionModel {
        text,
        size: faraday_organisms::CautionSize::Body,
    })
}

fn note<'s>(text: Shown<'s>) -> Block<'s, Press> {
    Block::Fact {
        label: Shown::plain(""),
        value: text,
        mono: false,
    }
}

/// About: the Text size row at the top, the version, the pre-release line, the release key, how
/// to check this file, and on Windows why it is unsigned (§3.7, §10.2).
fn about<'s>(a: Appearance, view: &View<'s>) -> Vec<Block<'s, Press>> {
    let sizes = [
        (EN.settings_text_standard, TextSize::Standard),
        (EN.settings_text_large, TextSize::Large),
        (EN.settings_text_larger, TextSize::Larger),
    ];
    let mut blocks = vec![
        Block::Segmented(SegmentedRowModel {
            label: Some(Shown::plain(EN.settings_text_size)),
            segments: Segments {
                items: sizes
                    .iter()
                    .map(|&(name, text)| {
                        (Shown::plain(name), Press::Choose(Appearance { text, ..a }))
                    })
                    .collect(),
                chosen: sizes.iter().position(|&(_, t)| t == a.text),
            },
            label_beside: true,
            dim: false,
        }),
        Block::Fact {
            label: Shown::plain(EN.starter_version),
            value: Shown::made(Text::of(&build::label())),
            mono: false,
        },
    ];
    if let Some(dev) = &view.facts.system.dev_image {
        blocks.push(Block::Caution(faraday_organisms::CautionModel {
            text: Shown::plain(EN.starter_dev_image),
            size: faraday_organisms::CautionSize::Body,
        }));
        blocks.push(Block::Fact {
            label: Shown::plain(EN.starter_image_file),
            value: Shown::made(dev.path.clone()),
            mono: true,
        });
        blocks.push(Block::Fact {
            label: Shown::plain(EN.starter_image_sha),
            value: Shown::made(dev.sha256.clone()),
            mono: true,
        });
    }
    blocks.push(caution(Shown::plain(EN.starter_own_risk)));
    blocks.push(Block::Fact {
        label: Shown::plain(EN.starter_release_key),
        value: Shown::plain(FINGERPRINT),
        mono: true,
    });
    blocks.push(Block::Heading(Shown::plain(EN.starter_check_title)));
    blocks.push(note(Shown::plain(EN.starter_check_text)));
    for cmd in [
        EN.starter_check_cmd_import,
        EN.starter_check_cmd_verify,
        EN.starter_check_cmd_sums,
    ] {
        blocks.push(Block::Fact {
            label: Shown::plain(""),
            value: Shown::plain(cmd),
            mono: true,
        });
    }
    if view
        .facts
        .system
        .computer
        .as_ref()
        .is_some_and(|c| c.os == faraday_port::system::Os::Windows)
    {
        blocks.push(note(Shown::plain(EN.starter_check_windows)));
        blocks.push(Block::Heading(Shown::plain(EN.starter_unsigned_title)));
        blocks.push(caution(Shown::plain(EN.starter_unsigned_text)));
    }
    blocks
}
