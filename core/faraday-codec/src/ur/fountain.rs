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
use faraday_crypto::{Wipe, crc32};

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
#[derive(Wipe)]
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
    /// It takes seconds: the stream must be large enough that a reduction against every held
    /// mix would cost past the real budget, and a smaller one would pass with the fault in place.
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
    /// It takes seconds: the budget was measured on a message of this size, and a smaller stream
    /// would pass under a budget set too low for it.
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
}
