use faraday_kernel::session::NoRandomness;
use faraday_kernel::vaults::{GpgBackup, GpgRefusal, PutRefusal};
use faraday_kernel::{FileId, Gate, Message, Public, ScanFor, SecretOut, Ticket};
use faraday_keys::vault::VaultId;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, Typed};
use faraday_present::Pressed;

/// The messages of the GPG page.
#[derive(Message)]
pub enum Msg {
    /// A press on the page.
    Press(Press),
    /// A GPG key of an open vault is shown: its page, by vault and place in it.
    #[withheld]
    Show(VaultId, usize),
    /// The device check's answer to the paperkey's eye (06 §7), for the page's reveal part, which
    /// opens only on the answer to its own ask.
    Revealed(faraday_kernel::reveal::Answer),
    /// A key typed while a paperkey line takes typing.
    #[withheld]
    Key(Key),
    /// A public key's file was chosen to restore from, with the name each open vault shows.
    /// Withheld: it begins a restore, whose lines are secret.
    #[withheld]
    Begin(Vec<u8>, Vec<(VaultId, Text)>),
    /// A public key's file of Files was chosen to restore from, with the name each open vault
    /// shows: the file is read through its handle and the restore begins from it. Withheld as
    /// `Begin` is.
    #[withheld]
    Choose(FileId, Vec<(VaultId, Text)>),
    /// The chosen public key's file was read, for the ticket that asked.
    #[withheld]
    Chosen(Ticket, Vec<(VaultId, Text)>, Result<Bytes, ()>),
    /// **Restore from a paperkey**: the sheet of Files' public keys to restore from, with the
    /// name each open vault shows (`docs/GPG-PAPERKEY.md` §4.1).
    Sheet(Vec<(VaultId, Text)>),
    /// A file of Files was read for the sheet's list, for the ticket that asked. Withheld as
    /// `Listed` is.
    #[withheld]
    Peeked(Ticket, FileId, Result<Bytes, ()>),
    /// The vault owner answered the save of the key restored, for the ticket that asked: the
    /// lines are wiped once it is kept, and stay when it is not.
    Kept(Ticket, Result<(), PutRefusal>),
    /// The vault owner answered an edit of the key's record.
    Edited(Which, Result<(), GpgRefusal>),
    /// The Outbox answered the key's public file offered to it: in, and the person is told it
    /// waits, or why it is not.
    Placed(Offer, Result<FileId, faraday_keys::Refusal>),
    /// The app's backup flow's GPG keys and how far each one's backup is written, told by the
    /// root whenever it changes.
    Backups(Vec<GpgBackup>),
    /// A paperkey code was scanned: its lines are taken at once in place of those typed.
    #[withheld]
    Code(faraday_kernel::feature::ScanText),
    /// A file of the Inbox was read for the signing page's list, for the ticket that asked.
    #[withheld]
    Listed(Ticket, FileId, Result<Bytes, ()>),
    /// A ticked file was read again at the hold: its name, the hash it was ticked with and its
    /// bytes, for the ticket that asked.
    #[withheld]
    Read(Ticket, Text, [u8; 32], Result<Bytes, ()>),
    /// A signature was offered to the Outbox, for the ticket that asked and at its place among
    /// the signing's offers; whether it went in.
    Put(Ticket, u32, bool),
    /// Set the time is done and the page that asked for it is shown again (F63): the files
    /// whose read the trip dropped are asked for again.
    TimeBack,
    /// **Make a key**: its form comes up empty, with the name each open vault shows (F32). Refused
    /// in Practice and the Demo, and with a stick in the way.
    Make(Vec<(VaultId, Text)>),
    /// The session's randomness for the key being made, for the ticket that asked: the two seeds.
    /// Withheld: they are the key.
    #[withheld]
    Drew(Ticket, Result<Bytes, NoRandomness>),
    /// The vault owner answered the save of the key made, for the ticket that asked.
    Stored(Ticket, Result<(), PutRefusal>),
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// The paperkey's eye would show a secret: the device check answers with `Msg::Revealed`; the
    /// paperkey is not made before.
    Reveal(Gate),
    /// "Set the time": the settings owner's page.
    SetTime,
    /// **Sign with {key}**'s "Set the time": the settings owner's page, and back to the sheet
    /// with its files still ticked when it is done (F63).
    SetTimeAndBack,
    /// The camera is asked for a paperkey's code; the answer is `Msg::Code`, taken only while
    /// this ask is out.
    Scan(ScanFor),
    /// A revocation certificate, made or kept, offered to the Secret out sheet: moved, never
    /// copied. Withheld: whoever has it can revoke the key.
    #[withheld]
    Secret(Box<SecretOut>),
    /// **Continue the backup** of the key shown, by its fingerprint: the backup flow that made it,
    /// where it stands.
    Backup([u8; 20]),
    /// The public key chosen on the sheet, by its file: the backup flow that restores its key.
    Restore(FileId),
    /// The public key of the key shown, or a signature it made, as a code: the app's code sheet.
    PublicCode(Box<faraday_kernel::PublicCode>),
    /// The key's page is put away: its parent shows the item's page again.
    Back,
}

