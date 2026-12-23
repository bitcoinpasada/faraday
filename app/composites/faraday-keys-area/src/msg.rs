use faraday_kernel::{Ending, Gate, Message, SampleAsk, ScanFor};
use faraday_present::{FlowPress, Pressed};
use faraday_text::secret::SecretText;

use crate::{Ask, Page};

/// A message the area's update takes.
#[derive(Message)]
pub enum Msg {
    /// A message from the key gen page.
    KeyGen(faraday_keygen::Msg),
    /// A message from the randomness page.
    Randomness(faraday_randomness::Msg),
    /// A message from the codex shares page.
    CodexShares(faraday_codex_shares::Msg),
    /// A message from the add key page.
    AddKey(faraday_add_key::Msg),
    /// A message from the krux page.
    Krux(faraday_krux::Msg),
    /// A message for the Krux tool's dice entry (Generate with dice), the randomness feature's.
    KruxDice(faraday_randomness::Msg),
    /// A message from the sheet that opens a Krux code over any page.
    KruxSheet(faraday_krux::Msg),
    /// A page asks for a Krux code to be opened: the page it is for, and where the code is.
    /// Withheld: the code is a secret's.
    #[withheld]
    OpenKrux(crate::KruxFor, faraday_kernel::KruxFrom),
    /// The seed that sheet's code held, on its way to the page it was opened for. Withheld: it is
    /// the seed.
    #[withheld]
    KruxHeld(Box<faraday_seeds::Opening>),
    /// The note a code held, opened on that sheet or by the Krux tool, used as the next seed's
    /// passphrase: `sheet` where the sheet opened it, for the page that asked. Withheld: it may be
    /// one.
    #[withheld]
    KruxCarried {
        /// The sheet's, not the tool's.
        sheet: bool,
        /// The note.
        note: SecretText,
    },
    /// What that sheet's code held that the scanner reads, on its way to be taken where its kind
    /// goes for the page it was opened for. Withheld: it may be a secret.
    #[withheld]
    KruxContents(faraday_port::bytes::Bytes),
    /// What a Krux code held went nowhere where it was opened: the sheet (`true`) or the Krux
    /// codes tool says why.
    KruxHanded(bool, faraday_krux::Handed),
    /// A message from the bip85 page.
    Bip85(faraday_bip85::Msg),
    /// A message from the convert page.
    Convert(faraday_convert::Msg),
    /// A message from the vanity page.
    Vanity(faraday_vanity::Msg),
    /// A message from the secure boot page.
    SecureBoot(faraday_secure_boot::Msg),
    /// New key chose Make codex32 shares: the worksheet begins, told what the device holds.
    OpenCodex32,
    /// Make a new wallet's single key, backed up as codex32 shares, asked for its key: New
    /// key's page opens on the worksheet begun for it, with no "the secret alone" (F240).
    Codex32ForWallet,
    /// Tools' SLIP-39 shares tile: New key opens on Make SLIP-39 shares.
    NewShares,
    /// The worksheet went on with shares made by hand: it closes, and Add a key opens on its
    /// codex32 form, Make the rest on with the Scheme card's strings in all. Begun for Make a new
    /// wallet's slot, the worksheet opened on the strings typed fills it, and a key loaded from the
    /// form goes back as [`Msg::SlotHeld`]'s does.
    Codex32ByHand {
        /// The worksheet was begun for a wallet's slot.
        slot: bool,
        /// The strings in all.
        n: u8,
    },
    /// Add a key's codex32 strings make more of their set: the worksheet opens on them, over New
    /// key's page. Withheld: the strings are secrets.
    #[withheld]
    Codex32Given {
        /// What they make.
        kind: faraday_add_key::More,
        /// The strings in all chosen before, 0 for none.
        rest_n: u8,
        /// The strings.
        strings: Vec<faraday_bip::codex32::Codex32>,
        /// The strongest mark they carry.
        mark: Option<faraday_kernel::session::Mark>,
    },
    /// New key opened for Make a new wallet's single key chose a way of adding a key already
    /// held: the worksheet begun for the slot closes, and Add a key opens for the slot on the
    /// form of this code, or on its Scan where none is given; its key goes back as
    /// `Out::SlotTyped`.
    SlotHeld(Option<u8>),
    /// A spend is short of a key of this loaded wallet: Add a key opens begun for it on the form
    /// of this code, taking only a key of that wallet. `part` is a codex32 string or a SLIP-39
    /// share the wallet's key scanner read, which goes in as typed.
    #[withheld]
    ForSpend {
        /// The spend's wallet.
        wallet: faraday_kernel::WalletId,
        /// The form, by its code in the table of forms.
        form: u8,
        /// A part the camera read.
        part: Option<SecretText>,
    },
    /// A page of the area was left: each built child hears `Notice::Left` (A13).
    Left,
    /// Back from the worksheet's first card, to New key's Start: what the worksheet held goes,
    /// once the person says so where it holds entries.
    SheetDiscard,
    /// This page of the area was left for another: as `Left`, but Add a key, whose page is Entry
    /// alone, is told only when Entry is the page left. Entry opened from another page of the
    /// area was begun for it (a slot's form, the worksheet's shares made by hand) before this
    /// reaches the area, and a Left then would drop that begin.
    PageLeft(crate::Page),
    /// The Devices sheet was put away without an answer: no reveal waits.
    Dropped,
    /// A press on a drawn hit.
    Press(Press),
    /// A key typed on a page of the area: the page's feature takes it for its field.
    #[withheld]
    Key(Page, faraday_port::event::Key),
    /// A child's reveal or scan on its way up: the area remembers which child asked, then asks.
    Asked(Ask),
    /// The device check cleared a gate: the child that asked under it is told, and no other.
    Cleared(Gate),
    /// The scan feature read this text: the child that asked for a scan is told, and no other.
    #[withheld]
    Scanned(SecretText),
    /// The scan feature read this code, which is no text (a CompactSeedQR): the child that asked
    /// is told, and no other.
    #[withheld]
    ScannedCode(faraday_port::bytes::Bytes),
    /// Add randomness turned the camera on or off: the area records it as the holder and tells
    /// its parent.
    RandomnessCamera(bool),
    /// A camera fact of the stream the area holds: it goes to Add randomness while it holds the
    /// camera, and is dropped (a frame wipes as it drops) otherwise. Withheld: a frame.
    #[withheld]
    CameraFact(faraday_port::event::CameraFact),
    /// Another child of the parent took the camera: Add randomness's camera is off.
    CameraTaken,
    /// The scan ended with Type the words instead: Add a key, where it asked, opens on its words
    /// form; the other children have no more to do.
    TypeWords,
    /// Explore opened Convert a seed on a key: it opens on To with the key chosen.
    OpenConvert(faraday_convert::Fingerprint),
    /// A key's details opened a tool of the area: it opens with the key, by its fingerprint,
    /// picked as a press on its row would pick it. A tool the area does not hold opens nothing.
    OpenOn(faraday_kernel::Tool, [u8; 4]),
    /// New key chose a key already held: Add a key opens on the form of this code.
    OpenAddKey(u8),
    /// Tools' Restore from SLIP-39 shares, Codex32 and Seed XOR tiles: Add a key opens for
    /// itself on the form of this code, and what was begun for a slot or a spend and left is
    /// dropped.
    OpenForm(u8),
    /// Tools' Make codex32 shares tile: New key opens with the codex32 worksheet begun.
    NewCodex32,
    /// Tools' Make Seed XOR parts tile: Convert a seed opens afresh with Seed XOR chosen.
    OpenMakeXor,
    /// Tools' Scan a SeedQR tile: Add a key opens on its words form with its Scan begun.
    OpenSeedQr,
    /// A tool of the area (Convert, Vanity address) asks for a key: Add a key opens for
    /// itself, and what was begun for a slot or a spend and left is dropped.
    AddKeyForTool,
    /// A read card's **Add this key** on a seed: Add a key begins afresh for itself, whatever form
    /// was left chosen, and the seed sheet asks how the seed loads. Withheld: the code is a seed.
    #[withheld]
    AddKeySeed(faraday_port::bytes::Bytes),
    /// Restore's open slot asks Add a key for its seed: it begins as this says, on the form of
    /// this code where one was pressed (the words otherwise), and its key goes back as `Out::Took`.
    ForSlot(faraday_add_key::Begin, Option<u8>),
    /// As `ForSlot`, with the file of Files the slot's seed, or a share of it, is in.
    ForSlotFile(faraday_add_key::Begin, faraday_kernel::FileId),
    /// Files' Load, on one share of a seed: Add a key opens on the share's form with it in.
    AddFile(faraday_kernel::FileId),
    /// The loads of Add a key's stick visit are over: the first key that loaded goes where Add a
    /// key's would, and with none the slot it was begun for waits no more.
    Brought(Option<faraday_add_key::Added>),
    /// Add a key, begun for Child seeds, added this key: it stands picked there.
    ChildTook(faraday_bip::keys::Fingerprint),
    /// The flow Add a key was begun for waits for no key any more: Add a key was left,
    /// or the stick's visit begun from it.
    SlotGone,
    /// Spend from a backup's scanner read this part of a key: Add a key opens on the form of this
    /// code with it in, and the key it completes goes back as `Out::SpendTook`.
    #[withheld]
    SpendPart(u8, SecretText),
    /// The Scan of this key slot (from 0) of Make a new wallet read a part of a key: Add a key
    /// opens on the form of this code with it in, and the key its set makes goes back as
    /// `Out::SlotKey`.
    #[withheld]
    SlotPart(u8, u8, SecretText),
    /// Add a key for itself on the form of this code, from a page outside this area: a codex32
    /// worksheet under way is kept, as it handed nothing over.
    AddKeyOn(u8),
    /// A backup's round after its lock asks for one codex32 string of a key loaded: Add a key opens
    /// on its codex32 form for it, and it goes back as `Out::StringKept`.
    TypeString(faraday_kernel::session::WantedString),
    /// Add a key's own Scan, or New key's, read a part of a key, with its form's code.
    #[withheld]
    PartScanned(u8, SecretText),
    /// Add a key's own Scan, or New key's, read a whole seed, as the camera gave it.
    #[withheld]
    SeedScanned(faraday_port::bytes::Bytes),
    /// Add a key's own Scan, or New key's, read a Krux code, whole: its sheet asks the passphrase.
    #[withheld]
    KruxScanned(faraday_port::bytes::Bytes),
    /// Check a signer asks for a key by its fingerprint: Add a key opens for it, on the ways in
    /// to its seed where it signed (`seed`), and the key loaded goes back to the Result
    /// (`docs/SIGNER-CHECK.md` §12).
    LoadFor {
        /// The key's master fingerprint.
        fingerprint: [u8; 4],
        /// A key that signed: its seed must make the fingerprint.
        seed: bool,
    },
}

