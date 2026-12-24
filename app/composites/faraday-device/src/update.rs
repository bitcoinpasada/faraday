use faraday_checks_area::Checks;
use faraday_devices::Devices;
use faraday_files_area::Files;
use faraday_guide_sheet::GuideSheet;
use faraday_home::Home;
use faraday_kernel::session::FileKind;
use faraday_kernel::{
    AtLock, Carried, Ctx, Effects, Feature, Notice, Public, Route, Tool, Top, View, route,
};
use faraday_keys_area::Keys;
use faraday_power::Power;
use faraday_signing_area::Signing;
use faraday_tools_area::Tools;
use faraday_wallets_area::Wallets as WalletsArea;

use crate::state::built;
use crate::{Area, Ask, Device, Msg, Out, Page, State};

/// Why a message is refused before `update` sees it.
#[derive(Public)]
pub enum Refusal {
    /// The device check's: a virtual machine is never let through, and the sheet asks first.
    Devices(faraday_devices::Refusal),
    /// A child of the keys area's.
    Keys(faraday_keys_area::Refusal),
    /// A child of the wallets area's.
    Wallets(faraday_wallets_area::Refusal),
    /// A child of the signing area's.
    Signing(faraday_signing_area::Refusal),
    /// The files area's or a child of it.
    Files(faraday_files_area::Refusal),
    /// A child of the tools area's.
    Tools(faraday_tools_area::Refusal),
    /// A child of the checks area's.
    Checks(faraday_checks_area::Refusal),
    /// A press on the session pane's.
    Session(faraday_present::session_press::SessionRefusal),
    /// The step shown must not be left (a key being made): what would lead away is refused.
    Stays,
}

impl Feature for Device {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        State::start(carried, cx)
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        let fx = handle(state, msg, cx);
        fx.and(hiding(state)).and(spending(state))
    }

    /// Every notice goes to each child that is built, in order (03 A21); the other children are
    /// not built and take none. The keys and wallets areas take it on to the children of theirs
    /// that are built.
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        let fx = noticed(state, notice, cx);
        fx.and(hiding(state)).and(spending(state))
    }

    /// Each child that is built puts what it carries, in the order the composite holds them
    /// (05 §7.4): the lock feature's what was locked, and the devices' input counts. The other
    /// children are not built and carry nothing.
    fn carry(state: &mut State, into: &mut Carried) {
        <Power as Feature>::carry(&mut state.power, into);
        <Devices as Feature>::carry(&mut state.devices, into);
        <Keys as Feature>::carry(&mut state.keys, into);
        <WalletsArea as Feature>::carry(&mut state.wallets, into);
        <Signing as Feature>::carry(&mut state.signing, into);
        <Checks as Feature>::carry(&mut state.checks, into);
        <Tools as Feature>::carry(&mut state.tools, into);
        <Files as Feature>::carry(&mut state.files, into);
        into.put(
            crate::seen::SEEN,
            &crate::seen::Seen::of(&state.sticks_seen),
        );
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Home(m) => Home::refuses(&state.home, m, view).map(|r| match r {}),
            Msg::Power(m) => Power::refuses(&state.power, m, view).map(|r| match r {}),
            Msg::Guide(m) => GuideSheet::refuses(&state.guide, m, view).map(|r| match r {}),
            Msg::WordList(m) => {
                faraday_word_list::WordList::refuses(&state.word_list, m, view).map(|r| match r {})
            }
            Msg::GuideHome | Msg::GuideAt(_) | Msg::GuideHelp(..) | Msg::GuideTips => None,
            Msg::GpgAsk(_) => None,
            Msg::Devices(m) => Devices::refuses(&state.devices, m, view).map(Refusal::Devices),
            Msg::Keys(m) => Keys::refuses(&state.keys, m, view).map(Refusal::Keys),
            Msg::Wallets(m) => WalletsArea::refuses(&state.wallets, m, view).map(Refusal::Wallets),
            Msg::Signing(m) => Signing::refuses(&state.signing, m, view).map(Refusal::Signing),
            Msg::Files(m) => Files::refuses(&state.files, m, view).map(Refusal::Files),
            Msg::Tools(m) => Tools::refuses(&state.tools, m, view).map(Refusal::Tools),
            // The Secret out sheet refuses nothing: a press it cannot act on is answered on it.
            Msg::Secrets(_) | Msg::SecretsLeft | Msg::SecretsBack => None,
            Msg::Session(p) => p.refuses(view).map(Refusal::Session),
            Msg::Checks(m) if built::CHECKS => {
                Checks::refuses(&state.checks, m, view).map(Refusal::Checks)
            }
            _ => None,
        }
    }
}

/// The open spend came, found its wallet, had a step done, was finished or went: told to the
/// wallets area, whose Spend from a backup follows the spend it began and asks before it gives
/// one up, and to Files, which offers another signer's copy of it. Sent only when the answer changes.
fn spending(state: &mut State) -> Effects<Msg, Out> {
    match state.spending_changed() {
        Some(open) => Effects::none()
            .then(Msg::Files(faraday_files_area::Msg::Spending(open.clone())))
            .then(Msg::Wallets(faraday_wallets_area::Msg::spending(open))),
        None => Effects::none(),
    }
}

/// Spend from a backup started over, or ended with this ending: the open spend goes with it.
fn spend_gone(ending: Option<faraday_kernel::Ending>) -> Effects<Msg, Out> {
    let fx = Effects::none().then(Msg::Signing(faraday_signing_area::Msg::spend_given_up()));
    match ending {
        Some(ending) => fx.out(Out::Leave(ending)),
        None => fx,
    }
}

/// A hide of real risk begins or ends: a device that can capture the screen held by the device
/// check, or the idle warning's mask. Sent to the runtime only when the answer changes, after
/// every message and notice, so the screens that read `Facts::hiding` draw what it hid again at
/// once with no press.
fn hiding(state: &mut State) -> Effects<Msg, Out> {
    match state.hiding_changed() {
        Some(on) => Effects::none().out(Out::Top(Top::Hiding(on))),
        None => Effects::none(),
    }
}

