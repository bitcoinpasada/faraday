//! What waits for the person that other owners hold, worked out once for Home's lead and the
//! session pane's Waiting band (`docs/SESSION-PANE.md` §1, `main`'s `home_jobs`): the frame asks
//! each owner for its fact and hands the whole to the pages that draw it.

use faraday_kernel::session::{Jobs, Written};
use faraday_kernel::{FileId, View};
use faraday_text::Text;

use crate::State;

impl State {
    /// The jobs the owners of the spend, the import, the last write, the vaults and the sticks
    /// hold, as the frame hands them to Home and the session pane.
    #[must_use]
    pub fn jobs(&self, view: &View<'_>) -> Jobs {
        use faraday_kernel::session::FileKind;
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
            .filter_map(|f| faraday_files_area::row_button(view, f).map(|(_, words)| (f.id, words)))
            .collect();
        Jobs {
            spend,
            import: self.files.import_label().cloned(),
            written,
            locked,
            changed: changed_vault(view),
            stick,
            progress: self.resumable(),
            buttons,
        }
    }
}

/// The first open vault with changes a seal would write whose file a stick is known to hold as it
/// was: written there or read from it, and changed since (`main`'s `vault_changed`).
fn changed_vault(view: &View<'_>) -> Option<Text> {
    let vaults = view.vaults;
    let unsealed = vaults.unsealed();
    let sources: &[FileId] = vaults.open_sources();
    vaults
        .open_names()
        .iter()
        .zip(sources)
        .find(|(name, file)| unsealed.contains(name) && vaults.file_on_stick(**file).is_some())
        .map(|(name, _)| name.clone())
}