impl Msg {
    /// Back over the sheet that opens a Krux code: its Cancel, which stops an open under way and
    /// else closes it.
    #[must_use]
    pub fn krux_sheet_cancel() -> Msg {
        let cancel = faraday_krux::Own::Press(faraday_krux::Press::CancelRead);
        Msg::KruxSheet(faraday_kernel::FlowMsg::Own(cancel))
    }

    /// Add a key on its words, begun for Spend from a backup: its key goes back as
    /// `Out::SpendTook`.
    #[must_use]
    pub fn words_for_spend() -> Msg {
        let begun = faraday_add_key::Begin {
            back: faraday_add_key::Back::SpendBackup,
            ..faraday_add_key::Begin::add_a_key()
        };
        Msg::ForSlot(begun, Some(faraday_forms::Form::Words.code()))
    }

    /// The message a Tools tile of the area's sends (Restore from SLIP-39 shares, Codex32, Seed
    /// XOR, Scan a SeedQR, Make codex32 shares, Make Seed XOR parts), as `main`'s catalogue opened
    /// each; a tool of another area has none.
    #[must_use]
    pub fn for_tool(tool: faraday_kernel::Tool) -> Option<Msg> {
        use faraday_forms::Form;
        use faraday_kernel::Tool;
        Some(match tool {
            Tool::RestoreSlip39 => Msg::OpenForm(Form::Slip39.code()),
            Tool::Codex32 => Msg::OpenForm(Form::Codex32.code()),
            Tool::SeedXor => Msg::OpenForm(Form::Xor.code()),
            Tool::SeedQr => Msg::OpenSeedQr,
            Tool::MakeCodex32 => Msg::NewCodex32,
            Tool::MakeSeedXor => Msg::OpenMakeXor,
            _ => return None,
        })
    }

