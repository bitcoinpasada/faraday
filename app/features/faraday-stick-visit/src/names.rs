//! Free names on a stick: a file kept beside another takes `stem-2.ext`, `stem-3.ext`, compared
//! without regard to case as FAT does.

use faraday_text::{Text, text};

/// `name` split before its last dot (a leading dot is no extension).
fn stem_ext(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    }
}

/// The first of `name`, `stem-2.ext`, `stem-3.ext`... that none of `taken` is called.
#[must_use]
pub fn free_name(taken: &[impl AsRef<str>], name: &str) -> Text {
    let is_taken = |n: &str| taken.iter().any(|t| t.as_ref().eq_ignore_ascii_case(n));
    if !is_taken(name) {
        return Text::of(name);
    }
    let (stem, ext) = stem_ext(name);
    let mut n = 2u32;
    loop {
        let beside = text!("{stem}-{n}{ext}");
        if !is_taken(&beside) {
            return beside;
        }
        n = n.saturating_add(1);
    }
}
