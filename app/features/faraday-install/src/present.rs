//! Install and Installed (`docs/STARTER.md` §3.5, §5.2, §5.4): Install now as one press, then
//! where it went; the record of what is installed and where, the settings file among them once
//! it holds a text size; Uninstall, which asks once. A screen declares: every part is the menu
//! page's blocks.

use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{ButtonModel, CautionModel, CautionSize, Offered, Shown, Style};
use faraday_port::Text;
use faraday_port::system::InstallItem;
use faraday_present::{Present, offer, system_reason_words};
use faraday_strings::EN;
use faraday_templates::menu_page::{Body, MenuPageModel, Section};
use faraday_templates::panes::{Left, Mode, Narrow, Panes, Tile};

use crate::state::{Doing, Said};
use crate::{Install, Model, Msg, Press, Refusal, SCROLL, State};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match self {
            Refusal::Busy => Line::Fixed(EN.starter_install_busy),
        }
    }
}

impl Refused for Refusal {}

fn gate(state: &State, view: &View<'_>, press: Press) -> Offered<Press> {
    offer::<Press, Install>(state, &Msg::Press(press.clone()), press, view)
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

/// The last run's line: why it did not happen, or why the uninstall kept the boot entry.
fn said_text(said: &Said) -> Text {
    match said {
        Said::Failed(why) => system_reason_words(why, &EN),
        Said::EntryKept(why) => {
            Text::fill(EN.starter_entry_kept, &[&system_reason_words(why, &EN)])
        }
    }
}

fn item_label(item: InstallItem) -> &'static str {
    match item {
        InstallItem::App => EN.starter_installed_app,
        InstallItem::Menu => EN.starter_installed_menu,
        InstallItem::Icon => EN.starter_installed_icon,
        InstallItem::UninstallEntry => EN.starter_installed_entry,
        InstallItem::Settings => EN.starter_installed_settings,
    }
}

impl Present for Install {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, _show: &Show<'s>) -> Model<'s> {
        let mut blocks = Vec::new();
        let installed = view.facts.system.installed.as_ref();
        blocks.push(Block::Heading(Shown::plain(if installed.is_some() {
            EN.starter_row_installed
        } else {
            EN.starter_row_install
        })));
        match state.doing {
            Some(Doing::Installing) => {
                blocks.push(Block::Headline(Shown::plain(EN.starter_installing)));
            }
            Some(Doing::Uninstalling) => {
                blocks.push(Block::Headline(Shown::plain(EN.starter_uninstalling)));
            }
            Some(Doing::Removing) => {
                blocks.push(Block::Headline(Shown::plain(EN.starter_removing_entry)));
            }
            None => {}
        }
        if let Some(path) = &state.done {
            blocks.push(Block::Good(CautionModel {
                text: Shown::made(Text::fill(EN.starter_install_done_path, &[path.as_str()])),
                size: CautionSize::Body,
            }));
        }
        if let Some(said) = &state.line {
            blocks.push(Block::Lost(CautionModel {
                text: Shown::made(said_text(said)),
                size: CautionSize::Body,
            }));
        }
        match installed {
            Some(i) => {
                blocks.push(Block::Fact {
                    label: Shown::plain(EN.starter_installed_version),
                    value: Shown::made(i.version.clone()),
                    mono: false,
                });
                for (item, path) in &i.items {
                    blocks.push(Block::Fact {
                        label: Shown::plain(item_label(*item)),
                        value: Shown::made(path.clone()),
                        mono: true,
                    });
                }
                if state.asking {
                    blocks.push(Block::Headline(Shown::plain(EN.starter_uninstall_ask)));
                    blocks.push(Block::Caution(CautionModel {
                        text: Shown::plain(EN.starter_uninstall_keeps),
                        size: CautionSize::Body,
                    }));
                    blocks.push(Block::Buttons(vec![
                        button(
                            state,
                            view,
                            EN.starter_uninstall,
                            Style::Error,
                            Press::UninstallSure,
                        ),
                        button(state, view, EN.starter_cancel, Style::Text, Press::Cancel),
                    ]));
                } else {
                    blocks.push(Block::Buttons(vec![
                        button(
                            state,
                            view,
                            EN.starter_bar_update,
                            Style::Filled,
                            Press::Install,
                        ),
                        button(
                            state,
                            view,
                            EN.starter_uninstall,
                            Style::Outlined,
                            Press::Uninstall,
                        ),
                    ]));
                }
            }
            None => {
                blocks.push(Block::Fact {
                    label: Shown::plain(EN.starter_installed_app),
                    value: Shown::plain(EN.starter_not_installed),
                    mono: false,
                });
                blocks.push(Block::Buttons(vec![button(
                    state,
                    view,
                    EN.starter_install_now,
                    Style::Filled,
                    Press::Install,
                )]));
            }
        }
        let page = MenuPageModel::new(
            SCROLL,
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
                tile_scroll: SCROLL,
            },
        );
        Model { page }
    }
}