    /// The vault page under the Secure Boot keys sheet was left: the sheet goes off the screen.
    #[must_use]
    pub fn secure_boot_left() -> Msg {
        Msg::SecureBoot(faraday_secure_boot::Msg::Away)
    }

    /// That page is shown again: the sheet is up again.
    #[must_use]
    pub fn secure_boot_back() -> Msg {
        Msg::SecureBoot(faraday_secure_boot::Msg::Again)
    }

    /// The Secure Boot keys sheet goes down.
    #[must_use]
    pub fn secure_boot_close() -> Msg {
        Msg::SecureBoot(faraday_secure_boot::Msg::Close)
    }

    /// Whether this loads a key that waits under the Pull sheet while a stick is in: BIP-85's
    /// Load as a key (`faraday_bip85::loads_a_key`), and the two ways to a code of Add a key's
    /// Krux code form.
    #[must_use]
    pub fn waits_for_the_stick(&self) -> bool {
        match self {
            // The scan of a SeedQR loads a key, as Add a key's Scan does; Make codex32 shares
            // is a New key, which waits as New key does.
            Msg::OpenSeedQr | Msg::NewCodex32 => true,
            Msg::Bip85(m) => faraday_bip85::loads_a_key(m),
            Msg::Press(Press::Bip85(p)) => {
                faraday_bip85::loads_a_key(&faraday_bip85::Msg::from(p.clone()))
            }
            Msg::AddKey(faraday_add_key::Msg::Press(p)) | Msg::Press(Press::AddKey(p)) => {
                use faraday_add_key::Press as A;
                matches!(p, A::KruxScan | A::KruxFile(_))
            }
            _ => false,
        }
    }

