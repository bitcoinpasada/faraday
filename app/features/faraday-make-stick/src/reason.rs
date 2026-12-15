//! A reason the operating system's adapter gave, in the app's words (`main`'s `draw::reason_text`
//! and `fault_text`). Each Starter feature that changes the computer or a stick carries this
//! copy (Install's and Start's are the same words); one shared helper belongs in
//! `faraday-present`. This copy builds `Text`, so no heap text holds a path or a device's name.

use faraday_port::Text;
use faraday_port::system::{
    FatBoot, FatCorrupt, FatFault, FatName, InUse, Reason, ReleaseFault, StickFault,
};
use faraday_strings::EN;

/// What a reason reads as.
pub fn reason_text(r: &Reason) -> Text {
    let n = Text::num;
    let bytes = |v: u64| Text::fill(EN.starter_why_bytes, &[&Text::num(v)]);
    match r {
        Reason::NoWriter => Text::of(EN.starter_no_writer),
        Reason::NotCarried => Text::of(EN.starter_why_not_carried),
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
            Text::fill(
                EN.starter_why_changed,
                &[device.as_str(), serial, &bytes(*size)],
            )
        }
        Reason::InUse(InUse::Mounted(at)) => Text::fill(EN.starter_why_mounted, &[at.as_str()]),
        Reason::InUse(InUse::Swap) => Text::of(EN.starter_why_swap),
        Reason::InUse(InUse::Held) => Text::of(EN.starter_why_held),
        Reason::InUse(InUse::Unchecked) => Text::of(EN.starter_why_unchecked),
        Reason::InUse(InUse::System) => Text::of(EN.starter_why_system),
        Reason::BootOnly => Text::of(EN.starter_why_boot_only),
        Reason::TooSmall { disk, image } => {
            Text::fill(EN.starter_why_too_small, &[&bytes(*disk), &bytes(*image)])
        }
        Reason::PayloadSum => Text::of(EN.starter_why_payload_sum),
        Reason::ImageChanged { path, sha256 } => Text::fill(
            EN.starter_why_image_changed,
            &[path.as_str(), sha256.as_str()],
        ),
        Reason::Gone => Text::of(EN.starter_why_gone),
        Reason::Bus(d) => Text::fill(EN.starter_why_bus, &[d.as_str()]),
        Reason::Unmounting(d) => Text::fill(EN.starter_why_unmounting, &[d.as_str()]),
        Reason::OpenWrite(d) => Text::fill(EN.starter_why_open_write, &[d.as_str()]),
        Reason::OpenRead(d) => Text::fill(EN.starter_why_open_read, &[d.as_str()]),
        Reason::Device { device, detail } => {
            Text::fill(EN.starter_why_device, &[device.as_str(), detail.as_str()])
        }
        Reason::Flush { device, detail } => {
            Text::fill(EN.starter_why_flush, &[device.as_str(), detail.as_str()])
        }
        Reason::NotStick { device, fault } => Text::fill(
            EN.starter_why_not_stick,
            &[device.as_str(), &fault_text(fault)],
        ),
        Reason::NotStickImage(fault) => {
            Text::fill(EN.starter_why_not_stick_image, &[&fault_text(fault)])
        }
        Reason::BootLarger { image, stick } => Text::fill(
            EN.starter_why_boot_larger,
            &[&bytes(*image), &bytes(*stick)],
        ),
        Reason::BootLabel => Text::of(EN.starter_why_boot_label),
        Reason::SectorSize { device, sector } => {
            Text::fill(EN.starter_why_sector_size, &[device.as_str(), &n(*sector)])
        }
        Reason::BootShort => Text::of(EN.starter_why_boot_short),
        Reason::TableChanged(device) => {
            Text::fill(EN.starter_why_table_changed, &[device.as_str()])
        }
        Reason::ReadingTable(d) => Text::fill(EN.starter_why_reading_table, &[d.as_str()]),
        Reason::BackEnds { device, at } => {
            Text::fill(EN.starter_why_back_ends, &[device.as_str(), &n(*at)])
        }
        Reason::BackDiffers { device, at } => {
            Text::fill(EN.starter_why_back_differs, &[device.as_str(), &n(*at)])
        }
        Reason::BackFailed { device, detail } => Text::fill(
            EN.starter_why_back_failed,
            &[device.as_str(), detail.as_str()],
        ),
        Reason::BackSum { device, sha256 } => {
            Text::fill(EN.starter_why_back_sum, &[device.as_str(), sha256.as_str()])
        }
        Reason::BootSum { sha256 } => Text::fill(EN.starter_why_boot_sum, &[sha256.as_str()]),
        Reason::Random(d) => Text::fill(EN.starter_why_random, &[d.as_str()]),
        Reason::SourceRead(d) => Text::fill(EN.starter_why_source_read, &[d.as_str()]),
        Reason::WriteFailed(d) => Text::fill(EN.starter_why_write_failed, &[d.as_str()]),
        Reason::PayloadChanged => Text::of(EN.starter_why_payload_changed),
        Reason::Damaged(d) => Text::fill(EN.starter_why_damaged, &[d.as_str()]),
        Reason::Longer(v) => Text::fill(EN.starter_why_longer, &[&n(*v)]),
        Reason::Shorter { expected, actual } => {
            Text::fill(EN.starter_why_shorter, &[&n(*actual), &n(*expected)])
        }
        Reason::WrongSum(sum) => Text::fill(EN.starter_why_wrong_sum, &[sum.as_str()]),
        Reason::NoHome => Text::of(EN.starter_why_no_home),
        Reason::File { path, detail } => {
            Text::fill(EN.starter_why_file, &[path.as_str(), detail.as_str()])
        }
        Reason::InTheWay { path } => Text::fill(EN.starter_why_in_the_way, &[path.as_str()]),
        Reason::Start { path, detail } => {
            Text::fill(EN.starter_why_start, &[path.as_str(), detail.as_str()])
        }
        Reason::Restart(d) => Text::fill(EN.starter_why_restart, &[d.as_str()]),
        Reason::Missing(program) => Text::fill(EN.starter_why_missing, &[program.as_str()]),
        Reason::BootEntry(d) => Text::fill(EN.starter_why_boot_entry, &[d.as_str()]),
        Reason::NoStick => Text::of(EN.starter_why_no_stick),
        Reason::SameBuild => Text::of(EN.starter_why_same_build),
        Reason::Declined => Text::of(EN.starter_why_declined),
        Reason::Unsupported => Text::of(EN.starter_why_unsupported),
        Reason::NoAdmin => Text::of(EN.starter_why_no_admin),
        Reason::Managed(code) => Text::fill(EN.starter_why_managed, &[&error_code(*code)]),
        Reason::BitLocker { call, code } => Text::fill(
            EN.starter_why_bitlocker,
            &[call.as_str(), &error_code(*code)],
        ),
        Reason::NotEncrypted => Text::of(EN.starter_why_not_encrypted),
        Reason::NotRead => Text::of(EN.starter_why_not_read),
        Reason::NoRecoveryKey => Text::of(EN.starter_why_no_recovery_key),
        Reason::KeyFolder => Text::of(EN.starter_why_key_folder),
        Reason::BootFileOther => Text::of(EN.starter_why_boot_file_other),
        Reason::NotJudged => Text::of(EN.starter_why_not_judged),
        Reason::BootFileUnsigned => Text::of(EN.starter_why_boot_file_unsigned),
        Reason::BootFileBroken => Text::of(EN.starter_why_boot_file_broken),
        Reason::BootFileNotRead => Text::of(EN.starter_why_boot_file_not_read),
        Reason::BootFileLayout => Text::of(EN.starter_why_boot_file_layout),
        Reason::BootFileRead(p) => Text::fill(EN.starter_why_boot_file_read, &[p.as_str()]),
        Reason::BootFileChanged(p) => Text::fill(EN.starter_why_boot_file_changed, &[p.as_str()]),
        Reason::BootFileLarge(p) => Text::fill(EN.starter_why_boot_file_large, &[p.as_str()]),
        Reason::ReleaseBootFile(f) => {
            let why = match f {
                ReleaseFault::Image => EN.secureboot_error_image,
                ReleaseFault::Fat(e) => fat_text(*e),
            };
            Text::fill(EN.starter_why_release_boot_file, &[why])
        }
        // New on next: an answer the app could not take as one (P9).
        Reason::Adapter => Text::of(EN.starter_why_adapter),
    }
}

