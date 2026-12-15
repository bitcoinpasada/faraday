//! What the Rename popup of a file waiting for the stick makes of what is typed (`main`'s
//! `rename_checked`): the new name, nothing to do, or why not. Read by `update` when Rename is
//! pressed and by `present` for the line under the field, so the two never differ.

use faraday_kernel::medium::Words;
use faraday_kernel::session::FileView;
use faraday_strings::EN;
use faraday_text::Text;

use crate::names::{self, NameRefusal};
use crate::state::Renaming;

/// Why a typed name is not used.
pub(crate) enum Why {
    /// The name's syntax: the composite refuses it here, before the session is asked.
    Name(NameRefusal),
    /// Another file waiting for the stick has this name, in letters of either case. The session
    /// refuses it too, for a name that reaches it from elsewhere.
    Taken(Text),
}

impl Why {
    /// The line under the field.
    pub(crate) fn words(&self, medium: faraday_port::values::Medium) -> Text {
        match self {
            Why::Name(why) => Text::of(why.words(&EN)),
            Why::Taken(to) => Text::fill(
                EN.rename_taken_outbox,
                &[Words::of(&EN, medium).for_the(), to.as_str()],
            ),
        }
    }
}

/// The words for a session refusal that has none of its own about a file.
pub(crate) fn no_such_file() -> Text {
    Text::of(EN.wallet_no_such_file)
}

/// The file name a PSBT scanned from Home is kept under in the Inbox.
pub(crate) fn scanned_psbt_name() -> Text {
    Text::of(EN.scan_psbt_file)
}

/// The name the popup makes, `Ok(None)` for the name the file has already (nothing to do and no
/// line), else why not.
pub(crate) fn check(r: &Renaming, outbox: &[FileView]) -> Result<Option<Text>, Why> {
    let to = names::checked(r.stem.secret().as_str(), r.ext.as_str()).map_err(Why::Name)?;
    let Some(file) = outbox.iter().find(|f| f.id == r.file) else {
        return Ok(None);
    };
    if file.name.as_str() == to {
        return Ok(None);
    }
    if outbox
        .iter()
        .any(|f| f.id != r.file && faraday_fat::same_name(f.name.as_str(), &to))
    {
        return Err(Why::Taken(Text::of(&to)));
    }
    Ok(Some(Text::of(&to)))
}
