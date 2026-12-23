//! The codec of what a lock carries (05 §7.3, R28): each field of a carried record is written and
//! read here, and `#[derive(CarryValue)]` puts a record together from its fields in the order they
//! are declared. No feature writes a byte layout of its own but where a record that does not read
//! whole must still give what it can (a hold on a key), which its own impl says.
//!
//! Numbers are little-endian; a text and a list are their count in four bytes, then what they
//! hold. A record reads whole or not at all: a count past the bytes left, a tag that names
//! nothing, a text that is no UTF-8 and a byte left over each give none.

use faraday_text::Text;

use crate::message::Public;

/// One field of a carried record: `Public`, so no secret is written by the codec.
pub trait CarryField: Public + Sized {
    /// Adds the field to `out`.
    fn put(&self, out: &mut Vec<u8>);
    /// Takes the field off the front of `bytes`, or none where it does not read.
    fn take(bytes: &mut &[u8]) -> Option<Self>;
}

/// The first `n` bytes, taken off the front.
fn front<'b>(bytes: &mut &'b [u8], n: usize) -> Option<&'b [u8]> {
    let (head, rest) = bytes.split_at_checked(n)?;
    *bytes = rest;
    Some(head)
}

/// A count, written in four bytes. What a lock carries is far under four billion of anything; a
/// longer list is cut at the count, never written with a count that is not its own.
fn put_count(n: usize, out: &mut Vec<u8>) -> usize {
    let n = u32::try_from(n).unwrap_or(u32::MAX);
    n.put(out);
    n as usize
}

macro_rules! number {
    ($($t:ty)+) => {$(
        impl CarryField for $t {
            fn put(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }

            fn take(bytes: &mut &[u8]) -> Option<Self> {
                let raw = front(bytes, core::mem::size_of::<$t>())?;
                Some(<$t>::from_le_bytes(raw.try_into().ok()?))
            }
        }
    )+};
}
number!(u8 u16 u32 u64 i64);

/// A count of the running program, in eight bytes.
impl CarryField for usize {
    fn put(&self, out: &mut Vec<u8>) {
        (*self as u64).put(out);
    }

    fn take(bytes: &mut &[u8]) -> Option<Self> {
        usize::try_from(u64::take(bytes)?).ok()
    }
}

/// A stick, by the adapter's name for it.
impl CarryField for faraday_port::storage::StickId {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
    }

    fn take(bytes: &mut &[u8]) -> Option<Self> {
        Text::take(bytes).map(Self)
    }
}

/// A SHA-256.
impl CarryField for faraday_port::storage::Sha256 {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
    }

    fn take(bytes: &mut &[u8]) -> Option<Self> {
        <[u8; 32]>::take(bytes).map(Self)
    }
}

/// A key's fingerprint.
impl CarryField for faraday_bip::keys::Fingerprint {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
    }

    fn take(bytes: &mut &[u8]) -> Option<Self> {
        <[u8; 4]>::take(bytes).map(Self)
    }
}

/// What is known of a vault's record, in its own text (`KnownRecord::to_text`), which a backup's
/// plan keeps too.
impl CarryField for crate::vaults::KnownRecord {
    fn put(&self, out: &mut Vec<u8>) {
        self.to_text().put(out);
    }

    fn take(bytes: &mut &[u8]) -> Option<Self> {
        Self::read(Text::take(bytes)?.as_str())
    }
}

impl CarryField for bool {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }

    fn take(bytes: &mut &[u8]) -> Option<Self> {
        match front(bytes, 1)? {
            [0] => Some(false),
            [1] => Some(true),
            _ => None,
        }
    }
}

impl CarryField for Text {
    fn put(&self, out: &mut Vec<u8>) {
        put_count(self.len(), out);
        out.extend_from_slice(self.as_bytes());
    }

    fn take(bytes: &mut &[u8]) -> Option<Self> {
        let n = u32::take(bytes)? as usize;
        Some(Text::of(core::str::from_utf8(front(bytes, n)?).ok()?))
    }
}

impl<const N: usize> CarryField for [u8; N] {
    fn put(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(self);
    }

