use faraday_kernel::{
    Carried, Ctx, Effects, Feature, FlowMsg, Gate, Message, Notice, Public, Route, ScanFor, Tool,
    View, route,
};
use faraday_port::event::Key;
use faraday_text::secret::SecretText;

use crate::state::built;
use crate::{Ask, Asker, Msg, Out, Page, State, Wallets};

/// Why a message is refused before `update` sees it: the child's own refusal.
#[derive(Public)]
pub enum Refusal {
    /// The Wallets feature's refusal.
    Wallets(<faraday_wallets::Wallets as Feature>::Refusal),
    /// Boxed: this refusal is far larger than the others.
    Create(Box<<faraday_create::MakeWallet as Feature>::Refusal>),
    /// The Restore feature's refusal.
    Restore(<faraday_restore::Restore as Feature>::Refusal),
    /// The seeds feature's refusal.
    Seeds(<faraday_seeds::Seeds as Feature>::Refusal),
    /// The public files feature's refusal.
    PublicFiles(<faraday_public_files::PublicFiles as Feature>::Refusal),
    /// The core import feature's refusal.
    CoreImport(<faraday_core_import::CoreImport as Feature>::Refusal),
    /// Explore's refusal.
    Addresses(<faraday_addresses::Addresses as Feature>::Refusal),
    /// Check an address's refusal.
    Check(<faraday_addresses::Check as Feature>::Refusal),
    /// The silent payments feature's refusal.
    Silent(<faraday_silent::Silent as Feature>::Refusal),
    /// The backup feature's refusal.
    Backup(<faraday_backup::BackUp as Feature>::Refusal),
    /// The backup flow feature's refusal.
    BackupFlow(<faraday_backup_flow::BackupFlow as Feature>::Refusal),
    /// The backups list feature's refusal.
    BackupsList(<faraday_backups_list::BackupsList as Feature>::Refusal),
    /// The spend backup feature's refusal.
    SpendBackup(<faraday_spend_backup::SpendBackup as Feature>::Refusal),
    /// The chart's note was not written into the open vaults.
    PlanNotSaved(faraday_kernel::vaults::PlanRefusal),
}

/// What the area says of a change that went through.
#[derive(Public)]
pub enum Told {
    /// I moved every coin's date was kept in the open vaults (`docs/BACKUP-FLOW.md` §18.4).
    CoinsMoved,
}

/// What a child that is built does; a child that is not built does nothing.
fn when<M: Message, O: Message>(built: bool, fx: impl FnOnce() -> Effects<M, O>) -> Effects<M, O> {
    if built { fx() } else { Effects::none() }
}

