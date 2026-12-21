//! What a file sent by Transfer is carried as (`main`'s `qr_source`).

use faraday_crypto::Zeroizing;
use faraday_kernel::session::FileKind;
use faraday_qr::send::Source;
use faraday_text::Text;

/// A PSBT as a PSBT, a text a wallet or the device reads as text, and any other file whole, with
/// its name, in the file envelope.
pub(crate) fn source(name: &Text, bytes: &[u8], kind: FileKind) -> Source {
    match kind {
        FileKind::Psbt => Source::Psbt(Zeroizing::new(bytes.to_vec())),
        FileKind::Wallet | FileKind::Key | FileKind::Message | FileKind::Share => {
            Source::Text(Text::from_utf8_lossy(bytes))
        }
        _ => Source::File(name.clone(), Zeroizing::new(bytes.to_vec())),
    }
}
