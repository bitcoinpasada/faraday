//! A picture on a stick is read for QR codes in the disk process, which
//! a stick's maker can hand any PNG: one that says it is larger than
//! `MAX_PIXELS` is refused from its header, before its pixels are
//! decoded. A code is read whether it is printed dark on light or light
//! on dark (a screenshot of a phone in dark mode).

use faraday_codec::qr::{self, Ecc, Payload, QUIET_ZONE};
use faraday_files::qr_in_png;
use faraday_strings::EN;

use crate::compute;

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    out.extend_from_slice(&body);
    out.extend_from_slice(&faraday_crypto::crc32(&body).to_be_bytes());
}

/// A grey PNG whose header says `w` × `h`, with a few bytes of picture
/// data: what it would take to decode it is the header's to say.
fn claims(w: u32, h: u32) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 0, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    // A zlib stream of one stored block: one row's filter byte and a
    // pixel, far short of the picture.
    chunk(
        &mut png,
        b"IDAT",
        &[0x78, 0x01, 0x01, 0x02, 0x00, 0xFD, 0xFF, 0x00, 0x00],
    );
    chunk(&mut png, b"IEND", &[]);
    png
}

/// Invariant: A picture said to be wider or taller than 4096 pixels is refused from its header, before its pixels are decoded.
/// Regression: The PNG reader decodes a picture's pixels before it checks the size its header claims, so one picture can take hundreds of megabytes (main 5d453340c, e83379073).
/// Owner: domain
#[test]
fn a_picture_larger_than_the_limit_is_refused_from_its_header() {
    let c = compute();
    assert_eq!(
        qr_in_png(&c, &claims(4097, 4096)).map(|v| v.to_vec()),
        Err(faraday_text::Text::of(EN.files_picture_large))
    );
}

/// Invariant: A picture of exactly 4096 by 4096 pixels is not refused as too large.
/// Regression: The size check counts the limit itself as too large, refusing the largest picture allowed.
/// Owner: domain
#[test]
fn a_picture_at_the_limit_is_decoded() {
    let c = compute();
    // Its pixels are read, and the few bytes there are run out.
    let got = qr_in_png(&c, &claims(4096, 4096));
    assert!(
        matches!(&got, Err(e) if e != EN.files_picture_large),
        "{got:?}"
    );
}

/// A picture of one code holding `payload`, four pixels a module, dark
/// on light or, `light`, light on dark.
fn code_png(payload: &[u8], light: bool) -> Vec<u8> {
    let c = compute();
    let m = qr::encode(&c, Payload::Bytes(payload), Ecc::Low).expect("a code");
    let (w, h, mut px) = m.to_luma(4, QUIET_ZONE);
    if light {
        for p in &mut px {
            *p = 255 - *p;
        }
    }
    faraday_codec::png::grey_png(w, h, &px)
}

/// Invariant: A code in a picture is read whether it is printed dark on light or light on dark.
/// Regression: The picture reader looks for codes in one polarity only, so a dark-mode screenshot gives nothing.
/// Owner: domain
#[test]
fn a_code_is_read_dark_on_light_and_light_on_dark() {
    let c = compute();
    let payload = b"xpub6CUGRUonZSQ4TWtTMmzXdrXDtypWKiKrhko4egpiMZbpiaQL2jkwSB1icqYh2cfDfVxdx4df189oLKnC5fSwqPfgyP3hooxujYzAu3fDVmz";
    for light in [false, true] {
        assert_eq!(
            qr_in_png(&c, &code_png(payload, light)).map(|v| v.to_vec()),
            Ok(vec![payload.to_vec()]),
            "light on dark: {light}"
        );
    }
}

/// Invariant: A picture whose codes would not fit one answer of the disk process is refused at once with a reason, and one with a few codes is answered with them.
/// Regression: The disk process sends an answer larger than its pipe's frame, so the app waits out its time in silence (main 3bd534888).
/// Owner: domain
#[test]
fn picture_with_too_many_codes_is_answered_with_a_reason() {
    use faraday_files::{fit_picture_answer, proto::Response};
    let bytes = vec![0u8; faraday_files::MAX_READ as usize];
    let few = vec![vec![7u8; 2953]; 10];
    assert!(matches!(
        fit_picture_answer(bytes.clone(), few),
        Response::Qr { codes, .. } if codes.len() == 10
    ));
    let many = vec![vec![7u8; 2953]; 400];
    match fit_picture_answer(bytes, many) {
        Response::Failed { kind, .. } => {
            assert_eq!(kind, faraday_files::proto::Kind::TooLarge);
        }
        _ => panic!("an answer over the frame limit must be Failed"),
    }
}

/// Invariant: A code in a picture is read whatever colour type the PNG uses, grey or colour, with or without alpha.
/// Regression: The grey of a pixel is taken with another colour type's width, so a phone's colour screenshot of a code gives nothing.
/// Owner: domain
#[test]
fn a_code_is_read_whatever_colour_type_the_png_uses() {
    let c = compute();
    let payload = b"wpkh([73c5da0a/84h/0h/0h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/0/*)";
    let m = qr::encode(&c, Payload::Bytes(payload), Ecc::Low).expect("a code");
    let (w, h, grey) = m.to_luma(4, QUIET_ZONE);
    for color in [
        png::ColorType::Grayscale,
        png::ColorType::GrayscaleAlpha,
        png::ColorType::Rgb,
        png::ColorType::Rgba,
    ] {
        let data: Vec<u8> = grey
            .iter()
            .flat_map(|&g| match color {
                png::ColorType::Grayscale => vec![g],
                png::ColorType::GrayscaleAlpha => vec![g, 255],
                png::ColorType::Rgb => vec![g, g, g],
                _ => vec![g, g, g, 255],
            })
            .collect();
        let mut png = Vec::new();
        {
            let mut e = png::Encoder::new(&mut png, w as u32, h as u32);
            e.set_color(color);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&data).unwrap();
        }
        assert_eq!(
            qr_in_png(&c, &png).map(|v| v.to_vec()),
            Ok(vec![payload.to_vec()]),
            "{color:?}"
        );
    }
}
