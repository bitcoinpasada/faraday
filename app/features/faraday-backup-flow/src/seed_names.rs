//! Whether a file on a stick is one of a seed's, by the names a seed's files go by.

use faraday_plan::What;
pub(crate) use faraday_present::wallet_files::seed_stick_name;

/// Whether `name` is a file on a stick of one of the seeds `fps`, in any form
/// ([`seed_stick_name`]).
pub(crate) fn seed_stick_file_of(fps: &[impl AsRef<str>], name: &str) -> bool {
    fps.iter().any(|fp| {
        let fp = fp.as_ref();
        [
            What::seed_file(0),
            What::seed_qr_file(0),
            What::PassphraseFile(0),
        ]
        .into_iter()
        .any(|w| seed_stick_name(w, fp).is_some_and(|n| faraday_fat::same_name(&n, name)))
    })
}
