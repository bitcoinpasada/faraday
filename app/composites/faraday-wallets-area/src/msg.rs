use faraday_kernel::{Ending, FileId, Gate, Message, SampleAsk, ScanFor, Tool};
use faraday_present::{FlowPress, Pressed};
use faraday_text::secret::SecretText;

use crate::{Ask, Page};

#[derive(Message)]
/// A message the wallets composite takes.
pub enum Msg {
    /// A message for the Wallets feature.
    Wallets(faraday_wallets::Msg),
    /// A message for the Create feature.
    Create(faraday_create::Msg),
    /// A message for the Restore feature.
    Restore(faraday_restore::Msg),
    /// A message for the seeds feature.
    Seeds(faraday_seeds::Msg),
    /// A message for the public files feature.
    PublicFiles(faraday_public_files::Msg),
    /// A message for the core import feature.
    CoreImport(faraday_core_import::Msg),
    /// A message for Explore, the addresses feature.
    Addresses(faraday_addresses::Msg),
    /// A message for the Check an address flow.
    Check(faraday_addresses::CheckMsg),
    /// A message for the silent payments feature.
    Silent(faraday_silent::Msg),
    /// A message for the backup feature.
    Backup(faraday_backup::Msg),
    /// A message for the backup flow feature.
    BackupFlow(faraday_backup_flow::Msg),
    /// A message for the backups list feature.
    BackupsList(faraday_backups_list::Msg),
    /// A place's row of the Backups page was pressed on this wallet.
    BackupPlace(faraday_kernel::WalletId, faraday_plan::At),
    /// A message for the spend backup feature.
    SpendBackup(faraday_spend_backup::Msg),
    /// A register sheet's ticks for wallet `wallet`, which the sheet asked about as `from`: the
    /// keys the person said they compared on the device, one per key of `from`. The Wallets
    /// feature merges them key by key (`Msg::Ticked`); while it does not hold the wallet yet,
    /// they wait for the wallet to come.
    Registered {
        /// The wallet registered.
        wallet: faraday_kernel::WalletId,
        /// The policy the sheet asked about.
        from: Box<faraday_bip::policy::WalletPolicy>,
        /// One tick per key of `from`.
        ticks: Vec<bool>,
    },
    /// Spend's Review ticked or unticked key `key` of wallet `wallet`: the Wallets feature toggles
    /// it as a press on the wallet's card does (`Press::Tick`).
    TickKey {
        /// The wallet the key is of.
        wallet: faraday_kernel::WalletId,
        /// The key's place among the wallet's keys.
        key: u8,
    },
    /// A change to the notes a wallet's plan keeps, from the chart, to be written by the vault
    /// owner.
    Notes(faraday_kernel::WalletId, faraday_wallets::NoteChange),
    /// The vault owner's answer to it: what the change was, and what the owner answered.
    Noted(
        crate::notes::Noting,
        Result<(), faraday_kernel::vaults::PlanRefusal>,
    ),
    /// A press on a child's page.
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
    /// Spend from a backup's intake scanner read a seed.
    #[withheld]
    SpendSeed(faraday_port::bytes::Bytes),
    /// The seed a Krux code that scanner read held, once its passphrase opened it.
    #[withheld]
    SpendOpened(Box<faraday_seeds::Opening>),
    /// Spend from a backup's scanner read a part of a key: a SLIP-39 share or a codex32 string.
    #[withheld]
    SpendPart(faraday_port::bytes::Bytes),
    /// Files' Spend from backup on this wallet file: the tab starts on it.
    SpendFile(FileId),
    /// Files' Spend from backup on this file of seed words: the tab takes its seed.
    SpendWords(FileId),
    /// Spend from a backup's scanner read a code that is kept in Files: a PSBT (`true`), or a
    /// wallet's description or split sheet.
    #[withheld]
    SpendCode(bool, faraday_port::bytes::Bytes),
    /// Add a key, opened for Spend from a backup, has its seed: its page opens again.
    SpendCame(faraday_restore::Fingerprint),
    /// The codex32 string a backup's round asked for is kept with its key: the round goes on.
    StringKept,
    /// Spend from a backup asks Add a key or the seeds sheet for a seed or its passphrase.
    SpendAsks(faraday_spend_backup::Ask),
    /// The scan sheet's Type the words: the child that asked for the scan goes on to it.
    TypeWords,
    /// Practice's sample on the Krux code item's scan: Back up takes the code made as its copy.
    OwnCode,
    /// The scan feature read a whole code that is no UTF-8 (a binary PSBT), as its bytes: the
    /// child that asked for a scan is told, and no other.
    #[withheld]
    ScannedCode(faraday_port::bytes::Bytes),
    /// The scan ended with Cancel or Done, or by a way over from its read card: the child that
    /// asked stops waiting for its code.
    ScanClosed,
    /// A page of the area is opened: the opener sends this beside `Out::Open`'s page, for the
    /// page that works its reading out on opening. Explore is the one that does.
    Show(Page),
    /// A page of the area was left: no ask waits for an answer.
    Left,
    /// The Devices sheet was put away without an answer: no reveal waits.
    Dropped,
    /// Make a new wallet begins from this wallet, and its page opens (Restore's Another wallet
    /// from these seeds).
    CreateFrom(faraday_kernel::WalletId),
    /// Make a new wallet begins as the one this wallet's money moves to, and its page opens (the
    /// chart's Move the money after a mark).
    MoveMoneyFrom(faraday_kernel::WalletId),
    /// A Tools tile of one kind of wallet: Make a new wallet opens on that kind.
    CreateOn(faraday_create::NewKind),
    /// Spend from a backup begins on this wallet, and its page opens (the wallet card's Spend from
    /// this wallet, Make a new wallet's Move the money).
    SpendFrom(faraday_kernel::WalletId),
    /// Add a key, opened for Restore's open slot, has its seed: Restore takes it and its page
    /// opens again.
    SlotTook(faraday_restore::Fingerprint),
    /// Make codex32 shares, opened for Make a new wallet's single key, loaded the key: Make a
    /// new wallet takes it into the slot.
    Codex32Made(faraday_create::SharesMade),
    /// Add a key, opened on its codex32 form for Make a new wallet's single key's shares made by
    /// hand, loaded the key: Make a new wallet takes it into the slot and its page opens again.
    SlotTyped(faraday_restore::Fingerprint),
    /// Add a key's own Scan read a seed: the seed sheet opens on it, and its choice goes back to Add
    /// a key as `Out::Entered`.
    #[withheld]
    EntrySeed(faraday_port::bytes::Bytes),
    /// A slot's Scan of Make a new wallet read a seed: the seed sheet opens on it, for the slot.
    #[withheld]
    SlotSeed(faraday_port::bytes::Bytes),
    /// A slot's Scan of Make a new wallet read a Krux code: its sheet opens on it, for the slot
    /// (`Out::SlotKrux`).
    #[withheld]
    SlotKrux(faraday_port::bytes::Bytes),
    /// A slot's Scan of Make a new wallet read a codex32 string or a SLIP-39 share, with its form's
    /// code: Add a key's form opens with it in, for the slot (`Out::SlotPart`).
    #[withheld]
    SlotPart(u8, SecretText),
    /// Public files put a file made for this wallet in the Outbox: the wallet's backup flow, past its
    /// lock, takes it for the plan's file of the name (`docs/BACKUP-FLOW.md` §10.2).
    PublicWent {
        /// The wallet.
        wallet: faraday_kernel::WalletId,
        /// The file's name.
        name: faraday_text::Text,
        /// Which file of the Outbox it is.
        file: faraday_kernel::FileId,
    },
    /// Back up was begun on a wallet, wherever it was begun: Make a new wallet no longer takes the
    /// wallet back, and the wallet's backup flow answers with the marks it carried across its lock
    /// (`docs/BACKUP-FLOW.md` §10.2).
    BackUpBegun {
        /// The wallet.
        wallet: faraday_kernel::WalletId,
        /// The wallet's descriptor checksum, which the flow knows the wallet by.
        checksum: faraday_text::Text,
        /// What tells the wallet in any order of its keys (`faraday_kernel::vaults::wallet_same`).
        same: faraday_text::Text,
    },
    /// The key a seed or a share read on the Scan of this key slot (from 0) of Make a new wallet
    /// loaded: it fills the slot.
    SlotKey(u8, faraday_restore::Fingerprint),
    /// The SLIP-39 shares of this key made here are typed back in Add a key, or Back up's plan
    /// keeps it only on paper and its other items are done: the session releases it, unless a
    /// wallet's backup here keeps it until its last stick is written.
    Checked(faraday_kernel::KeyId),
    /// **Back up this key** on a key's details: Back up opens on the wallet picked for the key.
    BackUpKey(faraday_kernel::KeyId),
    /// **Continue the backup of {key}** on Home or in the session pane: the wallet's backup flow
    /// that keeps the key held past its lock, else the backup of a wallet that keeps its seed, each
    /// as it was left; Wallets where neither is here.
    FinishKey(faraday_kernel::KeyId),
    /// The session released such a key.
    Released,
    /// Back up's quick paper backup, begun from Make a new wallet, is complete at its match
    /// (`docs/BACKUP-FLOW.md` §19.7): the creation ends, so the idle lock comes back, while Back
    /// up's end card stays on the screen.
    BackedUp,
}

