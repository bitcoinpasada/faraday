use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::sheet::{DialogModel, SheetModel};
use faraday_organisms::{
    BusyModel, ButtonModel, ButtonsModel, CautionModel, CautionSize, ChoiceModel, HoldModel,
    HoldTone, Offered, OptionRow, Role, RowModel, Shown, Style,
};
use faraday_port::storage::StickInfo;
use faraday_port::values::Medium;
use faraday_present::{Present, offer};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::msg::{Kind, Said, What, Why};
use crate::rules::{holds, key_file_only};
use crate::state::{Delete, Zero};
use crate::{HOLD, Model, Msg, Press, Refusal, State, Zeroing, scroll};

/// How fast a typical stick is written and read back, MB a second, for the time the sheet says
/// before the first step measures it.
const TYPICAL_MBPS: u64 = 6;

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match self {
            Refusal::BeingImported => s.boot_import_being_imported,
            Refusal::NeedsHold => s.stick_wipe_hold_needed,
        })
    }
}

impl Refused for Refusal {}

/// The medium's noun, mid-sentence.
fn noun(s: &Strings, medium: Medium) -> &'static str {
    match medium {
        Medium::SdCard => s.medium_card_or_stick_inline,
        Medium::Stick | Medium::Desktop => s.medium_stick_inline,
    }
}

fn text_of(line: &Line) -> Text {
    match line {
        Line::Fixed(t) => Text::of(t),
        Line::Filled(t) => t.clone(),
    }
}

impl Worded for Said {
    fn words(&self, show: &Show<'_>) -> Line {
        Line::Filled(self.text(show.strings(), &|kind| text_of(&kind.failure().words(show))))
    }
}

impl Said {
    /// The line as the visit's log keeps it, made when it is said (`main` made it so): a failure
    /// is worded as the kernel words `port::Failure`.
    #[must_use]
    pub fn line(&self) -> Text {
        self.text(&faraday_strings::EN, &|kind| {
            failure_words(&faraday_strings::EN, kind)
        })
    }

    fn text(&self, s: &Strings, failed: &dyn Fn(&Kind) -> Text) -> Text {
        let one = |template: &str, a: &Text| Text::fill(template, &[a.as_str()]);
        match self {
            Said::Deleted(n) => one(s.stick_wipe_deleted, n),
            Said::NameOnly(n) => one(s.stick_wipe_name_only, n),
            Said::NotDeleted(n, why) => Text::fill(
                s.stick_wipe_not_deleted,
                &[n.as_str(), failed(why).as_str()],
            ),
            Said::FreeZeroed(label) => one(s.stick_wipe_free_space, label),
            Said::PartitionZeroed(label) => one(s.stick_wipe_s_partition_zeroed, label),
            Said::PartitionPasses(label, n) => Text::fill(
                s.stick_wipe_s_partition,
                &[label.as_str(), Text::num(u64::from(*n)).as_str()],
            ),
            Said::Stopped(percent) => Text::fill(
                s.stick_wipe_stopped_percent,
                &[Text::num(u64::from(*percent)).as_str()],
            ),
            Said::StoppedBy(percent, why) => {
                let why = match why {
                    Why::Pulled(pulled) => {
                        Text::fill(s.stick_wipe_the_was, &[noun(s, Medium::from(*pulled))])
                    }
                    Why::Failed(kind) => failed(kind),
                };
                Text::fill(
                    s.stick_wipe_stopped,
                    &[Text::num(u64::from(*percent)).as_str(), why.as_str()],
                )
            }
        }
    }
}

/// The words the kernel gives a failure (`faraday-kernel`'s `Worded for Failure`), for a line made
/// without a `Show`. A failure that names a file is that name.
fn failure_words(s: &Strings, kind: &Kind) -> Text {
    Text::of(match kind {
        Kind::Unsupported => s.storage_no_host_read,
        Kind::Unavailable | Kind::Adapter | Kind::Empty | Kind::Os(_) => s.fat_io,
        Kind::Busy => s.storage_stick_busy,
        Kind::Silent => s.storage_disk_silent,
        Kind::Gone => s.disk_gone,
        Kind::TooLarge => s.fat_too_large,
        Kind::NoRoom => s.fat_full,
        Kind::ReadOnly => s.files_read_only,
        Kind::NotFat => s.fat_boot_signature,
        Kind::Malformed => s.storage_answer_malformed,
        Kind::Declined => s.files_denied,
        Kind::LeftBehind(name) => name.as_str(),
    })
}

/// Minutes, at least one, as words.
fn minutes_text(s: &Strings, ms: u64) -> Text {
    match ms.div_ceil(60_000).max(1) {
        1 => Text::of(s.stick_wipe_about_minute),
        m if m < 90 => Text::fill(s.stick_wipe_about_minutes, &[Text::num(m).as_str()]),
        m => Text::fill(
            s.stick_wipe_about_hours,
            &[Text::of(&format!("{:.1}", m as f64 / 60.0)).as_str()],
        ),
    }
}

