//! The fountain code of BCR-2020-005: a message split into fragments,
//! then an endless stream of parts, each the XOR of a chosen subset.
//!
//! The first `n` parts are the `n` fragments in order. Every later part
//! mixes a subset chosen from the part's own sequence number and the
//! message checksum, so a receiver that joins the stream late, or misses
//! frames, still resolves every fragment. That is what a coordinator
//! such as Sparrow emits and what the device must finish.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use super::Fault;
use super::xoshiro::Xoshiro256;
use faraday_crypto::crc32;

/// Bytes of a message or of a part of one: wiped when dropped.
pub type Wiped = zeroize::Zeroizing<Vec<u8>>;

/// One part of a fountain-encoded message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// 1-based position in the stream.
    pub sequence: usize,
    /// How many fragments the message was split into.
    pub sequence_count: usize,
    /// Length of the message before padding.
    pub message_length: usize,
    /// CRC-32 of the message.
    pub checksum: u32,
    /// The fragment, or the XOR of several.
    pub data: Wiped,
}

impl Part {
    /// The part as CBOR: an untagged five-element array of `seqNum`,
    /// `seqLen`, `messageLen`, `checksum` and `data`, each integer in
    /// its shortest form and the data a definite-length byte string.
    pub fn cbor(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.data.len() + 16);
        out.push(0x85);
        crate::cbor::push_uint32(&mut out, self.sequence as u32);
        crate::cbor::push_uint32(&mut out, self.sequence_count as u32);
        crate::cbor::push_uint32(&mut out, self.message_length as u32);
        crate::cbor::push_uint32(&mut out, self.checksum);
        out.extend_from_slice(&zeroize::Zeroizing::new(crate::cbor::bytes(&self.data)));
        out
    }

    /// The part behind `cbor`. Trailing bytes are an error.
    pub fn from_cbor(cbor: &[u8]) -> Result<Self, Fault> {
        let mut cursor = crate::cbor::Reader::new(cbor);
        if cursor.read().map_err(|_| Fault::Cbor)? != 0x85 {
            return Err(Fault::Cbor);
        }
        let part = Self {
            sequence: cursor.uint32().map_err(|_| Fault::Cbor)? as usize,
            sequence_count: cursor.uint32().map_err(|_| Fault::Cbor)? as usize,
            message_length: cursor.uint32().map_err(|_| Fault::Cbor)? as usize,
            checksum: cursor.uint32().map_err(|_| Fault::Cbor)?,
            data: Wiped::new(cursor.byte_string().map_err(|_| Fault::Cbor)?),
        };
        if !cursor.is_done() {
            return Err(Fault::Cbor);
        }
        Ok(part)
    }

    /// Which fragments this part is the XOR of.
    pub fn indexes(&self) -> Vec<usize> {
        choose_fragments(self.sequence, self.sequence_count, self.checksum)
    }

    /// The `<seq>-<count>` segment of the part's URI.
    pub fn sequence_id(&self) -> faraday_text::Text {
        faraday_text::text!("{}-{}", self.sequence, self.sequence_count)
    }
}

/// Emits the parts of one message, endlessly.
pub struct Encoder {
    fragments: Vec<Vec<u8>>,
    fragment_count: usize,
    message_length: usize,
    checksum: u32,
    current_sequence: usize,
}

impl Encoder {
    /// An encoder over `message`, split into fragments of at most
    /// `max_fragment_length` bytes.
    pub fn new(message: &[u8], max_fragment_length: usize) -> Result<Self, Fault> {
        if message.is_empty() {
            return Err(Fault::EmptyMessage);
        }
        if max_fragment_length == 0 {
            return Err(Fault::InvalidFragmentLen);
        }
        let fragments = partition(message, fragment_length(message.len(), max_fragment_length));
        Ok(Self {
            fragment_count: fragments.len(),
            fragments,
            message_length: message.len(),
            checksum: crc32(message),
            current_sequence: 0,
        })
    }

    /// How many parts have been emitted.
    pub const fn current_sequence(&self) -> usize {
        self.current_sequence
    }

    /// How many fragments the message was split into.
    pub const fn fragment_count(&self) -> usize {
        self.fragment_count
    }

    /// The next part.
    pub fn next_part(&mut self) -> Part {
        self.current_sequence += 1;
        let indexes = choose_fragments(self.current_sequence, self.fragment_count, self.checksum);
        let mut mixed = Wiped::new(alloc::vec![0; self.fragments[0].len()]);
        for index in indexes {
            xor(&mut mixed, &self.fragments[index]);
        }
        Part {
            sequence: self.current_sequence,
            sequence_count: self.fragment_count,
            message_length: self.message_length,
            checksum: self.checksum,
            data: mixed,
        }
    }
}

/// The fragments hold the message: wiped when the encoder is dropped.
impl core::fmt::Debug for Encoder {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Encoder(..)")
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        for f in &mut self.fragments {
            zeroize::Zeroize::zeroize(f);
        }
    }
}

impl zeroize::ZeroizeOnDrop for Encoder {}

/// How many distinct parts a decoder keeps per fragment of the message.
const MAX_PARTS_PER_FRAGMENT: usize = 4;

/// Distinct parts a decoder keeps beyond that, for short messages.
const PARTS_SLACK: usize = 64;

