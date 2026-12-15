//! The words of what the Starter's start says: a system reason is worded by the one table.

use faraday_port::Text;
use faraday_port::system::Reason;
use faraday_strings::EN;

/// What a reason reads as.
pub(crate) fn reason_text(r: &Reason) -> Text {
    faraday_present::system_reason_words(r, &EN)
}
