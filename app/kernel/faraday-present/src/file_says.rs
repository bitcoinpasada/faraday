//! What a file's row In Faraday says beside its name, the one wording of Files' lists with a
//! stick in and with none (`main`'s `out_state` and `visit_inbox_tag`): its line, and where it
//! stands in its colour.

use faraday_kernel::View;
use faraday_kernel::session::{FileKind, FileView};
use faraday_kernel::vaults::FileIs;
use faraday_organisms::Role;
use faraday_strings::Strings;
use faraday_text::Text;

/// What an Outbox file's row says.
pub struct OutboxSays {
    /// What the file is, or the state of the vault open from it.
    pub line: Text,
    /// Where it stands, and the colour that says it in.
    pub tag: (&'static str, Role),
    /// A key's backup holds it back: it is not written yet.
    pub held: bool,
}

/// What the row of Outbox file `file`, called `kind` by its kind, says. A vault open now from the
/// file says its unsaved changes and that Lock seals it: the file is the copy sealed before it
/// was opened.
#[must_use]
pub fn outbox(
    view: &View<'_>,
    s: &'static Strings,
    file: &FileView,
    kind: &'static str,
) -> OutboxSays {
    let sources = view.vaults.open_sources();
    let open = sources.iter().position(|f| *f == file.id);
    let line = match open {
        Some(i) => open_vault(view, s, i),
        None => Text::of(kind),
    };
    let held = view.facts.held_files.holds(&file.name);
    let tag = if held && file.kind == FileKind::Message {
        // A signed message waits for its key's backup, not in a backup itself.
        (s.message_waits_backup, Role::OnSurfaceVariant)
    } else if held {
        (s.backup_flow_in_the_backup, Role::OnSurfaceVariant)
    } else if file.secret {
        (s.files_unprotected, Role::Error)
    } else if open.is_some() {
        (s.files_written_after, Role::Primary)
    } else {
        (s.files_ready, Role::Ok)
    };
    OutboxSays { line, tag, held }
}

/// The line of the open vault at `i`: how many unsaved changes it holds, and that Lock seals it,
/// which with changes it does only once the session is seeded.
fn open_vault(view: &View<'_>, s: &'static Strings, i: usize) -> Text {
    let changes = view
        .vaults
        .standings()
        .get(i)
        .filter(|at| at.changed)
        .map_or(0, |at| at.changes);
    if changes == 0 {
        return Text::of(s.files_vault_open_sealed);
    }
    let line = if view.session.seeded() {
        s.files_vault_open_unsaved
    } else {
        s.vault_open_unsaved
    };
    let noun = if changes == 1 {
        s.vault_change
    } else {
        s.vault_changes
    };
    Text::fill(line, &[&Text::num(u64::from(changes)), noun])
}

/// What the row of Inbox file `file`, called `kind` by its kind, says: its line, which tells a
/// vault open now from the file from a locked one, and who may read it, in its colour.
#[must_use]
pub fn inbox(
    view: &View<'_>,
    s: &'static Strings,
    file: &FileView,
    kind: &'static str,
) -> (&'static str, (&'static str, Role)) {
    let vault = file.kind == FileKind::Vault;
    let open = vault && matches!(view.vaults.file_is(file.id), FileIs::Open { .. });
    let tag = if file.secret {
        (s.visit_inbox_tag_secret, Role::Error)
    } else if vault {
        (s.visit_inbox_tag_sealed, Role::Ok)
    } else {
        (s.visit_inbox_tag_public, Role::OnSurfaceVariant)
    };
    (if open { s.kind_name_vault_open } else { kind }, tag)
}
