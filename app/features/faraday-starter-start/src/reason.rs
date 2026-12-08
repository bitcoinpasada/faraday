//! A reason the operating system's adapter gave, in the app's words (`main`'s `draw::reason_text`
//! and `fault_text`). Each Starter feature that changes the computer or a stick carries this
//! copy; one shared helper belongs in `faraday-present` (named in the Starter's Left list).

use faraday_port::system::{
    FatBoot, FatCorrupt, FatFault, FatName, InUse, Reason, ReleaseFault, StickFault,
};
use faraday_strings::{EN, fill};

/// What a reason reads as.
pub fn reason_text(r: &Reason) -> String {
    let n = |v: u64| v.to_string();
    let bytes = |v: u64| fill(EN.starter_why_bytes, &[&v.to_string()]);
    match r {
        Reason::NoWriter => EN.starter_no_writer.to_string(),
        Reason::NotCarried => EN.starter_why_not_carried.to_string(),
        Reason::Changed {
            device,
            serial,
            size,
        } => {
            let serial = if serial.is_empty() {
                EN.starter_why_no_serial
            } else {
                serial.as_str()
            };
            fill(
                EN.starter_why_changed,
                &[device.as_str(), serial, &bytes(*size)],
            )
        }
        Reason::InUse(InUse::Mounted(at)) => fill(EN.starter_why_mounted, &[at.as_str()]),
        Reason::InUse(InUse::Swap) => EN.starter_why_swap.to_string(),
        Reason::InUse(InUse::Held) => EN.starter_why_held.to_string(),
        Reason::InUse(InUse::Unchecked) => EN.starter_why_unchecked.to_string(),
        Reason::InUse(InUse::System) => EN.starter_why_system.to_string(),
        Reason::BootOnly => EN.starter_why_boot_only.to_string(),
        Reason::TooSmall { disk, image } => {
            fill(EN.starter_why_too_small, &[&bytes(*disk), &bytes(*image)])
        }
        Reason::PayloadSum => EN.starter_why_payload_sum.to_string(),
        Reason::ImageChanged { path, sha256 } => fill(
            EN.starter_why_image_changed,
            &[path.as_str(), sha256.as_str()],
        ),
        Reason::Gone => EN.starter_why_gone.to_string(),
        Reason::Bus(d) => fill(EN.starter_why_bus, &[d.as_str()]),
        Reason::Unmounting(d) => fill(EN.starter_why_unmounting, &[d.as_str()]),
        Reason::OpenWrite(d) => fill(EN.starter_why_open_write, &[d.as_str()]),
        Reason::OpenRead(d) => fill(EN.starter_why_open_read, &[d.as_str()]),
        Reason::Device { device, detail } => {
            fill(EN.starter_why_device, &[device.as_str(), detail.as_str()])
        }
        Reason::Flush { device, detail } => {
            fill(EN.starter_why_flush, &[device.as_str(), detail.as_str()])
        }
        Reason::NotStick { device, fault } => fill(
            EN.starter_why_not_stick,
            &[device.as_str(), &fault_text(fault)],
        ),
        Reason::NotStickImage(fault) => fill(EN.starter_why_not_stick_image, &[&fault_text(fault)]),
        Reason::BootLarger { image, stick } => fill(
            EN.starter_why_boot_larger,
            &[&bytes(*image), &bytes(*stick)],
        ),
        Reason::BootLabel => EN.starter_why_boot_label.to_string(),
        Reason::SectorSize { device, sector } => {
            fill(EN.starter_why_sector_size, &[device.as_str(), &n(*sector)])
        }
        Reason::BootShort => EN.starter_why_boot_short.to_string(),
        Reason::TableChanged(device) => fill(EN.starter_why_table_changed, &[device.as_str()]),
        Reason::ReadingTable(d) => fill(EN.starter_why_reading_table, &[d.as_str()]),
        Reason::BackEnds { device, at } => {
            fill(EN.starter_why_back_ends, &[device.as_str(), &n(*at)])
        }
        Reason::BackDiffers { device, at } => {
            fill(EN.starter_why_back_differs, &[device.as_str(), &n(*at)])
        }
        Reason::BackFailed { device, detail } => fill(
            EN.starter_why_back_failed,
            &[device.as_str(), detail.as_str()],
        ),
        Reason::BackSum { device, sha256 } => {
            fill(EN.starter_why_back_sum, &[device.as_str(), sha256.as_str()])
        }
        Reason::BootSum { sha256 } => fill(EN.starter_why_boot_sum, &[sha256.as_str()]),
        Reason::Random(d) => fill(EN.starter_why_random, &[d.as_str()]),
        Reason::SourceRead(d) => fill(EN.starter_why_source_read, &[d.as_str()]),
        Reason::WriteFailed(d) => fill(EN.starter_why_write_failed, &[d.as_str()]),
        Reason::PayloadChanged => EN.starter_why_payload_changed.to_string(),
        Reason::Damaged(d) => fill(EN.starter_why_damaged, &[d.as_str()]),
        Reason::Longer(v) => fill(EN.starter_why_longer, &[&n(*v)]),
        Reason::Shorter { expected, actual } => {
            fill(EN.starter_why_shorter, &[&n(*actual), &n(*expected)])
        }
        Reason::WrongSum(sum) => fill(EN.starter_why_wrong_sum, &[sum.as_str()]),
        Reason::NoHome => EN.starter_why_no_home.to_string(),
        Reason::File { path, detail } => {
            fill(EN.starter_why_file, &[path.as_str(), detail.as_str()])
        }
        Reason::InTheWay { path } => fill(EN.starter_why_in_the_way, &[path.as_str()]),
        Reason::Start { path, detail } => {
            fill(EN.starter_why_start, &[path.as_str(), detail.as_str()])
        }
        Reason::Restart(d) => fill(EN.starter_why_restart, &[d.as_str()]),
        Reason::Missing(program) => fill(EN.starter_why_missing, &[program.as_str()]),
        Reason::BootEntry(d) => fill(EN.starter_why_boot_entry, &[d.as_str()]),
        Reason::NoStick => EN.starter_why_no_stick.to_string(),
        Reason::SameBuild => EN.starter_why_same_build.to_string(),
        Reason::Declined => EN.starter_why_declined.to_string(),
        Reason::Unsupported => EN.starter_why_unsupported.to_string(),
        Reason::NoAdmin => EN.starter_why_no_admin.to_string(),
        Reason::Managed(code) => fill(EN.starter_why_managed, &[&format!("0x{code:08X}")]),
        Reason::BitLocker { call, code } => fill(
            EN.starter_why_bitlocker,
            &[call.as_str(), &format!("0x{code:08X}")],
        ),
        Reason::NotEncrypted => EN.starter_why_not_encrypted.to_string(),
        Reason::NotRead => EN.starter_why_not_read.to_string(),
        Reason::NoRecoveryKey => EN.starter_why_no_recovery_key.to_string(),
        Reason::KeyFolder => EN.starter_why_key_folder.to_string(),
        Reason::BootFileOther => EN.starter_why_boot_file_other.to_string(),
        Reason::NotJudged => EN.starter_why_not_judged.to_string(),
        Reason::BootFileUnsigned => EN.starter_why_boot_file_unsigned.to_string(),
        Reason::BootFileBroken => EN.starter_why_boot_file_broken.to_string(),
        Reason::BootFileNotRead => EN.starter_why_boot_file_not_read.to_string(),
        Reason::BootFileLayout => EN.starter_why_boot_file_layout.to_string(),
        Reason::BootFileRead(p) => fill(EN.starter_why_boot_file_read, &[p.as_str()]),
        Reason::BootFileChanged(p) => fill(EN.starter_why_boot_file_changed, &[p.as_str()]),
        Reason::BootFileLarge(p) => fill(EN.starter_why_boot_file_large, &[p.as_str()]),
        Reason::ReleaseBootFile(f) => {
            let why = match f {
                ReleaseFault::Image => EN.secureboot_error_image,
                ReleaseFault::Fat(e) => fat_text(*e),
            };
            fill(EN.starter_why_release_boot_file, &[why])
        }
        // New on next: an answer the app could not take as one (P9).
        Reason::Adapter => EN.starter_why_adapter.to_string(),
    }
}

