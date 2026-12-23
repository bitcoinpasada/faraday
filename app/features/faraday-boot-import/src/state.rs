//! What the boot import holds: the listing of the boot stick and what became of each file, the
//! files Import read (secret, wiped as they drop), the vaults waiting for their Unlock, the
//! codes waiting for their answer and the passphrase being typed.

use faraday_kernel::session::FileKind;
use faraday_kernel::{AtLock, Underway, plain_at_lock};
use faraday_pass_field as pass;
use faraday_port::Failure;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_port::storage::{StickId, StickInfo};
use faraday_scan_part::Note;

use crate::kind::{free_name, is_settings, stem, stick_kind};

/// Why a file Import asked for was not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    /// The stick went before the file was answered.
    Gone,
    /// The read failed.
    Failed(Failure),
    /// A vault file this computer has not the memory to read: it needs this many MiB and has
    /// this many free.
    Memory { need: u32, free: u32 },
    /// A vault file over 4 MiB, and the computer does not say what it has free.
    MemoryUnknown,
}

/// Why a picture's codes gave nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unread {
    /// A code was read whole and is none of the kinds Files takes.
    NotAPsbt,
    /// What the scan part last said of them: a transfer short of its parts, a code refused.
    Noted(Note),
}

/// What a picture's codes came to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Said {
    /// How many codes the picture held.
    pub(crate) codes: usize,
    /// What each code that is in reads as, in their order.
    pub(crate) kinds: Vec<FileKind>,
    /// Why none is in, where the reading said it.
    pub(crate) why: Option<Unread>,
}

/// Where one file of the boot stick stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Staged {
    /// Listed by its name and size alone: nothing of it read.
    Listed,
    /// Ticked when Import was pressed, and asked for; not answered yet.
    Reading,
    /// Read into memory, and what its contents are.
    Read(FileKind),
    /// A vault, read.
    Vault,
    /// A picture whose codes were read.
    Codes(Said),
    /// A kind Faraday does not read: listed, not read.
    NotRead,
    /// The read failed, or the stick went before it was answered.
    Failed(Why),
}

/// One file of the boot stick.
#[derive(Clone, Debug)]
pub(crate) struct StagedFile {
    /// The number its name was given when the list was made, never given to another: a press
    /// names the file by it, not by its place.
    pub(crate) id: u32,
    pub(crate) name: Text,
    pub(crate) size: u64,
    /// Whether the listing found it a vault, told by its contents.
    pub(crate) vault: bool,
    pub(crate) state: Staged,
}

plain_at_lock!(StagedFile);

/// What a file read holds, kept beside it: a kind names no secret, so a lock has nothing of it to
/// wipe (the file's bytes are the `Bytes` beside it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Contents(pub(crate) FileKind);

plain_at_lock!(Contents);

/// A file Import read, held until every file asked for is answered.
#[derive(AtLock)]
pub(crate) struct Held {
    #[lock(session)]
    pub(crate) name: Text,
    #[lock(typed)]
    pub(crate) bytes: Bytes,
    /// The file it came from, by its id.
    #[lock(session)]
    pub(crate) from: u32,
    /// The words of a seed a code held: a key waits in them.
    #[lock(session)]
    pub(crate) words: bool,
    /// What its contents are, as the one classifier reads them (a picture's words are words).
    #[lock(session)]
    pub(crate) kind: Contents,
}

/// A code waiting for its answer: a picture's text of 16 or 32 bytes that reads as a seed too.
#[derive(AtLock)]
pub(crate) struct Ask {
    #[lock(session)]
    pub(crate) name: Text,
    /// The code's bytes, wiped when answered.
    #[lock(typed)]
    pub(crate) code: Bytes,
    #[lock(session)]
    pub(crate) from: u32,
}