    /// New key opened on its own (Tools, Home): a flow begun for a wallet's codex32 slot begins
    /// again with every way of making a key; any other is kept as it was left.
    #[must_use]
    pub fn new_key_alone() -> Msg {
        Msg::KeyGen(faraday_kernel::FlowMsg::Own(
            faraday_keygen::Own::Codex32Slot(false),
        ))
    }

    /// Back on the worksheet: one card back.
    #[must_use]
    pub fn sheet_back() -> Msg {
        Msg::CodexShares(faraday_codex_shares::Msg::Back)
    }

    /// Back over the correction of a codex32 string on Add a key: Check the boxes, the string back
    /// as typed.
    #[must_use]
    pub fn correction_back() -> Msg {
        Msg::AddKey(faraday_add_key::Msg::check_the_boxes())
    }

    /// Back from the worksheet's first card: what it held goes, asked about first.
    #[must_use]
    pub fn sheet_discard() -> Msg {
        Msg::SheetDiscard
    }

    /// The codex32 sample the worksheet asked for (`SampleAsk::Codex32`), answered.
    #[must_use]
    pub fn codex32_sample(set: Vec<faraday_bip::codex32::Codex32>) -> Msg {
        Msg::CodexShares(faraday_codex_shares::Msg::Sample(set))
    }
}

