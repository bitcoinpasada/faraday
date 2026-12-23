//! One named costly operation, run once on a fixed public test vector and
//! then the process ends. `tools/op-cost.py` runs each under valgrind's
//! callgrind and holds the instruction count to `tools/op-cost.counts`
//! (F238). `op-cost --list` names them.
//!
//! Every input is a published test vector: the BIP-39 vectors' words and
//! their passphrase, Coldcard's Seed XOR example, and a PSBT built from
//! the all-"abandon" test seed on regtest. No key of a person is read.
//! The drawing operations paint a made-up page of cards.

// A measurement calls the domain functions themselves, with a token that counts nothing, on public
// vectors (a tool, section 01 R2): the key boundary and the mint rule are for the app.
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "a tool that measures the domain functions on published vectors"
)]

use std::hint::black_box;
use std::process::ExitCode;

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::keys::{MasterKey, Network};
use faraday_crypto::Zeroizing;
use faraday_crypto::work::Compute;
use faraday_draw::canvas::Kept;
use faraday_draw::icons::Icon;
use faraday_draw::{Canvas, Font, Rect, Scale};
use faraday_entropy::SeedXor;
use faraday_psbt::{Aux, Context, KeyRef, Nonce, Psbt, sign};
use faraday_tokens::palette::Color;

/// The BIP-39 test vector for 256 bits of zeros, 24 words.
const WORDS_24: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";
/// That vector's passphrase.
const PASSPHRASE: &[u8] = b"TREZOR";

/// Coldcard's Seed XOR example of three 24-word parts and the seed they give.
const XOR_PARTS: [&str; 3] = [
    "romance wink lottery autumn shop bring dawn tongue range crater truth ability miss spice fitness easy legal release recall obey exchange recycle dragon room",
    "lion misery divide hurry latin fluid camp advance illegal lab pyramid unaware eager fringe sick camera series noodle toy crowd jeans select depth lounge",
    "vault nominee cradle silk own frown throw leg cactus recall talent worry gadget surface shy planet purpose coffee drip few seven term squeeze educate",
];
const XOR_SEED: &str = "silent toe meat possible chair blossom wait occur this worth option bag nurse find fish scene bench asthma bike wage world quit primary indoor";

/// The 12-word BIP-39 test vector the PSBT's inputs spend from.
const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// A regtest spend of three native SegWit outputs of `ABANDON`, each with
/// its previous transaction, to one recipient and one change output.
const PSBT: &str = include_str!("psbt.txt");

/// The operations, by name.
const OPERATIONS: [(&str, fn()); 17] = [
    ("mnemonic-parse-24", mnemonic_parse),
    ("mnemonic-to-seed", mnemonic_to_seed),
    ("seed-xor-combine", seed_xor_combine),
    ("psbt-read", psbt_read),
    ("psbt-sign", psbt_sign),
    ("text-file-words-1mib", text_file_words),
    ("text-beside-key-64kib", text_beside_key),
    ("picture-remark-64kib", picture_remark),
    ("qr-in-png-limit", qr_in_png_limit),
    ("draw-cards-1366x768", draw_cards),
    ("draw-cards-banded-1366x768", draw_cards_banded),
    ("fade-step-1920x1080", fade_step_1920),
    ("fade-step-3840x2160", fade_step_3840),
    ("frame-page-480x640", || frame_page(480, 640, 286)),
    ("frame-page-1920x1080", || frame_page(1920, 1080, 160)),
    ("frame-page-1892x2079", || frame_page(1892, 2079, 240)),
    ("frame-page-3840x2160", || frame_page(3840, 2160, 240)),
];

/// A sentence of plain English, repeated to about 1 MiB: what a note on a
/// stick looks like to the readers of a text file.
const SENTENCE: &str = "The quick brown fox jumps over the lazy dog while the weather stays mild and the notes pile up on the desk. ";

/// The account key of a published test seed, a public thing a text can stand beside.
const ACCOUNT_KEY: &str = "[3442193e/84h/0h/0h]xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8";

/// A file of short words on no list beside an account key: each is looked for on every list, in
/// case the file holds a seed as well.
fn text_beside_key() {
    let file = format!("{ACCOUNT_KEY}\n{}", "aa ".repeat((64 << 10) / 3));
    let kind = faraday_secrets::classify(&Compute::unchecked(), "keys.txt", file.as_bytes());
    assert!(!faraday_secrets::may_be_secret(kind));
    black_box(kind);
}

/// One search of a picture's remark for a secret, of the several an arrival makes (the remark whole
/// and cut at its zero bytes, each as it is and in its other readings): lines of twelve words of the seed list, which are no
/// seed (each is the published vector's with its last word another), and lines of prose.
fn picture_remark() {
    let words = "abandon ".repeat(12);
    let unit = format!("{}\n{SENTENCE}\n", words.trim_end());
    let remark = unit.repeat((64 << 10) / unit.len());
    let holds = faraday_secrets::text_holds_secret(&Compute::unchecked(), &remark);
    assert!(!holds);
    black_box(holds);
}

