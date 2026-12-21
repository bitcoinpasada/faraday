use faraday_kernel::{AtLock, Carried, Ctx, Effects, Feature};

use crate::{Msg, Out};

/// Whether an area is built: its `update`, `notice` and `refuses` are no longer stubs. An area
/// that is not built is told nothing and answers nothing, so no message or notice of its reaches
/// a `todo!()`; the ticket that builds an area sets its line to `true`, as the signing area's
/// `built` does for its children (09 §4.6).
pub(crate) mod built {
    pub(crate) const CHECKS: bool = true;
}

/// Every child's state.
#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    pub(crate) home: faraday_home::State,
    #[lock(kept)]
    pub(crate) power: faraday_power::State,
    #[lock(kept)]
    pub(crate) devices: faraday_devices::State,
    #[lock(kept)]
    pub(crate) scan: faraday_scan::State,
    #[lock(kept)]
    pub(crate) guide: faraday_guide_sheet::State,
    #[lock(kept)]
    pub(crate) word_list: faraday_word_list::State,
    /// The GPG key tile's question (Make a key, Restore from a paperkey, Cancel) is up. Nothing
    /// secret.
    #[lock(public)]
    pub(crate) gpg_ask: bool,
    #[lock(kept)]
    pub(crate) keys: Box<faraday_keys_area::State>,
    #[lock(kept)]
    pub(crate) wallets: Box<faraday_wallets_area::State>,
    #[lock(kept)]
    pub(crate) signing: Box<faraday_signing_area::State>,
    #[lock(kept)]
    pub(crate) checks: Box<faraday_checks_area::State>,
    #[lock(kept)]
    pub(crate) tools: faraday_tools_area::State,
    #[lock(kept)]
    pub(crate) files: faraday_files_area::State,
    /// The Secret out sheet: the secret waiting on it, held until it is done, discarded or a
    /// lock wipes it.
    #[lock(typed)]
    pub(crate) secrets: faraday_secrets::State,
    /// The page that offered the secret was left: the sheet is not drawn and takes no press, and
    /// what it holds is kept until the page is shown again or a lock (A13). Nothing secret.
    #[lock(public)]
    pub(crate) secrets_away: bool,
    /// The set the secret on the sheet is part of, recorded once its files are written.
    #[lock(typed)]
    pub(crate) recording: crate::recording::Recording,
    /// The reveal and the scan an area asked, waiting for their answers.
    #[lock(kept)]
    pub(crate) waiting: crate::asked::Waiting,
    /// The words typed in the one search, which every menu page shows the results of, with their
    /// caret: not secret, and lost with the scope at a lock.
    #[lock(session)]
    pub(crate) find: crate::find::Find,
    /// The typing goes to the one search's field.
    #[lock(public)]
    pub(crate) find_focused: bool,
    /// The page shown is the backup flow (told by the frame's owner as the page changes): a
    /// stick arriving then does not take the person to Files.
    #[lock(public)]
    pub(crate) backup_flow_shown: bool,
    /// The sticks listed that Files has been shown for since they came (the Files badge's dot
    /// stands while one is not here).
    #[lock(public)]
    pub(crate) sticks_seen: Vec<faraday_port::storage::StickId>,
    /// A stick has been listed since the app started: the boot stick's first look is past.
    #[lock(public)]
    pub(crate) sticks_looked: bool,
    /// The boot import's list was up at the last look at which sticks are visited.
    #[lock(public)]
    pub(crate) list_was_up: bool,
    /// Later took the list down while Files was shown: it is not the visit until Files is left.
    #[lock(public)]
    pub(crate) list_left: bool,
    /// The child that holds the camera (06 §6.2), recorded from the children's outs: the camera's
    /// facts go to it alone.
    #[lock(public)]
    pub(crate) camera: Option<crate::CameraChild>,
    /// The flow page last left, by the tab it counts under: a press on the tab returns to it
    /// while the tab holds a flow in progress (WORKSPACE §16).
    #[lock(public)]
    pub(crate) left_flows: Vec<(crate::Tab, crate::Page)>,
    /// What the runtime was last told of a hide of real risk (`Top::Hiding`): sent only when it
    /// changes.
    #[lock(public)]
    pub(crate) hiding_sent: bool,
    /// What the wallets area was last told of the open spend; none with no spend open.
    #[lock(public)]
    pub(crate) spending_sent: Option<faraday_kernel::session::SpendOpen>,
    /// The press that begins a key's making, held under the Pull sheet while a stick is in.
    #[lock(session)]
    pub(crate) after_pull: Option<crate::after_pull::AfterPull>,
    /// The row of what Home's Scan brought in, marked Just scanned in the session pane until a
    /// press on a row, a change of page, the next scan or a lock.
    #[lock(session)]
    pub(crate) marked: crate::landed::Mark,
    /// A Krux code's description is being loaded: its refusal goes to the sheet (`true`) or the
    /// Krux codes tool that opened the code, not to Home's Scan.
    #[lock(session)]
    pub(crate) described: Option<bool>,
    /// How many landings there have been since the last lock: the number of the latest, which the
    /// pane scrolls to once.
    #[lock(session)]
    pub(crate) landings: u32,
    /// Home is the page shown (told by the frame's owner as the page changes).
    #[lock(public)]
    pub(crate) home_shown: bool,
}

