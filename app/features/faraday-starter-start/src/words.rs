//! The words of what the Starter's start says: a system reason is worded by the one table.

use faraday_port::Text;
use faraday_port::ask::Failure;
use faraday_port::system::Reason;
use faraday_strings::EN;

/// What a reason reads as.
pub(crate) fn reason_text(r: &Reason) -> Text {
    faraday_present::system_reason_words(r, &EN)
}

/// What opens a file in the system's viewer where it may not be installed (Windows' always is).
const VIEWER: &str = "xdg-open";

/// Why a sheet was not opened to print. One with the recovery key is written only where no one else
/// can read it, and the adapter answers that it has no such folder with `Unavailable`; a computer with
/// no way to open a file answers `Unsupported` (02 §4.6).
pub(crate) fn print_failed_text(why: &Failure, with_key: bool) -> Text {
    match why {
        Failure::Unavailable if with_key => reason_text(&Reason::KeyFolder),
        Failure::Unsupported => reason_text(&Reason::Missing(Text::of(VIEWER))),
        _ => Text::of(EN.starter_tpl_not_saved),
    }
}
