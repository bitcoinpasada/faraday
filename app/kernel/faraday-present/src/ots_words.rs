//! What a time-stamp's refusal says, the one wording of every page that reads a proof or a block
//! header (A45): the `faraday-ots` crate's `Error` is a kind, and its words are here, from the
//! strings file.

use faraday_ots::Error;
use faraday_strings::Strings;
use faraday_text::Text;

/// Why a proof or a header was refused, in the strings file's words: its errors are kinds.
#[must_use]
pub fn ots_error_words(e: Error, s: &Strings) -> Text {
    Text::of(match e {
        Error::NotVersion1(v) => {
            return Text::fill(s.ots_err_version, &[&Text::num(u64::from(v))]);
        }
        Error::ProofTooLarge => s.ots_err_proof_too_large,
        Error::TooManyEntries => s.ots_err_too_many_entries,
        Error::TooMuchWork => s.ots_err_too_much_work,
        Error::BadMagic => s.ots_err_bad_magic,
        Error::Truncated => s.ots_err_truncated,
        Error::TrailingBytes => s.ots_err_trailing,
        Error::BadFileHashOp => s.ots_err_file_hash_op,
        Error::FileHashKeccak256 => s.ots_err_file_keccak,
        Error::RepeatedOperation => s.ots_err_repeated_op,
        Error::UnknownOp => s.ots_err_unknown_op,
        Error::EmptyArgument => s.ots_err_empty_argument,
        Error::ArgumentTooLong => s.ots_err_argument_long,
        Error::ResultTooLong => s.ots_err_result_long,
        Error::TooDeep => s.ots_err_too_deep,
        Error::VaruintTooLong => s.ots_err_number,
        Error::HeightTooLarge => s.ots_err_height,
        Error::PayloadTooLong => s.ots_err_payload_long,
        Error::PayloadTrailingBytes => s.ots_err_payload_trailing,
        Error::UriTooLong => s.ots_err_uri_long,
        Error::UriInvalid => s.ots_err_uri_invalid,
        Error::HeaderLength => s.ots_err_header_length,
        Error::HeaderTarget => s.ots_err_header_target,
        Error::HeaderTargetTooEasy => s.ots_err_header_easy,
        Error::HeaderWork => s.ots_err_header_work,
    })
}
