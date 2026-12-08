//! A tool or test-support crate: writes the test kit's sticks (09 §8; section 10 §6). The backup
//! stick holds what `faraday-backup` writes.
//!
//! The test stick holds, on the network asked ([`network`]: testnet unless another is asked, and
//! an unknown name refused), each test wallet's descriptor and unsigned spend, the cosigner's
//! copy where the wallet has a cosigner, the three test seeds' words, and the test EFI image;
//! on a test network, the test vault too. The backup stick is not written until the backup
//! feature makes a wallet's public files (section 10 §6).

use std::fmt;
use std::io;
use std::path::Path;

use faraday_bip::keys::Network;
use faraday_testkit::{
    KitError, cosigned_on, fingerprint, kits_on, test_efi, test_seeds, test_vault, unsigned,
};

/// The folder under `out` the test stick is written into.
pub const TEST_STICK: &str = "test";

/// A network name the test kit does not know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownNetwork(pub String);

impl fmt::Display for UnknownNetwork {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "no network named {:?}: mainnet, testnet, signet or regtest",
            self.0
        )
    }
}

/// The network the sticks are made on: testnet when none is asked, the network `asked` names
/// when it names one (`mainnet`, `testnet`, `signet`, `regtest`), and refused otherwise, so that a
/// mistyped name never makes a stick on a network nobody chose.
pub fn network(asked: Option<&str>) -> Result<Network, UnknownNetwork> {
    match asked {
        None => Ok(Network::Testnet),
        Some(name) => Network::from_name(name).ok_or_else(|| UnknownNetwork(String::from(name))),
    }
}

/// Every file of the test stick on `network`: its name and bytes.
pub fn test_stick(network: Network) -> Result<Vec<(String, Vec<u8>)>, KitError> {
    let mut files = Vec::new();
    for kit in kits_on(network) {
        files.push((
            format!("{}-wallet.txt", kit.id),
            format!(
                "# {}: test wallet over the dummy test seeds\n{}\n",
                kit.name, kit.descriptor
            )
            .into_bytes(),
        ));
        files.push((format!("{}-unsigned.psbt", kit.id), unsigned(&kit)?));
        if let Some((fp, signed)) = cosigned_on(&kit, network)? {
            files.push((format!("{}-cosigner-{fp}.psbt", kit.id), signed));
        }
    }
    for (n, seed) in test_seeds().iter().enumerate() {
        files.push((
            format!("seed-{}-{}-words.txt", n + 1, fingerprint(n)?),
            format!(
                "# {}: dummy words, typed in Add a key\n{}\n",
                seed.name, seed.words
            )
            .into_bytes(),
        ));
    }
    // The test vault holds the test wallets as the test data makes them, on testnet: a Mainnet
    // stick leaves it out rather than carry wallets of another network.
    if network.coin_type() == 1 {
        files.push((String::from("vault.kdbx"), test_vault()?));
    }
    files.push((String::from("BOOTX64.EFI"), test_efi()));
    Ok(files)
}

/// Writes the test kit's sticks, one folder each, under `out`, on `network`: the test stick into
/// `out/test` ([`TEST_STICK`]). A folder an earlier run wrote loses the files this run no longer
/// makes, so a stick made from it carries this kit alone.
pub fn write(out: &Path, network: Network) -> io::Result<()> {
    let files = test_stick(network).map_err(|e| io::Error::other(e.0))?;
    let dir = out.join(TEST_STICK);
    std::fs::create_dir_all(&dir)?;
    if dir.join("savings-wallet.txt").exists() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_file() && !files.iter().any(|(n, _)| *n == name) {
                std::fs::remove_file(entry.path())?;
            }
        }
    }
    for (name, bytes) in files {
        std::fs::write(dir.join(&name), bytes)?;
    }
    Ok(())
}