    fn take(bytes: &mut &[u8]) -> Option<Self> {
        front(bytes, N)?.try_into().ok()
    }
}

impl<T: CarryField> CarryField for Option<T> {
    fn put(&self, out: &mut Vec<u8>) {
        self.is_some().put(out);
        if let Some(value) = self {
            value.put(out);
        }
    }

    fn take(bytes: &mut &[u8]) -> Option<Self> {
        if bool::take(bytes)? {
            T::take(bytes).map(Some)
        } else {
            Some(None)
        }
    }
}

impl<T: CarryField> CarryField for Vec<T> {
    fn put(&self, out: &mut Vec<u8>) {
        let n = put_count(self.len(), out);
        for value in self.iter().take(n) {
            value.put(out);
        }
    }

    /// No room is made for the count before what it counts has read: a wrong count costs nothing.
    fn take(bytes: &mut &[u8]) -> Option<Self> {
        let n = u32::take(bytes)? as usize;
        if n > bytes.len() {
            return None;
        }
        let mut all = Vec::new();
        for _ in 0..n {
            all.push(T::take(bytes)?);
        }
        Some(all)
    }
}

impl<A: CarryField, B: CarryField> CarryField for (A, B) {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
        self.1.put(out);
    }

    fn take(bytes: &mut &[u8]) -> Option<Self> {
        Some((A::take(bytes)?, B::take(bytes)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lock::CarryValue;

    #[derive(crate::Public, crate::CarryValue, PartialEq, Eq)]
    enum Kind {
        Plain,
        Named(Text),
        Placed { at: u16, on: bool },
    }

    #[derive(crate::Public, crate::CarryValue, PartialEq, Eq)]
    struct There;

    #[derive(crate::Public, crate::CarryValue, PartialEq, Eq)]
    #[carry(check = sound)]
    struct Record {
        kinds: Vec<Kind>,
        digest: Option<[u8; 32]>,
        pairs: Vec<(u64, Text)>,
        /// Not carried.
        #[carry(skip)]
        label: Text,
    }

    impl Record {
        fn sound(self) -> Option<Record> {
            (self.kinds.len() < 9).then_some(self)
        }
    }

    fn record() -> Record {
        Record {
            kinds: vec![
                Kind::Plain,
                Kind::Named(Text::of("a\tb\nc")),
                Kind::Placed { at: 700, on: true },
            ],
            digest: Some([7; 32]),
            pairs: vec![(u64::MAX, Text::of("")), (1, Text::of("é"))],
            label: Text::of("not carried"),
        }
    }

    /// Invariant: A record on the derive reads back as it was written, whatever its texts hold, but for a field that is not carried, which comes back empty; one whose own check fails reads as none.
    /// Regression: A tab or a line break in a name split the record, or a record its own rule refuses came back.
    /// Owner: app
    #[test]
    fn a_derived_record_reads_back_as_written() {
        let mut want = record();
        let read = Record::decode(record().encode().expose());
        want.label = Text::new();
        assert!(read == Some(want));
        assert!(There::decode(There.encode().expose()) == Some(There));
        assert!(!There.encode().expose().is_empty(), "an entry has bytes");
        let mut many = record();
        many.kinds = (0..9).map(|_| Kind::Plain).collect();
        assert!(Record::decode(many.encode().expose()).is_none());
    }

    /// Invariant: A record cut anywhere, with a byte left over, with a tag that names nothing or with a count past its bytes reads as none, never in part.
    /// Regression: A torn entry was half read, so the next process stood on a part of what the last one left; or a wrong count took the memory it named.
    /// Owner: app
    #[test]
    fn a_torn_or_foreign_record_is_refused_whole() {
        let whole = record().encode().expose().clone();
        for n in 0..whole.len() {
            assert!(Record::decode(&whole[..n]).is_none(), "cut at {n}");
        }
        let mut long = whole.clone();
        long.push(0);
        assert!(Record::decode(&long).is_none());
        let mut tag = whole.clone();
        tag[4] = 3;
        assert!(Record::decode(&tag).is_none());
        let mut count = whole;
        count[..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Record::decode(&count).is_none());
        assert!(There::decode(&[]).is_none() && There::decode(&[2]).is_none());
    }
}
