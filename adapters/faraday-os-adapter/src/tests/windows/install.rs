//! What install and uninstall leave on a Windows computer.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use faraday_port::Text;
use faraday_port::system::{InstallItem, Reason};
use faraday_strings::EN;

use crate::tests::scratch::Scratch;
use crate::version::Program;
use crate::windows::install::{self, Data, Dirs, Left, Registry, Removal, uninstall_key};
use crate::windows::shortcut;
use crate::{names, places};

/// Invariant: An uninstall run from the installed Starter removes its folder after it closes, whatever the folder is called, or does nothing where the name cannot be given safely.
/// Regression: a "!" in the install folder was expanded by cmd.exe, so the folder stayed (main 70162b5b3).
/// Owner: adapter
#[test]
fn the_after_exit_command_turns_delayed_expansion_off_and_keeps_a_path_with_a_bang_whole() {
    let folder = Path::new(r"D:\Apps\A B\Local\Faraday Starter! 1\faraday");
    let c = install::after_exit_command(folder).expect("a command");
    assert!(c.starts_with("/d /v:off /q /s /c "), "{c}");
    let app = format!("\"{}\\Faraday Starter.exe\"", folder.display());
    assert!(c.contains(&format!("del /f /q {app}")), "{c}");
    assert!(
        c.contains(&format!("rmdir \"{}\"", folder.display())),
        "{c}"
    );
    assert!(install::after_exit_command(Path::new(r"C:\a%b")).is_none());

    // `&` and parentheses are inside the quotes, so they stay part of the
    // name.
    let odd = Path::new(r"D:\R&D (old)\Faraday & Co\faraday");
    let c = install::after_exit_command(odd).expect("a command");
    assert!(c.contains(&format!("rmdir \"{}\"", odd.display())), "{c}");
    assert!(
        c.contains(&format!(
            "del /f /q \"{}\\Faraday Starter.exe\"",
            odd.display()
        )),
        "{c}"
    );
}

/// The person's registry, kept in a map.
#[derive(Default)]
struct Map(BTreeMap<String, BTreeMap<String, Data>>);

impl Registry for Map {
    fn set(&mut self, key: &str, name: &str, data: &Data) -> Result<(), String> {
        self.0
            .entry(key.to_string())
            .or_default()
            .insert(name.to_string(), data.clone());
        Ok(())
    }

    fn delete(&mut self, key: &str) -> Result<(), String> {
        self.0.remove(key);
        Ok(())
    }

    fn exists(&mut self, key: &str) -> bool {
        self.0.contains_key(key)
    }
}

/// A file that answers `--version` as the Starter or the desktop app
/// when it starts so.
fn ask(path: &Path) -> Option<(Program, String)> {
    let text = fs::read_to_string(path).ok()?;
    if let Some(build) = text.strip_prefix("FARADAY STARTER ") {
        return Some((Program::StarterApp, build.trim().to_string()));
    }
    let build = text.strip_prefix("FARADAY DESKTOP ")?;
    Some((Program::DesktopApp, build.trim().to_string()))
}

/// A new `%LOCALAPPDATA%` and Start menu, with what a person already
/// has there, and the running copy in Downloads.
fn computer(name: &str) -> (Scratch, Dirs, PathBuf) {
    let root = Scratch::new(&format!("starter-windows-{name}"));
    let dirs = Dirs {
        local: root.join("AppData/Local"),
        programs: root.join("AppData/Roaming/Microsoft/Windows/Start Menu/Programs"),
    };
    for (file, text) in [
        ("Downloads/received.txt", "a received file"),
        ("AppData/Local/Programs/Other/other.exe", "another program"),
        (
            "AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Other.lnk",
            "another shortcut",
        ),
    ] {
        let p = root.join(file);
        fs::create_dir_all(p.parent().expect("a folder")).expect("folder");
        fs::write(p, text).expect("file");
    }
    let running = root.join("Downloads/Faraday-Starter-0.2.0-Windows.exe");
    fs::write(&running, "FARADAY STARTER 0.2.0").expect("file");
    (root, dirs, running)
}