impl Msg {
    /// Whether this begins a key's making on Make a new wallet's Keys card, which waits under
    /// the Pull sheet while a stick is in (`faraday_create::begins_a_making`).
    #[must_use]
    pub fn begins_a_making(&self) -> bool {
        match self {
            Msg::Create(m) => faraday_create::begins_a_making(m),
            Msg::Press(Press::Create(p)) => {
                faraday_create::begins_a_making(&faraday_create::Msg::from(p.clone()))
            }
            _ => false,
        }
    }

    /// A seed was read elsewhere (a Krux code a keys page opened): the seed sheet asks how it
    /// loads.
    #[must_use]
    pub fn seed_read(opening: faraday_seeds::Opening) -> Msg {
        Msg::Seeds(faraday_seeds::Msg::Open(opening))
    }

    /// The seed a Krux code read on the Scan of key slot `slot` (from 0) of Make a new wallet held:
    /// the seed sheet asks how it loads, for the slot.
    #[must_use]
    pub fn slot_opened(slot: u8, opening: faraday_seeds::Opening) -> Msg {
        let on = faraday_seeds::Scanned::Slot(slot);
        Msg::Seeds(faraday_seeds::Msg::CodeOpened(on, opening))
    }

    /// A cosigner's key a Krux code read on the Scan of key slot `slot` (from 0) of Make a new
    /// wallet held: it goes to that slot, as a key read there does.
    #[must_use]
    pub fn slot_key(slot: u8, key: &str) -> Msg {
        Msg::Create(faraday_kernel::FlowMsg::Own(faraday_create::Own::Offered(
            slot,
            faraday_text::Text::of(key),
        )))
    }

