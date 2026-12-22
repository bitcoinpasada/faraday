//! A sheet file made into a PDF: what is refused, what is printed whole, and the document itself.

use faraday_paper::blank::{BlankCopy, sheet_blank};
use faraday_paper::pdf;

use crate::{compute, shown};

/// Invariant: A sheet file that names a single-valued field twice is refused rather than drawn from either value.
/// Regression: A sheet naming one field twice is drawn from whichever value is read first, so the paper may not say what the file says (main 62851fc36).
/// Owner: domain
#[test]
fn a_sheet_naming_one_field_twice_is_refused() {
    let c = compute();
    let once = sheet_blank(24, BlankCopy::Words, None, "mainnet", 2);
    assert!(pdf::sheet(&c, &once).is_ok());
    let twice = format!("{once}network: testnet\n");
    assert!(pdf::sheet(&c, &twice).is_err());
}

/// Invariant: A wallet's descriptor and its keys, and a split backup's lines, are printed whole on their sheets, brackets included, beside a QR code or without one.
/// Regression: A line that is wrapped loses the character it breaks at, or a bracket ends the text early, so the paper does not restore the wallet.
/// Owner: domain
#[test]
fn what_restores_a_wallet_is_printed_whole() {
    let key = |n: char| format!("[d34db33f/48'/0'/0'/2']xpub{}", n.to_string().repeat(107));
    let keys = [key('A'), key('B'), key('C')];
    let descriptor = format!("wsh(sortedmulti(2,{}))#abcdefgh", keys.join(","));
    let wallet = |more: &str| {
        let keys = keys
            .iter()
            .map(|k| format!("key: {k}\n"))
            .collect::<String>();
        format!("faraday-sheet 1\nkind: wallet\ndescriptor: {descriptor}\n{keys}{more}")
    };
    let share = format!(
        "faraday-sheet 1\nkind: share\nline: {descriptor}\nline: {}\n",
        keys[0]
    );
    for sheet in [wallet(""), wallet("qr: none\n"), share] {
        let pdf = pdf::sheet(&compute(), &sheet).expect("a PDF");
        let text = String::from_utf8_lossy(&shown(&pdf).concat()).into_owned();
        for (field, value) in sheet.lines().skip(2).filter_map(|l| l.split_once(": ")) {
            if field != "qr" {
                assert!(text.contains(value), "{field}: {value}\n{text}");
            }
        }
    }
}

/// Invariant: The PDF a sheet is made into is whole: its table says where each object starts, and each page's drawing is as long as it says.
/// Regression: An object is written without its place in the table, or a page's length is counted before its last line, so a printer refuses the sheet or leaves part of it out.
/// Owner: domain
#[test]
fn the_document_says_where_each_of_its_parts_is() {
    let sheet = "faraday-sheet 1\nkind: blank\nwords: 24\npaths: blank\n";
    let pdf = pdf::sheet(&compute(), sheet).expect("a PDF");
    let find = |from: usize, s: &str| {
        let at = pdf[from..].windows(s.len()).position(|w| w == s.as_bytes());
        at.map(|at| from + at)
    };
    let number = |at: usize| -> usize {
        let digits = pdf[at..].iter().take_while(|b| b.is_ascii_digit()).count();
        std::str::from_utf8(&pdf[at..at + digits])
            .unwrap()
            .parse()
            .unwrap()
    };
    let start = find(0, "startxref\n").unwrap() + "startxref\n".len();
    let table = number(start);
    assert!(pdf[table..].starts_with(b"xref\n0 "));
    let objects = number(table + "xref\n0 ".len());
    assert_eq!(
        number(find(table, "/Size ").unwrap() + "/Size ".len()),
        objects
    );
    // Each entry is 20 bytes, the first one no object's.
    let entries = find(table, "65535 f \n").unwrap() + "65535 f \n".len();
    for id in 1..objects {
        let at = number(entries + 20 * (id - 1));
        assert!(
            pdf[at..].starts_with(format!("{id} 0 obj\n").as_bytes()),
            "{id}"
        );
    }
    let (mut at, mut streams) = (0, 0);
    while let Some(length) = find(at, "/Length ") {
        let body = find(length, "stream\n").unwrap() + "stream\n".len();
        at = body + number(length + "/Length ".len());
        assert!(pdf[at..].starts_with(b"endstream\n"), "page {streams}");
        streams += 1;
    }
    assert_eq!(streams, crate::pages(&pdf));
}
