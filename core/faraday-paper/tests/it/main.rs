//! faraday-paper's integration tests, one module per subject (`docs/spec/07-tests.md` §2.6).

use faraday_crypto::work::Compute;

mod blank;
mod build;
mod codex32;
mod edid;
mod hostile;
mod sheet;

/// A token for the sheets these tests make, counting nothing.
#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-paper's tests, which cannot reach faraday-core's testkit"
)]
fn compute() -> Compute {
    Compute::unchecked()
}

/// How often `s` is in a PDF this writer made.
fn count(pdf: &[u8], s: &[u8]) -> usize {
    pdf.windows(s.len()).filter(|w| *w == s).count()
}

/// The pages of a PDF this writer made.
fn pages(pdf: &[u8]) -> usize {
    count(pdf, b"/Type /Page /Parent")
}

/// Every string a PDF this writer made shows, in order, as its bytes.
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