/// Buffer entries one `receive` may visit in its subset and superset
/// scans (each scan counts the whole buffer, an upper bound) before the
/// decoder gives up and drops what it holds. One visit compares at most 32
/// words. Chosen from measurement on a 2048-fragment message: a stream
/// that loses a tenth of its plain parts peaks at 1.2 million visits in one
/// part, a quarter at 12.5 million, a third at 40 million, half at 150
/// million; the budget sits above a third lost and bounds the one part a
/// crafted stream can make costly to about two seconds on a Pi 3B+.
const WORK_BUDGET: usize = 1 << 26;

/// A set of fragment indexes as a fixed bit set: one bit per fragment,
/// so a held part costs the same few words however many fragments it
/// mixes, and the tests the decoder makes against the held parts are a
/// word at a time.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Set(Vec<u64>);

impl Set {
    fn from_indexes(words: usize, indexes: &[usize]) -> Self {
        let mut set = Self(alloc::vec![0; words]);
        for &i in indexes {
            set.0[i / 64] |= 1 << (i % 64);
        }
        set
    }

    fn len(&self) -> usize {
        self.0.iter().map(|w| w.count_ones() as usize).sum()
    }

    fn contains(&self, index: usize) -> bool {
        self.0
            .get(index / 64)
            .is_some_and(|w| w >> (index % 64) & 1 == 1)
    }

    fn remove(&mut self, index: usize) {
        self.0[index / 64] &= !(1 << (index % 64));
    }

    /// Whether every index here is also in `other`.
    fn is_subset_of(&self, other: &Self) -> bool {
        self.0.iter().zip(&other.0).all(|(a, b)| a & !b == 0)
    }

    /// Takes every index of `other` out.
    fn subtract(&mut self, other: &Self) {
        for (a, b) in self.0.iter_mut().zip(&other.0) {
            *a &= !b;
        }
    }

    /// The index, when exactly one is here.
    fn single(&self) -> Option<usize> {
        let mut found = None;
        for (n, &w) in self.0.iter().enumerate() {
            if w == 0 {
                continue;
            }
            if found.is_some() || !w.is_power_of_two() {
                return None;
            }
            found = Some(n * 64 + w.trailing_zeros() as usize);
        }
        found
    }

    fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().enumerate().flat_map(|(n, &w)| {
            (0..64)
                .filter(move |b| w >> b & 1 == 1)
                .map(move |b| n * 64 + b)
        })
    }
}

/// Accumulates parts until every fragment is resolved. What it has read
/// is wiped when it is dropped: a code read by the camera may be a seed.
#[derive(Default)]
pub struct Decoder {
    decoded: BTreeMap<usize, Wiped>,
    received: BTreeSet<Set>,
    buffer: BTreeMap<Set, Wiped>,
    queue: Vec<(usize, Wiped)>,
    sequence_count: usize,
    message_length: usize,
    checksum: u32,
    fragment_length: usize,
    /// Buffer entries visited by the part being received.
    work: usize,
    /// The most any single `receive` visited so far (for the tests).
    #[cfg(test)]
    peak_work: usize,
    /// A smaller budget for a test to hit; 0 keeps `WORK_BUDGET`.
    #[cfg(test)]
    test_budget: usize,
}

impl Decoder {
    /// Takes one part in. `Ok(false)` means the part told the decoder
    /// nothing it did not already know.
    pub fn receive(&mut self, part: Part) -> Result<bool, Fault> {
        if self.complete() {
            return Ok(false);
        }
        if part.sequence_count == 0 || part.data.is_empty() || part.message_length == 0 {
            return Err(Fault::EmptyPart);
        }
        if part.sequence == 0 {
            return Err(Fault::InvalidSequence);
        }
        if self.received.is_empty() {
            self.sequence_count = part.sequence_count;
            self.message_length = part.message_length;
            self.checksum = part.checksum;
            self.fragment_length = part.data.len();
        } else if !self.validate(&part) {
            return Err(Fault::InconsistentPart);
        }
        let indexes = Set::from_indexes(self.words(), &part.indexes());
        if self.received.contains(&indexes) {
            return Ok(false);
        }
        // An honest stream resolves in a small multiple of its fragment
        // count; one that has not by now is not going to, and what it
        // left is dropped so that the next code starts clean.
        if self.received.len() >= MAX_PARTS_PER_FRAGMENT * self.sequence_count + PARTS_SLACK {
            *self = Decoder::default();
            return Err(Fault::TooManyParts);
        }
        self.received.insert(indexes.clone());
        self.work = 0;
        if let Some(index) = indexes.single() {
            self.decoded.insert(index, part.data.clone());
            self.queue.push((index, part.data));
            self.process_queue();
        } else {
            self.process_complex(part.data, indexes);
            // A mix reduced to one fragment resolves it, and that
            // fragment reduces the mixes waiting for it.
            self.process_queue();
        }
        #[cfg(test)]
        {
            self.peak_work = self.peak_work.max(self.work);
        }
        if self.work > self.budget() {
            #[cfg(test)]
            let (peak, budget) = (self.peak_work, self.test_budget);
            *self = Decoder::default();
            #[cfg(test)]
            {
                self.peak_work = peak;
                self.test_budget = budget;
            }
            return Err(Fault::TooManyParts);
        }
        Ok(true)
    }

