//! SLIP-39 against the vectors Trezor publishes with
//! `python-shamir-mnemonic`, and against itself.
//!
//! `tools/vectors/slip39/vectors.json` holds 45 cases: a description, the
//! mnemonics, the master secret in hex (empty when the case must be
//! refused) and the BIP-32 root key the master secret gives, which is
//! rust-bitcoin's derivation and is not read here. The passphrase
//! throughout is `TREZOR`.

use crate::common::{hex, unhex};
use faraday_bip::slip39::{self, Ems, GroupSpec, Share, recover};
use faraday_crypto::sha256;
use faraday_crypto::work::Compute;
use serde_json::Value;

const VECTORS: &str = include_str!("../../../../tools/vectors/slip39/vectors.json");
const PASSPHRASE: &[u8] = b"TREZOR";

struct Vector {
    description: String,
    mnemonics: Vec<String>,
    master_secret: String,
}

fn vectors() -> Vec<Vector> {
    let parsed: Value = serde_json::from_str(VECTORS).unwrap();
    parsed
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            let case = case.as_array().unwrap();
            Vector {
                description: case[0].as_str().unwrap().to_string(),
                mnemonics: case[1]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|m| m.as_str().unwrap().to_string())
                    .collect(),
                master_secret: case[2].as_str().unwrap().to_string(),
            }
        })
        .collect()
}

/// The master secret behind a case's mnemonics, or the refusal.
fn combine(mnemonics: &[String]) -> Result<Vec<u8>, slip39::Error> {
    let c = Compute::unchecked();
    let mut shares = Vec::new();
    for m in mnemonics {
        shares.push(Share::parse(m)?);
    }
    let secret = recover(&c, &shares, PASSPHRASE)?;
    Ok(secret.expose().as_bytes().to_vec())
}

/// Invariant: Each of Trezor's published SLIP-39 sets recovers its master secret under its passphrase, or is refused where the vector says so.
/// Regression: A set check, the interpolation, the digest or the Feistel decryption is changed.
/// Owner: domain
#[test]
fn every_published_vector_recovers_or_is_refused() {
    let mut recovered = 0;
    let mut refused = 0;
    for v in vectors() {
        match (combine(&v.mnemonics), v.master_secret.is_empty()) {
            (Ok(secret), false) => {
                assert_eq!(hex(&secret), v.master_secret, "{}", v.description);
                recovered += 1;
            }
            (Ok(_), true) => panic!("{}: accepted, should be refused", v.description),
            (Err(_), true) => refused += 1,
            (Err(e), false) => panic!("{}: refused with {e:?}", v.description),
        }
    }
    assert_eq!((recovered, refused), (15, 30));
}

/// Invariant: A share with any one word changed is refused.
/// Regression: The RS1024 checksum is computed over fewer words than the share has.
/// Owner: domain
#[test]
fn changing_one_word_of_a_share_is_refused() {
    let v = &vectors()[0];
    let share = Share::parse(&v.mnemonics[0]).unwrap();
    for position in 0..share.word_count() {
        let mut indices = share.indices().to_vec();
        indices[position] = (indices[position] + 1) % 1024;
        assert!(
            Share::from_indices(&indices).is_err(),
            "word {position} could be changed unnoticed"
        );
    }
}

/// A fixed stream, so that a split is reproducible and every subset of
/// its shares can be tried.
struct Stream(u8);

impl Stream {
    fn fill(&mut self, out: &mut [u8]) {
        for b in out {
            *b = self.0;
            self.0 = self.0.wrapping_add(37).wrapping_mul(3);
        }
    }
}

