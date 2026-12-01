//! A "Lock and write": the files For the stick, by name and SHA-256, kept across the lock that the
//! press asks for. No bytes cross: the Outbox carries the files, and the next process writes only
//! a file whose name and hash both match (`main`'s fix 7e7cfa757).

use faraday_kernel::{CarryName, CarryValue, Public};
use faraday_port::bytes::Bytes;
use faraday_text::{Text, text};

/// The entry a lock carries.
pub const WRITE_WAITING: CarryName = CarryName::new("stick_visit.write-waiting", false, false);

/// The files a "Lock and write", or a take-away's write through the lock, writes to the stick, and
/// which stick.
#[derive(Public, Default, PartialEq, Eq)]
pub struct WriteWait {
    /// The stick in when it was pressed, by its identity (`stick_identity`); none when no stick
    /// was in.
    pub stick: Option<Text>,
    /// The stick's label, for the sheet that asks; not kept across the lock.
    pub label: Text,
    /// The spend's own wait: its write ends on the spend's end card.
    pub spend: bool,
    /// The files, by name.
    pub names: Vec<Text>,
    /// Each file's SHA-256, in the order of `names`: with the name, which file it is.
    pub hashes: Vec<[u8; 32]>,
}

impl WriteWait {
    /// The wait, to be kept: none when the counts differ, or when the stick's identity or a name
    /// holds a control character, which could make a line of its own in the encoding.
    #[must_use]
    pub fn sound(self) -> Option<WriteWait> {
        let control = |t: &Text| t.chars().any(char::is_control);
        let clean = !self.stick.iter().chain(&self.names).any(control);
        (clean && self.names.len() == self.hashes.len() && !self.names.is_empty()).then_some(self)
    }
}

impl CarryValue for WriteWait {
    /// The stick's identity on the first line (empty for none), "spend" or nothing on the second,
    /// then one file a line: its SHA-256 as 64 hex digits, a space, its name.
    fn encode(&self) -> Bytes {
        let mut out: Vec<u8> = Vec::new();
        out.extend_from_slice(self.stick.as_deref().unwrap_or("").as_bytes());
        out.push(b'\n');
        if self.spend {
            out.extend_from_slice(b"spend");
        }
        for (name, hash) in self.names.iter().zip(&self.hashes) {
            out.push(b'\n');
            for byte in hash {
                out.extend_from_slice(text!("{byte:02x}").as_bytes());
            }
            out.push(b' ');
            out.extend_from_slice(name.as_bytes());
        }
        Bytes::new(out)
    }

    /// What `encode` kept; none when no file is left, when any file's line has no SHA-256, or
    /// when a line holds a control character: then nothing is written.
    fn decode(bytes: &[u8]) -> Option<WriteWait> {
        let mut lines = bytes.split(|b| *b == b'\n');
        let stick = lines
            .next()
            .filter(|l| !l.is_empty())
            .map(Text::from_utf8_lossy);
        let spend = lines.next() == Some(b"spend".as_slice());
        let (hashes, names): (Vec<[u8; 32]>, Vec<Text>) = lines
            .filter(|l| !l.is_empty())
            .map(waiting_file)
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .unzip();
        WriteWait {
            stick,
            label: Text::default(),
            spend,
            names,
            hashes,
        }
        .sound()
    }
}

/// One file's line of the encoding.
fn waiting_file(line: &[u8]) -> Option<([u8; 32], Text)> {
    let (hex, rest) = line.split_at_checked(64)?;
    let name = rest.strip_prefix(b" ").filter(|n| !n.is_empty())?;
    let mut hash = [0u8; 32];
    for (byte, pair) in hash.iter_mut().zip(hex.chunks_exact(2)) {
        let high = char::from(pair[0]).to_digit(16)?;
        let low = char::from(pair[1]).to_digit(16)?;
        *byte = u8::try_from(high * 16 + low).ok()?;
    }
    Some((hash, Text::from_utf8_lossy(name)))
}