/// A key's public file offered to the Outbox, whose answer is said once it comes.
#[derive(Public, PartialEq, Eq)]
pub struct Offer {
    /// The file's name.
    pub(crate) name: Text,
    /// The key was renewed, not exported.
    pub(crate) renewed: bool,
}

/// Which edit of the record an answer is for.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Which {
    /// A renewal for this many years (0: never expires).
    Renew(u32),
    /// The key marked revoked.
    Revoke,
    /// The revocation certificate kept with the key.
    Keep,
    /// The revocation certificate kept with the key, made for Export the kept revocation: it is
    /// exported once kept.
    KeepAndExport,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// Back from the key's page to the item's.
    Back,
    /// The paperkey's eye: shows it behind the device check, or takes it off the screen.
    Eye,
    /// Sign a file with the key shown: its page lists the Inbox's files.
    Sign,
    /// The file listed at this place is ticked, or not any more.
    Tick(u32),
    /// Every listed file is ticked, or none when every one is.
    TickAll,
    /// The text of the file listed at this place is shown, or put away.
    ShowText(u32),
    /// Sign the ticked files: opens **Sign with {key}**.
    SignSheet,
    /// Cancel on **Sign with {key}**.
    SignCancel,
    /// The hold on **Sign with {key}**: signs the ticked files.
    SignHold,
    /// **Set the time** on **Sign with {key}**: the settings owner's page, as the clock reads.
    SetTime,
    /// The paperkey line typed so far ends here.
    Next,
    /// Line `n` of the paperkey and those after it are typed again.
    Again(u32),
    /// Restore the key from the lines checked.
    Restore,
    /// The public key listed at this place on the sheet: the restore begins from it.
    Pick(u32),
    /// **Scan the public key** on that sheet: the camera reads one, which is filed in Files.
    ScanPublic,
    /// Cancel on the sheet of public keys.
    PickCancel,
    /// The camera reads the paperkey's code.
    Scan,
    /// The new term, in years (0: never), for Renew.
    Term(u32),
    /// Renew the key for the term chosen.
    Renew,
    /// Mark the key revoked (held).
    MarkRevoked,
    /// Keep the revocation certificate the key lacks.
    KeepRevocation,
    /// Export the kept revocation certificate: offered to the Secret out sheet.
    ExportRevocation,
    /// Make a revocation: opens the reason and description on the key's page.
    MakeRevocation,
    /// The reason chosen for the revocation, as GnuPG's menu numbers it (0 to 3).
    Reason(u8),
    /// Make the revocation with the reason and description given: offered to the Secret out
    /// sheet, and the one kept stays as it was.
    MakeTheRevocation,
    /// Put the revocation's form away.
    RevocationCancel,
    /// A key typed in the revocation's description, by the field's own route.
    Key(Typed),
    /// The paperkey line's box: the field's own press, which keeps typing on it.
    Line,
    /// A key typed in the paperkey line, by the field's own route.
    LineKey(Typed),
    /// A press on the paperkey line's words: the caret goes where it landed (the text-field
    /// part's own press).
    LineAt(faraday_text_field::Press),
    /// **Make a key**'s name field: typing goes to it.
    Name,
    /// A key typed in **Make a key**'s name, by the field's own route.
    NameKey(Typed),
    /// A press on the name's words: the caret goes where it landed.
    NameAt(faraday_text_field::Press),
    /// **Make a key**'s email field: typing goes to it.
    Email,
    /// A key typed in **Make a key**'s email, by the field's own route.
    EmailKey(Typed),
    /// A press on the email's words: the caret goes where it landed.
    EmailAt(faraday_text_field::Press),
    /// **Make a key**'s term, in years (0: never).
    MakeTerm(u32),
    /// **Make the key**: the session's randomness is drawn and the key made of it.
    MakeKey,
    /// Cancel on **Make a key**: the form goes, and a draw asked is dropped.
    MakeCancel,
    /// **Export public key**: the key's public key goes to the Outbox as `{name}-{fp8}.asc`.
    ExportPublic,
    /// **Show as QR** for the key's public key: the app's code sheet shows it.
    PublicCode,
    /// **Continue the backup**, or **Back up first** in place of Renew and Sign: the backup flow
    /// that made the key is shown where it stands.
    Backup,
    /// **Show as QR** for the signature written at this place in the last signing: the app's code
    /// sheet shows it.
    SignatureCode(u32),
}