/// A file's or a stick's size, the one way Faraday writes one: decimal units, one decimal from
/// KB up.
fn size_text(s: &Strings, bytes: u64) -> Text {
    let tenths = |unit: f64| Text::of(&format!("{:.1}", bytes as f64 / unit));
    if bytes >= 1_000_000_000 {
        Text::fill(s.kind_line_gb, &[tenths(1e9).as_str()])
    } else if bytes >= 1_000_000 {
        Text::fill(s.kind_line_mb, &[tenths(1e6).as_str()])
    } else if bytes >= 1000 {
        Text::fill(s.kind_line_kb, &[tenths(1e3).as_str()])
    } else {
        Text::of(&format!("{bytes}\u{a0}B"))
    }
}

fn files_word(s: &Strings, n: usize) -> &'static str {
    if n == 1 {
        s.stick_wipe_file
    } else {
        s.stick_wipe_files
    }
}

fn count(n: usize) -> Text {
    Text::of(&n.to_string())
}

impl Present for Zeroing {
    type Model<'s> = Model<'s>;

    fn present<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let sheet = if let Some(z) = state.zeroing() {
            Some(zeroing_sheet(state, z, view, show))
        } else {
            state.ask().map(|d| delete_sheet(state, d, view, show))
        };
        Model { sheet }
    }
}

fn dialog<'s>(
    body: Vec<Block<'s, Press>>,
    foot: Vec<ButtonModel<'s, Press>>,
    scroll: faraday_port::values::Anchor,
    beside: Option<Press>,
) -> DialogModel<'s, Press> {
    DialogModel {
        sheet: SheetModel {
            head: None,
            body: Content(body),
            foot: ButtonsModel::row(foot),
            beside,
            scroll,
        },
        want: 0.0,
    }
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
        offered: offer::<Press, Zeroing>(state, &Msg::Press(press.clone()), press, view),
        chosen,
        icon: None,
    }
}

/// What is to be written and how long it takes on a typical stick.
fn amount(s: &Strings, d: &Delete, whole: bool) -> Text {
    match d.space {
        Some((_, 0)) => Text::of(s.stick_wipe_nothing),
        Some((free, size)) => {
            let shown = if whole { size } else { free };
            let passes = if whole { u64::from(d.passes) } else { 1 };
            let ms = shown.saturating_mul(passes) / (TYPICAL_MBPS << 20) * 1000;
            Text::fill(
                s.stick_wipe_to_write,
                &[size_text(s, shown).as_str(), minutes_text(s, ms).as_str()],
            )
        }
        None => Text::of(s.stick_wipe_reading),
    }
}

