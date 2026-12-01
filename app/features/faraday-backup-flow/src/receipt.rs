//! What the last stick visit wrote, as a receipt: kept across a lock in the kept state, gone at
//! power-off and replaced by the next write. Nothing on it is written again.
//!
//! The stick visit shares it; it lives here until the stick visit is built, and moves to a part
//! then. The heading text ("Written to STICK at 14:02") is a screen's and is not here.

use faraday_text::{Text, text};

/// What the last stick visit wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Receipt {
    /// The stick's label.
    pub label: Text,
    /// The stick's identity: its FAT volume serial in hex, else the place the shell found it.
    pub stick: Text,
    /// When the write was answered, Unix seconds, when the clock is known.
    pub time: Option<u64>,
    /// One row per file sent.
    pub files: Vec<ReceiptFile>,
    /// The backup flow wrote it. Its bytes are the flow's sealings, which no ordinary visit writes
    /// over a copy of the same vault.
    pub by_flow: bool,
}

/// One file on a [`Receipt`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptFile {
    /// Its name.
    pub name: Text,
    /// SHA-256 of the bytes written.
    pub hash: [u8; 32],
    /// Written, read back and matched.
    pub verified: bool,
    /// Why it was not, when it was not.
    pub failure: Option<Text>,
}

/// A field of the kept state: no tab or line break.
fn field(s: &str) -> Text {
    s.chars()
        .map(|c| {
            if matches!(c, '\t' | '\n' | '\r') {
                ' '
            } else {
                c
            }
        })
        .collect()
}

impl Receipt {
    /// The file written and matched under `name` with bytes of this SHA-256.
    pub fn holds(&self, name: &str, hash: &[u8; 32]) -> bool {
        self.files
            .iter()
            .any(|f| f.verified && f.name.as_str() == name && f.hash == *hash)
    }

    /// Whether `name` was written and matched.
    pub fn wrote(&self, name: &str) -> bool {
        self.files
            .iter()
            .any(|f| f.verified && f.name.as_str() == name)
    }

    /// As the kept state holds it: a `receipt` line, then a `file` line per file, fields split by
    /// tabs.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = text!(
            "receipt\t{}\t{}\t{}\t{}\n",
            &*field(&self.label),
            &*self.time.map_or(Text::new(), |t| text!("{t}")),
            &*field(&self.stick),
            u8::from(self.by_flow)
        );
        for f in &self.files {
            out.push_str(&text!(
                "file\t{}\t{}\t{}\t{}\n",
                &*field(&f.name),
                &*faraday_crypto::hex::encode_string(&f.hash),
                u8::from(f.verified),
                &*field(f.failure.as_ref().map_or("", |t| t.as_str()))
            ));
        }
        out.as_bytes().to_vec()
    }

    /// Read back; `None` when no `receipt` line reads. A file line that does not read is left
    /// out, and one before the `receipt` line has no receipt to join.
    pub fn decode(bytes: &[u8]) -> Option<Receipt> {
        let text = Text::from_utf8_lossy(bytes);
        let mut out: Option<Receipt> = None;
        for line in text.as_str().lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f[..] {
                ["receipt", label, time]
                | ["receipt", label, time, _]
                | ["receipt", label, time, _, _] => {
                    out = Some(Receipt {
                        label: Text::of(label),
                        stick: f.get(3).map_or_else(Text::new, |s| Text::of(s)),
                        time: time.parse().ok(),
                        files: Vec::new(),
                        by_flow: f.get(4) == Some(&"1"),
                    });
                }
                ["file", name, hash, verified, failure] => {
                    let Some(hash) = faraday_crypto::hex::decode_exact::<32>(hash) else {
                        continue;
                    };
                    if let Some(r) = out.as_mut() {
                        r.files.push(ReceiptFile {
                            name: Text::of(name),
                            hash,
                            verified: verified == "1",
                            failure: (!failure.is_empty()).then(|| Text::of(failure)),
                        });
                    }
                }
                _ => {}
            }
        }
        out
    }
}
