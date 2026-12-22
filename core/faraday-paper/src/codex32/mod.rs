//! The codex32 blank templates (`docs/CODEX32.md` §11): the share card
//! with its numbered boxes, and the booklet's worksheets (dice, as the
//! booklet draws it, in `dice.rs`; checksum, translation) with
//! the booklet's tables, drawn with PDF's standard fonts and the Symbol
//! font for the booklet's second alphabet.
//!
//! A blank template holds no secret: the checksum table, the principal
//! tables and the derivation tables are computed here from BIP 93's
//! arithmetic (`faraday_bip::codex32`), and the tests check them against
//! the booklet's tables (`tools/vectors/codex32-booklet/tables.json`).
//! The booklet's MIT notice is kept beside those tables and on the
//! codex32 Learn page, not printed on the sheets (owner, §1.1 item 6).
//! The sheet file's `kind: codex32` fields are `chars` (48, 74 or 127),
//! `copy` (`string`, `codex32qr`, both, or `codex32qr-4` for four
//! grids to a page), `worksheets` (`yes` or `no`) and
//! `places`.

use faraday_bip::codex32::CHARSET as ALPHA;
use faraday_crypto::work::Compute;
use faraday_strings::EN;

use crate::pdf::{RawPage, raw_document};

mod canvas;
mod card;
mod dice;
mod krux;
mod places;
mod tables;
mod worksheets;

use canvas::Canvas;
use card::{card, codex32qr_grids_page, codex32qr_page};
use krux::krux_sheet;
use places::places_page;
use tables::{checksum_table_pages, principal_page};
use worksheets::{checksum_pages, translation};

pub use card::codex32qr_fixed;
pub use tables::{Entry, Table, checksum_rows, derivation_table, principal_tables};

/// A4, in points.
const PAGE_W: f32 = 595.0;
const PAGE_H: f32 = 842.0;
const MARGIN: f32 = 48.0;

/// The fields of a sheet file, in order.
fn fields(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            l.split_once(':')
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        })
        .collect()
}

fn get<'a>(f: &'a [(String, String)], key: &str) -> Option<&'a str> {
    f.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// The booklet's order of the characters in its tables.
const BOOK: &[u8; 32] = b"ACDEFGHJKLMNPQRSTUVWXYZ023456789";
/// The characters the booklet asks handwriting to slash.
const SLASHED: &[u8] = b"07ZS";

/// The booklet's pink, the checksum boxes (`/pink`).
const PINK: [f32; 3] = [1.0, 0.9, 0.9];
/// The booklet's light grey, the rows read from a table.
const GREY: [f32; 3] = [0.93, 0.93, 0.93];

/// Landscape A4, in points.
const L_W: f32 = PAGE_H;
const L_H: f32 = PAGE_W;
const L_MARGIN: f32 = 30.0;

/// Characters of checksum in a 48- or 74-character string.
const CHECKSUM_LEN: usize = 13;
/// The residue of `ms` carried 13 characters on: the row under the
/// string on every checksum worksheet (the booklet's; the tests check it
/// against `faraday-bip`'s worksheet).
pub const HRP_RESIDUE: &[u8; 13] = b"33XW87RR3YLJG";
/// The final row of a valid string's checksum worksheet.
pub const SECRET_SHARE: &[u8; 13] = b"SECRETSHARE32";

/// Steps of the checksum ladder, two characters each: 16 at 48
/// characters, 29 at 74.
pub fn ladder_steps(chars: usize) -> usize {
    (chars - 3 - CHECKSUM_LEN) / 2
}

/// The box where sum row `j` of the ladder starts; its lookup row starts
/// two boxes on.
pub fn sum_box(j: usize) -> usize {
    2 * j + 4
}

/// The value of a bech32 character, either case.
fn val(c: u8) -> u8 {
    faraday_bip::codex32::charval(c).unwrap_or(0)
}

/// The upper-case character of a value.
fn up(v: u8) -> u8 {
    ALPHA[usize::from(v & 31)].to_ascii_uppercase()
}

/// Costs a picture drawn and the checksum table made (through
/// `document`). The PDF of a codex32 sheet file.
pub fn sheet(c: &Compute, text: &str) -> Result<Vec<u8>, String> {
    let f = fields(text);
    let f = f.as_slice();
    if get(f, "kind") == Some("krux") {
        return krux_sheet(c, f);
    }
    if get(f, "kind") != Some("codex32") {
        return Err(EN.pdf_not_a_faraday_sheet.into());
    }
    let chars: usize = get(f, "chars").and_then(|v| v.parse().ok()).unwrap_or(48);
    if ![48, 74, 127].contains(&chars) {
        return Err(EN.pdf_c32_length.into());
    }
    let copy = get(f, "copy").unwrap_or("string");
    let has = |w: &str| copy.split_whitespace().any(|x| x == w);
    let qr = chars == 48 && has("codex32qr");
    let grids = chars == 48 && has("codex32qr-4");
    let string = has("string") || !(qr || grids);
    let worksheets = get(f, "worksheets") == Some("yes") && chars != 127;
    let places: usize = get(f, "places")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
        .clamp(1, crate::pdf::PLACES_MAX);
    let mut pages = Vec::new();
    if string {
        pages.push(card(chars));
    }
    if qr {
        pages.push(codex32qr_page());
    }
    if grids {
        pages.push(codex32qr_grids_page());
    }
    if worksheets {
        pages.extend(dice::pages());
        pages.extend(checksum_pages(chars)?);
        if chars == 48 {
            for k in [2, 3] {
                pages.push(translation(k, chars));
            }
        }
        pages.push(principal_page());
        pages.extend(checksum_table_pages());
    }
    pages.push(places_page(places));
    Ok(raw_document(
        c,
        pages
            .into_iter()
            .map(|p| RawPage {
                ops: p.ops,
                size: p.media,
            })
            .collect(),
    ))
}
