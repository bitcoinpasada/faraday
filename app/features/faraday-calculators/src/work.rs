//! What each calculator works out of the text typed (`main`'s `reading`). It costs what the
//! library it calls costs, so it runs in `update`, once after each change, and `present` only
//! reads what it left (rule A18).

use faraday_bip::keys::{MultisigScriptType, ScriptType};
use faraday_bip::slip132::KeyReading;
use faraday_codec::encodings::{self, Encoding, ReadAs};
use faraday_kernel::Ctx;
use faraday_keys::Spec;
use faraday_text::secret::SecretText;

use crate::state::{Head, Note, Outcome, Read, Row, Script, Tool, Word};

/// A key's fingerprint and its account key's descriptor text.
type NamedKey = (String, String); // public text: a fingerprint and its key's descriptor text

fn hex(bytes: &[u8]) -> SecretText {
    SecretText::of(&faraday_crypto::hex::encode_string(bytes))
}

fn data(head: Head, text: &str) -> Row {
    Row {
        head,
        data: SecretText::of(text),
        word: None,
    }
}

fn word(head: Head, word: Word) -> Row {
    Row {
        head,
        data: SecretText::new(),
        word: Some(word),
    }
}

fn holds(holds: bool) -> Word {
    if holds {
        Word::Holds
    } else {
        Word::DoesNotHold
    }
}

fn read_as(r: Read) -> ReadAs {
    match r {
        Read::Auto => ReadAs::Auto,
        Read::Text => ReadAs::Text,
        Read::Hex => ReadAs::Hex,
    }
}

/// The loaded keys a policy may name by fingerprint: each one's multisig account key with both
/// chains, as `main`'s `ToolsArea::keys`. Costs a key derivation for each key not kept yet.
fn named_keys(cx: &Ctx<'_>) -> Vec<NamedKey> {
    let keys = cx.view.session.keys();
    keys.all()
        .enumerate()
        .filter_map(|(i, k)| {
            let spec = Spec::Multisig(MultisigScriptType::NativeSegwit, 0);
            let text = keys.key_text(cx.compute, i, &spec)?.ok()?;
            Some((k.fingerprint.to_string(), format!("{}/<0;1>/*", &*text))) // public text: an xpub and a fingerprint
        })
        .collect()
}

/// Costs what the calculator's library costs: a hash, a parse of a descriptor, a policy
/// compiled. What `tool` works out of `text`; `None` for nothing typed, and for Units, which is
/// converted as it is drawn.
pub(crate) fn work(
    cx: &Ctx<'_>,
    tool: Tool,
    text: &str,
    how: Read,
    script: Script,
) -> Option<Outcome> {
    if text.trim().is_empty() || tool == Tool::Units {
        return None;
    }
    let c = cx.compute;
    Some(match tool {
        Tool::Units => return None,
        Tool::Hashes => match encodings::read_input(text.trim(), read_as(how)) {
            None => Outcome::note(Note::NotHex),
            Some(bytes) => {
                let h = faraday_bip::hashes::hashes(&bytes);
                Outcome::rows(vec![
                    data(Head::Bytes, &faraday_text::text!("{}", h.len)),
                    Row {
                        head: Head::Sha256,
                        data: hex(&h.sha256),
                        word: None,
                    },
                    Row {
                        head: Head::Sha256d,
                        data: hex(&h.sha256d),
                        word: None,
                    },
                    Row {
                        head: Head::Hash160,
                        data: hex(&h.hash160),
                        word: None,
                    },
                ])
            }
        },
        Tool::Encodings => match encodings::read(text.trim()) {
            None => Outcome::note(Note::NotEncoded),
            Some(r) => {
                let mut rows = vec![word(
                    Head::Encoding,
                    match r.encoding {
                        Encoding::Base58Check => Word::Base58Check,
                        Encoding::Base58 => Word::Base58,
                        Encoding::Bech32 => Word::Bech32,
                        Encoding::Bech32m => Word::Bech32m,
                        Encoding::Hex => Word::Hex,
                    },
                )];
                if let Some(h) = &r.hrp {
                    rows.push(data(Head::Prefix, h));
                }
                if let Some(v) = r.version {
                    rows.push(data(Head::Version, &faraday_text::text!("{}", v)));
                }
                if let Some(ok) = r.checksum {
                    rows.push(word(Head::Checksum, holds(ok)));
                }
                rows.push(Row {
                    head: Head::Bytes,
                    data: hex(&r.bytes),
                    word: None,
                });
                Outcome::rows(rows)
            }
        },
        Tool::Descriptor => match faraday_bip::descriptor::checksum_facts(c, text) {
            None => Outcome::note(Note::NotDescriptor),
            Some(f) => {
                let mut rows = vec![data(Head::Checksum, &f.checksum)];
                if let Some((given, ok)) = &f.given {
                    rows.push(Row {
                        head: Head::Given,
                        data: SecretText::of(given),
                        word: Some(holds(*ok)),
                    });
                }
                rows.push(data(Head::WithChecksum, &f.with_checksum));
                rows.push(word(
                    Head::Wallet,
                    if f.wallet.is_some() {
                        Word::OneThisDevice
                    } else {
                        Word::NotLoadable
                    },
                ));
                let mut o = Outcome::rows(rows);
                o.take = f.wallet.is_some();
                o.repeats = f.repeated.clone();
                o
            }
        },
        Tool::ConvertKey => match faraday_bip::slip132::key_facts(text, cx.view.mode.network) {
            KeyReading::None => Outcome::note(Note::NotKey),
            KeyReading::Private => Outcome::note(Note::ExtendedPrivate),
            KeyReading::Public(f) => {
                let mut rows = vec![data(Head::Bip32, &f.bip32)];
                for (s, k) in &f.slip132 {
                    let head = match s {
                        ScriptType::Legacy => Head::Legacy,
                        ScriptType::NestedSegwit => Head::NestedSegwit,
                        ScriptType::NativeSegwit => Head::NativeSegwit,
                        ScriptType::Taproot => Head::Taproot,
                    };
                    rows.push(data(head, k));
                }
                rows.push(data(Head::Depth, &faraday_text::text!("{}", f.depth)));
                rows.push(data(Head::Fingerprint, &f.fingerprint));
                rows.push(data(Head::Child, &f.child));
                Outcome::rows(rows)
            }
        },
        Tool::Miniscript => {
            use faraday_bip::compile::{PolicyScript, Refusal, compile};
            let by = match script {
                Script::Segwit => PolicyScript::Segwit,
                Script::Taproot => PolicyScript::Taproot,
            };
            match compile(c, text, by, &named_keys(cx)) {
                Ok(f) => {
                    let mut o = Outcome::rows(vec![
                        data(Head::Descriptor, &f.descriptor),
                        data(Head::SpendPaths, &faraday_text::text!("{}", f.paths.len())),
                        word(
                            Head::Wallet,
                            if f.wallet.is_some() {
                                Word::OneThisDevice
                            } else {
                                Word::KeysNeedOrigins
                            },
                        ),
                    ]);
                    o.take = false;
                    o
                }
                // Nothing typed is no refusal: no line.
                Err(Refusal::Empty) => return None,
                Err(Refusal::Policy(m)) => refused(Note::NotPolicy, &m),
                Err(Refusal::Script(m)) => refused(Note::NoScript, &m),
                Err(Refusal::LoneKeyTaproot) => Outcome::note(Note::LoneKeyTaproot),
            }
        }
    })
}

fn refused(note: Note, message: &str) -> Outcome {
    Outcome {
        detail: SecretText::of(message),
        ..Outcome::note(note)
    }
}