    /// The seed a Krux code read by the key scanner of `wallet` held: it goes on as a SeedQR read
    /// there does ([`Msg::wallet_seed`]).
    #[must_use]
    pub fn wallet_opened(wallet: faraday_kernel::WalletId, opening: faraday_seeds::Opening) -> Msg {
        let on = faraday_seeds::Scanned::Wallet(wallet);
        Msg::Seeds(faraday_seeds::Msg::CodeOpened(on, opening))
    }

    /// The seed a Krux code read on Add a key's own Scan held: the seed sheet's choice goes back to
    /// Add a key as [`Out::Entered`].
    #[must_use]
    pub fn entry_opened(opening: faraday_seeds::Opening) -> Msg {
        let on = faraday_seeds::Scanned::AddKey;
        Msg::Seeds(faraday_seeds::Msg::CodeOpened(on, opening))
    }

    /// Home's Scan read a seed (its words, a SeedQR, a CompactSeedQR): the seed sheet asks how
    /// it loads.
    #[must_use]
    pub fn home_seed(code: faraday_port::bytes::Bytes) -> Msg {
        Msg::Seeds(faraday_seeds::Msg::Code(faraday_seeds::Scanned::Home, code))
    }

    /// A wallet's key scanner read a seed: one of its missing keys loads, and for any other the
    /// seed sheet asks a passphrase.
    #[must_use]
    pub fn wallet_seed(wallet: faraday_kernel::WalletId, code: faraday_port::bytes::Bytes) -> Msg {
        Msg::Seeds(faraday_seeds::Msg::Code(
            faraday_seeds::Scanned::Wallet(wallet),
            code,
        ))
    }

    /// Home's Scan read a cosigner's key while a wallet being made waits for one
    /// ([`crate::State::awaits_cosigner`]): it is filed and fills the slot that waits.
    #[must_use]
    pub fn home_key(code: faraday_port::bytes::Bytes) -> Msg {
        Msg::Create(faraday_kernel::FlowMsg::Own(
            faraday_create::Own::ScannedElsewhere(code),
        ))
    }