impl Feature for Wallets {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        let (state, starts) = State::start(carried, cx);
        let effects = starts
            .flow
            .lift(Msg::BackupFlow, backup_flow_out)
            .and(starts.create.lift(Msg::Create, create_out))
            .and(starts.restore.lift(Msg::Restore, restore_out))
            .and(starts.spend_backup.lift(Msg::SpendBackup, spend_backup_out));
        (state, effects)
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Wallets(m) => when(built::WALLETS, || {
                route::<faraday_wallets::Wallets>(&mut state.wallets, m, cx)
                    .lift(Msg::Wallets, wallets_out)
            }),
            Msg::Create(m) => when(built::CREATE, || {
                route::<faraday_create::MakeWallet>(&mut state.create, m, cx)
                    .lift(Msg::Create, create_out)
            }),
            Msg::Restore(m) => when(built::RESTORE, || {
                route::<faraday_restore::Restore>(&mut state.restore, m, cx)
                    .lift(Msg::Restore, restore_out)
            }),
            Msg::Seeds(m) => when(built::SEEDS, || {
                route::<faraday_seeds::Seeds>(&mut state.seeds, m, cx).lift(Msg::Seeds, seeds_out)
            }),
            Msg::PublicFiles(m) => {
                let m = as_planned(state, m, cx);
                route::<faraday_public_files::PublicFiles>(&mut state.public_files, m, cx)
                    .lift(Msg::PublicFiles, public_files_out)
            }
            Msg::CoreImport(m) => when(built::CORE_IMPORT, || {
                route::<faraday_core_import::CoreImport>(&mut state.core_import, m, cx)
                    .lift(Msg::CoreImport, core_import_out)
            }),
            Msg::Addresses(m) => when(built::EXPLORE, || {
                route::<faraday_addresses::Addresses>(&mut state.addresses, m, cx)
                    .lift(Msg::Addresses, addresses_out)
            }),
            Msg::Check(m) => when(built::CHECK_ADDRESS, || {
                route::<faraday_addresses::Check>(&mut state.check, m, cx)
                    .lift(Msg::Check, addresses_out)
            }),
            Msg::Silent(m) => when(built::SILENT, || {
                route::<faraday_silent::Silent>(&mut state.silent, m, cx)
                    .lift(Msg::Silent, silent_out)
            }),
            Msg::Backup(m) => when(built::BACKUP, || {
                route::<faraday_backup::BackUp>(&mut state.backup, m, cx)
                    .lift(Msg::Backup, backup_out)
            }),
            Msg::BackupFlow(m) => when(built::BACKUP_FLOW, || {
                route::<faraday_backup_flow::BackupFlow>(&mut state.backup_flow, m, cx)
                    .lift(Msg::BackupFlow, backup_flow_out)
            }),
            Msg::BackupsList(m) => when(built::BACKUPS_LIST, || {
                route::<faraday_backups_list::BackupsList>(&mut state.backups_list, m, cx)
                    .lift(Msg::BackupsList, backups_list_out)
            }),
            Msg::SpendBackup(m) => when(built::SPEND_BACKUP, || {
                route::<faraday_spend_backup::SpendBackup>(&mut state.spend_backup, m, cx)
                    .lift(Msg::SpendBackup, spend_backup_out)
            }),
            Msg::Registered {
                wallet,
                from,
                ticks,
            } => {
                let ticked = faraday_wallets::Msg::Ticked {
                    wallet,
                    from,
                    ticks,
                };
                registered(state, wallet, ticked, cx)
            }
            Msg::TickKey { wallet, key } => Effects::none().then(Msg::Wallets(
                faraday_wallets::Msg::Press(faraday_wallets::Press::Tick { wallet, key }),
            )),
            Msg::Notes(wallet, change) => notes(state, wallet, change, cx),
            // A note no vault kept is said, a vault that refused it as well: the chart offers a
            // holder's name only with a vault open, so it is not dropped quietly.
            Msg::Noted(_, Err(why)) => Effects::none().note(Refusal::PlanNotSaved(why)),
            // The coins' date kept: said, as a check's is not.
            Msg::Noted(true, Ok(())) => Effects::none().note(Told::CoinsMoved),
            Msg::Noted(false, Ok(())) => Effects::none(),
            Msg::CreateFrom(id) if built::CREATE => Effects::none()
                .then(Msg::Create(faraday_kernel::FlowMsg::Own(
                    faraday_create::Own::From(id),
                )))
                .out(Out::Open(Page::Create)),
            Msg::CreateFrom(_) => Effects::none(),
            Msg::CreateOn(kind) if built::CREATE => Effects::none()
                .then(Msg::Create(faraday_kernel::FlowMsg::Own(
                    faraday_create::Own::OpenOn(kind),
                )))
                .out(Out::Open(Page::Create)),
            Msg::CreateOn(_) => Effects::none(),
            Msg::SpendFrom(from) if built::SPEND_BACKUP => {
                route::<faraday_spend_backup::SpendBackup>(
                    &mut state.spend_backup,
                    faraday_kernel::FlowMsg::Own(faraday_spend_backup::Own::SpendFrom(from)),
                    cx,
                )
                .lift(Msg::SpendBackup, spend_backup_out)
                .out(Out::Open(Page::SpendBackup))
            }
            Msg::SpendFrom(_) => Effects::none(),
            // The seed goes to the seeds sheet as read: its words never reach the flow.
            Msg::SpendSeed(code) => {
                let _ = state.asked.scanned();
                let described = spend_described(state, cx);
                let m = faraday_seeds::Msg::SpendSeed(described, code);
                Self::update(state, Msg::Seeds(m), cx)
            }
            Msg::SpendOpened(opening) => {
                let _ = state.asked.scanned();
                let m = faraday_seeds::Msg::SpendOpened(spend_described(state, cx), *opening);
                Self::update(state, Msg::Seeds(m), cx)
            }
            Msg::SpendPart(code) => {
                let _ = state.asked.scanned();
                spend_part(state, code.expose(), cx)
            }
            Msg::SpendFile(file) => {
                let own = faraday_spend_backup::Own::TakeFile(file);
                Self::update(state, Msg::SpendBackup(FlowMsg::Own(own)), cx)
            }
            // The seeds feature reads the file: its words never reach the flow.
            Msg::SpendWords(file) => {
                use faraday_spend_backup::Own as O;
                let free = spend_takes_a_key(state, cx);
                let own = |own| Msg::SpendBackup(FlowMsg::Own(own));
                let fx = Self::update(state, own(O::TakeWords), cx);
                let next = if free {
                    Msg::Seeds(faraday_seeds::Msg::SpendWords(file))
                } else {
                    own(O::KeysWait)
                };
                fx.and(Self::update(state, next, cx))
            }
            Msg::SpendCode(psbt, code) => {
                let _ = state.asked.scanned();
                let own = faraday_spend_backup::Own::Scanned { psbt, code };
                Self::update(state, Msg::SpendBackup(FlowMsg::Own(own)), cx)
            }
            Msg::SpendCame(seed) => {
                let own = faraday_spend_backup::Own::Came {
                    seed,
                    scanned: false,
                };
                Self::update(state, Msg::SpendBackup(FlowMsg::Own(own)), cx)
                    .out(Out::Open(Page::SpendBackup))
            }
            Msg::StringKept => {
                let own = faraday_backup_flow::Own::StringKept;
                Self::update(state, Msg::BackupFlow(FlowMsg::Own(own)), cx)
                    .out(Out::Open(Page::BackupFlow))
            }
            Msg::SpendAsks(ask) => spend_asks(state, ask, cx),
            Msg::TypeWords => match state.asked.scanned() {
                Some(Asker::SpendBackup) => {
                    let own = faraday_spend_backup::Own::TypeWords;
                    Self::update(state, Msg::SpendBackup(FlowMsg::Own(own)), cx)
                }
                Some(_) | None => Effects::none(),
            },
            Msg::OwnCode => match state.asked.scanned() {
                Some(Asker::Backup) => when(built::BACKUP, || {
                    route::<faraday_backup::BackUp>(
                        &mut state.backup,
                        FlowMsg::Own(faraday_backup::Own::Kef(faraday_backup::KefMsg::OwnCode)),
                        cx,
                    )
                    .lift(Msg::Backup, backup_out)
                }),
                Some(_) | None => Effects::none(),
            },
            Msg::SlotTook(fp) if built::RESTORE => route::<faraday_restore::Restore>(
                &mut state.restore,
                faraday_kernel::FlowMsg::Own(faraday_restore::Own::Took(fp)),
                cx,
            )
            .lift(Msg::Restore, restore_out)
            .out(Out::Open(Page::Restore)),
            Msg::SlotTook(_) => Effects::none(),
            Msg::Codex32Made(made) => when(built::CREATE, || {
                route::<faraday_create::MakeWallet>(
                    &mut state.create,
                    faraday_kernel::FlowMsg::Own(faraday_create::Own::Codex32Made(made)),
                    cx,
                )
                .lift(Msg::Create, create_out)
            }),
            Msg::BackedUp => when(built::CREATE, || {
                route::<faraday_create::MakeWallet>(
                    &mut state.create,
                    faraday_kernel::FlowMsg::Own(faraday_create::Own::BackedUp),
                    cx,
                )
                .lift(Msg::Create, create_kept)
            }),
            Msg::SlotTyped(fp) => when(built::CREATE, || {
                route::<faraday_create::MakeWallet>(
                    &mut state.create,
                    faraday_kernel::FlowMsg::Own(faraday_create::Own::Codex32Typed(fp)),
                    cx,
                )
                .lift(Msg::Create, create_out)
                .out(Out::Open(Page::Create))
            }),
            Msg::SlotKey(slot, fp) => when(built::CREATE, || {
                let own = faraday_create::Own::SlotKey(slot, fp);
                Self::update(state, Msg::Create(FlowMsg::Own(own)), cx).out(Out::Open(Page::Create))
            }),
            Msg::PublicWent { wallet, name, file } => {
                let session = cx.view.session;
                let (Some(w), Some(sha)) = (session.wallet(wallet), session.file_sha(file)) else {
                    return Effects::none();
                };
                let made = faraday_backup_flow::Own::PublicMade {
                    checksum: faraday_text::Text::of(w.policy.checksum()),
                    name,
                    sha,
                };
                Self::update(state, Msg::BackupFlow(FlowMsg::Own(made)), cx)
            }
            Msg::BackUpBegun {
                wallet,
                checksum,
                same,
            } => {
                let begun = faraday_backup_flow::Own::BackUpBegun {
                    wallet,
                    checksum,
                    same,
                };
                let flow = Msg::BackupFlow(faraday_kernel::FlowMsg::Own(begun));
                let told = when(built::CREATE, || {
                    let begun = faraday_create::Own::BackUpBegun(wallet);
                    Self::update(state, Msg::Create(faraday_kernel::FlowMsg::Own(begun)), cx)
                });
                told.and(Self::update(state, flow, cx))
            }
            Msg::EntrySeed(code) => {
                let m = faraday_seeds::Msg::Code(faraday_seeds::Scanned::AddKey, code);
                Self::update(state, Msg::Seeds(m), cx)
            }
            Msg::SlotSeed(code) => match state.asked.slot_scanned() {
                Some(slot) => {
                    let m = faraday_seeds::Msg::Code(faraday_seeds::Scanned::Slot(slot), code);
                    Self::update(state, Msg::Seeds(m), cx)
                }
                None => Effects::none(),
            },
            Msg::SlotKrux(code) => match state.asked.slot_scanned() {
                Some(slot) => Effects::none().out(Out::SlotKrux(slot, code)),
                None => Effects::none(),
            },
            Msg::SlotPart(form, part) => match state.asked.slot_scanned() {
                Some(slot) => Effects::none().out(Out::SlotPart(slot, form, part)),
                None => Effects::none(),
            },
            Msg::Checked(key) => state.checked(key, cx),
            Msg::BackUpKey(key) => {
                match crate::flows::wallet_for_key(key, &cx.view) {
                    Some((wallet, key)) => Effects::none().then(Msg::Backup(FlowMsg::Own(
                        faraday_backup::Own::BeginKey { wallet, key },
                    ))),
                    // quiet: the key or its wallets left since the details were drawn.
                    None => Effects::none(),
                }
            }
            Msg::FinishKey(key) => {
                let fp = cx.view.session.key(key).map(|k| k.fingerprint);
                if let Some(fp) = fp.filter(|&f| state.backup_flow.inner().shows_held(f)) {
                    Effects::none().then(Msg::BackupFlow(FlowMsg::Own(
                        faraday_backup_flow::Own::ResumeHeld(fp),
                    )))
                } else if crate::flows::wallet_for_key(key, &cx.view).is_some() {
                    Effects::none().then(Msg::BackUpKey(key))
                } else {
                    Effects::none().out(Out::Open(Page::WalletsStart))
                }
            }
            Msg::Released => Effects::none(),
            Msg::Press(press) => Self::update(state, Msg::from(press), cx),
            Msg::Key(page, key) => typed(state, page, key, cx),
            Msg::Asked(Ask::Reveal(who, gate)) => {
                state.asked.ask_reveal(who, gate);
                Effects::none().out(Out::Reveal(gate))
            }
            Msg::Asked(Ask::Scan(who, scan)) => {
                state.asked.ask_scan(who, scan);
                Effects::none().out(Out::Scan(scan))
            }
            // The Devices sheet went away without an answer (Cancel, Back, the Lock sheet).
            Msg::Dropped => {
                state.asked.dropped();
                Effects::none()
            }
            // An answer nobody waits for (a lock or a page left came between, or it is another
            // ask's gate) is dropped.
            Msg::Cleared(gate) => match state.asked.cleared(gate) {
                Some(who) => cleared(state, who, gate, cx),
                None => Effects::none(),
            },
            Msg::Scanned(text) => match state.asked.scanned_for() {
                Some((who, scan)) => scanned(state, who, scan, text, cx),
                None => Effects::none(),
            },
            Msg::BackupPlace(wallet, at) => {
                when(built::BACKUP, || crate::backups::place(state, wallet, at))
            }
            // A binary code: the Sweep sheet's scan takes one (a PSBT), and Back up's Scan my
            // copy (a Compact SeedQR's entropy), and a restore's Scan the paperkey (its raw form);
            // any other child's scan takes text, so its ask is
            // done with and the code dropped.
            Msg::ScannedCode(code) => match state.asked.scanned() {
                Some(Asker::Backup) => when(built::BACKUP, || {
                    route::<faraday_backup::BackUp>(
                        &mut state.backup,
                        FlowMsg::Own(faraday_backup::Own::CodeScanned(code)),
                        cx,
                    )
                    .lift(Msg::Backup, backup_out)
                }),
                Some(Asker::Seeds) => when(built::SEEDS, || {
                    route::<faraday_seeds::Seeds>(
                        &mut state.seeds,
                        faraday_seeds::Msg::Code(faraday_seeds::Scanned::Sweep, code),
                        cx,
                    )
                    .lift(Msg::Seeds, seeds_out)
                }),
                Some(Asker::BackupFlow) => when(built::BACKUP_FLOW, || {
                    route::<faraday_backup_flow::BackupFlow>(
                        &mut state.backup_flow,
                        FlowMsg::Own(faraday_backup_flow::Own::PaperkeyScanned(code)),
                        cx,
                    )
                    .lift(Msg::BackupFlow, backup_flow_out)
                }),
                Some(_) | None => Effects::none(),
            },
            // The scan ended with no code: the Sweep sheet stops waiting for its scanner; the
            // other children keep no waiting state of their own.
            Msg::ScanClosed => match state.asked.scanned() {
                Some(Asker::Seeds) => when(built::SEEDS, || {
                    route::<faraday_seeds::Seeds>(&mut state.seeds, faraday_seeds::Msg::Back, cx)
                        .lift(Msg::Seeds, seeds_out)
                }),
                Some(_) | None => Effects::none(),
            },
            Msg::Show(page) => shown(state, page, cx),
            // A page of the area was left: no ask waits, and each built child hears it (03 A13).
            // A page of the area was left: each built child hears it, and then a hide, the one
            // place what a page left showed comes off the screen; what it holds stays (03 A13).
            Msg::Left => {
                Self::notice(state, &Notice::Left, cx).and(Self::notice(state, &Notice::Hide, cx))
            }
        }
    }

    /// Every notice goes to each child that is built, in order (03 A21).
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        if matches!(notice, Notice::Left) {
            state.asked.left();
        }
        let mut fx = Effects::none();
        fx = fx.and(when(built::WALLETS, || {
            <faraday_wallets::Wallets as Feature>::notice(&mut state.wallets, notice, cx)
                .lift(Msg::Wallets, wallets_out)
        }));
        fx = fx.and(ticks_waiting(state, notice));
        fx = fx.and(when(built::CREATE, || {
            <faraday_create::MakeWallet as Feature>::notice(&mut state.create, notice, cx)
                .lift(Msg::Create, create_out)
        }));
        fx = fx.and(when(built::RESTORE, || {
            <faraday_restore::Restore as Feature>::notice(&mut state.restore, notice, cx)
                .lift(Msg::Restore, restore_out)
        }));
        fx = fx.and(when(built::SEEDS, || {
            <faraday_seeds::Seeds as Feature>::notice(&mut state.seeds, notice, cx)
                .lift(Msg::Seeds, seeds_out)
        }));
        fx = fx.and(
            <faraday_public_files::PublicFiles as Feature>::notice(
                &mut state.public_files,
                notice,
                cx,
            )
            .lift(Msg::PublicFiles, public_files_out),
        );
        fx = fx.and(when(built::CORE_IMPORT, || {
            <faraday_core_import::CoreImport as Feature>::notice(&mut state.core_import, notice, cx)
                .lift(Msg::CoreImport, core_import_out)
        }));
        fx = fx.and(when(built::EXPLORE, || {
            <faraday_addresses::Addresses as Feature>::notice(&mut state.addresses, notice, cx)
                .lift(Msg::Addresses, addresses_out)
        }));
        fx = fx.and(when(built::CHECK_ADDRESS, || {
            <faraday_addresses::Check as Feature>::notice(&mut state.check, notice, cx)
                .lift(Msg::Check, addresses_out)
        }));
        fx = fx.and(when(built::SILENT, || {
            <faraday_silent::Silent as Feature>::notice(&mut state.silent, notice, cx)
                .lift(Msg::Silent, silent_out)
        }));
        fx = fx.and(when(built::BACKUP, || {
            <faraday_backup::BackUp as Feature>::notice(&mut state.backup, notice, cx)
                .lift(Msg::Backup, backup_out)
        }));
        fx = fx.and(when(built::BACKUP_FLOW, || {
            <faraday_backup_flow::BackupFlow as Feature>::notice(&mut state.backup_flow, notice, cx)
                .lift(Msg::BackupFlow, backup_flow_out)
        }));
        if built::BACKUPS_LIST {
            crate::backups::noticed(state, notice, cx);
        }
        fx = fx.and(when(built::BACKUPS_LIST, || {
            <faraday_backups_list::BackupsList as Feature>::notice(
                &mut state.backups_list,
                notice,
                cx,
            )
            .lift(Msg::BackupsList, backups_list_out)
        }));
        fx = fx.and(when(built::SPEND_BACKUP, || {
            <faraday_spend_backup::SpendBackup as Feature>::notice(
                &mut state.spend_backup,
                notice,
                cx,
            )
            .lift(Msg::SpendBackup, spend_backup_out)
        }));
        fx
    }

    /// Each child that is built puts what it carries, in the order the composite holds them.
    fn carry(state: &mut State, into: &mut Carried) {
        if built::WALLETS {
            <faraday_wallets::Wallets as Feature>::carry(&mut state.wallets, into);
        }
        if built::CREATE {
            <faraday_create::MakeWallet as Feature>::carry(&mut state.create, into);
        }
        if built::RESTORE {
            <faraday_restore::Restore as Feature>::carry(&mut state.restore, into);
        }
        if built::SEEDS {
            <faraday_seeds::Seeds as Feature>::carry(&mut state.seeds, into);
        }
        <faraday_public_files::PublicFiles as Feature>::carry(&mut state.public_files, into);
        if built::CORE_IMPORT {
            <faraday_core_import::CoreImport as Feature>::carry(&mut state.core_import, into);
        }
        if built::EXPLORE {
            <faraday_addresses::Addresses as Feature>::carry(&mut state.addresses, into);
        }
        if built::CHECK_ADDRESS {
            <faraday_addresses::Check as Feature>::carry(&mut state.check, into);
        }
        if built::SILENT {
            <faraday_silent::Silent as Feature>::carry(&mut state.silent, into);
        }
        if built::BACKUP {
            <faraday_backup::BackUp as Feature>::carry(&mut state.backup, into);
        }
        if built::BACKUP_FLOW {
            <faraday_backup_flow::BackupFlow as Feature>::carry(&mut state.backup_flow, into);
        }
        if built::BACKUPS_LIST {
            <faraday_backups_list::BackupsList as Feature>::carry(&mut state.backups_list, into);
        }
        if built::SPEND_BACKUP {
            <faraday_spend_backup::SpendBackup as Feature>::carry(&mut state.spend_backup, into);
        }
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Wallets(m) if built::WALLETS => {
                faraday_wallets::Wallets::refuses(&state.wallets, m, view).map(Refusal::Wallets)
            }
            Msg::Create(m) if built::CREATE => {
                faraday_create::MakeWallet::refuses(&state.create, m, view)
                    .map(|r| Refusal::Create(Box::new(r)))
            }
            Msg::Restore(m) if built::RESTORE => {
                faraday_restore::Restore::refuses(&state.restore, m, view).map(Refusal::Restore)
            }
            Msg::Seeds(m) if built::SEEDS => {
                faraday_seeds::Seeds::refuses(&state.seeds, m, view).map(Refusal::Seeds)
            }
            Msg::PublicFiles(m) => {
                faraday_public_files::PublicFiles::refuses(&state.public_files, m, view)
                    .map(Refusal::PublicFiles)
            }
            Msg::CoreImport(m) if built::CORE_IMPORT => {
                faraday_core_import::CoreImport::refuses(&state.core_import, m, view)
                    .map(Refusal::CoreImport)
            }
            Msg::Addresses(m) if built::EXPLORE => {
                faraday_addresses::Addresses::refuses(&state.addresses, m, view)
                    .map(Refusal::Addresses)
            }
            Msg::Check(m) if built::CHECK_ADDRESS => {
                faraday_addresses::Check::refuses(&state.check, m, view).map(Refusal::Check)
            }
            Msg::Silent(m) if built::SILENT => {
                faraday_silent::Silent::refuses(&state.silent, m, view).map(Refusal::Silent)
            }
            Msg::Backup(m) if built::BACKUP => {
                faraday_backup::BackUp::refuses(&state.backup, m, view).map(Refusal::Backup)
            }
            Msg::BackupFlow(m) if built::BACKUP_FLOW => {
                faraday_backup_flow::BackupFlow::refuses(&state.backup_flow, m, view)
                    .map(Refusal::BackupFlow)
            }
            Msg::BackupsList(m) if built::BACKUPS_LIST => {
                faraday_backups_list::BackupsList::refuses(&state.backups_list, m, view)
                    .map(Refusal::BackupsList)
            }
            Msg::SpendBackup(m) if built::SPEND_BACKUP => {
                faraday_spend_backup::SpendBackup::refuses(&state.spend_backup, m, view)
                    .map(Refusal::SpendBackup)
            }
            Msg::Wallets(_)
            | Msg::Create(_)
            | Msg::Restore(_)
            | Msg::Seeds(_)
            | Msg::CoreImport(_)
            | Msg::Addresses(_)
            | Msg::Check(_)
            | Msg::Silent(_)
            | Msg::Backup(_)
            | Msg::BackupFlow(_)
            | Msg::BackupsList(_)
            | Msg::BackupPlace(..)
            | Msg::SpendBackup(_)
            | Msg::Registered { .. }
            | Msg::TickKey { .. }
            | Msg::Notes(..)
            | Msg::Noted(..)
            | Msg::CreateFrom(_)
            | Msg::CreateOn(_)
            | Msg::SpendFrom(_)
            | Msg::SpendSeed(_)
            | Msg::SpendOpened(_)
            | Msg::SpendPart(_)
            | Msg::SpendFile(_)
            | Msg::SpendWords(_)
            | Msg::SpendCode(..)
            | Msg::SpendCame(_)
            | Msg::StringKept
            | Msg::SpendAsks(_)
            | Msg::TypeWords
            | Msg::OwnCode
            | Msg::SlotTook(_)
            | Msg::Codex32Made(_)
            | Msg::SlotTyped(_)
            | Msg::SlotKey(..)
            | Msg::SlotSeed(_)
            | Msg::SlotKrux(_)
            | Msg::EntrySeed(_)
            | Msg::BackUpBegun { .. }
            | Msg::PublicWent { .. }
            | Msg::SlotPart(..)
            | Msg::Checked(_)
            | Msg::BackUpKey(_)
            | Msg::FinishKey(_)
            | Msg::Released
            | Msg::BackedUp
            | Msg::Press(_)
            | Msg::Key(..)
            | Msg::Asked(_)
            | Msg::Cleared(_)
            | Msg::Dropped
            | Msg::Show(_)
            | Msg::Left
            | Msg::Scanned(_)
            | Msg::ScannedCode(_)
            | Msg::ScanClosed => None,
        }
    }
}

