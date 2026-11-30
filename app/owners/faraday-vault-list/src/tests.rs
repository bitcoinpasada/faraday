//! The list and Create a vault: what refuses Create and in which order, the file a vault gets,
//! what a lock wipes, and what the owner answers.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Feature};
use faraday_pass_field::{Msg as PassMsg, update as pass_update};
use faraday_text::secret::SecretText;

use crate::cost::{LIGHT_MIB, SIZES, here_limit, need_mib, new_file_len, strongest_within};
use crate::form::{Card, CreateForm, Step, card};
use crate::name::{NAME_MAX, free_vault_name, label_of, vault_stem};
use crate::problem::Problem;
use crate::state::State;
use crate::update::create_refusal;

/// Sets the first passphrase and its repeat.
fn typed(form: &mut CreateForm, again: &str, first: &str) {
    let view = TestView::device();
    let cx = view.ctx();
    let _ = seen(pass_update(
        &mut form.phrases[0],
        PassMsg::FillFirst(SecretText::of(first)),
        &cx,
    ));
    let _ = seen(pass_update(
        &mut form.phrases[0],
        PassMsg::FillAgain(SecretText::of(again)),
        &cx,
    ));
}

/// Invariant: a Windows device name is never a vault's file name, the name keeps ASCII letters, digits, `-` and `_` and is cut at the most.
/// Regression: a vault named com0 or lpt0 was written under a Windows device name.
/// Owner: app
#[test]
fn a_vault_stem_is_a_safe_file_name() {
    assert_eq!(vault_stem("com0").as_str(), "com0-vault");
    assert_eq!(vault_stem("LPT9").as_str(), "LPT9-vault");
    assert_eq!(vault_stem("Con").as_str(), "Con-vault");
    assert_eq!(vault_stem("  My  vault! é ").as_str(), "My-vault");
    assert_eq!(vault_stem("***").as_str(), "vault");
    assert_eq!(vault_stem(&"a".repeat(100)).len(), NAME_MAX);
    assert_eq!(vault_stem("-x-").as_str(), "x");
}

/// Invariant: a name is taken by a file of that name in any case or by its key file's name, and the numbering ends at 100 without a check.
/// Regression: the Create line showed a name the file would not get (fix f672dc9b3).
/// Owner: app
#[test]
fn a_free_name_is_numbered_when_taken() {
    let none = || [].into_iter();
    assert_eq!(free_vault_name("a", none()).as_str(), "a.kdbx");
    let held = ["A.KDBX", "a-2.keyx"];
    assert_eq!(free_vault_name("a", held.into_iter()).as_str(), "a-3.kdbx");
    let all: Vec<String> = std::iter::once("a.kdbx".to_owned())
        .chain((2..100).map(|n| format!("a-{n}.kdbx")))
        .collect();
    let all = all.iter().map(String::as_str);
    assert_eq!(free_vault_name("a", all).as_str(), "a-100.kdbx");
}

/// Invariant: the document's label is the name trimmed and cut to 64 bytes at a character boundary, and empty gives none.
/// Regression: a long multi-byte name was cut inside a character.
/// Owner: app
#[test]
fn a_label_is_cut_at_a_character_boundary() {
    assert_eq!(label_of("  "), None);
    let long = "é".repeat(40);
    assert_eq!(label_of(&long).map(str::len), Some(64));
    assert_eq!(label_of(" x "), Some("x"));
}

/// Invariant: Create refuses in `main`'s order: a stick, a step not done, an empty passphrase, one not typed twice alike, a cost this computer cannot allocate.
/// Regression: a refusal was worded for a later cause while an earlier one still held.
/// Owner: app
#[test]
fn create_refuses_in_main_s_order() {
    let mut form = CreateForm::starting();
    // A stick first, whatever else is wrong.
    assert_eq!(
        create_refusal(&form, true, Some(4000)),
        Some((None, Problem::RemoveFirst))
    );
    // A step other than the passphrases not done.
    form.customise = true;
    assert_eq!(
        create_refusal(&form, false, Some(4000)),
        Some((Some(Step::Where), Problem::FinishStep(1)))
    );
    form.done[Step::Where.index()] = true;
    assert_eq!(
        create_refusal(&form, false, Some(4000)),
        Some((Some(Step::Cost), Problem::FinishStep(2)))
    );
    form.done[Step::Cost.index()] = true;
    assert_eq!(
        create_refusal(&form, false, Some(4000)),
        Some((Some(Step::Phrases), Problem::EveryPassphrase))
    );
    typed(&mut form, "other", "one passphrase");
    assert_eq!(
        create_refusal(&form, false, Some(4000)),
        Some((Some(Step::Phrases), Problem::EachPassphrase))
    );
    typed(&mut form, "one passphrase", "one passphrase");
    assert_eq!(create_refusal(&form, false, Some(4000)), None);
}

/// Invariant: a cost this computer cannot allocate is refused, and a computer that does not say what it has free makes only Light's.
/// Regression: Create wrote a vault the computer could not open.
/// Owner: app
#[test]
fn memory_is_checked_against_what_is_free() {
    let mut form = CreateForm::starting();
    typed(&mut form, "abc", "abc");
    form.preset = Some(3);
    assert_eq!(
        create_refusal(&form, false, None),
        Some((None, Problem::MemoryUnknown))
    );
    let need = need_mib(512, new_file_len());
    assert_eq!(
        create_refusal(&form, false, Some(need - 1)),
        Some((None, Problem::ChooseACost))
    );
    assert_eq!(create_refusal(&form, false, Some(need)), None);
    form.preset = Some(0);
    assert_eq!(create_refusal(&form, false, None), None);
}