fn tree(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        for e in fs::read_dir(dir).expect("readable") {
            let p = e.expect("entry").path();
            if p.is_dir() {
                walk(&p, root, out);
            } else {
                out.push(p.strip_prefix(root).expect("under").display().to_string());
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// Invariant: Install adds the app, its shortcut and its uninstall entry and nothing else, and uninstall takes back all of it.
/// Regression: uninstall left the settings file, the shortcut or the registry key.
/// Owner: adapter
#[test]
fn install_puts_the_app_the_shortcut_and_the_uninstall_entry_and_uninstall_takes_them_back() {
    let (root, dirs, running) = computer("install");
    let before = tree(&root);
    let mut reg = Map::default();
    let steps = install::plan(&dirs, "0.2.0", EN.starter_menu_name, 10_138_112);
    let app = dirs.app();
    let shown = app.display().to_string();
    assert_eq!(
        install::install(&dirs, &steps, &running, &ask, &mut reg),
        Ok(Text::of(&shown))
    );
    let mut after = before.clone();
    after.extend([
        format!(
            "AppData/Local/Programs/{}/{}",
            names::WIN_NAME,
            names::WIN_EXE
        ),
        format!(
            "AppData/Roaming/Microsoft/Windows/Start Menu/Programs/{}",
            names::WIN_SHORTCUT
        ),
    ]);
    after.sort();
    assert_eq!(tree(&root), after);
    assert_eq!(
        fs::read(&app).expect("installed"),
        fs::read(&running).expect("running")
    );
    let lnk = fs::read(dirs.shortcut()).expect("shortcut");
    assert_eq!(shortcut::target(&lnk).as_deref(), Some(shown.as_str()));
    let values = &reg.0[&uninstall_key()];
    let text = |k: &str| match values.get(k) {
        Some(Data::Sz(s)) => s.clone(),
        other => panic!("{k}: {other:?}"),
    };
    assert_eq!(text("DisplayName"), EN.starter_menu_name);
    assert_eq!(text("Publisher"), "Faraday");
    assert_eq!(text("DisplayVersion"), "0.2.0");
    assert_eq!(text("UninstallString"), format!("\"{shown}\" --uninstall"));
    assert_eq!(text("DisplayIcon"), format!("{shown},0"));
    assert_eq!(values.get("EstimatedSize"), Some(&Data::Dword(9901)));
    assert_eq!(reg.0.len(), 1);
    // The text size it keeps, beside it (docs/TEXT-SIZE.md §6).
    fs::write(dirs.settings(), "text=large\n").expect("kept");
    assert_eq!(
        places::read_settings(&dirs.settings()),
        Some(Text::of("text=large"))
    );
    let installed = install::installed(&dirs, &ask, &mut reg).expect("installed");
    assert_eq!(installed.version, "0.2.0");
    let items: Vec<_> = installed.items.iter().map(|(i, _)| *i).collect();
    assert_eq!(
        items,
        [
            InstallItem::App,
            InstallItem::Menu,
            InstallItem::UninstallEntry,
            InstallItem::Settings
        ]
    );
    // Run from Downloads: everything goes at once, the settings file too.
    assert_eq!(
        install::uninstall(&dirs, &running, &ask, &mut reg),
        Ok(Left::Nothing)
    );
    assert_eq!(tree(&root), before);
    assert!(reg.0.is_empty());
    assert!(install::installed(&dirs, &ask, &mut reg).is_none());
}

/// Invariant: Installing again replaces Faraday's own copy and never another program's file of that name.
/// Regression: another program's file was overwritten by install or removed by uninstall.
/// Owner: adapter
#[test]
fn installing_again_replaces_faradays_own_file_and_never_another_programs() {
    let (_root, dirs, running) = computer("again");
    let mut reg = Map::default();
    let steps = install::plan(&dirs, "0.2.0", EN.starter_menu_name, 1);
    fs::create_dir_all(dirs.folder()).expect("folder");
    fs::write(dirs.app(), "FARADAY STARTER 0.1.1").expect("older");
    assert!(install::install(&dirs, &steps, &running, &ask, &mut reg).is_ok());
    assert_eq!(
        fs::read_to_string(dirs.app()).expect("app"),
        "FARADAY STARTER 0.2.0"
    );
    assert_eq!(
        fs::read_dir(dirs.folder()).expect("folder").count(),
        1,
        "nothing set aside is left"
    );
    // Someone else's Faraday Starter.exe is in the way, and stays.
    let (_root, dirs, running) = computer("in-the-way");
    fs::create_dir_all(dirs.folder()).expect("folder");
    fs::write(dirs.app(), "another program").expect("other");
    let mut reg = Map::default();
    assert_eq!(
        install::install(&dirs, &steps, &running, &ask, &mut reg),
        Err(Reason::InTheWay {
            path: Text::of(&dirs.app().display().to_string())
        })
    );
    assert!(reg.0.is_empty());
    assert!(!dirs.shortcut().exists());
    assert_eq!(
        install::uninstall(&dirs, &running, &ask, &mut reg),
        Ok(Left::Nothing)
    );
    assert_eq!(
        fs::read_to_string(dirs.app()).expect("kept"),
        "another program"
    );
}

/// Invariant: Uninstalling from the installed copy removes everything but the running file, and hands over the one command that removes it after the window closes.
/// Regression: the install folder stayed after an uninstall run from it (main 5d818fb5b).
/// Owner: adapter
#[test]
fn uninstall_from_the_installed_copy_leaves_its_last_step_for_after_it_exits() {
    let (_root, dirs, running) = computer("self");
    let mut reg = Map::default();
    let steps = install::plan(&dirs, "0.2.0", EN.starter_menu_name, 1);
    install::install(&dirs, &steps, &running, &ask, &mut reg).expect("installed");
    let left = install::uninstall(&dirs, &dirs.app(), &ask, &mut reg).expect("uninstalled");
    let folder = dirs.folder().display().to_string();
    let Left::AfterExit(command) = left else {
        panic!("nothing left for after exit");
    };
    assert!(command.contains(&format!("del /f /q \"{folder}\\{}\"", names::WIN_EXE)));
    assert!(command.contains(&format!("rmdir \"{folder}\"")));
    // `timeout` ends at once with no console, so its tries passed before the window had closed.
    assert!(!command.contains("timeout"), "{command}");
    assert!(!command.contains("/s /q \""), "never a recursive remove");
    // The rest is gone already; the running file waits for its exit.
    assert!(dirs.app().exists());
    assert!(!dirs.shortcut().exists());
    assert!(reg.0.is_empty());
}

/// Invariant: Once the installed Starter is uninstalled from itself, it reads as not installed until its window closes.
/// Regression: the running file was still found, so after Uninstall the page went on reading Installed, with Update and Uninstall.
/// Owner: adapter
#[test]
fn an_uninstalled_starter_reads_as_not_installed_while_its_file_waits_for_the_window_to_close() {
    let (_root, dirs, running) = computer("waits");
    let mut reg = Map::default();
    let removal = Removal::new();
    let steps = install::plan(&dirs, "0.2.0", EN.starter_menu_name, 1);
    removal
        .install(&dirs, &steps, &running, &ask, &mut reg)
        .expect("installed");
    assert!(removal.installed(&dirs, &ask, &mut reg).is_some());
    removal
        .uninstall(&dirs, &dirs.app(), &ask, &mut reg)
        .expect("uninstalled");
    assert!(dirs.app().exists(), "the running file is still there");
    assert_eq!(removal.installed(&dirs, &ask, &mut reg), None);
    // Closing the window removes it, once.
    assert!(removal.take().is_some());
    assert!(removal.take().is_none());
}

/// Invariant: A Starter installed again before the window closes stays installed after it closes; an install that fails does not call the uninstall off.
/// Regression: Install or Update after an uninstall was told as done, and closing the window then deleted the Starter and its folder.
/// Owner: adapter
#[test]
fn an_install_after_an_uninstall_is_not_removed_when_the_window_closes() {
    let (_root, dirs, running) = computer("stays");
    let mut reg = Map::default();
    let removal = Removal::new();
    let steps = install::plan(&dirs, "0.2.0", EN.starter_menu_name, 1);
    removal
        .install(&dirs, &steps, &running, &ask, &mut reg)
        .expect("installed");
    removal
        .uninstall(&dirs, &dirs.app(), &ask, &mut reg)
        .expect("uninstalled");
    // The Start menu shortcut cannot be written: a folder is in its place.
    fs::create_dir(dirs.shortcut()).expect("a folder in the way");
    assert!(
        removal
            .install(&dirs, &steps, &dirs.app(), &ask, &mut reg)
            .is_err()
    );
    assert_eq!(removal.installed(&dirs, &ask, &mut reg), None);
    fs::remove_dir(dirs.shortcut()).expect("out of the way");
    removal
        .install(&dirs, &steps, &dirs.app(), &ask, &mut reg)
        .expect("installed again");
    let items: Vec<_> = removal
        .installed(&dirs, &ask, &mut reg)
        .expect("installed")
        .items
        .iter()
        .map(|(item, _)| *item)
        .collect();
    assert_eq!(
        items,
        [
            InstallItem::App,
            InstallItem::Menu,
            InstallItem::UninstallEntry
        ]
    );
    assert!(removal.take().is_none(), "nothing is removed at the close");
    // Uninstalled once more, it goes at the close.
    removal
        .uninstall(&dirs, &dirs.app(), &ask, &mut reg)
        .expect("uninstalled");
    assert!(removal.take().is_some());
}

fn old_key(l: &names::Legacy) -> String {
    format!(
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}",
        l.win_name
    )
}

/// An earlier install (`names::LEGACY[which]`), in `dirs`.
fn old_install(dirs: &Dirs, reg: &mut Map, which: usize, exe: &str) {
    let l = &names::LEGACY[which];
    let folder = dirs.local.join("Programs").join(l.win_name);
    fs::create_dir_all(&folder).expect("folder");
    fs::write(folder.join(l.win_exe), exe).expect("exe");
    fs::write(dirs.programs.join(l.win_shortcut), "old shortcut").expect("lnk");
    reg.set(&old_key(l), "DisplayName", &Data::Sz(l.win_name.into()))
        .expect("key");
}

/// Invariant: A Starter installed under an earlier name is replaced by install and removed by uninstall.
/// Regression: the person was left with two Starters in the Start menu.
/// Owner: adapter
#[test]
fn an_earlier_install_is_replaced_by_install_and_removed_by_uninstall() {
    for which in 0..names::LEGACY.len() {
        let l = &names::LEGACY[which];
        let (_root, dirs, running) = computer(&format!("old-names-{which}"));
        let mut reg = Map::default();
        old_install(&dirs, &mut reg, which, "FARADAY STARTER 0.1.9");
        let found = install::installed(&dirs, &ask, &mut reg).expect("old install found");
        assert_eq!(found.version, "0.1.9");

        let steps = install::plan(&dirs, "0.2.0", EN.starter_menu_name, 1);
        install::install(&dirs, &steps, &running, &ask, &mut reg).expect("installed");
        assert!(!dirs.local.join("Programs").join(l.win_name).exists());
        assert!(!dirs.programs.join(l.win_shortcut).exists());
        assert!(!reg.0.contains_key(&old_key(l)));
        assert!(dirs.app().is_file());

        // Uninstall of an earlier install alone.
        let (root2, dirs, running) = computer(&format!("old-names-uninstall-{which}"));
        let before = tree(&root2);
        let mut reg = Map::default();
        old_install(&dirs, &mut reg, which, "FARADAY STARTER 0.1.9");
        install::uninstall(&dirs, &running, &ask, &mut reg).expect("uninstalled");
        assert_eq!(tree(&root2), before);
        assert!(!reg.0.contains_key(&old_key(l)));
    }
}

/// Invariant: A program with one of the Starter's earlier names that is not Faraday's is left alone.
/// Regression: another program, its shortcut and its uninstall entry were removed.
/// Owner: adapter
#[test]
fn an_old_exe_that_is_not_ours_keeps_its_old_names() {
    for which in 0..names::LEGACY.len() {
        let l = &names::LEGACY[which];
        let (_root, dirs, running) = computer(&format!("old-foreign-{which}"));
        let mut reg = Map::default();
        old_install(&dirs, &mut reg, which, "another program");
        let steps = install::plan(&dirs, "0.2.0", EN.starter_menu_name, 1);
        install::install(&dirs, &steps, &running, &ask, &mut reg).expect("installed");
        install::uninstall(&dirs, &running, &ask, &mut reg).expect("uninstalled");
        let old = dirs.local.join("Programs").join(l.win_name).join(l.win_exe);
        assert_eq!(fs::read_to_string(old).expect("kept"), "another program");
        assert!(dirs.programs.join(l.win_shortcut).is_file());
        assert!(reg.0.contains_key(&old_key(l)));
    }
}

/// Faraday Demo as an earlier Starter installed it beside itself, under
/// the names `l` gives, its file answering `--version` as `answer`, and
/// the cache it ran from.
fn old_demo(dirs: &Dirs, l: &names::LegacyDesktop, answer: &str) -> [PathBuf; 3] {
    let app = dirs.folder().join(l.win_exe);
    let lnk = dirs.programs.join(l.win_shortcut);
    let cached = dirs.cache_for("0.1.7").join(l.win_exe);
    for (p, text) in [(&app, answer), (&lnk, "a shortcut"), (&cached, answer)] {
        fs::create_dir_all(p.parent().expect("a folder")).expect("folder");
        fs::write(p, text).expect("file");
    }
    [app, lnk, cached]
}

/// Invariant: Install puts no Faraday Demo beside the Starter and removes the one an earlier Starter installed.
/// Regression: an old Faraday Demo stayed in the Start menu after the Starter was updated or removed.
/// Owner: adapter
#[test]
fn install_puts_no_demo_and_removes_an_earlier_starters_demo_that_answers_as_ours() {
    for (i, l) in names::LEGACY_DESKTOP.iter().enumerate() {
        let (root, dirs, running) = computer(&format!("old-demo-{i}"));
        let before = tree(&root);
        let mut reg = Map::default();
        let old = old_demo(&dirs, l, "FARADAY DESKTOP 0.1.7");
        let steps = install::plan(&dirs, "0.2.0", EN.starter_menu_name, 1);
        install::install(&dirs, &steps, &running, &ask, &mut reg).expect("installed");
        for p in &old {
            assert!(!p.exists(), "{} is left", p.display());
        }
        assert!(!dirs.cache().exists());
        let mut want = before.clone();
        want.extend([
            format!(
                "AppData/Local/Programs/{}/{}",
                names::WIN_NAME,
                names::WIN_EXE
            ),
            format!(
                "AppData/Roaming/Microsoft/Windows/Start Menu/Programs/{}",
                names::WIN_SHORTCUT
            ),
        ]);
        want.sort();
        assert_eq!(tree(&root), want);
        let installed = install::installed(&dirs, &ask, &mut reg).expect("installed");
        let items: Vec<_> = installed.items.iter().map(|(i, _)| *i).collect();
        assert_eq!(
            items,
            [
                InstallItem::App,
                InstallItem::Menu,
                InstallItem::UninstallEntry
            ]
        );

        // Left by an install from before this one, uninstall removes it.
        let old = old_demo(&dirs, l, "FARADAY DESKTOP 0.1.7");
        install::uninstall(&dirs, &running, &ask, &mut reg).expect("uninstalled");
        for p in &old {
            assert!(!p.exists(), "{} is left", p.display());
        }
        assert_eq!(tree(&root), before);
    }
}

/// Invariant: A program named as Faraday Demo that is not Faraday's is left by install and uninstall.
/// Regression: another program and its shortcut were removed.
/// Owner: adapter
#[test]
fn a_demo_exe_that_is_somebody_elses_is_left_by_install_and_uninstall() {
    let (_root, dirs, running) = computer("demo-not-ours");
    let mut reg = Map::default();
    let l = &names::LEGACY_DESKTOP[0];
    let [app, lnk, _] = old_demo(&dirs, l, "another program");
    let steps = install::plan(&dirs, "0.2.0", EN.starter_menu_name, 1);
    install::install(&dirs, &steps, &running, &ask, &mut reg).expect("installed");
    install::uninstall(&dirs, &running, &ask, &mut reg).expect("uninstalled");
    assert_eq!(fs::read_to_string(&app).expect("kept"), "another program");
    assert!(lnk.is_file());
}