/// A register sheet's ticks: to the Wallets feature where it holds the wallet, which merges
/// them key by key or refuses ticks that are not its keys'; held until the wallet comes where it
/// does not hold it yet (the session adds a wallet before the feature hears of it). With the
/// Wallets feature not built, they go nowhere.
fn registered(
    state: &mut State,
    wallet: faraday_kernel::WalletId,
    ticked: faraday_wallets::Msg,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    if !built::WALLETS {
        return Effects::none();
    }
    let waits = matches!(
        faraday_wallets::Wallets::refuses(&state.wallets, &ticked, &cx.view),
        Some(faraday_wallets::Refusal::Gone)
    );
    if waits {
        state.ticks.hold(wallet, ticked);
        Effects::none()
    } else {
        Effects::none().then(Msg::Wallets(ticked))
    }
}

/// After the Wallets feature heard the notice: a wallet that came takes the ticks that waited
/// for it, a wallet that left drops them.
fn ticks_waiting(state: &mut State, notice: &Notice<'_>) -> Effects<Msg, Out> {
    use faraday_kernel::shared::{Changed, session};
    let mut fx = Effects::none();
    if let Notice::Shared(Changed::Session(session::Changed::WalletCame(id))) = notice {
        for ticked in state.ticks.came(*id) {
            fx = fx.then(Msg::Wallets(ticked));
        }
    }
    if let Notice::Shared(Changed::Session(session::Changed::WalletGone(id))) = notice {
        state.ticks.gone(*id);
    }
    fx
}

