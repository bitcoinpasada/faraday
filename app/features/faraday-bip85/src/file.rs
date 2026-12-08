//! Save as a file: the value offered to the Secret out sheet (`main`'s `bip85_out`). The sheet is
//! the composite's; the flow only builds the offer and moves it up.

use faraday_kernel::{Ack, Ctx, Keep, SecretOut};
use faraday_keys::fp_text;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_strings::EN;

use crate::{App, Bip85};

/// The value as a file's text: what it holds and a newline.
fn lines(parts: &[&str]) -> Bytes {
    let mut out = Vec::new();
    for part in parts {
        out.extend_from_slice(part.as_bytes());
        out.push(b'\n');
    }
    Bytes::new(out)
}

impl Bip85 {
    /// Costs what `faraday_keys::bip85::child` costs, and for child words a PBKDF2 and an
    /// elliptic-curve multiplication. The value as the Secret out sheet takes it. Child words go
    /// as a seed's words file, named by their own fingerprint and holding the words alone:
    /// nothing in it says they are a child seed or of which key (F166). A password goes as a file
    /// of its own, named by nothing of the key or the index, holding itself alone, numbered
    /// beside another waiting in the Outbox (F172). Any
    /// other value goes with its path, named by the key, the application and the index. `None`
    /// where nothing is derived (Practice, no key, an index BIP-85 does not take).
    pub(crate) fn secret_out(&self, cx: &Ctx<'_>) -> Option<SecretOut> {
        let value = self.derive(cx)?;
        let (name, bytes) = match self.app {
            App::Words => {
                let fp =
                    faraday_keys::identity::fingerprint_of_words(cx.compute, value.as_str(), "")
                        .ok()?;
                (
                    Text::formatted(format_args!(
                        "{}-words.txt",
                        Text::lowercase(&fp_text(fp)).as_str()
                    )),
                    lines(&[value.as_str()]),
                )
            }
            // Beside any other password waiting in the Outbox rather than over it: the name
            // says nothing to tell two apart (F172).
            App::Base64 | App::Base85 => (
                cx.view.session.outbox_free_name(
                    Text::formatted(format_args!(
                        "{}.txt",
                        Text::lowercase(EN.bip85_password_out).as_str()
                    ))
                    .as_str(),
                ),
                lines(&[value.as_str()]),
            ),
            App::Wif | App::Xprv | App::Hex => {
                let fp = self
                    .key
                    .map(|f| fp_text(faraday_bip::keys::Fingerprint(f)))
                    .unwrap_or_default();
                let app: String = Bip85::app_name(self.app) // public text: the application's name
                    .to_ascii_lowercase() // public text: the application's name
                    .chars()
                    .filter(|c| !matches!(c, ' ' | '(' | ')'))
                    .collect();
                (
                    Text::formatted(format_args!(
                        "bip85-{}-{}-{}.txt",
                        fp.as_str(),
                        app,
                        self.index()?
                    )),
                    lines(&[self.path().as_str(), value.as_str()]),
                )
            }
        };
        let what = match self.app {
            App::Words => EN.bip85_a_child_seed,
            App::Wif | App::Xprv => EN.bip85_a_private_key,
            App::Hex => EN.bip85_secret_bytes,
            App::Base64 | App::Base85 => EN.bip85_a_password,
        };
        let mut out = SecretOut::new(name.as_str(), bytes, what, EN.bip85_secret_warning);
        // The card's own Save puts the value into the vault as the kind of record it is (a key
        // record, an entry, a note): the sheet offers the file alone, never a second, plainer copy.
        out.keep = Keep::None;
        if self.app == App::Words {
            out.ack = Ack::Seed;
        }
        Some(out)
    }
}
