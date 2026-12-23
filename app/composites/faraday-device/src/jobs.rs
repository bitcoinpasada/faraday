//! What waits for the person that other owners hold, worked out once for Home's lead and the
//! session pane's Waiting band (`docs/SESSION-PANE.md` §1, `main`'s `home_jobs`): the frame asks
//! each owner for its fact and hands the whole to the pages that draw it.

use faraday_kernel::session::{FileKind, FileMenu, Jobs, Written};
use faraday_kernel::vaults::{Currency, Wrote, currency};
use faraday_kernel::{FileId, View};
use faraday_text::Text;
use faraday_wallets_area::{BackupsReceipt, BackupsVisit};

use crate::State;

impl State {
    /// The jobs the owners of the spend, the import, the last write, the vaults and the sticks
    /// hold, as the frame hands them to Home and the session pane.
    #[must_use]
    pub fn jobs(&self, view: &View<'_>) -> Jobs {
        let session = view.session;
        let spend = self.signing.spending().map(|under| {
            let source = self
                .signing
                .spend_open()
                .map_or_else(|| Text::of(""), |open| open.source);
            (under, source)
        });
        let written = self.files.last_write().map(|r| Written {
            label: r.label.clone(),
            names: r.files.iter().map(|f| f.name.clone()).collect(),
        });
        // Each vault file no open vault came from, in the order Files lists them.
        let locked = session
            .inbox()
            .iter()
            .chain(session.outbox())
            .filter(|f| f.kind == FileKind::Vault)
            .filter(|f| view.vaults.file_is(f.id) == faraday_kernel::vaults::FileIs::Locked)
            .map(|f| (f.id, f.name.clone()))
            .collect();
        // A stick waiting unvisited is a job while nothing secret is held.
        let holds = &view.facts.holds;
        let stick = (!holds.kept && !holds.typed)
            .then(|| {
                view.facts
                    .sticks
                    .listed
                    .iter()
                    .find(|s| !self.sticks_seen.contains(&s.id))
                    .map(|s| s.label.clone())
            })
            .flatten();
        let buttons = session
            .inbox()
            .iter()
            .filter(|f| !matches!(f.kind, FileKind::Psbt | FileKind::Vault))
            .filter_map(|f| {
                faraday_files_area::row_button(&self.files, view, f).map(|(_, words)| (f.id, words))
            })
            .collect();
        let menus = session
            .inbox()
            .iter()
            .map(|f| FileMenu {
                id: f.id,
                // A vault file's line says whether its vault stands open, as its card does.
                kind: Text::of(
                    if f.kind == FileKind::Vault && view.vaults.open_sources().contains(&f.id) {
                        faraday_strings::EN.vault_open_button
                    } else {
                        faraday_files_area::kind_words(f.kind)
                    },
                ),
                offers: faraday_files_area::menu(&self.files, view, f)
                    .into_iter()
                    .map(|(_, words)| words)
                    .collect(),
            })
            .collect();
        Jobs {
            spend,
            import: self.files.import_label().cloned(),
            written,
            locked,
            changed: changed_vault(view, self.files.last_write()),
            stick,
            progress: self.resumable(),
            buttons,
            menus,
        }
    }
}

/// Each vault file of Files and where it stands against what was written to a stick, by the one
/// rule (`vaults::currency`), from the hashes taken when the files came in.
pub(crate) fn vault_files(
    view: &View<'_>,
    receipt: Option<&faraday_stick_visit::Receipt>,
) -> Vec<(FileId, Currency)> {
    let (session, vaults) = (view.session, view.vaults);
    let standings = vaults.standings();
    session
        .inbox()
        .iter()
        .map(|f| (f, false))
        .chain(session.outbox().iter().map(|f| (f, true)))
        .filter(|(f, _)| f.kind == FileKind::Vault)
        .map(|(f, outbox)| {
            // Every copy of an open vault with changes is behind it, not only the file it was
            // opened from.
            let changed = vaults
                .open_at(f.id)
                .and_then(|i| standings.get(i))
                .is_some_and(|s| s.changed);
            let sha = vaults.file_sha(f.id);
            let wrote = receipt.and_then(|r| {
                let written = r
                    .files
                    .iter()
                    .find(|w| w.failed.is_none() && w.name.as_str() == f.name.as_str())?;
                Some(Wrote {
                    label: &r.label,
                    same: sha.is_some() && sha == written.sha.map(|s| s.0),
                })
            });
            let on_stick = vaults.file_on_stick(f.id);
            (f.id, currency(changed, outbox, wrote, on_stick))
        })
        .collect()
}

/// The first vault file changed since it was written, by the name it goes by (`main`'s
/// `vault_changed`, Home's lead rule 6), of [`vault_files`]. The file's name is its open vault's,
/// else the one the app remembers its vault by, else the file's.
pub(crate) fn changed_vault(
    view: &View<'_>,
    receipt: Option<&faraday_stick_visit::Receipt>,
) -> Option<Text> {
    let (session, vaults) = (view.session, view.vaults);
    let (id, _) = vault_files(view, receipt)
        .into_iter()
        .find(|(_, stands)| *stands == Currency::Changed)?;
    let open = vaults.open_at(id);
    let remembered = vaults.files_kept().iter().find(|k| k.file == id);
    let file = || {
        let mut all = session.inbox().iter().chain(session.outbox());
        all.find(|f| f.id == id).map(|f| f.name.clone())
    };
    open.and_then(|i| vaults.open_names().get(i))
        .cloned()
        .or_else(|| remembered.map(|k| k.name.clone()))
        .or_else(file)
}

impl State {
    /// What the last stick visit left, for the Backups page ([`visit_of`]).
    pub(crate) fn visit(&self, view: &View<'_>) -> BackupsVisit {
        visit_of(view, self.files.last_write())
    }
}

/// What a stick visit whose write left `receipt` tells the Backups page: the files it wrote, those
/// that failed left out, and where each vault file stands.
pub(crate) fn visit_of(
    view: &View<'_>,
    receipt: Option<&faraday_stick_visit::Receipt>,
) -> BackupsVisit {
    BackupsVisit {
        receipt: receipt.map(|r| BackupsReceipt {
            label: r.label.clone(),
            time: r.at,
            files: r
                .files
                .iter()
                .filter(|f| f.failed.is_none())
                .map(|f| (f.name.clone(), true))
                .collect(),
        }),
        files: vault_files(view, receipt),
    }
}