/// Invariant: `random_len` is exactly the number of random bytes a split draws, for every shape.
/// Regression: `split` draws for a group of threshold 1, or for the digest share, differently from what `random_len` counts, so a caller runs short or leaves bytes unused.
/// Owner: domain
///
/// `random_len` is what a split asks for: a caller that takes exactly
/// that many fresh bytes beforehand never runs short and leaves none.
#[test]
fn a_split_asks_for_random_len_bytes() {
    let c = Compute::unchecked();
    let g = |threshold, count| GroupSpec { threshold, count };
    let shapes: [(u8, Vec<GroupSpec>); 5] = [
        (1, vec![g(1, 1)]),
        (1, vec![g(2, 3)]),
        (1, vec![g(16, 16)]),
        (2, vec![g(1, 1), g(3, 5)]),
        (3, vec![g(2, 2), g(1, 1), g(4, 7), g(2, 3)]),
    ];
    for secret_len in [16usize, 32] {
        let secret = vec![0x5a; secret_len];
        for (group_threshold, groups) in &shapes {
            let mut asked = 0usize;
            let mut out: Vec<Share> = (0..64).map(|_| Share::default()).collect();
            slip39::split(
                &c,
                &secret,
                b"",
                1,
                true,
                0,
                *group_threshold,
                groups,
                &mut |buf| asked += buf.len(),
                &mut out,
            )
            .unwrap();
            assert_eq!(
                asked,
                slip39::random_len(secret_len, *group_threshold, groups)
            );
        }
    }
}

/// The groups of the cross-check's seed 17af375c…: sixteen groups, all
/// sixteen needed, two of them of sixteen members.
const SIXTEEN_GROUPS: [(u8, u8); 16] = [
    (11, 12),
    (14, 16),
    (2, 2),
    (2, 3),
    (2, 2),
    (5, 5),
    (2, 2),
    (2, 3),
    (3, 3),
    (2, 3),
    (2, 3),
    (3, 3),
    (5, 5),
    (2, 2),
    (3, 5),
    (9, 16),
];