/// One message to the child it is for.
fn handle(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match msg {
        Msg::Home(m) => route::<Home>(&mut state.home, m, cx).lift(Msg::Home, home_out),
        Msg::Find(p) => crate::find::pressed(state, p, cx),
        Msg::Power(m) => {
            let covered = lock_up(state);
            let fx = route::<Power>(&mut state.power, m, cx).lift(Msg::Power, power_out);
            if covered || !lock_up(state) {
                return fx;
            }
            // The Lock sheet comes up over whatever is open: what waited under the Devices
            // sheet goes (`main`'s `lock_sheet_replaces_devices`). Only devices is told: a
            // notice to power would give a mode change's Lock sheet up.
            let left = <Devices as Feature>::notice(&mut state.devices, &Notice::Left, cx);
            let dropped = dropped_ask(state);
            fx.and(left.lift(Msg::Devices, devices_out)).and(dropped)
        }
        Msg::Guide(m) => route::<GuideSheet>(&mut state.guide, m, cx).lift(Msg::Guide, guide_out),
        Msg::WordList(m) => route::<faraday_word_list::WordList>(&mut state.word_list, m, cx)
            .lift(Msg::WordList, word_list_out),
        // Home's own Guide row: the guide opens at Home's key, which reads the session.
        Msg::GuideHome => {
            let place = home_place(&cx.view);
            route::<GuideSheet>(&mut state.guide, faraday_guide_sheet::Msg::Open(place), cx)
                .lift(Msg::Guide, guide_out)
        }
        // Tips stands on Home: the guide follows Home's page from there, Tips shown as a page of
        // the guide that Back leaves for the page it was pressed on.
        Msg::GuideTips => {
            let home = crate::frame::guide_resolve(crate::frame::home_key(&cx.view));
            let place = crate::frame::guide_place(&cx.view, home, true);
            let open = faraday_guide_sheet::Msg::OpenAt(place, crate::frame::TIPS_KEY);
            route::<GuideSheet>(&mut state.guide, open, cx).lift(Msg::Guide, guide_out)
        }
        Msg::GuideHelp(page, key) => {
            // The key and the place the ? on the bar names for this page: the step's section
            // where its flow has one, else the page's lead (`crate::frame::page_key`).
            let (key, free) = match page {
                Some(page) => (
                    state
                        .guide_part(page)
                        .unwrap_or_else(|| crate::frame::page_key(page, &cx.view)),
                    !state.keeps_pane(page),
                ),
                None => (key, true),
            };
            let place = crate::frame::guide_place(&cx.view, crate::frame::guide_resolve(key), free);
            route::<GuideSheet>(&mut state.guide, faraday_guide_sheet::Msg::Open(place), cx)
                .lift(Msg::Guide, guide_out)
        }
        Msg::GuideAt(key) => {
            let place = crate::frame::guide_place(&cx.view, crate::frame::guide_resolve(key), true);
            route::<GuideSheet>(&mut state.guide, faraday_guide_sheet::Msg::Open(place), cx)
                .lift(Msg::Guide, guide_out)
        }
        Msg::Devices(m) => {
            // Cancel (and Back over the sheet, which sends it) gives no answer: the ask ends
            // (`main`'s `cancel`).
            let cancel = matches!(
                m,
                faraday_devices::Msg::Press(faraday_devices::Press::Cancel)
            );
            let fx = route::<Devices>(&mut state.devices, m, cx).lift(Msg::Devices, devices_out);
            if cancel {
                fx.and(dropped_ask(state))
            } else {
                fx
            }
        }
        Msg::Press(press) => <Device as Feature>::update(state, Msg::from(press), cx),
        Msg::StickPulled => stick_pulled(state, cx),
        Msg::StickWaits => {
            Effects::none().then(Msg::Power(faraday_power::Msg::Show(stick_waits(state, cx))))
        }
        Msg::VisitForKey => {
            let add = state.keys.add_key();
            let key_for = faraday_files_area::KeyFor {
                wants: add.wants().clone(),
                slot: add.for_create(),
            };
            Effects::none().then(Msg::Files(faraday_files_area::Msg::ForKey(key_for)))
        }
        Msg::SlotGone => Effects::none().then(Msg::Keys(faraday_keys_area::Msg::SlotGone)),
        Msg::NewKey => crate::after_pull::new_key(state, cx),
        Msg::NewShares => crate::after_pull::new_shares(state, cx),
        Msg::GpgTile => gpg_tile(state, cx),
        Msg::GpgAsk(press) => crate::gpg_ask::update(press, state),
        Msg::PullAsked => crate::after_pull::pull(state, crate::after_pull::AfterPull::Vaults),
        Msg::Resume => crate::after_pull::resume(state),
        // The Pull sheet's Cancel: the press it held is dropped, so no later Pull sheet resumes it.
        Msg::PullGivenUp => {
            state.after_pull = None;
            Effects::none()
        }
        Msg::Session(press) => {
            // A press on a row: its details or its page open, and the mark has been seen.
            state.marked.forget();
            if let faraday_present::SessionPress::Resume(going) = press {
                let page = state.resume_page(going);
                // Two backups left stand on the one page: the row's own is brought to it.
                if page == crate::Page::Wallets(faraday_wallets_area::Page::BackupFlow) {
                    let wallet = going != faraday_kernel::session::Going::Keys;
                    let left = faraday_wallets_area::Msg::resume_left(wallet);
                    return Effects::none().then(Msg::Wallets(left));
                }
                return Effects::none().out(Out::Open(page));
            }
            if let faraday_present::SessionPress::FileDo(id) = press {
                return file_do(&state.files, id, &cx.view);
            }
            if let faraday_present::SessionPress::FileOffer(id, n) = press {
                return file_offer(&state.files, id, n, &cx.view);
            }
            // A copy's scan, with a stick in, waits under the Pull sheet like every camera scan.
            if crate::after_pull::waits(state, &Msg::Session(press.clone()), cx) {
                return crate::after_pull::pull(
                    state,
                    crate::after_pull::AfterPull::Session(press),
                );
            }
            session_pressed(press, &cx.view)
        }
        // Home's Scan brought something in: the person is taken to Home, its row marked.
        Msg::Landed(what) => {
            state.land(what);
            Effects::none().out(Out::Open(Page::Home))
        }
        // A description that did not load: the Krux sheet or tool whose code held it says why,
        // else Home's Scan opens again with the line.
        Msg::ScanRefused(by, why) => {
            use faraday_files_area::ReadBy;
            let krux = |sheet, why| {
                let line = faraday_krux::Handed::NotLoaded(why);
                Effects::none().then(Msg::Keys(faraday_keys_area::Msg::KruxHanded(sheet, line)))
            };
            match by {
                ReadBy::KruxSheet => krux(true, why),
                ReadBy::KruxTool => krux(false, why),
                ReadBy::HomeScan => {
                    let ask = crate::home_scan::reopened(state);
                    Effects::none().then(Msg::Scan(faraday_scan::Msg::Refused(ask, why)))
                }
            }
        }
        Msg::SpendGone(ending) => spend_gone(ending),
        Msg::Published(press) => crate::published::update(press, &cx.view),
        Msg::PublishedDone | Msg::SetRecorded => Effects::none(),
        // A key goes to the area that owns the shown page: on Files, to the field of its
        // Rename popup, a file's own or a stick file's. Home and Checks have no field.
        // With a stick in, a page that may take a secret gets no key from the root: the one
        // place a key with no field route of its own is refused (SECURITY-MODEL).
        Msg::Key(page, _) if cx.view.facts.stick_in() && page.typing().is_private() => {
            Effects::none()
        }
        Msg::Key(page, key) => match page {
            Page::Keys(p) => <Device as Feature>::update(
                state,
                Msg::Keys(faraday_keys_area::Msg::Key(p, key)),
                cx,
            ),
            Page::Wallets(p) => <Device as Feature>::update(
                state,
                Msg::Wallets(faraday_wallets_area::Msg::Key(p, key)),
                cx,
            ),
            Page::Signing(p) => <Device as Feature>::update(
                state,
                Msg::Signing(faraday_signing_area::Msg::Key(p, key)),
                cx,
            ),
            Page::Files(_) => <Device as Feature>::update(
                state,
                Msg::Files(faraday_files_area::Msg::Key(key)),
                cx,
            ),
            // The Tools area's fields take their keys by their own route.
            Page::Home | Page::Checks(_) | Page::Tools(_) => Effects::none(),
        },
        // BIP-85's Load as a key, a making begun on Make a new wallet's Keys card and a seed taken
        // on the Check page, or a file's offer that takes its seed, with a stick in, wait under the Pull sheet.
        msg @ (Msg::Keys(_) | Msg::Wallets(_) | Msg::Checks(_) | Msg::Offered(_))
            if crate::after_pull::waits(state, &msg, cx) =>
        {
            match crate::after_pull::held(msg) {
                Some(held) => crate::after_pull::pull(state, held),
                None => Effects::none(),
            }
        }
        Msg::Keys(m) => {
            use faraday_keys_area::{Msg as K, Page};
            match &m {
                K::Left | K::PageLeft(Page::Entry) => state.waiting.left(),
                K::PageLeft(_) => state.waiting.left_but_entry(state.keys.key_scans()),
                _ => {}
            }
            // A codex32 set made here takes no identifier the backup in progress places.
            state.keys.plan_carries(state.wallets.plan_codex32());
            route::<Keys>(&mut state.keys, m, cx).lift(Msg::Keys, keys_out)
        }
        Msg::Wallets(m) => {
            if matches!(m, faraday_wallets_area::Msg::Left) {
                state.waiting.left_but_entry(state.keys.key_scans());
            }
            // Explore works its reading out when it is shown: the page the area is told of
            // opens beside that message (`faraday_wallets_area::Msg::Show`).
            let shown = match &m {
                faraday_wallets_area::Msg::Show(page) => Some(*page),
                _ => None,
            };
            let fx =
                route::<WalletsArea>(&mut state.wallets, m, cx).lift(Msg::Wallets, wallets_out);
            match shown {
                Some(page) => fx.out(Out::Open(Page::Wallets(page))),
                None => fx,
            }
        }
        // The scan sheet a page's Scan opened, the scan's answers from the camera, and the
        // QR sheet.
        Msg::Scan(m) => {
            route::<faraday_scan::Scan>(&mut state.scan, m, cx).lift(Msg::Scan, scan_out)
        }
        Msg::AddRandomness => {
            Effects::none().out(Out::Open(Page::Keys(faraday_keys_area::Page::Randomness)))
        }
        Msg::AreaAsked(who, Ask::Reveal(gate)) => {
            state.waiting.ask_reveal(who);
            <Device as Feature>::update(state, Msg::Devices(faraday_devices::Msg::Reveal(gate)), cx)
        }
        Msg::AreaAsked(who, Ask::Scan(scan)) => {
            // The next scan: what the last brought in is no longer marked.
            if scan == faraday_kernel::ScanFor::Home {
                state.marked.forget();
            }
            let scan = crate::home_scan::ask_of(state, scan);
            // The vault owner's sheet asks for the public key; the answer is the device's to file.
            let who = if scan == faraday_kernel::ScanFor::GpgPublic {
                Area::GpgPublic
            } else {
                who
            };
            state.waiting.ask_scan(who);
            <Device as Feature>::update(state, Msg::Scan(faraday_scan::Msg::Ask(scan)), cx)
        }
        // An area's gate is of the app's space; a vault owner's goes up to the root. An
        // answer nobody waits for goes up as it did.
        Msg::Cleared(gate) => {
            let area = if gate.is_vaults() {
                None
            } else {
                state.waiting.cleared()
            };
            match area {
                Some(Area::Keys) => <Device as Feature>::update(
                    state,
                    Msg::Keys(faraday_keys_area::Msg::Cleared(gate)),
                    cx,
                ),
                Some(Area::Wallets) => <Device as Feature>::update(
                    state,
                    Msg::Wallets(faraday_wallets_area::Msg::Cleared(gate)),
                    cx,
                ),
                // The signing area asks for no reveal, so no answer is its.
                Some(Area::Signing) => Effects::none(),
                // Nor does the checks area: its `Out` has no reveal.
                Some(Area::Checks) => Effects::none(),
                Some(Area::Tools) => <Device as Feature>::update(
                    state,
                    Msg::Tools(faraday_tools_area::Msg::Cleared(gate)),
                    cx,
                ),
                // Nothing in the files area asks for a reveal (neither the boot import nor the
                // stick visit sends one), nor does Home's Scan, so no answer is theirs.
                Some(
                    Area::Files
                    | Area::Home
                    | Area::WalletKey(_)
                    | Area::KeyCopy(_)
                    | Area::GpgPublic,
                ) => Effects::none(),
                // The vault owner's reveal goes up by the gate; it asks for a scan only.
                Some(Area::Vaults(_)) => Effects::none(),
                None => Effects::none().out(Out::Top(Top::Cleared(gate))),
            }
        }
        // What a scan read goes by its asker and its kind.
        read @ (Msg::Read(..) | Msg::ReadCode(..)) => crate::home_scan::went(state, read, cx),
        Msg::KruxContents(to, code) => crate::krux_contents::landed(state, to, &code, cx),
        Msg::Scanned(text) => match state.waiting.scanned() {
            Some(Area::Keys) => <Device as Feature>::update(
                state,
                Msg::Keys(faraday_keys_area::Msg::Scanned(text)),
                cx,
            ),
            Some(Area::Wallets) => <Device as Feature>::update(
                state,
                Msg::Wallets(faraday_wallets_area::Msg::Scanned(text)),
                cx,
            ),
            Some(Area::Signing) => <Device as Feature>::update(
                state,
                Msg::Signing(faraday_signing_area::Msg::Scanned(text)),
                cx,
            ),
            Some(Area::Checks) => <Device as Feature>::update(
                state,
                Msg::Checks(faraday_checks_area::Msg::Scanned(text)),
                cx,
            ),
            Some(Area::Tools) => <Device as Feature>::update(
                state,
                Msg::Tools(faraday_tools_area::Msg::Scanned(text)),
                cx,
            ),
            // Nothing in the files area asks for a scan (neither the boot import nor the stick
            // visit sends one), so no answer is its; Home's comes as `Read`, never as this.
            Some(Area::Files | Area::Home | Area::WalletKey(_) | Area::GpgPublic) => {
                Effects::none()
            }
            // A key's copy is compared where it was read, and told.
            Some(Area::KeyCopy(fp)) => crate::key_copy::scanned(fp, text.as_str().as_bytes(), cx),
            // What the camera read goes up to the vault owner, with the ticket it asked with.
            Some(Area::Vaults(ticket)) => {
                Effects::none().out(Out::Top(Top::ScanRead(ticket, text)))
            }
            None => Effects::none(),
        },
        // The area that asked for the scan of a seed goes on to the way that types the words;
        // the others end the scan and have nothing more: their page offers its typed way.
        Msg::TypeWords => match state.waiting.scanned() {
            Some(Area::Keys) => {
                <Device as Feature>::update(state, Msg::Keys(faraday_keys_area::Msg::TypeWords), cx)
            }
            Some(Area::Checks) => <Device as Feature>::update(
                state,
                Msg::Checks(faraday_checks_area::Msg::TypeWords),
                cx,
            ),
            Some(Area::WalletKey(wallet)) => {
                Effects::none().then(Msg::Keys(faraday_keys_area::Msg::ForSpend {
                    wallet,
                    form: faraday_forms::Form::Words.code(),
                    part: None,
                }))
            }
            Some(Area::Wallets) => <Device as Feature>::update(
                state,
                Msg::Wallets(faraday_wallets_area::Msg::TypeWords),
                cx,
            ),
            _ => Effects::none(),
        },
        // Practice's sample for a Krux code's copy: only Back up's Krux code item asks for that scan.
        Msg::OwnCode => match state.waiting.scanned() {
            Some(Area::Wallets) => <Device as Feature>::update(
                state,
                Msg::Wallets(faraday_wallets_area::Msg::OwnCode),
                cx,
            ),
            _ => Effects::none(),
        },
        // A binary code goes to the area whose scan asked for one: a PSBT to the wallets
        // area's Sweep sheet or the signing area's Decode, a CompactSeedQR to the keys area's
        // Convert and the checks area's Seed card, a block header's bytes to the tools area's
        // Check a timestamp. Every other area's scan takes text, so its ask is done with and the code dropped.
        Msg::ScannedCode(code) => match state.waiting.scanned() {
            Some(Area::Keys) => <Device as Feature>::update(
                state,
                Msg::Keys(faraday_keys_area::Msg::ScannedCode(code)),
                cx,
            ),
            Some(Area::Wallets) => <Device as Feature>::update(
                state,
                Msg::Wallets(faraday_wallets_area::Msg::ScannedCode(code)),
                cx,
            ),
            Some(Area::Signing) => <Device as Feature>::update(
                state,
                Msg::Signing(faraday_signing_area::Msg::ScannedCode(code)),
                cx,
            ),
            Some(Area::Tools) => <Device as Feature>::update(
                state,
                Msg::Tools(faraday_tools_area::Msg::ScannedCode(code)),
                cx,
            ),
            Some(Area::Checks) => <Device as Feature>::update(
                state,
                Msg::Checks(faraday_checks_area::Msg::ScannedCode(code)),
                cx,
            ),
            Some(Area::KeyCopy(fp)) => crate::key_copy::scanned(fp, code.expose(), cx),
            _ => Effects::none(),
        },
        Msg::ScanClosed => scan_closed(state, cx),
        Msg::ScanWay(ticket, gone) => crate::ways::pressed(state, ticket, &gone, cx),
        Msg::SetupAnswered(ticket, answer) => crate::ways::answered(state, ticket, &answer, cx),
        Msg::CardFor(ticket, whole) => {
            let beside = crate::ways::beside(state, whole.bytes(), cx);
            <Device as Feature>::update(
                state,
                Msg::Scan(faraday_scan::Msg::Card(ticket, whole, beside)),
                cx,
            )
        }
        Msg::CameraLate => crate::camera::late(state),
        Msg::Signing(m) => {
            // The page the area is told of opens beside that message, as Wallets' does.
            let shown = match &m {
                faraday_signing_area::Msg::Show(page) => Some(*page),
                _ => None,
            };
            let fx = route::<Signing>(&mut state.signing, m, cx).lift(Msg::Signing, signing_out);
            match shown {
                Some(page) => fx.out(Out::Open(Page::Signing(page))),
                None => fx,
            }
        }
        Msg::Checks(m) => when(built::CHECKS, || {
            route::<Checks>(&mut state.checks, m, cx).lift(Msg::Checks, checks_out)
        }),
        Msg::Tools(m) => {
            if matches!(m, faraday_tools_area::Msg::Left) {
                state.waiting.left();
            }
            route::<Tools>(&mut state.tools, m, cx).lift(Msg::Tools, tools_out)
        }
        Msg::Files(m) => {
            let outs = files_outs(state.backup_flow_shown);
            route::<Files>(&mut state.files, m, cx).lift(Msg::Files, outs)
        }
        // Check a multisig setup begins and takes the file as its setup, as a press on the
        // file's row of the Setup card does.
        Msg::CheckSetup(id) => Effects::none()
            .then(Msg::Checks(faraday_checks_area::Msg::begin(true)))
            .then(Msg::Checks(faraday_checks_area::Msg::setup_file(id))),
        Msg::LoadKeyFile(id) => {
            let mut inbox = cx.view.session.inbox().iter();
            let share = inbox.any(|f| f.id == id && f.kind == FileKind::SeedPart);
            Effects::none().then(if share {
                Msg::Keys(faraday_keys_area::Msg::AddFile(id))
            } else {
                Msg::Files(faraday_files_area::Msg::LoadKey(id))
            })
        }
        Msg::RestoreShares => {
            let sheets = cx.view.session.inbox().iter();
            let sheets = sheets.filter(|f| f.kind == FileKind::Share);
            Effects::none()
                .then(Msg::Wallets(faraday_wallets_area::Msg::restore_sheets(
                    sheets.map(|f| f.id).collect(),
                )))
                .out(Out::Open(Page::Wallets(
                    faraday_wallets_area::Page::Restore,
                )))
        }
        Msg::UseKeyFile => {
            Effects::none().out(Out::Open(Page::Wallets(faraday_wallets_area::Page::Create)))
        }
        Msg::BackUpFile(id) => match cx.view.session.found().loaded_for(id) {
            Some(wallet) => {
                Effects::none().then(Msg::Wallets(faraday_wallets_area::Msg::back_up(wallet)))
            }
            // The wallet went, or the file did, between the menu's drawing and its press.
            None => Effects::none(),
        },
        Msg::SignBrought(id) => Effects::none()
            .then(Msg::Signing(faraday_signing_area::Msg::spend_brought(id)))
            .out(Out::Open(Page::Signing(faraday_signing_area::Page::Spend))),
        Msg::SignFrom(id, stick) => Effects::none()
            .then(Msg::Signing(faraday_signing_area::Msg::spend_from(
                id, stick,
            )))
            .out(Out::Open(Page::Signing(faraday_signing_area::Page::Spend))),
        Msg::Offered(offer) => match offer_route(offer) {
            Some((page, msg)) => {
                let fx = Effects::none().then(msg);
                match page {
                    Some(page) => fx.out(Out::Open(page)),
                    None => fx,
                }
            }
            None => match vault_top(offer, &cx.view) {
                Some(top) => Effects::none().out(Out::Top(top)),
                None => Effects::none(),
            },
        },
        Msg::VaultLeads(lead) => vault_leads(lead, &cx.view),
        Msg::SecureBoot(faraday_kernel::feature::SecureBootRecord { vault, owner }) => {
            let backup = state
                .wallets
                .key_backup(faraday_backup_flow::Kind::SecureBoot, &owner)
                .map(|b| faraday_secure_boot::Backup {
                    written: b.written,
                    places: b.places,
                    all: b.all,
                });
            let subject = faraday_secure_boot::Subject { vault, owner };
            let open = faraday_secure_boot::Msg::Open(subject, backup);
            route::<Keys>(
                &mut state.keys,
                faraday_keys_area::Msg::SecureBoot(open),
                cx,
            )
            .lift(Msg::Keys, keys_out)
        }
        Msg::SecretCode(title, text) => <Device as Feature>::update(
            state,
            Msg::Scan(faraday_scan::Msg::Show(faraday_scan::QrShow::secret(
                title,
                faraday_text::Text::of(text.as_str()),
            ))),
            cx,
        ),
        Msg::Camera(child, on) => crate::camera::held(state, child, on, cx),
        Msg::CameraFact(fact) => crate::camera::fact(state, fact, cx),
        Msg::Secrets(m) => secrets(state, m, cx),
        Msg::SecretsLeft => {
            put_away_secrets(state);
            Effects::none()
        }
        Msg::SecretsBack => {
            state.secrets_away = false;
            faraday_secrets::look_in_vault(&mut state.secrets, cx);
            Effects::none()
        }
        Msg::KruxLeft => Effects::none()
            .then(Msg::Keys(faraday_keys_area::Msg::PageLeft(
                faraday_keys_area::Page::KefTool,
            )))
            .then(Msg::wallets_left()),
        Msg::UnlockAnswered(ticket, answer) => Effects::none().then(Msg::Files(
            faraday_files_area::Msg::UnlockAnswered(ticket, answer),
        )),
        Msg::SettingsText(text) => Effects::none().then(Msg::Files(
            faraday_files_area::Msg::StickVisit(faraday_stick_visit::Msg::Settings(text)),
        )),
    }
}