/// The boot stick's files, with what became of them.
#[derive(AtLock)]
pub(crate) struct Import {
    /// A lock loses the import, which is no secret.
    #[lock(session)]
    pub(crate) under: Underway,
    #[lock(session)]
    pub(crate) label: Text,
    #[lock(public)]
    pub(crate) stick: StickId,
    /// Every file on it but the settings file, in the stick's order.
    #[lock(session)]
    pub(crate) files: Vec<StagedFile>,
    /// The stick's files and sizes as last known, bar the settings file: what a stick coming
    /// back must hold.
    #[lock(session)]
    pub(crate) seen: Vec<(Text, u64)>,
    /// Whether the stick is in as of the last listing.
    #[lock(session)]
    pub(crate) in_stick: bool,
    /// Import was pressed: the ticked files were asked for, and the ticks are fixed.
    #[lock(session)]
    pub(crate) asked: bool,
    /// Which pressing of Import the answers are for: an answer of another is dropped.
    #[lock(session)]
    pub(crate) round: u32,
    /// The free memory was asked for, before the vault files are read, and not answered yet.
    #[lock(session)]
    pub(crate) memory: bool,
    /// What the files Import asked for read as.
    #[lock(typed)]
    pub(crate) items: Vec<Held>,
    /// Files the person unticked, by name: every other is ticked.
    #[lock(session)]
    pub(crate) skip: Vec<Text>,
    /// Once imported: the vaults brought in, by file name, each waiting for its Unlock or Cancel.
    #[lock(session)]
    pub(crate) unlocking: Option<Vec<Text>>,
    /// The vault offered was handed to the vault owner and not answered yet.
    #[lock(session)]
    pub(crate) trying: bool,
    /// The vault owner asks something of the vault offered over this page, so its field is not up.
    #[lock(session)]
    pub(crate) asking: bool,
    /// Why the vault offered stayed locked, said under its field; gone with the next try.
    #[lock(public)]
    pub(crate) error: Option<crate::Declined>,
}

/// A stick's files with their sizes, bar the settings file.
pub(crate) fn own_files(stick: &StickInfo) -> impl Iterator<Item = (&str, u64)> {
    stick
        .files
        .iter()
        .filter(|(n, _)| !is_settings(n))
        .map(|(n, s)| (n.as_str(), *s))
}

impl Import {
    /// The list of `boot`: every file but the settings file, none read.
    pub(crate) fn listed(boot: &StickInfo) -> Import {
        let mut import = Import {
            under: Underway,
            label: boot.label.clone(),
            stick: boot.id.clone(),
            files: Vec::new(),
            seen: Vec::new(),
            in_stick: true,
            asked: false,
            round: 0,
            memory: false,
            items: Vec::new(),
            skip: Vec::new(),
            unlocking: None,
            trying: false,
            asking: false,
            error: None,
        };
        for (name, size) in own_files(boot) {
            let id = u32::try_from(import.files.len()).unwrap_or(u32::MAX);
            import.files.push(StagedFile {
                id,
                name: Text::of(name),
                size,
                vault: boot.vaults.iter().any(|v| v.as_str() == name),
                state: if stick_kind(name).is_some() {
                    Staged::Listed
                } else {
                    Staged::NotRead
                },
            });
        }
        import.follow(boot);
        import
    }

    /// Whether `stick` holds the listing the import knows: its files, with their sizes, bar the
    /// settings file.
    pub(crate) fn lists(&self, stick: &StickInfo) -> bool {
        own_files(stick).eq(self.seen.iter().map(|(n, s)| (n.as_str(), *s)))
    }

    /// Takes `stick`'s listing as the one the import knows. A listed file that is gone from it,
    /// or is there at another size, leaves the list; a file the list did not have does not join.
    pub(crate) fn follow(&mut self, stick: &StickInfo) {
        self.seen = own_files(stick).map(|(n, s)| (Text::of(n), s)).collect();
        let seen = &self.seen;
        let here = |f: &StagedFile| seen.iter().any(|(n, s)| *n == f.name && *s == f.size);
        for f in self.files.iter().filter(|f| !here(f)) {
            self.skip.retain(|n| *n != f.name);
        }
        self.files.retain(here);
    }