/// A key typed on a page goes to the feature whose field that page holds. Explore's page on
/// show holds one field, as `main` routed it: the path's on Path, the search's on Find, none on
/// the address list; no other page has a field.
fn typed(state: &mut State, page: Page, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let msg = match page {
        Page::Wallets => Msg::Wallets(faraday_wallets::Msg::Key(key)),
        Page::CheckAddress => Msg::Check(FlowMsg::Own(faraday_addresses::CheckOwn::Field(
            faraday_text_field::Msg::Key(key),
        ))),
        // The entry of a key made on the card, typed with no field: rolls, flips, Enter.
        Page::Create => Msg::Create(FlowMsg::Own(faraday_create::Own::Key(key))),
        Page::Explore => match state.addresses.explore_tab() {
            faraday_addresses::Tab::Path => Msg::Addresses(faraday_addresses::Msg::PathField(
                faraday_text_field::Msg::Key(key),
            )),
            faraday_addresses::Tab::Find => Msg::Addresses(faraday_addresses::Msg::QueryField(
                faraday_text_field::Msg::Key(key),
            )),
            faraday_addresses::Tab::Addresses => return Effects::none(),
        },
        // The DNS boxes, the backup's codex32 fields and Core wallet's passphrase take their keys
        // by their own route, not by page.
        Page::CoreWallet
        | Page::WalletsStart
        | Page::Backup
        | Page::Restore
        | Page::Silent
        | Page::BackupFlow
        | Page::Backups
        | Page::SpendBackup => return Effects::none(),
    };
    Wallets::update(state, msg, cx)
}

/// A page of the area is opened. Explore works its reading out as its first press does, so the
/// page never draws only its head (`main` did it when the page opened); no other page starts
/// anything.
fn shown(state: &mut State, page: Page, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    use faraday_addresses::{ExplorePress, Press as P, Tab};
    match page {
        Page::Explore => Wallets::update(
            state,
            Msg::Addresses(faraday_addresses::Msg::Press(P::Explore(
                ExplorePress::Page(Tab::Path),
            ))),
            cx,
        ),
        Page::WalletsStart
        | Page::Wallets
        | Page::Create
        | Page::Restore
        | Page::CoreWallet
        | Page::CheckAddress
        | Page::Silent
        | Page::Backup
        | Page::BackupFlow
        | Page::SpendBackup => Effects::none(),
        // A wallet renamed since the vaults last changed names its files anew.
        Page::Backups => {
            crate::backups::read(state, cx);
            Effects::none()
        }
    }
}

/// The chart's change to a wallet's notes, asked of the vault owner, which writes it into each
/// open vault that keeps the wallet's plan. Nothing where the wallet is gone.
fn notes(
    state: &State,
    wallet: faraday_kernel::WalletId,
    change: faraday_wallets::NoteChange,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    use faraday_kernel::vaults::{NoteEdit, Plan, PlanChange, PlanNotes};
    use faraday_wallets::NoteChange as N;
    let Some(w) = cx.view.session.wallet(wallet) else {
        return Effects::none();
    };
    let edit = match change {
        N::Check { things, date } => NoteEdit::Check { things, date },
        N::Holder(fp, name) => NoteEdit::Holder(fp, name),
        N::VaultName(v, name) => NoteEdit::VaultName(v, name),
        N::Moved(date) => NoteEdit::Moved(date),
    };
    let moved = matches!(edit, NoteEdit::Moved(_));
    // The plan the chart shows, for a wallet no open vault keeps one of: its Backups record's.
    let id = w.policy.id().to_hex();
    let plan = state
        .backups_list
        .area()
        .records()
        .iter()
        .find(|r| *r.id == *id)
        .filter(|r| !r.answers.is_empty())
        .and_then(|r| faraday_backup::recorded_plan(&cx.view, wallet, &r.answers))
        .map(Box::new);
    let change = PlanChange::Notes(Box::new(PlanNotes {
        policy: w.policy.clone(),
        edit,
        plan,
    }));
    Effects::none().change(Plan(Box::new(change)), moved, Msg::Noted)
}

