//! The Windows desktop app's `.exe` resources: the icon, the version and the `asInvoker`
//! manifest. Only when the target is Windows, read at run time because this script runs on the
//! build computer.

use std::path::PathBuf;

/// The `.exe` resources.
#[path = "../../build/windows/resources.rs"]
mod resources;

/// The executable's file name.
const WIN_DESKTOP_EXE: &str = "Faraday Demo.exe";

/// The name the menu and the manifest know the program by.
const MENU_DESKTOP_ID: &str = "app.faradayoffline.FaradayDemo";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let manifest_dir =
            PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
        resources::windows_resources(&resources::Program {
            icon_png: &manifest_dir.join("assets/icon.png"),
            strings: &manifest_dir.join("../../core/faraday-strings/src/en"),
            name_field: "name_faraday_desktop",
            internal_name: "faraday-demo",
            exe: WIN_DESKTOP_EXE,
            manifest_id: MENU_DESKTOP_ID,
        });
    }
}