    /// Whether the file is not unticked: every file is ticked until the person unticks it.
    pub(crate) fn ticked(&self, f: &StagedFile) -> bool {
        !self.skip.contains(&f.name)
    }

    /// A file is enabled while Import is not pressed and it is listed.
    pub(crate) fn enabled(&self, f: &StagedFile) -> bool {
        !self.asked && f.state == Staged::Listed
    }

    /// Drops the file named `name` (FAT names match whatever their case), and its tick, ahead of
    /// the next listing. Not once Import is pressed: the files are the import's then.
    pub(crate) fn drop_name(&mut self, name: &str) {
        if self.asked {
            return;
        }
        let at = |n: &str| faraday_fat::same_name(n, name);
        self.skip.retain(|n| !at(n));
        self.files.retain(|f| !at(&f.name));
    }

    /// The place of the file `id`.
    pub(crate) fn place(&self, id: u32) -> Option<usize> {
        self.files.iter().position(|f| f.id == id)
    }

    /// The place of the file `name` while it waits for its read.
    pub(crate) fn waiting(&self, name: &str) -> Option<usize> {
        self.files
            .iter()
            .position(|f| f.name.as_str() == name && f.state == Staged::Reading)
    }

    /// Whether some enabled file is ticked.
    pub(crate) fn some_ticked(&self) -> bool {
        self.files.iter().any(|f| self.enabled(f) && self.ticked(f))
    }

    /// Whether a ticked file's name suggests it may hold a key: the Import button then says it
    /// loads keys. By names, except that a vault the listing found never counts. The words stay
    /// as they were at the press.
    pub(crate) fn may_load_keys(&self) -> bool {
        self.files.iter().any(|f| {
            f.state != Staged::NotRead
                && !f.vault
                && self.ticked(f)
                && crate::kind::may_hold_key(&f.name)
        })
    }

    /// Adds a plain file's item ahead of any picture's codes already held: a seed found both as
    /// a file and in a picture is labelled from the file, whichever order the reads come back in.
    pub(crate) fn push_plain(&mut self, item: Held) {
        let files = &self.files;
        let at = self
            .items
            .iter()
            .position(|h| {
                files
                    .iter()
                    .find(|f| f.id == h.from)
                    .is_some_and(|f| crate::kind::is_png(&f.name))
            })
            .unwrap_or(self.items.len());
        self.items.insert(at, item);
    }

    /// Adds the words of a seed a picture held, under a name no item has.
    pub(crate) fn push_words(&mut self, picture: &str, from: u32, words: Bytes) {
        let name = format!("{}-words.txt", stem(picture)); // public text: a file name
        self.push_code(&name, from, words, FileKind::Words);
    }

    /// Adds what a picture's code held, read whole as `kind`, under `name` or beside an item that
    /// has it.
    pub(crate) fn push_code(&mut self, name: &str, from: u32, bytes: Bytes, kind: FileKind) {
        let taken: Vec<&str> = self.items.iter().map(|h| h.name.as_str()).collect();
        let name = Text::of(&free_name(&taken, name));
        self.items.push(Held {
            name,
            bytes,
            from,
            words: kind == FileKind::Words,
            kind: Contents(kind),
        });
    }

    /// Whether some file Import asked for waits for its answer.
    pub(crate) fn reading(&self) -> bool {
        self.files.iter().any(|f| f.state == Staged::Reading)
    }
}