/// One notice to each child that is built.
fn noticed(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let held = state.backup_flow_shown;
    if matches!(notice, Notice::Left) {
        state.waiting.left();
        // The sheet belongs to the page that offered the secret: that page left, it goes off
        // the screen, and the secret and the facts of the set it would record are kept until a
        // lock (A13).
        put_away_secrets(state);
    }
    <Home as Feature>::notice(&mut state.home, notice, cx)
        .lift(Msg::Home, home_out)
        .and(<Power as Feature>::notice(&mut state.power, notice, cx).lift(Msg::Power, power_out))
        .and(
            <Devices as Feature>::notice(&mut state.devices, notice, cx)
                .lift(Msg::Devices, devices_out),
        )
        .and(
            <GuideSheet as Feature>::notice(&mut state.guide, notice, cx)
                .lift(Msg::Guide, guide_out),
        )
        .and(
            <faraday_scan::Scan as Feature>::notice(&mut state.scan, notice, cx)
                .lift(Msg::Scan, scan_out),
        )
        .and(<Keys as Feature>::notice(&mut state.keys, notice, cx).lift(Msg::Keys, keys_out))
        .and(
            <WalletsArea as Feature>::notice(&mut state.wallets, notice, cx)
                .lift(Msg::Wallets, wallets_out),
        )
        .and(
            <Signing as Feature>::notice(&mut state.signing, notice, cx)
                .lift(Msg::Signing, signing_out),
        )
        .and(when(built::CHECKS, || {
            <Checks as Feature>::notice(&mut state.checks, notice, cx).lift(Msg::Checks, checks_out)
        }))
        .and(<Tools as Feature>::notice(&mut state.tools, notice, cx).lift(Msg::Tools, tools_out))
        .and(
            <Files as Feature>::notice(&mut state.files, notice, cx)
                .lift(Msg::Files, files_outs(held)),
        )
}

/// Whether the Secret out sheet holds something: a secret waits on it, or its ask for the hold
/// does, shown or kept off the screen.
pub(crate) fn secrets_held(state: &State) -> bool {
    state.secrets.out().is_some() || state.secrets.plain().is_some()
}

/// Whether the Secret out sheet is up: it holds something, and the page that offered it is shown.
pub(crate) fn secrets_open(state: &State) -> bool {
    secrets_held(state) && !state.secrets_away
}

/// The page under the Secret out sheet was left: the sheet goes off the screen, what it holds
/// kept until the page is shown again or a lock (A13). A sheet holding nothing stays as it is.
fn put_away_secrets(state: &mut State) {
    if secrets_held(state) {
        state.secrets_away = true;
    }
}

/// A message of the Secret out sheet. A secret offered opens it; a press, an ask or an answer
/// while none is open does nothing. Its saves go to the session as the part sends them. What a
/// press finished (the secret saved, dropped or handed on) ends the sheet: its state is wiped,
/// so nothing of the secret stays here once it is done.
fn secrets(state: &mut State, msg: faraday_secrets::Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    use faraday_secrets::{Finished as F, Msg as S, Press as P};
    let takes = match &msg {
        // An offer or an ask for the hold opens the sheet; a press or an unprotected medium acts on
        // one that is up.
        S::Offer(_) | S::AskPlain(_) => true,
        // An answer to a save already sent finishes it, whether or not the sheet is still up.
        S::Put(_) | S::Removed(_) | S::Outbox(..) => true,
        S::Press(_) | S::UnprotectedOn(_) => secrets_open(state),
    };
    if !takes {
        return Effects::none();
    }
    // The part leaves the ask for the hold to its owner, who names the medium.
    let msg = match msg {
        S::Press(P::Unprotected) => {
            S::UnprotectedOn(faraday_text::Text::of(crate::sheet::noun(&cx.view)))
        }
        other => other,
    };
    // The facts of a whole set ride on the secret offered; they are kept apart from the sheet and
    // recorded only if the sheet says its files were written.
    let mut msg = msg;
    // A secret offered, or an ask for the hold, is up on the page shown: one kept off the screen
    // for a page left is replaced by it.
    if matches!(msg, S::Offer(_) | S::AskPlain(_)) && state.secrets_away {
        <faraday_secrets::State as AtLock>::at_lock(&mut state.secrets);
        state.recording.take();
        state.secrets_away = false;
    }
    if let S::Offer(out) = &mut msg {
        state.recording = match out.made.take() {
            Some(made) => crate::recording::Recording::Set(made),
            None => crate::recording::Recording::Nothing,
        };
    }
    let fx = faraday_secrets::update(&mut state.secrets, msg, cx).lift(Msg::Secrets, secrets_out);
    let Some(finished) = state.secrets.take_finished() else {
        return fx;
    };
    <faraday_secrets::State as AtLock>::at_lock(&mut state.secrets);
    let made = state.recording.take();
    // Where the secret went is said, as the sheet that asked is gone.
    let fx = match crate::sheet::saved(&finished, &cx.view) {
        Some(saved) => fx.note(saved),
        None => fx,
    };
    match (finished, made) {
        // The files are written: the set is on its key now.
        (F::SavedToVault { .. } | F::Unprotected { .. }, Some(made)) => {
            fx.change(made, (), |(), _| Msg::SetRecorded)
        }
        _ => fx,
    }
}

/// The Secret out sheet tells its owner nothing by an out.
fn secrets_out(out: faraday_kernel::Never) -> Route<Msg, Out> {
    match out {}
}

/// What an area does when it is built; an area that is not built does nothing.
fn when<M: faraday_kernel::Message, O: faraday_kernel::Message>(
    built: bool,
    fx: impl FnOnce() -> Effects<M, O>,
) -> Effects<M, O> {
    if built { fx() } else { Effects::none() }
}

/// The key scanner of a loaded wallet a spend is short of a key for.
fn wallet_key_scan(wallet: faraday_kernel::WalletId) -> Msg {
    Msg::AreaAsked(
        Area::WalletKey(wallet),
        Ask::Scan(faraday_kernel::ScanFor::WalletKey(wallet)),
    )
}

/// What a scan an area asked for read, as text: a wallet's key scanner routes it by its kind, and
/// any other area takes it.
pub(crate) fn area_read(
    state: &mut State,
    kind: faraday_scan::Kind,
    text: faraday_text::secret::SecretText,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let fx = forget_carried(state, kind, cx);
    let Some(wallet) = state.waiting.wallet_key() else {
        return fx.and(<Device as Feature>::update(state, Msg::Scanned(text), cx));
    };
    let _ = state.waiting.scanned();
    fx.and(crate::wallet_key::read(
        wallet,
        kind,
        text.as_str().as_bytes(),
    ))
}

