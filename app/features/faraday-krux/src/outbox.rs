//! The code made as the Outbox is given it (`main`'s `kef_save_files`): a picture and a file that
//! share a stem. The picture is labelled with what is on the paper anyway (the version, the
//! rounds and a typed id) and never says what the code holds. A code too large for one picture is
//! a file alone. Public: the code is sealed, so neither is a secret file.

use faraday_codec::qr::QrMatrix;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{Consent, PutOutboxPairBeside};
use faraday_keys::kef::Envelope;
use faraday_strings::EN;
use faraday_text::Text;

/// The pair for the code `bytes` is: names carry the version and the first bytes of the id;
/// `labelled` is a typed id, which the picture says.
pub(crate) fn pair(
    labelled: bool,
    envelope: Option<&Envelope>,
    bytes: &[u8],
    qr: Option<&QrMatrix>,
    (version, count): (u8, u32),
    compute: &Compute,
) -> PutOutboxPairBeside {
    let id = envelope.map(|e| e.id.clone()).unwrap_or_default();
    let hex = faraday_crypto::hex::encode_string(&id[..id.len().min(4)]);
    let v = Text::num(u64::from(version));
    let name = |template: &'static str| Text::fill(template, &[&v, &hex]);
    let png = qr.map(|code| {
        let mut lines = vec![Text::fill(
            EN.kef_code_label_version,
            &[&v, &Text::num(u64::from(count))],
        )];
        if labelled && let Some(t) = faraday_codec::kef::id_text(&id) {
            lines.push(Text::fill(EN.kef_code_label_id, &[&Text::of(t)]));
        }
        let lines: Vec<&str> = lines.iter().map(Text::as_str).collect();
        (
            name(EN.kef_code_png_name),
            faraday_organisms::labelled_png(compute, code, EN.kef_code_title, &lines),
        )
    });
    PutOutboxPairBeside {
        png,
        file: (
            name(EN.kef_code_file_name),
            faraday_port::bytes::Bytes::new(bytes.to_vec()),
        ),
        secret: Consent::none(),
    }
}