/// The boot import's state.
#[derive(AtLock)]
pub struct State {
    #[lock(typed)]
    pub(crate) import: Option<Import>,
    /// Codes waiting for their answer, in turn.
    #[lock(typed)]
    pub(crate) asks: Vec<Ask>,
    /// Files imported with the stick in, whose seeds load when it is pulled.
    #[lock(session)]
    pub(crate) load_after: Vec<Text>,
    /// The boot stick was looked at once this power-on; a lock carries it.
    #[lock(session)]
    pub(crate) looked: bool,
    /// Whether the list step is up on Files (`main`'s tile): put up where the list comes up,
    /// taken down at Later, at any other stick arriving and when the reads end.
    #[lock(session)]
    pub(crate) tile: bool,
    /// Which pressing of Import the next answers are for.
    #[lock(session)]
    pub(crate) round: u32,
    /// The passphrase of the vault the sheet offers.
    #[lock(typed)]
    pub(crate) pass: pass::State,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            import: None,
            asks: Vec::new(),
            load_after: Vec::new(),
            looked: false,
            tile: false,
            round: 0,
            pass: pass::State::new(pass::Kind::Vault, pass::Where::BootImport),
        }
    }

    /// Whether the import still waits for the read of a file of `stick`: the one named `name`,
    /// or any for `None`. FAT names match whatever their case. The file menu and zeroing do not
    /// delete or rename such a file, nor zero its stick.
    #[must_use]
    pub fn reads(&self, stick: &StickId, name: Option<&str>) -> bool {
        self.import
            .as_ref()
            .filter(|i| i.stick == *stick)
            .is_some_and(|i| {
                i.files.iter().any(|f| {
                    f.state == Staged::Reading
                        && name.is_none_or(|n| faraday_fat::same_name(&f.name, n))
                })
            })
    }

    /// Every file the import still waits for the read of, by its stick and its name: what Delete
    /// and zeroing are told, so they refuse these files and the stick.
    #[must_use]
    pub fn reading(&self) -> Vec<(StickId, Text)> {
        self.import.as_ref().map_or_else(Vec::new, |i| {
            i.files
                .iter()
                .filter(|f| f.state == Staged::Reading)
                .map(|f| (i.stick.clone(), f.name.clone()))
                .collect()
        })
    }

    /// The vault the sheet offers: the first of those the import brought still locked.
    pub(crate) fn offered(&self) -> Option<&Text> {
        self.import.as_ref()?.unlocking.as_ref()?.first()
    }

    /// The vault whose passphrase the sheet asks for: the one offered, but while the vault owner
    /// asks something of it.
    pub(crate) fn asked_for(&self) -> Option<&Text> {
        let asking = self.import.as_ref().is_some_and(|i| i.asking);
        self.offered().filter(|_| !asking)
    }

    /// Whether the passphrase step is the one drawn: a vault's is asked for and no picture's code
    /// waits for Load or Leave. Keys typed on the page are its passphrase's then.
    #[must_use]
    pub fn passphrase_up(&self) -> bool {
        self.asks.is_empty() && self.asked_for().is_some()
    }

    /// Whether an import waits, in any step.
    #[must_use]
    pub fn open(&self) -> bool {
        self.import.is_some()
    }

    /// Whether an unlock of the offered vault is under way: "Opening the vault" shows and Unlock
    /// is hidden until the vault owner answers.
    #[must_use]
    pub fn trying(&self) -> bool {
        self.import.as_ref().is_some_and(|i| i.trying)
    }

    /// Whether the list step is up on Files, as `main`'s `import_tile_up`: put up with the list,
    /// it stays through Import and the reads and comes down at Later, at another stick arriving
    /// and when the reads end. Nothing of a stick's own card is read while it is up.
    #[must_use]
    pub fn tile_up(&self) -> bool {
        self.tile && self.import.is_some()
    }

    /// The label of the stick the import waits on, while one does: Home's job "Import from {stick}".
    #[must_use]
    pub fn label(&self) -> Option<&Text> {
        self.import.as_ref().map(|i| &i.label)
    }

    /// Whether the list step stands: an import waits for Import to be pressed.
    #[must_use]
    pub fn listing(&self) -> bool {
        self.import.as_ref().is_some_and(|i| !i.asked)
    }
}