/// The same for a code that is no text.
pub(crate) fn area_read_code(
    state: &mut State,
    kind: faraday_scan::Kind,
    code: faraday_port::bytes::Bytes,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let fx = forget_carried(state, kind, cx);
    let Some(wallet) = state.waiting.wallet_key() else {
        return fx.and(<Device as Feature>::update(
            state,
            Msg::ScannedCode(code),
            cx,
        ));
    };
    let _ = state.waiting.scanned();
    fx.and(crate::wallet_key::read(wallet, kind, code.expose()))
}

/// The reveal an area asked for waits no more (the Devices sheet went without an answer): the
/// area that asked is told, so its record goes too and a late answer clears nothing.
fn dropped_ask(state: &mut State) -> Effects<Msg, Out> {
    match state.waiting.dropped() {
        Some(Area::Keys) => Effects::none().then(Msg::Keys(faraday_keys_area::Msg::Dropped)),
        Some(Area::Wallets) => {
            Effects::none().then(Msg::Wallets(faraday_wallets_area::Msg::Dropped))
        }
        // The signing area asks for no reveal, so it has none to drop.
        Some(Area::Tools) => Effects::none().then(Msg::Tools(faraday_tools_area::Msg::Dropped)),
        Some(
            Area::Signing
            | Area::Checks
            | Area::Files
            | Area::Home
            | Area::WalletKey(_)
            | Area::KeyCopy(_)
            | Area::GpgPublic
            | Area::Vaults(_),
        )
        | None => Effects::none(),
    }
}

/// One of Power's sheets is up over what is open: the Lock sheet a lock asked for, the one after
/// a lock, the Power sheet (the Devices sheet's Power off asks it) or Remove every key's.
fn lock_up(state: &State) -> bool {
    matches!(
        state.power.sheet(),
        Some(
            faraday_power::Which::LockAsk
                | faraday_power::Which::Stick { .. }
                | faraday_power::Which::Locked
                | faraday_power::Which::Power
                | faraday_power::Which::RemoveKeys
        )
    )
}

/// What Home asks of the composite (06 §4.3): the flows it begins are other features' pages.
pub(crate) fn home_out(out: faraday_home::Out) -> Route<Msg, Out> {
    use faraday_home::Out as H;
    match out {
        // Start's menu stands under its button (06 §4.5).
        H::Start => Route::Up(Out::Front(Some(faraday_kernel::FrameSheet::StartMenu))),
        H::CreateWallet => Route::Up(Out::Open(Page::Wallets(faraday_wallets_area::Page::Create))),
        H::RestoreWallet => Route::Up(Out::Open(Page::Wallets(
            faraday_wallets_area::Page::Restore,
        ))),
        H::SpendBackup => Route::Up(Out::Open(Page::Wallets(
            faraday_wallets_area::Page::SpendBackup,
        ))),
        H::Guide => Route::To(Msg::GuideHome),
        // Tips: the guide at its Tips page, where the guide opens for any place.
        H::Tips => Route::To(Msg::GuideTips),
        // The lead's press is Files' Sign offer: Spend opens on the file.
        H::SignPsbt(id) => Route::To(Msg::Offered(faraday_files_area::Offer::Sign(id))),
        H::FinishBackup(key) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::FinishKey(key))),
        H::Place(place) => match place {
            faraday_home::Place::Wallets => Route::Up(Out::Open(Page::WALLETS)),
            faraday_home::Place::Check => Route::Up(Out::Open(Page::CHECK)),
            faraday_home::Place::Files => Route::Up(Out::Open(Page::FILES)),
            faraday_home::Place::Tools => Route::Up(Out::Open(Page::TOOLS)),
            faraday_home::Place::Vaults => Route::Up(Out::Vaults),
            faraday_home::Place::Settings => Route::Up(Out::Settings),
            faraday_home::Place::Backups => Route::Up(Out::Open(Page::Wallets(
                faraday_wallets_area::Page::Backups,
            ))),
        },
        // The Pi's foot: Lock asks first where something would be lost, as the bar's Lock; Power
        // off opens the Power sheet.
        H::Lock => Route::To(Msg::Power(faraday_power::Msg::Lock { asks_first: true })),
        H::PowerOff => Route::To(Msg::Power(faraday_power::Msg::Show(
            faraday_power::Which::Power,
        ))),
        // The floating Scan asks as the sidebar's and the rail's does.
        H::Scan => Route::To(Msg::AreaAsked(
            Area::Home,
            Ask::Scan(faraday_kernel::ScanFor::Home),
        )),
    }
}

/// Where the guide opens from Home: First start with nothing loaded, else Home's page
/// (`crate::frame::home_key`), in a window this composite knows nothing of. The window's class and what the page leaves free are the root's: its follow
/// message carries them, and the guide becomes the pane then where the window holds one.
pub(crate) fn home_place(view: &faraday_kernel::View<'_>) -> faraday_guide_sheet::Place {
    faraday_guide_sheet::Place {
        key: faraday_text::Text::of(crate::frame::home_key(view)),
        how_screen: None,
        how_step: None,
        release: faraday_text::Text::default(),
        room: faraday_guide_sheet::Room {
            extra_large: false,
            compact: false,
            held: false,
            place_free: true,
            narrow: false,
        },
    }
}

/// Where a glossary word found in the bar's search opens: in the window as it stands now, on no
/// page of its own, so the pane stands at the word until the page on show changes.
pub(crate) fn word_place(view: &faraday_kernel::View<'_>) -> faraday_guide_sheet::Place {
    faraday_guide_sheet::Place {
        key: faraday_text::Text::default(),
        ..crate::frame::guide_place(view, "", true)
    }
}

/// What the guide asks of the composite: its sheet goes up.
pub(crate) fn guide_out(out: faraday_guide_sheet::Out) -> Route<Msg, Out> {
    match out {
        faraday_guide_sheet::Out::Front(sheet) => Route::Up(Out::Front(sheet)),
    }
}

/// What the word list asks of the composite: its sheet goes up.
pub(crate) fn word_list_out(out: faraday_word_list::Out) -> Route<Msg, Out> {
    match out {
        faraday_word_list::Out::Front(sheet) => Route::Up(Out::Front(sheet)),
    }
}

/// What Power asks of the composite: its sheets and its endings go up.
pub(crate) fn power_out(out: faraday_power::Out) -> Route<Msg, Out> {
    match out {
        faraday_power::Out::Front(sheet) => Route::Up(Out::Front(sheet)),
        faraday_power::Out::Top(top) => Route::Up(Out::Top(top)),
        // Cancel, Not now, a pull or the sheet's scan: a write kept for that lock is given up.
        faraday_power::Out::NotLocked => visit_msg(faraday_stick_visit::Msg::NotLocked),
        // The open spend asks for its transaction, as its own Scan does.
        faraday_power::Out::ScanInstead => Route::To(Msg::AreaAsked(
            Area::Signing,
            Ask::Scan(faraday_kernel::ScanFor::Psbt),
        )),
    }
}

/// What the device check asks of the composite: its sheets and the end go up, and secrets on
/// show go off the screen when something that can capture it arrives (06 §7; `main`'s
/// `concerns_changed`).
pub(crate) fn devices_out(out: faraday_devices::Out) -> Route<Msg, Out> {
    use faraday_devices::Out as D;
    match out {
        D::Front(sheet) => Route::Up(Out::Front(sheet)),
        D::Away(sheet) => Route::Up(Out::Away(sheet)),
        D::Hide => Route::Up(Out::Top(Top::Hide)),
        // The Power dialog asks first where something would be lost (`main`'s `PowerAsk`).
        D::PowerOff => Route::To(Msg::Power(faraday_power::Msg::Show(
            faraday_power::Which::Power,
        ))),
        // An answer goes to the area that asked under its gate, else up to the root, which gives
        // it to the top state that asked (the vault owner's).
        D::Cleared(gate) => Route::To(Msg::Cleared(gate)),
    }
}

/// What the keys area asks of the composite: its page, ending, camera and sample go up, and a
/// press that would show a secret goes to the device check. A scan goes to the scan feature.
pub(crate) fn keys_out(out: faraday_keys_area::Out) -> Route<Msg, Out> {
    use faraday_keys_area::Out as K;
    match out {
        K::Open(page) => Route::Up(Out::Open(Page::Keys(page))),
        K::Guide(key) => Route::To(Msg::GuideAt(key)),
        K::Leave(ending) => Route::Up(Out::Leave(ending)),
        K::Scan(scan) => Route::To(Msg::AreaAsked(Area::Keys, Ask::Scan(scan))),
        K::Camera(on) => Route::To(Msg::Camera(crate::CameraChild::Keys, on)),
        K::CameraLate => Route::To(Msg::CameraLate),
        K::Reveal(gate) => Route::To(Msg::AreaAsked(Area::Keys, Ask::Reveal(gate))),
        K::Sample(sample) => Route::Up(Out::Sample(sample)),
        K::Secret(secret) => Route::To(Msg::Secrets(faraday_secrets::Msg::Offer(*secret))),
        K::Code(of, text) => code(of, text),
        K::Go(tool) => go(tool),
        K::Explore(place) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::explore_key(place))),
        K::MakeWallet(fp) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::make_from_key(fp))),
        K::Stick => visit(faraday_stick_visit::Origin::AddKey),
        // Check a signer's Open {vault} on Add a key: back to Add a key once the vault is open, or
        // its Unlock left; Open a vault: the vaults' list.
        K::Unlock(file, name) => Route::Up(Out::Top(Top::VaultFile(
            file,
            name,
            faraday_kernel::feature::VaultAsk::UnlockAndBack,
        ))),
        K::Vaults => Route::Up(Out::Vaults),
        K::KeyStands => Route::Up(Out::KeyStands),
        // The wallets area knows whether a wallet's backup still keeps the key.
        K::Checked(key) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::Checked(key))),
        // Add a key's seed for Restore's open slot goes back to the slot.
        K::Took(added) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::SlotTook(
            added.fingerprint,
        ))),
        // Add a key's seed for Spend from a backup goes back to the tab.
        K::SpendTook(added) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::SpendCame(
            added.fingerprint,
        ))),
        // Add a key's string for a backup's round goes back to its card.
        K::StringKept => Route::To(Msg::Wallets(faraday_wallets_area::Msg::StringKept)),
        // A seed Add a key's own Scan read: the seed sheet, over its page.
        K::EntrySeed(code) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::EntrySeed(code))),
        // Add a key, opened by a share read on a slot's Scan of Make a new wallet, loaded the key
        // of its set: to that slot.
        K::SlotKey(slot, added) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::SlotKey(
            slot,
            added.fingerprint,
        ))),
        // Add a key's codex32 form, begun for Make a new wallet's single key, loaded the key of
        // the shares typed there: back to the slot.
        K::SlotTyped(added) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::SlotTyped(
            added.fingerprint,
        ))),
        // The worksheet begun for Make a new wallet's single key loaded it: back to the slot.
        K::Codex32Made(made) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::codex32_made(
            made.key,
            made.identifier,
            made.k,
            made.n,
            made.length,
        ))),
        // A Krux code's seed goes to the seed sheet, and its note used as a passphrase to the
        // next seed's fields: both are the wallets area's (`docs/KEF.md` §6).
        K::Seed(opening) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::seed_read(*opening))),
        // The sheet's over a page that takes a seed itself: where a SeedQR read there goes.
        K::CardSeed(words) => Route::To(Msg::Checks(faraday_checks_area::Msg::SeedOpened(words))),
        K::IntakeSeed(seed) => {
            Route::To(Msg::Wallets(faraday_wallets_area::Msg::SpendOpened(seed)))
        }
        K::SlotSeed(slot, seed) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::slot_opened(
            slot, *seed,
        ))),
        K::WalletSeed(wallet, seed) => Route::To(Msg::Wallets(
            faraday_wallets_area::Msg::wallet_opened(wallet, *seed),
        )),
        K::EntryOpened(seed) => {
            Route::To(Msg::Wallets(faraday_wallets_area::Msg::entry_opened(*seed)))
        }
        K::Carry(note) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::carry(note))),
        K::Forget => Route::To(Msg::Wallets(faraday_wallets_area::Msg::forget_carried())),
        K::KruxContents(to, code) => Route::To(Msg::KruxContents(to, code)),
        K::Write(names) => write(names),
        // Back up first on the Secure Boot keys sheet: the backup flow that made these keys
        // resumes where it stands, and opens its page (`main`'s `flow_resume_selected`).
        K::BackUpSecureBoot(owner) => Route::To(Msg::Wallets(
            faraday_wallets_area::Msg::resume_backup(faraday_backup_flow::Kind::SecureBoot, &owner),
        )),
        // The sheet's enrolment hold with no clock set: the sheet is shown again once Set the
        // time is left, and the person holds again (F63's way).
        K::SetTime => Route::Up(Out::Top(Top::SetTimeAndBack)),
        // The Secure Boot keys the backup flow's Make asked for: back to the flow.
        K::SecureBootMade(by, made) => Route::To(Msg::Wallets(
            faraday_wallets_area::Msg::secure_boot_made(by, secure_boot_made(*made)),
        )),
    }
}

