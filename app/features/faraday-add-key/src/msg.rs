use faraday_bip::keys::Fingerprint;
use faraday_kernel::{FileId, Gate, KeyId, KruxFrom, Message, Public, ScanFor, Ticket};
use faraday_keys::Refusal as KeysRefusal;
use faraday_pass_field as pass;
use faraday_port::Failure;
use faraday_port::bytes::Bytes;
use faraday_port::event::{Key, Typed};
use faraday_present::Pressed;
use faraday_text::secret::SecretText;
use faraday_ways_in as ways;

use crate::state::{Begin, More};

#[derive(Message)]
/// What the feature's page sends.
pub enum Msg {
    /// A press on the page.
    Press(Press),
    /// A key of the computer's keyboard. The character is a secret, so the variant is withheld
    /// from the log.
    #[withheld]
    Key(Key),
    /// The scan feature read this text for the scan this page asked: a form of one line takes it
    /// as the line, and the other forms leave what they hold (a scanned SeedQR is read where
    /// the words form takes it, which is open work).
    #[withheld]
    Scanned(SecretText),
    /// The seed sheet's choice for words none of the session's keys is made of (Home's Scan of
    /// a seed, a Krux code's seed): Add a key loads them as typed with this passphrase, behind
    /// its own gates (the self-test passed, no stick in the way). Withheld: both are secrets.
    #[withheld]
    Typed {
        /// The seed's words.
        words: SecretText,
        /// The passphrase chosen on the sheet, empty for none.
        passphrase: SecretText,
    },
    /// The seed sheet's choice for a seed Add a key's own Scan read: as [`Msg::Typed`], with what
    /// Add a key was begun for kept, so the key goes back to the flow that waits for it.
    #[withheld]
    Entered {
        /// The seed's words.
        words: SecretText,
        /// The passphrase chosen on the sheet, empty for none.
        passphrase: SecretText,
    },
    /// Add a key begun: the fields forgotten, the opener and where the key goes taken.
    Begin(Begin),
    /// Add a key opened for itself on the form of this code in the forms registry (New key's
    /// choice of a key already held). A code that is no form leaves the form as it was.
    Form(u8),
    /// The form of this code chosen as its press chooses it, what Add a key was begun for kept
    /// (a Restore slot's begin among it). A code that is no form leaves the form as it was.
    FormKept(u8),
    /// A part of a key read for the form chosen, a SLIP-39 share or a codex32 string: it is added
    /// as Add this share adds a typed one, and a key it completes is put together.
    #[withheld]
    Part(SecretText),
    /// A part of a key Add a key's own Scan read, with its form's code: that form opens with it in,
    /// and what Add a key was begun for stays.
    #[withheld]
    PartOf(u8, SecretText),
    /// A whole seed Add a key's own Scan read, as the camera gave it (words, a SeedQR's digits, a
    /// CompactSeedQR's bytes): the parent opens the seed sheet on it, or it is a part of the seed
    /// on the Seed XOR form.
    #[withheld]
    SeedCode(Bytes),
    /// Make the rest or Add a share is on, with the strings in all chosen before (0 for none): the
    /// worksheet's shares made by hand are typed here, or its entries were let go for the strings
    /// in, which go on at once.
    Making(More, u8),
    /// The clipboard's answer to Paste words: the words are a secret, so the variant is withheld.
    #[withheld]
    Pasted(Ticket, Result<SecretText, Failure>),
    /// The session's answer to the key sent.
    #[withheld]
    Added(Result<KeyId, KeysRefusal>),
    /// The session's answer to the string a backup's round asked for.
    StringTaken(faraday_kernel::session::StringTaken),
    /// Files' Load of a share, or Restore's slot given a file: its bytes are asked for, and the
    /// seed words or the share in it go in as a scanned one would.
    File(FileId),
    /// The session's answer to that ask, under its ticket: none where the file went.
    #[withheld]
    FileRead(Ticket, Option<Bytes>),
    /// A key file of this page's stick visit loaded: its key goes where one added here goes.
    Brought(Added),
    /// The session's answer to Load from vault, under its ticket: the key loaded, or why not, and
    /// the name of the vault it was asked from.
    VaultKey {
        /// The ask it answers.
        ticket: Ticket,
        /// The vault's name.
        vault: faraday_text::Text,
        /// The key's fingerprint, or why it was not loaded.
        done: Result<Fingerprint, faraday_kernel::session::VaultKeyRefusal>,
    },
}

