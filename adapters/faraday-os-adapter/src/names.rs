//! The names an install carries (`docs/STARTER.md` §5.2): the Starter's program and menu entry,
//! and the names earlier Starters and the Demo they installed went by, which an install and an
//! uninstall remove when the file there is Faraday's.
#![allow(
    dead_code,
    reason = "each system's build reads its own half of the names"
)]

/// The Starter's program on Linux, in `~/.local/bin`.
pub const LINUX_BIN: &str = "faraday-starter";
/// The Starter's menu entry and icon name on Linux (reverse DNS, as the desktop wants it).
pub const MENU_ID: &str = "app.faradayoffline.FaradayStarter";
/// The menu entry of the Faraday Demo an earlier Starter installed beside itself.
pub const MENU_DESKTOP_ID: &str = "app.faradayoffline.FaradayDemo";

/// `%LOCALAPPDATA%\Programs\<this>` and the uninstall key on Windows.
// not wording: a file's or a registry key's name
pub const WIN_NAME: &str = "Faraday Starter";
/// The installed Starter on Windows.
// not wording: a file's or a registry key's name
pub const WIN_EXE: &str = "Faraday Starter.exe";
/// The Start menu shortcut on Windows.
// not wording: a file's or a registry key's name
pub const WIN_SHORTCUT: &str = "Faraday Starter.lnk";

/// An earlier install of the Starter, under an older name.
pub struct Legacy {
    /// Linux: the app in `~/.local/bin`.
    pub linux_bin: &'static str,
    /// Linux: its menu entry and icon.
    pub menu_id: &'static str,
    /// Windows: its folder and uninstall key.
    pub win_name: &'static str,
    /// Windows: its executable.
    pub win_exe: &'static str,
    /// Windows: its Start menu shortcut.
    pub win_shortcut: &'static str,
}

/// The Starter's earlier names.
pub const LEGACY: [Legacy; 2] = [
    Legacy {
        linux_bin: "faraday",
        menu_id: "app.faradayoffline.Faraday",
        // not wording: a file's or a registry key's name
        win_name: "Faraday",
        // not wording: a file's or a registry key's name
        win_exe: "Faraday.exe",
        // not wording: a file's or a registry key's name
        win_shortcut: "Faraday.lnk",
    },
    Legacy {
        linux_bin: "faraday-hub",
        menu_id: "app.faradayoffline.FaradayHub",
        // not wording: a file's or a registry key's name
        win_name: "Faraday Hub",
        // not wording: a file's or a registry key's name
        win_exe: "Faraday Hub.exe",
        // not wording: a file's or a registry key's name
        win_shortcut: "Faraday Hub.lnk",
    },
];

/// The Faraday Demo an earlier Starter installed beside itself.
pub struct LegacyDesktop {
    /// Linux: the app in `~/.local/bin`.
    pub linux_bin: &'static str,
    /// Linux: its menu entry.
    pub menu_id: &'static str,
    /// Windows: its executable, beside the Starter's.
    pub win_exe: &'static str,
    /// Windows: its Start menu shortcut.
    pub win_shortcut: &'static str,
}

/// The Demo's names, current and earlier.
pub const LEGACY_DESKTOP: [LegacyDesktop; 2] = [
    LegacyDesktop {
        linux_bin: "faraday-demo",
        menu_id: MENU_DESKTOP_ID,
        // not wording: a file's or a registry key's name
        win_exe: "Faraday Demo.exe",
        // not wording: a file's or a registry key's name
        win_shortcut: "Faraday Demo.lnk",
    },
    LegacyDesktop {
        linux_bin: "faraday-desktop",
        menu_id: "app.faradayoffline.FaradayDesktop",
        // not wording: a file's or a registry key's name
        win_exe: "Faraday Desktop.exe",
        // not wording: a file's or a registry key's name
        win_shortcut: "Faraday Desktop.lnk",
    },
];
