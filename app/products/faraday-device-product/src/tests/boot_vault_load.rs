//! Vaults the boot import brought, unlocked on its sheet: each one's Load sheet, then the next
//! vault's field (`main`'s `import_unlocked`).

use faraday_port::event::{Input, Key};
use faraday_present::Pressed as _;
use faraday_runtime::Workers;
use faraday_strings::EN;
use faraday_vault_unlock::Press as Unlock;

use super::backup_flow_made::{answers_are_held, the_answer_comes, until};
use super::inbox_loader::{drawn, go, kit, on_files, pulled};
use super::{Contents, Run, contents};
use crate::Press;

/// The words of a second key, no public sample.
const OTHER: &str = "forum undo fragile fade shy sign arrest garment culture tube off merit";

/// The import's own passphrase field is on the screen.
fn field(run: &Run) -> bool {
    run.draws_where(|p| p.kind() == "faraday-boot-import.Submit")
}

/// The Load sheet of the vault just unlocked is on the screen.
fn load(run: &Run) -> bool {
    run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow)))
}

/// The page of the wallet the vault kept is the one shown.
fn on_wallets(run: &Run) -> bool {
    let there = faraday_device::anchor(faraday_device::Page::Wallets(
        faraday_wallets_area::Page::Wallets,
    ));
    run.page() == (there.scope, there.n)
}

/// **Open this copy?**'s press of that kind is on the screen.
fn question(kind: Unlock) -> impl Fn(&Press) -> bool {
    move |p| matches!(p, Press::Vaults(faraday_vaults::Press::Unlock(u)) if *u == kind)
}

fn unlock(run: &mut Run) {
    for c in faraday_testkit::VAULT_PASSPHRASE.chars() {
        run.input(Input::Key(Key::Char(c)));
    }
    run.input(Input::Key(Key::Enter));
    run.settle();
    run.rest();
}

/// The boot import of `files`, its stick pulled: the first vault's field is up.
fn asked(tag: &str, files: &[(&str, &[u8])]) -> Run {
    asked_on(Workers::Inline, tag, files)
}

/// [`asked`], its jobs run as `workers` says.
fn asked_on(workers: Workers, tag: &str, files: &[(&str, &[u8])]) -> Run {
    let kit = kit(tag, files);
    let mut run = on_files(workers, &kit, (1280, 1600, 160));
    until(&mut run, "the import's list", |run| run.draws_where(go()));
    run.touch_where(go());
    run.rest();
    pulled(&mut run);
    until(&mut run, "the first vault's field", |run| {
        field(run) && !load(run)
    });
    run
}

/// Invariant: Two vaults the boot import brought are asked for one after the other once the stick is out: the first unlocked offers what it holds to load over the page the import is on, with the second's field not up and nothing typed kept for it, and Not now or Load brings the second's field; the last one's sheet ends the import.
/// Regression: The vault just unlocked offered nothing at the import, and the next vault's field came at once.
/// Owner: app
#[test]
fn each_imported_vault_offers_its_load_before_the_next_is_asked_for() {
    let vault = faraday_testkit::key_vault(super::ORDINARY).expect("a vault");
    for loads in [false, true] {
        // Its key is none of the wallet's, so there is more than one thing to ask of.
        let other = faraday_testkit::wallet_vault(OTHER, super::restore_load_wallet::DESCRIPTION)
            .expect("a vault");
        let mut run = asked(
            if loads { "vault-load" } else { "vault-not-now" },
            &[("a.kdbx", vault.as_slice()), ("b.kdbx", other.as_slice())],
        );
        unlock(&mut run);
        assert!(load(&run) && !field(&run), "{:?}", run.texts());
        // Typed under the sheet, a character goes to no field: the next vault's is opened with its
        // own passphrase alone.
        run.input(Input::Key(Key::Char('x')));
        if loads {
            run.touch_where(contents(|c| matches!(c, Contents::LoadTicked)));
        } else {
            run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
        }
        run.settle();
        run.rest();
        assert!(field(&run) && !load(&run), "{:?}", run.texts());
        unlock(&mut run);
        assert!(load(&run) && !field(&run), "{:?}", run.texts());
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
        run.rest();
        assert!(!field(&run) && !load(&run), "{:?}", run.texts());
    }
}

