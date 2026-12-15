//! Compiles `src/camera.c` when the target is Windows, and links what it needs: `mfuuid` (a
//! static library of Media Foundation's GUIDs) and `ole32` (COM). Media Foundation's own
//! libraries are loaded by `camera.c` at run time from System32, so none is linked. On any other
//! target it compiles nothing (`docs/deps/cc.md`).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/camera.c");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if os != "windows" {
        return;
    }
    cc::Build::new()
        .file("src/camera.c")
        .warnings(true)
        .compile("faraday_mediafoundation");
    println!("cargo:rustc-link-lib=mfuuid");
    println!("cargo:rustc-link-lib=ole32");
}
