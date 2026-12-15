//! Make a new vault's form and what a press on one of its cards changes (`main`'s
//! `vault/area.rs:2104-2249` and `vault/act_create.rs`). The form holds typed passphrases, so it
//! is wiped at a lock ([`Create`]).

use faraday_kernel::{AtLock, FileId, Holds, Public};
use faraday_pass_field::{Kind, State as PassField};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::cost::{
    CUSTOM, CUSTOM_MEMORY, CUSTOM_START_MIB, DEFAULT_SIZE, MACHINE_MIB, PRESETS, SIZES, Weakest,
    here_limit, machine_seconds, new_file_len, strongest_within, weakest_of,
};
use crate::dice::Dice;
use crate::problem::Problem;

/// Create's steps. The place in a `done` array is `index`.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// The machines it will be opened on.
    Where,
    /// The Argon2id cost.
    Cost,
    /// The name and the passphrases.
    Phrases,
    /// The size: one of the size rows, standing for Opens on and Unlock cost until Customise
    /// opens them.
    Preset,
}

impl Step {
    /// How many steps there are.
    pub const COUNT: usize = 4;

    pub(crate) fn index(self) -> usize {
        match self {
            Step::Where => 0,
            Step::Cost => 1,
            Step::Phrases => 2,
            Step::Preset => 3,
        }
    }
}

/// What typing goes to.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Focus {
    /// The vault's name.
    Name,
    /// Passphrase `i`'s first field, or its second (`true`).
    Phrase(usize, bool),
    /// The dice entry: its rolls, or the roller's number (Faraday Demo).
    Dice,
}

/// The key file Create is asked to make the vault need. Nothing is made or read until Create.
#[derive(Public, PartialEq, Eq)]
pub enum KeyChoice {
    /// No key file.
    None,
    /// A key file drawn at Create.
    Make,
    /// This file in Files (its handle and name), read at Create.
    File(FileId, Text),
}

/// What the dice made for passphrase `i`: its strength holds while the field still holds those
/// words.
struct DiceMade {
    words: SecretText,
    bits: f32,
}

/// Create a vault's form.
pub struct CreateForm {
    pub(crate) open: Option<Step>,
    pub(crate) done: [bool; Step::COUNT],
    pub(crate) customise: bool,
    /// The machines chosen, in `MACHINE_MIB`'s order.
    pub(crate) on: [bool; 5],
    /// This computer is not one the vault is sized for.
    pub(crate) not_here: bool,
    /// The preset chosen, `CUSTOM` for Custom; `None` takes the suggestion.
    pub(crate) preset: Option<usize>,
    /// A custom cost's memory, MiB.
    pub(crate) memory: u32,
    /// The vault's name, which its file is named after: the text-field part's field. Not a secret.
    pub(crate) name: faraday_text_field::State,
    /// Each passphrase, typed twice.
    pub(crate) phrases: Vec<PassField>,
    from_dice: Vec<Option<DiceMade>>,
    pub(crate) error: Option<Problem>,
    pub(crate) key: KeyChoice,
}

impl CreateForm {
    /// The vault's name as typed.
    pub(crate) fn name_text(&self) -> &str {
        self.name.secret().as_str()
    }

    /// The name of the key file chosen, or none.
    pub fn key_name(&self) -> &str {
        match &self.key {
            KeyChoice::File(_, name) => name.as_str(),
            KeyChoice::None | KeyChoice::Make => "",
        }
    }

    /// A new form: on the default size, Light, 64 MiB, which opens on every machine; it opens on
    /// the name and passphrases since the size has a default.
    pub fn starting() -> CreateForm {
        let mut done = [false; Step::COUNT];
        done[Step::Preset.index()] = true;
        let (preset, on) = SIZES[DEFAULT_SIZE];
        CreateForm {
            open: Some(Step::Phrases),
            done,
            customise: false,
            on,
            not_here: false,
            preset: Some(preset),
            memory: CUSTOM_START_MIB,
            name: faraday_text_field::State::new(faraday_text_field::Rules::public()),
            phrases: vec![PassField::pair(
                Kind::Vault,
                faraday_pass_field::Where::VaultCreate,
            )],
            from_dice: vec![None],
            error: None,
            key: KeyChoice::None,
        }
    }