    /// An address a Krux code held: Check an address takes it as one its own Scan read.
    #[must_use]
    pub fn check_address(text: SecretText) -> Msg {
        Msg::Check(faraday_kernel::FlowMsg::Own(
            faraday_addresses::CheckOwn::Scanned(text),
        ))
    }

    /// A passphrase an opened Krux code held, carried to the next seed's passphrase fields.
    #[must_use]
    pub fn carry(passphrase: SecretText) -> Msg {
        Msg::Seeds(faraday_seeds::Msg::Carry(passphrase))
    }

    /// A scan read something that is no seed and no Krux code: a passphrase carried is
    /// forgotten.
    #[must_use]
    pub fn forget_carried() -> Msg {
        Msg::Seeds(faraday_seeds::Msg::Forget)
    }

    /// A private key taken from a read card by its Sweep way: the Sweep sheet opens on it, over
    /// whatever page is shown.
    #[must_use]
    pub fn sweep_card(code: faraday_port::bytes::Bytes) -> Msg {
        Msg::Seeds(faraday_seeds::Msg::Code(faraday_seeds::Scanned::Home, code))
    }

    /// The Sweep sheet closes, its key erased: Back over it. It is the sheet's Done, which
    /// closes it at any stage.
    #[must_use]
    pub fn sweep_close() -> Msg {
        Msg::Seeds(faraday_seeds::Msg::Press(faraday_seeds::Press::SweepDone))
    }

    /// The page under the Sweep sheet is left: the sheet goes off the screen, what was typed or
    /// read kept until a lock (03 A13).
    #[must_use]
    pub fn sweep_left() -> Msg {
        Msg::Seeds(faraday_seeds::Msg::SweepLeft)
    }

    /// The page the Sweep sheet was up over is shown again: the sheet is up as it was.
    #[must_use]
    pub fn sweep_back() -> Msg {
        Msg::Seeds(faraday_seeds::Msg::SweepBack)
    }

    /// A text file of the Inbox is chosen on Check an address, to be read for its addresses.
    #[must_use]
    pub fn check_address_file(id: faraday_kernel::FileId) -> Msg {
        Msg::Check(faraday_kernel::FlowMsg::Own(
            faraday_addresses::CheckPress::File(id).into(),
        ))
    }

    /// The spend open on Spend's page changed, or there is none now. Spend from a backup follows
    /// the one it began, and asks before it gives one up.
    #[must_use]
    pub fn spending(open: Option<faraday_kernel::session::SpendOpen>) -> Msg {
        Msg::SpendBackup(faraday_kernel::FlowMsg::Own(
            faraday_spend_backup::Own::Spending(open),
        ))
    }

    /// Spend from a backup's page is on screen now.
    #[must_use]
    pub fn spend_backup_shown() -> Msg {
        Msg::SpendBackup(faraday_kernel::FlowMsg::Own(
            faraday_spend_backup::Own::Shown,
        ))
    }

    /// A wallet is opened: its page shows (Check a signed message found its address in it).
    #[must_use]
    pub fn open_wallet(id: faraday_kernel::WalletId) -> Msg {
        Msg::Wallets(faraday_wallets::Press::Open(id).into())
    }

    /// The backup of a wallet begins, as Back up on its card begins it.
    #[must_use]
    pub fn back_up(id: faraday_kernel::WalletId) -> Msg {
        Msg::Backup(faraday_kernel::FlowMsg::Own(faraday_backup::Own::Begin {
            wallet: id,
            from: faraday_backup::From::Wallet,
        }))
    }

    /// Finish the backup a key of this wallet waits for: the one under way as it stands, else a new
    /// one.
    #[must_use]
    pub fn finish_backup(wallet: faraday_kernel::WalletId) -> Msg {
        Msg::Backup(faraday_kernel::FlowMsg::Own(faraday_backup::Own::Finish {
            wallet,
        }))
    }

    /// Explore is set on the loaded key at this place (BIP-85's Explore on the key it loaded).
    #[must_use]
    pub fn explore_key(place: u8) -> Msg {
        Msg::Addresses(faraday_addresses::Msg::Press(
            faraday_addresses::Press::Explore(faraday_addresses::ExplorePress::Key(place)),
        ))
    }

