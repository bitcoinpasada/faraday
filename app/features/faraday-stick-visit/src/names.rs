//! The names of files: the one place the syntax of a name a person types for a file is decided
//! (`main`'s `file_menu.rs`, `rename_checked`, and the history fix for Windows device names), for
//! a file waiting for the stick and a file on one alike; and free names on a stick: a file kept
//! beside another takes `stem-2.ext`, `stem-3.ext`, compared without regard to case as FAT does.

use faraday_text::{Text, text};

/// The first of `name`, `stem-2.ext`, `stem-3.ext`... that none of `taken` is called.
#[must_use]
pub fn free_name(taken: &[impl AsRef<str>], name: &str) -> Text {
    let is_taken = |n: &str| taken.iter().any(|t| faraday_fat::same_name(t.as_ref(), n));
    if !is_taken(name) {
        return Text::of(name);
    }
    let (stem, ext) = split(name);
    let mut n = 2u32;
    loop {
        let beside = text!("{stem}-{n}{ext}");
        if !is_taken(&beside) {
            return beside;
        }
        n = n.saturating_add(1);
    }
}

/// The characters a name on a stick cannot hold, beside control characters.
const NOT_IN_NAMES: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

/// The longest name, its extension with it.
const NAME_MAX: usize = 255;

/// Why a name is not used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameRefusal {
    /// Nothing before the extension (spaces do not count).
    Empty,
    /// A name that starts with a dot.
    Dot,
    /// A control character or one of `/ \ : * ? " < > |`.
    Character,
    /// More than 255 characters with the extension.
    Long,
    /// A name Windows takes for a device (`CON`, `COM1`...), whatever follows its first dot.
    Device,
}

impl NameRefusal {
    /// The line under the field that says it.
    #[must_use]
    pub fn words(self, s: &faraday_strings::Strings) -> &'static str {
        match self {
            NameRefusal::Empty => s.rename_empty,
            NameRefusal::Dot => s.rename_dot,
            NameRefusal::Character => s.rename_character,
            NameRefusal::Long => s.rename_long,
            NameRefusal::Device => s.rename_device,
        }
    }
}

/// A name split before its extension: the last dot past the first character starts it; a name
/// with none has none.
#[must_use]
pub fn split(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    }
}

/// Whether Windows takes `name` for a device (`CON`, `PRN`, `AUX`, `NUL`, `COM1` to `COM9`,
/// `LPT1` to `LPT9`), whatever follows its first dot (`faraday_files`' own list).
fn device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or("").trim_end();
    let numbered = |prefix: &str| {
        stem.len() == 4
            && stem.as_bytes()[..3].eq_ignore_ascii_case(prefix.as_bytes())
            && matches!(stem.as_bytes()[3], b'1'..=b'9')
    };
    ["CON", "PRN", "AUX", "NUL"]
        .iter()
        .any(|d| d.eq_ignore_ascii_case(stem))
        || numbered("COM")
        || numbered("LPT")
}

/// The name `stem` and the fixed extension `ext` make, or why not. The stem is trimmed; the
/// refusals are `main`'s, in `main`'s order, then the device names.
///
/// # Errors
///
/// Why the name is not used.
pub fn checked(stem: &str, ext: &str) -> Result<String, NameRefusal> {
    let stem = stem.trim();
    if stem.is_empty() {
        return Err(NameRefusal::Empty);
    }
    if stem.starts_with('.') {
        return Err(NameRefusal::Dot);
    }
    if stem
        .chars()
        .any(|c| c.is_control() || NOT_IN_NAMES.contains(&c))
    {
        return Err(NameRefusal::Character);
    }
    let to = format!("{stem}{ext}");
    if to.chars().count() > NAME_MAX {
        return Err(NameRefusal::Long);
    }
    if device(&to) {
        return Err(NameRefusal::Device);
    }
    Ok(to)
}
