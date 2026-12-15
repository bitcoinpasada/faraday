//! What this computer's colour setting means for the Starter's Light or Dark
//! (`docs/STARTER.md` §5.3), read with no system call: GNOME's `color-scheme` and GTK theme as
//! `gsettings` prints them, and Windows' `AppsUseLightTheme`.

use faraday_port::event::Scheme;

/// The desktop portal's `org.freedesktop.appearance` `color-scheme`: 1 asks for dark, 2 for light,
/// 0 (no preference) and anything else for neither.
#[cfg_attr(windows, allow(dead_code, reason = "read on Linux, tested everywhere"))]
pub(crate) fn of_portal(value: u32) -> Option<Scheme> {
    match value {
        1 => Some(Scheme::Dark),
        2 => Some(Scheme::Light),
        _ => None,
    }
}

/// GNOME's `color-scheme` as `gsettings get` prints it (`'prefer-dark'`, with its quotes):
/// `None` for `'default'` or anything else, which leaves the theme's name to say.
#[cfg_attr(windows, allow(dead_code, reason = "read on Linux, tested everywhere"))]
pub(crate) fn of_color_scheme(printed: &str) -> Option<Scheme> {
    match printed.trim().trim_matches('\'') {
        "prefer-dark" => Some(Scheme::Dark),
        "prefer-light" => Some(Scheme::Light),
        _ => None,
    }
}

/// A GTK theme's name as `gsettings get` prints it: dark when its name says so (`Adwaita-dark`),
/// else `None`.
#[cfg_attr(windows, allow(dead_code, reason = "read on Linux, tested everywhere"))]
pub(crate) fn of_gtk_theme(printed: &str) -> Option<Scheme> {
    printed
        .trim()
        .trim_matches('\'')
        .to_ascii_lowercase()
        .contains("dark")
        .then_some(Scheme::Dark)
}

/// Windows' `AppsUseLightTheme` (Settings' app mode): 0 is dark, any other value light.
#[cfg_attr(not(windows), allow(dead_code, reason = "read on Windows only"))]
pub(crate) fn of_apps_use_light_theme(value: u32) -> Scheme {
    if value == 0 {
        Scheme::Dark
    } else {
        Scheme::Light
    }
}