    /// The key a codex32 set made for Make a new wallet's single key makes, loaded: the key and
    /// the set's plain facts.
    #[must_use]
    pub fn codex32_made(
        key: faraday_kernel::KeyId,
        identifier: faraday_text::Text,
        k: u8,
        n: u8,
        length: usize,
    ) -> Msg {
        Msg::Codex32Made(faraday_create::SharesMade {
            key,
            identifier,
            k,
            n,
            length,
        })
    }

    /// Make a new wallet from the key `fp`, a held one no wallet uses: the press of Wallets
    /// start's Make a wallet from this key, asked from the session pane's compact box.
    #[must_use]
    pub fn make_from_key(fp: [u8; 4]) -> Msg {
        Msg::Create(faraday_kernel::FlowMsg::Own(faraday_create::Own::FromKey(
            faraday_bip::keys::Fingerprint(fp),
        )))
    }

    /// Start a multisig wallet with the held key `fp` (a key details' offer, whether or not a
    /// wallet uses the key): Make a new wallet with two keys, this one in the first slot.
    #[must_use]
    pub fn multisig_with_key(fp: [u8; 4]) -> Msg {
        Msg::Create(faraday_kernel::FlowMsg::Own(
            faraday_create::Own::MultisigWith(faraday_bip::keys::Fingerprint(fp)),
        ))
    }

    /// Restore takes the held key `fp` in its open slot and opens (a key details' Restore with
    /// this key).
    #[must_use]
    pub fn restore_with_key(fp: [u8; 4]) -> Msg {
        Msg::SlotTook(faraday_restore::Fingerprint(fp))
    }

    /// A key's details' Show xpub QR or Xpub file: the account key of key `fp` of the wallet, with
    /// no sheet of the wallet's Public files.
    #[must_use]
    pub fn account_key(
        wallet: faraday_kernel::WalletId,
        fp: [u8; 4],
        out: faraday_public_files::KeyOut,
    ) -> Msg {
        Msg::PublicFiles(faraday_public_files::Msg::OfKey(wallet, fp, out))
    }

    /// The Silent payments page picks the held key `fp` (a key details' Silent payments offer).
    #[must_use]
    pub fn silent_key(fp: [u8; 4]) -> Msg {
        Msg::Silent(faraday_kernel::FlowMsg::Own(faraday_silent::Own::Press(
            faraday_silent::Press::Key(faraday_bip::keys::Fingerprint(fp)),
        )))
    }

    /// Load the Electrum wallet of the key whose fingerprint is `fp` (`docs/INTEROP.md` §5).
    #[must_use]
    pub fn electrum_wallet(fp: [u8; 4]) -> Msg {
        Msg::Wallets(faraday_wallets::Press::electrum(fp).into())
    }

    /// Files' Load the wallet: Restore begins again on the description the file holds.
    #[must_use]
    pub fn restore_file(id: faraday_kernel::FileId) -> Msg {
        Msg::Restore(faraday_kernel::FlowMsg::Own(faraday_restore::Own::File(id)))
    }

    /// Files' Restore on a file of seed words or one share: Restore stands on Seeds, and its open
    /// slot asks Add a key with the file.
    #[must_use]
    pub fn restore_seed_file(id: faraday_kernel::FileId) -> Msg {
        Msg::Restore(faraday_kernel::FlowMsg::Own(
            faraday_restore::Own::SeedFile(id),
        ))
    }

    /// Files' Restore from the share files: Restore reads them all.
    #[must_use]
    pub fn restore_sheets(ids: Vec<faraday_kernel::FileId>) -> Msg {
        Msg::Restore(faraday_kernel::FlowMsg::Own(faraday_restore::Own::Sheets(
            ids,
        )))
    }

    /// A Bitcoin Core wallet file of the Inbox is chosen on Read a wallet file.
    #[must_use]
    pub fn read_wallet_file(id: faraday_kernel::FileId) -> Msg {
        Msg::CoreImport(faraday_kernel::FlowMsg::Own(
            faraday_core_import::Press::File(id).into(),
        ))
    }

    /// The Secure Boot feature's answer to the backup flow's Make (`Out::MakeSecureBoot`): the
    /// keys, or why none were made.
    #[must_use]
    pub fn secure_boot_made(
        by: faraday_kernel::Ticket,
        made: Result<faraday_backup_flow::MadeKeys, faraday_backup_flow::KeysNotMade>,
    ) -> Msg {
        Msg::BackupFlow(faraday_kernel::FlowMsg::Own(
            faraday_backup_flow::Own::KeysMade(by, Box::new(made)),
        ))
    }