/// The device check's answer, given to the child that asked; a child that does not show a secret
/// asks nothing, so there is none to give it to.
fn cleared(state: &mut State, who: Asker, gate: Gate, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match who {
        // The copy items' and the codex32 item's reveal parts each open only on their own ask.
        Asker::Backup => when(built::BACKUP, || {
            route::<faraday_backup::BackUp>(
                &mut state.backup,
                FlowMsg::Own(faraday_backup::Own::Revealed(
                    faraday_kernel::reveal::Answer::cleared(gate),
                )),
                cx,
            )
            .lift(Msg::Backup, backup_out)
        }),
        // The words of the key made on Create's card show once their own ask is answered.
        Asker::Create => when(built::CREATE, || {
            route::<faraday_create::MakeWallet>(
                &mut state.create,
                FlowMsg::Own(faraday_create::Own::Reveal(
                    faraday_kernel::reveal::Answer::cleared(gate),
                )),
                cx,
            )
            .lift(Msg::Create, create_out)
        }),
        // Explore's eyes open only on their own ask.
        Asker::Explore => when(built::EXPLORE, || {
            route::<faraday_addresses::Addresses>(
                &mut state.addresses,
                faraday_addresses::Msg::Revealed(faraday_kernel::reveal::Answer::cleared(gate)),
                cx,
            )
            .lift(Msg::Addresses, addresses_out)
        }),
        Asker::Wallets
        | Asker::Restore
        | Asker::Seeds
        | Asker::CoreImport
        | Asker::Check
        | Asker::Silent
        | Asker::BackupFlow
        | Asker::SpendBackup => Effects::none(),
    }
}

/// The scan's text, given to the child that asked.
fn scanned(
    state: &mut State,
    who: Asker,
    scan: ScanFor,
    text: SecretText,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    match who {
        Asker::Backup => when(built::BACKUP, || {
            route::<faraday_backup::BackUp>(
                &mut state.backup,
                FlowMsg::Own(faraday_backup::Own::StringScanned(text)),
                cx,
            )
            .lift(Msg::Backup, backup_out)
        }),
        Asker::Check => when(built::CHECK_ADDRESS, || {
            route::<faraday_addresses::Check>(
                &mut state.check,
                FlowMsg::Own(faraday_addresses::CheckOwn::Scanned(text)),
                cx,
            )
            .lift(Msg::Check, addresses_out)
        }),
        // Only the Sweep sheet's scan: the code goes to the sheet as bytes the secret wraps, and
        // the text it came in is wiped when it drops here.
        Asker::Seeds => when(built::SEEDS, || {
            route::<faraday_seeds::Seeds>(
                &mut state.seeds,
                faraday_seeds::Msg::Code(
                    faraday_seeds::Scanned::Sweep,
                    faraday_port::bytes::Bytes::new(text.as_str().as_bytes().to_vec()),
                ),
                cx,
            )
            .lift(Msg::Seeds, seeds_out)
        }),
        // A cosigner's key scanned, for the slot its scan was asked for (numbered from 1).
        Asker::Create => when(built::CREATE, || {
            let ScanFor::SlotKey(n @ 1..) = scan else {
                return Effects::none();
            };
            let text = faraday_text::Text::of(text.as_str());
            route::<faraday_create::MakeWallet>(
                &mut state.create,
                FlowMsg::Own(faraday_create::Own::Offered(n - 1, text)),
                cx,
            )
            .lift(Msg::Create, create_out)
        }),
        // Restore's Scan it: a wallet's description, or a piece of one.
        Asker::Restore => when(built::RESTORE, || {
            route::<faraday_restore::Restore>(
                &mut state.restore,
                FlowMsg::Own(faraday_restore::Own::Scanned(text)),
                cx,
            )
            .lift(Msg::Restore, restore_out)
        }),
        // Scan the paperkey, at a restore's Make card.
        Asker::BackupFlow => when(built::BACKUP_FLOW, || {
            route::<faraday_backup_flow::BackupFlow>(
                &mut state.backup_flow,
                FlowMsg::Own(faraday_backup_flow::Own::PaperkeyScanned(
                    faraday_port::bytes::Bytes::new(text.as_str().as_bytes().to_vec()),
                )),
                cx,
            )
            .lift(Msg::BackupFlow, backup_flow_out)
        }),
        Asker::Wallets | Asker::CoreImport | Asker::Silent | Asker::Explore => Effects::none(),
        // A cosigner's account key for the wallet shaped by hand: public text.
        Asker::SpendBackup => when(built::SPEND_BACKUP, || {
            let text = faraday_text::Text::of(text.as_str());
            let own = faraday_spend_backup::Own::KeyScanned(text);
            Wallets::update(state, Msg::SpendBackup(FlowMsg::Own(own)), cx)
        }),
    }
}

/// What Wallets asks of the composite.
pub(crate) fn wallets_out(out: faraday_wallets::Out) -> Route<Msg, Out> {
    use faraday_wallets::Out as W;
    match out {
        W::Open(page) => Route::Up(Out::Open(match page {
            faraday_wallets::Page::WalletsStart => Page::WalletsStart,
            faraday_wallets::Page::Wallets => Page::Wallets,
        })),
        W::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::Wallets, scan))),
        W::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::Wallets, gate))),
        W::Notes(wallet, change) => Route::To(Msg::Notes(wallet, change)),
        // The wallet's Public files sheet opens over its page.
        W::PublicFiles(wallet) => {
            Route::To(Msg::PublicFiles(faraday_public_files::Msg::Open(wallet)))
        }
        // A page whose child is not built has nothing to show: no way in opens it.
        W::CreateWallet if built::CREATE => Route::Up(Out::Open(Page::Create)),
        W::RestoreWallet if built::RESTORE => Route::Up(Out::Open(Page::Restore)),
        W::SpendBackup if built::SPEND_BACKUP => Route::Up(Out::Open(Page::SpendBackup)),
        // quiet: a stale press of a way not built, which is not drawn.
        W::CreateWallet | W::RestoreWallet | W::SpendBackup => Route::Drop,
        // Make a wallet from this key: Create begins on the key and opens its page.
        W::CreateFromKey(fp) if built::CREATE => Route::To(Msg::Create(
            faraday_kernel::FlowMsg::Own(faraday_create::Own::FromKey(fp)),
        )),
        // quiet: a stale press of a way not built, which is not drawn.
        W::CreateFromKey(_) => Route::Drop,
        // The keys area's ways in: the parent opens them.
        W::AddKey if Tool::AddKey.wired() => Route::Up(Out::Go(Tool::AddKey)),
        W::NewKey if Tool::NewKey.wired() => Route::Up(Out::Go(Tool::NewKey)),
        // quiet: a stale press of a way not wired, which is not drawn.
        W::AddKey | W::NewKey => Route::Drop,
        // A silent payments wallet's page: Silent payments begins on the wallet and opens it.
        W::Silent(id) if built::SILENT => Route::To(Msg::Silent(faraday_kernel::FlowMsg::Own(
            faraday_silent::Own::Wallet(id),
        ))),
        // quiet: a stale press of a way not built, which is not drawn.
        W::Silent(_) => Route::Drop,
        // The card's What you can do: a tool the parent opens, Back up or Make a new wallet
        // begun on the wallet, or its descriptor on the QR sheet.
        W::Go(tool) if tool.wired() => Route::Up(Out::Go(tool)),
        // quiet: a stale press of a row whose tool is not wired, which is not drawn.
        W::Go(_) => Route::Drop,
        W::BackUp(wallet) if built::BACKUP => Route::To(Msg::Backup(faraday_kernel::FlowMsg::Own(
            faraday_backup::Own::Begin {
                wallet,
                from: faraday_backup::From::Wallet,
            },
        ))),
        // The backup a key of the wallet waits for: the one under way as it stands, else a new one.
        W::FinishBackup(wallet) if built::BACKUP => Route::To(Msg::finish_backup(wallet)),
        // quiet: a stale press of Back up where it is not built, which is not drawn.
        W::BackUp(_) | W::FinishBackup(_) => Route::Drop,
        W::NewFrom(wallet) => Route::To(Msg::CreateFrom(wallet)),
        W::SpendFrom(wallet) if built::SPEND_BACKUP => Route::To(Msg::SpendFrom(wallet)),
        W::SpendFrom(_) => Route::Up(Out::Go(faraday_kernel::Tool::Sign)),
        W::Code(of, text) => Route::Up(Out::Code(of, text)),
        W::SetTime => Route::Up(Out::SetTime),
        W::VaultSeeds(wallet) => Route::Up(Out::VaultSeeds(wallet)),
    }
}