/// A Windows error code as Windows writes it: `0x` and eight upper-case hex digits.
fn error_code(code: u32) -> Text {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut t = Text::with_room(10);
    t.push_str("0x");
    for shift in (0..8).rev() {
        let nibble = (code >> (shift * 4)) & 0xF;
        t.push(char::from(DIGITS[usize::try_from(nibble).unwrap_or(0)]));
    }
    t
}

/// What a stick or image's fault reads as.
fn fault_text(f: &StickFault) -> Text {
    let bytes = |v: u64| Text::fill(EN.starter_why_bytes, &[&Text::num(v)]);
    match f {
        StickFault::Reading(d) => Text::fill(EN.starter_fault_reading, &[d.as_str()]),
        StickFault::NoHeader => Text::of(EN.starter_fault_no_header),
        StickFault::NotGpt => Text::of(EN.starter_fault_not_gpt),
        StickFault::HeaderDamaged => Text::of(EN.starter_fault_header_damaged),
        StickFault::HeaderChecksum => Text::of(EN.starter_fault_header_checksum),
        StickFault::EntriesDamaged => Text::of(EN.starter_fault_entries_damaged),
        StickFault::EntriesPastEnd => Text::of(EN.starter_fault_entries_past_end),
        StickFault::EntriesChecksum => Text::of(EN.starter_fault_entries_checksum),
        StickFault::Partitions(n) => Text::fill(
            EN.starter_fault_partitions,
            &[&Text::num(u64::try_from(*n).unwrap_or(u64::MAX))],
        ),
        StickFault::BootType => Text::of(EN.starter_fault_boot_type),
        StickFault::DataType => Text::of(EN.starter_fault_data_type),
        StickFault::BootDamaged => Text::of(EN.starter_fault_boot_damaged),
        StickFault::BootSmall { boot, image } => Text::fill(
            EN.starter_fault_boot_small,
            &[&bytes(*boot), &bytes(*image)],
        ),
        StickFault::BootPlace => Text::of(EN.starter_fault_boot_place),
        StickFault::DataPlace => Text::of(EN.starter_fault_data_place),
        StickFault::BootPastEnd => Text::of(EN.starter_fault_boot_past_end),
        StickFault::CardLayout => Text::of(EN.starter_fault_card_layout),
        StickFault::NoSerial => Text::of(EN.starter_fault_no_serial),
        StickFault::BackupTable => Text::of(EN.starter_fault_backup_table),
        StickFault::Name => Text::of(EN.starter_fault_name),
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
