//! The Starter's Text size kept in its settings file (TEXT-SIZE §7 test 9, the adapter's part):
//! kept only while the Starter is installed, one line, and nothing written otherwise.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use faraday_desktop_adapter::Desktop;
use faraday_port::{Adapters, Answer, Ask, AskId, Effect, Event, Failure, Waker};
use faraday_text::Text;

struct Quiet;

impl Waker for Quiet {
    fn wake(&self) {}
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("faraday-settings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn desktop(dir: &Path) -> Desktop {
    Desktop::new(
        Text::of(&dir.join("sticks").display().to_string()),
        Some(Text::of(&dir.join("downloads").display().to_string())),
        Arc::new(Quiet),
    )
    .print_into(Text::of(&dir.join("print").display().to_string()))
}

/// The answer to the settings ask `n`, within five seconds.
fn kept(d: &mut Desktop, n: u32, text: &str) -> Result<(), Failure> {
    let id = AskId { generation: 1, n };
    d.carry(Effect::Ask(id, Ask::Settings(Text::of(text))));
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        match d.poll() {
            Some(Event::Answer(got, Answer::Settings(r))) if got == id => return r,
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    panic!("no answer to the settings ask in five seconds");
}

/// Invariant: An installed Starter keeps the Text size chosen, as the one line `text=…` of its settings file, so that it is at that size when started again; a later choice replaces it.
/// Regression: The Text size chosen in an installed Starter is lost when it is started again.
/// Owner: adapter
#[test]
fn an_installed_starter_keeps_the_text_size_chosen() {
    let dir = folder("installed");
    let file = dir.join("faraday-starter").join("settings.txt");
    let mut d = desktop(&dir).keep_settings_in(Text::of(&file.display().to_string()));

    assert_eq!(kept(&mut d, 1, "text=larger"), Ok(()));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "text=larger\n");

    assert_eq!(kept(&mut d, 2, "text=standard"), Ok(()));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "text=standard\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: A Starter run without installing writes no settings file; the choice holds for the run alone.
/// Regression: Running the Starter without installing leaves a settings file on the computer.
/// Owner: adapter
#[test]
fn a_run_without_installing_writes_no_file() {
    let dir = folder("not-installed");
    let mut d = desktop(&dir);

    assert_eq!(kept(&mut d, 1, "text=large"), Err(Failure::Unsupported));
    let settings = std::fs::read_dir(&dir).map(|entries| {
        entries
            .filter_map(Result::ok)
            .any(|e| e.file_name().to_string_lossy().contains("settings"))
    });
    assert!(!settings.unwrap_or(false));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: Only a Text size the Starter offers is kept; anything else leaves the file as it was.
/// Regression: A settings ask with an unknown line overwrites the kept Text size.
/// Owner: adapter
#[test]
fn an_unknown_setting_leaves_the_file_as_it_was() {
    let dir = folder("unknown");
    let file = dir.join("faraday-starter").join("settings.txt");
    let mut d = desktop(&dir).keep_settings_in(Text::of(&file.display().to_string()));

    assert_eq!(kept(&mut d, 1, "text=large"), Ok(()));
    assert_eq!(kept(&mut d, 2, "text=huge"), Err(Failure::Unsupported));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "text=large\n");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: a settings write that cannot be placed answers a failure and leaves no file beside the settings file.
/// Regression: a settings file written beside and renamed over, without removing it when the rename failed, left `settings.txt.new` behind.
/// Owner: adapter
#[test]
fn a_settings_write_that_cannot_be_placed_leaves_nothing_beside_it() {
    let dir = folder("unplaced");
    let home = dir.join("faraday-starter");
    let file = home.join("settings.txt");
    // A folder under the name: the rename onto it fails after the line was written.
    std::fs::create_dir_all(&file).unwrap();
    let mut d = desktop(&dir).keep_settings_in(Text::of(&file.display().to_string()));

    assert!(kept(&mut d, 1, "text=large").is_err());
    let left: Vec<String> = std::fs::read_dir(&home)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left, vec!["settings.txt".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}
