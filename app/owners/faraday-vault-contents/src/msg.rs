use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::Loaded;
use faraday_kernel::{FileId, Gate, KeyId, Message, WalletId};
use faraday_keys::Refusal;
use faraday_keys::job::KeysLoaded;
use faraday_keys::vault::VaultId;
use faraday_port::event::Key;
use faraday_present::Pressed;
use faraday_text::secret::SecretText;

use crate::edit::{Done, Edit, Refused as EditRefused};
use crate::key_file::{KeyApplied, KeyEdit, KeyRefused};
use crate::said::Said;
use crate::saving::KeySave;

/// The messages of the vault's contents.
#[derive(Message)]
pub enum Msg {
    /// A press on the page.
    Press(Press),
    /// A key typed in the search box.
    #[withheld]
    Key(Key),
    /// A vault was kept open: its page is shown, with the name its tab carries.
    #[withheld]
    Open(VaultId, faraday_text::Text),
    /// A vault was kept open by an unlock that ends elsewhere (a backup flow's card): its tab,
    /// with the name it carries, and no page shown.
    #[withheld]
    OpenAside(VaultId, faraday_text::Text),
    /// An open vault is a copy sealed this many times, where one sealed so many was open since
    /// power-on, or is recorded by the backup plan of the vault named (`docs/VAULT.md` §11): its
    /// head says so while it is open.
    #[withheld]
    Older(VaultId, u64, u64, Option<faraday_text::Text>),
    /// A vault was closed (its slot is gone): its tab goes.
    #[withheld]
    Closed(VaultId),
    /// A TOTP setup code the camera read, into the new entry's form that is up: the code in the
    /// TOTP secret field and the names it carries (the issuer, the account) in the title and the
    /// username where they are empty. Withheld: the code is a secret.
    #[withheld]
    Setup(SecretText),
    /// The page is shown for a vault already open (View contents).
    #[withheld]
    Show(VaultId),
    /// Another page covers this one (the codes screen) or no longer does: while it does, no
    /// secret and no code is held, and what is typed or shown otherwise stays as it was.
    #[withheld]
    Cover(bool),
    /// The records changed under the page: what costly work found is made again.
    Refresh,
    /// The device check's answer to an ask of the page's reveal parts (`Out::Reveal`: an eye, the
    /// notes' first lines, the form's eye; `Out::RevealPart`: Show SeedQR): the part opens on the
    /// answer to its own ask alone.
    Answered(faraday_kernel::reveal::Answer),
    /// What this computer has free, MiB, when it says: asked when a Save was refused for want of
    /// memory, to say what is needed against it.
    Memory(Option<u32>),
    /// What this computer has free, MiB, when it says: asked when the sheet of vaults shows one
    /// that memory is short for.
    CopyFree(Option<u32>),
    /// What this computer has free, MiB, when it says: asked when a copy or a move was not made
    /// for want of memory, with what is said of it.
    CopyShort(Box<Said>, Option<u32>),
    /// A vault was kept: its Load sheet is offered when it holds something the session lacks.
    #[withheld]
    Offer(VaultId),
    /// The import's vault was kept: `Offer`, over the page the import is on.
    #[withheld]
    OfferImported(VaultId),
    /// A page of another owner wants what this open vault holds: its Load sheet over that page.
    #[withheld]
    OfferHere(VaultId),
    /// A wallet is short of a key: the sheet of seeds kept with no passphrase is offered. Sent by
    /// the wallets area when it opens.
    #[withheld]
    PassSeeds(WalletId),
    /// The load's job worked the keys out: the keys of load `n`, to be added on the main thread.
    #[withheld]
    Worked(u32, Box<KeysLoaded>),
    /// The session's answer to the keys of load `n`.
    #[withheld]
    Added(u32, Result<Loaded, Refusal>),
    /// The session's answer to the wallet of this name in load `n`.
    #[withheld]
    Kept(u32, faraday_text::Text, Result<WalletId, Refusal>),
    /// Save under a key's row of Vaults' pane, of a seed with a codex32 set or a BIP-85 origin: the
    /// sheet that asks what its record keeps. Sent by the vault composite.
    #[withheld]
    Keep(Box<KeySave>),
    /// What came of the edit of this vault the page handed up (`Out::Edit`): sent by the vault
    /// composite, which made it.
    #[withheld]
    Edited(VaultId, Result<Done, EditRefused>),
    /// A vault was made: the identifier it will be unlocked under, so that an item waiting for a
    /// new vault knows which it is. Sent by the vault composite.
    #[withheld]
    Made([u8; 32]),
    /// Unlock or Create, shown for an item waiting for a vault, ended without a vault: Back, or
    /// the list left. Sent by the vault composite; the wait ends with it.
    #[withheld]
    Ended,
    /// An Outbox write of Save to a stick answered.
    #[withheld]
    StickPut(Result<FileId, Refusal>),
    /// A slow kind of a wallet's files Save to a stick asked the worker for, made.
    #[withheld]
    StickMade(Box<crate::stick::Made>),
    /// The session's 32 bytes for the key file of step `n`.
    #[withheld]
    KeyDrew(
        u32,
        Result<faraday_port::bytes::Bytes, faraday_kernel::session::NoRandomness>,
    ),
    /// The bytes of the file chosen as a key file, for step `n`.
    #[withheld]
    KeyRead(u32, Result<faraday_port::bytes::Bytes, Refusal>),
    /// What came of the key file edit of step `n` that the page handed up (`Out::KeyFile`): sent
    /// by the vault composite, which made it.
    #[withheld]
    KeyApplied(u32, Result<KeyApplied, KeyRefused>),
    /// The `.keyx` of step `n` was put in the Outbox, or refused.
    #[withheld]
    KeyPut(u32, Result<FileId, Refusal>),
    /// The session's bytes for the KeePass export of step `n`.
    #[withheld]
    ExportDrew(
        u32,
        Result<faraday_port::bytes::Bytes, faraday_kernel::session::NoRandomness>,
    ),
    /// The export of step `n` was sealed, or why not.
    #[withheld]
    ExportMade(u32, Box<crate::export::ExportMade>),
    /// The export of step `n` was put in the Outbox, or refused.
    #[withheld]
    ExportPut(u32, Result<FileId, Refusal>),
    /// What this computer has free, MiB, when it says: asked as the check of step `n` begins, which
    /// opens the export within it.
    #[withheld]
    ExportFree(u32, Option<u32>),
    /// The check of step `n` opened the export again, or did not.
    #[withheld]
    ExportChecked(u32, Box<faraday_keys::job::Stretched>),
    /// What this computer has free, MiB, when it says: asked for the Memory step pressed.
    StepRoom(Option<u32>),
    /// What this computer has free, MiB, when it says: asked as Memory opens.
    MemoryFree(Option<u32>),
    /// What came of the memory step of this vault the page handed up (`Out::Rekey`): sent by the
    /// vault composite, which made it.
    Rekeyed(VaultId, crate::rekey::Rekeyed),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// A press that would show a secret: the device check answers with `Msg::Answered` (06 §7).
    Reveal(Gate),
    /// Show SeedQR's ask of the reveal part: the device check answers `Answered` (06 §7).
    RevealPart(Gate),
    /// "Open the key": the key's page in Explore. By its fingerprint, as `main` named it.
    OpenKey(Fingerprint),
    /// "Back it up": the backup of the wallet the loaded key belongs to.
    BackUp(WalletId),
    /// "Write it in another form": Convert, opened on the key.
    Convert(Fingerprint),
    /// "Open in Wallets": the wallet the record loaded, or already held.
    OpenWallet(WalletId),
    /// The Load sheet's load from this vault is done and brought something: it is all in the session.
    Loaded(VaultId),
    /// "Show as QR": the entry's TOTP secret as a code on the code sheet, marked Secret: the
    /// sheet's title and the text its one code holds. Sent once the device check cleared; the
    /// page keeps nothing of it. Withheld: the text is a secret.
    #[withheld]
    Code(faraday_text::Text, SecretText),
    /// "Set the time": the settings owner's page, from an entry's code row with no clock checked.
    SetTime,
    /// "TOTP codes": the codes screen, from the entries list or an entry's page. It asks the
    /// device check itself.
    OpenCodes,
    /// A GPG key's record was chosen and its page opened: the key's own page (signing, renewing,
    /// revoking, the paperkey) is shown by the feature that holds it.
    OpenGpg(VaultId, usize),
    /// A Secure Boot record was chosen and its page opened: the Secure Boot keys sheet (its
    /// enrolment files, signing) comes over it, the app's, by the vault and the owner GUID.
    OpenSecureBoot(VaultId, [u8; 16]),
    /// **Restore from a paperkey**: the GPG keys' sheet of Files' public keys, over this vault.
    RestoreGpg,
    /// Add of a GPG key or Secure Boot keys: made by the backup flow, which decides first where
    /// the key is kept (`docs/BACKUP-FLOW.md`).
    KeyFlow(faraday_kernel::feature::KeyFlow),
    /// An edit of this open vault, for the vault composite to make and count. It may hold typed
    /// secrets, so it is withheld.
    #[withheld]
    Edit(VaultId, Box<Edit>),
    /// Save this session key into an open vault, for the vault composite to put.
    #[withheld]
    SaveKey(Box<KeySave>),
    /// Save this session wallet into this open vault, for the vault composite to put.
    #[withheld]
    SaveWallet(VaultId, WalletId),
    /// Unlock the vault of this file: an item waits for it to be copied or moved into it.
    Unlock(FileId, faraday_text::Text),
    /// A file of Files was chosen as this vault's key file: its name, for the vaults' list of key
    /// files used (a stick's Delete files takes a hold for them).
    KeyFileUsed(faraday_text::Text),
    /// Make a new vault: an item waits for it to be copied or moved into it; its public title,
    /// where it has one, for the flow's "Then:" chip.
    Create(Option<faraday_text::Text>),
    /// An edit of the key file of this open vault, for step `n`, for the vault composite to make
    /// (`KeyApplied` answers). It holds a key or a file's bytes, so it is withheld.
    #[withheld]
    KeyFile(u32, VaultId, Box<KeyEdit>),
    /// The `.keyx` of this vault's made key file is in the Outbox as this file: the composite
    /// takes it out again if the vault is let go unsealed.
    #[withheld]
    KeyPending(VaultId, FileId),
    /// Change passphrase's Save or a Memory step, for the vault composite to make: a new
    /// passphrase seals the vault at once and closes it, for its one unlock with it (F301). It
    /// may hold a typed passphrase, so it is withheld.
    #[withheld]
    Rekey(VaultId, Box<crate::rekey::Rekey>),
}

