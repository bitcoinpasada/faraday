//! The backup's and the restore's part of a wallet's files, built (`main`'s `wallet_backup` and
//! `restore`): the multisig config Coldcard writes, the split shares and their sheets, the
//! wallet's `.json` and the backup sheet's text. Whether a config or a set of sheets gives the
//! wallet back is the one rule Restore reads them by (`faraday_intake::rebuild`). Everything here
//! is public: the inputs hold a wallet's public policy and fingerprints.

use faraday_bip::keys::{Fingerprint, Network};
use faraday_crypto::work::Compute;
use faraday_intake::rebuild::{self, Rebuilt};
use faraday_text::Text;

use super::Inputs;
use super::backing::Backing;

/// The first line of the multisig config: Coldcard writes it, Sparrow imports the file as
/// "Coldcard Multisig", and SeedSigner knows it by "multisig setup file".
const CONFIG_HEAD: &str = "# Coldcard Multisig setup file (created by Faraday)\n";

/// The first line of a Taproot multisig's split sheet, which Faraday rebuilds as
/// `tr(NUMS, sortedmulti_a(…))`: Coldcard's own config has no Taproot format.
const TAPROOT_HEAD: &str =
    "# Faraday split backup sheet: Taproot multisig, tr(NUMS, sortedmulti_a)\n";

/// A wallet's files as the backup and the restore make them, for the wallet `inp` describes.
pub struct Built<'a> {
    inp: &'a Inputs,
}

impl<'a> Built<'a> {
    /// The backing of the wallet `inp` describes.
    #[must_use]
    pub fn of(inp: &'a Inputs) -> Self {
        Self { inp }
    }

    fn rebuilt_as(&self) -> Option<Rebuilt> {
        rebuild::rebuilt_as(self.inp.policy())
    }

    /// The multisig config, `only` those keys for a split sheet; `None` for a wallet the config
    /// does not rebuild: every coordinator that reads it sorts the keys.
    fn multisig_config(&self, only: Option<&[usize]>) -> Option<String> {
        let Some(Rebuilt::Config(format)) = self.rebuilt_as() else {
            return None;
        };
        Some(self.config(only, format, CONFIG_HEAD))
    }

    fn config(&self, only: Option<&[usize]>, format: &str, head: &str) -> String {
        let (m, n) = self.inp.quorum();
        let mut out = String::from(head);
        if let Some(keep) = only {
            out.push_str(&format!(
                "# Partial: {} of {n} xpubs. Any {m} sheets together rebuild the wallet.\n",
                keep.len()
            ));
        }
        out.push_str(&format!(
            "#\nName: {}\nPolicy: {m} of {n}\nFormat: {format}\n",
            config_name(self.inp.name())
        ));
        for (i, key) in self.inp.policy().keys().iter().enumerate() {
            if only.is_some_and(|keep| !keep.contains(&i)) {
                continue;
            }
            let fp = key
                .fingerprint()
                .map_or_else(|| String::from("00000000"), |f| format!("{f}"));
            let path = key.path().map_or_else(
                || faraday_bip::origin::Path::master().to_string(),
                |p| faraday_bip::origin::Path::from(p).to_string(),
            );
            out.push_str(&format!(
                "\nDerivation: {path}\n{}: {}\n",
                fp.to_uppercase(),
                key.xpub()
            ));
        }
        out
    }
}

/// A name Coldcard accepts: up to twenty printable ASCII characters.
fn sanitize(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(20)
        .collect()
}

/// The name as a `Name:` line of a setup file carries it: sanitized, and without `#`, which
/// Coldcard's reader and Faraday's both read as the start of a comment.
fn config_name(name: &str) -> String {
    sanitize(name).chars().filter(|c| *c != '#').collect()
}

/// A fingerprint as a sheet's `key:` line shows it, dashes where it is not known.
fn fp_of(fp: Option<Fingerprint>) -> String {
    fp.map_or_else(|| String::from("--------"), |f| format!("{f}"))
}

/// Costs what [`Backing::sheets_rebuild`] costs. The split shares of the wallet `inp` describes as
/// a vault keeps them (`docs/BACKUP-FLOW.md` §15.6), `inp`'s number of keys left off each: none
/// where they do not rebuild the wallet, so that none is ever written for another.
#[must_use]
pub fn vault_shares(c: &Compute, inp: &Inputs) -> Vec<faraday_kernel::vaults::ShareText> {
    let built = Built::of(inp);
    let (m, n) = inp.quorum();
    let plan = built.split_plan(n, m, inp.omit().unwrap_or(0));
    if !built.sheets_rebuild(c, inp.network(), &plan) {
        return Vec::new();
    }
    let text = |row: &Vec<usize>| built.split_share(row);
    let Some(texts) = plan.iter().map(text).collect::<Option<Vec<String>>>() else {
        return Vec::new();
    };
    let of = u8::try_from(texts.len()).unwrap_or(u8::MAX);
    texts
        .iter()
        .zip(1..)
        .map(|(text, number)| faraday_kernel::vaults::ShareText {
            text: Text::of(text),
            number,
            of,
            name: Text::of(inp.name()),
            wallet: inp.policy().to_descriptor_checksummed(),
        })
        .collect()
}

