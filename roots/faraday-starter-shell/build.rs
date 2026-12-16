//! The Starter's `.exe` resources (`docs/STARTER.md` §2): the icon, the version and the
//! `asInvoker` manifest. Only when the target is Windows, read at run time because this script
//! runs on the build computer. The release's image list is built into the operating-system
//! adapter (`adapters/faraday-os-adapter/build.rs`), which finds the images.

use std::path::PathBuf;

/// The `.exe` resources.
#[path = "../../build/windows/resources.rs"]
mod resources;

/// The names an install carries, the `.exe`'s among them.
#[path = "../../adapters/faraday-os-adapter/src/names.rs"]
mod names;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let manifest_dir =
            PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets it"));
        resources::windows_resources(&resources::Program {
            icon_png: &manifest_dir.join("assets/icon.png"),
            strings: &manifest_dir.join("../../core/faraday-strings/src/en"),
            name_field: "starter_menu_name",
            internal_name: "faraday-starter",
            exe: names::WIN_EXE,
            manifest_id: names::MENU_ID,
        });
    }
}
