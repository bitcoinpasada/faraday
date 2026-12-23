use faraday_kernel::vaults::PlanRefusal;
use faraday_kernel::{Line, Refused, Show, Tool, View, Worded};
use faraday_port::values::Anchor;
use faraday_present::Present;
use faraday_present::aids::{Aids, Hands};
use faraday_strings::EN;

use crate::state::built;
use crate::{Body, Over, Page, Press, Refusal, State, Told};

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Refusal::Wallets(r) => r.words(show),
            Refusal::Create(r) => r.words(show),
            Refusal::Restore(r) => r.words(show),
            Refusal::Seeds(r) => r.words(show),
            Refusal::PublicFiles(r) => r.words(show),
            Refusal::CoreImport(r) => r.words(show),
            Refusal::Addresses(r) => r.words(show),
            Refusal::Check(r) => r.words(show),
            Refusal::Silent(r) => r.words(show),
            Refusal::Backup(r) => r.words(show),
            Refusal::BackupFlow(r) => r.words(show),
            Refusal::BackupsList(r) => r.words(show),
            Refusal::SpendBackup(r) => r.words(show),
            Refusal::PlanNotSaved(why) => Line::Fixed(match why {
                PlanRefusal::NoVault => EN.wallets_chart_no_plan,
                PlanRefusal::Unwritable => EN.vaults_cannot_write,
                PlanRefusal::OtherOrder => EN.plan_store_other_key_order,
                PlanRefusal::NotCurrent => EN.chart_edit_not_current,
                PlanRefusal::NoRoom => EN.vaults_slot_too_small,
                PlanRefusal::Short { need, free } => {
                    return Line::Filled(faraday_present::memory_short(&EN, *need, *free));
                }
            }),
        }
    }
}

impl Refused for Refusal {}

impl Worded for Told {
    fn words(&self, show: &Show<'_>) -> Line {
        match self {
            Told::Checked => Line::Fixed(show.strings().chart_edit_checked),
            Told::CoinsMoved => Line::Fixed(show.strings().chart_edit_moved),
        }
    }
}

/// The ways in the Wallets pages offer: each only where the child it opens is built.
fn ways() -> faraday_wallets::Ways {
    faraday_wallets::Ways {
        create: built::CREATE,
        restore: built::RESTORE,
        spend_backup: built::SPEND_BACKUP,
        add_key: Tool::AddKey.wired(),
        new_key: Tool::NewKey.wired(),
        backup: built::BACKUP,
        check_address: built::CHECK_ADDRESS,
        sign_message: Tool::SignMessage.wired(),
        explore: built::EXPLORE,
        spend: Tool::Sign.wired(),
    }
}

/// What `present` works out for the page the frame's navigation shows: the child that owns it.
///
/// `visit` gives what the last stick visit left, which the parent's files area holds: asked for
/// the Backups page alone.
pub fn body<'s>(
    state: &'s State,
    page: Page,
    visit: impl FnOnce() -> faraday_backups_list::Visit,
    view: &View<'s>,
    show: &Show<'s>,
) -> Body<'s> {
    match page {
        Page::WalletsStart => Body::WalletsStart(faraday_wallets::page(
            &state.wallets,
            faraday_wallets::Page::WalletsStart,
            ways(),
            view,
            show,
        )),
        Page::Wallets => Body::Wallets(faraday_wallets::page(
            &state.wallets,
            faraday_wallets::Page::Wallets,
            ways(),
            view,
            show,
        )),
        Page::Create => Body::Create(faraday_create::MakeWallet::present(
            &state.create,
            view,
            show,
        )),
        Page::Restore => Body::Restore(faraday_restore::Restore::present(
            &state.restore,
            view,
            show,
        )),
        Page::CoreWallet => Body::CoreWallet(faraday_core_import::CoreImport::present(
            &state.core_import,
            view,
            show,
        )),
        Page::Explore => Body::Explore(if built::EXPLORE {
            faraday_addresses::Addresses::present_explore(&state.addresses, view, show)
        } else {
            faraday_addresses::ExploreModel::empty()
        }),
        Page::CheckAddress => {
            Body::CheckAddress(faraday_addresses::Check::present(&state.check, view, show))
        }
        Page::Silent => Body::Silent(faraday_silent::Silent::present(&state.silent, view, show)),
        Page::Backup => Body::Backup(faraday_backup::BackUp::present(&state.backup, view, show)),
        Page::BackupFlow => Body::BackupFlow(faraday_backup_flow::BackupFlow::present(
            &state.backup_flow,
            view,
            show,
        )),
        Page::Backups => Body::Backups(faraday_backups_list::page(
            &state.backups_list,
            faraday_backups_list::Ways {
                make: built::CREATE,
                restore: built::RESTORE,
            },
            &visit(),
            view,
            show,
        )),
        Page::SpendBackup => Body::SpendBackup(faraday_spend_backup::SpendBackup::present(
            &state.spend_backup,
            view,
            show,
        )),
    }
}

