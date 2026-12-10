//! What the operating system's adapter refused with, the one wording of every Starter page that
//! changes the computer or a stick (A45): the port's `Reason` is a kind, and its words are here,
//! from the strings file.

use faraday_port::system::{
    FatBoot, FatCorrupt, FatFault, FatName, InUse, Reason, ReleaseFault, StickFault,
};
use faraday_strings::{Strings, fill};
use faraday_text::Text;

/// What a reason reads as.
#[must_use]
pub fn system_reason_words(r: &Reason, s: &Strings) -> Text {
    Text::of(&reason_string(r, s))
}

/// What a reason reads as, as a string.
fn reason_string(r: &Reason, s: &Strings) -> String {
    let n = |v: u64| v.to_string();
    let bytes = |v: u64| fill(s.starter_why_bytes, &[&v.to_string()]);
    match r {
        Reason::NoWriter => s.starter_no_writer.to_string(),
        Reason::NotCarried => s.starter_why_not_carried.to_string(),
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
            fill(
                s.starter_why_changed,
                &[device.as_str(), serial, &bytes(*size)],
            )
        }
        Reason::InUse(InUse::Mounted(at)) => fill(s.starter_why_mounted, &[at.as_str()]),
        Reason::InUse(InUse::Swap) => s.starter_why_swap.to_string(),
        Reason::InUse(InUse::Held) => s.starter_why_held.to_string(),
        Reason::InUse(InUse::Unchecked) => s.starter_why_unchecked.to_string(),
        Reason::InUse(InUse::System) => s.starter_why_system.to_string(),
        Reason::BootOnly => s.starter_why_boot_only.to_string(),
        Reason::TooSmall { disk, image } => {
            fill(s.starter_why_too_small, &[&bytes(*disk), &bytes(*image)])
        }
        Reason::PayloadSum => s.starter_why_payload_sum.to_string(),
        Reason::ImageChanged { path, sha256 } => fill(
            s.starter_why_image_changed,
            &[path.as_str(), sha256.as_str()],
        ),
        Reason::Gone => s.starter_why_gone.to_string(),
        Reason::Bus(d) => fill(s.starter_why_bus, &[d.as_str()]),
        Reason::Unmounting(d) => fill(s.starter_why_unmounting, &[d.as_str()]),
        Reason::OpenWrite(d) => fill(s.starter_why_open_write, &[d.as_str()]),
        Reason::OpenRead(d) => fill(s.starter_why_open_read, &[d.as_str()]),
        Reason::Device { device, detail } => {
            fill(s.starter_why_device, &[device.as_str(), detail.as_str()])
        }
        Reason::Flush { device, detail } => {
            fill(s.starter_why_flush, &[device.as_str(), detail.as_str()])
        }
        Reason::NotStick { device, fault } => fill(
            s.starter_why_not_stick,
            &[device.as_str(), &fault_text(fault, s)],
        ),
        Reason::NotStickImage(fault) => {
            fill(s.starter_why_not_stick_image, &[&fault_text(fault, s)])
        }
        Reason::BootLarger { image, stick } => {
            fill(s.starter_why_boot_larger, &[&bytes(*image), &bytes(*stick)])
        }
        Reason::BootLabel => s.starter_why_boot_label.to_string(),
        Reason::SectorSize { device, sector } => {
            fill(s.starter_why_sector_size, &[device.as_str(), &n(*sector)])
        }
        Reason::BootShort => s.starter_why_boot_short.to_string(),
        Reason::TableChanged(device) => fill(s.starter_why_table_changed, &[device.as_str()]),
        Reason::ReadingTable(d) => fill(s.starter_why_reading_table, &[d.as_str()]),
        Reason::BackEnds { device, at } => {
            fill(s.starter_why_back_ends, &[device.as_str(), &n(*at)])
        }
        Reason::BackDiffers { device, at } => {
            fill(s.starter_why_back_differs, &[device.as_str(), &n(*at)])
        }
        Reason::BackFailed { device, detail } => fill(
            s.starter_why_back_failed,
            &[device.as_str(), detail.as_str()],
        ),
        Reason::BackSum { device, sha256 } => {
            fill(s.starter_why_back_sum, &[device.as_str(), sha256.as_str()])
        }
        Reason::BootSum { sha256 } => fill(s.starter_why_boot_sum, &[sha256.as_str()]),
        Reason::Random(d) => fill(s.starter_why_random, &[d.as_str()]),
        Reason::SourceRead(d) => fill(s.starter_why_source_read, &[d.as_str()]),
        Reason::WriteFailed(d) => fill(s.starter_why_write_failed, &[d.as_str()]),
        Reason::PayloadChanged => s.starter_why_payload_changed.to_string(),
        Reason::Damaged(d) => fill(s.starter_why_damaged, &[d.as_str()]),
        Reason::Longer(v) => fill(s.starter_why_longer, &[&n(*v)]),
        Reason::Shorter { expected, actual } => {
            fill(s.starter_why_shorter, &[&n(*actual), &n(*expected)])
        }
        Reason::WrongSum(sum) => fill(s.starter_why_wrong_sum, &[sum.as_str()]),
        Reason::NoHome => s.starter_why_no_home.to_string(),
        Reason::File { path, detail } => {
            fill(s.starter_why_file, &[path.as_str(), detail.as_str()])
        }
        Reason::InTheWay { path } => fill(s.starter_why_in_the_way, &[path.as_str()]),
        Reason::Start { path, detail } => {
            fill(s.starter_why_start, &[path.as_str(), detail.as_str()])
        }
        Reason::Restart(d) => fill(s.starter_why_restart, &[d.as_str()]),
        Reason::Missing(program) => fill(s.starter_why_missing, &[program.as_str()]),
        Reason::BootEntry(d) => fill(s.starter_why_boot_entry, &[d.as_str()]),
        Reason::NoStick => s.starter_why_no_stick.to_string(),
        Reason::SameBuild => s.starter_why_same_build.to_string(),
        Reason::Declined => s.starter_why_declined.to_string(),
        Reason::Unsupported => s.starter_why_unsupported.to_string(),
        Reason::NoAdmin => s.starter_why_no_admin.to_string(),
        Reason::Managed(code) => fill(s.starter_why_managed, &[&format!("0x{code:08X}")]),
        Reason::BitLocker { call, code } => fill(
            s.starter_why_bitlocker,
            &[call.as_str(), &format!("0x{code:08X}")],
        ),
        Reason::NotEncrypted => s.starter_why_not_encrypted.to_string(),
        Reason::NotRead => s.starter_why_not_read.to_string(),
        Reason::NoRecoveryKey => s.starter_why_no_recovery_key.to_string(),
        Reason::KeyFolder => s.starter_why_key_folder.to_string(),
        Reason::BootFileOther => s.starter_why_boot_file_other.to_string(),
        Reason::NotJudged => s.starter_why_not_judged.to_string(),
        Reason::BootFileUnsigned => s.starter_why_boot_file_unsigned.to_string(),
        Reason::BootFileBroken => s.starter_why_boot_file_broken.to_string(),
        Reason::BootFileNotRead => s.starter_why_boot_file_not_read.to_string(),
        Reason::BootFileLayout => s.starter_why_boot_file_layout.to_string(),
        Reason::BootFileRead(p) => fill(s.starter_why_boot_file_read, &[p.as_str()]),
        Reason::BootFileChanged(p) => fill(s.starter_why_boot_file_changed, &[p.as_str()]),
        Reason::BootFileLarge(p) => fill(s.starter_why_boot_file_large, &[p.as_str()]),
        Reason::ReleaseBootFile(f) => {
            let why = match f {
                ReleaseFault::Image => s.secureboot_error_image,
                ReleaseFault::Fat(e) => fat_text(*e, s),
            };
            fill(s.starter_why_release_boot_file, &[why])
        }
        // New on next: an answer the app could not take as one (P9).
        Reason::Adapter => s.starter_why_adapter.to_string(),
    }
}

