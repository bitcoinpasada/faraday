//! The Vault question a wallet flow asks first, loaded keys or not (F351 points 10 and 11;
//! `docs/FLOW-CONTAINER.md` §8.1): "Use a vault you already have on a stick?". Make a new wallet
//! asks it, and Restore asks it the same way, by calling this part: no flow words the question,
//! its warning or its answers itself.
//!
//! A flow keeps a [`VaultFirst`] in its own state, offers each [`VaultPress`] through its gate
//! after [`VaultFirst::refuses`], sends it to [`VaultFirst::take`], puts its answer in Your choices
//! with [`choice`], words a refusal with [`words`] and declares the step's card from
//! [`VaultFirst::blocks`]. After each message it calls [`VaultFirst::settle`], so an answer naming
//! a vault that has closed is gone.
//!
//! The answers: each vault already open in Faraday ("Vault: Family"); **No** ("Vault: none"); and
//! **Open a vault on a stick**. With nothing loaded the last sends the person to Vaults, where the
//! stick is brought in and its vault unlocked, and Back there comes back to this question with the
//! open vault among its answers; while keys are
//! loaded it shows the warning that a vault already on a stick cannot be opened now, whose answers
//! are the open vaults, **Continue without it** and **Lock and start again** (which asks first,
//! [`lock_question`]). The lock with the flow resumed after it is not built: it is refused as not
//! built yet, drawn dimmed.

use faraday_kernel::{Line, Public, View};
use faraday_keys::vault::VaultId;
use faraday_organisms::content::Block;
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, ChoiceModel, Offered, OptionRow, Pressed, Shown, Style,
};
use faraday_strings::Strings;
use faraday_text::Text;

use crate::flow::Question;

/// The answer to the Vault question: what Your choices shows on its row.
#[derive(Public, PartialEq)]
pub enum VaultAnswer {
    /// No vault now: "Vault: none". A new vault can be set up later by the backup plan.
    Without,
    /// A vault open in Faraday backs the wallet up: its handle, and the name it showed when it
    /// was chosen (empty where it showed none).
    Open(VaultId, Text),
}

/// Why a press on the Vault question is refused.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum VaultWhy {
    /// A press the card does not draw now: a vault no longer open, or the warning's answers
    /// while it does not stand.
    NotOffered,
    /// The lock the flow resumes after: not built yet.
    NotBuilt,
}

/// What a press on the Vault question did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Taken {
    /// The question is answered: the flow goes on to the step after it.
    Answered,
    /// The question stays: the warning came, or nothing changed.
    Stays,
    /// A vault on a stick is to be opened, nothing being loaded: the flow's parent shows Vaults,
    /// and the question stays for the way back.
    Vaults,
}

/// A press on the Vault question's card.
#[derive(Clone, PartialEq, Pressed)]
pub enum VaultPress {
    /// A vault already open in Faraday, by its handle.
    Open(VaultId),
    /// **Open a vault on a stick**: with nothing loaded it opens the vault here; with keys loaded
    /// it shows the warning.
    Stick,
    /// **No**: "Vault: none".
    No,
    /// The warning's **Continue without it**: "Vault: none".
    Without,
    /// The warning's **Lock and start again**.
    LockAgain,
}

/// The Vault question's state, kept in the flow's own state: the answer and whether the
/// warning stands. Public: it holds a handle and a name, never a secret.
#[derive(Public, PartialEq)]
pub struct VaultFirst {
    answer: Option<VaultAnswer>,
    warned: bool,
}

impl Default for VaultFirst {
    fn default() -> Self {
        VaultFirst::new()
    }
}

/// Whether the session holds any key: a vault on a stick cannot be opened then.
fn loaded(view: &View<'_>) -> bool {
    !view.session.keys().is_empty()
}

/// The name an open vault shows: its label or the file it came from; empty where it has none.
fn name_of(view: &View<'_>, id: VaultId) -> Text {
    view.vaults.name_of(id).cloned().unwrap_or_default()
}

/// A vault's name as drawn: its own, else "vault".
fn named(name: Text, s: &'static Strings) -> Line {
    if name.is_empty() {
        Line::Fixed(s.vaults_vault)
    } else {
        Line::Filled(name)
    }
}

impl VaultFirst {
    /// The question not yet answered, the warning down.
    #[must_use]
    pub fn new() -> VaultFirst {
        VaultFirst {
            answer: None,
            warned: false,
        }
    }

    /// The question answered "Vault: none": a flow begun past it (from a key or a wallet held,
    /// which are loaded, so no vault on a stick can be opened) or carried across a move.
    #[must_use]
    pub fn without() -> VaultFirst {
        VaultFirst {
            answer: Some(VaultAnswer::Without),
            warned: false,
        }
    }

    /// The answer given, if any.
    #[must_use]
    pub fn answer(&self) -> Option<&VaultAnswer> {
        self.answer.as_ref()
    }

    /// The open vault chosen, if one was: what the backup plan saves into.
    #[must_use]
    pub fn vault(&self) -> Option<VaultId> {
        match self.answer {
            Some(VaultAnswer::Open(id, _)) => Some(id),
            Some(VaultAnswer::Without) | None => None,
        }
    }

    /// Whether the warning stands (keys loaded, a vault on a stick asked for).
    #[must_use]
    pub fn warned(&self) -> bool {
        self.warned
    }

    /// Back from the warning returns to the question: true where it stood and is put away.
    pub fn unwarn(&mut self) -> bool {
        core::mem::replace(&mut self.warned, false)
    }