/// The page's anchor: its child's.
#[must_use]
pub fn anchor(page: Page) -> Anchor {
    match page {
        Page::WalletsStart => faraday_wallets::ANCHORS[0],
        Page::Wallets => faraday_wallets::ANCHORS[1],
        Page::Create => faraday_create::ANCHORS[0],
        Page::Restore => faraday_restore::ANCHORS[0],
        Page::CoreWallet => faraday_core_import::ANCHORS[0],
        Page::Explore => faraday_addresses::ANCHORS[0],
        Page::CheckAddress => faraday_addresses::ANCHORS[1],
        Page::Silent => faraday_silent::ANCHORS[0],
        Page::Backup => faraday_backup::ANCHORS[0],
        Page::BackupFlow => faraday_backup_flow::ANCHORS[0],
        Page::Backups => faraday_backups_list::ANCHORS[0],
        Page::SpendBackup => faraday_spend_backup::ANCHORS[0],
    }
}

/// The sheets over the page, each with its anchor, the lowest first: the seed passphrase sheet
/// or the Sweep sheet, whichever the seeds feature holds, then the Public files sheet, then the
/// chart's sheet of a name typed.
pub fn over<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Vec<(Anchor, Over<'s>)> {
    let mut sheets = Vec::new();
    let model = faraday_seeds::Seeds::present(&state.seeds, view, show);
    if model.sheet.is_some() {
        let anchor = if state.seeds.read().sheet().is_some() {
            faraday_seeds::ANCHORS[0]
        } else {
            faraday_seeds::ANCHORS[1]
        };
        sheets.push((anchor, Over::Seeds(model)));
    }
    let model = faraday_public_files::PublicFiles::present(&state.public_files, view, show);
    if model.sheet.is_some() {
        sheets.push((faraday_public_files::ANCHORS[0], Over::PublicFiles(model)));
    }
    if let Some(chart) = faraday_wallets::chart_sheet(&state.wallets, view, show) {
        sheets.push((faraday_wallets::ANCHORS[2], Over::Chart(chart)));
    }
    sheets
}

impl<'s> Hands<'s, Press> for Body<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Body::WalletsStart(m) => {
                <faraday_wallets::Wallets as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::Wallets)
            }
            Body::Wallets(m) => {
                <faraday_wallets::Wallets as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::Wallets)
            }
            Body::Create(m) => {
                <faraday_create::MakeWallet as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::Create)
            }
            Body::Restore(m) => {
                <faraday_restore::Restore as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::Restore)
            }
            Body::CoreWallet(m) => {
                <faraday_core_import::CoreImport as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::CoreImport)
            }
            // Explore is drawn by its own function, not as a page, and declares no aid.
            Body::Explore(m) => Aids::of_no_page(m),
            Body::CheckAddress(m) => {
                <faraday_addresses::Check as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::Check)
            }
            Body::Silent(m) => {
                <faraday_silent::Silent as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::Silent)
            }
            Body::Backup(m) => {
                <faraday_backup::BackUp as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::Backup)
            }
            Body::BackupFlow(m) => {
                <faraday_backup_flow::BackupFlow as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::BackupFlow)
            }
            Body::Backups(m) => {
                <faraday_backups_list::BackupsList as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::BackupsList)
            }
            Body::SpendBackup(m) => {
                <faraday_spend_backup::SpendBackup as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::SpendBackup)
            }
        }
    }
}

impl<'s> Hands<'s, Press> for Over<'s> {
    fn aids(&self, view: &View<'s>, show: &Show<'s>) -> Aids<'s, Press> {
        match self {
            Over::Seeds(m) => {
                <faraday_seeds::Seeds as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::Seeds)
            }
            Over::PublicFiles(m) => {
                <faraday_public_files::PublicFiles as faraday_present::Present>::aids(m, view, show)
                    .lifted(Press::PublicFiles)
            }
            Over::Chart(sheet) => Aids::of_no_page(sheet),
        }
    }
}
