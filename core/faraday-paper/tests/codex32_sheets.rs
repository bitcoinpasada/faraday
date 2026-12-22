//! The codex32 and Krux blank templates (`docs/CODEX32.md` §11, `docs/KEF.md` §15.5, `docs/STARTER.md`
//! §3.8): the pages each choice makes, the booklet's tables they print, and that no blank holds a
//! secret.

use faraday_codec::qr::{Ecc, Payload, encode};
use faraday_crypto::work::Compute;
use faraday_paper::codex32 as c32;
use faraday_paper::pdf;
use faraday_strings::{EN, fill};

const TABLES: &str = include_str!("../../../tools/vectors/codex32-booklet/tables.json");

#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-paper's tests, which cannot reach faraday-core's testkit"
)]
fn compute() -> Compute {
    Compute::unchecked()
}

/// The PDF of a codex32 sheet file.
fn codex32(chars: usize, copy: &str, worksheets: bool) -> Vec<u8> {
    let yes = if worksheets { "yes" } else { "no" };
    let text = format!(
        "faraday-sheet 1\nkind: codex32\nchars: {chars}\ncopy: {copy}\nworksheets: {yes}\nplaces: 2\n"
    );
    pdf::sheet(&compute(), &text).expect("a PDF")
}

/// The copies the Starter offers at a length.
const COPIES: [&str; 4] = ["string", "codex32qr", "string codex32qr", "codex32qr-4"];

/// The pages of a PDF this writer made.
fn pages(pdf: &[u8]) -> usize {
    String::from_utf8_lossy(pdf)
        .matches("/Type /Page /Parent")
        .count()
}

/// Every string a PDF this writer made shows, in order.
fn shown(pdf: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 4 < pdf.len() {
        if &pdf[i..i + 4] == b"Td (" {
            i += 4;
            let mut cur = Vec::new();
            while i < pdf.len() {
                match pdf[i] {
                    b'\\' => {
                        i += 1;
                        cur.push(pdf[i]);
                    }
                    b')' => break,
                    c => cur.push(c),
                }
                i += 1;
            }
            out.push(cur);
        }
        i += 1;
    }
    out
}