impl Backing for Built<'_> {
    fn has_multisig_config(&self) -> bool {
        matches!(self.rebuilt_as(), Some(Rebuilt::Config(_)))
    }

    fn checked_config(&self, c: &Compute, network: Network) -> Option<String> {
        let text = self.multisig_config(None)?;
        rebuild::rebuilds(c, network, self.inp.policy(), core::slice::from_ref(&text))
            .then_some(text)
    }

    fn splits(&self) -> bool {
        rebuild::splits(self.inp.policy())
    }

    fn split_plan(&self, n: usize, m: usize, omit: usize) -> Vec<Vec<usize>> {
        faraday_plan::split_plan(n, m, omit)
    }

    fn sheets_rebuild(&self, c: &Compute, network: Network, plan: &[Vec<usize>]) -> bool {
        let Some(sheets) = plan
            .iter()
            .map(|row| self.split_share(row))
            .collect::<Option<Vec<String>>>()
        else {
            return false;
        };
        rebuild::sheets_rebuild(c, network, self.inp.policy(), self.inp.quorum().0, &sheets)
    }

    /// The JSON file Specter Desktop writes and Sparrow imports ("Specter Desktop" in its list):
    /// a label, the block height to scan from, and the descriptor. Neither carries a character
    /// JSON needs escaped: a descriptor is ASCII without quotes or backslashes, and the label is
    /// sanitized.
    fn wallet_json(&self) -> String {
        let label: String = sanitize(self.inp.name())
            .chars()
            .filter(|c| *c != '"' && *c != '\\')
            .collect();
        format!(
            "{{\n  \"label\": \"{label}\",\n  \"blockheight\": 0,\n  \"descriptor\": \"{}\"\n}}\n",
            &*self.inp.policy().to_descriptor_checksummed()
        )
    }

    /// The sheet file of the wallet's backup page: lines of `field: value` after a first line
    /// naming it, which the Outbox makes into the PDF. A silent payments wallet names its key and
    /// account and lists no receive addresses; `held` says `qr: none`, its address waiting for
    /// its key's backup.
    fn sheet(
        &self,
        c: &Compute,
        network: Network,
        slots: &[Option<Fingerprint>],
        held: bool,
    ) -> String {
        let policy = self.inp.policy();
        let mut out = String::from("faraday-sheet 1\nkind: wallet\n");
        out.push_str(&format!("network: {}\n", network.name()));
        out.push_str(&format!(
            "name: {}\n",
            faraday_intake::wallet::wallet_name(self.inp.name())
        ));
        out.push_str(&format!("shape: {}\n", self.inp.shape()));
        out.push_str(&format!(
            "descriptor: {}\n",
            &*policy.to_descriptor_checksummed()
        ));
        // A silent payments wallet has no keys in its policy: its one slot is the key it was
        // derived from, and the descriptor line is its address.
        if let Some(silent) = policy.silent() {
            if held {
                out.push_str("qr: none\n");
            }
            out.push_str(&format!(
                "key: 1 {} account {}\n",
                fp_of(slots.first().copied().flatten()),
                silent.account
            ));
            return out;
        }
        for (i, (fingerprint, key)) in slots.iter().zip(policy.keys()).enumerate() {
            out.push_str(&format!(
                "key: {} {} {}\n",
                i + 1,
                fp_of(*fingerprint),
                &*key.key_text()
            ));
        }
        out.push_str(&faraday_plan::waits::Waits::of(policy).sheet_lines());
        for (label, change, index) in [
            ("0/0", false, 0),
            ("0/1", false, 1),
            ("0/2", false, 2),
            ("1/0", true, 0),
        ] {
            let address = policy
                .address_at(c, network, change, index)
                .map(|a| a.to_string())
                .unwrap_or_default();
            out.push_str(&format!("address: {label} {address}\n"));
        }
        out
    }

    /// One sheet of a split backup, holding the keys `row` names: the multisig config's lines
    /// for a `wsh` or `sh` multisig; for a Taproot multisig the same lines with `Format: P2TR`.
    fn split_share(&self, row: &[usize]) -> Option<String> {
        match self.rebuilt_as()? {
            Rebuilt::Config(_) => self.multisig_config(Some(row)),
            Rebuilt::Taproot => Some(self.config(Some(row), "P2TR", TAPROOT_HEAD)),
        }
    }

    /// One split sheet as a sheet file to print: which sheet it is, the quorum, and the share's
    /// lines, which its code holds too.
    fn sheet_share(&self, i: usize, of: usize, share: &str) -> String {
        let (m, n) = self.inp.quorum();
        let mut out = String::from("faraday-sheet 1\nkind: share\n");
        out.push_str(&format!(
            "name: {}\n",
            faraday_intake::wallet::wallet_name(self.inp.name())
        ));
        out.push_str(&format!("shape: {}\n", self.inp.shape()));
        out.push_str(&format!("part: {i} of {of}\n"));
        out.push_str(&format!("quorum: {m} of {n}\n"));
        if faraday_plan::waits::Waits::of(self.inp.policy())
            .shortest
            .is_some()
        {
            out.push_str("recovery: yes\n");
        }
        for line in share.lines() {
            out.push_str(&format!("line: {line}\n"));
        }
        out
    }
}
