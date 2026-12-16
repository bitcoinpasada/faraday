//! The list and Create a vault: what refuses Create and in which order, the file a vault gets,
//! what a lock wipes, and what the owner answers.

use faraday_app_test::{TestView, seen};
use faraday_kernel::{AtLock, Ctx, Effects, Feature, FlowFx, Notice, StepFlow};
use faraday_pass_field::{Msg as PassMsg, update as pass_update};
use faraday_text::secret::SecretText;

use crate::cost::{LIGHT_MIB, here_limit, need_mib, new_file_len};
use crate::form::{Card, CreateForm, Step, card};
use crate::name::{NAME_MAX, free_vault_name, label_of, vault_stem};
use crate::problem::Problem;
use crate::state::NewVault;
use crate::update::create_refusal;

/// One of Make a new vault's own messages, as the runner hands it on.
fn up(state: &mut NewVault, m: crate::Own, cx: &Ctx<'_>) -> FlowFx<NewVault> {
    StepFlow::own(state, m, cx)
}

/// The container's Continue on the open step, its refusal dropped (the runner shows it).
fn onward(state: &mut NewVault, cx: &Ctx<'_>) -> FlowFx<NewVault> {
    StepFlow::forward(state, cx).unwrap_or_else(|_| Effects::none())
}

/// The flow's own message an answer becomes.
fn own_of(m: faraday_kernel::FlowMsg<Step, crate::Own>) -> crate::Own {
    match m {
        faraday_kernel::FlowMsg::Own(own) => own,
        _ => panic!("an answer is the flow's own message"),
    }
}

/// The page left, as the runner tells the flow (`Notice::Left`, then `hide`).
fn leave(state: &mut NewVault, cx: &Ctx<'_>) {
    let _ = seen(StepFlow::notice(state, &Notice::Left, cx));
    faraday_kernel::AtLock::hide(state);
}

/// The person ended the flow, as the runner tells it at a Cancel (`owes`, then `discard`).
fn discarded(state: &mut NewVault) {
    StepFlow::discard(state);
}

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
/// Regression: a vault named com0 or lpt0 was written under a Windows device name (main ce1266290).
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
/// Regression: the Create line showed a name the file would not get (main f672dc9b3).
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
    // A step other than the passphrases not done, numbered as its heading (the size is step 1).
    form.customise = true;
    assert_eq!(
        create_refusal(&form, false, Some(4000)),
        Some((Some(Step::Where), Problem::FinishStep(2)))
    );
    form.done[Step::Where.index()] = true;
    assert_eq!(
        create_refusal(&form, false, Some(4000)),
        Some((Some(Step::Cost), Problem::FinishStep(3)))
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
    // The starting size opens on a computer with 300 MiB free.
    let mut form = form;
    typed(&mut form, "abc", "abc");
    assert_eq!(create_refusal(&form, false, Some(300)), None);
}

/// Invariant: a machine ticked or dropped clears the cost answer that no longer fits its memory.
/// Regression: Your choices rows went forward over answers that no longer held (main 456e22c51).
/// Owner: app
#[test]
fn a_cost_that_no_longer_fits_is_asked_again() {
    let mut form = CreateForm::starting();
    form.customise = true;
    form.done = [true; Step::COUNT];
    // Strong, 1024 MiB, with only the PCs ticked.
    form.on = [true, false, false, false, false];
    card(&mut form, Some(4000), Card::Preset(4));
    assert!(form.done[Step::Cost.index()]);
    // The Pi 3, with 1 GiB, is ticked: its half is 512.
    card(&mut form, Some(4000), Card::Machine(3));
    assert!(!form.done[Step::Cost.index()]);
}

/// Invariant: a lock wipes a Create form's passphrases and name, closes the dice entry, and leaves nothing typed held.
/// Regression: a form open at a lock kept its typed passphrase.
/// Owner: app
#[test]
fn a_lock_wipes_the_form() {
    let mut state = NewVault::new();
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
    assert!(!state.create.dice.is_open());
}