/// Splits SLIP-39's largest master secret under the cross-check's case
/// (identifier 27924, extendable, exponent 0, no passphrase) with
/// `Stream(7)`. The shares, one per line, their SHA-256 and the random
/// bytes drawn; or the refusal.
fn split_at_the_limits(
    group_threshold: u8,
    groups: &[(u8, u8)],
) -> Result<(Vec<Share>, String, usize), slip39::Error> {
    let c = Compute::unchecked();
    let secret = unhex("b75d4d788d991ba911003a0379cf58d753171db734d8bca9b99c8a3eb2386bcc");
    let groups: Vec<GroupSpec> = groups
        .iter()
        .map(|&(threshold, count)| GroupSpec { threshold, count })
        .collect();
    let mut stream = Stream(7);
    let mut used = 0;
    let mut out: Vec<Share> = (0..300).map(|_| Share::default()).collect();
    let n = slip39::split(
        &c,
        &secret,
        b"",
        27924,
        true,
        0,
        group_threshold,
        &groups,
        &mut |buf| {
            used += buf.len();
            stream.fill(buf)
        },
        &mut out,
    )?;
    out.truncate(n);
    let lines = out
        .iter()
        .map(|s| {
            s.indices()
                .iter()
                .map(|&i| slip39::word(i))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let digest = hex(&sha256(lines.as_bytes()));
    // Every group's threshold of members, from the first `group_threshold`
    // groups, gives the secret back.
    let mut chosen = Vec::new();
    let mut at = 0;
    for (gi, g) in groups.iter().enumerate() {
        if gi < group_threshold as usize {
            chosen.extend(
                out[at..at + g.threshold as usize]
                    .iter()
                    .map(Share::duplicate),
            );
        }
        at += g.count as usize;
    }
    let got = recover(&c, &chosen, b"").unwrap();
    assert_eq!(got.expose().as_bytes(), &secret[..]);
    Ok((out, digest, used))
}

/// Invariant: At SLIP-39's limits the shares are python-shamir-mnemonic's word for word, and one past any limit is refused.
/// Regression: A limit moves, or the order in which `split_secret` draws its random bytes changes.
/// Owner: domain
///
/// SLIP-39's limits are 16 groups, all 16 needed, and 16 members a group.
/// At and below them the shares are python-shamir-mnemonic's, word for
/// word, from the same random bytes (`tools/reference/slip39`, the lines'
/// SHA-256); one past any of them is refused, as the reference refuses it.
#[test]
fn a_split_at_slip39s_limits_matches_the_reference() {
    // The group threshold, the groups, how many shares, the random bytes
    // drawn and the SHA-256 of the reference's shares.
    type Case<'a> = (u8, &'a [(u8, u8)], usize, usize, &'a str);
    let cases: [Case; 4] = [
        (
            16,
            &SIXTEEN_GROUPS,
            85,
            2108,
            "f831ee4fbe5b7df0277ea98e0e8c783eeb5fd2964bf5e281467d2b2399430eb8",
        ),
        (
            15,
            &SIXTEEN_GROUPS[..15],
            69,
            1824,
            "7a8af73b4eb318db469bd85c1dca2d0aa9ce4307cc5d36786927ae1ff99521d1",
        ),
        (
            15,
            &SIXTEEN_GROUPS,
            85,
            2076,
            "720037fa15dc02610b69172f33a9b32ed1bcc146acc220a762d74f5628cdcfb4",
        ),
        (
            2,
            &[(16, 16), (15, 16)],
            32,
            948,
            "f90a6ad7753c90557ec31990081aa5ec2414493c5d745384a409731faec2efab",
        ),
    ];
    for (gt, groups, count, drawn, want) in cases {
        let (shares, digest, used) = split_at_the_limits(gt, groups).unwrap();
        assert_eq!(shares.len(), count, "{gt} of {} groups", groups.len());
        assert_eq!(used, drawn, "{gt} of {} groups", groups.len());
        assert_eq!(digest, want, "{gt} of {} groups", groups.len());
    }

    let mut seventeen = SIXTEEN_GROUPS.to_vec();
    seventeen.push((2, 2));
    for (gt, groups) in [
        (16, seventeen),
        (17, SIXTEEN_GROUPS.to_vec()),
        (2, vec![(2, 17), (2, 2)]),
        (2, vec![(17, 16), (2, 2)]),
    ] {
        assert_eq!(
            split_at_the_limits(gt, &groups).err(),
            Some(slip39::Error::InvalidParameters),
            "{gt} of {groups:?}"
        );
    }
}

/// RS1024 as SLIP-39 states it, written here from the specification so
/// that a share can carry any iteration exponent the field holds.
fn rs1024_checksum(extendable: bool, data: &[u16]) -> [u16; 3] {
    const GEN: [u32; 10] = [
        0x00E0_E040,
        0x01C1_C080,
        0x0383_8100,
        0x0707_0200,
        0x0E0E_0009,
        0x1C0C_2412,
        0x3808_6C24,
        0x3090_FC48,
        0x21B1_F890,
        0x03F3_F120,
    ];
    let customization: &[u8] = if extendable {
        b"shamir_extendable"
    } else {
        b"shamir"
    };
    let values = customization
        .iter()
        .map(|&b| u32::from(b))
        .chain(data.iter().map(|&w| u32::from(w)))
        .chain([0, 0, 0]);
    let mut chk: u32 = 1;
    for v in values {
        let b = chk >> 20;
        chk = ((chk & 0x000F_FFFF) << 10) ^ v;
        for (i, g) in GEN.iter().enumerate() {
            if (b >> i) & 1 != 0 {
                chk ^= g;
            }
        }
    }
    chk ^= 1;
    [
        ((chk >> 20) & 1023) as u16,
        ((chk >> 10) & 1023) as u16,
        (chk & 1023) as u16,
    ]
}

/// `share` with its iteration exponent set to `exponent` and its
/// checksum written again: a well-formed share asking for that many
/// rounds.
fn with_exponent(share: &Share, exponent: u8) -> Share {
    let mut words = share.indices().to_vec();
    // The exponent is the low four bits of the second word.
    words[1] = (words[1] & !0xF) | u16::from(exponent);
    let n = words.len();
    let sum = rs1024_checksum(share.is_extendable(), &words[..n - 3]);
    words[n - 3..].copy_from_slice(&sum);
    Share::from_indices(&words).unwrap()
}

/// A one-of-one set at `exponent`, written by `split`.
fn single_share(secret: &[u8], exponent: u8) -> Result<Share, slip39::Error> {
    let c = Compute::unchecked();
    let mut stream = Stream(11);
    let mut out = vec![Share::default()];
    slip39::split(
        &c,
        secret,
        PASSPHRASE,
        0x0321,
        true,
        exponent,
        1,
        &[GroupSpec {
            threshold: 1,
            count: 1,
        }],
        &mut |buf| stream.fill(buf),
        &mut out,
    )?;
    Ok(out.remove(0))
}

/// Invariant: A set at the highest iteration exponent read opens.
/// Regression: The exponent check becomes `>=`, refusing the highest exponent the device should read.
/// Owner: domain
#[test]
fn a_set_at_the_highest_iteration_exponent_read_opens() {
    let c = Compute::unchecked();
    let secret = unhex("bb54aac4b89dc868ba37d9cc21b2cece");
    let e = slip39::MAX_READ_ITERATION_EXPONENT;
    let share = single_share(&secret, e).unwrap();
    assert_eq!(share.iteration_exponent(), e);
    let got = recover(&c, &[share], PASSPHRASE).unwrap();
    assert_eq!(got.expose().as_bytes(), &secret[..]);
}

/// Invariant: A bare decryption at an exponent above the highest read is refused, naming the exponent, before any round runs.
/// Regression: `feistel_call`'s own exponent check is dropped, so `decrypt` runs up to 327 million rounds.
/// Owner: domain
#[test]
fn nothing_is_computed_above_the_highest_iteration_exponent_read() {
    let secret = unhex("bb54aac4b89dc868ba37d9cc21b2cece");
    let exponent = slip39::MAX_READ_ITERATION_EXPONENT + 1;
    let c = Compute::unchecked();
    assert_eq!(
        slip39::decrypt(&c, &secret, PASSPHRASE, 1, true, exponent).err(),
        Some(slip39::Error::IterationExponentTooHigh { exponent })
    );
}

/// Invariant: The embedded SLIP-39 wordlist is the published file, by its SHA-256.
/// Regression: A word of the generated list is edited, which the vectors catch only where they use that word.
/// Owner: domain
#[test]
fn the_embedded_wordlist_is_the_published_file() {
    let mut rebuilt = String::new();
    for i in 0..1024u16 {
        rebuilt.push_str(slip39::word(i));
        rebuilt.push('\n');
    }
    assert_eq!(hex(&sha256(rebuilt.as_bytes())), slip39::wordlist_sha256());
}

/// Invariant: Every SLIP-39 word is found at its index, whole and by its first four letters.
/// Regression: `index_of` compares other letters than the first four, or keeps the last entry that matches rather than the first.
/// Owner: domain
#[test]
fn a_word_is_found_by_its_first_four_letters() {
    for i in 0..1024u16 {
        let w = slip39::word(i);
        assert_eq!(slip39::index_of(w), Some(i));
        assert_eq!(slip39::index_of(&w[..4]), Some(i));
    }
}

/// Invariant: A typed word is found only as a listed word or a prefix of one at least four letters long: a different rest, a short text that is no whole word and a text over eight letters are not found.
/// Regression: `index_of`'s second scan, which checks the letters after the fourth, or its length test is dropped, so a misspelt word reads as a listed one.
/// Owner: domain
#[test]
fn a_typed_word_is_found_only_as_a_listed_word_or_its_prefix() {
    let academic = slip39::index_of("academic").expect("a listed word");
    assert_eq!(slip39::index_of("academ"), Some(academic));
    assert_eq!(slip39::index_of("academix"), None);
    assert_eq!(slip39::index_of("academics"), None);
    assert_eq!(slip39::index_of("aca"), None);
}

// --- a set's EMS, a new set and a member at an index -----------------------

/// The encrypted master secret behind a case's mnemonics, or the refusal.
fn ems_of(mnemonics: &[String]) -> Result<Ems, slip39::Error> {
    let mut shares = Vec::new();
    for m in mnemonics {
        shares.push(Share::parse(m)?);
    }
    slip39::recover_ems(&shares)
}

/// `ems` split into a new set by a stream from `seed`, under these groups.
fn split_ems_to_shares(
    ems: &Ems,
    seed: u8,
    group_threshold: u8,
    groups: &[GroupSpec],
) -> Vec<Share> {
    let mut stream = Stream(seed);
    let mut out: Vec<Share> = (0..64).map(|_| Share::default()).collect();
    let n = slip39::split_ems(
        ems,
        group_threshold,
        groups,
        &mut |buf| stream.fill(buf),
        &mut out,
    )
    .unwrap();
    out.truncate(n);
    out
}

/// The shapes a set is rotated into, and a quorum of each: 1 of 1, 3 of
/// 5, and two of three groups.
fn rotations() -> [(u8, Vec<GroupSpec>, Vec<usize>); 3] {
    let g = |threshold, count| GroupSpec { threshold, count };
    [
        (1, vec![g(1, 1)], vec![0]),
        (1, vec![g(3, 5)], vec![4, 1, 2]),
        (2, vec![g(1, 1), g(2, 3), g(3, 5)], vec![2, 3, 5, 8, 6]),
    ]
}

/// Invariant: A published set's EMS split again into each shape recovers, under the same passphrase, the vector's master secret.
/// Regression: `split_ems` splits the ciphertext under other group or member parameters than `recover_ems` reads back.
/// Owner: domain
///
/// Rotating a set keeps the wallet: the EMS of a published set, split
/// again into each shape, recovers under the same passphrase to the
/// same master secret.
#[test]
fn a_rotated_set_opens_the_same_wallet() {
    let c = Compute::unchecked();
    let mut rotated = 0;
    for v in vectors().iter().filter(|v| !v.master_secret.is_empty()) {
        let ems = ems_of(&v.mnemonics).unwrap();
        for (seed, (group_threshold, groups, quorum)) in rotations().into_iter().enumerate() {
            let shares = split_ems_to_shares(&ems, seed as u8 + 3, group_threshold, &groups);
            let chosen: Vec<Share> = quorum.iter().map(|&i| shares[i].duplicate()).collect();
            let secret = recover(&c, &chosen, PASSPHRASE).unwrap();
            assert_eq!(
                hex(secret.expose().as_bytes()),
                v.master_secret,
                "{}",
                v.description
            );
            rotated += 1;
        }
    }
    assert_eq!(rotated, 45);
}

/// Invariant: Only an extendable set takes a new identifier, and under it opens the same wallet.
/// Regression: `with_identifier` stops refusing a set whose identifier is in the encryption's salt, so the new set opens another wallet.
/// Owner: domain
///
/// An extendable set rotated under a new identifier opens the same
/// wallet; a set without the flag is refused a new identifier, since its
/// identifier is in the encryption, and one built by hand under another
/// identifier would open another wallet.
#[test]
fn only_an_extendable_set_takes_a_new_identifier() {
    let c = Compute::unchecked();
    let mut extendable = 0;
    let mut clear = 0;
    for v in vectors().iter().filter(|v| !v.master_secret.is_empty()) {
        let ems = ems_of(&v.mnemonics).unwrap();
        let new_id = ems.identifier() ^ 0x0101;
        if !ems.is_extendable() {
            clear += 1;
            assert_eq!(
                ems.with_identifier(new_id).err(),
                Some(slip39::Error::NotExtendable),
                "{}",
                v.description
            );
            continue;
        }
        extendable += 1;
        let other = ems.with_identifier(new_id).unwrap();
        let groups = [GroupSpec {
            threshold: 2,
            count: 3,
        }];
        let shares = split_ems_to_shares(&other, 5, 1, &groups);
        assert!(shares.iter().all(|s| s.identifier() == new_id));
        let secret = recover(&c, &shares[1..], PASSPHRASE).unwrap();
        assert_eq!(
            hex(secret.expose().as_bytes()),
            v.master_secret,
            "{}",
            v.description
        );
    }
    assert!(extendable > 0 && clear > 0);
}

/// The shares of `secret` from a stream of its own, under identifier
/// 0x1234.
fn split_from(seed: u8, secret: &[u8], group_threshold: u8, groups: &[GroupSpec]) -> Vec<Share> {
    let c = Compute::unchecked();
    let mut stream = Stream(seed);
    let mut out: Vec<Share> = (0..64).map(|_| Share::default()).collect();
    let n = slip39::split(
        &c,
        secret,
        PASSPHRASE,
        0x1234,
        false,
        0,
        group_threshold,
        groups,
        &mut |buf| stream.fill(buf),
        &mut out,
    )
    .unwrap();
    out.truncate(n);
    out
}

const THREE_OF_FIVE: [GroupSpec; 1] = [GroupSpec {
    threshold: 3,
    count: 5,
}];

/// Invariant: A lost share made again from any quorum of the others is the lost share, word for word.
/// Regression: `derive_member`'s interpolation or the header it writes changes.
/// Owner: domain
///
/// A lost share made again from any quorum of the others is the lost
/// share, word for word.
#[test]
fn a_replaced_share_is_the_lost_one_word_for_word() {
    let secret = unhex("bb54aac4b89dc868ba37d9cc21b2cece");
    let shares = split_from(7, &secret, 1, &THREE_OF_FIVE);
    for lost in 0..5 {
        let others: Vec<Share> = (0..5)
            .filter(|&i| i != lost)
            .map(|i| shares[i].duplicate())
            .collect();
        for skip in 0..4 {
            let quorum: Vec<Share> = (0..4)
                .filter(|&i| i != skip)
                .map(|i| others[i].duplicate())
                .collect();
            let again = slip39::derive_member(&quorum, lost as u8).unwrap();
            assert_eq!(again.indices(), shares[lost].indices());
        }
    }
}

/// Invariant: A share added to a group other than the first keeps that group and recovers with another group's quorum.
/// Regression: `derive_member` writes the group fields of the first group, or of none.
/// Owner: domain
///
/// In a set of groups, a share added to one group recovers with
/// another group's quorum.
#[test]
fn a_share_added_to_a_group_recovers_with_the_other_groups() {
    let c = Compute::unchecked();
    let secret = unhex("bb54aac4b89dc868ba37d9cc21b2cece");
    let groups = [
        GroupSpec {
            threshold: 2,
            count: 3,
        },
        GroupSpec {
            threshold: 3,
            count: 5,
        },
    ];
    let shares = split_from(11, &secret, 2, &groups);
    let added = slip39::derive_member(&shares[3..6], 12).unwrap();
    assert_eq!(added.group_index(), 1);
    let chosen = [
        shares[0].duplicate(),
        shares[2].duplicate(),
        added,
        shares[7].duplicate(),
        shares[5].duplicate(),
    ];
    let got = recover(&c, &chosen, PASSPHRASE).unwrap();
    assert_eq!(got.expose().as_bytes(), &secret[..]);
}

/// Invariant: A share is made only from exactly one quorum of distinct members whose digest holds.
/// Regression: `group_points` stops counting the members or finding one given twice, or the digest is not checked before a share is made.
/// Owner: domain
#[test]
fn a_share_is_not_made_from_a_wrong_quorum() {
    use slip39::Error as E;
    let secret = unhex("bb54aac4b89dc868ba37d9cc21b2cece");
    let shares = split_from(7, &secret, 1, &THREE_OF_FIVE);
    let derive = |chosen: &[usize], index: u8| {
        let given: Vec<Share> = chosen.iter().map(|&i| shares[i].duplicate()).collect();
        slip39::derive_member(&given, index).err()
    };
    let short = E::WrongMemberCount {
        group_index: 0,
        needed: 3,
        given: 2,
    };
    assert_eq!(derive(&[0, 1], 9), Some(short));
    let long = E::WrongMemberCount {
        group_index: 0,
        needed: 3,
        given: 4,
    };
    assert_eq!(derive(&[0, 1, 2, 3], 9), Some(long));
    assert_eq!(derive(&[0, 1, 1], 9), Some(E::DuplicateMemberIndex));

    // Shares of two sets under one identifier: the digest fails.
    let other = split_from(8, &secret, 1, &THREE_OF_FIVE);
    let mixed = [
        shares[0].duplicate(),
        shares[1].duplicate(),
        other[2].duplicate(),
    ];
    assert_eq!(slip39::derive_member(&mixed, 9).err(), Some(E::BadDigest));
}

/// Invariant: A new set of a shape SLIP-39 does not allow is refused, not written.
/// Regression: A term of `check_split` is dropped, so a set no SLIP-39 wallet reads back is written.
/// Owner: domain
///
/// A new set of a shape SLIP-39 does not allow is refused, not a panic.
#[test]
fn a_new_set_of_a_bad_shape_is_refused() {
    use slip39::Error as E;
    let ems = Ems::new(0x0123, true, 0, &[9u8; 16]).unwrap();
    let g = |threshold, count| GroupSpec { threshold, count };
    let split = |gt: u8, groups: &[GroupSpec], room: usize| {
        let mut stream = Stream(3);
        let mut out: Vec<Share> = (0..room).map(|_| Share::default()).collect();
        slip39::split_ems(&ems, gt, groups, &mut |buf| stream.fill(buf), &mut out).err()
    };
    assert!(split(1, &[g(2, 3)], 3).is_none());
    assert!(split(0, &[g(2, 3)], 3).is_some());
    assert!(split(1, &[g(4, 3)], 3).is_some());
    assert!(split(1, &[g(0, 3)], 3).is_some());
    assert!(split(2, &[g(2, 3)], 3).is_some());
    assert!(split(1, &[], 3).is_some());
    assert_eq!(split(1, &[g(2, 3)], 2), Some(E::OutputTooSmall));
    assert_eq!(split(1, &[g(2, 3)], 0), Some(E::OutputTooSmall));
    // A threshold of 1 over several members, and over several groups.
    assert!(split(1, &[g(1, 3)], 3).is_some());
    assert!(split(1, &[g(2, 3), g(1, 2)], 5).is_some());
    assert!(split(1, &[g(1, 1)], 1).is_none());
}

/// Invariant: A set above the highest iteration exponent read is refused, naming the exponent, by decryption, by a new split and by recovery of its EMS.
/// Regression: One of the exponent checks of `Ems::decrypt`, `check_split` or `check_one_set` is dropped, so a forged share makes the device run up to 327 million rounds.
/// Owner: domain
///
/// A set at an exponent above the highest read is refused by each of the
/// set functions, naming the exponent, and computes nothing.
#[test]
fn the_set_functions_refuse_an_exponent_above_the_highest_read() {
    use slip39::Error as E;
    let c = Compute::unchecked();
    let exponent = slip39::MAX_READ_ITERATION_EXPONENT + 1;
    let too_high = Some(E::IterationExponentTooHigh { exponent });
    let ems = Ems::new(0x0123, true, exponent, &[9u8; 16]).unwrap();
    assert_eq!(ems.decrypt(&c, PASSPHRASE).err(), too_high);
    let mut stream = Stream(3);
    let mut out = vec![Share::default()];
    let groups = [GroupSpec {
        threshold: 1,
        count: 1,
    }];
    assert_eq!(
        slip39::split_ems(&ems, 1, &groups, &mut |buf| stream.fill(buf), &mut out).err(),
        too_high
    );
    let secret = unhex("bb54aac4b89dc868ba37d9cc21b2cece");
    let shares = split_from(7, &secret, 1, &THREE_OF_FIVE);
    let forged: Vec<Share> = shares[..3]
        .iter()
        .map(|s| with_exponent(s, exponent))
        .collect();
    assert_eq!(slip39::recover_ems(&forged).err(), too_high);
}

// ---- the fixed 1 of 1 of a master secret (one_of_one) ----

fn words_of(share: &Share) -> String {
    (0..share.word_count())
        .map(|i| share.word(i))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Invariant: The fixed 1 of 1 of a 16- and a 32-byte seed is python-shamir-mnemonic's, word for word.
/// Regression: The identifier, flag, exponent or passphrase `one_of_one` uses is changed.
/// Owner: domain
///
/// A 16-byte and a 32-byte seed (byte i is 7i + 3, mod 256) through
/// python-shamir-mnemonic's `split_mnemonics` as the fixed 1 of 1: the
/// identifier the seed's master fingerprint gives (15837 and 8008),
/// extendable, one group of one, exponent 1, no passphrase; the words are
/// what the reference wrote (`tools/reference/slip39`, run once).
#[test]
fn a_one_of_one_matches_the_reference() {
    let c = Compute::unchecked();
    let cases = [
        (
            16usize,
            "justice typical academic academic devote spill nuclear laundry mental museum \
             empty legend fawn clothes laundry losing silent pipeline language space",
        ),
        (
            32,
            "duration email academic academic artwork aide modern reaction manual guilt \
             smell picture member wolf yield warmth violence railroad item arena anatomy \
             change antenna require short grownup smirk traveler critical brother havoc \
             acquire satisfy",
        ),
    ];
    for (len, words) in cases {
        let seed: Vec<u8> = (0..len).map(|i| (i * 7 + 3) as u8).collect();
        let share = slip39::one_of_one(&c, &seed).unwrap();
        assert_eq!(words_of(&share), words, "{len} bytes");
    }
}

/// Invariant: A share's fingerprint is the first four bytes of the tagged SHA-256 of its word indices, the value kept with sets already made.
/// Regression: The hash took the words another way, so every share written down before was told as another set's.
/// Owner: domain
#[test]
fn a_shares_fingerprint_is_the_tagged_hash_of_its_words() {
    // SLIP-39's first published vector; the value is Python's hashlib over the published list.
    let share = Share::parse(
        "duckling enlarge academic academic agency result length solution fridge kidney coal \
         piece deal husband erode duke ajar critical decision keyboard",
    )
    .unwrap();
    assert_eq!(share.fingerprint(), 0xccd5d58au32.to_be_bytes());
}
