use faraday_kernel::{Carried, Ctx, Effects, Feature, Public, View};
use faraday_paper::blank::{BlankCopy, sheet_blank};
use faraday_port::Text;
use faraday_port::ask::PrintJob;
use faraday_port::bytes::Bytes;
use faraday_port::host::Save;

use crate::{CopyOnto, Msg, Out, Press, PrintTemplates, State};

/// The most places a template lists: the rows its places page holds (`faraday_paper::pdf`), so
/// every place counted is printed.
pub(crate) const PLACES_MAX: usize = faraday_paper::pdf::PLACES_MAX;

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
        let copy = match self.copy {
            CopyOnto::Words => BlankCopy::Words,
            CopyOnto::SeedQr => BlankCopy::SeedQr,
            CopyOnto::Both => BlankCopy::Both,
        };
        let mut sheet = sheet_blank(
            usize::from(self.words),
            copy,
            None,
            "mainnet",
            self.places,
        );
        sheet.push_str("paths: blank\n");
        sheet
    }

    /// The file's name.
    pub(crate) fn file_name(&self) -> String {
        let part = match self.copy {
            CopyOnto::Words => "words",
            CopyOnto::SeedQr => "seedqr",
            CopyOnto::Both => "words-seedqr",
        };
        format!("faraday-blank-template-{}-words-{part}.pdf", self.words)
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
                words: 24,
                copy: CopyOnto::Words,
                places: 2,
                busy: false,
                saved: None,
                failed: false,
            },
            Effects::none(),
        )
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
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
