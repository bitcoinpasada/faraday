use faraday_kernel::{AtLock, Carried, Ctx, Feature, FileId, Underway, Waiting};
use faraday_text::Text;

/// The Rename popup of a file waiting for the stick: its name before the extension, typed. The
/// extension stays as it is. A file's name is no secret; a lock loses what was typed.
#[derive(AtLock)]
pub(crate) struct Renaming {
    #[lock(public)]
    pub(crate) file: FileId,
    #[lock(session)]
    pub(crate) stem: faraday_text_field::Plain,
    #[lock(public)]
    pub(crate) ext: Text,
    /// The session's words for why it did not take the name, until the name changes.
    #[lock(session)]
    pub(crate) refused: Option<Text>,
    /// A name being typed is something a lock loses for as long as the popup is up.
    #[lock(session)]
    pub(crate) underway: Underway,
}

/// The Details sheet of a file: what its read gave, the size and SHA-256 of the whole file (never
/// the bytes, which are dropped as the answer is taken). Nothing of it is secret.
#[derive(AtLock)]
pub(crate) struct Detailing {
    #[lock(public)]
    pub(crate) file: FileId,
    #[lock(public)]
    pub(crate) size: Option<u64>,
    #[lock(public)]
    pub(crate) sha: Option<[u8; 32]>,
    /// The session's words for why the file was not read.
    #[lock(session)]
    pub(crate) why: Option<Text>,
}

/// What the file rows' menus hold between presses: the menu open, the rename in progress and the
/// details shown, each by the file's handle, and the other sheets of a file. At most one is up.
#[derive(AtLock)]
pub(crate) struct Menus {
    #[lock(public)]
    pub(crate) menu: Option<FileId>,
    #[lock(session)]
    pub(crate) rename: Option<Renaming>,
    #[lock(session)]
    pub(crate) details: Option<Detailing>,
    /// The file whose menu was opened last, where the stick holds it as it is: its bytes are those
    /// the last write wrote under its name, as the session answered.
    #[lock(public)]
    pub(crate) as_written: Option<FileId>,
    /// The file whose menu was opened last, where it is a public key Faraday restores a GPG key
    /// for (`main`'s `restorable`), read as the menu opened.
    #[lock(public)]
    pub(crate) restores: Option<FileId>,
    /// The Outbox file whose Delete sheet is up: the hold asks the session to remove it.
    #[lock(public)]
    pub(crate) deleting: Option<FileId>,
    /// The Inbox file whose Add to vault sheet is up: its **Add to vault** sends it to the vault.
    #[lock(public)]
    pub(crate) adding: Option<FileId>,
    /// The sheet that makes a wallet of a seed or an account key of the Inbox, while it is up.
    #[lock(session)]
    pub(crate) potential: Option<crate::potential::Potential>,
    /// The waits of that sheet while none is up, their counts carried from one to the next.
    #[lock(session)]
    pub(crate) waits: crate::potential::Waits,
    /// The spend open on Spend's page, as the device last told it (`Msg::Spending`).
    #[lock(public)]
    pub(crate) spend: Option<faraday_kernel::session::SpendOpen>,
    /// The rename the session has been asked and not answered.
    #[lock(session)]
    pub(crate) waiting: Waiting,
    /// The read of a file for Details the session has been asked and not answered: its own
    /// counter, so an answer of one kind never ends the other's wait (A25).
    #[lock(session)]
    pub(crate) reading: Waiting,
}

impl Menus {
    fn new() -> Menus {
        Menus {
            menu: None,
            rename: None,
            details: None,
            as_written: None,
            restores: None,
            deleting: None,
            adding: None,
            potential: None,
            waits: Default::default(),
            spend: None,
            waiting: Waiting::default(),
            reading: Waiting::default(),
        }
    }

    /// Everything shut: the menu, the popup and the sheet, and an answer awaited is dropped when
    /// it comes.
    pub(crate) fn close(&mut self) {
        self.menu = None;
        self.rename = None;
        self.details = None;
        self.deleting = None;
        self.adding = None;
        if let Some(sheet) = self.potential.take() {
            self.waits = sheet.into_waits();
        }
        self.waiting.forget();
        self.reading.forget();
    }

    /// Whether any of them is up for this file.
    pub(crate) fn is_for(&self, id: FileId) -> bool {
        self.menu == Some(id)
            || self.deleting == Some(id)
            || self.adding == Some(id)
            || self
                .potential
                .as_ref()
                .is_some_and(|p| p.files.contains(&id))
            || self.details.as_ref().is_some_and(|d| d.file == id)
            || self.rename.as_ref().is_some_and(|r| r.file == id)
    }
}