    /// The message a Tools tile of the area's sends (Sweep, and Make a new wallet on a kind), as
    /// `main`'s catalogue opened each; a tool of another area has none.
    #[must_use]
    pub fn for_tool(tool: faraday_kernel::Tool) -> Option<Msg> {
        use faraday_create::NewKind;
        use faraday_kernel::Tool;
        Some(match tool {
            Tool::Sweep => Msg::Seeds(faraday_seeds::Msg::Press(faraday_seeds::Press::SweepOpen)),
            Tool::SingleKey => Msg::CreateOn(NewKind::NativeSegwit),
            Tool::Multisig => Msg::CreateOn(NewKind::Multi),
            Tool::TaprootMultisig => Msg::CreateOn(NewKind::TapMulti),
            Tool::Musig2 => Msg::CreateOn(NewKind::MuSig),
            _ => return None,
        })
    }

    /// The GPG key tile with no vault open, or a key's flow in progress: the backup flow of GPG
    /// keys begins, or the one in progress resumes, and the flow opens its page.
    #[must_use]
    pub fn back_up_gpg() -> Msg {
        Msg::BackupFlow(faraday_kernel::FlowMsg::Own(
            faraday_backup_flow::Own::Begin(faraday_backup_flow::Kind::Gpg),
        ))
    }

    /// A key's page asks for its backup: the flow that made the key of `kind` known by `id` (a GPG
    /// fingerprint, a Secure Boot owner GUID) is shown on its step, and its page opens.
    #[must_use]
    pub fn resume_backup(kind: faraday_backup_flow::Kind, id: &[u8]) -> Msg {
        Msg::BackupFlow(faraday_kernel::FlowMsg::Own(
            faraday_backup_flow::Own::Resume(kind, id.to_vec()),
        ))
    }

    /// Resume on the row of a backup left on its own: the wallet's, or with `wallet` false the
    /// key's from Tools, is shown on its step, and its page opens.
    #[must_use]
    pub fn resume_left(wallet: bool) -> Msg {
        Msg::BackupFlow(faraday_kernel::FlowMsg::Own(
            faraday_backup_flow::Own::ShowLeft(wallet),
        ))
    }

    /// A public key of Files was chosen to restore its GPG key from its paperkey: the backup flow
    /// that restores it is shown, its unfinished one or a new one, and opens its page.
    #[must_use]
    pub fn restore_gpg(file: faraday_kernel::FileId) -> Msg {
        Msg::BackupFlow(faraday_kernel::FlowMsg::Own(
            faraday_backup_flow::Own::Restore(file),
        ))
    }

    /// The Secure Boot keys tile: the backup flow of Secure Boot keys begins, or the one in
    /// progress resumes, and the flow opens its page; in Practice only its Make is refused.
    #[must_use]
    pub fn back_up_secure_boot() -> Msg {
        Msg::BackupFlow(faraday_kernel::FlowMsg::Own(
            faraday_backup_flow::Own::Begin(faraday_backup_flow::Kind::SecureBoot),
        ))
    }
}

impl From<Press> for Msg {
    /// A child whose page presses nothing yet has no arm that reaches it; the ticket that gives
    /// it a press routes it here as the flows' are.
    fn from(press: Press) -> Msg {
        match press {
            Press::Wallets(p) => Msg::Wallets(p.into()),
            Press::Create(p) => Msg::Create(p.into()),
            Press::Restore(p) => Msg::Restore(p.into()),
            Press::Seeds(p) => Msg::Seeds(p.into()),
            Press::PublicFiles(p) => Msg::PublicFiles(p.into()),
            Press::CoreImport(p) => Msg::CoreImport(p.into()),
            Press::Addresses(p) => Msg::Addresses(p.into()),
            Press::Check(p) => Msg::Check(p.into()),
            Press::Silent(p) => Msg::Silent(p.into()),
            Press::Backup(p) => Msg::Backup(p.into()),
            Press::BackupFlow(p) => Msg::BackupFlow(p.into()),
            Press::BackupsList(p) => Msg::BackupsList(p.into()),
            Press::SpendBackup(p) => Msg::SpendBackup(p.into()),
        }
    }
}