/// What Create asks of the composite.
pub(crate) fn create_out(out: faraday_create::Out) -> Route<Msg, Out> {
    use faraday_create::Out as C;
    match out {
        // A build after a move shows the flow that carried its cosigner (03 §7.4).
        C::Open => Route::Up(Out::Open(Page::Create)),
        C::Leave(ending) => Route::Up(Out::Leave(ending)),
        C::Vaults => Route::Up(Out::Go(Tool::Vaults)),
        C::Unlock(file, name) => Route::Up(Out::Unlock(file, name)),
        // The keys ticked on the confirmation sheet are the wallet's key checks.
        C::Ticked {
            wallet,
            from,
            ticks,
        } => Route::To(Msg::Registered {
            wallet,
            from,
            ticks,
        }),
        C::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::Create, scan))),
        C::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::Create, gate))),
        // The wallet is checked: Back up begins on it, from Make a new wallet's end card.
        C::Checked { wallet } => Route::To(Msg::Backup(faraday_kernel::FlowMsg::Own(
            faraday_backup::Own::Begin {
                wallet,
                from: faraday_backup::From::Create,
            },
        ))),
        // Move the money of the old wallet: Spend from a backup begins on it.
        C::MoveMoney { from } => Route::To(Msg::SpendFrom(from)),
        // The descriptor row's code: the QR sheet opens over the flow.
        C::Code(of, text) => Route::Up(Out::Code(of, text)),
        C::PublicCode(code) => Route::Up(Out::PublicCode(code)),
        // Codex32 shares are made on the worksheet, which the keys area holds: the parent opens
        // it for the slot, and carries its key back as `Own::Codex32Made`.
        C::Codex32 => Route::Up(Out::Codex32),
        // The strip's info button: the guide is the device's.
        C::Guide(key) => Route::Up(Out::Guide(key)),
    }
}

/// What Create asks of the composite as the quick paper backup completes: the creation ends
/// (its keys kept, so the idle lock comes back), and its leaving is dropped, as Back up's end
/// card is still on the screen.
fn create_kept(out: faraday_create::Out) -> Route<Msg, Out> {
    match out {
        // quiet: the creation ended under Back up's end card, whose Open the wallet leaves.
        faraday_create::Out::Leave(_) => Route::Drop,
        other => create_out(other),
    }
}

/// What Restore asks of the composite.
pub(crate) fn restore_out(out: faraday_restore::Out) -> Route<Msg, Out> {
    use faraday_restore::Out as R;
    match out {
        R::Leave(ending) => Route::Up(Out::Leave(ending)),
        // After a move, the description it carried: Restore's page shows.
        R::Open => Route::Up(Out::Open(Page::Restore)),
        R::Vaults => Route::Up(Out::Go(Tool::Vaults)),
        R::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::Restore, scan))),
        R::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::Restore, gate))),
        // Add a key belongs to the keys area: the parent opens it for the slot, and carries its
        // answer back as Restore's `Own::Took`.
        R::Slot(slot) => Route::Up(Out::Slot(slot)),
        R::Stick => Route::Up(Out::Visit),
        R::Lock => Route::Up(Out::LockAsk),
        // The descriptor row's code: the QR sheet opens over the flow.
        R::Code(of, text) => Route::Up(Out::Code(of, text)),
        // The keys ticked on the confirmation sheet are the wallet's key checks.
        R::Ticked {
            wallet,
            from,
            ticks,
        } => Route::To(Msg::Registered {
            wallet,
            from,
            ticks,
        }),
        // Done's ways on: Back up begins on the wallet, Make a new wallet from it, or its page.
        R::BackUp(wallet) => Route::To(Msg::Backup(faraday_kernel::FlowMsg::Own(
            faraday_backup::Own::Begin {
                wallet,
                from: faraday_backup::From::Restore,
            },
        ))),
        R::Another(wallet) => Route::To(Msg::CreateFrom(wallet)),
        R::Wallet(wallet) => Route::To(Msg::Wallets(faraday_wallets::Msg::Press(
            faraday_wallets::Press::Open(wallet),
        ))),
    }
}

/// What The seed sheets asks of the composite.
fn seeds_out(out: faraday_seeds::Out) -> Route<Msg, Out> {
    use faraday_seeds::Out as S;
    match out {
        S::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::Seeds, scan))),
        S::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::Seeds, gate))),
        // Words none of the session's keys is made of go to Add a key, which loads them.
        S::Typed { words, passphrase } => Route::Up(Out::Typed { words, passphrase }),
        S::Entered { words, passphrase } => Route::Up(Out::Entered { words, passphrase }),
        // The key Home's Scan read is in the session: the parent lands on its row.
        S::Landed(fp) => Route::Up(Out::Landed(fp)),
        // The key a seed read on a slot's Scan made, to that slot of Make a new wallet.
        S::Slotted(slot, fp) => Route::To(Msg::SlotKey(slot, fp)),
        // quiet: a wallet's missing key is in the session, said by its note, and the spend that
        // asked reads the session again by itself.
        S::WalletKey { tab: false, .. } => Route::Drop,
        S::ScanOn(wallet) => Route::Up(Out::KeyScanOn(wallet)),
        // The rest is for the screen that opened the sheet (Restore, Spend, Create, child
        // seeds), none of which is built to take it yet.
        // Spend from a backup's: the seed its scanner read, one that is none, another read, the
        // passphrase typed for a seed loaded, and a key of the wallet it opened.
        S::Came(seed) => spend_own(faraday_spend_backup::Own::Came {
            seed,
            scanned: true,
        }),
        S::CameFromFile(seed) => spend_own(faraday_spend_backup::Own::Came {
            seed,
            scanned: false,
        }),
        S::NotLoaded(why) => spend_own(faraday_spend_backup::Own::NotLoaded(why)),
        S::NotASeed => spend_own(faraday_spend_backup::Own::NotASeed),
        S::Skipped => Route::To(Msg::Asked(Ask::Scan(Asker::SpendBackup, ScanFor::Any))),
        S::WalletKey {
            key,
            stray,
            tab: true,
            ..
        } => spend_own(faraday_spend_backup::Own::CameAs { key, from: stray }),
        S::Chosen(faraday_seeds::Chosen {
            passphrase,
            loaded: Some(plain),
            spend: Some(why),
            ..
        }) => {
            use faraday_seeds::ForSpendBackup as F;
            let why = match why {
                F::Guess => faraday_spend_backup::Why::Guess,
                // Intake and Stray answer by the key they add, never with a choice.
                F::Replace | F::Intake | F::Stray => faraday_spend_backup::Why::Replace,
            };
            spend_own(faraday_spend_backup::Own::Typed {
                plain,
                passphrase,
                why,
            })
        }
        S::Closed | S::Xor(_) | S::Kef(_) | S::Chosen(_) | S::Swept => Route::Drop,
    }
}

/// A message for Spend from a backup's flow.
fn spend_own(own: faraday_spend_backup::Own) -> Route<Msg, Out> {
    Route::To(Msg::SpendBackup(FlowMsg::Own(own)))
}

/// The described wallet open in Spend from a backup, whose missing keys a seed read there loads as.
fn spend_described(state: &State, cx: &Ctx<'_>) -> Option<faraday_kernel::WalletId> {
    let flow = state.spend_backup.inner();
    flow.wallet()
        .filter(|_| faraday_spend_backup::Around::of(flow, &cx.view).described)
}

/// Whether Spend from a backup takes a key now: the flow's own answer to Type the words.
fn spend_takes_a_key(state: &State, cx: &Ctx<'_>) -> bool {
    let words = FlowMsg::Own(faraday_spend_backup::Own::TypeWords);
    faraday_spend_backup::SpendBackup::refuses(&state.spend_backup, &words, &cx.view).is_none()
}

