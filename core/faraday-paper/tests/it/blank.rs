//! The blank template follows its `copy:` line (`docs/WALLETS.md` §13)
//! and says to print at its true size on every page.

use faraday_paper::blank::{BlankCopy, BlankWallet, sheet_blank};
use faraday_paper::pdf;
use faraday_strings::EN;

use crate::{compute, count, pages};

/// How a page draws a filled square.
const SQUARE: &[u8] = b" re f\n";

fn make(copy: BlankCopy) -> Vec<u8> {
    let c = compute();
    pdf::sheet(&c, &sheet_blank(24, copy, None, "mainnet", 2)).expect("a PDF")
}

/// Invariant: A blank template for words alone has the numbered word lines and no SeedQR grid.
/// Regression: The grid is drawn whatever the sheet's copy line says.
/// Owner: domain
#[test]
fn words_only_has_the_word_lines_and_no_grid() {
    let p = make(BlankCopy::Words);
    assert_eq!(count(&p, b"(24) Tj"), 1);
    // The numbers beside the grid, and its squares.
    assert_eq!((count(&p, b"(25) Tj"), count(&p, SQUARE)), (0, 0));
}

/// Invariant: A blank template for a SeedQR alone has the grid and no word lines.
/// Regression: The word lines are drawn whatever the sheet's copy line says.
/// Owner: domain
#[test]
fn seedqr_only_has_the_grid_and_no_word_lines() {
    let p = make(BlankCopy::SeedQr);
    assert_eq!(count(&p, b"(24) Tj"), 0);
    assert_eq!(count(&p, b"(25) Tj"), 2);
    assert!(count(&p, SQUARE) > 0);
}

/// Invariant: A blank template for both has the word lines and the grid, as a sheet without a copy line does.
/// Regression: A sheet file without a copy line is read as words alone.
/// Owner: domain
#[test]
fn both_has_both_and_so_does_a_file_without_a_copy_line() {
    let c = compute();
    let p = make(BlankCopy::Both);
    assert_eq!((count(&p, b"(24) Tj"), count(&p, b"(25) Tj")), (1, 2));
    let text = sheet_blank(24, BlankCopy::Both, None, "mainnet", 2);
    let without: String = text
        .lines()
        .filter(|l| !l.starts_with("copy:"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_eq!(pdf::sheet(&c, &without).unwrap(), p);
}

/// Invariant: Every page of a blank template says to print it at its true size, the page of spend paths included.
/// Regression: A page is added without the line, so a printer scales it and a grid filled in on it cannot be read.
/// Owner: domain
#[test]
fn every_page_says_to_print_at_actual_size() {
    let line = pdf::pdf_text(EN.pdf_print_actual_size);
    for copy in BlankCopy::ALL {
        let sheet = sheet_blank(24, copy, None, "mainnet", 2) + "paths: blank\n";
        let p = pdf::sheet(&compute(), &sheet).expect("a PDF");
        assert_eq!(pages(&p), 3);
        assert_eq!(count(&p, &line), 3);
    }
}

/// Invariant: A wallet's name, shape or path on a blank template stays on its own line, whatever it holds.
/// Regression: A name holding a line break writes a path line of its own, and the sheet prints that path.
/// Owner: domain
#[test]
fn a_line_break_in_a_wallet_value_adds_no_line_to_the_sheet() {
    let wallet = BlankWallet {
        name: "Savings\npath: 0'/0'/9'",
        shape: "one key\r\nnetwork: testnet",
        paths: &["84'/0'/0'\nname: other"],
    };
    let text = sheet_blank(24, BlankCopy::Words, Some(wallet), "Mainnet", 2);
    let starting = |key: &str| text.lines().filter(|l| l.starts_with(key)).count();
    assert_eq!(
        (starting("path:"), starting("network:"), starting("name:")),
        (1, 1, 1)
    );
    assert!(text.contains("network: mainnet\n"));
    assert!(text.contains("path: m/84'/0'/0' name: other\n"));
}

/// Invariant: A wallet's blank template says each path its keys are taken at once, in the order of the keys.
/// Regression: A path two keys share is said twice, or one that starts as another does is left out.
/// Owner: domain
#[test]
fn a_path_two_keys_share_is_said_once() {
    let wallet = BlankWallet {
        name: "Savings",
        shape: "2 of 3",
        paths: &["48'/0'/0'/2'", "48'/0'/0'", "48'/0'/0'/2'"],
    };
    let text = sheet_blank(24, BlankCopy::Words, Some(wallet), "mainnet", 2);
    assert!(
        text.contains("path: m/48'/0'/0'/2', m/48'/0'/0'\n"),
        "{text}"
    );
}
