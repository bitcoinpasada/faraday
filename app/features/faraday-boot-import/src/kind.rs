//! What a file of the boot stick is by its name alone: nothing of it is read before Import
//! (F130). `main`'s `stick_kind`, `name_may_hold_key`, `ext`, `is_png` and `stem`.

/// The settings file, read at boot and never copied in (`faraday-files`' `SETTINGS_FILE`; the
/// import takes no edge to the file crate, so its name is held here).
const SETTINGS: &str = "faraday-settings.txt";

/// Whether `name` is the settings file, as FAT compares names.
pub(crate) fn is_settings(name: &str) -> bool {
    faraday_fat::same_name(name, SETTINGS)
}

/// What a file is called by its extension alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Psbt,
    Text,
    Transaction,
    Sheet,
    Vault,
    Efi,
    Qr,
    File,
}

/// A file's extension, as written; empty where it has none.
fn ext(name: &str) -> &str {
    name.rsplit_once('.').map_or("", |(_, e)| e)
}

/// What a file is by its name: `None` for a file Faraday does not read (the settings file).
pub(crate) fn stick_kind(name: &str) -> Option<Kind> {
    if is_settings(name) {
        return None;
    }
    let e = ext(name);
    let is = |x: &str| e.eq_ignore_ascii_case(x);
    Some(if is("psbt") {
        Kind::Psbt
    } else if is("txt") || is("json") || is("descriptor") {
        Kind::Text
    } else if is("txn") {
        Kind::Transaction
    } else if is("faraday-sheet") {
        Kind::Sheet
    } else if is("kdbx") {
        Kind::Vault
    } else if is("efi") {
        Kind::Efi
    } else if is("png") {
        Kind::Qr
    } else {
        Kind::File
    })
}

/// Whether a file's name suggests the import may load a key from it: a text file, an image or a
/// file of no known kind. A PSBT, a transaction, a vault, a print sheet, an EFI image, a
/// descriptor, an `.asc` and a `.sig` do not. The extension alone decides.
pub(crate) fn may_hold_key(name: &str) -> bool {
    if is_settings(name) {
        return false;
    }
    let e = ext(name);
    ![
        "psbt",
        "txn",
        "faraday-sheet",
        "kdbx",
        "efi",
        "descriptor",
        "asc",
        "sig",
    ]
    .iter()
    .any(|x| e.eq_ignore_ascii_case(x))
}

/// A picture's file: its codes are read by the adapter.
pub(crate) fn is_png(name: &str) -> bool {
    ext(name).eq_ignore_ascii_case("png")
}

/// The name up to its last dot.
pub(crate) fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}

/// `name` split before its last dot (a leading dot is no extension).
fn stem_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    }
}

/// The first of `name`, `stem-2.ext`, `stem-3.ext`... none of `taken`, compared without regard
/// to case as FAT does.
pub(crate) fn free_name(taken: &[&str], name: &str) -> String {
    let is_taken = |n: &str| taken.iter().any(|t| faraday_fat::same_name(t, n));
    if !is_taken(name) {
        return name.to_owned();
    }
    let (stem, ext) = stem_ext(name);
    let mut n = 2u32;
    loop {
        let beside = format!("{stem}-{n}{ext}");
        if !is_taken(&beside) {
            return beside;
        }
        n += 1;
    }
}

/// A size as the app writes one: decimal units (1 KB is 1,000 bytes), one decimal from KB up.
pub(crate) fn size_text(bytes: u64, s: &faraday_strings::Strings) -> faraday_port::Text {
    let one = |template: &str, unit: u64| {
        let tenths = (bytes.saturating_mul(10).saturating_add(unit / 2)) / unit;
        faraday_port::Text::fill(template, &[&format!("{}.{}", tenths / 10, tenths % 10)])
    };
    if bytes >= 1_000_000_000 {
        one(s.kind_line_gb, 1_000_000_000)
    } else if bytes >= 1_000_000 {
        one(s.kind_line_mb, 1_000_000)
    } else if bytes >= 1000 {
        one(s.kind_line_kb, 1000)
    } else {
        faraday_port::Text::of(&format!("{bytes}\u{a0}B"))
    }
}