/// A public value a page offers as a code: the QR sheet opens over the page with it
/// (`docs/QR.md` §7.1).
pub(crate) fn code(of: faraday_kernel::CodeOf, text: faraday_text::Text) -> Route<Msg, Out> {
    Route::To(Msg::Scan(faraday_scan::Msg::Show(
        faraday_scan::QrShow::public(of, text),
    )))
}

/// A take-away's Write: the visit writes those files, which it holds ticked.
fn write(names: Vec<faraday_text::Text>) -> Route<Msg, Out> {
    visit_msg(faraday_stick_visit::Msg::TakeWrite(names))
}

/// A message to the stick visit, which the files area holds.
fn visit_msg(msg: faraday_stick_visit::Msg) -> Route<Msg, Out> {
    Route::To(Msg::Files(faraday_files_area::Msg::StickVisit(msg)))
}

/// What the wallets area asks of the composite, as the keys area's.
pub(crate) fn wallets_out(out: faraday_wallets_area::Out) -> Route<Msg, Out> {
    use faraday_wallets_area::Out as W;
    match out {
        W::Open(page) => Route::Up(Out::Open(Page::Wallets(page))),
        W::Leave(ending) => Route::Up(Out::Leave(ending)),
        W::AddRandomness => Route::To(Msg::AddRandomness),
        W::SpendGone(ending) => Route::To(Msg::SpendGone(ending)),
        // As Home's lead: Spend opens on the file, and Review comes before its Sign.
        W::PublicKeys => Route::Up(Out::Top(Top::RestoreGpg)),
        W::Vault(file, name, ask) => Route::Up(Out::Top(Top::VaultFile(file, name, ask))),
        W::SignPsbt(id) => Route::To(Msg::SignBrought(id)),
        W::Scan(scan) => Route::To(Msg::AreaAsked(Area::Wallets, Ask::Scan(scan))),
        W::Reveal(gate) => Route::To(Msg::AreaAsked(Area::Wallets, Ask::Reveal(gate))),
        // The key Home's Scan read is in the session: Home, its row marked.
        W::KeyScanOn(wallet) => Route::To(wallet_key_scan(wallet)),
        W::Landed(fp) => Route::To(Msg::Landed(faraday_kernel::session::Landed::Key(fp))),
        W::Sample(sample) => Route::Up(Out::Sample(sample)),
        W::Go(tool) => go(tool),
        // Check an address's Sign a message with this address: Sign a message opens begun there.
        W::SignMessage(at) => Route::To(Msg::Signing(faraday_signing_area::Msg::SignAt(at))),
        W::Secret(secret) => Route::To(Msg::Secrets(faraday_secrets::Msg::Offer(*secret))),
        W::Code(of, text) => code(of, text),
        W::PublicCode(code) => Route::To(Msg::Scan(faraday_scan::Msg::Show(
            faraday_scan::QrShow::of_code(*code),
        ))),
        // The backup flow's Lock and write: its Lock card is the Lock sheet's lists, so no sheet
        // asks first; the lock is Power's, as every lock is (05 R6).
        W::Lock => Route::To(Msg::Power(faraday_power::Msg::Lock { asks_first: false })),
        W::LockAsk => Route::To(Msg::Power(faraday_power::Msg::Lock { asks_first: true })),
        W::PowerOff => Route::To(Msg::Power(faraday_power::Msg::Show(
            faraday_power::Which::Power,
        ))),
        W::Files => Route::Up(Out::Open(Page::FILES)),
        W::Visit => visit(faraday_stick_visit::Origin::Elsewhere),
        W::Write(names) => write(names),
        W::Guide(key) => Route::To(Msg::GuideAt(key)),
        // The wallet card's Set the time: the card is shown again once it is left (F63's way).
        W::SetTime => Route::Up(Out::Top(Top::SetTimeAndBack)),
        W::TypeString(string) => Route::To(Msg::Keys(faraday_keys_area::Msg::TypeString(string))),
        W::AddKey(form) => Route::To(Msg::Keys(form.map_or(
            faraday_keys_area::Msg::AddKeyForTool,
            faraday_keys_area::Msg::AddKeyOn,
        ))),
        W::VaultSeeds(wallet) => Route::Up(Out::Top(Top::VaultSeeds(wallet))),
        // Back to Make a new wallet's Keys by itself once the vault is open, or its Unlock left.
        W::Vaults => Route::Up(Out::Vaults),
        W::Unlock(file, name) => Route::Up(Out::Top(Top::VaultFile(
            file,
            name,
            faraday_kernel::feature::VaultAsk::UnlockAndBack,
        ))),
        // The backup flow's Make of Secure Boot keys: the Secure Boot feature, which the keys
        // area holds, makes them.
        W::MakeSecureBoot { by, owner } => Route::To(Msg::Keys(
            faraday_keys_area::Msg::SecureBoot(faraday_secure_boot::Msg::Make { by, owner }),
        )),
        // The seed sheet's words none of the session's keys is made of: Add a key loads them,
        // behind its own gates.
        W::Entered { words, passphrase } => Route::To(Msg::Keys(faraday_keys_area::Msg::AddKey(
            faraday_add_key::Msg::Entered { words, passphrase },
        ))),
        W::Typed { words, passphrase } => Route::To(Msg::Keys(faraday_keys_area::Msg::AddKey(
            faraday_add_key::Msg::Typed { words, passphrase },
        ))),
        // Spend from a backup's Type the words: Add a key, on its words, begun for the tab.
        W::TypeSeed => Route::To(Msg::Keys(faraday_keys_area::Msg::words_for_spend())),
        // A share a slot's Scan of Make a new wallet read: the share's own form, begun for the slot.
        W::SlotPart(slot, form, part) => Route::To(Msg::Keys(faraday_keys_area::Msg::SlotPart(
            slot, form, part,
        ))),
        // A Krux code a slot's Scan of Make a new wallet read: its sheet, for the slot.
        W::SlotKrux(slot, code) => Route::To(Msg::Keys(faraday_keys_area::Msg::OpenKrux(
            faraday_keys_area::KruxFor::Slot(slot),
            faraday_kernel::KruxFrom::Code(code),
        ))),
        // A part of a key its scanner read: the part's own form, begun for the tab.
        W::SpendPart(form, part) => {
            Route::To(Msg::Keys(faraday_keys_area::Msg::SpendPart(form, part)))
        }
        // Make a new wallet's single key backed up as codex32 shares: the worksheet, which the
        // keys area holds, opens for its slot.
        W::Codex32 => Route::To(Msg::Keys(faraday_keys_area::Msg::Codex32ForWallet)),
        // Restore's open slot: Add a key, which the keys area holds, begins for it.
        W::Slot(slot) => {
            let begun = faraday_add_key::Begin {
                opening: slot.opening,
                wanted: None,
                wants: slot.wants,
                wallet: None,
                back: faraday_add_key::Back::Restore,
                string: None,
            };
            Route::To(Msg::Keys(match slot.file {
                Some(file) => faraday_keys_area::Msg::ForSlotFile(begun, file),
                None => faraday_keys_area::Msg::ForSlot(begun, slot.form),
            }))
        }
    }
}

/// What the signing area asks of the composite: its page and ending go up, and a scan goes to the
/// scan feature.
pub(crate) fn signing_out(out: faraday_signing_area::Out) -> Route<Msg, Out> {
    use faraday_signing_area::Out as S;
    match out {
        S::Open(page) => Route::Up(Out::Open(Page::Signing(page))),
        S::Leave(ending) => Route::Up(Out::Leave(ending)),
        S::Scan(scan) => Route::To(Msg::AreaAsked(Area::Signing, Ask::Scan(scan))),
        // Decode's Open Files: the Files page, where a transaction is brought in.
        S::Files => Route::Up(Out::Open(Page::FILES)),
        S::Visit => visit(faraday_stick_visit::Origin::Elsewhere),
        S::Code(of, text) => code(of, text),
        // Check a signed message's Use a sample: the online composite's strip loads it.
        S::Sample(sample) => Route::Up(Out::Sample(sample)),
        // Decode's Load a wallet: Restore opens, and Back or a wallet loaded returns to Decode.
        S::LoadWallet => Route::Up(Out::Open(Page::Wallets(
            faraday_wallets_area::Page::Restore,
        ))),
        // A take-away's Write: the visit writes those files, which it holds ticked.
        S::Write(names) => write(names),
        // The wallet's page opens as one the Core wallet import took.
        S::Wallet(id) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::open_wallet(id))),
        // Check a signer's Load the seed or Load {fp}: Add a key opens for that key.
        S::LoadKey { fingerprint, seed } => Route::To(Msg::Keys(faraday_keys_area::Msg::LoadFor {
            fingerprint,
            seed,
        })),
        // Spend short of a key: Add a key opens for its wallet, or the wallet's key scanner.
        S::SpendKey {
            wallet,
            form: Some(form),
        } => Route::To(Msg::Keys(faraday_keys_area::Msg::ForSpend {
            wallet,
            form,
            part: None,
        })),
        S::SpendKey { wallet, form: None } => Route::To(wallet_key_scan(wallet)),
        S::Unlock(file, name) => Route::Up(Out::Top(Top::VaultFile(
            file,
            name,
            faraday_kernel::feature::VaultAsk::UnlockAndBack,
        ))),
        S::Vaults => Route::Up(Out::Vaults),
        // Finish's Lock and write: the visit keeps the write, then asks the lock.
        S::LockWrite(names, from) => visit_msg(faraday_stick_visit::Msg::LockWrite { names, from }),
        // Finish's Lock and Power off, each with its sheet.
        S::LockAsk => Route::To(Msg::Power(faraday_power::Msg::Lock { asks_first: true })),
        S::PowerOff => Route::To(Msg::Power(faraday_power::Msg::Show(
            faraday_power::Which::Power,
        ))),
        S::VaultSeeds(wallet) => Route::Up(Out::Top(Top::VaultSeeds(wallet))),
        S::BackUp(wallet) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::finish_backup(
            wallet,
        ))),
        // Spend's register sheet: the keys ticked there are the wallet's key checks.
        S::Ticked {
            wallet,
            from,
            ticks,
        } => Route::To(Msg::Wallets(faraday_wallets_area::Msg::Registered {
            wallet,
            from,
            ticks,
        })),
        // Spend's Review: a key's tick is the wallet's, toggled as its card toggles it.
        S::TickKey { wallet, key } => Route::To(Msg::Wallets(faraday_wallets_area::Msg::TickKey {
            wallet,
            key,
        })),
    }
}

