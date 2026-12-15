//! What the operating system's adapter refused with, the one wording of every Starter page that
//! changes the computer or a stick (A45): the port's `Reason` is a kind, and its words are here,
//! from the strings file.

use faraday_port::system::{
    FatBoot, FatCorrupt, FatFault, FatName, InUse, Reason, ReleaseFault, StickFault,
};
use faraday_strings::Strings;
use faraday_text::Text;

/// What a reason reads as.
#[must_use]
pub fn system_reason_words(r: &Reason, s: &Strings) -> Text {
    reason_string(r, s)
}

/// What a reason reads as, as a string.
fn reason_string(r: &Reason, s: &Strings) -> Text {
    let n = Text::num;
    let bytes = |v: u64| Text::fill(s.starter_why_bytes, &[&Text::num(v)]);
    match r {
        Reason::NoWriter => Text::of(s.starter_no_writer),
        Reason::NotCarried => Text::of(s.starter_why_not_carried),
        Reason::Changed {
            device,
            serial,
            size,
        } => {
            let serial = if serial.is_empty() {
                s.starter_why_no_serial
            } else {
                serial.as_str()
            };
            Text::fill(
                s.starter_why_changed,
                &[device.as_str(), serial, &bytes(*size)],
            )
        }
        Reason::InUse(InUse::Mounted(at)) => Text::fill(s.starter_why_mounted, &[at.as_str()]),
        Reason::InUse(InUse::Swap) => Text::of(s.starter_why_swap),
        Reason::InUse(InUse::Held) => Text::of(s.starter_why_held),
        Reason::InUse(InUse::Unchecked) => Text::of(s.starter_why_unchecked),
        Reason::InUse(InUse::System) => Text::of(s.starter_why_system),
        Reason::BootOnly => Text::of(s.starter_why_boot_only),
        Reason::TooSmall { disk, image } => {
            Text::fill(s.starter_why_too_small, &[&bytes(*disk), &bytes(*image)])
        }
        Reason::PayloadSum => Text::of(s.starter_why_payload_sum),
        Reason::ImageChanged { path, sha256 } => Text::fill(
            s.starter_why_image_changed,
            &[path.as_str(), sha256.as_str()],
        ),
        Reason::Gone => Text::of(s.starter_why_gone),
        Reason::Bus(d) => Text::fill(s.starter_why_bus, &[d.as_str()]),
        Reason::Unmounting(d) => Text::fill(s.starter_why_unmounting, &[d.as_str()]),
        Reason::OpenWrite(d) => Text::fill(s.starter_why_open_write, &[d.as_str()]),
        Reason::OpenRead(d) => Text::fill(s.starter_why_open_read, &[d.as_str()]),
        Reason::Device { device, detail } => {
            Text::fill(s.starter_why_device, &[device.as_str(), detail.as_str()])
        }
        Reason::Flush { device, detail } => {
            Text::fill(s.starter_why_flush, &[device.as_str(), detail.as_str()])
        }
        Reason::NotStick { device, fault } => Text::fill(
            s.starter_why_not_stick,
            &[device.as_str(), &fault_text(fault, s)],
        ),
        Reason::NotStickImage(fault) => {
            Text::fill(s.starter_why_not_stick_image, &[&fault_text(fault, s)])
        }
        Reason::BootLarger { image, stick } => {
            Text::fill(s.starter_why_boot_larger, &[&bytes(*image), &bytes(*stick)])
        }
        Reason::BootLabel => Text::of(s.starter_why_boot_label),
        Reason::SectorSize { device, sector } => {
            Text::fill(s.starter_why_sector_size, &[device.as_str(), &n(*sector)])
        }
        Reason::BootShort => Text::of(s.starter_why_boot_short),
        Reason::TableChanged(device) => Text::fill(s.starter_why_table_changed, &[device.as_str()]),
        Reason::ReadingTable(d) => Text::fill(s.starter_why_reading_table, &[d.as_str()]),
        Reason::BackEnds { device, at } => {
            Text::fill(s.starter_why_back_ends, &[device.as_str(), &n(*at)])
        }
        Reason::BackDiffers { device, at } => {
            Text::fill(s.starter_why_back_differs, &[device.as_str(), &n(*at)])
        }
        Reason::BackFailed { device, detail } => Text::fill(
            s.starter_why_back_failed,
            &[device.as_str(), detail.as_str()],
        ),
        Reason::BackSum { device, sha256 } => {
            Text::fill(s.starter_why_back_sum, &[device.as_str(), sha256.as_str()])
        }
        Reason::BootSum { sha256 } => Text::fill(s.starter_why_boot_sum, &[sha256.as_str()]),
        Reason::Random(d) => Text::fill(s.starter_why_random, &[d.as_str()]),
        Reason::SourceRead(d) => Text::fill(s.starter_why_source_read, &[d.as_str()]),
        Reason::WriteFailed(d) => Text::fill(s.starter_why_write_failed, &[d.as_str()]),
        Reason::PayloadChanged => Text::of(s.starter_why_payload_changed),
        Reason::Damaged(d) => Text::fill(s.starter_why_damaged, &[d.as_str()]),
        Reason::Longer(v) => Text::fill(s.starter_why_longer, &[&n(*v)]),
        Reason::Shorter { expected, actual } => {
            Text::fill(s.starter_why_shorter, &[&n(*actual), &n(*expected)])
        }
        Reason::WrongSum(sum) => Text::fill(s.starter_why_wrong_sum, &[sum.as_str()]),
        Reason::NoHome => Text::of(s.starter_why_no_home),
        Reason::File { path, detail } => {
            Text::fill(s.starter_why_file, &[path.as_str(), detail.as_str()])
        }
        Reason::InTheWay { path } => Text::fill(s.starter_why_in_the_way, &[path.as_str()]),
        Reason::Start { path, detail } => {
            Text::fill(s.starter_why_start, &[path.as_str(), detail.as_str()])
        }
        Reason::Restart(d) => Text::fill(s.starter_why_restart, &[d.as_str()]),
        Reason::Missing(program) => Text::fill(s.starter_why_missing, &[program.as_str()]),
        Reason::BootEntry(d) => Text::fill(s.starter_why_boot_entry, &[d.as_str()]),
        Reason::NoStick => Text::of(s.starter_why_no_stick),
        Reason::SameBuild => Text::of(s.starter_why_same_build),
        Reason::Declined => Text::of(s.starter_why_declined),
        Reason::Unsupported => Text::of(s.starter_why_unsupported),
        Reason::NoAdmin => Text::of(s.starter_why_no_admin),
        Reason::Managed(code) => Text::fill(
            s.starter_why_managed,
            &[&Text::formatted(format_args!("0x{code:08X}"))],
        ),
        Reason::BitLocker { call, code } => Text::fill(
            s.starter_why_bitlocker,
            &[
                call.as_str(),
                &Text::formatted(format_args!("0x{code:08X}")),
            ],
        ),
        Reason::NotEncrypted => Text::of(s.starter_why_not_encrypted),
        Reason::NotRead => Text::of(s.starter_why_not_read),
        Reason::NoRecoveryKey => Text::of(s.starter_why_no_recovery_key),
        Reason::KeyFolder => Text::of(s.starter_why_key_folder),
        Reason::BootFileOther => Text::of(s.starter_why_boot_file_other),
        Reason::NotJudged => Text::of(s.starter_why_not_judged),
        Reason::BootFileUnsigned => Text::of(s.starter_why_boot_file_unsigned),
        Reason::BootFileBroken => Text::of(s.starter_why_boot_file_broken),
        Reason::BootFileNotRead => Text::of(s.starter_why_boot_file_not_read),
        Reason::BootFileLayout => Text::of(s.starter_why_boot_file_layout),
        Reason::BootFileRead(p) => Text::fill(s.starter_why_boot_file_read, &[p.as_str()]),
        Reason::BootFileChanged(p) => Text::fill(s.starter_why_boot_file_changed, &[p.as_str()]),
        Reason::BootFileLarge(p) => Text::fill(s.starter_why_boot_file_large, &[p.as_str()]),
        Reason::ReleaseBootFile(f) => {
            let why = match f {
                ReleaseFault::Image => s.secureboot_error_image,
                ReleaseFault::Fat(e) => fat_text(*e, s),
            };
            Text::fill(s.starter_why_release_boot_file, &[why])
        }
        // New on next: an answer the app could not take as one (P9).
        Reason::Adapter => Text::of(s.starter_why_adapter),
    }
}