/// The area's state.
#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    pub(crate) boot_import: faraday_boot_import::State,
    #[lock(kept)]
    pub(crate) stick_visit: faraday_stick_visit::State,
    #[lock(kept)]
    pub(crate) zeroing: faraday_zeroing::State,
    #[lock(session)]
    pub(crate) menus: Menus,
    #[lock(session)]
    pub(crate) loader: crate::inbox_load::Loader,
    /// The wallets the session held as the boot import's files came in, while its vaults wait: any
    /// other at its end came with the import.
    #[lock(public)]
    pub(crate) wallets_before: Option<Vec<faraday_kernel::WalletId>>,
    /// What the Add a key a stick's visit began from was begun for, for the key file the pull
    /// loads.
    #[lock(public)]
    pub(crate) key_for: crate::msg::KeyFor,
    /// The Found panel's load of a seed several files make together, while one runs.
    #[lock(session)]
    pub(crate) together: crate::together_load::TogetherLoad,
    /// Which card one column shows under its tabs: On the stick, else In Faraday (F328 point 1).
    /// A stick arriving and the boot import's list going up bring On the stick forward, the last
    /// stick going brings In Faraday; it is kept while Files is left and come back to.
    #[lock(public)]
    pub(crate) stick_tab: bool,
    /// How many sticks were in, or attached and not read, at the last look.
    #[lock(public)]
    pub(crate) sticks: usize,
}

impl State {
    /// Every child started from what the last build carried; what a child's start tells is
    /// nothing yet.
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> State {
        State {
            boot_import: <faraday_boot_import::BootImport as Feature>::start(carried, cx).0,
            stick_visit: <faraday_stick_visit::StickVisit as Feature>::start(carried, cx).0,
            zeroing: <faraday_zeroing::Zeroing as Feature>::start(carried, cx).0,
            menus: Menus::new(),
            loader: Default::default(),
            wallets_before: None,
            together: Default::default(),
            key_for: crate::msg::KeyFor::default(),
            stick_tab: sticks_in(&cx.view) > 0,
            sticks: sticks_in(&cx.view),
        }
    }

    /// The vault file the last stick's pull unlocks (`main`'s `visit_unlocks`): the first that is
    /// locked and was sealed for the visit, one waiting for the stick in the Outbox, or one the
    /// last write wrote, with the name Files shows it under. The vault owner reads which are open.
    #[must_use]
    pub fn unlock_at_pull(&self, view: &faraday_kernel::View<'_>) -> Option<(FileId, Text)> {
        use faraday_kernel::session::FileKind;
        use faraday_kernel::vaults::FileIs;
        let session = view.session;
        let outbox = session.outbox().iter().map(|f| (true, f));
        let inbox = session.inbox().iter().map(|f| (false, f));
        outbox
            .chain(inbox)
            .filter(|(_, f)| f.kind == FileKind::Vault)
            .filter(|(out, f)| *out || self.stick_visit.wrote(f.name.as_str()))
            .find(|(_, f)| view.vaults.file_is(f.id) == FileIs::Locked)
            .map(|(_, f)| (f.id, f.name.clone()))
    }

    /// Whether one column shows On the stick under its tabs, else In Faraday.
    #[must_use]
    pub fn stick_tab(&self) -> bool {
        self.stick_tab
    }

    /// Whether the boot import's list is up on the page, in the place of the stick's own card:
    /// the stick it lists is not visited while it stands (F328 point 7).
    #[must_use]
    pub fn import_up(&self) -> bool {
        self.boot_import.tile_up()
    }

    /// Whether the boot import waits for Import to be pressed, its list up or put off by Later.
    #[must_use]
    pub fn import_waits(&self) -> bool {
        self.boot_import.listing()
    }

    /// The label of the stick the boot import waits on, put off or begun: Home's job "Import from
    /// {stick}" (`main`'s `home_jobs`).
    #[must_use]
    pub fn import_label(&self) -> Option<&faraday_text::Text> {
        self.boot_import.label()
    }

    /// The last write of this power-on, for Home's job "Written to {stick}".
    #[must_use]
    pub fn last_write(&self) -> Option<&faraday_stick_visit::Receipt> {
        self.stick_visit.last_write()
    }

    /// A look at the sticks: one more than before brings On the stick forward, the last one going
    /// brings In Faraday; with none in before and none now, the tab the person chose stays. Whether
    /// one came.
    pub(crate) fn follow_sticks(&mut self, view: &faraday_kernel::View<'_>) -> bool {
        let now = sticks_in(view);
        let came = now > self.sticks;
        if came {
            self.stick_tab = true;
        } else if now == 0 && self.sticks > 0 {
            self.stick_tab = false;
        }
        self.sticks = now;
        came
    }
}

/// The sticks in: those listed, or one attached and not read.
fn sticks_in(view: &faraday_kernel::View<'_>) -> usize {
    let sticks = &view.facts.sticks;
    sticks.listed.len().max(usize::from(sticks.attached))
}