/// A record's page in an open vault leads to what it loaded: a wallet's page or its backup, or
/// Explore or Convert a seed on a key.
fn vault_leads(
    lead: faraday_kernel::feature::VaultLead,
    view: &faraday_kernel::View<'_>,
) -> Effects<Msg, Out> {
    use faraday_kernel::feature::VaultLead as L;
    use faraday_wallets_area::{Msg as W, Page as P};
    match lead {
        L::Wallet(id) => Effects::none().then(Msg::Wallets(W::open_wallet(id))),
        L::BackUp(id) => Effects::none().then(Msg::Wallets(W::back_up(id))),
        L::Explore(fp) => {
            let place = view.session.keys().position_of(fp);
            match place.and_then(|i| u8::try_from(i).ok()) {
                Some(place) => Effects::none()
                    .then(Msg::Wallets(W::explore_key(place)))
                    .then(Msg::Wallets(W::Show(P::Explore))),
                None => Effects::none(),
            }
        }
        L::Convert(fp) => Effects::none().then(Msg::Keys(faraday_keys_area::Msg::OpenOn(
            faraday_kernel::Tool::Convert,
            fp,
        ))),
    }
}

/// The last stick went out. The sheet it raised (`LockFirst`) closes, as `main`'s did; a Lock the
/// person asked for, a mode change's too, is its own question and stays.
fn stick_pulled(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let raised = matches!(
        state.power.sheet(),
        Some(faraday_power::Which::Stick { .. })
    );
    let away = if raised {
        let away = Msg::Power(faraday_power::Msg::Press(faraday_power::Press::Away));
        <Device as Feature>::update(state, away, cx)
    } else {
        Effects::none()
    };
    let unlock = state.files.unlock_at_pull(&cx.view);
    away.out(Out::Pulled(unlock))
}

/// The sheet of a stick that came in while something secret is held: what the lock it waits for
/// costs, with the camera offered where a spend waits for its transaction.
fn stick_waits(state: &State, cx: &Ctx<'_>) -> faraday_power::Which {
    faraday_power::Which::Stick {
        scan: !cx.view.facts.cameras.is_empty() && state.signing.spend_open().is_some(),
    }
}

/// A held file's details offer its menu in Files: the press names the offer by its place.
fn file_offer(
    files: &faraday_files_area::State,
    id: faraday_kernel::FileId,
    n: u8,
    view: &faraday_kernel::View<'_>,
) -> Effects<Msg, Out> {
    let Some(file) = view.session.inbox().iter().find(|f| f.id == id) else {
        return Effects::none();
    };
    match faraday_files_area::menu(files, view, file).get(usize::from(n)) {
        Some((offer, _)) => Effects::none().then(Msg::Offered(*offer)),
        None => Effects::none(),
    }
}

/// A held file's row button: the first offer of its menu, as Files' menu does it.
fn file_do(
    files: &faraday_files_area::State,
    id: faraday_kernel::FileId,
    view: &faraday_kernel::View<'_>,
) -> Effects<Msg, Out> {
    let Some(file) = view.session.inbox().iter().find(|f| f.id == id) else {
        return Effects::none();
    };
    match faraday_files_area::row_button(files, view, file) {
        Some((offer, _)) => Effects::none().then(Msg::Offered(offer)),
        None => Effects::none(),
    }
}

/// A press on the session pane or on an open key's details (`docs/SESSION-PANE.md` §1, §2): a
/// key's row goes up to the frame, which keeps the open row; a wallet's row opens the wallet's
/// page; an offer opens its tool with the key picked.
fn session_pressed(
    press: faraday_present::SessionPress,
    view: &faraday_kernel::View<'_>,
) -> Effects<Msg, Out> {
    use faraday_present::SessionPress as S;
    match press {
        S::Key(id) => Effects::none().out(Out::Row(faraday_kernel::session::Opened::Key(id))),
        S::Wallet(id) => {
            Effects::none().then(Msg::Wallets(faraday_wallets_area::Msg::open_wallet(id)))
        }
        // The tools a key's details open with the key picked: each area picks it, then its page opens.
        S::Use(Tool::Explore, fp) => match view
            .session
            .keys()
            .position_of(fp)
            .and_then(|at| u8::try_from(at).ok())
        {
            Some(place) => Effects::none()
                .then(Msg::Wallets(faraday_wallets_area::Msg::explore_key(place)))
                .then(Msg::Wallets(faraday_wallets_area::Msg::Show(
                    faraday_wallets_area::Page::Explore,
                ))),
            None => Effects::none(),
        },
        S::Use(Tool::SignMessage, fp) => {
            Effects::none().then(Msg::Signing(faraday_signing_area::Msg::SignOfKey(fp)))
        }
        S::Use(Tool::Silent, fp) => Effects::none()
            .then(Msg::Wallets(faraday_wallets_area::Msg::silent_key(fp)))
            .out(Out::Open(Page::Wallets(faraday_wallets_area::Page::Silent))),
        S::Use(Tool::LightningNode, fp) => Effects::none()
            .then(Msg::Tools(faraday_tools_area::Msg::lightning_key(fp)))
            .out(Out::Open(Page::Tools(faraday_tools_area::Page::Lightning))),
        S::Use(tool, fp) => {
            Effects::none().then(Msg::Keys(faraday_keys_area::Msg::OpenOn(tool, fp)))
        }
        S::MultisigWith(fp) => Effects::none().then(Msg::Wallets(
            faraday_wallets_area::Msg::multisig_with_key(fp),
        )),
        S::RestoreWith(fp) => Effects::none().then(Msg::Wallets(
            faraday_wallets_area::Msg::restore_with_key(fp),
        )),
        // Back up this key: the wallets area picks the wallet whose backup keeps its seed.
        S::BackUpKey(id) => {
            Effects::none().then(Msg::Wallets(faraday_wallets_area::Msg::BackUpKey(id)))
        }
        S::FinishBackup(id) => {
            Effects::none().then(Msg::Wallets(faraday_wallets_area::Msg::FinishKey(id)))
        }
        // Show xpub QR and Xpub file: the account key of the wallet the key's offers name.
        S::ShowXpub(fp) | S::XpubFile(fp) => {
            let out = if matches!(press, S::ShowXpub(_)) {
                faraday_public_files::KeyOut::Code
            } else {
                faraday_public_files::KeyOut::File
            };
            match faraday_kernel::session::account_key(view.session.wallets(), fp) {
                Some(wallet) => Effects::none().then(Msg::Wallets(
                    faraday_wallets_area::Msg::account_key(wallet, fp, out),
                )),
                None => Effects::none(),
            }
        }
        // Scan my copy: the camera, asked for a SeedQR to set against the key's words.
        S::ScanCopy(fp) => match view
            .session
            .keys()
            .position(faraday_bip::keys::Fingerprint(fp))
            .and_then(|at| view.session.keys().info(at))
            .filter(|k| k.has_words())
        {
            Some(_) => Effects::none().then(Msg::AreaAsked(
                Area::KeyCopy(fp),
                Ask::Scan(faraday_kernel::ScanFor::CheckCopy),
            )),
            None => Effects::none(),
        },
        // Add to vault: the vault list's own Save of the key, which the vault owner answers.
        S::SaveKey(id) => match view.session.key(id) {
            Some(k) => Effects::none().out(Out::Top(Top::VaultSave(id, k.fingerprint))),
            None => Effects::none(),
        },
        // The slot is worked out now, from the session as it is: a key may have come or gone since
        // the row was drawn.
        S::AddKey(id) => {
            let Some(w) = view.session.wallet(id) else {
                return Effects::none();
            };
            let held = |fp| view.session.keys().find(fp).is_some();
            let msg = match faraday_kernel::session::one_empty_slot(&w.policy, held) {
                Some(slot) => {
                    let begun = faraday_add_key::Begin::for_empty_slot(id, slot);
                    faraday_keys_area::Msg::ForSlot(begun, None)
                }
                None => faraday_keys_area::Msg::AddKeyForTool,
            };
            Effects::none().then(Msg::Keys(msg))
        }
        S::Sign(id) => Effects::none().then(Msg::Offered(faraday_files_area::Offer::Sign(id))),
        S::Backups => Effects::none().out(Out::Open(Page::Wallets(
            faraday_wallets_area::Page::Backups,
        ))),
        S::Files => Effects::none().out(Out::Open(Page::FILES)),
        // These are answered where the state is (`Msg::Session`).
        S::Resume(_) | S::FileDo(_) | S::FileOffer(..) => Effects::none(),
        // A held file's row opens its details, which the frame keeps like a key's.
        S::File(id) => Effects::none().out(Out::Row(faraday_kernel::session::Opened::File(id))),
        // A spend under way is carried on where it was left.
        S::CarryOn => {
            Effects::none().out(Out::Open(Page::Signing(faraday_signing_area::Page::Spend)))
        }
        // A locked vault file's Unlock is the one Files' line of it makes.
        S::UnlockFile(id) => {
            Effects::none().then(Msg::Offered(faraday_files_area::Offer::Unlock(id)))
        }
        // The import put off: its list comes up on Files again.
        S::Import => Effects::none()
            .then(Msg::Files(faraday_files_area::Msg::reopen_import()))
            .out(Out::Open(Page::FILES)),
        // Make a new wallet begins on the key, as Wallets start's Make a wallet from this key.
        S::MakeWallet(fp) => {
            Effects::none().then(Msg::Wallets(faraday_wallets_area::Msg::make_from_key(fp)))
        }
        // Load its Electrum wallet: Wallets adds it, and its card opens.
        S::ElectrumWallet(fp) => {
            Effects::none().then(Msg::Wallets(faraday_wallets_area::Msg::electrum_wallet(fp)))
        }
        // No Explore page is a destination on this build: the keys are listed on Wallets.
        S::AllKeys => Effects::none().out(Out::Open(Page::WALLETS)),
        S::Search(_) => Effects::none(),
    }
}

/// What the checks area asks of the composite: its page and ending go up, a scan goes to the scan
/// feature, and a tool opens the page that holds it.
pub(crate) fn checks_out(out: faraday_checks_area::Out) -> Route<Msg, Out> {
    use faraday_checks_area::Out as C;
    match out {
        C::Open(page) => Route::Up(Out::Open(Page::Checks(page))),
        C::Files => Route::Up(Out::Open(Page::FILES)),
        C::Visit => visit(faraday_stick_visit::Origin::Elsewhere),
        C::Leave(ending) => Route::Up(Out::Leave(ending)),
        C::Scan(scan) => Route::To(Msg::AreaAsked(Area::Checks, Ask::Scan(scan))),
        C::Krux(from) => Route::To(Msg::Keys(faraday_keys_area::Msg::OpenKrux(
            faraday_keys_area::KruxFor::SeedCard,
            from,
        ))),
        C::Go(tool) => go(tool),
        C::AddKey(form) => Route::To(Msg::Keys(faraday_keys_area::Msg::AddKeyOn(form))),
        C::OpenWallet(id) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::open_wallet(id))),
        C::Code(of, text) => code(of, text),
        C::Sample(sample) => Route::Up(Out::Sample(sample)),
        C::TickKey { wallet, key } => Route::To(Msg::Wallets(faraday_wallets_area::Msg::TickKey {
            wallet,
            key,
        })),
        // Check a multisig setup's Result: the keys ticked there are the added wallet's key checks.
        C::Ticked {
            wallet,
            from,
            ticks,
        } => Route::To(Msg::Wallets(faraday_wallets_area::Msg::Registered {
            wallet,
            from,
            ticks,
        })),
    }
}

/// What the tools area asks of the composite: its page, ending and sample go up, a scan or a
/// reveal goes to the scan feature or the device check, a secret out goes to the secrets sheet,
/// Wallets is shown, and a tool of another area opens that area's page.
pub(crate) fn tools_out(out: faraday_tools_area::Out) -> Route<Msg, Out> {
    use faraday_tools_area::Out as T;
    match out {
        T::Open(page) => Route::Up(Out::Open(Page::Tools(page))),
        T::Files => Route::Up(Out::Open(Page::FILES)),
        T::Visit => visit(faraday_stick_visit::Origin::Elsewhere),
        T::Leave(ending) => Route::Up(Out::Leave(ending)),
        T::Scan(scan) => Route::To(Msg::AreaAsked(Area::Tools, Ask::Scan(scan))),
        T::Reveal(gate) => Route::To(Msg::AreaAsked(Area::Tools, Ask::Reveal(gate))),
        T::Sample(sample) => Route::Up(Out::Sample(sample)),
        T::Go(tool) => go(tool),
        T::ShowWallets => Route::Up(Out::Open(Page::WALLETS)),
        T::Secret(secret) => Route::To(Msg::Secrets(faraday_secrets::Msg::Offer(*secret))),
        T::Code(of, text) => code(of, text),
    }
}