/// The sheet: what to delete, what it does, and what it does not reach.
fn delete_sheet<'s>(
    state: &'s State,
    d: &'s Delete,
    view: &View<'s>,
    show: &Show<'s>,
) -> DialogModel<'s, Press> {
    let s = show.strings();
    let listed: &[StickInfo] = &view.facts.sticks.listed;
    let files: &[(Text, u64)] = listed
        .iter()
        .find(|i| i.id == d.stick)
        .map_or(&[], |i| i.files.as_slice());
    let n = d.chosen.len();
    let hold = holds(state, listed, view.vaults.key_files_used());
    let mut blocks = vec![
        Block::Headline(Shown::made(Text::fill(
            s.stick_wipe_delete_files,
            &[d.label.as_str()],
        ))),
        Block::Lost(CautionModel {
            text: Shown::plain(s.stick_wipe_danger_zone),
            size: CautionSize::Body,
        }),
    ];
    let option = |what: What, name: &'static str, line: &'static str, press: Press| OptionRow {
        name: Shown::plain(name),
        line: Shown::plain(line),
        on: d.what == what,
        press,
        tip: None,
    };
    blocks.push(Block::Choose(ChoiceModel {
        rows: vec![
            option(
                What::Files,
                s.stick_wipe_chosen_files,
                s.stick_wipe_zeros_over,
                Press::Files,
            ),
            option(
                What::Free,
                s.stick_wipe_the_free,
                s.stick_wipe_the_files,
                Press::Free,
            ),
            option(
                What::Whole,
                s.stick_wipe_the_whole,
                s.stick_wipe_every_file,
                Press::Whole,
            ),
        ],
        more: None,
        enabled: true,
    }));
    match d.what {
        What::Files => {
            if files.is_empty() {
                blocks.push(Block::Heading(Shown::made(Text::fill(
                    s.stick_wipe_no_files,
                    &[noun(s, view.facts.medium)],
                ))));
            }
            let rows = files
                .iter()
                .enumerate()
                .map(|(k, (name, size))| RowModel {
                    headline: Shown::plain(name),
                    supporting: Shown::plain(""),
                    trailing: Some((
                        Shown::made(size_text(s, *size)),
                        Role::OnSurfaceVariant.paint(),
                    )),
                    offered: Offered::Yes(Press::Pick(k)),
                    chosen: d.chosen.contains(name),
                    whole: false,
                    chevron: false,
                })
                .collect();
            blocks.push(Block::Rows(rows));
        }
        What::Free => blocks.push(Block::Heading(Shown::made(amount(s, d, false)))),
        What::Whole => {
            blocks.push(Block::Heading(Shown::made(amount(s, d, true))));
            let pass = |label, n: u8| {
                button(
                    state,
                    view,
                    Shown::plain(label),
                    Style::Outlined,
                    Press::Passes(n),
                    d.passes == n,
                )
            };
            blocks.push(Block::Buttons(vec![
                pass(s.stick_wipe_one_pass, 1),
                pass(s.stick_wipe_two_passes_label, 2),
            ]));
            blocks.push(Block::Heading(Shown::plain(s.stick_wipe_two_passes)));
        }
    }
    blocks.push(Block::Heading(Shown::plain(s.stick_wipe_within)));
    blocks.push(Block::Heading(Shown::plain(s.stick_wipe_faraday)));
    blocks.push(Block::Heading(Shown::plain(s.stick_wipe_if_a_seed)));
    let cancel = button(
        state,
        view,
        Shown::plain(s.stick_wipe_cancel),
        Style::Outlined,
        Press::Cancel,
        false,
    );
    let mut foot = Vec::new();
    if hold {
        let label = match d.what {
            What::Files if key_file_only(state, listed, view.vaults.key_files_used()) => {
                Text::of(s.stick_wipe_hold_delete_key_file)
            }
            What::Files => Text::fill(
                s.stick_wipe_hold_delete,
                &[count(n).as_str(), files_word(s, n)],
            ),
            What::Free => Text::of(s.stick_wipe_hold_zero_free),
            What::Whole => Text::of(s.stick_wipe_hold_zero_partition),
        };
        blocks.push(Block::Hold(HoldModel {
            label: Shown::made(label),
            tone: HoldTone::Error,
            id: HOLD,
            offered: offer::<Press, Zeroing>(state, &Msg::Press(Press::Held), Press::Held, view),
        }));
    } else {
        let label = Text::fill(
            s.stick_wipe_delete_zeros,
            &[count(n).as_str(), files_word(s, n)],
        );
        let style = if n == 0 { Style::Tonal } else { Style::Filled };
        foot.push(button(
            state,
            view,
            Shown::made(label),
            style,
            Press::Go,
            false,
        ));
    }
    foot.push(cancel);
    dialog(blocks, foot, scroll(0), Some(Press::Cancel))
}

/// The sheet while zeroing: how far, how long left, and Stop. An outside press does not close it.
fn zeroing_sheet<'s>(
    state: &'s State,
    z: &'s Zero,
    view: &View<'s>,
    show: &Show<'s>,
) -> DialogModel<'s, Press> {
    let s = show.strings();
    let title = if z.whole {
        s.stick_wipe_zeroing_title
    } else {
        s.stick_wipe_zeroing
    };
    let percent = z.percent();
    let left = z.since.and_then(|(at, from)| {
        let moved = z.next.saturating_sub(from);
        let spent = view.clock.now_ms.saturating_sub(at);
        (moved > 0 && spent > 0).then(|| {
            let per = spent as f64 / f64::from(moved);
            let this = f64::from(z.total.saturating_sub(z.next.saturating_sub(2)));
            let more = f64::from(z.passes.saturating_sub(z.pass)) * f64::from(z.total);
            ((this + more) * per) as u64
        })
    });
    let percent_text = Text::num(u64::from(percent));
    let line = match left {
        Some(ms) => Text::fill(
            s.stick_wipe_left,
            &[percent_text.as_str(), minutes_text(s, ms).as_str()],
        ),
        None => Text::of(&format!("{percent}%")),
    };
    let mut blocks = vec![
        Block::Headline(Shown::made(Text::fill(title, &[z.label.as_str()]))),
        Block::Busy(BusyModel {
            line: Shown::made(line),
            done: Some(percent as f32 / 100.0),
            phase: None,
        }),
    ];
    if z.passes > 1 {
        blocks.push(Block::Heading(Shown::made(Text::fill(
            s.stick_wipe_pass_count,
            &[
                Text::num(u64::from(z.pass)).as_str(),
                Text::num(u64::from(z.passes)).as_str(),
            ],
        ))));
    }
    blocks.push(Block::Heading(Shown::made(Text::fill(
        s.stick_wipe_keep_medium,
        &[noun(s, view.facts.medium)],
    ))));
    let stop = if z.stop {
        ButtonModel {
            label: Shown::plain(s.stick_wipe_stopping),
            style: Style::Tonal,
            offered: Offered::No,
            chosen: false,
            icon: None,
        }
    } else {
        button(
            state,
            view,
            Shown::plain(s.stick_wipe_stop),
            Style::Tonal,
            Press::Stop,
            false,
        )
    };
    dialog(blocks, vec![stop], scroll(1), None)
}
