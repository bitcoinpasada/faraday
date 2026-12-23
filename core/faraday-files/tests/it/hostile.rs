//! What a stick's maker or the disk process's pipe hands this crate, damaged
//! (`docs/spec/07-tests.md` §7.4): the answers and requests either side reads
//! and the frames they come in, a picture read for its codes, and the part
//! file and the original an interrupted vault write leaves.

use std::collections::BTreeMap;

use faraday_files::proto::{Request, Response, receive};
use faraday_files::{codes_in_png, finish_vault_writes, qr_in_png};
use faraday_test_support::sweep;

use crate::compute;
use crate::replace::Memory;

/// The fuzz target's committed corpus: frames, requests and answers.
const SEEDS: [&[u8]; 12] = [
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/frames.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/request-0.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/request-1.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/request-2.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/request-3.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/request-4.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/response-0.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/response-1.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/response-2.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/response-3.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/response-4.bin"),
    include_bytes!("../../../../fuzz/faraday/corpus/files_proto/response-5.bin"),
];

/// Invariant: No damaged request, answer or frame of the disk process's pipe makes its reader panic or hang, and whatever reads back is written again as the same value.
/// Regression: A length or count read from the pipe indexes past the frame's end, or a value is written in a form its reader takes for another.
/// Owner: domain
///
/// About two seconds in a debug build: a damaged length makes `receive` take, and wipe as it
/// drops, a buffer of up to a frame's limit.
#[test]
fn hostile_files_proto() {
    sweep("files_proto", &SEEDS, |data| {
        if let Ok(response) = Response::decode(data) {
            assert_eq!(Response::decode(&response.encode()), Ok(response));
        }
        if let Ok(request) = Request::decode(data) {
            assert_eq!(Request::decode(&request.encode()), Ok(request));
        }
        let mut stream = data;
        while let Ok(Some(_)) = receive(&mut stream) {}
    });
}

/// The fuzz target's committed corpus: an address and two seeds as QR codes.
const PICTURES: [&[u8]; 3] = [
    include_bytes!("../../../../fuzz/faraday/corpus/png_qr/address.png"),
    include_bytes!("../../../../fuzz/faraday/corpus/png_qr/compactseedqr.png"),
    include_bytes!("../../../../fuzz/faraday/corpus/png_qr/seedqr.png"),
];

/// The codes of a picture, by both ways it is read for them.
fn codes(bytes: &[u8]) -> Vec<Vec<u8>> {
    let c = compute();
    let mut found = qr_in_png(&c, bytes).map_or_else(|_| Vec::new(), |v| v.to_vec());
    if let Ok(read) = codes_in_png(&c, bytes) {
        found.extend(read.codes.iter().cloned());
    }
    found
}

/// `picture`, each pixel black or white, in the colour type and depth `color` and `depth` name.
fn drawn_as(picture: &[u8], color: png::ColorType, depth: png::BitDepth) -> Vec<u8> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(picture))
        .read_info()
        .expect("a seed is a PNG");
    let mut grey = vec![0; reader.output_buffer_size().expect("a small picture")];
    let info = reader.next_frame(&mut grey).expect("a seed's pixels");
    let mut rows = Vec::new();
    for row in grey.chunks_exact(info.width as usize) {
        if color == png::ColorType::Indexed {
            rows.extend(row.chunks(8).map(|eight| {
                eight
                    .iter()
                    .enumerate()
                    .fold(0u8, |byte, (i, &p)| byte | (u8::from(p > 127) << (7 - i)))
            }));
        } else {
            rows.extend(row.iter().flat_map(|&p| [p, p, p, 255]));
        }
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, info.width, info.height);
    encoder.set_color(color);
    encoder.set_depth(depth);
    if color == png::ColorType::Indexed {
        encoder.set_palette(vec![0, 0, 0, 255, 255, 255]);
    }
    let mut writer = encoder.write_header().expect("a header");
    writer.write_image_data(&rows).expect("the pixels");
    writer.finish().expect("the end");
    out
}

/// `bytes` with each whole chunk's checksum made right again.
fn resealed(bytes: &[u8]) -> Vec<u8> {
    let mut out = bytes.to_vec();
    let mut at = 8;
    while let Some(len) = out.get(at..at + 4) {
        let len = u32::from_be_bytes(len.try_into().expect("four bytes")) as usize;
        // A length damaged to near 4 GiB runs past a 32-bit address space.
        let end = at.saturating_add(8).saturating_add(len);
        let Some(crc) = out.get(at + 4..end).map(faraday_crypto::crc32) else {
            break;
        };
        let Some(field) = out.get_mut(end..end + 4) else {
            break;
        };
        field.copy_from_slice(&crc.to_be_bytes());
        at = end + 4;
    }
    out
}