/// A part of a key Spend from a backup's scanner read: Add a key opens on its form with it in, and
/// with keys not loadable the tab says why (`main`'s `intake_key_part`).
fn spend_part(state: &mut State, code: &[u8], cx: &Ctx<'_>) -> Effects<Msg, Out> {
    use faraday_spend_backup::PartRead as P;
    match faraday_spend_backup::part_read(code, spend_takes_a_key(state, cx)) {
        P::Take(form) => match core::str::from_utf8(code) {
            Ok(text) => Effects::none().out(Out::SpendPart(form.code(), SecretText::of(text))),
            Err(_) => Effects::none(),
        },
        P::KeysCannotLoad => {
            let own = faraday_spend_backup::Own::KeysWait;
            Wallets::update(state, Msg::SpendBackup(FlowMsg::Own(own)), cx)
        }
        P::NotAPart => Effects::none(),
    }
}

/// Spend from a backup asks for a seed or its passphrase: Add a key types the words, and the seeds
/// sheet asks the passphrase of a seed the session holds (`main`'s `seed_read_spend_backup`,
/// `seed_read_stray`).
fn spend_asks(
    state: &mut State,
    ask: faraday_spend_backup::Ask,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    use faraday_seeds::ForSpendBackup as F;
    use faraday_spend_backup::Ask as A;
    let flow = state.spend_backup.inner();
    let (fp, spend, wallet) = match ask {
        A::TypeWords => return Effects::none().out(Out::TypeSeed),
        A::Lock => return Effects::none().out(Out::LockAsk),
        A::PowerOff => return Effects::none().out(Out::PowerOff),
        A::Stick => return Effects::none().out(Out::Visit),
        A::GuessPassphrase => match flow.guess_key() {
            Some(fp) => (fp, F::Guess, None),
            None => return Effects::none(),
        },
        A::ReplacePassphrase(fp) => (fp, F::Replace, None),
        A::Passphrase(fp) => {
            let wallet = flow.wallet().and_then(|id| cx.view.session.wallet(id));
            let wallet = wallet.map(|w| w.id);
            (fp, F::Stray, wallet)
        }
    };
    let opening = faraday_seeds::Opening {
        source: faraday_seeds::Source::Loaded(fp),
        wallet,
        spend: Some(spend),
        read_as: None,
        kef: None,
        code_id: None,
    };
    Wallets::update(state, Msg::Seeds(faraday_seeds::Msg::Open(opening)), cx)
}

/// A press that makes a file of a wallet's Public files, whose backup is past its lock, makes it with
/// the plan's answers; any other message goes as it is.
pub(crate) fn as_planned(
    state: &State,
    m: faraday_public_files::Msg,
    cx: &Ctx<'_>,
) -> faraday_public_files::Msg {
    use faraday_public_files::Msg as M;
    let M::Press(press) = m else {
        return m;
    };
    let wallet = state.public_files.open();
    let omits = wallet
        .and_then(|id| cx.view.session.wallet(id))
        .and_then(|w| state.backup_flow.inner().plan_omits(w.policy.checksum()));
    match (press.makes(), omits) {
        (Some(what), Some(omit)) => M::AsPlanned(what, omit),
        _ => M::Press(press),
    }
}

/// What Public files asks of the composite.
fn public_files_out(out: faraday_public_files::Out) -> Route<Msg, Out> {
    match out {
        // The checklist's files are in the Outbox: Back up reads its item done by them.
        faraday_public_files::Out::Listed {
            wallet,
            item,
            names,
        } => Route::To(Msg::Backup(faraday_kernel::FlowMsg::Own(
            faraday_backup::Own::FilesListed {
                wallet,
                item,
                names,
            },
        ))),
        // A file of the wallet's was made: its backup flow past the lock is told.
        faraday_public_files::Out::Went { wallet, name, file } => {
            Route::To(Msg::PublicWent { wallet, name, file })
        }
        faraday_public_files::Out::Code(of, text) => Route::Up(Out::Code(of, text)),
        faraday_public_files::Out::PublicCode(code) => Route::Up(Out::PublicCode(code)),
        faraday_public_files::Out::Secret(secret) => Route::Up(Out::Secret(secret)),
    }
}

/// What The Core wallet import asks of the composite.
fn core_import_out(out: faraday_core_import::Out) -> Route<Msg, Out> {
    use faraday_core_import::Out as C;
    match out {
        C::Leave(ending) => Route::Up(Out::Leave(ending)),
        C::Files => Route::Up(Out::Files),
        C::Stick => Route::Up(Out::Visit),
        // The keys ticked on the confirmation sheet are the wallet's key checks.
        C::Ticked {
            wallet,
            from,
            ticks,
        } => Route::To(Msg::Registered {
            wallet,
            from,
            ticks,
        }),
        // The wallet is in the session: its page opens.
        C::Took(id) => Route::To(Msg::Wallets(faraday_wallets::Msg::Press(
            faraday_wallets::Press::Open(id),
        ))),
    }
}

/// What Explore and Check an address ask of the composite. A scan is Check an address's: its
/// answer goes back to the flow.
fn addresses_out(out: faraday_addresses::Out) -> Route<Msg, Out> {
    use faraday_addresses::Out as A;
    match out {
        A::Open(page) => Route::Up(Out::Open(match page {
            faraday_addresses::Page::Explore => Page::Explore,
            faraday_addresses::Page::CheckAddress => Page::CheckAddress,
        })),
        // The wallet's page opens as one the Core wallet import took.
        A::OpenWallet(id) => Route::To(Msg::Wallets(faraday_wallets::Msg::Press(
            faraday_wallets::Press::Open(id),
        ))),
        A::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::Check, scan))),
        A::Code(of, text) => Route::Up(Out::Code(of, text)),
        A::Leave(ending) => Route::Up(Out::Leave(ending)),
        // Sign a message with this address: the signing area, which the parent holds, signs.
        A::Files => Route::Up(Out::Files),
        A::Stick => Route::Up(Out::Visit),
        A::SignMessage(at) => Route::Up(Out::SignMessage(at)),
        A::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::Explore, gate))),
    }
}
/// What Silent payments asks of the composite.
fn silent_out(out: faraday_silent::Out) -> Route<Msg, Out> {
    use faraday_silent::Out as S;
    match out {
        S::Leave(ending) => Route::Up(Out::Leave(ending)),
        S::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::Silent, scan))),
        S::Open => Route::Up(Out::Open(Page::Silent)),
        S::Secret(secret) => Route::Up(Out::Secret(secret)),
        S::Code(of, text) => Route::Up(Out::Code(of, text)),
        S::Write(names) => Route::Up(Out::Write(names)),
        S::Go(tool) => Route::Up(Out::Go(tool)),
    }
}

