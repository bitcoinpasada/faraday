use faraday_kernel::{Ending, FrameSheet, Message, SampleAsk, Top};
use faraday_present::{Pressed, SearchPress, SessionPress};
use faraday_text::{Text, secret::SecretText};

use crate::{Area, Ask, Page};

#[derive(Message)]
/// A message the device composite takes.
pub enum Msg {
    /// A message for the Home page.
    Home(faraday_home::Msg),
    /// The one search: a press on its field or one of its results, from any menu page.
    Find(SearchPress),
    /// A message for the power sheet.
    Power(faraday_power::Msg),
    /// A message for the devices sheet.
    Devices(faraday_devices::Msg),
    /// A message for the scan feature.
    Scan(faraday_scan::Msg),
    /// A message for the guide sheet.
    Guide(faraday_guide_sheet::Msg),
    /// A press on the GPG key tile's question.
    GpgAsk(crate::GpgAskPress),
    /// A message for the word-list sheet.
    WordList(faraday_word_list::Msg),
    /// Home's Guide row: opens the guide at Home's page, or First start with nothing loaded.
    GuideHome,
    /// A page's own Guide button (New key's strip's info button): opens the guide at this
    /// section key in the window as it stands, or puts it away where it stands beside the page.
    GuideAt(&'static str),
    /// The help key (F1): opens the guide at the section of the page on show, or puts it away
    /// where it stands beside the page, as the ? on the bar does. The page is the device's where
    /// the app is on one (its step's section, else its page's), else the section key the product
    /// names for the page (a vault page, Settings, the Demo's transfer).
    GuideHelp(Option<crate::Page>, &'static str),
    /// Home's Tips: opens the guide at its Tips page, the page on show staying Home's.
    GuideTips,
    /// A message for the keys area.
    Keys(faraday_keys_area::Msg),
    /// A message for the wallets area.
    Wallets(faraday_wallets_area::Msg),
    /// A message for the signing area.
    Signing(faraday_signing_area::Msg),
    /// A message for the checks area.
    Checks(faraday_checks_area::Msg),
    /// A message for the tools area.
    Tools(faraday_tools_area::Msg),
    /// A message for the files area.
    Files(faraday_files_area::Msg),
    /// The Secret out sheet's: a secret offered, a press on its sheet, an answer to its save.
    Secrets(faraday_secrets::Msg),
    /// The page that offered a secret was left: the sheet goes off the screen and what it holds
    /// is kept until the page is shown again or a lock (A13).
    SecretsLeft,
    /// The page that offered the secret kept off the screen is shown again: its sheet is up again
    /// as it was.
    SecretsBack,
    /// The Krux tool was left: the keys area is told, and the wallets area, whose seed sheet a
    /// Krux code opens over the tool, hides it; a note carried on is kept until a lock (A13).
    KruxLeft,
    /// The vault owner's answer to the unlock the Files area's import asked for
    /// (`Top::UnlockAnswered`): it goes to the Files area, which takes it only for its ticket.
    UnlockAnswered(
        faraday_kernel::Ticket,
        faraday_kernel::feature::UnlockAnswer,
    ),
    /// The settings owner's file text, the answer to the stick visit's Write with the settings
    /// row ticked (`Top::SettingsText`): it goes to the visit, which writes it once, only while
    /// the Write that asked waits for it.
    SettingsText(Text),
    /// A press on a child's page.
    Press(Press),
    /// A press on a row of the session pane, or on an offer of an open row's details, from any
    /// menu page: the frame's, as the search is.
    Session(SessionPress),
    /// The last stick went out (the Files area's `Pulled`): the Lock sheet it raised goes.
    StickPulled,
    /// Import and sign (the Files area's `SignFrom`): Spend opens on this file, brought in from the
    /// stick of this identity.
    SignFrom(faraday_kernel::FileId, faraday_text::Text),
    /// Spend from a backup brought this PSBT (the wallets area's `SignPsbt`): Spend opens on it,
    /// or keeps the spend under way.
    SignBrought(faraday_kernel::FileId),
    /// A stick came in while something secret is held (the Files area's `LockFirst`): the sheet
    /// that asks for the lock it waits for.
    StickWaits,
    /// The visit Files opened on is Add a key's ([`crate::AfterVisit::begin`]).
    VisitForKey,
    /// The flow Add a key was begun for waits for no key any more ([`crate::AfterVisit::left`]).
    SlotGone,
    /// Check this setup, on a wallet file of Files: Check a multisig setup begins and takes the
    /// file as its setup.
    CheckSetup(faraday_kernel::FileId),
    /// Load, on a file of Files that holds a key: Files loads it, and one share of a seed opens
    /// Add a key with the share in.
    LoadKeyFile(faraday_kernel::FileId),
    /// Restore from the share files of Files, all of them.
    RestoreShares,
    /// Use the key, on a key file of Files: Make a new wallet opens, or the one under way goes on.
    UseKeyFile,
    /// Back up, on the file of a loaded wallet: that wallet's backup begins.
    BackUpFile(faraday_kernel::FileId),
    /// New key pressed, from any page: it opens, or waits under the Pull sheet while a stick is
    /// in.
    NewKey,
    /// The GPG key tile pressed: the backup flow of a key being made resumes, else the open
    /// vault's GPG keys show, else the flow begins (its steps decide and open the vaults first).
    GpgTile,
    /// The SLIP-39 shares tile pressed: New key opens on them, with the same wait for a stick.
    NewShares,
    /// A vault page's press needs the stick out (`Top::PullAsked`): the Pull sheet asks for it, and
    /// the vault owner holds the press.
    PullAsked,
    /// The Pull sheet stood when the last stick went: the press it held carries on.
    Resume,
    /// The Pull sheet was cancelled: the press it held is dropped.
    PullGivenUp,
    /// A file's offer on its way to the feature that takes the file: the page opens and the
    /// feature is told the file (`Out::Open` of the Files area, routed).
    Offered(faraday_files_area::Offer),
    /// A press on the Published words caution.
    Published(crate::PublishedPress),
    /// The session answered the caution's Remove or Keep: nothing more is done.
    PublishedDone,
    /// The session answered the record of a set saved: nothing more is done.
    SetRecorded,
    /// A child turned the camera on or off (a scan, camera randomness): the composite records
    /// which child holds it (06 §6.2), the stick visit holds a stick back while any does, and a
    /// change goes up.
    Camera(crate::CameraChild, bool),
    /// A camera came on for a child's ask that ended before it answered: it is turned off, unless
    /// a child holds the camera now, whose it is.
    CameraLate,
    /// A camera fact of the running stream, from the root: it goes to the child that holds the
    /// camera, and is dropped where none does. Withheld: a frame.
    #[withheld]
    CameraFact(faraday_port::event::CameraFact),
    /// A key typed on the shown page: the page's area takes it for its feature's field.
    #[withheld]
    Key(Page, faraday_port::event::Key),
    /// An area's reveal or scan on its way up: the composite records the area, then asks.
    AreaAsked(Area, Ask),
    /// Add randomness, asked from the small panel's ⋮: the keys area's page opens over the step
    /// left, which Back returns to.
    AddRandomness,
    /// The device check cleared a gate: the area that asked under it is told; any other gate
    /// goes up to the root.
    Cleared(faraday_kernel::Gate),
    /// The scan feature read this text, of this kind: Home's Scan routes it by its kind, and
    /// any other ask's area is told as `Scanned`.
    #[withheld]
    Read(faraday_scan::Kind, SecretText),
    /// The scan feature read a whole code that is no UTF-8, of this kind (a CompactSeedQR, a
    /// binary PSBT): Home's Scan routes it by its kind, and any other ask's area is told as
    /// `ScannedCode`.
    #[withheld]
    ReadCode(faraday_scan::Kind, faraday_port::bytes::Bytes),
    /// What a Krux code held that the scanner reads, for the page its sheet was opened for (none
    /// for the Krux codes tool's own read): taken where its kind goes. Withheld: it may be a
    /// secret.
    #[withheld]
    KruxContents(
        Option<faraday_keys_area::KruxFor>,
        faraday_port::bytes::Bytes,
    ),
    /// The scan feature read this text: the area that asked for the scan is told.
    #[withheld]
    Scanned(SecretText),
    /// A secret the vault owner shows as a code (`Top::SecretCode`): its title and the text the
    /// code holds; the code sheet opens over the page, marked Secret.
    #[withheld]
    SecretCode(Text, SecretText),
    /// A Secure Boot record of an open vault was chosen (`Top::SecureBoot`): the keys area's
    /// Secure Boot keys sheet comes over its page, told how far the keys' backup is written.
    SecureBoot(faraday_kernel::feature::SecureBootRecord),
    /// A record's page in an open vault leads to a wallet or a key the session holds
    /// (`Top::VaultLeads`): its page opens.
    VaultLeads(faraday_kernel::feature::VaultLead),
    /// The scan of a seed ended with Type the words instead: the area that asked for it is told.
    TypeWords,
    /// The scan ended with Practice's sample for the Krux code item's copy: the area that asked
    /// for it is told.
    OwnCode,
    /// The scan feature read a whole code that is no UTF-8 (a binary PSBT): the area that asked
    /// for the scan is told.
    #[withheld]
    ScannedCode(faraday_port::bytes::Bytes),
    /// The scan ended with Cancel or Done: the area that asked for it is told.
    ScanClosed,
    /// What Home's Scan brought into the session is held (a key, a wallet, a PSBT): Home is shown
    /// and its row marked Just scanned (F356).
    Landed(faraday_kernel::session::Landed),
    /// The wallet description this read was not loaded, and why, in words: what read it says so and
    /// stays open (F356 point 9).
    ScanRefused(faraday_files_area::ReadBy, faraday_text::Text),
    /// Spend from a backup started over, or ended with this ending: the open spend goes with it.
    SpendGone(Option<faraday_kernel::Ending>),
    /// A way over pressed on the scan's read card, by the scan's ticket, with a copy of its code:
    /// the flow it leads to is asked whether it takes the code, and only its yes ends the scan.
    #[withheld]
    ScanWay(faraday_kernel::Ticket, faraday_scan::Gone),
    /// The vault owner's answer to a setup code (`Top::SetupAnswered`), by the ticket the scan
    /// asked with.
    SetupAnswered(faraday_kernel::Ticket, faraday_kernel::feature::SetupAnswer),
    /// The scan is to show a code on the read card and asks, by this ticket, what the device knows
    /// around it (the spend under way, the wallets a message is signed by, who asked). Withheld:
    /// it may be a secret.
    #[withheld]
    CardFor(faraday_kernel::Ticket, faraday_scan::Whole),
}

impl Press {
    /// Whether the press is a fact a page lays, not a person's press: it puts no menu away.
    #[must_use]
    pub fn is_laid(&self) -> bool {
        matches!(self, Press::Scan(p) if p.is_laid())
    }
}

impl Msg {
    /// A page of the device was left (A13): the area that owns it is told, so every page of
    /// every area sends its flows `Notice::Left` through this one place, whatever the page and
    /// however it was left. The menu pages that hold nothing (Home, the Tools catalog, the Check
    /// menu) tell no one: the flow of the page just opened is begun before this reaches the
    /// area, and a Left then would end it. Files has one page, so it is never opened by the
    /// page it leaves, and is told. The keys area is told which of its pages was left: Add a
    /// key's page, opened from another of them, was begun for it.
    #[must_use]
    pub fn page_left(page: &Page) -> Option<Msg> {
        use faraday_checks_area::Page as C;
        use faraday_tools_area::Page as T;
        match page {
            Page::Keys(faraday_keys_area::Page::KefTool) => Some(Msg::KruxLeft),
            Page::Keys(page) => Some(Msg::Keys(faraday_keys_area::Msg::PageLeft(*page))),
            Page::Wallets(_) => Some(Msg::wallets_left()),
            Page::Signing(_) => Some(Msg::Signing(faraday_signing_area::Msg::Left)),
            Page::Checks(C::SeedCheck | C::MultisigCheck) => {
                Some(Msg::Checks(faraday_checks_area::Msg::Left))
            }
            Page::Tools(T::Tools | T::Lightning | T::Invoice | T::OtsCheck) => {
                Some(Msg::Tools(faraday_tools_area::Msg::Left))
            }
            Page::Files(_) => Some(Msg::Files(faraday_files_area::Msg::Left)),
            Page::Checks(C::Check) | Page::Tools(T::Catalog) | Page::Home => None,
        }
    }

    /// A page of the device is on screen now, however it was opened: Spend from a backup is told,
    /// as a lock shows it again only where it was on screen.
    #[must_use]
    pub fn page_shown(page: &Page) -> Option<Msg> {
        (*page == Page::Wallets(faraday_wallets_area::Page::SpendBackup))
            .then(|| Msg::Wallets(faraday_wallets_area::Msg::spend_backup_shown()))
    }

    /// The vault page under the Secure Boot keys sheet was left: the sheet goes off the screen.
    #[must_use]
    pub fn secure_boot_left() -> Msg {
        Msg::Keys(faraday_keys_area::Msg::secure_boot_left())
    }

    /// The vault page under the Secure Boot keys sheet is shown again: the sheet is up again.
    #[must_use]
    pub fn secure_boot_back() -> Msg {
        Msg::Keys(faraday_keys_area::Msg::secure_boot_back())
    }

    /// Back over the sheet that opens a Krux code: its Cancel, which stops an open under way and
    /// else closes it.
    #[must_use]
    pub fn krux_sheet_cancel() -> Msg {
        Msg::Keys(faraday_keys_area::Msg::krux_sheet_cancel())
    }

    /// Back over the Secure Boot keys sheet, or another page opened while it was away: it goes
    /// down.
    #[must_use]
    pub fn secure_boot_close() -> Msg {
        Msg::Keys(faraday_keys_area::Msg::secure_boot_close())
    }

    /// A page of the device was left: the Secret out sheet over it goes off the screen, its
    /// secret kept until a lock (A13).
    #[must_use]
    pub fn secrets_left() -> Msg {
        Msg::SecretsLeft
    }

    /// The page the sidebar's scan stands beside was left: a scan in the pane ends.
    #[must_use]
    pub fn scan_pane_left() -> Msg {
        Msg::Scan(faraday_scan::Msg::PaneLeft)
    }

    /// The settings file's text, for the stick visit's Write with the settings row ticked.
    #[must_use]
    pub fn settings_text(text: &str) -> Msg {
        Msg::SettingsText(Text::of(text))
    }

    /// The page that offered the secret kept off the screen is shown again: its sheet is up again.
    #[must_use]
    pub fn secrets_back() -> Msg {
        Msg::SecretsBack
    }

    /// A public text of the vault owner's shown as a code: the code sheet opens with it.
    #[must_use]
    pub fn public_code(code: faraday_kernel::PublicCode) -> Msg {
        Msg::Scan(faraday_scan::Msg::Show(faraday_scan::QrShow::of_code(code)))
    }

    /// Vault contents' Add of a key its backup flow makes: the flow begins, or the one in progress
    /// resumes, and opens its page. The backup of a key asked on its page: the flow that made it.
    #[must_use]
    pub fn key_flow(flow: faraday_kernel::feature::KeyFlow) -> Msg {
        use faraday_kernel::feature::KeyFlow;
        use faraday_wallets_area::Msg as Area;
        Msg::Wallets(match flow {
            KeyFlow::Gpg => Area::back_up_gpg(),
            KeyFlow::GpgBackup(key) => Area::resume_backup(faraday_backup_flow::Kind::Gpg, &key),
            KeyFlow::GpgRestore(file) => Area::restore_gpg(file),
            KeyFlow::SecureBoot => Area::back_up_secure_boot(),
        })
    }

    /// A secret offered to the Secret out sheet.
    #[must_use]
    pub fn secrets_offer(secret: faraday_kernel::SecretOut) -> Msg {
        Msg::Secrets(faraday_secrets::Msg::Offer(secret))
    }

    /// Back over the open Secret out sheet: its Cancel.
    #[must_use]
    pub fn secrets_cancel() -> Msg {
        Msg::Secrets(faraday_secrets::Msg::Press(faraday_secrets::Press::Cancel))
    }

    /// A word of Generate with dice pressed: the word list opens on the EFF list the dice read
    /// (`list` is its place among the entry's lists) with the word at `word` marked.
    #[must_use]
    pub fn dice_word(list: u8, word: u16) -> Msg {
        let place = faraday_bip::diceware::List::ALL
            .get(usize::from(list))
            .map_or(0, |l| faraday_word_list::eff_place(*l));
        Msg::WordList(faraday_word_list::Msg::Open(place, Some(word)))
    }

    /// Back on New key's worksheet: one card back.
    #[must_use]
    pub fn sheet_back() -> Msg {
        Msg::Keys(faraday_keys_area::Msg::sheet_back())
    }

    /// Back over the correction of a codex32 string on Add a key: the string back as typed.
    #[must_use]
    pub fn correction_back() -> Msg {
        Msg::Keys(faraday_keys_area::Msg::correction_back())
    }

    /// Back from New key's worksheet on its first card: the worksheet is discarded (A13).
    #[must_use]
    pub fn sheet_discard() -> Msg {
        Msg::Keys(faraday_keys_area::Msg::sheet_discard())
    }

    /// The codex32 sample New key's worksheet asked for (`SampleAsk::Codex32`), answered.
    #[must_use]
    pub fn codex32_sample(set: Vec<faraday_bip::codex32::Codex32>) -> Msg {
        Msg::Keys(faraday_keys_area::Msg::codex32_sample(set))
    }

    /// A page of the wallets area was left: the area drops what waited for an answer.
    #[must_use]
    pub fn wallets_left() -> Msg {
        Msg::Wallets(faraday_wallets_area::Msg::Left)
    }

    /// The Sweep sheet closes and its key is erased: Back over it (06 §4.3).
    #[must_use]
    pub fn sweep_close() -> Msg {
        Msg::Wallets(faraday_wallets_area::Msg::sweep_close())
    }

    /// The page under the Sweep sheet is left: the sheet goes off the screen, what it holds kept
    /// until a lock (03 A13).
    #[must_use]
    pub fn sweep_left() -> Msg {
        Msg::Wallets(faraday_wallets_area::Msg::sweep_left())
    }

    /// The page the Sweep sheet was up over is shown again: the sheet is up as it was.
    #[must_use]
    pub fn sweep_back() -> Msg {
        Msg::Wallets(faraday_wallets_area::Msg::sweep_back())
    }

    /// The Devices sheet is put away without an answer: what waited under it is dropped.
    #[must_use]
    pub fn devices_away() -> Msg {
        Msg::Devices(faraday_devices::Press::Cancel.into())
    }
}

/// The press of the one search a menu page carries in its own (the frame fills the search into
/// every one): the pages answer none, the composite holds the words.
fn search_of(press: &Press) -> Option<SearchPress> {
    use faraday_present::SessionPress::Search;
    match press {
        Press::Home(faraday_home::Press::Session(Search(p)))
        | Press::Tools(faraday_tools_area::Press::Session(Search(p)))
        | Press::Checks(faraday_checks_area::Press::Session(Search(p))) => Some(p.clone()),
        Press::Wallets(p) => p.search().cloned(),
        _ => None,
    }
}

/// The press on a row of the session pane, or on an offer of an open row's details, a menu page
/// carries in its own (the frame fills the pane and the details into every one), whichever it is:
/// the pages answer none. The search's are [`search_of`]'s.
fn session_of(press: &Press) -> Option<SessionPress> {
    use faraday_present::SessionPress as S;
    let p = match press {
        Press::Home(faraday_home::Press::Session(p))
        | Press::Tools(faraday_tools_area::Press::Session(p))
        | Press::Checks(faraday_checks_area::Press::Session(p)) => p,
        Press::Wallets(p) => p.session()?,
        _ => return None,
    };
    (!matches!(p, S::Search(_))).then(|| p.clone())
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        if let Some(p) = search_of(&press) {
            return Msg::Find(p);
        }
        if let Some(p) = session_of(&press) {
            return Msg::Session(p);
        }
        // A word of the Krux tool's Generate with dice opens the word list at it, over the page.
        if let Press::Keys(faraday_keys_area::Press::Krux(faraday_present::FlowPress::Own(p))) =
            &press
            && let Some((list, word)) = p.dice_word()
        {
            return Msg::dice_word(list, word);
        }
        match press {
            Press::Home(p) => Msg::Home(p.into()),
            Press::Find(p) => Msg::Find(p),
            Press::Power(p) => Msg::Power(p.into()),
            Press::Devices(p) => Msg::Devices(p.into()),
            Press::Scan(p) => Msg::Scan(p.into()),
            // Home's Scan asks as an area does, so its read comes back to Home's routing and a
            // flow's ask before it is forgotten.
            Press::OpenScan => Msg::AreaAsked(Area::Home, Ask::Scan(faraday_kernel::ScanFor::Home)),
            Press::AddRandomness => Msg::AddRandomness,
            Press::Guide(p) => Msg::Guide(p.into()),
            Press::WordList(p) => Msg::WordList(p.into()),
            Press::GpgAsk(p) => Msg::GpgAsk(p),
            Press::Keys(p) => Msg::Keys(p.into()),
            Press::Wallets(p) => Msg::Wallets(p.into()),
            Press::Signing(p) => Msg::Signing(p.into()),
            Press::Checks(p) => Msg::Checks(p.into()),
            Press::Tools(p) => Msg::Tools(p.into()),
            Press::Files(p) => Msg::Files(p.into()),
            Press::Published(p) => Msg::Published(p),
            Press::Secrets(p) => Msg::Secrets(p.into()),
        }
    }
}

/// What the composite tells its parent.
#[derive(Message)]
pub enum Out {
    /// Show one of its pages (06 §4.3).
    Open(Page),
    /// Show the vaults' page, which is the app's own (06 §4.3).
    Vaults,
    /// Show Settings, which is the app's own.
    Settings,
    /// Show Settings at one of its cards, by its place in Settings' list: a search found it.
    SettingsAt(u8),
    /// The composite was left with this ending.
    Leave(Ending),
    /// A child turned the camera on or off (06 §6.2): `true` while any child holds it.
    Camera(bool),
    /// A frame sheet (06 §4.4).
    Front(Option<FrameSheet>),
    /// A frame sheet is put away by name.
    Away(FrameSheet),
    /// Load a published sample (03 §4.4).
    Sample(SampleAsk),
    /// A key's or a held file's row of the session pane was pressed: the frame opens its details on
    /// the page shown, or closes them where they stand open.
    Row(faraday_kernel::session::Opened),
    /// A stick's visit shows the Files page: the parent keeps the flow page it leaves
    /// (`Page::returns_after_visit`) and opens Files.
    Visit,
    /// A page's button asked for the visit: the parent keeps that page, whichever it is, and
    /// opens Files.
    VisitAsked,
    /// The key file Add a key's visit brought in loaded, and no flow takes it: the parent shows
    /// Wallets, where the key stands.
    KeyStands,
    /// The last stick went: the parent goes back to the flow page kept at the visit, if Files is
    /// still shown (FLOWS, "Pulling the stick"); with none kept it asks for the Unlock of the
    /// vault file sealed for the visit, which this names with the name Files shows it under.
    Pulled(Option<(faraday_kernel::FileId, Text)>),
    /// A lock, an end, a broadcast.
    Top(Top),
}

/// What a press on a child's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// A press on the Home page.
    Home(faraday_home::Press),
    /// The one search's field or a result, drawn in the bar.
    Find(SearchPress),
    /// A press on the power sheet.
    Power(faraday_power::Press),
    /// A press on the devices sheet.
    Devices(faraday_devices::Press),
    /// A press on the scan feature.
    Scan(faraday_scan::Press),
    /// The sidebar's and the rail's Scan: the scan sheet opens on anything the camera reads,
    /// whatever page stands.
    OpenScan,
    /// The small panel's ⋮ row Add randomness: the page opens over the step that draws.
    AddRandomness,
    /// A press on the guide sheet.
    Guide(faraday_guide_sheet::Press),
    /// A press on the word-list sheet.
    WordList(faraday_word_list::Press),
    /// A press on the GPG key tile's question.
    GpgAsk(crate::GpgAskPress),
    /// A press on the keys area.
    Keys(faraday_keys_area::Press),
    /// A press on the wallets area.
    Wallets(faraday_wallets_area::Press),
    /// A press on the signing area.
    Signing(faraday_signing_area::Press),
    /// A press on the checks area.
    Checks(faraday_checks_area::Press),
    /// A press on the tools area.
    Tools(faraday_tools_area::Press),
    /// A press on the files area.
    Files(faraday_files_area::Press),
    /// A press on the Published words caution.
    Published(crate::PublishedPress),
    /// A press on the Secret out sheet.
    Secrets(faraday_secrets::Press),
}
