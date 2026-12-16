//! The vault files of Files that no open vault came from, for what a Lock or a power-off says of
//! them (`docs/VAULT.md` §6; `main`'s `kept_wiped_now`, which listed every vault file seen with
//! its currency). Each file's bytes are read once when it comes, to take their SHA-256 (`main`'s
//! `Item::sha`, taken as a file came in); from it the stick its bytes are on and the name the app
//! remembers its vault by are found.

use faraday_kernel::session::{FileKind, ReadFile};
use faraday_kernel::vaults::FileKept;
use faraday_kernel::{Ctx, Effects, FileId, Public};
use faraday_port::bytes::Bytes;

use crate::{Msg, Out, State};

/// The SHA-256 of each vault file of Files, by its handle: `None` while its read is out.
#[derive(Default, Public)]
pub(crate) struct FileShas(Vec<(FileId, Option<[u8; 32]>)>);

impl FileShas {
    /// A lookup. The SHA-256 of `file`, once read.
    pub(crate) fn of(&self, file: FileId) -> Option<[u8; 32]> {
        self.0.iter().find(|(f, _)| *f == file)?.1
    }
}

/// Each vault file of Files not read yet is asked of the session, once; a file gone from Files is
/// forgotten.
pub(crate) fn ask(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let session = cx.view.session;
    let files: Vec<FileId> = session
        .outbox()
        .iter()
        .chain(session.inbox())
        .filter(|f| f.kind == FileKind::Vault)
        .map(|f| f.id)
        .collect();
    state.file_shas.0.retain(|(id, _)| files.contains(id));
    let mut fx = Effects::none();
    for id in files {
        if state.file_shas.0.iter().any(|(f, _)| *f == id) {
            continue;
        }
        state.file_shas.0.push((id, None));
        fx = fx.change(ReadFile(id), id, Msg::FileHashed);
    }
    fx
}

/// Costs a SHA-256 over the file's bytes. The session's answer to a vault file's read: its hash is
/// kept while the file is still in Files; a refused read keeps none, and the file reads as no
/// stick's.
pub(crate) fn hashed(
    state: &mut State,
    file: FileId,
    done: Result<Bytes, faraday_keys::Refusal>,
    cx: &Ctx<'_>,
) {
    let sha = done
        .ok()
        .map(|b| faraday_crypto::sha256_whole(cx.compute, b.expose()));
    if let Some(at) = state.file_shas.0.iter_mut().find(|(f, _)| *f == file) {
        at.1 = sha;
    }
}

/// Reads each vault file no open vault came from, in Files' order (the Outbox first), with where
/// its bytes stand. Called where Files, a vault or a stick can have changed.
pub(crate) fn refresh(state: &mut State, cx: &Ctx<'_>) {
    let session = cx.view.session;
    let open = &state.open.sources;
    let outbox = session.outbox().iter().map(|f| (f, true));
    let inbox = session.inbox().iter().map(|f| (f, false));
    state.files_kept = outbox
        .chain(inbox)
        .filter(|(f, _)| f.kind == FileKind::Vault && !open.contains(&f.id))
        .map(|(f, outbox)| {
            let sha = state
                .file_shas
                .0
                .iter()
                .find(|(id, _)| *id == f.id)
                .and_then(|(_, sha)| *sha);
            let remembered = sha.and_then(|sha| {
                state
                    .summaries
                    .all()
                    .iter()
                    .find(|s| s.copies.contains(&sha))
                    .map(|s| s.name.clone())
            });
            FileKept {
                file: f.id,
                name: remembered.unwrap_or_else(|| f.name.clone()),
                outbox,
                on_stick: sha.and_then(|sha| state.on_stick.label(&sha)).cloned(),
            }
        })
        .collect();
}