    /// Why `press` is refused now, if it is.
    #[must_use]
    pub fn refuses(&self, press: &VaultPress, view: &View<'_>) -> Option<VaultWhy> {
        match press {
            VaultPress::Open(id) => {
                (!view.vaults.open().ids().any(|v| v == *id)).then_some(VaultWhy::NotOffered)
            }
            // With keys loaded it brings the warning, with nothing loaded Vaults.
            VaultPress::Stick => self.warned.then_some(VaultWhy::NotOffered),
            VaultPress::No => self.warned.then_some(VaultWhy::NotOffered),
            VaultPress::Without => (!self.warned).then_some(VaultWhy::NotOffered),
            VaultPress::LockAgain if !self.warned => Some(VaultWhy::NotOffered),
            VaultPress::LockAgain => Some(VaultWhy::NotBuilt),
        }
    }

    /// Takes a press the flow offered (`refuses` said none): the answer it gives, or the warning.
    pub fn take(&mut self, press: VaultPress, view: &View<'_>) -> Taken {
        match press {
            VaultPress::Open(id) => {
                self.answer = Some(VaultAnswer::Open(id, name_of(view, id)));
                self.warned = false;
                Taken::Answered
            }
            VaultPress::No | VaultPress::Without => {
                self.answer = Some(VaultAnswer::Without);
                self.warned = false;
                Taken::Answered
            }
            VaultPress::Stick if loaded(view) => {
                self.warned = true;
                Taken::Stays
            }
            VaultPress::Stick => Taken::Vaults,
            VaultPress::LockAgain => Taken::Stays,
        }
    }

    /// After every message and notice: an answer naming a vault no longer open is gone, so the
    /// row reads "Not chosen yet" again; the warning goes once no key is loaded.
    pub fn settle(&mut self, view: &View<'_>) {
        if let Some(id) = self.vault()
            && !view.vaults.open().ids().any(|v| v == id)
        {
            self.answer = None;
        }
        if self.warned && !loaded(view) {
            self.warned = false;
        }
    }

    /// The step's card: the question at its top line, then its answers, or the warning and its
    /// answers. `offer` is each press as the flow's gate offers it. The open vaults are rows, a
    /// press on one taking it; the rest are buttons, so one refused is drawn dimmed alone.
    pub fn blocks<'s, P>(
        &self,
        view: &View<'_>,
        s: &'static Strings,
        offer: impl Fn(VaultPress) -> Offered<P>,
    ) -> Vec<Block<'s, P>> {
        let chosen = self.vault();
        let mut blocks: Vec<Block<'s, P>> = vec![Block::Heading(Shown::plain(if self.warned {
            s.vault_first_warning_head
        } else {
            s.vault_first_question
        }))];
        if self.warned {
            blocks.push(Block::Caution(CautionModel {
                text: Shown::plain(s.vault_first_warning),
                size: CautionSize::Body,
            }));
        }
        let rows: Vec<OptionRow<'s, P>> = view
            .vaults
            .open()
            .ids()
            .filter_map(|id| {
                let press = match offer(VaultPress::Open(id)) {
                    Offered::Yes(p) | Offered::Refused(p, _) => p,
                    Offered::No => return None,
                };
                let name = match named(name_of(view, id), s) {
                    Line::Fixed(word) => Shown::plain(word),
                    Line::Filled(text) => Shown::made(text),
                };
                Some(OptionRow {
                    name,
                    line: Shown::plain(s.vault_first_open_line),
                    on: chosen == Some(id),
                    press,
                    tip: None,
                })
            })
            .collect();
        if !rows.is_empty() {
            blocks.push(Block::Choose(ChoiceModel {
                rows,
                more: None,
                enabled: true,
            }));
        }
        let buttons = if self.warned {
            vec![
                ButtonModel::new(
                    Shown::plain(s.vault_first_without),
                    Style::Tonal,
                    offer(VaultPress::Without),
                ),
                ButtonModel::new(
                    Shown::plain(s.vault_first_lock_again),
                    Style::Text,
                    offer(VaultPress::LockAgain),
                ),
            ]
        } else {
            vec![
                ButtonModel::new(
                    Shown::plain(s.vault_first_on_stick),
                    Style::Tonal,
                    offer(VaultPress::Stick),
                ),
                ButtonModel::new(
                    Shown::plain(s.vault_first_no),
                    Style::Tonal,
                    offer(VaultPress::No),
                ),
            ]
        };
        blocks.push(Block::Buttons(buttons));
        blocks
    }
}

/// The question's answer as its row in Your choices shows it: "None" or the vault's name.
#[must_use]
pub fn choice(answer: &VaultAnswer, s: &'static Strings) -> Line {
    match answer {
        VaultAnswer::Without => Line::Fixed(s.vault_first_none),
        VaultAnswer::Open(_, name) => named(name.clone(), s),
    }
}

/// What a refused press on the question says.
#[must_use]
pub fn words(why: VaultWhy, s: &'static Strings) -> Text {
    match why {
        // A press the card does not draw now reads as every flow's refused press does.
        VaultWhy::NotOffered | VaultWhy::NotBuilt => Text::of(s.keygen_not_yet),
    }
}

/// The question **Lock and start again** asks first (F351 point 10): what the lock clears, then
/// Keep going and Lock and start again, as text buttons, a press beside it keeping the step. The
/// flow declares it through `ShowFlow::question` while it waits on the answer.
#[must_use]
pub fn lock_question<P: Clone>(s: &'static Strings, keep: P, lock: P) -> Question<P> {
    Question {
        head: Line::Fixed(s.vault_first_lock_head),
        lines: vec![Text::of(s.vault_first_lock_line)],
        answers: vec![
            (s.flow_keep_going, keep.clone()),
            (s.vault_first_lock_again, lock),
        ],
        close: keep,
    }
}
