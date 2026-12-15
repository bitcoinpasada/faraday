//! The names an install carries (`docs/STARTER.md` §5.2): the Starter's program and menu entry,
//! and the names earlier Starters and the Demo they installed went by, which an install and an
//! uninstall remove when the file there is Faraday's.

/// The Starter's program on Linux, in `~/.local/bin`.
pub const LINUX_BIN: &str = "faraday-starter";
/// The Starter's menu entry and icon name on Linux (reverse DNS, as the desktop wants it).
pub const MENU_ID: &str = "app.faradayoffline.FaradayStarter";
/// The menu entry of the Faraday Demo an earlier Starter installed beside itself.
pub const MENU_DESKTOP_ID: &str = "app.faradayoffline.FaradayDemo";

/// An earlier install of the Starter, under an older name.
pub struct Legacy {
    /// Linux: the app in `~/.local/bin`.
    pub linux_bin: &'static str,
    /// Linux: its menu entry and icon.
    pub menu_id: &'static str,
}

/// The Starter's earlier names.
pub const LEGACY: [Legacy; 2] = [
    Legacy {
        linux_bin: "faraday",
        menu_id: "app.faradayoffline.Faraday",
    },
    Legacy {
        linux_bin: "faraday-hub",
        menu_id: "app.faradayoffline.FaradayHub",
    },
];

/// The Faraday Demo an earlier Starter installed beside itself.
pub struct LegacyDesktop {
    /// Linux: the app in `~/.local/bin`.
    pub linux_bin: &'static str,
    /// Linux: its menu entry.
    pub menu_id: &'static str,
}

/// The Demo's names, current and earlier.
pub const LEGACY_DESKTOP: [LegacyDesktop; 2] = [
    LegacyDesktop {
        linux_bin: "faraday-demo",
        menu_id: MENU_DESKTOP_ID,
    },
    LegacyDesktop {
        linux_bin: "faraday-desktop",
        menu_id: "app.faradayoffline.FaradayDesktop",
    },
];