impl State {
    /// Every child started from what the last build carried, and what Home, Power, Devices,
    /// the wallets area and the signing area tell at start. The other children's starts tell nothing yet.
    pub(crate) fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        let (home, home_fx) = <faraday_home::Home as Feature>::start(carried, cx);
        let (power, power_fx) = <faraday_power::Power as Feature>::start(carried, cx);
        let (devices, devices_fx) = <faraday_devices::Devices as Feature>::start(carried, cx);
        let (wallets, wallets_fx) = <faraday_wallets_area::Wallets as Feature>::start(carried, cx);
        let (signing, signing_fx) = <faraday_signing_area::Signing as Feature>::start(carried, cx);
        let state = State {
            home,
            power,
            devices,
            scan: <faraday_scan::Scan as Feature>::start(carried, cx).0,
            guide: <faraday_guide_sheet::GuideSheet as Feature>::start(carried, cx).0,
            word_list: <faraday_word_list::WordList as Feature>::start(carried, cx).0,
            gpg_ask: false,
            keys: Box::new(<faraday_keys_area::Keys as Feature>::start(carried, cx).0),
            wallets: Box::new(wallets),
            signing: Box::new(signing),
            checks: Box::new(<faraday_checks_area::Checks as Feature>::start(carried, cx).0),
            tools: <faraday_tools_area::Tools as Feature>::start(carried, cx).0,
            files: <faraday_files_area::Files as Feature>::start(carried, cx).0,
            secrets: faraday_secrets::State::new(),
            secrets_away: false,
            recording: crate::recording::Recording::Nothing,
            waiting: crate::asked::Waiting::default(),
            find: crate::find::Find::new(),
            find_focused: false,
            backup_flow_shown: false,
            // The sticks visited before a lock: one still in is not seen again.
            sticks_seen: carried
                .take::<crate::seen::Seen>(crate::seen::SEEN)
                .map(crate::seen::Seen::ids)
                .unwrap_or_default(),
            sticks_looked: false,
            list_was_up: false,
            list_left: false,
            camera: None,
            left_flows: Vec::new(),
            hiding_sent: false,
            spending_sent: None,
            after_pull: None,
            marked: crate::landed::Mark::default(),
            described: None,
            landings: 0,
            home_shown: true,
        };
        let effects = home_fx
            .lift(Msg::Home, crate::update::home_out)
            .and(power_fx.lift(Msg::Power, crate::update::power_out))
            .and(devices_fx.lift(Msg::Devices, crate::update::devices_out))
            .and(wallets_fx.lift(Msg::Wallets, crate::update::wallets_out))
            .and(signing_fx.lift(Msg::Signing, crate::update::signing_out));
        (state, effects)
    }

    /// A hide of real risk stands now: the device check holds an item, or the idle warning's
    /// mask is up. `Some` once the answer is not what the runtime was last told.
    pub(crate) fn hiding_changed(&mut self) -> Option<bool> {
        let now = self.devices.hiding() || self.power.hiding();
        (now != core::mem::replace(&mut self.hiding_sent, now)).then_some(now)
    }

    /// Whether the scan in flight is Spend from a backup's.
    pub(crate) fn spend_scans(&self) -> bool {
        self.waiting.wallets_scan() && self.wallets.spend_scans()
    }

    /// Whether the scan in flight is Add a key's own.
    pub(crate) fn key_scans(&self) -> bool {
        self.waiting.keys_scan() && self.keys.key_scans()
    }

    /// Whether the scan in flight is a key slot's of Make a new wallet.
    pub(crate) fn slot_scans(&self) -> bool {
        self.waiting.wallets_scan() && self.wallets.slot_scans()
    }

    /// The open spend, or that there is none, once it is not what the wallets area was last told.
    pub(crate) fn spending_changed(
        &mut self,
    ) -> Option<Option<faraday_kernel::session::SpendOpen>> {
        let now = self.signing.spend_open();
        if now == self.spending_sent {
            return None;
        }
        self.spending_sent.clone_from(&now);
        Some(now)
    }

    /// The word-list sheet's state: whether it stands, and what its keys do.
    #[must_use]
    pub fn word_list(&self) -> &faraday_word_list::State {
        &self.word_list
    }

    /// The guide's state: whether it stands, and what its keys do.
    #[must_use]
    pub fn guide(&self) -> &faraday_guide_sheet::State {
        &self.guide
    }

    /// The guide's section of the step the page stands at, where its flow has one for it
    /// (`faraday_kernel::StepFlow::guide_part`).
    #[must_use]
    pub fn guide_part(&self, page: crate::Page) -> Option<&'static str> {
        match page {
            crate::Page::Wallets(p) => self.wallets.guide_part(p),
            crate::Page::Keys(p) => self.keys.guide_part(p),
            crate::Page::Signing(p) => self.signing.guide_part(p),
            crate::Page::Checks(p) => self.checks.guide_part(p),
            crate::Page::Tools(p) => self.tools.guide_part(p),
            _ => None,
        }
    }

    /// Each GPG key a backup flow here made, with how far its backup is written: the root tells
    /// the vault owner, whose key's page says it.
    #[must_use]
    pub fn gpg_backups(&self) -> Vec<faraday_kernel::vaults::GpgBackup> {
        self.wallets.gpg_backups()
    }

    /// The page a flow on `page` leaves to when nothing is before it: Tools for a GPG key's or
    /// Secure Boot keys' backup flow, which a lock's restart opens with only the unseen Home
    /// behind it; none for any other page.
    #[must_use]
    pub fn begun_on(&self, page: crate::Page) -> Option<crate::Page> {
        match page {
            crate::Page::Wallets(faraday_wallets_area::Page::BackupFlow)
                if self.wallets.backup_flow_on_tools() =>
            {
                Some(crate::Page::Tools(faraday_tools_area::Page::Catalog))
            }
            _ => None,
        }
    }

    /// Whether the page on show keeps the supporting pane's place for its own, so that the guide
    /// is the sheet there (`docs/LAYOUT.md` section 6): the backup flow's board, and the dice
    /// column of Make codex32 shares.
    #[must_use]
    pub fn keeps_pane(&self, page: crate::Page) -> bool {
        match page {
            crate::Page::Wallets(
                faraday_wallets_area::Page::Backup | faraday_wallets_area::Page::BackupFlow,
            ) => true,
            crate::Page::Keys(_) => self.keys.codex_shares().keeps_pane(),
            _ => false,
        }
    }

    /// What Home's Scan brought into the session, to be marked Just scanned in the pane drawn on
    /// Home: none unless Home is shown, and none after a press on a row, a change of page, the
    /// next scan or a lock. The frame hands it to the session owner's `present`.
    #[must_use]
    pub fn landed(&self) -> Option<faraday_kernel::session::Landing> {
        self.marked.shown()
    }

    /// What came into the session is landed on: its row is marked, and where Home is not shown
    /// yet it stands when it is.
    pub(crate) fn land(&mut self, what: faraday_kernel::session::Landed) {
        self.landings += 1;
        self.marked.land(what, self.landings, self.home_shown);
    }

    /// The device check's and the held-back inputs' state.
    #[must_use]
    pub fn devices(&self) -> &faraday_devices::State {
        &self.devices
    }

    /// The keys area's state.
    #[must_use]
    pub fn keys(&self) -> &faraday_keys_area::State {
        &self.keys
    }

    /// Tell the composite which page is shown, so a stick's visit is not taken over the backup
    /// flow, and which sticks the person has visited (Files shown with them in).
    pub fn set_shown(&mut self, page: &crate::Page, view: &faraday_kernel::View<'_>) {
        self.home_shown = matches!(page, crate::Page::Home);
        self.marked.page(self.home_shown);
        self.backup_flow_shown = page.takes_stick();
        self.follow_sticks(matches!(page, crate::Page::Files(_)), view);
    }

    /// The Secret out sheet's state.
    #[must_use]
    pub fn secrets(&self) -> &faraday_secrets::State {
        &self.secrets
    }

    /// Whether the open scan stands in the session pane's place, beside the page.
    #[must_use]
    pub fn scan_in_pane(&self) -> bool {
        self.scan.in_pane()
    }

    /// Whether the Secret out sheet is up (a secret waiting or the ask for the hold).
    #[must_use]
    pub fn secrets_open(&self) -> bool {
        crate::update::secrets_open(self)
    }

    /// Whether the Secret out sheet is kept off the screen: the page that offered its secret was
    /// left, and the secret waits for it to be shown again or a lock (A13).
    #[must_use]
    pub fn secrets_away(&self) -> bool {
        crate::update::secrets_held(self) && self.secrets_away
    }

    /// Whether the wallets area's Sweep sheet is up: a carded key's Sweep way opens it over any
    /// page.
    #[must_use]
    pub fn sweep_open(&self) -> bool {
        self.wallets.sweep_open()
    }

    /// Whether the Sweep sheet is kept off the screen: the page it was up over was left (A13).
    #[must_use]
    pub fn sweep_away(&self) -> bool {
        self.wallets.sweep_away()
    }

    /// Whether the sheet that opens a Krux code is up, over whatever page asked.
    #[must_use]
    pub fn krux_sheet_open(&self) -> bool {
        self.keys.krux_sheet_up()
    }

    /// Whether the Secure Boot keys sheet is up, over the vault page whose record it is of.
    #[must_use]
    pub fn secure_boot_open(&self) -> bool {
        self.keys.secure_boot().up()
    }

    /// Whether the Secure Boot keys sheet is off the screen with the page it was up over.
    #[must_use]
    pub fn secure_boot_away(&self) -> bool {
        self.keys.secure_boot().away()
    }

    /// The power feature's state.
    #[must_use]
    pub fn power(&self) -> &faraday_power::State {
        &self.power
    }
}
