use faraday_kernel::{Carried, Ctx, Effects, Feature, Public, View};
use faraday_paper::blank::{BlankCopy, sheet_blank};
use faraday_port::Text;
use faraday_port::ask::PrintJob;
use faraday_port::bytes::Bytes;
use faraday_port::host::{Open, Openable, Save};

use crate::{CodexCopy, CopyOnto, Msg, Out, Press, PrintTemplates, State, Template};

/// The most places a template lists: the rows its places page holds (`faraday_paper::pdf`), so
/// every place counted is printed.
pub(crate) const PLACES_MAX: usize = faraday_paper::pdf::PLACES_MAX;

/// The lengths of a codex32 template, in characters.
pub(crate) const LENGTHS: [u8; 3] = [48, 74, 127];

/// The sizes of a Krux code's template, in squares a side: QR versions 2 to 5.
pub(crate) const SIZES: [u8; 4] = [25, 29, 33, 37];

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// A save or a print is under way.
    Busy,
    /// One place is the fewest; the rows the places page holds the most.
    Bounds,
}

impl State {
    /// The sheet file: the blank sheet with no wallet, the network "mainnet", the places and
    /// what is copied, with the blank Spend paths block to fill in by hand (§3.8).
    pub(crate) fn sheet(&self) -> String {
        match self.form {
            Template::Codex32 => {
                return format!(
                    "faraday-sheet 1\nkind: codex32\nchars: {}\ncopy: {}\nworksheets: {}\nplaces: {}\n",
                    self.chars,
                    self.codex_copy.line(),
                    if self.worksheets { "yes" } else { "no" },
                    self.places
                );
            }
            Template::Krux => {
                return format!(
                    "faraday-sheet 1\nkind: krux\nside: {}\nplaces: {}\n",
                    self.size, self.places
                );
            }
            Template::Words => {}
        }
        let copy = match self.copy {
            CopyOnto::Words => BlankCopy::Words,
            CopyOnto::SeedQr => BlankCopy::SeedQr,
            CopyOnto::Both => BlankCopy::Both,
        };
        let mut sheet = sheet_blank(usize::from(self.words), copy, None, "mainnet", self.places);
        sheet.push_str("paths: blank\n");
        sheet
    }

    /// The file's name.
    pub(crate) fn file_name(&self) -> String {
        match self.form {
            Template::Codex32 => {
                return format!(
                    "faraday-blank-template-codex32-{}-chars-{}{}.pdf",
                    self.chars,
                    self.codex_copy.file_part(),
                    if self.worksheets { "-worksheets" } else { "" }
                );
            }
            Template::Krux => {
                return format!("faraday-blank-template-krux-code-{0}x{0}.pdf", self.size);
            }
            Template::Words => {}
        }
        let part = match self.copy {
            CopyOnto::Words => "words",
            CopyOnto::SeedQr => "seedqr",
            CopyOnto::Both => "words-seedqr",
        };
        format!("faraday-blank-template-{}-words-{part}.pdf", self.words)
    }
}

impl CodexCopy {
    /// The sheet file's `copy:` value.
    fn line(self) -> &'static str {
        match self {
            CodexCopy::String => "string",
            CodexCopy::Codex32Qr => "codex32qr",
            CodexCopy::Both => "string codex32qr",
            CodexCopy::Grids => "codex32qr-4",
        }
    }

    /// The part of the file's name.
    fn file_part(self) -> &'static str {
        match self {
            CodexCopy::String => "string",
            CodexCopy::Codex32Qr => "codex32qr",
            CodexCopy::Both => "string-codex32qr",
            CodexCopy::Grids => "codex32qr-4",
        }
    }
}

impl State {
    /// A codex32 length: the Codex32QR grid is for 48 characters only and the worksheets are
    /// published for 48 and 74, so a choice that no longer holds goes back to the string and to
    /// none. A length that is not one of the three is ignored.
    fn set_chars(&mut self, chars: u8) {
        if !LENGTHS.contains(&chars) {
            return;
        }
        self.chars = chars;
        if chars != 48 {
            self.codex_copy = CodexCopy::String;
        }
        if chars == 127 {
            self.worksheets = false;
        }
    }

    /// What a codex32 card is copied onto: the grid only at 48 characters.
    fn set_codex_copy(&mut self, copy: CodexCopy) {
        if copy == CodexCopy::String || self.chars == 48 {
            self.codex_copy = copy;
        }
    }

