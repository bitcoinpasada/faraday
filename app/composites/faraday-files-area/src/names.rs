//! The names the Rename popup of a file accepts (`main`'s `file_menu.rs`, `rename_checked`, and
//! the history fix for Windows device names): the one place the syntax of a file's name is
//! decided. The session owner refuses a file it does not hold and a name another file has; it
//! does not read the syntax.

/// The characters a name on a stick cannot hold, beside control characters.
const NOT_IN_NAMES: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

/// The longest name, its extension with it.
const NAME_MAX: usize = 255;

/// Why a name is not used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NameRefusal {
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

/// A name split before its extension: the last dot past the first character starts it; a name
/// with none has none.
pub(crate) fn split(name: &str) -> (&str, &str) {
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
pub(crate) fn checked(stem: &str, ext: &str) -> Result<String, NameRefusal> {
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