impl Msg {
    /// **Check the boxes** of the correction shown (`docs/CODEX32.md` §8.4), which Back over it is.
    #[must_use]
    pub fn check_the_boxes() -> Msg {
        Msg::Press(Press::Correct(ways::correct::Press::CheckBoxes))
    }
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What a key added tells the parent: whose it is, and its handle where the session minted one
/// (a seed already loaded has the session's handle already, which the parent reads by the
/// fingerprint).
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Added {
    /// The key's fingerprint.
    pub fingerprint: Fingerprint,
    /// The key's place in the session, once it is loaded.
    pub key: Option<KeyId>,
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// Ask for a scan.
    Scan(ScanFor),
    /// A press that would show a secret.
    Reveal(Gate),
    /// The SLIP-39 shares of this key, which waits for its backup, are typed back: the copy of a
    /// key made here is checked. Whether that ends its wait is the parent's, which knows the
    /// wallets' backups that keep it too.
    Checked(KeyId),
    /// A whole seed Add a key's own Scan read: the parent opens the seed sheet on it, whose
    /// choice comes back as [`Msg::Entered`].
    #[withheld]
    Seed(Bytes),
    /// A key came in, or was in already and is taken as given.
    Added(Added),
    /// The string a backup's round asked for (`Begin::string`) is kept with its key.
    StringKept,
    /// As [`Out::Added`], for the key slot (from 0) of Make a new wallet Add a key was begun for.
    AddedFor(u8, Added),
    /// The `k` codex32 strings typed make more of their set in place of the key: the worksheet
    /// opens on them. The strings are secrets.
    #[withheld]
    More {
        /// What they make.
        kind: More,
        /// The strings in all chosen before, 0 for none.
        rest_n: u8,
        /// The strings.
        strings: Vec<faraday_bip::codex32::Codex32>,
        /// The strongest mark they carry (`docs/CODEX32.md` §8.4).
        mark: Option<faraday_kernel::session::Mark>,
    },
    /// **Import a key file**: the visit of the stick that is in, from this page.
    Stick,
    /// The Krux code form's way to a code: the parent opens the code's sheet over this page. The
    /// code is sealed, and what it came from is all this carries.
    #[withheld]
    Krux(KruxFrom),
    /// **Open {vault}**: the vault of this file in Files is unlocked, and the person comes back
    /// here.
    Unlock(FileId, faraday_text::Text),
    /// **Open a vault**, with no vault file held: the vaults' list opens.
    Vaults,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The form pick and the word grid under it.
    Ways(ways::Press),
    /// The passphrase's boxes and eye.
    Pass(pass::Press),
    /// Practice's **Use a sample**, from the host strip: the next sample not loaded, put in as
    /// typed words or as the next part.
    Sample,
    /// **Paste words**, from the host strip in Practice: the clipboard's words go in as typed.
    Paste,
    /// Practice's **Use faraday**, from the host strip: the sample passphrase in the field and
    /// its repeat.
    UseFaraday,
    /// Add key on the words form.
    Add,
    /// Clear.
    Clear,
    /// Add the typed text as one more share, string or part.
    Part,
    /// Make the key of the parts, or of the line typed.
    Recover,
    /// A field of the form pressed: neither passphrase field has the focus.
    Field,
    /// The passphrase's chip: its field opens or closes.
    Passphrase,
    /// Scan a SeedQR.
    Scan,
    /// **Import a key file**, with a stick in: Files opens on the stick, and the key file brought
    /// in loads when the stick is pulled.
    Stick,
    /// The Krux code form's **Scan a Krux code**.
    KruxScan,
    /// A file of its **From Files**.
    KruxFile(FileId),
    /// Check a signer's **Load from vault**: the seed of this fingerprint an open vault keeps.
    LoadFromVault(Fingerprint),
    /// Check a signer's **Open {vault}**: the locked vault of this file in Files.
    Unlock(FileId),
    /// Check a signer's **Open a vault**, with no vault file held.
    OpenVaults,
    /// The correction of a codex32 string whose checksum fails (`docs/CODEX32.md` §8.4): the tick
    /// Suggest corrections, and what stands in place of the line while a correction is proposed.
    Correct(ways::correct::Press),
    /// **Check a string** on the codex32 form, and its worksheet (`docs/CODEX32.md` §8.3).
    Check(ways::check::Press),
    /// **Make the rest** or **Add a share** on the codex32 form, pressed again to load the key.
    More(More),
    /// The re-entry's field pressed: the changed boxes have the keys.
    Retype,
    /// Keep the codex32 string held at the index typed.
    Keep,
    /// Replace the string held with the one typed.
    Replace,
    /// A key typed on the word grid, from the route the runtime sends keys through (04 §12.6.7).
    Words(Typed),
    /// A key typed in the line of a form typed as text (a share, a string, a key, a seed), from
    /// the same route: private, whichever form.
    Line(Typed),
    /// A key typed in the passphrase's boxes, from the same route; whether it was drawn or a
    /// keyboard's goes with it.
    PassKey(Typed),
    /// A word the keyed grid offers, by its place in the strip.
    Candidate(u8),
    /// A press on a cell of the grid, which places the caret: the characters of the words before
    /// it, or the place of the word of a keyed list to open again.
    WordsAt(usize),
}