/// What a stick or image's fault reads as.
fn fault_text(f: &StickFault, s: &Strings) -> Text {
    let bytes = |v: u64| Text::fill(s.starter_why_bytes, &[&Text::num(v)]);
    match f {
        StickFault::Reading(d) => Text::fill(s.starter_fault_reading, &[d.as_str()]),
        StickFault::NoHeader => Text::of(s.starter_fault_no_header),
        StickFault::NotGpt => Text::of(s.starter_fault_not_gpt),
        StickFault::HeaderDamaged => Text::of(s.starter_fault_header_damaged),
        StickFault::HeaderChecksum => Text::of(s.starter_fault_header_checksum),
        StickFault::EntriesDamaged => Text::of(s.starter_fault_entries_damaged),
        StickFault::EntriesPastEnd => Text::of(s.starter_fault_entries_past_end),
        StickFault::EntriesChecksum => Text::of(s.starter_fault_entries_checksum),
        StickFault::Partitions(n) => {
            Text::fill(s.starter_fault_partitions, &[&Text::num(*n as u64)])
        }
        StickFault::BootType => Text::of(s.starter_fault_boot_type),
        StickFault::DataType => Text::of(s.starter_fault_data_type),
        StickFault::BootDamaged => Text::of(s.starter_fault_boot_damaged),
        StickFault::BootSmall { boot, image } => {
            Text::fill(s.starter_fault_boot_small, &[&bytes(*boot), &bytes(*image)])
        }
        StickFault::BootPlace => Text::of(s.starter_fault_boot_place),
        StickFault::DataPlace => Text::of(s.starter_fault_data_place),
        StickFault::BootPastEnd => Text::of(s.starter_fault_boot_past_end),
        StickFault::CardLayout => Text::of(s.starter_fault_card_layout),
        StickFault::NoSerial => Text::of(s.starter_fault_no_serial),
        StickFault::BackupTable => Text::of(s.starter_fault_backup_table),
        StickFault::Name => Text::of(s.starter_fault_name),
    }
}