/// Where a tool of another area opens (06 §3.3): the page of the area that holds it. A tool that
/// is a step of a flow on a page, not a page, shows nothing yet. The seed checks begin their flow,
/// which opens its page; Explore is told it is shown, so its reading is worked out.
pub(crate) fn go(tool: faraday_kernel::Tool) -> Route<Msg, Out> {
    use faraday_kernel::Tool as T;
    // A tool that is not wired has no tile; a stale press of one opens nothing.
    if !tool.wired() {
        // quiet: a stale press of a tool not wired, which has no tile.
        return Route::Drop;
    }
    let page = match tool {
        T::SeedCheck => return Route::To(Msg::Checks(faraday_checks_area::Msg::begin(false))),
        T::MultisigCheck => return Route::To(Msg::Checks(faraday_checks_area::Msg::begin(true))),
        T::Explore => {
            return Route::To(Msg::Wallets(faraday_wallets_area::Msg::Show(
                faraday_wallets_area::Page::Explore,
            )));
        }
        T::Sign => Page::Signing(faraday_signing_area::Page::Spend),
        T::Decode => Page::Signing(faraday_signing_area::Page::Decode),
        // The message pages are told they are shown: Sign a message begins afresh on its page.
        T::SignMessage => {
            return Route::To(Msg::Signing(faraday_signing_area::Msg::Show(
                faraday_signing_area::Page::Message,
            )));
        }
        T::CheckMessage => {
            return Route::To(Msg::Signing(faraday_signing_area::Msg::Show(
                faraday_signing_area::Page::CheckMessage,
            )));
        }
        // Check a signer is told it is shown: a kept flow reopens, else Files is read for it.
        T::SignerCheck => {
            return Route::To(Msg::Signing(faraday_signing_area::Msg::Show(
                faraday_signing_area::Page::SignerCheck,
            )));
        }
        // The Nonce check is told it is shown: a file kept reappears, else the files to check.
        T::NonceCheck => {
            return Route::To(Msg::Signing(faraday_signing_area::Msg::Show(
                faraday_signing_area::Page::NonceCheck,
            )));
        }
        T::Check => Page::Checks(faraday_checks_area::Page::Check),
        // New key opens through the one place that holds it under the Pull sheet with a stick in.
        T::NewKey => return Route::To(Msg::NewKey),
        T::NewShares => return Route::To(Msg::NewShares),
        T::AddKey => Page::Keys(faraday_keys_area::Page::Entry),
        T::KruxCode => Page::Keys(faraday_keys_area::Page::KefTool),
        T::Bip85 => Page::Keys(faraday_keys_area::Page::Bip85),
        T::Convert => Page::Keys(faraday_keys_area::Page::Convert),
        T::Vanity => Page::Keys(faraday_keys_area::Page::Vanity),
        T::CreateWallet => Page::Wallets(faraday_wallets_area::Page::Create),
        T::RestoreWallet => Page::Wallets(faraday_wallets_area::Page::Restore),
        T::ReadCoreWallet => Page::Wallets(faraday_wallets_area::Page::CoreWallet),
        T::CheckAddress => Page::Wallets(faraday_wallets_area::Page::CheckAddress),
        T::Silent => Page::Wallets(faraday_wallets_area::Page::Silent),
        T::BackUpWallet => Page::Wallets(faraday_wallets_area::Page::Backup),
        T::SpendBackup => Page::Wallets(faraday_wallets_area::Page::SpendBackup),
        T::LightningNode => Page::Tools(faraday_tools_area::Page::Lightning),
        T::Invoice => Page::Tools(faraday_tools_area::Page::Invoice),
        T::CheckTimestamp => Page::Tools(faraday_tools_area::Page::OtsCheck),
        T::Hashes | T::Encodings | T::Descriptor | T::ConvertXpub | T::Units | T::Miniscript => {
            Page::Tools(faraday_tools_area::Page::Tools)
        }
        T::Vaults => return Route::Up(Out::Vaults),
        // Secure Boot keys asks for no vault first: it begins the backup flow, or resumes one,
        // and the flow opens its page (FLOWS "Secure Boot"); Practice refuses it there.
        T::SecureBoot => {
            return Route::To(Msg::Wallets(
                faraday_wallets_area::Msg::back_up_secure_boot(),
            ));
        }
        // Add a key opens on the form the tile names, Scan a SeedQR on its words form with its
        // scan begun, Make codex32 shares on New key's worksheet, Make Seed XOR parts on Convert
        // a seed.
        T::RestoreSlip39
        | T::Codex32
        | T::SeedXor
        | T::SeedQr
        | T::MakeCodex32
        | T::MakeSeedXor => {
            return faraday_keys_area::Msg::for_tool(tool)
                // quiet: a tool the keys area does not hold opens nothing.
                .map_or(Route::Drop, |m| Route::To(Msg::Keys(m)));
        }
        // The Sweep sheet over the page the tile is on, Make a new wallet on the kind the tile
        // names.
        T::Sweep | T::SingleKey | T::Multisig | T::TaprootMultisig | T::Musig2 => {
            return faraday_wallets_area::Msg::for_tool(tool)
                // quiet: a tool the wallets area does not hold opens nothing.
                .map_or(Route::Drop, |m| Route::To(Msg::Wallets(m)));
        }
        // The scan opens as the bar's Scan opens it: on anything the camera reads.
        T::Scan => {
            return Route::To(Msg::AreaAsked(
                Area::Home,
                Ask::Scan(faraday_kernel::ScanFor::Home),
            ));
        }
        // The vault pages are the vault owner's, which is not a child of this composite: the
        // app shows Vaults and the owner opens the tile.
        T::GpgKey => return Route::To(Msg::GpgTile),
        T::Codes | T::Diceware | T::KeepassExport => {
            return Route::Up(Out::Top(faraday_kernel::Top::VaultTool(tool)));
        }
        // The word-list sheet over the page the tile is on, on the list the tile names.
        T::Bip39Words => return word_list(0),
        T::EffLarge => return word_list(1),
        T::EffShort1 => return word_list(2),
        T::EffShort2 => return word_list(3),
    };
    Route::Up(Out::Open(page))
}

/// The word-list sheet opens on list `k` of `faraday_word_list::LISTS`, with no word marked.
fn word_list(k: u8) -> Route<Msg, Out> {
    Route::To(Msg::WordList(faraday_word_list::Msg::Open(k, None)))
}

/// The GPG key tile: a key's flow in progress resumes, else the open vault's GPG keys show, else
/// the flow begins (its steps decide and open the vaults first).
fn gpg_tile(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if state.wallets.gpg_resumable() {
        Effects::none().then(Msg::Wallets(faraday_wallets_area::Msg::back_up_gpg()))
    } else if cx.view.vaults.open().ids().next().is_some() {
        Effects::none().out(Out::Top(faraday_kernel::Top::VaultTool(
            faraday_kernel::Tool::GpgKey,
        )))
    } else {
        // No vault and no flow waiting: Make a key or Restore from a paperkey is asked first.
        state.gpg_ask = true;
        Effects::none()
    }
}

/// What the files area's outs are taken as while the backup flow is (`held`) or is not shown: a
/// stick arriving while the backup flow is on screen is taken by the flow, so the visit's Show
/// and LockFirst are dropped and the person stays on it (`main`'s `flow_stick_arrived`); every
/// other out is `files_out`'s.
fn files_outs(held: bool) -> fn(faraday_files_area::Out) -> Route<Msg, Out> {
    if held { files_out_held } else { files_out }
}

fn files_out_held(out: faraday_files_area::Out) -> Route<Msg, Out> {
    use faraday_files_area::Out as F;
    match out {
        // quiet: the backup flow on screen takes the stick that arrived, so the visit is not shown.
        F::Show | F::LockFirst => Route::Drop,
        other => files_out(other),
    }
}

/// What the files area asks of the composite: a scan goes to the scan feature and a reveal to the
/// device check.
pub(crate) fn files_out(out: faraday_files_area::Out) -> Route<Msg, Out> {
    use faraday_files_area::Out as F;
    match out {
        // What Home's Scan filed or loaded: Home, its row marked.
        F::Landed(what) => Route::To(Msg::Landed(what)),
        F::PublicKeyFiled(file) => {
            Route::To(Msg::Wallets(faraday_wallets_area::Msg::restore_gpg(file)))
        }
        F::ScanRefused(by, why) => Route::To(Msg::ScanRefused(by, why)),
        // The keys ticked on a wallet's confirmation sheet are the wallet's key checks.
        F::Ticked {
            wallet,
            from,
            ticks,
        } => Route::To(Msg::Wallets(faraday_wallets_area::Msg::Registered {
            wallet,
            from,
            ticks,
        })),
        // A file's offer opens the feature that takes the file; an offer of a feature not built
        // here is drawn neither in a file's menu nor on the Found panel (`Offer::routed`), so none
        // is dropped by this arm but a stale one.
        F::Open(offer) => Route::To(Msg::Offered(offer)),
        // The stick visit's outs: a stick that came in shows the Files page, the parent keeping
        // the flow it came in during; one that came in while a lock would lose something shows
        // the Lock sheet (`main`'s `lock_sheet_replaces_devices`, through Power's own message, so
        // the sheet under it ends its ask); the visit's Lock asks the lock as any other Lock does.
        // A wallet made of a seed or an account key is the one Wallets has open, as `main` set it;
        // Files stays shown.
        F::WalletMade(id) => Route::To(Msg::Wallets(faraday_wallets_area::Msg::open_wallet(id))),
        F::KeyLoaded => Route::Up(Out::Open(Page::Wallets(
            faraday_wallets_area::Page::Wallets,
        ))),
        F::Show => Route::Up(Out::Visit),
        F::Asked => Route::Up(Out::VisitAsked),
        F::KeyCame(came) => Route::To(Msg::Keys(faraday_keys_area::Msg::Brought(came.map(
            |fingerprint| faraday_add_key::Added {
                fingerprint,
                key: None,
            },
        )))),
        // The boot import's Later leaves Files for Home, the list kept.
        F::Home => Route::Up(Out::Open(Page::Home)),
        F::LockFirst => Route::To(Msg::StickWaits),
        F::Lock => Route::To(Msg::Power(faraday_power::Msg::Lock { asks_first: true })),
        // The end card after a spend's Lock and write, as Finish's own.
        F::Files => Route::Up(Out::Open(Page::FILES)),
        F::PowerOff => Route::To(Msg::Power(faraday_power::Msg::Show(
            faraday_power::Which::Power,
        ))),
        // Import and sign: Spend opens on the file as on any other, and keeps the stick it came
        // from for its Lock and write.
        F::SignFrom(id, stick) => Route::To(Msg::SignFrom(id, stick)),
        // The visit's Write with the settings row ticked: the settings owner holds the text, so
        // the ask goes up to the runtime, whose root answers as `Msg::SettingsText`.
        F::SettingsText => Route::Up(Out::Top(Top::SettingsText)),
        F::SettingsWritten => Route::Up(Out::Top(Top::SettingsWritten)),
        // The last stick went: the Lock sheet it raised closes, and the parent goes back to the
        // flow the visit began on. `main` also unlocked a vault sealed for the visit; no fact
        // tells which vault file is open (the Open line of the manifest).
        F::Pulled => Route::To(Msg::StickPulled),
        F::Resume => Route::To(Msg::Resume),
        F::PullGivenUp => Route::To(Msg::PullGivenUp),
        // The vault owner is a top state of the app, not a child of this composite: the ask goes
        // up with the Files area's ticket, and its answer comes back as `Top::UnlockAnswered`.
        F::Unlock(ticket, file, unlock) => Route::Up(Out::Top(Top::UnlockAsked(
            ticket,
            file,
            unlock.vault,
            unlock.passphrase,
        ))),
        F::UnlockStop(ticket) => Route::Up(Out::Top(Top::UnlockStopped(ticket))),
        // A file deleted from a stick, or a stick emptied, is told to the backup flow: a slot
        // that wrote it is no longer written, and a backup at Done goes back to its Write.
        F::Deleted {
            stick,
            label,
            serial,
            name,
        } => Route::To(backup_flow(faraday_backup_flow::Own::Deleted {
            stick,
            label,
            serial,
            name,
        })),
        F::Emptied {
            stick,
            label,
            serial,
        } => Route::To(backup_flow(faraday_backup_flow::Own::Emptied {
            stick,
            label,
            serial,
        })),
    }
}