fn text_file_words() {
    let text = SENTENCE.repeat((1 << 20) / SENTENCE.len());
    let words = faraday_intake::file_words(&text);
    assert_eq!(
        words.split_whitespace().count(),
        text.split_whitespace().count()
    );
    black_box(words);
}

fn mnemonic_parse() {
    let c = Compute::unchecked();
    let m = Mnemonic::parse(&c, Language::English, WORDS_24).expect("vector words");
    black_box(m);
}

fn mnemonic_to_seed() {
    let c = Compute::unchecked();
    let m = Mnemonic::parse(&c, Language::English, WORDS_24).expect("vector words");
    let seed = m.to_seed(&c, PASSPHRASE).expect("ascii passphrase");
    black_box(seed.expose());
}

fn seed_xor_combine() {
    let c = Compute::unchecked();
    let mut xor = SeedXor::new();
    for part in XOR_PARTS {
        let m = Mnemonic::parse(&c, Language::English, part).expect("vector words");
        xor.push(m.entropy().expose().as_bytes())
            .expect("same length");
    }
    let entropy = xor.entropy().expect("three parts");
    let m = Mnemonic::from_entropy(Language::English, entropy.as_bytes()).expect("length");
    let want = Mnemonic::parse(&c, Language::English, XOR_SEED).expect("vector words");
    assert_eq!(m.indices(), want.indices());
}

fn psbt_read() {
    let c = Compute::unchecked();
    let psbt = Psbt::parse_base64(&c, PSBT.trim()).expect("vector psbt");
    black_box(psbt);
}

fn psbt_sign() {
    let c = Compute::unchecked();
    let net = Network::Regtest;
    let m = Mnemonic::parse(&c, Language::English, ABANDON).expect("vector words");
    let seed = m.to_seed(&c, b"").expect("ascii passphrase");
    let key = MasterKey::from_seed(&c, &seed, net);
    let keys = [KeyRef::from_master(&c, &key, 0).expect("key")];
    let ctx = Context {
        network: net,
        keys: &keys,
        wallets: &[],
        musig_session: None,
    };
    let mut psbt = Psbt::parse_base64(&c, PSBT.trim()).expect("vector psbt");
    let result = sign(
        &c,
        &mut psbt,
        &[&key],
        &[key.fingerprint()],
        &ctx,
        &[],
        Nonce::LowR,
        Aux::Deterministic,
        &mut None,
        Some(&Zeroizing::new([0u8; 32])),
    )
    .expect("vector psbt signs");
    assert!(result.complete);
}

/// A picture at the size limit, 4096 x 4096 of 3-pixel squares with no code
/// in it, read for QR codes as the disk process reads a picture off a stick.
fn qr_in_png_limit() {
    let side = 4096usize;
    let px: Vec<u8> = (0..side * side)
        .map(|i| {
            let (x, y) = (i % side / 3, i / side / 3);
            if (x * 7 + y * 13 + x * y) % 3 == 0 {
                0
            } else {
                255
            }
        })
        .collect();
    let png = faraday_codec::png::grey_png(side, side, &px);
    drop(px);
    let c = Compute::unchecked();
    let codes = faraday_files::qr_in_png(&c, &png).expect("a picture at the limit");
    assert!(codes.is_empty());
}

/// Frames of the card scene each drawing operation paints: the first
/// fills the glyph cache, the rest are what a frame costs once it is.
const FRAMES: usize = 6;

fn card_canvas() -> Canvas {
    Canvas::part(1366, 768, Scale::new(160))
}

/// A frame of a page of cards as Faraday draws one: the background, then
/// rows of raised cards, each with its two shadows, a title, two lines of
/// text and an icon, beside a column of plain rows.
fn card_scene(c: &mut Canvas) {
    let surface = Color::rgb(250, 246, 242);
    let card = Color::rgb(255, 255, 255);
    let ink = Color::rgb(30, 28, 26);
    let quiet = Color::rgb(90, 86, 82);
    c.clear(surface);
    for row in 0..4 {
        for col in 0..3 {
            let r = Rect::new(24 + col * 300, 24 + row * 180, 280, 160);
            c.elevation(r, 12.0, 1 + (row as u8 % 3), 1.0);
            c.fill_rounded_rect(r, 12.0, card);
            c.text(
                r.x + 16,
                r.y + 16,
                "Savings wallet",
                Font::semibold(16.0),
                ink,
            );
            c.text(
                r.x + 16,
                r.y + 48,
                "Two of three keys, on this device",
                Font::regular(14.0),
                quiet,
            );
            c.text(
                r.x + 16,
                r.y + 72,
                "Last used 3 December 2026",
                Font::regular(14.0),
                quiet,
            );
            c.icon(
                Rect::new(r.right() - 48, r.y + 12, 32, 32),
                Icon::Scan,
                24.0,
                ink,
            );
        }
    }
    for i in 0..20 {
        let y = 24 + i * 36;
        c.fill_rect(Rect::new(940, y, 400, 1), quiet);
        c.text(
            956,
            y + 8,
            "bc1q receive address, index and label",
            Font::regular(14.0),
            ink,
        );
    }
}

