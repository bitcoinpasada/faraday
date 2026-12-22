//! What the Inbox's files give together, as the Files page lists it above the files: the
//! wallets they describe that are not loaded (Load the wallet), the seeds they make that no
//! wallet names and the account keys no wallet uses (Make a wallet), and a seed several files
//! make only together (Load). What it shows is the session owner's `Found` (`main`'s
//! `inbox_panel`), worked out when files, wallets or keys change and read here by file handle; a
//! press asks for the offer of the first file that gives the row, as the file's own menu does.

use faraday_bip::keys::Fingerprint;
use faraday_kernel::{FileId, View};
use faraday_strings::EN;
use faraday_text::Text;

use crate::Offer;

/// One row of the panel: what it is called, what is said of it, and the offer a press makes.
pub(crate) struct Row {
    pub(crate) name: Text,
    pub(crate) line: Text,
    /// What a press asks for; a row with none is listed and not pressed.
    pub(crate) offer: Option<Offer>,
}

fn first(files: &[FileId]) -> Option<FileId> {
    files.first().copied()
}

/// Whether a row of the panel loads the wallet that wallet file `file` describes.
pub(crate) fn loads(view: &View<'_>, file: FileId) -> bool {
    let wallets = &view.session.found().wallets;
    wallets
        .iter()
        .any(|w| w.loaded.is_none() && w.files.contains(&file))
}

/// A fingerprint as eight hex digits.
fn hex(fp: Fingerprint) -> Text {
    Text::formatted(format_args!(
        "{:02x}{:02x}{:02x}{:02x}",
        fp.0[0], fp.0[1], fp.0[2], fp.0[3]
    ))
}

/// The rows, in `main`'s order: wallets not loaded, then seeds no wallet names, then the keys.
pub(crate) fn rows(view: &View<'_>) -> Vec<Row> {
    let found = view.session.found();
    let mut rows = Vec::new();
    for w in found.wallets.iter().filter(|w| w.loaded.is_none()) {
        let Some(file) = first(&w.files) else {
            continue;
        };
        let n = w.keys.len();
        let more = if w.files.len() > 1 {
            let said = Text::fill(
                EN.inbox_panel_files_agree,
                &[&Text::num(w.files.len() as u64)],
            );
            Text::formatted(format_args!(" {}", said.as_str()))
        } else {
            Text::new()
        };
        rows.push(Row {
            name: w.name.clone(),
            line: Text::fill(
                EN.inbox_panel_of_here,
                &[
                    &w.shape,
                    &Text::num(w.seeds_here as u64),
                    &Text::num(n as u64),
                    &Text::of(if n == 1 {
                        EN.inbox_panel_key
                    } else {
                        EN.inbox_panel_keys
                    }),
                    &more,
                ],
            ),
            offer: Some(Offer::LoadWallet(file)),
        });
    }
    for s in found.potential() {
        let Some(file) = s.files().next() else {
            continue;
        };
        rows.push(Row {
            name: s.label.clone(),
            line: hex(s.fingerprint),
            // A seed one file makes is made a wallet of by that file. A words file with its
            // passphrase file, or the parts of a split seed, are listed once and load together:
            // every file read, then one key (`together_load`); a seed loaded already offers
            // nothing.
            offer: if s.files().count() == 1 {
                Some(Offer::MakeWallet(file))
            } else {
                (!s.loaded).then_some(Offer::LoadTogether(file))
            },
        });
    }
    for x in &found.xpubs {
        if x.files.is_empty() {
            continue;
        }
        rows.push(Row {
            name: hex(x.fingerprint),
            line: x.path.clone(),
            // `main` makes a watch-only wallet of the key on its Potential sheet, a page not built
            // here; the file's own Use the key opens Make a new wallet, another thing.
            offer: None,
        });
    }
    // Backups short of their parts, and pairs not tried: one line each, after the rest.
    for line in &found.waiting {
        rows.push(Row {
            name: Text::of(EN.inbox_panel_not_complete),
            line: line.clone(),
            offer: None,
        });
    }
    // A row whose feature is not built is listed, and offers nothing.
    for row in &mut rows {
        row.offer = row.offer.filter(|o| o.routed());
    }
    rows
}