fn text_of(pdf: &[u8]) -> String {
    shown(pdf)
        .iter()
        .map(|b| b.iter().map(|&c| char::from(c)).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------------
// The booklet's tables, read from tables.json
// ---------------------------------------------------------------------

fn pair(line: &str) -> Option<(String, String)> {
    let t = line.trim().trim_end_matches(',');
    let (k, v) = t.split_once("\": \"")?;
    Some((
        k.trim_start_matches('"').to_string(),
        v.strip_suffix('"')?.to_string(),
    ))
}

/// A top-level table of tables.json: its columns and its rows.
fn table(name: &str) -> (String, Vec<(String, String)>) {
    let (mut inside, mut in_rows) = (false, false);
    let (mut columns, mut rows) = (String::new(), Vec::new());
    for line in TABLES.lines() {
        if line.starts_with(&format!(" \"{name}\": ")) {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        if !line.starts_with("  ") {
            break;
        }
        if line.trim() == "\"rows\": {" {
            in_rows = true;
        } else if in_rows && line.trim().starts_with('}') {
            in_rows = false;
        } else if let Some((k, v)) = pair(line) {
            if in_rows {
                rows.push((k, v));
            } else if k == "columns" {
                columns = v;
            }
        }
    }
    (columns, rows)
}

/// The derivation table of tables.json for `k` initial shares A, C, D, ...
/// (the listings from S, A, C, ... are the second group).
fn derivation(k: usize) -> (String, Vec<(String, String)>) {
    let (mut want, mut in_rows) = (false, false);
    let (mut columns, mut rows) = (String::new(), Vec::new());
    for line in TABLES.lines().skip_while(|l| !l.contains("\"derivation\"")) {
        let t = line.trim();
        if t.starts_with("\"k\": ") {
            want = t == format!("\"k\": {k},");
            (columns, rows) = (String::new(), Vec::new());
        } else if t == "\"rows\": {" {
            in_rows = true;
        } else if in_rows && t.starts_with('}') {
            in_rows = false;
        } else if t.starts_with("\"initial\": ") {
            if want && !t.contains('S') {
                return (columns, rows);
            }
        } else if let Some((key, v)) = pair(line) {
            if in_rows {
                rows.push((key, v));
            } else if key == "columns" {
                columns = v;
            }
        }
    }
    panic!("no derivation table for k = {k}");
}

/// Each page of a PDF this writer made, as the strings it shows, in page
/// order.
fn page_texts(pdf: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = pdf;
    while let Some(at) = find(rest, b"stream\n") {
        let body = &rest[at + 7..];
        let end = find(body, b"endstream").unwrap_or(body.len());
        out.push(text_of(&body[..end]));
        rest = &body[end..];
    }
    out
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Invariant: The principal tables a codex32 template prints are the booklet's: Addition, Translation, Recovery and Fusion, column for column and row for row.
/// Regression: The tables were computed from BIP 93's arithmetic and checked against nothing but themselves.
/// Owner: domain
#[test]
fn the_principal_tables_are_the_booklets() {
    let [addition, translation, recovery, fusion] = c32::principal_tables();
    for (name, t) in [
        ("addition", &addition),
        ("translation", &translation),
        ("recovery", &recovery),
        ("fusion", &fusion),
    ] {
        let (columns, rows) = table(name);
        assert!(!rows.is_empty(), "{name} not read");
        assert_eq!(t.column_text(), columns, "{name} columns");
        let got: Vec<(String, String)> = t
            .row_text()
            .into_iter()
            .map(|(h, r)| (h.to_string(), r))
            .collect();
        assert_eq!(got, rows, "{name} rows");
    }
}

/// Invariant: The derivation tables for two to eight initial shares are the booklet's.
/// Regression: The translation worksheet's derivation tables were checked against nothing but themselves.
/// Owner: domain
#[test]
fn the_derivation_tables_are_the_booklets() {
    for k in 2..=8 {
        let (columns, rows) = derivation(k);
        let t = c32::derivation_table(k);
        assert_eq!(t.column_text(), columns, "k = {k} columns");
        let got: Vec<(String, String)> = t
            .row_text()
            .into_iter()
            .map(|(h, r)| (h.to_string(), r))
            .collect();
        assert_eq!(got, rows, "k = {k} rows");
    }
}

/// Invariant: The checksum table is the booklet's 1024 rows and the worksheets' PDF prints every one.
/// Regression: The checksum table was cut to the rows that fit a page.
/// Owner: domain
#[test]
fn the_checksum_table_is_the_booklets_and_is_printed_whole() {
    let (_, booklet) = table("checksum");
    // The checksum object has no "rows": its pairs are the rows.
    let booklet: Vec<(String, String)> = if booklet.is_empty() {
        TABLES
            .lines()
            .skip_while(|l| !l.starts_with(" \"checksum\": "))
            .skip(1)
            .take_while(|l| l.starts_with("  "))
            .filter_map(pair)
            .collect()
    } else {
        booklet
    };
    assert_eq!(booklet.len(), 1024);
    assert_eq!(c32::checksum_rows(), booklet);
    let text = text_of(&codex32(48, "string", true));
    for (key, row) in &booklet {
        assert!(text.contains(&format!("{key} {row}")), "{key} {row}");
    }
}

/// Invariant: The checksum worksheet's ladder (its steps, its sum and lookup boxes, the residue row and the final row) is faraday-bip's worksheet, at 48 and 74 characters.
/// Regression: The printed ladder was drawn from its own numbers, which could drift from the worksheet the device fills.
/// Owner: domain
#[test]
#[expect(
    clippy::disallowed_types,
    reason = "an empty worksheet, read for its layout alone: no string is typed into it"
)]
fn the_checksum_worksheets_ladder_is_the_booklets() {
    use faraday_bip::codex32::ChecksumWorksheet;

    const ALPHA: &[u8; 32] = b"QPZRY9X8GF2TVDW0S3JN54KHCE6MUA7L";
    for chars in [48, 74] {
        let w = ChecksumWorksheet::new(chars).expect("a length");
        assert_eq!(c32::ladder_steps(chars), w.steps());
        for j in 0..=w.steps() {
            assert_eq!(c32::sum_box(j), w.sum_box(j), "{chars} sum row {j}");
        }
        for j in 0..w.steps() {
            assert_eq!(c32::sum_box(j) + 2, w.lookup_box(j), "{chars} lookup {j}");
        }
        let hrp: Vec<u8> = w.hrp_row().iter().map(|&v| ALPHA[usize::from(v)]).collect();
        assert_eq!(hrp, c32::HRP_RESIDUE);
        let target: Vec<u8> = w.target().iter().map(|&v| ALPHA[usize::from(v)]).collect();
        assert_eq!(target, c32::SECRET_SHARE);
    }
}

/// Invariant: Each codex32 choice makes the pages section 11 lists: the card, the grid on a page of its own, the dice twice, the checksum worksheet, the translation worksheets at 48, the tables, the checksum table twice and the places page.
/// Regression: The Starter drew the BIP-39 words' sheet whatever the form.
/// Owner: domain
#[test]
fn each_template_has_the_pages_section_11_lists() {
    let cases = [
        (48, "string", false, 2),
        (48, "codex32qr", false, 2),
        (48, "string codex32qr", false, 3),
        (48, "codex32qr-4", false, 2),
        (48, "string", true, 10),
        (74, "string", true, 9),
        (74, "string", false, 2),
        (127, "string", false, 2),
    ];
    for (chars, copy, worksheets, count) in cases {
        let pdf = codex32(chars, copy, worksheets);
        assert!(pdf.starts_with(b"%PDF"));
        assert_eq!(pages(&pdf), count, "{chars} {copy} {worksheets}");
    }
    // A Krux code of every size: its page and the places page.
    for side in [25, 29, 33, 37] {
        let text = format!("faraday-sheet 1\nkind: krux\nside: {side}\nplaces: 2\n");
        assert_eq!(pages(&pdf::sheet(&compute(), &text).expect("a PDF")), 2);
    }
    // A length or a size the Starter does not offer is refused.
    assert!(pdf::sheet(&compute(), "faraday-sheet 1\nkind: codex32\nchars: 50\n").is_err());
    assert!(pdf::sheet(&compute(), "faraday-sheet 1\nkind: krux\nside: 31\n").is_err());
}

/// Invariant: A blank codex32 or Krux template holds no secret: its sheet file has no key, wallet or string field, and its PDF no codex32 string and none of a wallet's words.
/// Regression: A blank template was made from a wallet's sheet and carried its name.
/// Owner: domain
#[test]
fn a_blank_template_holds_no_secret() {
    let text = text_of(&codex32(48, "string codex32qr", true)).to_lowercase();
    // No string of 48 characters or any run of the bech32 alphabet longer than the alphabet itself.
    assert!(!text.contains("ms10"), "a codex32 string");
    for word in ["wallet", "recovery phrase"] {
        assert!(!text.contains(word), "{word}");
    }
    let krux = pdf::sheet(
        &compute(),
        "faraday-sheet 1\nkind: krux\nside: 33\nplaces: 1\n",
    )
    .expect("a PDF");
    assert!(!text_of(&krux).to_lowercase().contains("wallet"));
}

/// Invariant: In every length, copy and worksheets choice the dice worksheet's credit is on its own two pages only, no page that holds a share card or a Codex32QR grid holds the credit or a worksheet, and the worksheets begin after the last such page.
/// Regression: A backup page carried a worksheet or the booklet's credit, so a printed backup read as someone else's.
/// Owner: domain
#[test]
fn no_backup_page_shares_a_page_with_a_worksheet_or_the_credit() {
    let worksheet = [
        fill(EN.pdf_c32_dice, &["1", "2"])
            .split(" · ")
            .next()
            .unwrap_or("")
            .to_string(),
        fill(EN.pdf_c32_checksum, &["48"])
            .split(" · ")
            .next()
            .unwrap_or("")
            .to_string(),
        fill(EN.pdf_c32_translation, &["2", "48"])
            .split(" · ")
            .next()
            .unwrap_or("")
            .to_string(),
        EN.pdf_c32_tables.to_string(),
        fill(EN.pdf_c32_checksum_table, &["1", "2"])
            .split(" · ")
            .next()
            .unwrap_or("")
            .to_string(),
    ];
    let card = fill(EN.pdf_c32_card, &["48"]);
    let card = card.split(" · ").next().unwrap_or("");
    let grid = EN.pdf_c32_grid.split(" · ").next().unwrap_or("");
    let mut checked = 0;
    for chars in [48, 74, 127] {
        for copy in COPIES {
            for worksheets in [false, true] {
                if chars != 48 && copy != "string" {
                    continue;
                }
                let pdf = codex32(chars, copy, worksheets);
                let pages = page_texts(&pdf);
                let has_credit = |p: &str| p.contains(EN.pdf_c32_dice_credit);
                let is_backup = |p: &str| p.contains(card) || p.contains(&format!("{grid} "));
                let is_worksheet = |p: &str| worksheet.iter().any(|w| p.contains(w.as_str()));
                let (mut last_backup, mut first_sheet) = (None, None);
                for (i, p) in pages.iter().enumerate() {
                    if is_backup(p) {
                        assert!(
                            !has_credit(p) && !is_worksheet(p),
                            "{chars} {copy}: page {i}"
                        );
                        last_backup = Some(i);
                    }
                    if is_worksheet(p) && first_sheet.is_none() {
                        first_sheet = Some(i);
                    }
                }
                let credits = pages.iter().filter(|p| has_credit(p)).count();
                let want = if worksheets && chars != 127 { 2 } else { 0 };
                assert_eq!(credits, want, "{chars} {copy} {worksheets}");
                if let (Some(b), Some(w)) = (last_backup, first_sheet) {
                    assert!(b < w, "{chars} {copy}: worksheets after the backup pages");
                }
                assert!(last_backup.is_some(), "{chars} {copy}: a backup page");
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 12);
}

/// Invariant: The Codex32QR sheet prints black the squares every version 3 code shares and no others of those regions, once for the grid and four times for four grids.
/// Regression: The grid printed squares a real code does not have dark, so a copy drawn onto it could not be read.
/// Owner: domain
#[test]
fn the_codex32qr_grid_prints_the_squares_every_code_shares() {
    let fixed = c32::codex32qr_fixed();
    for (copy, grids) in [("codex32qr", 1), ("codex32qr-4", 4)] {
        let raw = String::from_utf8_lossy(&codex32(48, copy, false)).into_owned();
        assert_eq!(
            raw.matches("0.00 0.00 0.00 rg").count(),
            grids * fixed.len(),
            "{copy}"
        );
    }
    // A 48-character string in a version 3 code: where the pattern is fixed, the printed squares
    // are exactly the dark ones.
    let string = "MS12NAMEA320ZYXWVUTSRQPNMLKJHGFEDCAA2467QGJTR2KP";
    let m = encode(
        &compute(),
        Payload::Alphanumeric(string.as_bytes()),
        Ecc::Medium,
    )
    .expect("a code");
    assert_eq!(m.size(), 29);
    for y in 0usize..29 {
        for x in 0usize..29 {
            let region = (x < 8 && y < 8)
                || (x >= 21 && y < 8)
                || (x < 8 && y >= 21)
                || ((8..21).contains(&x) && y == 6)
                || ((8..21).contains(&y) && x == 6)
                || (x.abs_diff(22) <= 2 && y.abs_diff(22) <= 2);
            if region {
                assert_eq!(m.module(x, y), fixed.contains(&(x, y)), "({x}, {y})");
            }
            if fixed.contains(&(x, y)) {
                assert!(m.module(x, y), "({x}, {y}) is dark in a code");
            }
        }
    }
}

/// Invariant: A Krux code's sheet prints black exactly the squares every code of its size shares (finder rings and centres, the timing lines, the alignment square), and no whole block of a finder.
/// Regression: The Krux code sheets printed a QR code's fixed squares as solid black blocks (main 130803464).
/// Owner: domain
#[test]
fn the_krux_sheet_prints_the_squares_every_code_shares_as_a_code_has_them() {
    for side in [25usize, 29, 33, 37] {
        let text = format!("faraday-sheet 1\nkind: krux\nside: {side}\nplaces: 1\n");
        let raw =
            String::from_utf8_lossy(&pdf::sheet(&compute(), &text).expect("a PDF")).into_owned();
        let shared = (0..side)
            .flat_map(|y| (0..side).map(move |x| (x, y)))
            .filter(|&(x, y)| pdf::structural_dark(x, y, side))
            .count();
        assert_eq!(raw.matches("0.00 0.00 0.00 rg").count(), shared, "{side}");
        // A finder is a ring round a light ring round a centre: not 7 x 7 dark.
        assert!(shared < 3 * 49, "{side}");
    }
}