/// The card scene painted on the canvas call by call.
fn draw_cards() {
    let mut c = card_canvas();
    for _ in 0..FRAMES {
        card_scene(&mut c);
    }
    black_box(c.pixels().rgba[0]);
}

/// The card scene recorded and painted in four bands, one after the other.
fn draw_cards_banded() {
    let mut c = card_canvas();
    c.record_calls(true);
    for _ in 0..FRAMES {
        card_scene(&mut c);
        c.replay_banded(4, &mut |bands| {
            for b in bands {
                b.paint();
            }
        });
    }
    black_box(c.pixels().rgba[0]);
}

/// A fade's steps as the runtime takes them with nothing drawn (`docs/DRAW-COST.md` §6): the
/// kept frame blended over the frame as it was drawn, in the rows the two differ in, here every
/// row, in one band.
fn fade_steps(width: u16, height: u16) {
    let mut c = Canvas::part(width, height, Scale::new(160));
    let surface = Color::rgb(250, 246, 242);
    let (w, h) = (i32::from(width), i32::from(height));
    c.clear(surface);
    for y in (0..h).step_by(8) {
        c.fill_rect(Rect::new(0, y, w, 2), Color::rgb(200, 196, 190));
    }
    let before = c.snapshot();
    c.clear(surface);
    for y in (0..h).step_by(12) {
        c.fill_rect(Rect::new(w / 4, y, w / 2, 6), Color::rgb(60, 90, 200));
    }
    let drawn = c.snapshot();
    let rows = [(0, usize::from(height))];
    let whole = c.bounds();
    for i in 0..FRAMES {
        let t = i as f32 / FRAMES as f32;
        c.show_kept_between((whole, &rows), (&before, &drawn), surface, Kept::Blend(t));
    }
    black_box(c.pixels().rgba[0]);
}

/// Whole frames of a page that fills the display at its density, as the runtime draws one on
/// the canvas it keeps: begun again, cleared to the surface, rows of raised cards across the
/// page, and the rows of the page's region that scrolls taken for the next frame to move.
fn frame_page(width: u16, height: u16, dpi: u16) {
    let scale = Scale::new(dpi);
    let f = scale.factor();
    let px = |dp: f32| (dp * f).round() as i32;
    let mut c = Canvas::part(width, height, scale);
    let surface = Color::rgb(250, 246, 242);
    let card = Color::rgb(255, 255, 255);
    let ink = Color::rgb(30, 28, 26);
    let page = Rect::new(0, px(64.0), i32::from(width), i32::from(height) - px(64.0));
    let (w, h, gap) = (px(160.0), px(96.0), px(16.0));
    for _ in 0..3 {
        c.begin_again();
        c.clear(surface);
        let mut y = page.y + gap;
        while y + h <= page.bottom() {
            let mut x = gap;
            while x + w <= page.right() {
                let r = Rect::new(x, y, w, h);
                c.elevation(r, 12.0 * f, 1, f);
                c.fill_rounded_rect(r, 12.0 * f, card);
                c.text(
                    r.x + gap,
                    r.y + gap,
                    "Savings wallet",
                    Font::semibold(16.0 * f),
                    ink,
                );
                x += w + gap;
            }
            y += h + gap;
        }
        let mut rows = Vec::new();
        c.copy_region(page, &mut rows);
        black_box(&rows);
    }
    black_box(c.pixels().rgba[0]);
}

fn fade_step_1920() {
    fade_steps(1920, 1080);
}

fn fade_step_3840() {
    fade_steps(3840, 2160);
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match (args.next().as_deref(), args.next()) {
        (Some("--list"), None) => {
            for (name, _) in OPERATIONS {
                println!("{name}");
            }
            ExitCode::SUCCESS
        }
        (Some(name), None) => match OPERATIONS.iter().find(|(n, _)| *n == name) {
            Some((_, run)) => {
                run();
                ExitCode::SUCCESS
            }
            None => {
                eprintln!("op-cost: no operation {name}; --list names them");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("usage: op-cost <name> | op-cost --list");
            ExitCode::FAILURE
        }
    }
}