    /// Counts a scan of the whole buffer against the work budget; false
    /// once the budget is spent.
    fn spend(&mut self) -> bool {
        self.work = self.work.saturating_add(self.buffer.len());
        self.work <= self.budget()
    }

    fn budget(&self) -> usize {
        #[cfg(test)]
        if self.test_budget != 0 {
            return self.test_budget;
        }
        WORK_BUDGET
    }

    /// Words of a fragment set for this message.
    fn words(&self) -> usize {
        self.sequence_count.div_ceil(64)
    }

    /// Reduces every buffered mix against a freshly resolved fragment,
    /// which may resolve further fragments in turn.
    fn process_queue(&mut self) {
        while let Some((index, simple)) = self.queue.pop() {
            if !self.spend() {
                self.queue.clear();
                return;
            }
            let mixes: Vec<Set> = self
                .buffer
                .keys()
                .filter(|indexes| indexes.contains(index))
                .cloned()
                .collect();
            for indexes in mixes {
                if self.work > self.budget() {
                    self.queue.clear();
                    return;
                }
                let Some(mut data) = self.buffer.remove(&indexes) else {
                    continue;
                };
                let mut rest = indexes;
                rest.remove(index);
                xor(&mut data, &simple);
                self.settle(data, rest);
            }
        }
    }

    /// Reduces a mix against everything already resolved, then either
    /// resolves a fragment or buffers what is left.
    fn process_complex(&mut self, mut data: Wiped, mut indexes: Set) {
        let known: Vec<usize> = indexes
            .iter()
            .filter(|index| self.decoded.contains_key(index))
            .collect();
        if indexes.len() == known.len() {
            return;
        }
        for index in known {
            indexes.remove(index);
            if let Some(fragment) = self.decoded.get(&index) {
                xor(&mut data, fragment);
            }
        }
        self.settle(data, indexes);
    }

    /// Keeps what a mix has come to, as BCR-2020-005's decoder (URKit's)
    /// does: a mix is reduced by every buffered mix whose fragments are a
    /// strict subset of its own, and once buffered it reduces every mix
    /// whose fragments are a strict superset of its own. One fragment
    /// left resolves it. The mixes a buffered one reduces wait on a work
    /// list, so the depth does not grow with what is held.
    fn settle(&mut self, data: Wiped, indexes: Set) {
        let mut work = alloc::vec![(data, indexes)];
        while let Some((mut data, mut indexes)) = work.pop() {
            if !self.spend() {
                self.queue.clear();
                return;
            }
            if indexes.len() > 1 {
                for index in indexes.clone().iter() {
                    if let Some(fragment) = self.decoded.get(&index) {
                        xor(&mut data, fragment);
                        indexes.remove(index);
                    }
                }
            }
            while indexes.len() > 1 {
                if !self.spend() {
                    self.queue.clear();
                    return;
                }
                let size = indexes.len();
                let subset = self
                    .buffer
                    .iter()
                    .find(|(k, _)| k.len() < size && k.is_subset_of(&indexes));
                let Some((k, v)) = subset else { break };
                xor(&mut data, v);
                indexes.subtract(k);
            }
            let size = indexes.len();
            if size == 0 {
                continue;
            }
            if let Some(index) = indexes.single() {
                self.decoded.insert(index, data.clone());
                self.queue.push((index, data));
                continue;
            }
            if self.buffer.contains_key(&indexes) {
                continue;
            }
            let supersets: Vec<Set> = self
                .buffer
                .keys()
                .filter(|k| k.len() > size && indexes.is_subset_of(k))
                .cloned()
                .collect();
            for k in supersets {
                let Some(mut d) = self.buffer.remove(&k) else {
                    continue;
                };
                xor(&mut d, &data);
                let mut rest = k;
                rest.subtract(&indexes);
                work.push((d, rest));
            }
            self.buffer.insert(indexes, data);
        }
    }

    /// Whether every fragment is resolved.
    pub fn complete(&self) -> bool {
        self.message_length != 0 && self.decoded.len() == self.sequence_count
    }

    /// How many fragments are resolved, or `None` before the first part.
    pub fn resolved_fragment_count(&self) -> Option<usize> {
        (self.message_length != 0).then_some(self.decoded.len())
    }

    /// How many fragments the message has; `0` before the first part.
    pub const fn fragment_count(&self) -> usize {
        self.sequence_count
    }

    /// The fragments not resolved yet, numbered from 0, in order; empty
    /// before the first part. A fragment resolved from mixtures is not
    /// among them.
    pub fn missing(&self) -> Vec<usize> {
        (0..self.sequence_count)
            .filter(|i| !self.decoded.contains_key(i))
            .collect()
    }

    /// Whether a part belongs to the message the decoder is assembling.
    fn validate(&self, part: &Part) -> bool {
        !self.received.is_empty()
            && part.sequence_count == self.sequence_count
            && part.message_length == self.message_length
            && part.checksum == self.checksum
            && part.data.len() == self.fragment_length
    }