/// A secret of a record, behind an eye.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Secret {
    /// A key's words.
    Words,
    /// A key's or a passphrase record's BIP-39 passphrase.
    Passphrase,
    /// A note's text.
    Note,
    /// An entry's password.
    Password,
    /// An entry's notes.
    EntryNotes,
    /// An entry's TOTP secret.
    Totp,
    /// An entry's TOTP secret as a QR code (Show as QR).
    TotpQr,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The tab of the `i`th vault open.
    Tab(usize),
    /// A kind of record, an index of the kinds.
    Kind(usize),
    /// The page of the record at this index.
    Item(usize),
    /// Back from an item to the list of its kind.
    ItemBack,
    /// The eye of one secret of the selected record.
    Eye(Secret),
    /// The head's Lock: the app's Lock, which the product's root answers (it asks first on its Lock
    /// sheet and seals every open vault), so the page does nothing of its own with it.
    Lock,
    /// Show SeedQR on a key record's page, or Hide SeedQR while it is on show.
    SeedQr,
    /// The search box, to type in it.
    Search,
    /// A press on the search box's words: the caret goes where it landed (the text-field part's
    /// own press).
    SearchAt(faraday_text_field::Press),
    /// A key typed in the search box.
    SearchKey(faraday_port::event::Typed),
    /// The search box emptied.
    SearchClear,
    /// The search view put away, by Back or Escape over it on a compact window (04 §12.6.5): the
    /// box is emptied and typing leaves it.
    SearchAway,
    /// Leave the contents page.
    Back,
    /// The Load sheet: tick or untick a wallet's card or a key of the Keys card, by its record.
    LoadTick(usize),
    /// The Load sheet: the `n`th passphrase kept for the key record.
    LoadPassphrase(usize, usize),
    /// The Load sheet: tick everything that can be, or untick everything.
    LoadTickAll,
    /// The Load sheet: load what is ticked.
    LoadTicked,
    /// The Load sheet: load nothing and leave the vault open.
    LoadNotNow,
    /// Load the selected key or wallet record into the session.
    Load,
    /// A key's or wallet's row's own Load in the list: that record of that vault, at that version
    /// of it, loads alone, the row not selected and no page opened.
    LoadRow(VaultId, usize, u64),
    /// The key's page: load it with a passphrase typed now.
    LoadWithPassphrase,
    /// The passphrase prompt's own box, and Load, and Cancel.
    Pass(faraday_pass_field::Press),
    /// Load the key with the passphrase typed.
    PassLoad,
    /// Cancel the passphrase prompt, and the sheet of seeds with it.
    PassCancel,
    /// Another seed: back from a seed's passphrase to the sheet's list.
    PassOther,
    /// The sheet of seeds kept with no passphrase: the seed at this place in the sheet's list.
    SeedPick(usize),
    /// The key's page: its page in Explore.
    OpenKey,
    /// The key's page: the backup of the wallet it belongs to.
    BackUp,
    /// The key's page: Convert, on this key.
    Convert,
    /// The wallet's page: the wallet in Wallets.
    OpenWallet,
    /// Add an item of the kind shown: its form, or the panel of what the session can save.
    Add,
    /// Add an item of this kind (an index of the kinds), as the empty vault's buttons do.
    AddKind(usize),
    /// **Restore from a paperkey**, under the GPG keys: the sheet of Files' public keys.
    RestoreGpg,
    /// Save the session key, by its handle and the fingerprint it was offered with, into the vault
    /// shown; with its BIP-39 passphrase where the last says so.
    SaveKey(KeyId, Fingerprint, bool),
    /// Save the session wallet into the vault shown.
    SaveWallet(WalletId),
    /// The `k`th field of the seed about to be saved, kept or left out.
    KeepTick(usize),
    /// Save the seed as ticked.
    KeepSave,
    /// The sheet's Cancel: saves nothing.
    KeepCancel,
    /// Edit the entry or note shown.
    Edit,
    /// Rename the vault.
    Rename,
    /// The box of the form's `n`th field: typing goes to it.
    FormFocus(usize),
    /// A press on the words of the form's `n`th plain field: typing goes to it and the caret goes
    /// where it landed (the text-field part's own press).
    FormName(usize, faraday_text_field::Press),
    /// A key typed in the form.
    FormKey(faraday_port::event::Typed),
    /// The eye of the form's secret fields.
    FormEye,
    /// The form's Save: keeps the entry being edited.
    FormSave,
    /// The form's Cancel: leaves it without saving.
    FormCancel,
    /// The entry's code row, with no clock checked: Set the time.
    SetTime,
    /// The entries list's or an entry's TOTP codes button: the codes screen.
    OpenCodes,
    /// Delete the record shown: acts when held.
    HoldDelete,
    /// The key or wallet shown loads at unlock, or no longer does.
    ToggleLoad,
    /// Ask before taking this field (`KEY_CODEX32` or `KEY_CHILD`) off the seed shown.
    TrimAsk(u8),
    /// Take the field off.
    TrimGo,
    /// The trim's Cancel: leaves it without trimming.
    TrimCancel,
    /// Copy the item shown into another vault: the sheet of the vaults it can go to.
    CopyTo,
    /// Move the item shown into another vault (not from one open to read only).
    MoveTo,
    /// The sheet's `n`th vault (open, locked or a new one).
    CopyPick(usize),
    /// The sheet's `k`th seed field kept or left out of the copy.
    CopyKeep(usize),
    /// The dialog's Copy or Move.
    CopyGo,
    /// The copy's Cancel: leaves it without copying.
    CopyCancel,
    /// The dialog that asks before a second share of a set is saved.
    SaveAlsoContinue,
    /// Cancel the save of a second share.
    SaveAlsoCancel,
    /// The key or wallet shown: Save to a stick, its popup.
    SaveToStick,
    /// The popup's `k`th line, ticked or unticked.
    SaveTick(usize),
    /// The popup's Save, and the hold that saves a seed without encryption.
    SaveGo,
    /// Hold the save of a record.
    SaveHold,
    /// The save's Cancel: leaves it without saving.
    SaveCancel,
    /// The ⋮: its menu.
    More,
    /// The menu's Key file.
    KeyAsk,
    /// The key file dialog's three rows and its Cancel.
    KeyMake,
    /// The hold the Make a key file dialog asks.
    KeyHold,
    /// Choose a key file.
    KeyChoose,
    /// Remove the key file.
    KeyRemove,
    /// Cancel the key file sheet.
    KeyCancel,
    /// A file of the list a key file is chosen from.
    KeyPick(FileId, faraday_text::Text),
    /// The entry's page: Export for KeePass, its prompt for the passphrase.
    ExportKdbx,
    /// The prompt's Seal and export, or its Check.
    ExportGo,
    /// The prompt's Cancel, or the check's Skip.
    ExportCancel,
    /// **Change passphrase**: its dialog.
    ChangePassphrase,
    /// **Memory**: its dialog.
    MemoryAsk,
    /// A key typed in the box of the passphrase a prompt asks (a load's, the export's, its
    /// check's), by the field's own route.
    PassKey(faraday_port::event::Typed),
    /// Change passphrase's own boxes and eye.
    RekeyPass(faraday_pass_field::Press),
    /// A key typed in Change passphrase's boxes, by the field's own route.
    RekeyKey(faraday_port::event::Typed),
    /// Change passphrase's Save.
    RekeySave,
    /// Change passphrase's or Memory's Cancel.
    RekeyCancel,
    /// Memory: the file's step at this place, for the next seal.
    MemoryStep(usize),
    /// Memory: this computer's row, ticked or unticked.
    MemoryHere,
    /// Memory: machine `k`'s row, ticked or unticked.
    MemoryMachine(usize),
}