impl From<Press> for Msg {
    /// A child whose page presses nothing yet has no arm that reaches it; the ticket that gives
    /// it a press routes it here as the flows' are.
    fn from(press: Press) -> Msg {
        match press {
            Press::KeyGen(p) => Msg::KeyGen(p.into()),
            Press::Randomness(p) => Msg::Randomness(p.into()),
            Press::CodexShares(p) => Msg::CodexShares(p.into()),
            Press::AddKey(p) => Msg::AddKey(p.into()),
            Press::Krux(p) => Msg::Krux(p.into()),
            Press::KruxSheet(p) => Msg::KruxSheet(p.into()),
            Press::Bip85(p) => Msg::Bip85(p.into()),
            Press::Convert(p) => Msg::Convert(p.into()),
            Press::Vanity(p) => Msg::Vanity(p.into()),
            Press::SecureBoot(p) => Msg::SecureBoot(p.into()),
        }
    }
}

/// What the composite tells its parent.
#[derive(Message)]
pub enum Out {
    /// Opens a page.
    Open(Page),
    /// Opens the guide at a section key (New key's strip's info button).
    Guide(&'static str),
    /// Leaves the area with the given ending.
    Leave(Ending),
    /// Asks for a scan for the given purpose.
    Scan(ScanFor),
    /// Turns the camera on or off.
    Camera(bool),
    /// A camera came on for an ask Add randomness has ended since: the parent turns it off where
    /// no child holds the camera.
    CameraLate,
    /// Asks for a reveal behind the given gate.
    Reveal(Gate),
    /// Asks for a sample of the given kind.
    Sample(SampleAsk),
    /// A secret Convert or BIP-85 made, offered to the Secret out sheet. Withheld: it is the secret.
    #[withheld]
    Secret(Box<faraday_kernel::SecretOut>),
    /// A public value to show as a code on the QR sheet: what it is, and its text.
    Code(faraday_kernel::CodeOf, faraday_text::Text),
    /// Open a tool's page (BIP-85's Make a wallet, Explore, and the vaults).
    Go(faraday_kernel::Tool),
    /// Make a new wallet from the key with this fingerprint (BIP-85's Make a wallet).
    MakeWallet([u8; 4]),
    /// Explore the loaded key at this place.
    Explore(u8),
    /// The SLIP-39 shares of this key made here are typed back: it waits no more, unless a
    /// wallet's backup keeps it.
    Checked(faraday_kernel::KeyId),
    /// Add a key, begun for Restore's open slot, has the slot's seed: its fingerprint.
    Took(faraday_add_key::Added),
    /// Add a key, begun for Make a new wallet's single key, has the key of the codex32 shares
    /// typed there: its fingerprint, for the slot.
    SlotTyped(faraday_add_key::Added),
    /// Add a key's own Scan read a whole seed: the parent opens the seed sheet on it, whose choice
    /// goes back to Add a key (`faraday_add_key::Msg::Entered`).
    #[withheld]
    EntrySeed(faraday_port::bytes::Bytes),
    /// The key a share read on the Scan of this key slot (from 0) of Make a new wallet completed.
    SlotKey(u8, faraday_add_key::Added),
    /// The key file Add a key's stick visit brought in loaded, and Add a key was begun for no flow
    /// that takes it: the parent shows where it stands.
    KeyStands,
    /// Add a key's stick way in: the visit of a stick asked for from its page.
    Stick,
    /// Add a key, begun for Spend from a backup, has its seed.
    SpendTook(faraday_add_key::Added),
    /// Add a key, begun for the string a backup's round asked for, has it kept with its key.
    StringKept,
    /// The worksheet begun for Make a new wallet loaded the key its set makes: the set's plain
    /// facts, for the wallet's slot.
    Codex32Made(faraday_codex_shares::Locked),
    /// A seed a Krux code held, for the seed sheet. Withheld: it is the seed.
    #[withheld]
    Seed(Box<faraday_seeds::Opening>),
    /// The seed a Krux code opened for the Seed card held, in words. Withheld: it is the seed.
    #[withheld]
    CardSeed(SecretText),
    /// The seed a Krux code opened for What do you have? held. Withheld: it is the seed.
    #[withheld]
    IntakeSeed(Box<faraday_seeds::Opening>),
    /// The seed a Krux code read on the Scan of this key slot (from 0) of Make a new wallet held.
    /// Withheld: it is the seed.
    #[withheld]
    SlotSeed(u8, Box<faraday_seeds::Opening>),
    /// The seed a Krux code read by a wallet's key scanner held: it is matched to that wallet's
    /// missing keys. Withheld: it is the seed.
    #[withheld]
    WalletSeed(faraday_kernel::WalletId, Box<faraday_seeds::Opening>),
    /// The seed a Krux code read on Add a key's own Scan held: the seed sheet's choice goes back to
    /// Add a key. Withheld: it is the seed.
    #[withheld]
    EntryOpened(Box<faraday_seeds::Opening>),
    /// A note a Krux code held, used as a passphrase: carried to the next seed's passphrase
    /// fields. Withheld: it may be a passphrase.
    #[withheld]
    Carry(SecretText),
    /// A Krux code that held something public was opened: a note carried is forgotten.
    Forget,
    /// What a Krux code held that the scanner reads, to be taken where its kind goes: for the page
    /// the sheet was opened for, or none for the Krux codes tool's own read. Withheld: it may be
    /// a secret.
    #[withheld]
    KruxContents(Option<crate::KruxFor>, faraday_port::bytes::Bytes),
    /// A take-away's Write: the files of a Krux code that wait in the Outbox, by name, for the
    /// stick's visit to write.
    Write(Vec<faraday_text::Text>),
    /// The Secure Boot keys sheet's Back up first: the keys wait for their backup, whose flow
    /// opens, resumed where it stands: the one that made the keys of this owner GUID.
    BackUpSecureBoot([u8; 16]),
    /// The Secure Boot keys sheet asks for Set the time before it makes enrolment files: the
    /// settings owner's page opens, and the sheet's page is shown again when it is done.
    SetTime,
    /// Add a key's **Open {vault}** for Check a signer's seed: the vault of this file is unlocked,
    /// and the person comes back to Add a key.
    Unlock(faraday_kernel::FileId, faraday_text::Text),
    /// Add a key's **Open a vault** for Check a signer's seed, with no vault file held: the
    /// vaults' list opens.
    Vaults,
    /// The backup flow's Make of Secure Boot keys came to this, for the flow's ask: the keys, or
    /// why none. Withheld and boxed: the record holds the private keys.
    #[withheld]
    SecureBootMade(
        faraday_kernel::Ticket,
        Box<Result<faraday_secure_boot::Built, faraday_secure_boot::MakeRefusal>>,
    ),
}

/// What a press on a child's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press on the key gen page.
    KeyGen(FlowPress<faraday_keygen::Step, faraday_keygen::Press>),
    /// A press on the randomness page.
    Randomness(faraday_randomness::Press),
    /// A press on the codex shares page.
    CodexShares(faraday_codex_shares::Press),
    /// A press on the add key page.
    AddKey(faraday_add_key::Press),
    /// A press on the krux page.
    Krux(FlowPress<faraday_krux::Step, faraday_krux::Press>),
    /// A press on the sheet that opens a Krux code.
    KruxSheet(FlowPress<faraday_krux::Step, faraday_krux::Press>),
    /// A press on the bip85 page.
    Bip85(FlowPress<faraday_bip85::Step, faraday_bip85::Press>),
    /// A press on the convert page.
    Convert(FlowPress<faraday_convert::Step, faraday_convert::Press>),
    /// A press on the vanity page.
    Vanity(FlowPress<faraday_vanity::Step, faraday_vanity::Press>),
    /// A press on the secure boot page.
    SecureBoot(faraday_secure_boot::Press),
}
