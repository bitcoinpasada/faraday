//! The Nonce check's cards on the step-flow template: the files to check, then the check with
//! its inputs to choose from, the card as Spend's Finish says it (`faraday_present::nonce_card`),
//! why it is not finished, and **Decode it**. Drawing reads what the flow kept and works nothing
//! out; every block is the kit's.

use faraday_kernel::session::FileKind;
use faraday_kernel::{Line, Show, StepFlow, View};
use faraday_nonce_check::NonceCheck;
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{ButtonModel, Offered, Paint, Role, RowModel, Shown, Style};
use faraday_present::nonce_card::{self, SHOWN};
use faraday_present::{ChoiceLine, FlowPress, ShowFlow};
use faraday_strings::Strings;
use faraday_text::Text;

use super::{Checked, NonceFlow, NoncePress, NonceStep, checkable};

/// A press on the flow's card.
type Of = FlowPress<NonceStep, NoncePress>;

fn button<'s>(label: &'static str, style: Style, press: NoncePress) -> ButtonModel<'s, Of> {
    ButtonModel {
        label: Shown::plain(label),
        style,
        offered: Offered::Yes(FlowPress::Own(press)),
        chosen: false,
        icon: None,
    }
}

/// One input's row: its number, how many signatures (`sigs`, counted with the check), and the
/// warning that names it, in the error role. A lookup per warning.
fn input_row<'s>(
    s: &'static Strings,
    check: &NonceCheck,
    i: usize,
    sigs: usize,
    chosen: bool,
) -> RowModel<'s, Of> {
    let count = match sigs {
        0 => Text::of(s.nonce_pane_no_signature),
        1 => Text::of(s.nonce_pane_one_signature),
        n => Text::fill(s.nonce_pane_signatures, &[Text::num(n as u64).as_str()]),
    };
    let warning = if check.mismatched.contains(&i) {
        Some(s.nonce_pane_mismatch)
    } else if check.reused.iter().any(|r| r.inputs.contains(&i)) {
        Some(s.nonce_pane_reused)
    } else if check.used_before.iter().any(|u| u.inputs.contains(&i)) {
        Some(s.nonce_pane_used_before)
    } else {
        None
    };
    RowModel {
        headline: Shown::made(Text::fill(
            s.nonce_check_input,
            &[Text::num(i as u64).as_str()],
        )),
        supporting: Shown::made(count),
        trailing: warning.map(|w| (Shown::plain(w), Paint::Role(Role::Error, 255))),
        offered: Offered::Yes(FlowPress::Own(NoncePress::Input(Some(i)))),
        chosen,
        whole: false,
        chevron: false,
    }
}

impl NonceFlow {
    /// The files of Files the page checks, each a row that checks it, and **Open Files**; with
    /// none, the line that says so over **Open Files**.
    fn choose_card<'s>(&self, view: &View<'s>, show: &Show<'s>) -> Vec<Block<'s, Of>> {
        let s = show.strings();
        let session = view.session;
        let rows: Vec<RowModel<'s, Of>> = session
            .inbox()
            .iter()
            .chain(session.outbox())
            .filter(|f| checkable(f))
            .map(|f| RowModel {
                headline: Shown::made(f.name.duplicate()),
                supporting: Shown::plain(match f.kind {
                    FileKind::Transaction => s.kind_name_finished,
                    _ => s.stick_kind_psbt,
                }),
                trailing: None,
                offered: Offered::Yes(FlowPress::Own(NoncePress::Pick(f.id))),
                chosen: false,
                whole: false,
                chevron: true,
            })
            .collect();
        let files = Block::Buttons(vec![button(
            s.parts_open_files,
            Style::Outlined,
            NoncePress::Files,
        )]);
        if rows.is_empty() {
            return vec![Block::Heading(Shown::plain(s.nonce_screen_none)), files];
        }
        vec![Block::Rows(rows), files]
    }

    /// The check: All inputs and a row per input (at most [`SHOWN`]), the card for the input
    /// chosen with every warning above it, why it is not finished, and **Decode it** where
    /// nothing refuses it.
    fn check_card<'s>(&self, check: &NonceCheck, show: &Show<'s>) -> Vec<Block<'s, Of>> {
        let s = show.strings();
        let mut blocks = Vec::new();
        let sigs = self.sigs();
        if sigs.len() > 1 {
            let mut rows = vec![RowModel {
                headline: Shown::plain(s.nonce_pane_all),
                supporting: Shown::plain(""),
                trailing: None,
                offered: Offered::Yes(FlowPress::Own(NoncePress::Input(None))),
                chosen: self.only().is_none(),
                whole: false,
                chevron: false,
            }];
            rows.extend(
                sigs.iter()
                    .enumerate()
                    .take(SHOWN)
                    .map(|(i, &n)| input_row(s, check, i, n, self.only() == Some(i))),
            );
            blocks.push(Block::Rows(rows));
        }
        blocks.extend(nonce_card::card(s, check, self.only()));
        let finished = self.finished();
        if let Some((words, tone)) = nonce_card::not_finished(s, check, finished) {
            blocks.push(nonce_card::line(words, tone));
        }
        if !check.refused(finished) && !check.held_back() {
            blocks.push(Block::Buttons(vec![button(
                s.step_decode_button,
                Style::Tonal,
                NoncePress::Decode,
            )]));
        }
        blocks
    }
}

impl ShowFlow for NonceFlow {
    type Press = NoncePress;

    /// The Check card's title is the file's name (FLOWS: the page shows the file's name first).
    fn title(&self, step: NonceStep, show: &Show<'_>) -> Line {
        let s = show.strings();
        match (step, self.shown_name()) {
            (NonceStep::Check, Some(name)) => Line::Filled(name.duplicate()),
            (NonceStep::Check, None) => Line::Fixed(s.nonce_pane_file),
            (NonceStep::Choose, _) => Line::Fixed(s.nonce_screen_title),
        }
    }

    fn onward_label(&self, _at: NonceStep, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        show.strings().flow_done
    }

    fn choice(&self, a: &Checked, _show: &Show<'_>) -> ChoiceLine {
        ChoiceLine::plain(Line::Filled(a.0.duplicate()))
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, Of> {
        Content(match (self.at(), self.check()) {
            (NonceStep::Check, Some(check)) => self.check_card(check, show),
            _ => self.choose_card(view, show),
        })
    }
}