    /// The message, once complete: the fragments joined, the padding
    /// checked to be zero and the checksum checked.
    pub fn message(&self) -> Result<Option<Wiped>, Fault> {
        if !self.complete() {
            return Ok(None);
        }
        let mut combined = Wiped::new(Vec::with_capacity(
            self.sequence_count * self.fragment_length,
        ));
        for index in 0..self.sequence_count {
            combined.extend_from_slice(self.decoded.get(&index).ok_or(Fault::Cbor)?);
        }
        let padding = combined.get(self.message_length..).ok_or(Fault::Cbor)?;
        if padding.iter().any(|&b| b != 0) {
            return Err(Fault::InvalidPadding);
        }
        combined.truncate(self.message_length);
        if crc32(&combined) != self.checksum {
            return Err(Fault::MessageChecksum);
        }
        Ok(Some(combined))
    }
}

/// `a / b`, rounded up.
const fn div_ceil(a: usize, b: usize) -> usize {
    if a.is_multiple_of(b) {
        a / b
    } else {
        a / b + 1
    }
}

/// The fragment length BCR-2020-005 picks: as many fragments as the
/// maximum needs, then the message spread evenly over them.
pub const fn fragment_length(data_length: usize, max_fragment_length: usize) -> usize {
    div_ceil(data_length, div_ceil(data_length, max_fragment_length))
}

/// `data` in fragments of `fragment_length`, the last zero-padded.
fn partition(data: &[u8], fragment_length: usize) -> Vec<Vec<u8>> {
    let total = div_ceil(data.len(), fragment_length) * fragment_length;
    let mut padded = Wiped::new(Vec::with_capacity(total));
    padded.extend_from_slice(data);
    padded.resize(total, 0);
    padded.chunks(fragment_length).map(Vec::from).collect()
}

/// Which fragments part `sequence` mixes.
///
/// The first `fragment_count` parts are the fragments themselves. After
/// that the seed is the sequence number and the checksum, both 32-bit
/// big-endian, hashed with SHA-256.
fn choose_fragments(sequence: usize, fragment_count: usize, checksum: u32) -> Vec<usize> {
    if sequence <= fragment_count {
        return alloc::vec![sequence - 1];
    }
    let mut seed = [0u8; 8];
    seed[0..4].copy_from_slice(&(sequence as u32).to_be_bytes());
    seed[4..8].copy_from_slice(&checksum.to_be_bytes());

    let mut xoshiro = Xoshiro256::from_bytes(&seed);
    let degree = xoshiro.choose_degree(fragment_count);
    xoshiro.shuffled((0..fragment_count).collect(), degree)
}