/// What a stick or image's fault reads as.
fn fault_text(f: &StickFault) -> String {
    let bytes = |v: u64| fill(EN.starter_why_bytes, &[&v.to_string()]);
    match f {
        StickFault::Reading(d) => fill(EN.starter_fault_reading, &[d.as_str()]),
        StickFault::NoHeader => EN.starter_fault_no_header.to_string(),
        StickFault::NotGpt => EN.starter_fault_not_gpt.to_string(),
        StickFault::HeaderDamaged => EN.starter_fault_header_damaged.to_string(),
        StickFault::HeaderChecksum => EN.starter_fault_header_checksum.to_string(),
        StickFault::EntriesDamaged => EN.starter_fault_entries_damaged.to_string(),
        StickFault::EntriesPastEnd => EN.starter_fault_entries_past_end.to_string(),
        StickFault::EntriesChecksum => EN.starter_fault_entries_checksum.to_string(),
        StickFault::Partitions(n) => fill(EN.starter_fault_partitions, &[&n.to_string()]),
        StickFault::BootType => EN.starter_fault_boot_type.to_string(),
        StickFault::DataType => EN.starter_fault_data_type.to_string(),
        StickFault::BootDamaged => EN.starter_fault_boot_damaged.to_string(),
        StickFault::BootSmall { boot, image } => fill(
            EN.starter_fault_boot_small,
            &[&bytes(*boot), &bytes(*image)],
        ),
        StickFault::BootPlace => EN.starter_fault_boot_place.to_string(),
        StickFault::DataPlace => EN.starter_fault_data_place.to_string(),
        StickFault::BootPastEnd => EN.starter_fault_boot_past_end.to_string(),
        StickFault::CardLayout => EN.starter_fault_card_layout.to_string(),
        StickFault::NoSerial => EN.starter_fault_no_serial.to_string(),
        StickFault::BackupTable => EN.starter_fault_backup_table.to_string(),
        StickFault::Name => EN.starter_fault_name.to_string(),
    }
}

