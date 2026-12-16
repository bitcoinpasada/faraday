//! What a file's row In Faraday says beside its name.

use faraday_app_test::{TestView, texts_of};
use faraday_kernel::session::FileKind;
use faraday_kernel::vaults::{FileIs, Standing};
use faraday_kernel::{Carried, Edits, Feature, FileId};
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_present::Drawn;

use super::{Outboxing, a_stick, outbox_file};
use crate::{Body, Files, FilesPress, Page, Press, body};

/// The vault owner with these files' vaults open, each as it stands.
struct Open(OpenVaults, Vec<FileId>, Vec<Standing>);

impl faraday_kernel::vaults::Read for Open {
    fn open(&self) -> &OpenVaults {
        &self.0
    }
    fn current(&self) -> Option<VaultId> {
        None
    }
    fn edits(&self) -> Edits {
        Edits::NONE
    }
    fn open_sources(&self) -> &[FileId] {
        &self.1
    }
    fn standings(&self) -> &[Standing] {
        &self.2
    }
    fn file_is(&self, file: FileId) -> FileIs {
        if self.1.contains(&file) {
            FileIs::Open { unloaded: 0 }
        } else {
            FileIs::Locked
        }
    }
}

/// Invariant: With a stick in and with none, a vault file waiting for the stick whose vault is open says its unsaved changes, that Lock seals it and that it is written after Lock; a locked one says so and is ready, an unprotected secret is said as one, and an open vault's file from the stick reads open.
/// Regression: The Outbox said nothing of where its files stand, and with a stick in an open vault read locked (main ee9b0bceb)
/// Owner: app
#[test]
fn a_files_row_says_where_an_open_vault_stands_with_a_stick_in_or_not() {
    let plain = || TestView::device().with_inbox_file("in.kdbx", FileKind::Vault);
    let stick = || a_stick("sdb1", false, &[]);
    for view in [plain(), plain().with_sticks(vec![stick()])] {
        let view = view.with_seeded();
        let session = Outboxing {
            inner: view.ctx().view.session,
            outbox: vec![
                outbox_file(1, "two.kdbx", FileKind::Vault, false),
                outbox_file(2, "none.kdbx", FileKind::Vault, false),
                outbox_file(3, "shut.kdbx", FileKind::Vault, false),
                outbox_file(4, "seed.txt", FileKind::Words, true),
            ],
        };
        let from_stick = view.ctx().view.session.inbox()[0].id;
        let changed = Standing {
            changed: true,
            changes: 2,
            ..Standing::default()
        };
        let vaults = Open(
            OpenVaults::default(),
            vec![FileId::minted(1), FileId::minted(2), from_stick],
            vec![changed, Standing::default(), Standing::default()],
        );
        let mut cx = view.ctx();
        cx.view.session = &session;
        cx.view.vaults = &vaults;
        let mut state = Files::start(&mut Carried::empty(), &cx).0;
        let _ = super::press(&mut state, &view, FilesPress::Tab(false));
        let texts = view.showing(|_, show| {
            let page = body(&state, Page::Files, &cx.view, show);
            texts_of((1280, 2000), |ui| {
                <Body<'_> as Drawn<Press>>::draw(&page, ui)
            })
        });
        // The longest line takes two.
        let unsaved = "Vault, open · 2 unsaved changes · sealed and locked at Lock";
        assert!(texts.join(" ").contains(unsaved), "{texts:?}");
        let count = |line: &str| texts.iter().filter(|t| *t == line).count();
        for (line, n) in [
            ("Vault, open · sealed and locked at Lock", 1),
            ("Written after Lock", 2),
            ("Vault, locked", 1),
            ("Ready", 1),
            ("Unprotected", 1),
            ("Vault, open", 1),
        ] {
            assert_eq!(count(line), n, "{line}: {texts:?}");
        }
    }
}
