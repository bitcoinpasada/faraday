//! What the adapter makes of what it reads: where the installed Starter keeps its settings, the
//! colour scheme's words, and a USB camera's formats.

use std::path::Path;

use faraday_port::event::Scheme;
use faraday_port::system::{Camera, Os};

use crate::{camera, places, scheme};

/// Invariant: The Starter's settings file is the one beside the installed Starter, at the places of STARTER §5.2 on Linux and on Windows, and a file that is not one short line is not read as settings.
/// Regression: the settings were looked for in another folder than the one Install writes, so a kept text size was lost at the next start; or a large file was read whole.
/// Owner: adapter
#[test]
fn the_settings_file_is_where_the_installed_starter_keeps_it() {
    let linux = places::of(Os::Linux, Some(Path::new("/h")), None).expect("places");
    assert_eq!(linux.program, Path::new("/h/.local/bin/faraday-starter"));
    assert_eq!(
        linux.settings,
        Path::new("/h/.local/share/faraday-starter/settings.txt")
    );
    let windows = places::of(
        Os::Windows,
        Some(Path::new("/h")),
        Some(Path::new("/local")),
    )
    .expect("places");
    assert_eq!(
        windows.program,
        Path::new("/local/Programs/Faraday Starter/Faraday Starter.exe")
    );
    assert_eq!(
        windows.settings,
        Path::new("/local/Programs/Faraday Starter/settings.txt")
    );
    assert!(places::of(Os::Linux, None, None).is_none());

    let dir = std::env::temp_dir().join(format!("faraday-os-settings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let file = dir.join("settings.txt");
    std::fs::write(&file, "text=large\n").expect("written");
    assert_eq!(
        places::read_settings(&file).map(|t| t.as_str().to_owned()),
        Some(String::from("text=large"))
    );
    std::fs::write(&file, "x".repeat(1000)).expect("written");
    assert!(places::read_settings(&file).is_none());
    assert!(places::read_settings(&dir.join("none.txt")).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Invariant: The Starter opens Dark where the computer's setting prefers dark (GNOME's colour scheme, a GTK theme named dark, Windows' app mode), Light where it prefers light, and neither where it says neither.
/// Regression: GNOME's 'default' was read as Light, hiding a dark GTK theme; or Windows' app mode was read the wrong way round.
/// Owner: adapter
#[test]
fn the_colour_setting_gives_light_dark_or_neither() {
    assert_eq!(
        scheme::of_color_scheme("'prefer-dark'\n"),
        Some(Scheme::Dark)
    );
    assert_eq!(
        scheme::of_color_scheme("'prefer-light'\n"),
        Some(Scheme::Light)
    );
    assert_eq!(scheme::of_color_scheme("'default'\n"), None);
    assert_eq!(scheme::of_gtk_theme("'Adwaita-dark'\n"), Some(Scheme::Dark));
    assert_eq!(scheme::of_gtk_theme("'Adwaita'\n"), None);
    assert_eq!(scheme::of_apps_use_light_theme(0), Scheme::Dark);
    assert_eq!(scheme::of_apps_use_light_theme(1), Scheme::Light);
}

/// The descriptors of a USB camera whose video streaming interface lists `format`.
pub(super) fn descriptors(format: u8) -> Vec<u8> {
    let mut d = vec![18, 1];
    d.extend([0; 16]);
    d.extend([9, 2, 0, 0, 2, 1, 0, 0x80, 50]);
    // The control interface, whose selector unit shares its subtype with the uncompressed format.
    d.extend([9, 4, 0, 0, 1, 0x0E, 0x01, 0, 0]);
    d.extend([7, 0x24, 0x04, 1, 1, 2, 0]);
    // The streaming interface and its format.
    d.extend([9, 4, 1, 0, 0, 0x0E, 0x02, 0, 0]);
    d.extend([11, 0x24, format, 1, 1, 0, 0, 0, 0, 0, 0]);
    d
}

/// Invariant: A USB camera counts for the stick only when its video streaming interface offers uncompressed frames; one that offers only Motion JPEG or a frame-based format does not, nor does a damaged descriptor list.
/// Regression: a class-specific descriptor of the control interface, or a Motion JPEG format, was taken for an uncompressed format, and This computer read green for a camera the stick cannot use.
/// Owner: adapter
#[test]
fn a_camera_counts_only_with_uncompressed_frames() {
    assert!(camera::offers_uncompressed(&descriptors(0x04)));
    assert!(!camera::offers_uncompressed(&descriptors(0x06)));
    assert!(!camera::offers_uncompressed(&descriptors(0x10)));
    let mut cut = descriptors(0x04);
    cut.truncate(cut.len() - 3);
    assert!(!camera::offers_uncompressed(&cut));
    assert_eq!(camera::verdict(&[]), Camera::None);
    assert_eq!(camera::verdict(&[false, true]), Camera::Usable);
    assert_eq!(camera::verdict(&[false]), Camera::NotUsable);
}