/// Invariant: An imported vault with nothing to ask holds up nothing: one that keeps nothing to load, and one of a single wallet that loads by itself, each bring the next vault's field; at the import's end the wallets page is up, on the wallet that loaded.
/// Regression: The import waited for a Load sheet that never came, or that closed by itself, and its next vault was never asked for, or the import ended on the page it began on with its wallet loaded.
/// Owner: app
#[test]
fn an_imported_vault_with_nothing_to_ask_brings_the_next() {
    let empty = faraday_testkit::empty_vault("Empty", 0x31).expect("a vault");
    let wallet =
        faraday_testkit::wallet_vault(super::ORDINARY, super::restore_load_wallet::DESCRIPTION)
            .expect("a vault");
    let last = faraday_testkit::key_vault(OTHER).expect("a vault");
    let mut run = asked(
        "vault-nothing",
        &[
            ("a.kdbx", empty.as_slice()),
            ("b.kdbx", wallet.as_slice()),
            ("c.kdbx", last.as_slice()),
        ],
    );
    for next in ["b.kdbx", "c.kdbx"] {
        unlock(&mut run);
        assert!(field(&run) && !load(&run), "{:?}", run.texts());
        assert!(run.texts().iter().any(|t| t == next), "{:?}", run.texts());
    }
    unlock(&mut run);
    assert!(load(&run) && !on_wallets(&run), "{:?}", run.texts());
    run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
    run.rest();
    assert!(on_wallets(&run), "{:?}", run.texts());
}

/// Invariant: An imported vault that is an older copy of one an open vault's plan records asks Open this copy? over the page the import is on, the import's field gone meanwhile: Keep locked and Escape bring that vault's own field back, and Open goes on as any unlock at the import does, here to the import's end, the copy's one wallet being of another network.
/// Regression: The question was drawn on the Vaults page alone, and the import stood at Opening the vault with nothing to press but Cancel.
/// Owner: app
#[test]
fn an_older_copy_at_the_import_is_asked_about_there() {
    let [plan, copy] = faraday_testkit::older_copy_vaults().expect("the vaults");
    let mut run = asked(
        "vault-older",
        &[("a.kdbx", plan.as_slice()), ("b.kdbx", copy.as_slice())],
    );
    unlock(&mut run);
    assert!(field(&run) && drawn(&run, "b.kdbx"), "{:?}", run.texts());
    for keep in [true, false] {
        unlock(&mut run);
        assert!(
            run.draws_where(question(Unlock::OlderOpen)),
            "{:?}",
            run.texts()
        );
        assert!(!field(&run) && !load(&run), "{:?}", run.texts());
        if keep {
            run.touch_where(question(Unlock::OlderKeep));
        } else {
            run.input(Input::Key(Key::Escape));
        }
        run.rest();
        assert!(!run.draws_where(question(Unlock::OlderOpen)));
        assert!(field(&run) && drawn(&run, "b.kdbx"), "{:?}", run.texts());
        assert!(!drawn(&run, "Savings copy"), "{:?}", run.texts());
    }
    unlock(&mut run);
    run.touch_where(question(Unlock::OlderOpen));
    run.settle();
    run.rest();
    assert!(!run.draws_where(question(Unlock::OlderOpen)));
    assert!(!field(&run) && !load(&run), "{:?}", run.texts());
    assert!(drawn(&run, "Savings copy"), "it is open: {:?}", run.texts());
}

/// Invariant: Cancel while an imported vault is being opened stops it: the next vault's field is up, and when the work that ran ends nothing of the vault opens, no Load sheet comes over that field and no key or wallet loads; the next vault then unlocks as any does.
/// Regression: Cancel only went on to the next vault, and the one skipped opened all the same, its key and wallet loaded by themselves or its Load sheet over the next vault's field.
/// Owner: app
#[test]
fn cancel_while_an_imported_vault_opens_opens_nothing_of_it() {
    // One that loads by itself once open, and one that asks what to load.
    for (tag, words) in [("cancel-alone", super::ORDINARY), ("cancel-asks", OTHER)] {
        let vault = faraday_testkit::wallet_vault(words, super::restore_load_wallet::DESCRIPTION)
            .expect("a vault");
        let next = faraday_testkit::key_vault(super::ORDINARY).expect("a vault");
        let mut run = asked_on(
            Workers::Threads,
            tag,
            &[("a.kdbx", vault.as_slice()), ("b.kdbx", next.as_slice())],
        );
        answers_are_held();
        unlock(&mut run);
        assert!(drawn(&run, EN.working_vault_open), "{:?}", run.texts());
        run.touch_where(|p| p.kind() == "faraday-boot-import.Cancel");
        run.rest();
        assert!(field(&run) && drawn(&run, "b.kdbx"), "{:?}", run.texts());
        the_answer_comes();
        run.rest();
        assert!(field(&run) && !load(&run), "{tag}: {:?}", run.texts());
        assert!(!drawn(&run, EN.working_vault_open));
        // Vaults are opened one after the other: with the next one open, the work Cancel stopped
        // is over too.
        unlock(&mut run);
        until(&mut run, "the next vault's sheet", |run| {
            load(run) && !field(run)
        });
        assert!(!drawn(&run, "Kept"), "{tag}: no wallet: {:?}", run.texts());
        run.touch_where(contents(|c| matches!(c, Contents::LoadNotNow)));
        run.rest();
        assert!(
            !field(&run) && !on_wallets(&run),
            "{tag}: {:?}",
            run.texts()
        );
        let open = |name| drawn(&run, name);
        assert!(
            open("Key vault") && !open("Wallet vault"),
            "{tag}: {:?}",
            run.texts()
        );
    }
}