/// What the composite tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages.
    Open(Page),
    /// Sign the PSBT in this file of Files: Spend, which the signing area holds, opens on it.
    SignPsbt(faraday_kernel::FileId),
    /// The composite was left with this ending.
    Leave(Ending),
    /// The spend open on Spend's page is given up with Spend from a backup, which starts over, or
    /// ends with this ending.
    SpendGone(Option<Ending>),
    /// Open Add randomness, from the Randomness row above a press that draws the system's.
    AddRandomness,
    /// The key Home's Scan read is in the session (the seed sheet added it, or it was held): the
    /// parent lands on Home with its row marked.
    Landed(faraday_restore::Fingerprint),
    /// A wallet's key scanner read a key, or none to load, and the wallet is still short: the
    /// camera is on again for the next.
    KeyScanOn(faraday_kernel::WalletId),
    /// Ask for a scan for this purpose.
    Scan(ScanFor),
    /// Ask for the device check that gates a reveal.
    Reveal(Gate),
    /// Load a published sample.
    Sample(SampleAsk),
    /// A tool another area holds: the parent opens it.
    Go(Tool),
    /// Make a new wallet's **Unlock {vault}** on a locked vault of Files: the vault owner's Unlock
    /// opens on the file, under the name the vault goes by.
    Unlock(FileId, faraday_text::Text),
    /// Show the vaults: the locked vault that holds a wallet of Backups has no file in Files.
    Vaults,
    /// Sign a message at the address Check an address found: the parent opens Sign a message,
    /// which the signing area holds, begun there.
    SignMessage(faraday_kernel::session::MessageAt),
    /// A public value to show as a code on the QR sheet: what it is, and its text.
    Code(faraday_kernel::CodeOf, faraday_text::Text),
    /// A public text to show as a code on the QR sheet, in its maker's words.
    PublicCode(Box<faraday_kernel::PublicCode>),
    /// Restore's open slot asks Add a key, which the keys area holds, for its seed.
    Slot(faraday_restore::Slot),
    /// Spend from a backup asks the vault owner for the vault of this file of Files, by its name:
    /// its Unlock, or the Load sheet of it open; a restore's Make card for the vault that holds
    /// the key already, and its Done card for the page of the key a vault holds.
    Vault(
        faraday_kernel::FileId,
        faraday_text::Text,
        faraday_kernel::feature::VaultAsk,
    ),
    /// Restore a GPG key's sheet of the public keys in Files, which the vault owner holds.
    PublicKeys,
    /// Spend from a backup's Type the words: the parent opens Add a key, which the keys area
    /// holds, and carries the seed back as `Msg::SpendCame`.
    TypeSeed,
    /// Spend from a backup's scanner read a part of a key: the parent opens Add a key on the form
    /// of this code in the forms registry with the part in, and carries the seed back as
    /// `Msg::SpendCame`.
    #[withheld]
    SpendPart(u8, SecretText),
    /// A codex32 string or a SLIP-39 share read on the Scan of a key slot (from 0) of Make a new
    /// wallet, with its form's code: the parent opens Add a key on it for the slot.
    #[withheld]
    SlotPart(u8, u8, SecretText),
    /// A Krux code read on the Scan of a key slot (from 0) of Make a new wallet: the parent opens
    /// its sheet, and the seed it holds comes back as [`Msg::slot_opened`].
    #[withheld]
    SlotKrux(u8, faraday_port::bytes::Bytes),
    /// Make a new wallet's single key backed up as codex32 shares asks for its key: the parent
    /// opens the worksheet, which the keys area holds, for the slot.
    Codex32,
    /// A secret for the Secret out sheet: a silent payments wallet's scan key or `sp()` descriptor.
    Secret(Box<faraday_kernel::SecretOut>),
    /// Lock now, with no Lock sheet: the backup flow's **Lock and write**, whose card is the
    /// sheet's lists, resumes on the other side of the lock (BACKUP-FLOW §4.5).
    Lock,
    /// Lock, asked first where something would be lost, as the bar's Lock is: Spend from a
    /// backup's, at its end and before a stick goes in.
    LockAsk,
    /// Power off: the Power sheet (Spend from a backup's, before the words come out).
    PowerOff,
    /// **Open Files** of a tool with nothing to work on: the page of Files is shown.
    Files,
    /// A stick's visit, begun from the page shown, which is kept to come back to (Spend from a
    /// backup's Copy files in from a stick).
    Visit,
    /// A take-away's Write: the files of a flow that wait in the Outbox, by name, for the stick's
    /// visit to write (Silent payments' record).
    Write(Vec<faraday_text::Text>),
    /// Set the time, the page shown kept to come back to: the wallet card's, in I moved every
    /// coin's place while the clock is not checked (`docs/BACKUP-FLOW.md` §18.4).
    SetTime,
    /// Add a key opens, on this key form's code where one is told: a backup's round types back what
    /// its copy lacks.
    AddKey(Option<u8>),
    /// Add a key opens for the one codex32 string a backup's round lacks, its key loaded.
    TypeString(faraday_kernel::session::WantedString),
    /// The vaults' sheet of the seeds they keep with no passphrase, over the page shown, for this
    /// wallet: the chart's Load with a passphrase (F62).
    VaultSeeds(faraday_kernel::WalletId),
    /// A page's own Guide button (Make a new wallet's strip's info button): the parent opens the
    /// guide at this section key.
    Guide(&'static str),
    /// The seed sheet's choice for words none of the session's keys is made of: Add a key, which
    /// the keys area holds, loads them with the passphrase. Withheld: both are secrets.
    #[withheld]
    Typed {
        /// The seed's words.
        words: SecretText,
        /// The passphrase chosen on the sheet, empty for none.
        passphrase: SecretText,
    },
    /// As `Out::Typed`, for a seed Add a key's own Scan read: it keeps what it was begun for.
    #[withheld]
    Entered {
        /// The seed's words.
        words: SecretText,
        /// The passphrase chosen on the sheet, empty for none.
        passphrase: SecretText,
    },
    /// The backup flow's Make asks the Secure Boot feature, which the keys area holds, for an
    /// owner's keys: `by` is the ask its answer carries back (`Msg::secure_boot_made`).
    MakeSecureBoot {
        /// The backup flow's ask.
        by: faraday_kernel::Ticket,
        /// The owner as typed.
        owner: faraday_text::Text,
    },
}