    /// A choice made: what was said of the last file no longer holds.
    fn changed(&mut self) {
        self.saved = None;
        self.failed = false;
    }

    /// The worksheets: none at 127 characters.
    fn set_worksheets(&mut self, on: bool) {
        self.worksheets = on && self.chars != 127;
    }
}

impl Feature for PrintTemplates {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (
            State {
                form: Template::Words,
                chars: 48,
                codex_copy: CodexCopy::String,
                worksheets: false,
                size: 33,
                words: 24,
                copy: CopyOnto::Words,
                places: 2,
                busy: false,
                saved: None,
                open_failed: false,
                failed: false,
            },
            Effects::none(),
        )
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        if let Msg::Press(
            Press::Form(_)
            | Press::Length(_)
            | Press::CodexCopy(_)
            | Press::Worksheets(_)
            | Press::Size(_)
            | Press::WordCount(_)
            | Press::Copy(_)
            | Press::Fewer
            | Press::More,
        ) = msg
        {
            state.changed();
        }
        match msg {
            Msg::Shown => {
                state.changed();
                state.open_failed = false;
                Effects::none()
            }
            Msg::Press(Press::Form(form)) => {
                state.form = form;
                Effects::none()
            }
            Msg::Press(Press::Length(n)) => {
                state.set_chars(n);
                Effects::none()
            }
            Msg::Press(Press::CodexCopy(copy)) => {
                state.set_codex_copy(copy);
                Effects::none()
            }
            Msg::Press(Press::Worksheets(on)) => {
                state.set_worksheets(on);
                Effects::none()
            }
            Msg::Press(Press::Size(n)) => {
                if SIZES.contains(&n) {
                    state.size = n;
                }
                Effects::none()
            }
            Msg::Press(Press::Open) => {
                let Some(path) = state.saved.as_ref() else {
                    return Effects::none();
                };
                state.open_failed = false;
                Effects::none().ask(Open(Openable::File(path.duplicate())), (), |(), r| {
                    Msg::Opened(r)
                })
            }
            Msg::Opened(r) => {
                state.open_failed = r.is_err();
                Effects::none()
            }
            Msg::Press(Press::WordCount(n)) => {
                if n == 12 || n == 24 {
                    state.words = n;
                }
                Effects::none()
            }
            Msg::Press(Press::Copy(c)) => {
                state.copy = c;
                Effects::none()
            }
            Msg::Press(Press::Fewer) => {
                state.places = state.places.saturating_sub(1).max(1);
                Effects::none()
            }
            Msg::Press(Press::More) => {
                state.places = (state.places + 1).min(PLACES_MAX);
                Effects::none()
            }
            Msg::Press(press @ (Press::Print | Press::Save)) => {
                state.saved = None;
                state.open_failed = false;
                state.failed = false;
                // Costs a QR encoding and a picture drawn (`faraday_paper::pdf::sheet`).
                let Ok(pdf) = faraday_paper::pdf::sheet(cx.compute, &state.sheet()) else {
                    state.failed = true;
                    return Effects::none();
                };
                state.busy = true;
                let name = Text::of(&state.file_name());
                let bytes = Bytes::new(pdf);
                if press == Press::Print {
                    Effects::none().ask(
                        PrintJob {
                            name,
                            pdf: bytes,
                            holds_secret: false,
                        },
                        (),
                        |(), r| Msg::Printed(r),
                    )
                } else {
                    Effects::none().ask(Save { name, bytes }, (), |(), r| Msg::Saved(r))
                }
            }
            Msg::Saved(r) => {
                state.busy = false;
                match r {
                    Ok(path) => state.saved = Some(path),
                    Err(_) => state.failed = true,
                }
                Effects::none()
            }
            Msg::Printed(r) => {
                state.busy = false;
                state.failed = r.is_err();
                Effects::none()
            }
        }
    }

    fn refuses(state: &State, msg: &Msg, _view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Press(Press::Print | Press::Save) if state.busy => Some(Refusal::Busy),
            Msg::Press(Press::Fewer) if state.places <= 1 => Some(Refusal::Bounds),
            Msg::Press(Press::More) if state.places >= PLACES_MAX => Some(Refusal::Bounds),
            _ => None,
        }
    }
}