/// A FAT fault the port mirrors, in `faraday_files::fat_text`'s words.
fn fat_text(e: FatFault, s: &Strings) -> &'static str {
    match e {
        FatFault::Io => s.fat_io,
        FatFault::Fat12 => s.fat_12,
        FatFault::NotFound => s.fat_not_found,
        FatFault::Exists => s.fat_exists,
        FatFault::Full => s.fat_full,
        FatFault::DirFull => s.fat_dir_full,
        FatFault::TooLarge => s.fat_too_large,
        FatFault::NotFat(b) => match b {
            FatBoot::Signature => s.fat_boot_signature,
            FatBoot::SectorSize => s.fat_boot_sector_size,
            FatBoot::ClusterSize => s.fat_boot_cluster_size,
            FatBoot::NoFat => s.fat_boot_no_fat,
            FatBoot::EmptyFat => s.fat_boot_empty_fat,
            FatBoot::FatsLarger => s.fat_boot_fats_larger,
            FatBoot::TooManyClusters => s.fat_boot_too_many_clusters,
            FatBoot::Fat32Root => s.fat_boot_fat32_root,
            FatBoot::Fat16Clusters => s.fat_boot_fat16_clusters,
            FatBoot::Fat16NoRoot => s.fat_boot_fat16_no_root,
            FatBoot::VolumeLarger => s.fat_boot_volume_larger,
            FatBoot::FatSmall => s.fat_boot_fat_small,
            FatBoot::RootOutside => s.fat_boot_root_outside,
        },
        FatFault::Corrupt(f) => match f {
            FatCorrupt::ClusterNumber => s.fat_fault_cluster_number,
            FatCorrupt::ClusterOutside => s.fat_fault_cluster_outside,
            FatCorrupt::Loop => s.fat_fault_loop,
            FatCorrupt::TopFolderLong => s.fat_fault_top_folder_long,
            FatCorrupt::FolderLong => s.fat_fault_folder_long,
            FatCorrupt::FileLonger => s.fat_fault_file_longer,
            FatCorrupt::EmptyRoot => s.fat_fault_empty_root,
            FatCorrupt::Unwritten => s.fat_fault_unwritten,
            FatCorrupt::SharedCluster => s.fat_fault_shared_cluster,
            FatCorrupt::FreeEnd => s.fat_fault_free_end,
            FatCorrupt::HiddenEntries => s.fat_fault_hidden_entries,
        },
        FatFault::Name(n) => match n {
            FatName::Empty => s.fat_name_empty,
            FatName::Long => s.fat_name_long,
            FatName::Ending => s.fat_name_ending,
            FatName::Character => s.fat_name_character,
        },
    }
}
