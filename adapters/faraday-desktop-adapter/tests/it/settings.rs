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