/// Invariant: a new vault's form starts on Light, which opens on every machine, with the passphrases open, and the weakest machine ticked limits the cost.
/// Regression: the untouched form's size was not the first row.
/// Owner: app
#[test]
fn a_new_form_starts_on_light() {
    let form = CreateForm::starting();
    assert_eq!(form.open, Some(Step::Phrases));
    assert!(form.done[Step::Preset.index()]);
    assert_eq!(
        form.cost(here_limit(Some(4000), new_file_len())).1,
        LIGHT_MIB
    );
    assert_eq!(form.size_row(), Some(0));
    // The Pi Zero's half of 512 MiB is 256, which a preset may reach.
    assert_eq!(strongest_within(256), 2);
    assert_eq!(SIZES[0].0, 0);
}

/// Invariant: a machine ticked or dropped clears the cost answer that no longer fits its memory.
/// Regression: Your choices rows went forward over answers that no longer held (fix 456e22c51).
/// Owner: app
#[test]
fn a_cost_that_no_longer_fits_is_asked_again() {
    let mut form = CreateForm::starting();
    form.customise = true;
    form.done = [true; Step::COUNT];
    // Strong, 1024 MiB, with only the PCs ticked.
    form.on = [true, false, false, false, false];
    card(&mut form, Some(4000), Card::Preset(4), true, None);
    assert!(form.done[Step::Cost.index()]);
    // The Pi 3, with 1 GiB, is ticked: its half is 512.
    card(&mut form, Some(4000), Card::Machine(3), true, None);
    assert!(!form.done[Step::Cost.index()]);
}

/// Invariant: a lock wipes a Create form's passphrases, name and dice rolls, and leaves nothing typed held.
/// Regression: a form open at a lock kept its typed passphrase.
/// Owner: app
#[test]
fn a_lock_wipes_the_form() {
    let mut state = State::new();
    state.create.form = Some(CreateForm::starting());
    typed(
        state.create.form.as_mut().unwrap(),
        "secret one",
        "secret one",
    );
    state.create.dice.start(0);
    assert!(state.holds().typed);
    state.at_lock();
    assert!(!state.holds().typed);
    assert!(state.create.form.is_none());
    assert!(!state.create.dice.holds());
}

/// Invariant: Practice's own passphrase is not measured, typed ones are not, and dice words are, for as long as the field holds them.
/// Regression: a typed passphrase showed the strength of the dice words it replaced.
/// Owner: app
#[test]
fn strength_is_known_only_for_the_dice_words() {
    use crate::strength::{Strength, weakest};
    let mut form = CreateForm::starting();
    assert_eq!(weakest(&form, 10.0, false), Strength::NoPassphrase);
    typed(&mut form, "typed", "typed");
    assert_eq!(weakest(&form, 10.0, false), Strength::NotMeasured);
    form.fill_from_dice(0, "alpha bravo", 25.0, false);
    typed(&mut form, "alpha bravo", "alpha bravo");
    assert_eq!(weakest(&form, 10.0, false), Strength::Bits(35.0));
    typed(&mut form, "changed", "changed");
    assert_eq!(weakest(&form, 10.0, false), Strength::NotMeasured);
    form.fill_from_dice(0, "alpha bravo", 25.0, true);
    typed(&mut form, "faraday", "faraday");
    assert_eq!(weakest(&form, 10.0, true), Strength::Public);
}

/// Invariant: opening Create asks what the computer has free, and a press of Create that is refused draws no randomness and starts no job.
/// Regression: a refused Create started a make, or a form was opened without its memory asked.
/// Owner: app
#[test]
fn a_refused_create_starts_nothing() {
    use crate::{Msg, Press, VaultList};
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = State::new();
    let fx = seen(VaultList::update(
        &mut state,
        Msg::Press(Press::Create),
        &cx,
    ));
    assert_eq!(fx.asks.len(), 1);
    assert!(state.creating());
    let fx = seen(VaultList::update(&mut state, Msg::Press(Press::Go), &cx));
    assert!(fx.changes.is_empty() && fx.jobs.is_empty());
    assert_eq!(
        state.form().and_then(|f| f.error),
        Some(Problem::EveryPassphrase)
    );
    assert!(!state.busy());
}

/// Invariant: a page left gives the form up with its typed passphrase, a vault being made stays.
/// Regression: a passphrase typed on Create stayed after the person went to another page.
/// Owner: app
#[test]
fn leaving_the_page_gives_the_form_up() {
    use crate::{Msg, Press, VaultList};
    use faraday_kernel::Notice;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = State::new();
    let _ = seen(VaultList::update(
        &mut state,
        Msg::Press(Press::Create),
        &cx,
    ));
    typed(state.create.form.as_mut().unwrap(), "abc", "abc");
    assert!(state.holds().typed);
    let _ = seen(VaultList::notice(&mut state, &Notice::Left, &cx));
    assert!(!state.creating());
    assert!(!state.holds().typed);
}