/// A FAT fault the port mirrors, in `faraday_files::fat_text`'s words.
fn fat_text(e: FatFault) -> &'static str {
    match e {
        FatFault::Io => EN.fat_io,
        FatFault::Fat12 => EN.fat_12,
        FatFault::NotFound => EN.fat_not_found,
        FatFault::Exists => EN.fat_exists,
        FatFault::Full => EN.fat_full,
        FatFault::DirFull => EN.fat_dir_full,
        FatFault::TooLarge => EN.fat_too_large,
        FatFault::NotFat(b) => match b {
            FatBoot::Signature => EN.fat_boot_signature,
            FatBoot::SectorSize => EN.fat_boot_sector_size,
            FatBoot::ClusterSize => EN.fat_boot_cluster_size,
            FatBoot::NoFat => EN.fat_boot_no_fat,
            FatBoot::EmptyFat => EN.fat_boot_empty_fat,
            FatBoot::FatsLarger => EN.fat_boot_fats_larger,
            FatBoot::TooManyClusters => EN.fat_boot_too_many_clusters,
            FatBoot::Fat32Root => EN.fat_boot_fat32_root,
            FatBoot::Fat16Clusters => EN.fat_boot_fat16_clusters,
            FatBoot::Fat16NoRoot => EN.fat_boot_fat16_no_root,
            FatBoot::VolumeLarger => EN.fat_boot_volume_larger,
            FatBoot::FatSmall => EN.fat_boot_fat_small,
            FatBoot::RootOutside => EN.fat_boot_root_outside,
        },
        FatFault::Corrupt(f) => match f {
            FatCorrupt::ClusterNumber => EN.fat_fault_cluster_number,
            FatCorrupt::ClusterOutside => EN.fat_fault_cluster_outside,
            FatCorrupt::Loop => EN.fat_fault_loop,
            FatCorrupt::TopFolderLong => EN.fat_fault_top_folder_long,
            FatCorrupt::FolderLong => EN.fat_fault_folder_long,
            FatCorrupt::FileLonger => EN.fat_fault_file_longer,
            FatCorrupt::EmptyRoot => EN.fat_fault_empty_root,
            FatCorrupt::Unwritten => EN.fat_fault_unwritten,
            FatCorrupt::SharedCluster => EN.fat_fault_shared_cluster,
            FatCorrupt::FreeEnd => EN.fat_fault_free_end,
            FatCorrupt::HiddenEntries => EN.fat_fault_hidden_entries,
        },
        FatFault::Name(n) => match n {
            FatName::Empty => EN.fat_name_empty,
            FatName::Long => EN.fat_name_long,
            FatName::Ending => EN.fat_name_ending,
            FatName::Character => EN.fat_name_character,
        },
    }
}