/// A page's button asks for a visit of the stick: the visit's own refusals decide, and Files
/// opens on it ([`Out::VisitAsked`]).
fn visit(origin: faraday_stick_visit::Origin) -> Route<Msg, Out> {
    Route::To(Msg::Files(faraday_files_area::Msg::StickVisit(
        faraday_stick_visit::Msg::Visit(origin),
    )))
}

/// The backup flow's own message, through the wallets area that holds it.
fn backup_flow(own: faraday_backup_flow::Own) -> Msg {
    Msg::Wallets(faraday_wallets_area::Msg::BackupFlow(
        faraday_kernel::FlowMsg::Own(own),
    ))
}

/// The page and the message that give a file's offer to its feature, for the offers a feature
/// built here takes (`Offer::routed`). Decode and Check a signer open their page and are given the file; Check an address and Read a wallet file open their page and choose the file on
/// it; Load the wallet opens Restore on the file's description. `None` for an offer no feature
/// takes yet.
pub(crate) fn offer_route(offer: faraday_files_area::Offer) -> Option<(Option<Page>, Msg)> {
    use faraday_files_area::Offer as O;
    match offer {
        O::Sign(id) => Some((
            Some(Page::Signing(faraday_signing_area::Page::Spend)),
            Msg::Signing(faraday_signing_area::Msg::spend_file(id)),
        )),
        O::AddSignatures(id) => Some((
            Some(Page::Signing(faraday_signing_area::Page::Spend)),
            Msg::Signing(faraday_signing_area::Msg::spend_collect(id)),
        )),
        O::Decode(id) => Some((
            Some(Page::Signing(faraday_signing_area::Page::Decode)),
            Msg::Signing(faraday_signing_area::Msg::decode_file(id)),
        )),
        O::CheckSigner(id) => Some((
            Some(Page::Signing(faraday_signing_area::Page::SignerCheck)),
            Msg::Signing(faraday_signing_area::Msg::signer_file(id)),
        )),
        // A signed message's file is checked, a text file's words signed: each opens its page.
        O::CheckMessage(id) => Some((
            Some(Page::Signing(faraday_signing_area::Page::CheckMessage)),
            Msg::Signing(faraday_signing_area::Msg::check_message_file(id)),
        )),
        O::SignMessage(id) => Some((
            Some(Page::Signing(faraday_signing_area::Page::Message)),
            Msg::Signing(faraday_signing_area::Msg::sign_message_file(id)),
        )),
        O::SpendFromBackup(id) => Some((
            Some(Page::Wallets(faraday_wallets_area::Page::SpendBackup)),
            Msg::Wallets(faraday_wallets_area::Msg::SpendFile(id)),
        )),
        O::SpendFromWords(id) => Some((
            Some(Page::Wallets(faraday_wallets_area::Page::SpendBackup)),
            Msg::Wallets(faraday_wallets_area::Msg::SpendWords(id)),
        )),
        O::CheckAddress(id) => Some((
            Some(Page::Wallets(faraday_wallets_area::Page::CheckAddress)),
            Msg::Wallets(faraday_wallets_area::Msg::check_address_file(id)),
        )),
        O::ReadWallet(id) => Some((
            Some(Page::Wallets(faraday_wallets_area::Page::CoreWallet)),
            Msg::Wallets(faraday_wallets_area::Msg::read_wallet_file(id)),
        )),
        // Load the wallet: Restore begins again on the description the file holds.
        O::LoadWallet(id) => Some((
            Some(Page::Wallets(faraday_wallets_area::Page::Restore)),
            Msg::Wallets(faraday_wallets_area::Msg::restore_file(id)),
        )),
        // Check this setup: Check a multisig setup begins on the file, which is a message of
        // its own for it takes two.
        O::CheckSetup(id) => Some((None, Msg::CheckSetup(id))),
        // An open vault's Lock is the app's Lock, which asks first on its Lock sheet and seals
        // every open vault, as the vault card's Lock does.
        O::Lock(_) => Some((
            None,
            Msg::Power(faraday_power::Msg::Lock { asks_first: true }),
        )),
        // Use the key: Make a new wallet opens, or the one under way, where the key file is a
        // cosigner's key to add (`main`'s `use_key`); it is not given the file.
        O::UseKey(_) => Some((None, Msg::UseKeyFile)),
        // A Krux code's file opens its sheet, which asks the passphrase; its seed goes to the
        // seed sheet (`main`'s `kef_file`).
        O::OpenCode(id) => Some((
            None,
            Msg::Keys(faraday_keys_area::Msg::OpenKrux(
                faraday_keys_area::KruxFor::SeedSheet,
                faraday_kernel::KruxFrom::File(id),
            )),
        )),
        // Back up: the loaded wallet the file describes, which the session says at the press.
        O::BackUp(id) => Some((None, Msg::BackUpFile(id))),
        // Show as QR: the code sheet comes up over Files on the file.
        O::ShowQr(id) => Some((None, Msg::Scan(faraday_scan::Msg::File(id)))),
        // Check a backup: My seed makes my wallet opens itself on the file once it is read.
        O::CheckBackup(id) => Some((None, Msg::Checks(faraday_checks_area::Msg::backup_file(id)))),
        O::LoadKey(id) => Some((None, Msg::LoadKeyFile(id))),
        // Restore: its page stands on Seeds, and Add a key takes the file for the open slot.
        O::Restore(id) => Some((
            Some(Page::Wallets(faraday_wallets_area::Page::Restore)),
            Msg::Wallets(faraday_wallets_area::Msg::restore_seed_file(id)),
        )),
        O::RestoreGpg(id) => Some((
            None,
            Msg::Wallets(faraday_wallets_area::Msg::restore_gpg(id)),
        )),
        O::RestoreShares => Some((None, Msg::RestoreShares)),
        // The Found panel's Make wallet of a seed or an account key: its sheet comes up over Files.
        O::MakeWallet(id, of) => Some((
            None,
            Msg::Files(faraday_files_area::Msg::MakeWallet(id, of)),
        )),
        O::MakeWatchOnly(id) => {
            Some((None, Msg::Files(faraday_files_area::Msg::MakeWatchOnly(id))))
        }
        // A vault file's lines, and Add to vault, go to the vault owner, a top state of the app
        // (`vault_ask`).
        O::AddToVault(_) | O::Unlock(_) | O::ViewContents(_) | O::LoadWithKeys(..) => None,
    }
}

/// The vault owner's ask that a vault file's line of Files makes, and the file it is for: the
/// vault owner is a top state of the app, not a child of this composite, so these lines go up
/// (`vault_top`). `None` for any other offer. One arm for each ask.
pub(crate) fn vault_ask(
    offer: faraday_files_area::Offer,
) -> Option<(faraday_kernel::FileId, faraday_kernel::feature::VaultAsk)> {
    use faraday_files_area::Offer as O;
    use faraday_kernel::feature::VaultAsk;
    match offer {
        O::Unlock(id) => Some((id, VaultAsk::Unlock)),
        O::ViewContents(id) => Some((id, VaultAsk::ViewContents)),
        O::LoadWithKeys(id, _) => Some((id, VaultAsk::LoadWithKeys)),
        O::AddToVault(id) => Some((id, VaultAsk::Add)),
        _ => None,
    }
}

/// The Secure Boot feature's keys as the backup flow takes them: the record, the GUID, the name
/// and the enrolment files moved across whole, or why none were made.
fn secure_boot_made(
    made: Result<faraday_secure_boot::Built, faraday_secure_boot::MakeRefusal>,
) -> Result<faraday_backup_flow::MadeKeys, faraday_backup_flow::KeysNotMade> {
    use faraday_backup_flow::KeysNotMade as Not;
    use faraday_secure_boot::MakeRefusal as R;
    match made {
        Ok(b) => Ok(faraday_backup_flow::MadeKeys {
            record: b.record,
            subject: b.subject,
            name: b.name,
            public: b.outbox,
        }),
        Err(R::TimeAsked) => Err(Not::TimeAsked),
        Err(R::Clock) => Err(Not::Clock),
        Err(R::NoRandomness) => Err(Not::NoRandomness),
        Err(R::PullFirst) => Err(Not::PullFirst),
        Err(R::Stopped) => Err(Not::Stopped),
        Err(R::Failed(_)) => Err(Not::Failed),
    }
}

/// A vault file's line as the ask that goes up to the vault owner (`Top::VaultFile`), with the
/// name Files shows the file under. `None` for any other offer, and for a file no longer in Files.
fn vault_top(offer: faraday_files_area::Offer, view: &faraday_kernel::View<'_>) -> Option<Top> {
    let (file, ask) = vault_ask(offer)?;
    let session = view.session;
    let held = session
        .inbox()
        .iter()
        .chain(session.outbox())
        .find(|f| f.id == file)?;
    Some(Top::VaultFile(file, held.name.clone(), ask))
}

/// The scan ended with no code: the area that asked is told, once; only the wallets area keeps a
/// sheet that waits for its scanner (Sweep).
pub(crate) fn scan_closed(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match state.waiting.scanned() {
        Some(Area::Wallets) => Device::update(
            state,
            Msg::Wallets(faraday_wallets_area::Msg::ScanClosed),
            cx,
        ),
        _ => Effects::none(),
    }
}

/// What the scan feature asks of the composite: the camera goes up, and what it read goes to the
/// area that asked.
pub(crate) fn scan_out(out: faraday_scan::Out) -> Route<Msg, Out> {
    match out {
        faraday_scan::Out::Camera(on) => Route::To(Msg::Camera(crate::CameraChild::Scan, on)),
        faraday_scan::Out::Read(kind, text) => Route::To(Msg::Read(kind, text)),
        faraday_scan::Out::TypeWords => Route::To(Msg::TypeWords),
        faraday_scan::Out::OwnCode => Route::To(Msg::OwnCode),
        faraday_scan::Out::Code(kind, code) => Route::To(Msg::ReadCode(kind, code)),
        faraday_scan::Out::Closed => Route::To(Msg::ScanClosed),
        faraday_scan::Out::Way(ticket, gone) => Route::To(Msg::ScanWay(ticket, gone)),
        faraday_scan::Out::Card(ticket, whole) => Route::To(Msg::CardFor(ticket, whole)),
        faraday_scan::Out::Late => Route::To(Msg::CameraLate),
        faraday_scan::Out::Hide => Route::Up(Out::Top(faraday_kernel::Top::Hide)),
        // quiet: no press: the device asks no Transfer scan, which alone reads files whole.
        faraday_scan::Out::Received(_) => Route::Drop,
    }
}

/// A passphrase a Krux code's note carried waits for the next seed read: a scan that reads
/// something else (a codex32 string, a public code) forgets it, and a seed or another Krux code
/// leaves it for the seed's sheet (`main` e867840c5).
pub(crate) fn forget_carried(
    state: &mut State,
    kind: faraday_scan::Kind,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    use faraday_scan::Kind as K;
    if matches!(kind, K::SeedWords | K::SeedQr | K::CompactSeedQr | K::Kef) {
        return Effects::none();
    }
    <Device as Feature>::update(
        state,
        Msg::Wallets(faraday_wallets_area::Msg::forget_carried()),
        cx,
    )
}