    /// The steps walked, in order: the size and the passphrases, or, once Customise is pressed,
    /// the size, the two cards it stood for, and the passphrases.
    pub fn steps(&self) -> &'static [Step] {
        if self.customise {
            &[Step::Preset, Step::Where, Step::Cost, Step::Phrases]
        } else {
            &[Step::Preset, Step::Phrases]
        }
    }

    /// The step whose card and row stand for `k`: the size for Opens on and Unlock cost until
    /// Customise, else `k`'s own.
    pub fn row_of(&self, k: Step) -> Step {
        match k {
            Step::Where | Step::Cost if !self.customise => Step::Preset,
            _ => k,
        }
    }

    /// Passphrase `i`'s own bits, known only while it is the words the dice made: a typed
    /// passphrase's strength is not measured, nor is Practice's public one.
    pub fn phrase_bits(&self, i: usize, public: &str) -> Option<f32> {
        let made = self.from_dice.get(i)?.as_ref()?;
        let field = self.phrases.get(i)?;
        let same = field.ready() && field.secret().as_str() == made.words.as_str();
        (same && made.words.as_str() != public).then_some(made.bits)
    }

    /// The preset in force: the one chosen, else the largest the weakest machine gives.
    pub fn preset_in_force(&self, here: u32) -> usize {
        self.preset
            .unwrap_or_else(|| strongest_within(weakest_of(here, self.not_here, &self.on).1))
    }

    /// The cost in force: its place (`CUSTOM` for a custom one), memory in MiB and passes.
    pub fn cost(&self, here: u32) -> (usize, u32, u32) {
        match self.preset_in_force(here) {
            CUSTOM => (CUSTOM, self.memory, faraday_vault::file::PASSES),
            k => (k, PRESETS[k].0, PRESETS[k].1),
        }
    }

    /// The size row chosen, while the preset and machines are one of `SIZES`.
    pub fn size_row(&self) -> Option<usize> {
        SIZES
            .iter()
            .position(|(p, on)| self.preset == Some(*p) && self.on == *on && !self.not_here)
    }

    /// The unlock time on each machine chosen, slowest first, and this computer's first unless
    /// dropped: for the summary to word.
    pub fn times(&self, here: u32, here_seconds: f64) -> Vec<(Option<Weakest>, f64)> {
        let (_, mem, passes) = self.cost(here);
        let mut times = Vec::new();
        if !self.not_here {
            times.push((Some(Weakest::ThisComputer), here_seconds));
        }
        for k in (0..MACHINE_MIB.len()).rev().filter(|&k| self.on[k]) {
            times.push((Some(Weakest::Machine(k)), machine_seconds(k, mem, passes)));
        }
        times
    }

    /// The first passphrase's text for a job, a copy that wipes with the job.
    pub(crate) fn first_copy(&self) -> SecretText {
        self.phrases
            .first()
            .map_or_else(SecretText::new, PassField::job_copy)
    }

    /// Fills passphrase `i` with `words`, as the dice made them, `bits` strong.
    pub(crate) fn fill_from_dice(&mut self, i: usize, words: &str, bits: f32, public: bool) {
        let (words, bits) = if public {
            (crate::PUBLIC_PASSPHRASE, 0.0)
        } else {
            (words, bits)
        };
        if let (Some(_), Some(slot)) = (self.phrases.get(i), self.from_dice.get_mut(i)) {
            *slot = Some(DiceMade {
                words: SecretText::of(words),
                bits,
            });
        }
    }

    pub(crate) fn wipe(&mut self) {
        for field in &mut self.phrases {
            AtLock::at_lock(field);
        }
        self.from_dice.clear();
        AtLock::at_lock(&mut self.name);
    }

    fn holds_secret(&self) -> bool {
        self.phrases.iter().any(PassField::holds_any)
    }
}

/// Whether the answer of step `later` still holds after an earlier one changed: the unlock cost
/// while its memory is within what the machines chosen can open; the passphrases and the name
/// always.
pub(crate) fn later_fits(form: &CreateForm, free: Option<u32>, later: Step) -> bool {
    match later {
        Step::Cost => {
            let here = here_limit(free, new_file_len());
            form.cost(here).1 <= weakest_of(here, form.not_here, &form.on).1
        }
        _ => true,
    }
}

/// After step `changed` was answered again: the later answers that no longer fit are cleared,
/// their steps to be gone through again.
pub(crate) fn keep_what_fits(form: &mut CreateForm, free: Option<u32>, changed: Step) {
    let later: Vec<Step> = form
        .steps()
        .iter()
        .copied()
        .skip_while(|&s| s != changed)
        .skip(1)
        .filter(|&k| !later_fits(form, free, k))
        .collect();
    for k in later {
        form.done[k.index()] = false;
    }
}

/// Step `k` opened, from Your choices or by Back. Returns the focus to take, `Some(None)` to drop
/// it.
pub(crate) fn open_step(
    form: &mut CreateForm,
    k: Step,
    current: Option<Focus>,
) -> Option<Option<Focus>> {
    // A step left with the passphrases open has been reached.
    if form.open == Some(Step::Phrases) && k != Step::Phrases {
        form.done[Step::Phrases.index()] = true;
    }
    form.open = Some(k);
    if k == Step::Phrases {
        Some(Some(Focus::Phrase(0, false)))
    } else if matches!(current, Some(Focus::Phrase(..) | Focus::Name)) {
        // Typing goes nowhere on a card with no field.
        Some(None)
    } else {
        None
    }
}