/// What a press on a child's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press in the Wallets feature.
    Wallets(faraday_wallets::Press),
    /// A press in the Create feature.
    Create(FlowPress<faraday_create::Step, faraday_create::Press>),
    /// A press in the Restore feature.
    Restore(FlowPress<faraday_restore::Step, faraday_restore::Press>),
    /// A press in the seeds feature.
    Seeds(faraday_seeds::Press),
    /// A press in the public files feature.
    PublicFiles(faraday_public_files::Press),
    /// A press in the core import feature.
    CoreImport(FlowPress<faraday_core_import::Step, faraday_core_import::Press>),
    /// A press in Explore, the addresses feature.
    Addresses(faraday_addresses::Press),
    /// A press in the Check an address flow.
    Check(FlowPress<faraday_addresses::CheckStep, faraday_addresses::CheckPress>),
    /// A press in the silent payments feature.
    Silent(FlowPress<faraday_silent::Step, faraday_silent::Press>),
    /// A press in the backup feature.
    Backup(FlowPress<faraday_backup::Step, faraday_backup::Press>),
    /// A press in the backup flow feature.
    BackupFlow(FlowPress<faraday_backup_flow::Step, faraday_backup_flow::Press>),
    /// A press in the backups list feature.
    BackupsList(faraday_backups_list::Press),
    /// A press in the spend backup feature.
    SpendBackup(FlowPress<faraday_spend_backup::Step, faraday_spend_backup::Press>),
}

impl Press {
    /// The press of the one search the Wallets page carries in its own, which the frame fills in.
    #[must_use]
    pub fn search(&self) -> Option<&faraday_present::SearchPress> {
        match self {
            Press::Wallets(faraday_wallets::Press::Session(
                faraday_present::SessionPress::Search(p),
            )) => Some(p),
            _ => None,
        }
    }

    /// A press on a row of the session pane the Wallets page and Backups carry in their own: the
    /// frame's, as the search is.
    #[must_use]
    pub fn session(&self) -> Option<&faraday_present::SessionPress> {
        match self {
            Press::Wallets(faraday_wallets::Press::Session(p))
            | Press::BackupsList(faraday_backups_list::Press::Session(p)) => Some(p),
            _ => None,
        }
    }
}