/// Invariant: No damaged picture, its checksums left wrong or made right, makes the QR readers panic or hang, and a code read from one is the undamaged picture's.
/// Regression: A row's length is taken from the header without the pixels there are, or a code is read past what its error correction can mend.
/// Owner: domain
#[test]
fn hostile_png_qr() {
    let [address, compact, digits] = PICTURES;
    let rgba = drawn_as(compact, png::ColorType::Rgba, png::BitDepth::Eight);
    let palette = drawn_as(compact, png::ColorType::Indexed, png::BitDepth::One);
    // A wrong checksum ends most cases before a pixel is read.
    for seed in [address, digits, &rgba] {
        let known = codes(seed);
        assert_eq!(known.len(), 2, "each way reads the seed's one code");
        sweep("png_qr", &[seed], move |b| {
            for code in codes(b) {
                assert!(known.contains(&code), "another code: {code:?}");
            }
        });
    }
    // With each made right, the header, the packed pixels and the picture drawn of them are what is
    // damaged: the smallest picture alone, one form of it for each reader, to keep a push quick.
    for (seed, disk_process) in [(compact, true), (&palette[..], false)] {
        let known = codes(seed);
        assert_eq!(known.len(), 2, "each way reads the seed's one code");
        sweep("png_qr", &[seed], move |b| {
            let (c, picture) = (compute(), resealed(b));
            let read = if disk_process {
                qr_in_png(&c, &picture).ok()
            } else {
                codes_in_png(&c, &picture).ok().map(|read| read.codes)
            };
            for code in read.iter().flat_map(|codes| codes.iter()) {
                assert!(known.contains(code), "another code: {code:?}");
            }
        });
    }
}

/// A vault pykeepass wrote.
const VAULT: &[u8] = include_bytes!(
    "../../../../fuzz/faraday/corpus/vault_parts/pykeepass-chacha20-argon2id-plain.kdbx"
);
/// A part file whose block sizes run to the end of a 32-bit address space.
const NEAR_4_GIB: &[u8] =
    include_bytes!("../../../../fuzz/faraday/corpus/vault_parts/part-sizes-near-4-gib.bin");

/// pykeepass's vault with its one block cut to 64 bytes, its length said so: whole, and short.
fn short_vault() -> Vec<u8> {
    // The empty block that ends the stream is its last 36 bytes; the 2,997 bytes before it are the
    // one block's, after their length.
    let (rest, end) = VAULT.split_at(VAULT.len() - 36);
    let (head, body) = rest.split_at(rest.len() - 2997);
    let mut v = head[..head.len() - 4].to_vec();
    v.extend_from_slice(&64u32.to_le_bytes());
    v.extend_from_slice(&body[..64]);
    v.extend_from_slice(end);
    v
}

/// A stick with `files` and one of the person's own after a visit finished what was interrupted.
fn visited(files: &[(&str, &[u8])]) -> BTreeMap<String, Vec<u8>> {
    let mut stick = Memory::default();
    for (name, bytes) in files.iter().chain([&("notes.txt", &b"notes"[..])]) {
        stick.files.insert((*name).into(), bytes.to_vec());
    }
    finish_vault_writes(&mut stick);
    assert_eq!(
        stick.files.remove("notes.txt").as_deref(),
        Some(&b"notes"[..]),
        "the person's own file"
    );
    stick.files
}

/// Invariant: No damaged part file or original makes finishing an interrupted vault write panic or hang; whichever of the two is undamaged is still on the stick with its own bytes, and a part cut short, or with bytes after its end, never takes a vault's name.
/// Regression: A part file is taken for whole when its blocks do not end at the file's end, so it replaces the only good copy.
/// Owner: domain
#[test]
fn hostile_vault_parts() {
    let good = short_vault();
    // The names of a write-back of a `.kdbx` vault and of one under another name.
    let names = [
        ("v.kdbx", ".faraday-v.kdbx.part", "v.kdbx"),
        ("v", ".faraday-v.part", "v.kdbx"),
    ];
    for (_, part, takes) in names {
        let left = visited(&[(part, &good)]);
        assert_eq!(left.get(takes), Some(&good), "a whole part is the vault");
    }
    let twice = [&good[..], &good[..]].concat();
    sweep(
        "vault_parts",
        &[&good.clone(), &twice, NEAR_4_GIB],
        move |b| {
            for (original, part, takes) in names {
                // The part alone.
                let left = visited(&[(part, b)]);
                assert!(left.values().all(|kept| kept == b), "other bytes");
                if b != good && (good.starts_with(b) || b.starts_with(&good)) {
                    assert!(
                        !left.contains_key(takes),
                        "a part of a vault, or more than one"
                    );
                }
                // The part beside the vault it was to replace.
                let left = visited(&[(original, &good), (part, b)]);
                assert_eq!(left.get(original), Some(&good), "the original is lost");
                assert!(left.values().all(|kept| kept == b || *kept == good));
                // The vault, damaged, beside its whole part.
                let left = visited(&[(original, b), (part, &good)]);
                assert!(left.values().any(|kept| *kept == good), "the part is lost");
            }
        },
    );
}
