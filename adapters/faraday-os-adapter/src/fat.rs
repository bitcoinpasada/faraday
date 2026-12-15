//! `faraday_fat::Error` as the port's `FatFault`, variant for variant: the port does not depend
//! on the file system crate (P5), so the adapter that reads a release's FAT maps it.

use faraday_fat::{BadName, Boot, Error, Fault};
use faraday_port::system::{FatBoot, FatCorrupt, FatFault, FatName};

/// The port's fault for the file system's own.
pub(crate) fn fault(e: Error) -> FatFault {
    match e {
        Error::Io => FatFault::Io,
        Error::NotFat(b) => FatFault::NotFat(boot(b)),
        Error::Fat12 => FatFault::Fat12,
        Error::Corrupt(c) => FatFault::Corrupt(corrupt(c)),
        Error::NotFound => FatFault::NotFound,
        Error::Exists => FatFault::Exists,
        Error::Full => FatFault::Full,
        Error::DirFull => FatFault::DirFull,
        Error::Name(n) => FatFault::Name(name(n)),
        Error::TooLarge => FatFault::TooLarge,
    }
}

fn boot(b: Boot) -> FatBoot {
    match b {
        Boot::Signature => FatBoot::Signature,
        Boot::SectorSize => FatBoot::SectorSize,
        Boot::ClusterSize => FatBoot::ClusterSize,
        Boot::NoFat => FatBoot::NoFat,
        Boot::EmptyFat => FatBoot::EmptyFat,
        Boot::FatsLarger => FatBoot::FatsLarger,
        Boot::TooManyClusters => FatBoot::TooManyClusters,
        Boot::Fat32Root => FatBoot::Fat32Root,
        Boot::Fat16Clusters => FatBoot::Fat16Clusters,
        Boot::Fat16NoRoot => FatBoot::Fat16NoRoot,
        Boot::VolumeLarger => FatBoot::VolumeLarger,
        Boot::FatSmall => FatBoot::FatSmall,
        Boot::RootOutside => FatBoot::RootOutside,
    }
}

fn corrupt(c: Fault) -> FatCorrupt {
    match c {
        Fault::ClusterNumber => FatCorrupt::ClusterNumber,
        Fault::ClusterOutside => FatCorrupt::ClusterOutside,
        Fault::Loop => FatCorrupt::Loop,
        Fault::TopFolderLong => FatCorrupt::TopFolderLong,
        Fault::FolderLong => FatCorrupt::FolderLong,
        Fault::FileLonger => FatCorrupt::FileLonger,
        Fault::EmptyRoot => FatCorrupt::EmptyRoot,
        Fault::Unwritten => FatCorrupt::Unwritten,
        Fault::SharedCluster => FatCorrupt::SharedCluster,
        Fault::FreeEnd => FatCorrupt::FreeEnd,
        Fault::HiddenEntries => FatCorrupt::HiddenEntries,
    }
}

fn name(n: BadName) -> FatName {
    match n {
        BadName::Empty => FatName::Empty,
        BadName::Long => FatName::Long,
        BadName::Ending => FatName::Ending,
        BadName::Character => FatName::Character,
    }
}