fn xor(target: &mut [u8], other: &[u8]) {
    for (a, &b) in target.iter_mut().zip(other.iter()) {
        *a ^= b;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ur::xoshiro::test_utils::make_message;

    fn crafted(sequence: usize, count: usize, checksum: u32) -> Part {
        Part {
            sequence,
            sequence_count: count,
            message_length: count * 16,
            checksum,
            data: Wiped::new(alloc::vec![sequence as u8; 16]),
        }
    }

    /// The crafted stream: many fragments, parts that mix half of them or
    /// more (which resolve nothing), then parts that mix two, each a
    /// subset of a quarter of the held ones. Returns the decoder and
    /// whether a part was refused.
    fn wide_then_pairs(count: usize, wide_parts: usize, budget: usize) -> (Decoder, bool) {
        let checksum = 0x1234_5678;
        let mut decoder = Decoder::default();
        let (mut wide, mut sequence) = (0, count);
        while wide < wide_parts {
            sequence += 1;
            let part = crafted(sequence, count, checksum);
            if part.indexes().len() > count / 2 {
                // Parts that mix every fragment are one set: a repeat is
                // told nothing new.
                if decoder.receive(part).unwrap() {
                    wide += 1;
                }
            }
        }
        decoder.test_budget = budget;
        decoder.peak_work = 0;
        for _ in 0..(count / 4) {
            loop {
                sequence += 1;
                let part = crafted(sequence, count, checksum);
                if part.indexes().len() == 2 {
                    match decoder.receive(part) {
                        Ok(_) => break,
                        Err(Fault::TooManyParts) => return (decoder, true),
                        Err(e) => panic!("{e:?}"),
                    }
                }
            }
        }
        (decoder, false)
    }

    /// Invariant: A stream of wide mixes followed by pairs costs no one part more than the decoder's work budget.
    /// Regression: Each new mix is reduced against every held mix, so a crafted stream makes one part scan the whole buffer many times.
    /// Owner: domain
    #[test]
    fn wide_mixes_followed_by_pairs_cost_no_part_more_than_the_work_budget() {
        let (decoder, refused) = wide_then_pairs(512, 1500, 0);
        assert!(!refused, "an honest-sized stream was refused");
        assert!(
            decoder.peak_work <= WORK_BUDGET,
            "one part visited {} entries",
            decoder.peak_work
        );
        // What the counter measures: more than the held parts, so the
        // pairs did scan them.
        assert!(decoder.peak_work > 1500);
    }

    /// Invariant: A UR part that would take more than the work budget is refused, and the decoder holds nothing after it.
    /// Regression: A part over the budget is refused but its partial reductions are kept, so the next part starts from a torn state.
    /// Owner: domain
    #[test]
    fn a_part_that_would_visit_more_than_the_work_budget_is_refused_and_the_decoder_starts_clean() {
        let budget = 5_000;
        let (decoder, refused) = wide_then_pairs(512, 1500, budget);
        assert!(refused, "peak {}", decoder.peak_work);
        // The budget and one more scan of what was held, at most.
        assert!(
            decoder.peak_work <= budget + 4 * 512 + PARTS_SLACK,
            "peak {}",
            decoder.peak_work
        );
        assert!(decoder.received.is_empty() && decoder.buffer.is_empty());
    }

    /// Invariant: A message of 2048 fragments that lost a quarter of its plain parts decodes within the work budget.
    /// Regression: The work budget is set below what an honest large animated code needs.
    /// Owner: domain
    #[test]
    fn a_message_of_2048_fragments_that_lost_a_quarter_of_its_plain_parts_decodes_within_the_work_budget()
     {
        let message = make_message("Wolf", 2048 * 8);
        let mut encoder = Encoder::new(&message, 8).unwrap();
        assert_eq!(encoder.fragment_count(), 2048);
        let mut decoder = Decoder::default();
        loop {
            let part = encoder.next_part();
            if part.sequence <= 2048 && part.sequence.is_multiple_of(4) {
                continue;
            }
            decoder.receive(part).unwrap();
            if decoder.complete() {
                break;
            }
        }
        assert_eq!(decoder.message().unwrap().unwrap().as_slice(), &message[..]);
        assert!(
            decoder.peak_work <= WORK_BUDGET,
            "an honest stream visited {} entries in one part",
            decoder.peak_work
        );
    }

    fn hex(bytes: &[u8]) -> faraday_text::Text {
        use core::fmt::Write as _;
        let mut out = faraday_text::Text::new();
        for b in bytes {
            let _ = write!(out, "{b:02x}");
        }
        out
    }

    /// Invariant: A UR encoder and a QR matrix are wiped when dropped.
    /// Regression: The encoder's buffers or a secret's code matrix are freed without wiping, so a shown secret stays in memory (main 3c3d24679).
    /// Owner: domain
    #[test]
    fn an_encoder_and_a_qr_matrix_are_wiped_on_drop() {
        // What holds a message on its way to a code is wiped with it.
        fn wiped_on_drop<T: zeroize::ZeroizeOnDrop>() {}
        wiped_on_drop::<Encoder>();
        wiped_on_drop::<crate::qr::QrMatrix>();
    }

    /// Invariant: Fragment lengths are chosen as BCR-2020-005 chooses them.
    /// Regression: The fragment length is the maximum given rather than the message spread evenly over the fragments it needs.
    /// Owner: domain
    #[test]
    fn fragment_lengths_match_the_specification() {
        assert_eq!(fragment_length(12345, 1955), 1764);
        assert_eq!(fragment_length(12345, 30000), 12345);
        assert_eq!(fragment_length(10, 4), 4);
        assert_eq!(fragment_length(10, 5), 5);
        assert_eq!(fragment_length(10, 6), 5);
        assert_eq!(fragment_length(10, 10), 10);
    }

    /// Invariant: A message is split into zero-padded fragments as BCR-2020-005 says.
    /// Regression: The last fragment is left short or padded with something other than zeros.
    /// Owner: domain
    #[test]
    fn the_message_is_split_as_the_specification_says() {
        let message = make_message("Wolf", 1024);
        let fragments = partition(&message, fragment_length(message.len(), 100));
        let expected = [
            "916ec65cf77cadf55cd7f9cda1a1030026ddd42e905b77adc36e4f2d3ccba44f7f04f2de44f42d84c374a0e149136f25b01852545961d55f7f7a8cde6d0e2ec43f3b2dcb644a2209e8c9e34af5c4747984a5e873c9cf5f965e25ee29039f",
            "df8ca74f1c769fc07eb7ebaec46e0695aea6cbd60b3ec4bbff1b9ffe8a9e7240129377b9d3711ed38d412fbb4442256f1e6f595e0fc57fed451fb0a0101fb76b1fb1e1b88cfdfdaa946294a47de8fff173f021c0e6f65b05c0a494e50791",
            "270a0050a73ae69b6725505a2ec8a5791457c9876dd34aadd192a53aa0dc66b556c0c215c7ceb8248b717c22951e65305b56a3706e3e86eb01c803bbf915d80edcd64d4d41977fa6f78dc07eecd072aae5bc8a852397e06034dba6a0b570",
            "797c3a89b16673c94838d884923b8186ee2db5c98407cab15e13678d072b43e406ad49477c2e45e85e52ca82a94f6df7bbbe7afbed3a3a830029f29090f25217e48d1f42993a640a67916aa7480177354cc7440215ae41e4d02eae9a1912",
            "33a6d4922a792c1b7244aa879fefdb4628dc8b0923568869a983b8c661ffab9b2ed2c149e38d41fba090b94155adbed32f8b18142ff0d7de4eeef2b04adf26f2456b46775c6c20b37602df7da179e2332feba8329bbb8d727a138b4ba7a5",
            "03215eda2ef1e953d89383a382c11d3f2cad37a4ee59a91236a3e56dcf89f6ac81dd4159989c317bd649d9cbc617f73fe10033bd288c60977481a09b343d3f676070e67da757b86de27bfca74392bac2996f7822a7d8f71a489ec6180390",
            "089ea80a8fcd6526413ec6c9a339115f111d78ef21d456660aa85f790910ffa2dc58d6a5b93705caef1091474938bd312427021ad1eeafbd19e0d916ddb111fabd8dcab5ad6a6ec3a9c6973809580cb2c164e26686b5b98cfb017a337968",
            "c7daaa14ae5152a067277b1b3902677d979f8e39cc2aafb3bc06fcf69160a853e6869dcc09a11b5009f91e6b89e5b927ab1527a735660faa6012b420dd926d940d742be6a64fb01cdc0cff9faa323f02ba41436871a0eab851e7f5782d10",
            "fbefde2a7e9ae9dc1e5c2c48f74f6c824ce9ef3c89f68800d44587bedc4ab417cfb3e7447d90e1e417e6e05d30e87239d3a5d1d45993d4461e60a0192831640aa32dedde185a371ded2ae15f8a93dba8809482ce49225daadfbb0fec629e",
            "23880789bdf9ed73be57fa84d555134630e8d0f7df48349f29869a477c13ccca9cd555ac42ad7f568416c3d61959d0ed568b2b81c7771e9088ad7fd55fd4386bafbf5a528c30f107139249357368ffa980de2c76ddd9ce4191376be0e6b5",
            "170010067e2e75ebe2d2904aeb1f89d5dc98cd4a6f2faaa8be6d03354c990fd895a97feb54668473e9d942bb99e196d897e8f1b01625cf48a7b78d249bb4985c065aa8cd1402ed2ba1b6f908f63dcd84b66425df00000000000000000000",
        ];
        assert_eq!(fragments.len(), expected.len());
        for (fragment, e) in fragments.iter().zip(expected) {
            assert_eq!(hex(fragment), e);
        }
        let mut rejoined: Vec<u8> = fragments.into_iter().flatten().collect();
        rejoined.truncate(message.len());
        assert_eq!(rejoined, message);
    }

    /// Invariant: The fragments each part mixes are those BCR-2020-005's seeded choice gives.
    /// Regression: The mix seed is hashed in another byte order, so other wallets' parts are mixed from other fragments.
    /// Owner: domain
    #[test]
    fn the_chosen_fragments_match_the_specification() {
        let message = make_message("Wolf", 1024);
        let checksum = crc32(&message);
        let expected = [
            alloc::vec![0],
            alloc::vec![1],
            alloc::vec![2],
            alloc::vec![3],
            alloc::vec![4],
            alloc::vec![5],
            alloc::vec![6],
            alloc::vec![7],
            alloc::vec![8],
            alloc::vec![9],
            alloc::vec![10],
            alloc::vec![9],
            alloc::vec![2, 5, 6, 8, 9, 10],
            alloc::vec![8],
            alloc::vec![1, 5],
            alloc::vec![1],
            alloc::vec![0, 2, 4, 5, 8, 10],
            alloc::vec![5],
            alloc::vec![2],
            alloc::vec![2],
            alloc::vec![0, 1, 3, 4, 5, 7, 9, 10],
            alloc::vec![0, 1, 2, 3, 5, 6, 8, 9, 10],
            alloc::vec![0, 2, 4, 5, 7, 8, 9, 10],
            alloc::vec![3, 5],
            alloc::vec![4],
            alloc::vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
            alloc::vec![0, 1, 3, 4, 5, 6, 7, 9, 10],
            alloc::vec![6],
            alloc::vec![5, 6],
            alloc::vec![7],
        ];
        for (sequence, e) in (1..=expected.len()).zip(expected) {
            let mut indexes = choose_fragments(sequence, 11, checksum);
            indexes.sort_unstable();
            assert_eq!(indexes, e);
        }
    }

    /// Invariant: The parts an encoder emits are BCR-2020-005's for the same message.
    /// Regression: The encoder's part sequence drifts from the specification's.
    /// Owner: domain
    #[test]
    fn the_emitted_parts_match_the_specification() {
        let message = make_message("Wolf", 256);
        let mut encoder = Encoder::new(&message, 30).unwrap();
        let expected = [
            "916ec65cf77cadf55cd7f9cda1a1030026ddd42e905b77adc36e4f2d3c",
            "cba44f7f04f2de44f42d84c374a0e149136f25b01852545961d55f7f7a",
            "8cde6d0e2ec43f3b2dcb644a2209e8c9e34af5c4747984a5e873c9cf5f",
            "965e25ee29039fdf8ca74f1c769fc07eb7ebaec46e0695aea6cbd60b3e",
            "c4bbff1b9ffe8a9e7240129377b9d3711ed38d412fbb4442256f1e6f59",
            "5e0fc57fed451fb0a0101fb76b1fb1e1b88cfdfdaa946294a47de8fff1",
            "73f021c0e6f65b05c0a494e50791270a0050a73ae69b6725505a2ec8a5",
            "791457c9876dd34aadd192a53aa0dc66b556c0c215c7ceb8248b717c22",
            "951e65305b56a3706e3e86eb01c803bbf915d80edcd64d4d0000000000",
            "330f0f33a05eead4f331df229871bee733b50de71afd2e5a79f196de09",
            "3b205ce5e52d8c24a52cffa34c564fa1af3fdffcd349dc4258ee4ee828",
            "dd7bf725ea6c16d531b5f03254783803048ca08b87148daacd1cd7a006",
            "760be7ad1c6187902bbc04f539b9ee5eb8ea6833222edea36031306c01",
            "5bf4031217d2c3254b088fa7553778b5003632f46e21db129416f65b55",
            "73f021c0e6f65b05c0a494e50791270a0050a73ae69b6725505a2ec8a5",
            "b8546ebfe2048541348910267331c643133f828afec9337c318f71b7df",
            "23dedeea74e3a0fb052befabefa13e2f80e4315c9dceed4c8630612e64",
            "d01a8daee769ce34b6b35d3ca0005302724abddae405bdb419c0a6b208",
            "3171c5dc365766eff25ae47c6f10e7de48cfb8474e050e5fe997a6dc24",
            "e055c2433562184fa71b4be94f262e200f01c6f74c284b0dc6fae6673f",
        ];
        assert_eq!(encoder.fragment_count(), 9);
        for (sequence, e) in expected.into_iter().enumerate() {
            assert_eq!(encoder.current_sequence(), sequence);
            let part = encoder.next_part();
            assert_eq!(part.sequence, sequence + 1);
            assert_eq!(part.sequence_count, 9);
            assert_eq!(part.message_length, 256);
            assert_eq!(part.checksum, 23_570_951);
            assert_eq!(hex(&part.data), e);
        }
    }

    /// Invariant: A part's CBOR is written as BCR-2020-005 writes it.
    /// Regression: A field of the part's CBOR array is written in another order or form.
    /// Owner: domain
    #[test]
    fn the_part_cbor_matches_the_specification() {
        let message = make_message("Wolf", 256);
        let mut encoder = Encoder::new(&message, 30).unwrap();
        let expected = [
            "8501091901001a0167aa07581d916ec65cf77cadf55cd7f9cda1a1030026ddd42e905b77adc36e4f2d3c",
            "8502091901001a0167aa07581dcba44f7f04f2de44f42d84c374a0e149136f25b01852545961d55f7f7a",
            "8503091901001a0167aa07581d8cde6d0e2ec43f3b2dcb644a2209e8c9e34af5c4747984a5e873c9cf5f",
            "8504091901001a0167aa07581d965e25ee29039fdf8ca74f1c769fc07eb7ebaec46e0695aea6cbd60b3e",
            "8505091901001a0167aa07581dc4bbff1b9ffe8a9e7240129377b9d3711ed38d412fbb4442256f1e6f59",
            "8506091901001a0167aa07581d5e0fc57fed451fb0a0101fb76b1fb1e1b88cfdfdaa946294a47de8fff1",
            "8507091901001a0167aa07581d73f021c0e6f65b05c0a494e50791270a0050a73ae69b6725505a2ec8a5",
            "8508091901001a0167aa07581d791457c9876dd34aadd192a53aa0dc66b556c0c215c7ceb8248b717c22",
            "8509091901001a0167aa07581d951e65305b56a3706e3e86eb01c803bbf915d80edcd64d4d0000000000",
            "850a091901001a0167aa07581d330f0f33a05eead4f331df229871bee733b50de71afd2e5a79f196de09",
        ];
        for e in expected {
            assert_eq!(hex(&encoder.next_part().cbor()), e);
        }
    }

    /// Invariant: A part read back from its own CBOR is the same part, in every unsigned width, and a part that is not an array of five items of their types is refused.
    /// Regression: The part reader accepts a CBOR array with a missing, extra, oversized or trailing item.
    /// Owner: domain
    #[test]
    fn a_part_survives_cbor() {
        let part = Part {
            sequence: 12,
            sequence_count: 8,
            message_length: 100,
            checksum: 0x1234_5678,
            data: alloc::vec![1, 5, 3, 3, 5].into(),
        };
        let cbor = part.cbor();
        assert_eq!(Part::from_cbor(&cbor).unwrap(), part);

        // The five items in every unsigned width a coordinator may use.
        Part::from_cbor(&[0x85, 0x1, 0x2, 0x3, 0x4, 0x41, 0x5]).unwrap();
        Part::from_cbor(&[
            0x85, 0x19, 0x1, 0x2, 0x19, 0x3, 0x4, 0x19, 0x5, 0x6, 0x19, 0x7, 0x8, 0x41, 0x5,
        ])
        .unwrap();
        Part::from_cbor(&[
            0x85, 0x1a, 0x1, 0x2, 0x3, 0x4, 0x1a, 0x5, 0x6, 0x7, 0x8, 0x1a, 0x9, 0x10, 0x11, 0x12,
            0x1a, 0x13, 0x14, 0x15, 0x16, 0x41, 0x5,
        ])
        .unwrap();

        // Not an array of five, an item of the wrong type, a value too
        // large for the field, a truncation, or trailing bytes.
        for bad in [
            &[0x18][..],
            &[0x1][..],
            &[0x84, 0x1, 0x2, 0x3, 0x4][..],
            &[0x86, 0x1, 0x2, 0x3, 0x4, 0x5, 0x6][..],
            &[0x85, 0x41, 0x2, 0x3, 0x4, 0x41, 0x5][..],
            &[0x85, 0x1, 0x2, 0x3, 0x4, 0x5][..],
            &[0x85, 0x1b, 0, 0, 0, 1, 0, 0, 0, 0, 0x2, 0x3, 0x4, 0x41, 0x5][..],
            &[0x85, 0x1, 0x2, 0x3, 0x4, 0x41][..],
            &[0x85, 0x1, 0x2, 0x3, 0x4, 0x41, 0x5, 0x00][..],
        ] {
            assert_eq!(Part::from_cbor(bad), Err(Fault::Cbor));
        }
    }

    /// Invariant: A part of another message is refused by a decoder assembling one.
    /// Regression: A decoder takes a part whatever its message length, count or checksum.
    /// Owner: domain
    #[test]
    fn a_part_of_another_message_is_refused() {
        let message = make_message("Wolf", 1000);
        let mut encoder = Encoder::new(&message, 10).unwrap();
        let mut decoder = Decoder::default();
        let part = encoder.next_part();
        assert_eq!(
            *part.data,
            alloc::vec![0x91, 0x6e, 0xc6, 0x5c, 0xf7, 0x7c, 0xad, 0xf5, 0x5c, 0xd7]
        );
        assert!(decoder.receive(part.clone()).unwrap());
        assert!(!decoder.receive(part).unwrap(), "the same indexes again");

        let mut other = encoder.next_part();
        other.checksum += 1;
        assert_eq!(decoder.receive(other), Err(Fault::InconsistentPart));

        while !decoder.complete() {
            let part = encoder.next_part();
            decoder.receive(part).unwrap();
        }
        assert!(!decoder.receive(encoder.next_part()).unwrap());
        assert_eq!(decoder.message().unwrap().as_deref(), Some(&message));
    }

    /// Invariant: A stream that never resolves stops within its bound, and an honest stream read after it completes.
    /// Regression: An unresolved stream is held forever and parts per fragment are not bounded, so a hostile code keeps the scan busy (main f838f1561).
    /// Owner: domain
    #[test]
    fn a_stream_that_never_resolves_stops_and_an_honest_one_reads_after_it() {
        // Mixes of two fragments reduce nothing against each other, so a
        // stream of them never resolves a fragment.
        let mut decoder = Decoder::default();
        let mut sequence = 0;
        let mut taken = 0;
        let mut stopped = false;
        while sequence < 1_000_000 {
            sequence += 1;
            let part = Part {
                sequence,
                sequence_count: 200,
                message_length: 1000,
                checksum: 0x1234_5678,
                data: alloc::vec![7; 5].into(),
            };
            if part.indexes().len() != 2 {
                continue;
            }
            match decoder.receive(part) {
                Ok(true) => taken += 1,
                Ok(false) => {}
                Err(fault) => {
                    assert_eq!(fault, Fault::TooManyParts);
                    stopped = true;
                    break;
                }
            }
        }
        assert!(stopped, "{taken} distinct parts were all kept");
        assert!(taken <= 4 * 200 + 64, "{taken}");
        assert_eq!(decoder.resolved_fragment_count(), None, "it starts over");

        let message = make_message("Wolf", 1000);
        let mut encoder = Encoder::new(&message, 100).unwrap();
        while !decoder.complete() {
            decoder.receive(encoder.next_part()).unwrap();
        }
        assert_eq!(decoder.message().unwrap().as_deref(), Some(&message));
    }

    /// Invariant: A UR part with no fragments, no message length, no data or sequence zero is refused.
    /// Regression: An empty part is taken as a fragment of length zero.
    /// Owner: domain
    #[test]
    fn a_part_that_carries_nothing_is_refused() {
        let mut decoder = Decoder::default();
        let full = Part {
            sequence: 12,
            sequence_count: 8,
            message_length: 100,
            checksum: 0x1234_5678,
            data: alloc::vec![1, 5, 3, 3, 5].into(),
        };
        let mut part = full.clone();
        part.sequence_count = 0;
        assert_eq!(decoder.receive(part), Err(Fault::EmptyPart));
        let mut part = full.clone();
        part.sequence = 0;
        assert_eq!(decoder.receive(part), Err(Fault::InvalidSequence));
        let mut part = full.clone();
        part.message_length = 0;
        assert_eq!(decoder.receive(part), Err(Fault::EmptyPart));
        let mut part = full;
        part.data = Wiped::default();
        assert_eq!(decoder.receive(part), Err(Fault::EmptyPart));
    }

    /// Invariant: A completed message whose padding is not zero or whose checksum does not match is not returned.
    /// Regression: The joined fragments are returned without checking the padding or the checksum.
    /// Owner: domain
    #[test]
    fn a_message_that_does_not_check_out_is_not_returned() {
        // Padding that is not zero: the part claims one byte less than
        // the message it carries.
        let mut encoder = Encoder::new(b"Hello world", 20).unwrap();
        let mut part = encoder.next_part();
        part.message_length -= 1;
        let mut decoder = Decoder::default();
        decoder.receive(part).unwrap();
        assert_eq!(decoder.message(), Err(Fault::InvalidPadding));

        // A checksum that does not match the bytes.
        let mut decoder = Decoder::default();
        decoder
            .receive(Part {
                sequence: 1,
                sequence_count: 1,
                message_length: 3,
                checksum: 0,
                data: b"bad".to_vec().into(),
            })
            .unwrap();
        assert_eq!(decoder.message(), Err(Fault::MessageChecksum));
    }

    /// Invariant: An encoder is refused for an empty message or a zero fragment length.
    /// Regression: An empty message or zero fragment length makes an encoder that divides by zero.
    /// Owner: domain
    #[test]
    fn an_encoder_needs_a_message_and_a_fragment_length() {
        assert!(matches!(
            Encoder::new(b"foo", 0),
            Err(Fault::InvalidFragmentLen)
        ));
        assert!(matches!(Encoder::new(b"", 1), Err(Fault::EmptyMessage)));
    }
}