/// What Back up asks of the composite. A checklist finished from Make a new wallet's end card
/// ends that creation (`main`'s `flow_finished_on`); any other end goes up as it is.
pub(crate) fn backup_out(out: faraday_backup::Out) -> Route<Msg, Out> {
    use faraday_backup::Out as B;
    match out {
        B::Open(faraday_backup::Page::Backup) => Route::Up(Out::Open(Page::Backup)),
        B::Finished(faraday_backup::From::Create) if built::CREATE => Route::To(Msg::Create(
            faraday_kernel::FlowMsg::Own(faraday_create::Own::BackedUp),
        )),
        B::Finished(_) => Route::Up(Out::Leave(faraday_kernel::Ending::Finished)),
        // The quick paper backup complete, begun from Make a new wallet: the creation ends now.
        B::Complete(faraday_backup::From::Create) if built::CREATE => Route::To(Msg::BackedUp),
        // quiet: begun elsewhere, nothing waits for the checklist but the end card's Open the wallet.
        B::Complete(_) => Route::Drop,
        B::Leave(ending) => Route::Up(Out::Leave(ending)),
        B::OnPaper(key) => Route::To(Msg::Checked(key)),
        B::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::Backup, scan))),
        B::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::Backup, gate))),
        B::Code(of, text) => Route::Up(Out::Code(of, text)),
        B::LockAsk => Route::Up(Out::LockAsk),
        B::PowerOff => Route::Up(Out::PowerOff),
        // The checklist's Make it and Make them: Public files makes the item's files.
        B::MakeFiles {
            wallet,
            item,
            split,
            software,
            form,
            omit,
        } => Route::To(Msg::PublicFiles(faraday_public_files::Msg::Checklist(
            faraday_public_files::Order {
                wallet,
                item,
                split,
                software,
                form,
                omit,
            },
        ))),
        // The seeds' files' Make: a seed's file for the Secret out sheet, which asks where it goes.
        B::Secret(secret) => Route::Up(Out::Secret(secret)),
        // The passphrase line's Add a passphrase: Create opens on the key's slot.
        B::AddPassphrase(fp) if built::CREATE => Route::To(Msg::Create(
            faraday_kernel::FlowMsg::Own(faraday_create::Own::AddPassphrase(fp)),
        )),
        // quiet: Create is not built, so its way in is not offered.
        B::AddPassphrase(_) => Route::Drop,
        // Write to sticks' Lock and write: the wallet's backup flow takes the checklist and asks
        // the lock (`docs/BACKUP-FLOW.md` §10.2).
        B::LockAndWrite(h) => Route::To(Msg::BackupFlow(faraday_kernel::FlowMsg::Own(
            faraday_backup_flow::Own::Wallet(Box::new(handed(*h))),
        ))),
        // Back up begun on a wallet, from any of its ways in: Make a new wallet and the wallet's
        // backup flow hear it.
        // Past its lock the plan is the flow's, which takes the change or says why not.
        B::PlanChanged { checksum, to } => Route::To(Msg::BackupFlow(
            faraday_kernel::FlowMsg::Own(faraday_backup_flow::Own::Plan { checksum, to }),
        )),
        B::Begun {
            wallet,
            checksum,
            same,
        } => Route::To(Msg::BackUpBegun {
            wallet,
            checksum,
            same,
        }),
    }
}

/// The marks the backup flow carried across its lock as Back up takes them back: the same values.
fn returned(m: faraday_backup_flow::Marked) -> faraday_backup::Returned {
    faraday_backup::Returned {
        printed: m.printed,
        shown: m.shown,
        envelopes: m.envelopes,
        typed: m.typed,
        scanned: m.scanned,
        phrased: m.phrased,
        kef: m.kef,
        parts: m.parts,
        files: m.files,
    }
}

/// Back up's checklist as the backup flow takes it: the same values, the marks gathered.
fn handed(h: faraday_backup::Handover) -> faraday_backup_flow::Handed {
    faraday_backup_flow::Handed {
        shape: h.shape,
        answers: h.answers,
        checksum: h.checksum,
        id: h.id,
        same: h.same,
        name: h.name,
        held: h.held,
        base: h.base,
        shares: h.shares,
        opens: h
            .opens
            .into_iter()
            .map(|o| faraday_backup_flow::HandedVault {
                number: o.number,
                id: o.id,
                file: o.file,
                before: o.before,
                others: o.others,
            })
            .collect(),
        public: h.public,
        seed_files: h.seed_files,
        stick_files: h.stick_files,
        marks: faraday_backup_flow::Marked {
            printed: h.printed,
            shown: h.shown,
            envelopes: h.envelopes,
            typed: h.typed,
            scanned: h.scanned,
            phrased: h.phrased,
            kef: h.kef,
            parts: h.parts,
            files: h.files,
        },
    }
}

/// What The backup flow asks of the composite.
pub(crate) fn backup_flow_out(out: faraday_backup_flow::Out) -> Route<Msg, Out> {
    use faraday_backup_flow::Out as B;
    match out {
        B::Leave(ending) => Route::Up(Out::Leave(ending)),
        B::Open => Route::Up(Out::Open(Page::BackupFlow)),
        B::PublicKeys => Route::Up(Out::PublicKeys),
        B::ShowVault(file, name) => Route::Up(Out::Vault(
            file,
            name,
            faraday_kernel::feature::VaultAsk::ViewContents,
        )),
        B::KeyPage(file, name, key) => Route::Up(Out::Vault(
            file,
            name,
            faraday_kernel::feature::VaultAsk::KeyPage(key),
        )),
        B::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::BackupFlow, scan))),
        B::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::BackupFlow, gate))),
        // A lock reaches the runtime only as the power feature's `Top::Lock` (05 R6): the Lock
        // card's press goes up for the device to lock through Power, and the flow's carry brings
        // it back on its Write card (`reset_for_lock`).
        B::LockAndWrite => Route::Up(Out::Lock),
        // The Make card needs the time checked this power-on: Set the time is the device's.
        B::SetTime => Route::Up(Out::SetTime),
        B::AddKey(form) => Route::Up(Out::AddKey(form)),
        B::TypeString(string) => Route::Up(Out::TypeString(string)),
        // Secure Boot keys are the Secure Boot feature's to make, which the keys area holds.
        B::MakeSecureBoot { by, owner } => Route::Up(Out::MakeSecureBoot { by, owner }),
        // A backup past its lock: Back up shows the plan its flow keeps.
        B::PlanNow(now) => Route::To(Msg::Backup(faraday_kernel::FlowMsg::Own(
            faraday_backup::Own::PlanNow(Box::new(faraday_backup::PlanNow {
                checksum: now.checksum,
                shape: now.shape,
                answers: now.answers,
            })),
        ))),
        // The wallet's flow is past its lock: Back up keeps the marks it carried.
        B::MarksKept { wallet, marks } => Route::To(Msg::Backup(faraday_kernel::FlowMsg::Own(
            faraday_backup::Own::MarksKept {
                wallet,
                marks: Box::new(returned(*marks)),
            },
        ))),
    }
}

/// What The backups list asks of the composite.
fn backups_list_out(out: faraday_backups_list::Out) -> Route<Msg, Out> {
    use faraday_backups_list::Out as B;
    match out {
        // A page whose child is not built has nothing to show: no way in opens it.
        B::CreateWallet if built::CREATE => Route::Up(Out::Open(Page::Create)),
        B::RestoreWallet if built::RESTORE => Route::Up(Out::Open(Page::Restore)),
        // quiet: a stale press of a way not built, which is not drawn.
        B::CreateWallet | B::RestoreWallet => Route::Drop,
        B::OpenWallet(wallet) => Route::To(Msg::open_wallet(wallet)),
        B::BackUp {
            wallet,
            part_way: true,
        } => Route::To(Msg::finish_backup(wallet)),
        B::BackUp {
            wallet,
            part_way: false,
        } => Route::To(Msg::back_up(wallet)),
        B::Place(wallet, at) => Route::To(Msg::BackupPlace(wallet, at)),
        B::Unlock(file, name) => Route::Up(Out::Unlock(file, name)),
        B::Vaults => Route::Up(Out::Vaults),
    }
}

/// What The spend backup asks of the composite.
fn spend_backup_out(out: faraday_spend_backup::Out) -> Route<Msg, Out> {
    use faraday_spend_backup::Out as S;
    match out {
        // Its Cancel ends the spend as well: the tab and Spend's page are one flow on `main`.
        S::Leave(faraday_kernel::Ending::Cancelled) => {
            Route::Up(Out::SpendGone(Some(faraday_kernel::Ending::Cancelled)))
        }
        S::Leave(ending) => Route::Up(Out::Leave(ending)),
        S::GiveUp => Route::Up(Out::SpendGone(None)),
        S::CarryOn => Route::Up(Out::Go(faraday_kernel::Tool::Sign)),
        S::OpenWallet(wallet) => Route::To(Msg::open_wallet(wallet)),
        S::Restore => Route::Up(Out::Open(Page::Restore)),
        // After a lock that found it on screen, its page shows.
        S::Open => Route::Up(Out::Open(Page::SpendBackup)),
        S::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::SpendBackup, gate))),
        S::Sample(sample) => Route::Up(Out::Sample(sample)),
        // The wallet's own code, as its card's Show the wallet gives it.
        S::ShowWallet(wallet) => Route::To(Msg::Wallets(
            faraday_wallets::Press::Act {
                wallet,
                act: faraday_wallets::Act::ShowWallet,
            }
            .into(),
        )),
        S::Ask(ask) => Route::To(Msg::SpendAsks(ask)),
        S::UsePsbt(file) => Route::Up(Out::SignPsbt(file)),
        S::Vault(file, name, ask) => Route::Up(Out::Vault(file, name, ask)),
        S::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::SpendBackup, scan))),
    }
}