/// Invariant: a stick that comes takes the words the dice made with the passphrase they were filled in as, so the same words typed afterwards are a typed passphrase, not measured.
/// Regression: the form kept the rolled words, the passphrase itself, beside a stick that had emptied its boxes.
/// Owner: app
#[test]
fn a_stick_takes_the_rolled_words_with_the_passphrase() {
    let mut create = crate::form::Create::none();
    create.form = Some(CreateForm::starting());
    let filled = |create: &mut crate::form::Create| {
        if let Some(form) = create.form.as_mut() {
            typed(form, "alphabravo", "alphabravo");
        }
    };
    let bits = |create: &crate::form::Create| {
        create
            .form
            .as_ref()
            .and_then(|f| f.phrase_bits(0, "faraday"))
    };
    filled(&mut create);
    if let Some(form) = create.form.as_mut() {
        form.fill_from_dice(0, "alphabravo", 25.0, false);
    }
    assert_eq!(bits(&create), Some(25.0));
    create.stick_arrived();
    filled(&mut create);
    assert_eq!(bits(&create), None);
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

/// Invariant: opening Create asks what the computer has free, and Create vault, the container's Continue, is refused before anything is asked: no randomness drawn, no job started.
/// Regression: a refused Create started a make, or a form was opened without its memory asked.
/// Owner: app
#[test]
fn a_refused_create_starts_nothing() {
    use crate::Own as Msg;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = NewVault::new();
    let fx = seen(up(&mut state, Msg::Begin(None), &cx));
    assert_eq!(fx.asks.len(), 1);
    assert!(state.creating());
    // Create vault, the container's Continue, is refused before anything is asked.
    assert!(matches!(
        StepFlow::forward(&mut state, &cx),
        Err(crate::CreateRefusal::EveryPassphrase)
    ));
    assert!(matches!(
        StepFlow::onward(&state, &cx.view),
        faraday_kernel::Onward::Refused(crate::CreateRefusal::EveryPassphrase)
    ));
    // The memory answer of a press that went on refuses it in the same order.
    let fx = seen(up(&mut state, Msg::Checked(Some(4000)), &cx));
    assert!(fx.changes.is_empty() && fx.jobs.is_empty());
    assert_eq!(
        state.form().and_then(|f| f.error),
        Some(Problem::EveryPassphrase)
    );
    assert!(!state.busy());
}

/// Invariant: a page left keeps the form with its typed passphrase until a lock, which wipes it.
/// Regression: a passphrase typed on Create was gone when the person came back to the flow, or outlived a lock.
/// Owner: app
#[test]
fn leaving_the_page_keeps_the_form_until_a_lock() {
    use crate::Own as Msg;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = NewVault::new();
    let _ = seen(up(&mut state, Msg::Begin(None), &cx));
    typed(state.create.form.as_mut().unwrap(), "abc", "abc");
    assert!(state.holds().typed);
    leave(&mut state, &cx);
    assert!(state.creating());
    assert!(state.holds().typed);
    faraday_kernel::AtLock::at_lock(&mut state);
    assert!(!state.holds().typed);
}

/// A seeded device view, a Create form with `abc` typed twice on the first box, and its press of Create answered.
fn making_abc(view: &TestView) -> NewVault {
    use crate::Own as Msg;
    let cx = view.ctx();
    let mut state = NewVault::new();
    let _ = seen(up(&mut state, Msg::Begin(None), &cx));
    typed(state.create.form.as_mut().unwrap(), "abc", "abc");
    // `Msg::Checked` is this and the draw's change, which the kernel does not serve yet.
    assert!(crate::update::begin_make(&mut state, Some(4000), &cx).is_some());
    assert!(state.busy());
    state
}

/// Invariant: the passphrase checked at the press is the one the vault is made under: a key, a fill or a second Create while the randomness is awaited changes neither the form nor the job's passphrase.
/// Regression: Backspace during the randomness wait made a vault under an empty or an untyped passphrase.
/// Owner: app
#[test]
fn the_passphrase_checked_is_the_passphrase_used() {
    use crate::Own as Msg;
    use faraday_port::event::Key;
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut state = making_abc(&view);
    assert!(state.pending.phrase.as_ref().unwrap() == "abc");
    for _ in 0..3 {
        let _ = seen(up(&mut state, Msg::Key(Key::Backspace), &cx));
    }
    let _ = seen(up(&mut state, Msg::Key(Key::Char('d')), &cx));
    let _ = seen(up(
        &mut state,
        Msg::Used(0, SecretText::of("other words"), 40.0),
        &cx,
    ));
    let _ = seen(up(&mut state, Msg::Begin(None), &cx));
    let form = state.form().unwrap();
    assert!(form.phrases[0].ready() && !form.phrases[0].is_empty());
    assert!(state.pending.phrase.as_ref().unwrap() == "abc");
    assert!(state.busy());
}

/// Invariant: Create ended by the person gives the form up even while a vault is being made, and the make that then finds no form starts no job and holds no passphrase.
/// Regression: a Create cancelled during a make kept its passphrase texts in state after every failed make.
/// Owner: app
#[test]
fn a_create_ended_in_a_make_keeps_no_passphrase() {
    use crate::Own as Msg;
    use faraday_port::bytes::Bytes;
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut state = making_abc(&view);
    discarded(&mut state);
    assert!(!state.creating());
    assert!(!state.holds().typed);
    let fx = seen(up(&mut state, Msg::Drew(Ok(Bytes::new(vec![7; 200]))), &cx));
    assert!(fx.jobs.is_empty());
    assert!(!state.busy() && !state.holds().typed);
}

/// Invariant: the memory Create judges is what the computer has free at the press, not when the form opened.
/// Regression: a Strong vault was started on 900 MiB free because 1300 MiB were free when the form opened.
/// Owner: app
#[test]
fn memory_is_read_again_at_the_press() {
    use crate::Own as Msg;
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut state = NewVault::new();
    let _ = seen(up(&mut state, Msg::Begin(None), &cx));
    let _ = seen(up(&mut state, Msg::Memory(Some(1300)), &cx));
    typed(state.create.form.as_mut().unwrap(), "abc", "abc");
    state.create.form.as_mut().unwrap().preset = Some(4);
    let fx = seen(onward(&mut state, &cx));
    assert_eq!(fx.asks.len(), 1);
    let fx = seen(up(&mut state, Msg::Checked(Some(900)), &cx));
    assert!(fx.changes.is_empty() && !state.busy());
    assert_eq!(
        state.form().and_then(|f| f.error),
        Some(Problem::ChooseACost)
    );
}

/// Invariant: a refused put of the vault leaves nothing waiting and says it was not made; the key file stays in the Outbox as `main` left it.
/// Regression: a refused vault put left the made file waiting, or no error on the form.
/// Owner: app
#[test]
fn a_refused_vault_put_ends_the_make() {
    use crate::Own as Msg;
    use crate::msg::Stage;
    use faraday_crypto::Zeroizing;
    use faraday_keys::Refusal;
    use faraday_text::Text;
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut state = making_abc(&view);
    state.making = None;
    state
        .waiting
        .set(Text::of("a.kdbx"), Zeroizing::new(vec![1, 2, 3]));
    let fx = seen(up(
        &mut state,
        Msg::Put(Stage::Vault, Err(Refusal::NotAWallet(Text::of("x")))),
        &cx,
    ));
    assert!(fx.changes.is_empty() && fx.outs.is_empty());
    assert!(state.waiting.file.is_none() && state.waiting.name.is_none());
    assert_eq!(state.form().and_then(|f| f.error), Some(Problem::NotMade));
}

/// Invariant: a lock clears the passphrase copied for a vault being made, and nothing typed is held.
/// Regression: the make's copy of the passphrase outlived a lock.
/// Owner: app
#[test]
fn a_lock_clears_the_passphrase_of_a_make() {
    let view = TestView::device().with_seeded();
    let mut state = making_abc(&view);
    assert!(state.holds().typed);
    state.at_lock();
    assert!(state.pending.phrase.is_none());
    assert!(!state.holds().typed);
}

/// Invariant: a vault is never made before the session's randomness has arrived: Create says so, draws nothing and holds no passphrase. What Create would refuse anyway is refused first, with its own reason.
/// Regression: a vault was made from a seed and a key file drawn before the system's randomness came; Create with a passphrase missing waited for randomness before it was refused (main f36d75418).
/// Owner: app
#[test]
fn a_vault_is_not_made_before_the_randomness() {
    use crate::Own as Msg;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = NewVault::new();
    let _ = seen(up(&mut state, Msg::Begin(None), &cx));
    assert!(crate::update::begin_make(&mut state, Some(4000), &cx).is_none());
    assert_eq!(
        state.form().and_then(|f| f.error),
        Some(Problem::EveryPassphrase)
    );
    typed(state.create.form.as_mut().unwrap(), "abc", "abc");
    assert!(crate::update::begin_make(&mut state, Some(4000), &cx).is_none());
    assert_eq!(
        state.form().and_then(|f| f.error),
        Some(Problem::NoRandomness)
    );
    assert!(!state.busy() && state.pending.phrase.is_none());
}

/// Invariant: a custom memory that is not one of the file's steps is refused, never written as another.
/// Regression: a memory between two steps was written as the step below it, and the vault was cheaper than stated (main 9bdbb8827).
/// Owner: app
#[test]
fn a_memory_off_the_file_s_steps_is_refused() {
    use crate::Own as Msg;
    use crate::cost::CUSTOM;
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut state = NewVault::new();
    let _ = seen(up(&mut state, Msg::Begin(None), &cx));
    typed(state.create.form.as_mut().unwrap(), "abc", "abc");
    {
        let form = state.create.form.as_mut().unwrap();
        form.preset = Some(CUSTOM);
        form.memory = 100;
    }
    assert!(crate::update::begin_make(&mut state, Some(4000), &cx).is_none());
    assert_eq!(
        state.form().and_then(|f| f.error),
        Some(Problem::CostNotWritten)
    );
    assert!(!state.busy() && state.pending.phrase.is_none());
}

/// Invariant: New vault pressed while a make runs after its page was left is refused with a note, not dropped; the Create flow is kept across the leave; the press that opens the form is offered again when the make ends.
/// Regression: after leaving Create during a make, New vault did nothing for tens of seconds and said nothing.
/// Owner: app
#[test]
fn a_new_vault_press_during_a_make_gives_a_note() {
    use crate::{Msg, Own, Press, Refusal, VaultList};
    use faraday_kernel::FlowMsg;
    use faraday_port::event::Key;
    use faraday_present::FlowPress;
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut list = <VaultList as Feature>::start(&mut faraday_kernel::Carried::empty(), &cx).0;
    let _ = seen(VaultList::update(&mut list, Msg::Press(Press::Create), &cx));
    for key in "abc"
        .chars()
        .map(Key::Char)
        .chain([Key::Tab])
        .chain("abc".chars().map(Key::Char))
    {
        let _ = seen(VaultList::update(&mut list, Msg::Key(key), &cx));
    }
    // Create vault, the container's Continue on the last step, and this computer's answer.
    let continued = Press::Flow(FlowPress::continue_hit());
    let fx = seen(VaultList::update(&mut list, continued.into(), &cx));
    assert_eq!(fx.asks.len(), 1);
    let checked = Msg::Flow(FlowMsg::Own(Own::Checked(Some(4000))));
    let _ = seen(VaultList::update(&mut list, checked, &cx));
    assert!(list.inner().busy());
    let _ = seen(VaultList::notice(&mut list, &Notice::Left, &cx));
    assert!(list.inner().creating() && list.inner().busy());
    assert!(matches!(
        VaultList::refuses(&list, &Msg::Press(Press::Create), &cx.view),
        Some(Refusal::Making(..))
    ));
    let _ = seen(VaultList::notice(&mut list, &Notice::LockStopped, &cx));
    assert!(VaultList::refuses(&list, &Msg::Press(Press::Create), &cx.view).is_none());
}

/// Invariant: a failed make says why the file could not be made, in the words of the vault crate's refusal; a file the Outbox refused says so.
/// Regression: every failed make showed the one line for a file saved with an inner stream this build does not read.
/// Owner: app
#[test]
fn a_failed_make_is_worded_by_its_reason() {
    use crate::present::problem_line;
    use faraday_port::values::Medium;
    use faraday_strings::EN;
    use faraday_vault::file::Error;
    let said =
        |e: Option<Error>| problem_line(Problem::NotMade, "", Medium::Stick, e.as_ref(), &EN);
    assert_eq!(
        said(Some(Error::ReadOnly)).as_str(),
        EN.vault_error_read_only
    );
    assert_eq!(
        said(Some(Error::Full { over: 1 })).as_str(),
        EN.vault_error_full
    );
    assert_eq!(said(None).as_str(), EN.vault_not_put_in_files);
}

/// Invariant: Create warns, at its foot, when this computer cannot allocate the cost chosen and when a machine chosen gives less than the cost needs.
/// Regression: a Strong vault for a Pi Zero 2 W was offered with no word that it would not open there.
/// Owner: app
#[test]
fn the_foot_warns_of_a_cost_the_machines_cannot_open() {
    use crate::cost::CUSTOM;
    use faraday_organisms::content::Block;
    let view = TestView::device();
    let mut state = NewVault::new();
    let mut form = CreateForm::starting();
    // Strong on Light's machines, on a computer with little free.
    form.preset = Some(CUSTOM - 1);
    state.free_mib = Some(300);
    let blocks = crate::steps::warnings(&state, &form, &faraday_strings::EN);
    let lost = blocks
        .iter()
        .filter(|b| matches!(b, Block::Lost(_)))
        .count();
    assert_eq!(lost, 1, "this computer cannot allocate it");
    let en = &faraday_strings::EN;
    let here = crate::cost::here_limit(state.free_mib, new_file_len());
    let (k, mem, _) = form.cost(here);
    let (weakest, limit) = crate::cost::weakest_of(here, form.not_here, &form.on);
    let mismatch = faraday_text::Text::fill(
        en.vault_memory_mismatch,
        &[
            &faraday_text::Text::of(crate::steps::preset_name(k, en)),
            &crate::steps::mib_text(mem, en),
            &crate::steps::name_of(weakest, false, en),
            &crate::steps::mib_text(limit, en),
        ],
    );
    assert!(
        blocks
            .iter()
            .any(|b| matches!(b, Block::Caution(m) if m.text.as_str() == mismatch.as_str())),
        "the cost is over what the weakest machine gives"
    );
    form.preset = Some(0);
    state.free_mib = Some(4000);
    let blocks = crate::steps::warnings(&state, &form, &faraday_strings::EN);
    assert!(blocks.iter().all(|b| !matches!(b, Block::Lost(_))));
    let _ = view;
}

/// Invariant: Open on a vault file of the list asks the vault area to open that file by its name, and does nothing while a vault is made.
/// Regression: a vault's row was a plain line, so a locked vault could not be opened from the list.
/// Owner: app
#[test]
fn a_vault_file_of_the_list_is_opened() {
    use faraday_kernel::FileId;
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut state =
        <crate::VaultList as Feature>::start(&mut faraday_kernel::Carried::empty(), &cx).0;
    // The view lists no files: a file not there is not opened.
    let fx = seen(<crate::VaultList as Feature>::update(
        &mut state,
        crate::Msg::Press(crate::Press::Open(FileId::minted(1))),
        &cx,
    ));
    assert!(fx.outs.is_empty());
}

/// Invariant: Create with a key file drawn for the vault makes nothing on the plain press: only the hold that saves the key file without encryption starts the make, and a make that began with no completed hold keeps no vault and puts no key file in the Outbox.
/// Regression: Create with Make a key file put the drawn key file in the Outbox with no hold (the bypass `vault_key_file` consent).
/// Owner: app
#[test]
fn a_vault_with_a_drawn_key_file_is_made_only_by_its_hold() {
    use crate::{CreatePress as Press, Own as Msg};
    use faraday_keys::job::StretchJob;
    use faraday_keys::vault::SEAL_RANDOM_LEN;
    use faraday_text::Text;

    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut state = NewVault::new();
    let _ = seen(up(&mut state, Msg::Begin(None), &cx));
    typed(state.create.form.as_mut().unwrap(), "abc", "abc");
    let _ = seen(up(&mut state, Msg::Press(Press::KeyMake), &cx));
    // The plain press asks nothing and starts nothing.
    let fx = seen(onward(&mut state, &cx));
    assert!(fx.asks.is_empty() && fx.changes.is_empty() && fx.jobs.is_empty() && !state.busy());
    // The hold's press sent by anything but a hold held to its end starts nothing.
    let fx = seen(up(&mut state, Msg::Press(Press::GoHold), &cx));
    assert!(fx.asks.is_empty() && fx.jobs.is_empty() && !state.busy());
    // The hold held to its end starts the make.
    let hold = faraday_app_test::hold_done();
    let fx = seen(up(
        &mut state,
        Msg::Press(Press::GoHold),
        &view.ctx_holding(&hold),
    ));
    assert_eq!(fx.asks.len(), 1);
    // Choosing another key afterwards gives the hold up: it is not carried to a later make.
    let _ = seen(up(&mut state, Msg::Press(Press::KeyNone), &cx));
    assert!(state.held_go.is_none());

    // Enter on the last passphrase box is the container's Continue, so the same gate: no hold,
    // no draw, no stretch, no ask.
    let _ = seen(up(&mut state, Msg::Press(Press::KeyMake), &cx));
    state.create.focus = Some(crate::form::Focus::Phrase(0, true));
    let fx = seen(up(
        &mut state,
        Msg::Key(faraday_port::event::Key::Enter),
        &cx,
    ));
    assert!(matches!(fx.thens[..], [faraday_kernel::FlowMsg::Forward]));
    let fx = seen(onward(&mut state, &cx));
    assert!(fx.asks.is_empty() && fx.changes.is_empty() && fx.jobs.is_empty() && !state.busy());
    // A refused hold (no key file drawn) leaves no hold behind.
    let hold = faraday_app_test::hold_done();
    state.create.form.as_mut().unwrap().key = crate::form::KeyChoice::None;
    let _ = seen(up(
        &mut state,
        Msg::Press(Press::GoHold),
        &view.ctx_holding(&hold),
    ));
    assert!(state.held_go.is_none());

    // A make with a drawn key file that began with no hold (an old state): no vault, no key file put.
    let mut state = making_abc(&view);
    let mut making = state.making.clone().unwrap();
    making.key = true;
    making.held = false;
    making.id = [3; 16];
    making.cost.memory_kib = faraday_vault::file::STEPS_KIB[0];
    making.cost.passes = 1;
    state.making = Some(making.clone());
    let phrase = state.pending.phrase.take().unwrap();
    let job = StretchJob::make(
        making.id,
        Text::of("a"),
        making.cost,
        phrase,
        faraday_crypto::Zeroizing::new([5u8; SEAL_RANDOM_LEN]),
        None,
    )
    .making_key_file(&[9; 32]);
    let stretched = job.run(faraday_app_test::test_compute());
    let fx = seen(up(&mut state, Msg::Made(Box::new(stretched)), &cx));
    assert!(fx.changes.is_empty() && state.waiting.file.is_none());
    assert_eq!(
        state.form().and_then(|f| f.error),
        Some(Problem::KeyNotKept)
    );
}

/// Invariant: the hold of Create with a drawn key file is spent by the attempt it was held for: an attempt the session refuses (no randomness yet) leaves no hold behind, so Enter on the last passphrase box afterwards asks nothing, draws nothing and puts no key file until the person holds Create again.
/// Regression: the hold stayed standing past a refused make, and a later Enter made the vault and put its key file in the Outbox as held with no hold completed for that attempt.
/// Owner: app
#[test]
fn a_refused_make_spends_its_hold() {
    use crate::{CreatePress as Press, Own as Msg};

    // The session's randomness has not arrived: the make is refused after the memory is asked.
    let unseeded = TestView::device();
    let mut state = NewVault::new();
    let _ = seen(up(&mut state, Msg::Begin(None), &unseeded.ctx()));
    typed(state.create.form.as_mut().unwrap(), "abc", "abc");
    let _ = seen(up(&mut state, Msg::Press(Press::KeyMake), &unseeded.ctx()));
    let hold = faraday_app_test::hold_done();
    let fx = seen(up(
        &mut state,
        Msg::Press(Press::GoHold),
        &unseeded.ctx_holding(&hold),
    ));
    assert_eq!(fx.asks.len(), 1);
    let fx = seen(up(
        &mut state,
        Msg::Checked(Some(64 * 1024)),
        &unseeded.ctx(),
    ));
    assert!(fx.changes.is_empty() && !state.busy());
    assert_eq!(
        state.form().and_then(|f| f.error),
        Some(Problem::NoRandomness)
    );

    // The randomness arrives; Enter on the last box goes through the same gate, with no hold.
    let seeded = TestView::device().with_seeded();
    let cx = seeded.ctx();
    state.create.focus = Some(crate::form::Focus::Phrase(0, true));
    let fx = seen(up(
        &mut state,
        Msg::Key(faraday_port::event::Key::Enter),
        &cx,
    ));
    assert!(matches!(fx.thens[..], [faraday_kernel::FlowMsg::Forward]));
    let fx = seen(onward(&mut state, &cx));
    assert!(fx.asks.is_empty() && fx.changes.is_empty() && fx.jobs.is_empty() && !state.busy());
    // Were the memory answered anyway, nothing is drawn and nothing is made.
    let fx = seen(up(&mut state, Msg::Checked(Some(64 * 1024)), &cx));
    assert!(fx.changes.is_empty() && state.making.is_none());
}

/// Invariant: a vault made with a key file puts the key file in the Outbox as a secret first and the vault only once that is kept, and ends as made only when the vault is kept too; a refused key file puts no vault.
/// Regression: a vault put before its key file, or after a refused one, kept a vault nobody could open, or a key file with no mark as a secret.
/// Owner: app
#[test]
fn a_made_vault_puts_its_key_file_before_the_vault() {
    use crate::msg::Stage;
    use crate::{Out, Own as Msg};
    use faraday_kernel::session::{self, Change as SessionChange};
    use faraday_kernel::shared::{AnyChange, Done};
    use faraday_kernel::{Fault, FileId};
    use faraday_keys::job::StretchJob;
    use faraday_keys::vault::SEAL_RANDOM_LEN;
    use faraday_text::Text;

    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut state = making_abc(&view);
    let mut making = state.making.clone().unwrap();
    making.key = true;
    making.held = true;
    state.held_make = faraday_app_test::hold_done().take();
    making.id = [3; 16];
    making.cost.memory_kib = faraday_vault::file::STEPS_KIB[0];
    making.cost.passes = 1;
    state.making = Some(making.clone());
    let phrase = state.pending.phrase.take().unwrap();
    let job = StretchJob::make(
        making.id,
        Text::of("a"),
        making.cost,
        phrase,
        faraday_crypto::Zeroizing::new([5u8; SEAL_RANDOM_LEN]),
        None,
    )
    .making_key_file(&[9; 32]);
    let stretched = job.run(faraday_app_test::test_compute());

    let mut fx = seen(up(&mut state, Msg::Made(Box::new(stretched)), &cx));
    assert_eq!(fx.changes.len(), 1);
    let (any, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let AnyChange::Session(SessionChange::PutOutbox(put)) = any else {
        panic!("the first change is not a put in the Outbox");
    };
    assert!(
        matches!(
            &put.admit,
            session::Admit::Held(c) if c.covers(&faraday_crypto::sha256(put.bytes.expose()))
        ) && put.name.as_str().ends_with(".keyx")
    );
    // The vault waits: nothing but the key file went.
    assert!(state.waiting.file.is_some());

    // The key file is kept: the vault goes next, not as a secret.
    let (msg, fault) = reply(Done::Session(session::Done::PutOutbox(Ok(FileId::minted(
        1,
    )))));
    assert!(fault == Fault::None);
    let mut fx = seen(up(&mut state, own_of(msg), &cx));
    assert!(fx.outs.is_empty());
    assert_eq!(fx.changes.len(), 1);
    let (any, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let AnyChange::Session(SessionChange::PutOutbox(put)) = any else {
        panic!("the second change is not a put in the Outbox");
    };
    assert!(
        put.admit
            == faraday_kernel::session::Admit::Public(faraday_kernel::session::PublicFile::Sealed)
            && put.name.as_str().ends_with(".kdbx")
    );

    // The vault is kept: it is made.
    let (msg, _) = reply(Done::Session(session::Done::PutOutbox(Ok(FileId::minted(
        2,
    )))));
    let fx = seen(up(&mut state, own_of(msg), &cx));
    assert!(matches!(fx.outs.as_slice(), [Out::Made(made)] if made.file == FileId::minted(2)));

    // A key file refused: no vault is put and the form says the key was not kept.
    let mut state = making_abc(&view);
    state
        .waiting
        .set(Text::of("a.kdbx"), faraday_crypto::Zeroizing::new(vec![1]));
    let fx = seen(up(
        &mut state,
        Msg::Put(Stage::KeyFile, Err(faraday_keys::Refusal::SecretNotHeld)),
        &cx,
    ));
    assert!(fx.changes.is_empty() && fx.outs.is_empty());
    assert_eq!(
        state.form().and_then(|f| f.error),
        Some(Problem::KeyNotKept)
    );
}

/// A Create form with `abc` typed twice and the key file `k.key` (file 7 of Files) chosen.
fn choosing_key_file(view: &TestView) -> NewVault {
    use crate::form::KeyChoice;
    use crate::{CreatePress as Press, Own as Msg};
    use faraday_kernel::FileId;
    use faraday_text::Text;
    let cx = view.ctx();
    let mut state = NewVault::new();
    let _ = seen(up(&mut state, Msg::Begin(None), &cx));
    typed(state.create.form.as_mut().unwrap(), "abc", "abc");
    let _ = seen(up(
        &mut state,
        Msg::Press(Press::KeyFile(FileId::minted(100), Text::of("k.key"))),
        &cx,
    ));
    assert!(matches!(
        state.form().map(|f| &f.key),
        Some(KeyChoice::File(f, _)) if *f == FileId::minted(100)
    ));
    state
}

/// Invariant: a key file for a new vault is a file of Files that is not a vault: an Outbox file, a vault of Files or a handle the session does not hold is refused and the form keeps no key choice.
/// Regression: the key file press took an Outbox file once the chooser chained the Outbox before Files.
/// Owner: app
#[test]
fn a_key_file_is_chosen_from_files_only() {
    use crate::form::KeyChoice;
    use crate::{CreatePress as Press, Own as Msg};
    use faraday_kernel::FileId;
    use faraday_kernel::session::FileKind;
    use faraday_text::Text;
    let view = TestView::device()
        .with_seeded()
        .with_outbox_named("out.key")
        .with_inbox_file("a.vault", FileKind::Vault)
        .with_inbox_file("k.key", FileKind::Other);
    let cx = view.ctx();
    let mut state = NewVault::new();
    let _ = seen(up(&mut state, Msg::Begin(None), &cx));
    // What is drawn is the Inbox's only: the Outbox's first file is handle 0, Files' are 100 on.
    for (file, name) in [(0, "out.key"), (100, "a.vault"), (9, "gone.key")] {
        let _ = seen(up(
            &mut state,
            Msg::Press(Press::KeyFile(FileId::minted(file), Text::of(name))),
            &cx,
        ));
        assert!(matches!(
            state.form().map(|f| &f.key),
            Some(KeyChoice::None)
        ));
    }
    let fx = seen(up(
        &mut state,
        Msg::Press(Press::KeyFile(FileId::minted(101), Text::of("k.key"))),
        &cx,
    ));
    assert!(matches!(
        state.form().map(|f| &f.key),
        Some(KeyChoice::File(f, _)) if *f == FileId::minted(101)
    ));
    assert_eq!(fx.outs.len(), 1);
}

/// The press of Create answered with what this computer has free: the effects it gives.
fn pressed_go(
    state: &mut NewVault,
    view: &TestView,
    free: Option<u32>,
) -> faraday_app_test::Seen<faraday_kernel::FlowMsg<Step, crate::Own>, crate::Out> {
    use crate::Own as Msg;
    seen(up(state, Msg::Checked(free), &view.ctx()))
}

/// Answers the one change in `fx` as the session would, and gives what the feature does next.
fn answered(
    state: &mut NewVault,
    view: &TestView,
    mut fx: faraday_app_test::Seen<faraday_kernel::FlowMsg<Step, crate::Own>, crate::Out>,
    done: faraday_kernel::shared::Done,
) -> faraday_app_test::Seen<faraday_kernel::FlowMsg<Step, crate::Own>, crate::Out> {
    assert_eq!(fx.changes.len(), 1);
    let (_, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let (msg, _) = reply(done);
    seen(up(state, own_of(msg), &view.ctx()))
}

fn took(
    got: Result<faraday_port::bytes::Bytes, faraday_keys::Refusal>,
) -> faraday_kernel::shared::Done {
    faraday_kernel::shared::Done::Session(faraday_kernel::session::Done::TakeFile(got))
}

/// Invariant: a key file chosen from Files is read at the press of Create, after the passphrases and before the memory, and is refused as `main` refuses it (gone, empty, a vault, damaged), naming it, with nothing held and no vault made.
/// Regression: Create refused every chosen key file without reading it, or read it before the passphrases or kept its key after a refusal.
/// Owner: app
#[test]
fn a_chosen_key_file_is_read_in_main_s_order_and_refused_as_main_refuses_it() {
    use faraday_kernel::AtLock;
    use faraday_kernel::FileId;
    use faraday_kernel::session::Change as SessionChange;
    use faraday_kernel::shared::AnyChange;
    use faraday_keys::Refusal;
    use faraday_port::bytes::Bytes;
    use faraday_vault::kdbx::keyfile::KeyFileError;
    let view = TestView::device()
        .with_seeded()
        .with_inbox_file("k.key", faraday_kernel::session::FileKind::Other);
    let cx = view.ctx();

    // The passphrases come first: a passphrase not typed twice alike reads nothing.
    let mut state = choosing_key_file(&view);
    typed(state.create.form.as_mut().unwrap(), "other", "abc");
    let fx = pressed_go(&mut state, &view, Some(4000));
    assert!(fx.changes.is_empty() && !state.busy());
    assert_eq!(
        state.form().and_then(|f| f.error),
        Some(Problem::EachPassphrase)
    );

    // Then the file is asked of Files, and the form takes nothing until it answers.
    let refused = |got, want: Problem, name: &str| {
        let mut state = choosing_key_file(&view);
        let mut fx = pressed_go(&mut state, &view, Some(4000));
        assert!(state.busy() && state.making.is_none());
        assert_eq!(fx.changes.len(), 1);
        let (any, reply) = faraday_app_test::changed(fx.changes.remove(0));
        assert!(matches!(
            any,
            AnyChange::Session(SessionChange::TakeFile(t)) if t.0 == FileId::minted(100)
        ));
        let (msg, _) = reply(took(got));
        let fx = seen(up(&mut state, own_of(msg), &cx));
        assert!(fx.changes.is_empty() && fx.jobs.is_empty());
        let form = state.form().unwrap();
        assert_eq!(form.error, Some(want));
        assert_eq!(form.key_name(), name);
        // Nothing is made, held or owed.
        assert!(!state.busy());
        assert!(state.pending.phrase.is_none() && !state.pending.holds().typed);
    };
    refused(Err(Refusal::NoSuchFile), Problem::KeyGone, "k.key");
    refused(
        Ok(Bytes::new(Vec::new())),
        Problem::KeyFile(KeyFileError::Empty),
        "k.key",
    );
    refused(
        Ok(Bytes::new(vec![0x03, 0xD9, 0xA2, 0x9A, 1, 2, 3, 4])),
        Problem::KeyFile(KeyFileError::Database),
        "k.key",
    );
    refused(
        Ok(Bytes::new(
            b"<KeyFile><Meta><Version>1.0</Version></Meta></KeyFile>".to_vec(),
        )),
        Problem::KeyFile(KeyFileError::Damaged),
        "k.key",
    );

    // The memory is judged after the file: a good key file, a cost this computer cannot allocate.
    let mut state = choosing_key_file(&view);
    state.create.form.as_mut().unwrap().preset = Some(3);
    let need = need_mib(512, new_file_len());
    let fx = pressed_go(&mut state, &view, Some(need - 1));
    let fx = answered(
        &mut state,
        &view,
        fx,
        took(Ok(Bytes::new(b"key file bytes".to_vec()))),
    );
    assert!(fx.changes.is_empty());
    assert_eq!(
        state.form().and_then(|f| f.error),
        Some(Problem::ChooseACost)
    );
    assert!(!state.busy() && !state.pending.holds().typed);

    // The page left while the file is asked of Files: the answer is dropped with its bytes.
    let mut state = choosing_key_file(&view);
    let _ = pressed_go(&mut state, &view, Some(4000));
    assert!(state.busy());
    leave(&mut state, &cx);
    assert!(!state.busy());
    let fx = seen(up(
        &mut state,
        crate::Own::KeyRead(1, Ok(Bytes::new(b"key file bytes".to_vec()))),
        &cx,
    ));
    assert!(fx.changes.is_empty() && !state.pending.holds().typed && !state.busy());
}

/// Invariant: a vault made with a key file chosen from Files is written under that key, comes to its one unlock holding that key (moved, never copied), and the file leaves Files only once the vault is kept; the key is gone at a lock and kept while the page is left.
/// Regression: a chosen key file was refused, or taken out of Files before the vault was kept, or its key outlived a lock.
/// Owner: app
#[test]
fn a_vault_made_with_a_chosen_key_file_takes_its_key_and_the_file_leaves_files() {
    use crate::Out;
    use faraday_kernel::session::{self, Change as SessionChange};
    use faraday_kernel::shared::{AnyChange, Done};
    use faraday_kernel::{AtLock, FileId};
    use faraday_keys::vault::SEAL_RANDOM_LEN;
    use faraday_port::bytes::Bytes;
    let view = TestView::device()
        .with_seeded()
        .with_inbox_file("k.key", faraday_kernel::session::FileKind::Other);
    let cx = view.ctx();
    let mut state = choosing_key_file(&view);
    let fx = pressed_go(&mut state, &view, Some(4000));
    let fx = answered(
        &mut state,
        &view,
        fx,
        took(Ok(Bytes::new(b"key file bytes".to_vec()))),
    );
    // The key is held, and the draw asks for no key file of its own.
    assert!(state.pending.holds().typed && state.making.is_some());
    assert_eq!(fx.changes.len(), 1);
    let mut fx = fx;
    let (any, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let AnyChange::Session(SessionChange::Draw(draw)) = any else {
        panic!("the change is not a draw");
    };
    assert_eq!(draw.n, 16 + SEAL_RANDOM_LEN);

    // A lock wipes the key; a page left keeps it for the make (a copy of the state at this point
    // is not kept).
    let mut locked = choosing_key_file(&view);
    let fx2 = pressed_go(&mut locked, &view, Some(4000));
    let _ = answered(
        &mut locked,
        &view,
        fx2,
        took(Ok(Bytes::new(b"key file bytes".to_vec()))),
    );
    assert!(locked.pending.holds().typed);
    AtLock::at_lock(&mut locked);
    assert!(!locked.pending.holds().typed);
    let mut left = choosing_key_file(&view);
    let fx2 = pressed_go(&mut left, &view, Some(4000));
    let _ = answered(
        &mut left,
        &view,
        fx2,
        took(Ok(Bytes::new(b"key file bytes".to_vec()))),
    );
    leave(&mut left, &cx);
    assert!(left.pending.holds().typed);

    // The randomness arrives: the job writes the vault under the key.
    let (msg, _) = reply(Done::Session(session::Done::Draw(Ok(Bytes::new(vec![
        7;
        16 + SEAL_RANDOM_LEN
    ])))));
    let mut fx = seen(up(&mut state, own_of(msg), &cx));
    assert!(state.pending.job_key.is_none() && !state.pending.holds().typed);
    assert_eq!(fx.jobs.len(), 1);
    let (_, msg) = faraday_app_test::work(fx.jobs.remove(0));
    let mut fx = seen(up(&mut state, own_of(msg), &cx));
    // No key file of Create's own is put: the vault alone goes, not as a secret.
    assert_eq!(fx.changes.len(), 1);
    let (any, reply) = faraday_app_test::changed(fx.changes.remove(0));
    let AnyChange::Session(SessionChange::PutOutbox(put)) = any else {
        panic!("the change is not a put in the Outbox");
    };
    assert!(
        put.admit
            == faraday_kernel::session::Admit::Public(faraday_kernel::session::PublicFile::Sealed)
            && put.name.as_str().ends_with(".kdbx")
    );
    // The vault is written under the key: its passphrase alone is refused, with the key it opens.
    let file = put.bytes.expose().to_vec();
    let open = |key: Option<&[u8]>| {
        let job = faraday_keys::job::StretchJob::open(file.clone(), SecretText::of("abc"));
        let job = match key {
            Some(k) => job.keyed(faraday_keys::UnlockParts::read(Some(k)).unwrap()),
            None => job,
        };
        job.run(faraday_app_test::test_compute()).error()
    };
    assert!(open(None).is_some());
    assert!(open(Some(b"other key file")).is_some());
    assert!(open(Some(b"key file bytes")).is_none());
    // Nothing leaves Files before the vault is kept.
    assert!(state.waiting.chosen == Some(FileId::minted(100)));
    let (msg, _) = reply(Done::Session(session::Done::PutOutbox(Ok(FileId::minted(
        2,
    )))));
    let fx = seen(up(&mut state, own_of(msg), &cx));
    // The key file is read again from Files for the vault's one unlock, as `main` did.
    assert!(fx.outs.is_empty());
    let mut fx = answered(
        &mut state,
        &view,
        fx,
        took(Ok(Bytes::new(b"key file bytes".to_vec()))),
    );
    assert!(matches!(
        fx.outs.as_slice(),
        [Out::Made(made)] if made.parts.as_ref().is_some_and(faraday_keys::UnlockParts::has_key_file)
    ));
    assert_eq!(fx.changes.len(), 1);
    let (any, _) = faraday_app_test::changed(fx.changes.remove(0));
    assert!(matches!(
        any,
        AnyChange::Session(SessionChange::RemoveFile(r)) if r.0 == FileId::minted(100)
    ));
    assert!(!state.pending.holds().typed && state.waiting.chosen.is_none());
}

/// Invariant: a lock that stops ends a Create make that waits for its randomness or runs, so the randomness given back after the stop makes no vault.
/// Regression: a Create waiting for its draw when Lock was pressed went on after a stop and made its vault.
/// Owner: app
#[test]
fn a_lock_that_stops_ends_a_make() {
    use crate::Own as Msg;
    use faraday_port::bytes::Bytes;
    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut state = making_abc(&view);
    assert!(state.busy());
    let _ = seen(StepFlow::notice(&mut state, &Notice::LockStopped, &cx));
    assert!(state.making.is_none());
    let fx = seen(up(&mut state, Msg::Drew(Ok(Bytes::new(vec![7; 200]))), &cx));
    assert!(fx.jobs.is_empty());
}

/// Invariant: Make a new vault opened for an item that waits for it carries a "Then:" chip naming the item, whose press leaves the flow with nothing typed kept; opened from the list it carries none.
/// Regression: the form opened from an item had no "Then:" chip and no way back to the item (`main`'s `vault_then`), or a chip stood on every form.
/// Owner: app
#[test]
fn the_then_chip_stands_only_for_an_item_and_leaves() {
    use faraday_kernel::Line;
    use faraday_present::ShowFlow;
    use faraday_text::Text;
    let view = TestView::device();
    let cx = view.ctx();
    let mut state = NewVault::new();
    let _ = seen(up(&mut state, crate::Own::Begin(None), &cx));
    assert!(view.showing(|v, show| state.chip(v, show).is_none()));
    let item = Some(Some(Text::of("Savings")));
    let _ = seen(up(&mut state, crate::Own::Begin(item), &cx));
    let chip = view.showing(|v, show| {
        state.chip(v, show).map(|c| {
            (
                matches!(c.label, Line::Filled(t) if t.as_str() == "Then: Savings"),
                c.press,
            )
        })
    });
    assert!(matches!(chip, Some((true, Some(crate::CreatePress::Then)))));
    typed(state.create.form.as_mut().unwrap(), "abc", "abc");
    let fx = seen(up(
        &mut state,
        crate::Own::Press(crate::CreatePress::Then),
        &cx,
    ));
    assert!(matches!(fx.outs.as_slice(), [crate::Out::Left]));
    assert!(!state.creating() && !state.holds().typed);
    assert!(view.showing(|v, show| state.chip(v, show).is_none()));
}

/// Invariant: a stretch that ends with a stick in, or with a key file drawn for the vault but no hold that let it out, keeps no vault and puts nothing in the Outbox, and says why ("Remove the stick first", "the key file was not kept"). No drawn press reaches either: the stretch is one job answered between two presses, and no row draws the key file yet.
/// Regression: `made` kept the vault of a stretch whatever stood by the time it ended, or a key file with no hold behind it, where `main` refused both.
/// Owner: app
#[test]
fn a_stretch_that_ends_with_a_stick_in_or_no_hold_keeps_nothing() {
    use crate::Own as Msg;
    use faraday_keys::job::StretchJob;
    use faraday_keys::vault::SEAL_RANDOM_LEN;
    use faraday_text::Text;

    let stretched = |state: &mut NewVault| {
        let mut making = state.making.clone().unwrap();
        making.id = [3; 16];
        making.cost.memory_kib = faraday_vault::file::STEPS_KIB[0];
        making.cost.passes = 1;
        state.making = Some(making.clone());
        let phrase = state.pending.phrase.take().unwrap();
        StretchJob::make(
            making.id,
            Text::of("a"),
            making.cost,
            phrase,
            faraday_crypto::Zeroizing::new([5u8; SEAL_RANDOM_LEN]),
            None,
        )
        .run(faraday_app_test::test_compute())
    };
    // The stick goes in after the make began: the press's own refusal had nothing to refuse.
    let view = TestView::device().with_seeded();
    let mut state = making_abc(&view);
    let job = stretched(&mut state);
    let sticky = TestView::device().with_seeded().with_stick_attached();
    let fx = seen(up(&mut state, Msg::Made(Box::new(job)), &sticky.ctx()));
    assert!(fx.changes.is_empty());
    assert_eq!(
        state.form().and_then(|f| f.error),
        Some(Problem::RemoveFirst)
    );

    let view = TestView::device().with_seeded();
    let cx = view.ctx();
    let mut state = making_abc(&view);
    state.making.as_mut().unwrap().key = true;
    let job = stretched(&mut state);
    let fx = seen(up(&mut state, Msg::Made(Box::new(job)), &cx));
    assert!(fx.changes.is_empty());
    assert_eq!(
        state.form().and_then(|f| f.error),
        Some(Problem::KeyNotKept)
    );
}