/// What a stick or image's fault reads as.
fn fault_text(f: &StickFault, s: &Strings) -> String {
    let bytes = |v: u64| fill(s.starter_why_bytes, &[&v.to_string()]);
    match f {
        StickFault::Reading(d) => fill(s.starter_fault_reading, &[d.as_str()]),
        StickFault::NoHeader => s.starter_fault_no_header.to_string(),
        StickFault::NotGpt => s.starter_fault_not_gpt.to_string(),
        StickFault::HeaderDamaged => s.starter_fault_header_damaged.to_string(),
        StickFault::HeaderChecksum => s.starter_fault_header_checksum.to_string(),
        StickFault::EntriesDamaged => s.starter_fault_entries_damaged.to_string(),
        StickFault::EntriesPastEnd => s.starter_fault_entries_past_end.to_string(),
        StickFault::EntriesChecksum => s.starter_fault_entries_checksum.to_string(),
        StickFault::Partitions(n) => fill(s.starter_fault_partitions, &[&n.to_string()]),
        StickFault::BootType => s.starter_fault_boot_type.to_string(),
        StickFault::DataType => s.starter_fault_data_type.to_string(),
        StickFault::BootDamaged => s.starter_fault_boot_damaged.to_string(),
        StickFault::BootSmall { boot, image } => {
            fill(s.starter_fault_boot_small, &[&bytes(*boot), &bytes(*image)])
        }
        StickFault::BootPlace => s.starter_fault_boot_place.to_string(),
        StickFault::DataPlace => s.starter_fault_data_place.to_string(),
        StickFault::BootPastEnd => s.starter_fault_boot_past_end.to_string(),
        StickFault::CardLayout => s.starter_fault_card_layout.to_string(),
        StickFault::NoSerial => s.starter_fault_no_serial.to_string(),
        StickFault::BackupTable => s.starter_fault_backup_table.to_string(),
        StickFault::Name => s.starter_fault_name.to_string(),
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