/// Step `k` answered, by the container's Continue or a choice that moves on by itself: the first
/// step not done opens; with all done, the one after this, or this one: a step is always open.
/// Returns the focus to take.
pub(crate) fn next_step(form: &mut CreateForm, k: Step) -> Option<Option<Focus>> {
    form.done[k.index()] = true;
    let order = form.steps();
    let after = order
        .iter()
        .position(|&i| i == k)
        .and_then(|p| order.get(p + 1));
    form.open = order
        .iter()
        .copied()
        .find(|i| !form.done[i.index()])
        .or(after.copied())
        .or(Some(k));
    form.error = None;
    (form.open == Some(Step::Phrases)).then_some(Some(Focus::Phrase(0, false)))
}

/// A press on one of the form's cards. Returns the focus to take, `Some(None)` to drop it.
pub(crate) fn card(form: &mut CreateForm, free: Option<u32>, press: Card) -> Option<Option<Focus>> {
    let mut focus = None;
    match press {
        Card::Here => {
            form.not_here = !form.not_here;
            form.error = None;
            keep_what_fits(form, free, Step::Where);
        }
        Card::Machine(k) => {
            if k < form.on.len() {
                form.on[k] = !form.on[k];
                form.error = None;
            }
            keep_what_fits(form, free, Step::Where);
        }
        Card::Preset(k) => {
            form.preset = Some(k.min(CUSTOM));
            form.error = None;
            keep_what_fits(form, free, Step::Cost);
        }
        Card::SizeRow(k) => {
            if let Some(&(preset, on)) = SIZES.get(k) {
                // A size chosen stands for Opens on and Unlock cost again.
                form.customise = false;
                form.preset = Some(preset);
                form.on = on;
                form.not_here = false;
                form.error = None;
            }
        }
        Card::Customise => {
            // The two cards open on the preset's values, to be walked through in order.
            form.customise = true;
            for k in [Step::Where, Step::Cost] {
                form.done[k.index()] = false;
            }
            form.open = Some(Step::Where);
            form.error = None;
            focus = Some(None);
        }
        Card::Memory(k) => {
            form.memory = CUSTOM_MEMORY[k.min(CUSTOM_MEMORY.len() - 1)];
            form.preset = Some(CUSTOM);
        }
        Card::Focus(i, second) => {
            focus = Some(Some(Focus::Phrase(i, second)));
        }
        Card::Name => focus = Some(Some(Focus::Name)),
    }
    focus
}

/// A press on the form's cards (`main`'s `VaultAction::C*`).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Card {
    /// Here, on this computer.
    Here,
    /// A machine to size the vault for.
    Machine(usize),
    /// A preset size.
    Preset(usize),
    /// A row of the size list, by its index.
    SizeRow(usize),
    /// Customise the size.
    Customise,
    /// A memory setting.
    Memory(usize),
    /// A field gained or lost focus.
    Focus(usize, bool),
    /// The vault's name.
    Name,
}

/// What a lock does to the form: the form goes, with its typed passphrases and the words dice made.
/// A newtype, since a state marked for a lock must itself be wiped by one.
pub struct Create {
    pub(crate) form: Option<CreateForm>,
    pub(crate) dice: Dice,
    pub(crate) focus: Option<Focus>,
    /// Add a key file's dialog, where it is up.
    pub(crate) key_sheet: Option<KeySheet>,
}

/// Add a key file's dialog over Make a new vault (`main`'s `create_key.rs`): its two ways to
/// have one, or the list of Files' files a key file is chosen from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum KeySheet {
    /// The warning, Make a key file and Choose a file.
    Ways,
    /// The files of Files that are not vaults.
    Pick,
}

impl Create {
    pub(crate) fn none() -> Create {
        Create {
            form: None,
            dice: Dice::default(),
            focus: None,
            key_sheet: None,
        }
    }

    /// Ends the form: nothing of it is kept, dice and focus included.
    pub(crate) fn drop_form(&mut self) {
        if let Some(form) = self.form.as_mut() {
            form.wipe();
        }
        self.form = None;
        self.dice.close();
        self.focus = None;
        self.key_sheet = None;
    }
}

impl AtLock for Create {
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            // Typed passphrases; the dice rolls are the entry's own to declare.
            typed: self.form.as_ref().is_some_and(CreateForm::holds_secret),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    /// Nothing typed leaves the screen's reach but what was typed stays: the eyes close.
    fn hide(&mut self) {
        if let Some(form) = self.form.as_mut() {
            for field in &mut form.phrases {
                AtLock::hide(field);
            }
        }
    }

    fn stick_arrived(&mut self) {
        if let Some(form) = self.form.as_mut() {
            for field in &mut form.phrases {
                AtLock::stick_arrived(field);
            }
            // The words the dice made go with the passphrase they were filled in as.
            form.from_dice.fill_with(|| None);
        }
    }

    fn at_lock(&mut self) {
        self.drop_form();
    }
}
