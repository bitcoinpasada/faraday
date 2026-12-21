//! A wallet's public files, made from owned public inputs (`main`'s `public_files.rs`): the
//! descriptor, the sheets, the shares and their pictures, the other software's files. The same
//! making serves the files a person asks for one kind at a time and the checklist's; nothing here
//! reads the app. Everything is public: the inputs hold a wallet's public policy and fingerprints
//! and no seed, so there is nothing to wipe at a lock.
//!
//! A multisig config is made only where it rebuilds the wallet, and split sheets only where they
//! rebuild it: otherwise none is written and the toast says so. A wallet with no public files
//! (`blank`, a silent record a loaded key contradicts) makes none. A silent payments wallet whose
//! key waits for its backup (`held`) has no descriptor code, and its sheet is made with `held`.

use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_strings::{EN, fill};

use super::backing::Backing;
use super::kind::PublicFile;
use super::pictures::{Codes, Picture, fits_one_code, pictures};

/// The stem a wallet's public files are named by: its name in lower case, with anything but
/// letters and digits as a hyphen.
#[must_use]
pub fn file_stem(name: &str) -> String {
    name.chars()
        .flat_map(char::to_lowercase)
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// What a wallet's files are made from, owned: its name and policy, the network, the fingerprints
/// its sheet lists, its shape in a few words, its quorum and the slider's setting.
#[derive(Clone, Debug)]
pub struct Inputs {
    name: String,
    policy: WalletPolicy,
    network: Network,
    /// Each key slot's fingerprint, as the wallet sheet lists them.
    slots: Vec<Option<Fingerprint>>,
    /// The wallet's shape in a few words (`Session::shape`).
    shape: String,
    /// `(signatures needed, keys)` for what is split or indexed by key (`Session::quorum_keys`).
    quorum: (usize, usize),
    /// How many keys the shares leave off a sheet, where the backup under way set it.
    omit: Option<usize>,
    /// A silent payments record a loaded key contradicts: it has no public files.
    blank: bool,
    /// A silent payments wallet whose key made here waits for its backup: its "descriptor" is its
    /// address, which no code of it carries.
    held: bool,
    /// A key of the wallet waits for its backup: the pictures the sheet makes say so.
    waits: bool,
}

impl Inputs {
    /// The inputs for the wallet `name` with `policy` on `network`; `slots`, `shape` and `quorum`
    /// are what its sheet lists, `omit` is the backup's setting, `blank` that the wallet has no
    /// public files and `held` that it is a silent payments wallet whose address waits for its
    /// key's backup.
    #[must_use]
    #[expect(
        clippy::too_many_arguments,
        reason = "the one owned bundle a worker is handed: each part is a separate fact of the wallet"
    )]
    pub fn new(
        name: &str,
        policy: WalletPolicy,
        network: Network,
        slots: Vec<Option<Fingerprint>>,
        shape: &str,
        quorum: (usize, usize),
        omit: Option<usize>,
        blank: bool,
        held: bool,
    ) -> Self {
        Self {
            name: name.to_string(),
            policy,
            network,
            slots,
            shape: shape.to_string(),
            quorum,
            omit,
            blank,
            held,
            waits: false,
        }
    }

    /// The same inputs, for pictures that say first to back up before receiving where `waits`.
    pub fn with_waits(mut self, waits: bool) -> Self {
        self.waits = waits;
        self
    }

    /// Whether the pictures say first to back up before receiving.
    pub fn waits(&self) -> bool {
        self.waits
    }

    /// The wallet's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The wallet's policy.
    #[must_use]
    pub fn policy(&self) -> &WalletPolicy {
        &self.policy
    }

    /// The network the files are for.
    #[must_use]
    pub fn network(&self) -> Network {
        self.network
    }

    /// The wallet's shape in a few words.
    #[must_use]
    pub fn shape(&self) -> &str {
        &self.shape
    }

    /// `(signatures needed, keys)` for what is split or indexed by key.
    #[must_use]
    pub fn quorum(&self) -> (usize, usize) {
        self.quorum
    }

    /// How many keys the shares leave off a sheet, where the backup set it.
    #[must_use]
    pub fn omit(&self) -> Option<usize> {
        self.omit
    }

    /// The wallet has no public files.
    #[must_use]
    pub fn blank(&self) -> bool {
        self.blank
    }

    /// Whether the wallet is a silent payments wallet whose key waits for its backup: a
    /// [`PublicFile::DescriptorQr`] press makes nothing, and the caller says "No address to show".
    #[must_use]
    pub fn held(&self) -> bool {
        self.held
    }
}

impl FilesMade {
    /// Every file name the making writes: the files', each picture's, then the account keys'.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.files.iter().map(|(n, _)| n.clone()).collect();
        for p in &self.pictures {
            names.extend(p.codes.names());
        }
        names.extend(self.keys.iter().map(|(n, _)| n.clone()));
        names
    }
}

/// What lets a made file into the Outbox: a sheet's PDF goes as its sheet's text, which the
/// Outbox checks and makes into the PDF; every other file is a wallet's public file.
pub fn sheet_admit(name: &str) -> faraday_kernel::session::PublicFile {
    if name.ends_with(".pdf") {
        faraday_kernel::session::PublicFile::Sheet
    } else {
        faraday_kernel::session::PublicFile::Wallet
    }
}

/// Files made, with what the making said.
#[derive(Debug, Default)]
pub struct FilesMade {
    /// The files, by name, with their bytes (empty bytes where only the names were asked for). A
    /// sheet's PDF (a name ending `.pdf`) holds its sheet's text, which the Outbox makes into the
    /// PDF ([`sheet_admit`]).
    pub files: Vec<(String, Vec<u8>)>,
    /// The pictures the caller draws and writes after `files` (a split share's beside its sheet
    /// and text: the names that start with its file stem).
    pub pictures: Vec<Picture>,
    /// The account key files, by name, with their bytes: made from the keys held, before.
    pub keys: Vec<(String, Vec<u8>)>,
    /// The last toast the making would have said.
    pub toast: Option<String>,
}

/// Costs what [`files`] costs. The files kind `what` makes with their bytes.
pub fn made(c: &Compute, inp: &Inputs, backing: &dyn Backing, what: PublicFile) -> FilesMade {
    files(c, inp, backing, what, true)
}

/// Costs `restore::checked_config` or `sheets_rebuild` per set tried, for the multisig config (2)
/// or the split sheets (4). The toast that refuses `what`: the config or the shares only where
/// they rebuild the wallet. Every way to make files goes through here ([`files`]).
fn refusal(
    c: &Compute,
    inp: &Inputs,
    backing: &dyn Backing,
    what: PublicFile,
) -> Option<&'static str> {
    match what {
        PublicFile::MultisigConfig
            if backing.has_multisig_config()
                && backing.checked_config(c, inp.network).is_none() =>
        {
            Some(EN.backup_config_rebuilds_another)
        }
        PublicFile::SplitShares => {
            let plan = split_plan_of(inp, backing);
            // The check runs whenever the plan yields a share, not only where `splits` says so.
            let any = backing.splits() || plan.iter().any(|row| backing.split_share(row).is_some());
            (any && !backing.sheets_rebuild(c, inp.network, &plan))
                .then_some(EN.backup_sheets_rebuild_another)
        }
        PublicFile::Descriptor
        | PublicFile::MultisigConfig
        | PublicFile::BackupSheet
        | PublicFile::WalletJson
        | PublicFile::Bsms
        | PublicFile::CoreImport
        | PublicFile::DescriptorQr
        | PublicFile::CoreBefore29
        | PublicFile::Electrum
        | PublicFile::Caravan
        | PublicFile::SpecterDiy
        | PublicFile::Wasabi
        | PublicFile::SpecterDiyQr
        | PublicFile::SpDescriptor => None,
    }
}

/// The plan of the shares as the backup under way set it.
fn split_plan_of(inp: &Inputs, backing: &dyn Backing) -> Vec<Vec<usize>> {
    let (m, n) = inp.quorum;
    backing.split_plan(n, m, inp.omit.unwrap_or(m.saturating_sub(1)))
}

/// Costs an address derivation, or `checked_config`. A wallet's public text file `what` (the
/// multisig config where it rebuilds the wallet, BIP 129's record); `None` for any other kind.
pub fn file_text(
    c: &Compute,
    inp: &Inputs,
    backing: &dyn Backing,
    what: PublicFile,
) -> Option<String> {
    match what {
        PublicFile::MultisigConfig => backing.checked_config(c, inp.network),
        PublicFile::Bsms => {
            let first = inp.policy.address_at(c, inp.network, false, 0).ok()?;
            Some(String::from(
                &*faraday_bip::bsms::DescriptorRecord {
                    policy: inp.policy.clone(),
                    paths: ["/0/*", "/1/*"]
                        .iter()
                        .map(|p| p.chars().collect())
                        .collect(),
                    first_address: first.to_string().chars().collect(),
                    network: inp.network,
                }
                .to_text(),
            ))
        }
        PublicFile::Descriptor
        | PublicFile::BackupSheet
        | PublicFile::SplitShares
        | PublicFile::WalletJson
        | PublicFile::CoreImport
        | PublicFile::DescriptorQr
        | PublicFile::CoreBefore29
        | PublicFile::Electrum
        | PublicFile::Caravan
        | PublicFile::SpecterDiy
        | PublicFile::Wasabi
        | PublicFile::SpecterDiyQr
        | PublicFile::SpDescriptor => None,
    }
}

/// Costs what the files cost: [`file_text`], the sheets' text, and for the multisig
/// config or the split sheets what the refusal costs ([`refusal`]: they are made only where they
/// rebuild the wallet, and otherwise none, which the toast says). A wallet's public files `what`,
/// their sheets' text only when `bytes`; the pictures are in [`FilesMade::pictures`] to draw when
/// `bytes`, else their file names are in [`FilesMade::files`] with no bytes, so the names are the same
/// either way ([`FilesMade::names`]).
pub fn files(
    c: &Compute,
    inp: &Inputs,
    backing: &dyn Backing,
    what: PublicFile,
    bytes: bool,
) -> FilesMade {
    if let Some(why) = refusal(c, inp, backing, what) {
        return FilesMade {
            toast: Some(why.to_string()),
            ..FilesMade::default()
        };
    }
    let mut out = FilesMade::default();
    if inp.blank {
        return out;
    }
    let w = &inp.policy;
    let stem = file_stem(&inp.name);
    let files = &mut out.files;
    match what {
        // The blank templates are printed from Faraday Starter: none is made here. The sheets go
        // out as PDFs, ready to print anywhere: they hold nothing secret.
        PublicFile::Descriptor => {
            files.push((
                format!("{stem}-descriptor.txt"),
                format!("{}\n", &*w.to_descriptor_checksummed()).into_bytes(),
            ));
        }
        PublicFile::WalletJson => files.push((
            format!("{stem}-wallet.json"),
            backing.wallet_json().into_bytes(),
        )),
        PublicFile::Bsms => {
            if let Some(record) = file_text(c, inp, backing, PublicFile::Bsms) {
                files.push((format!("{stem}-bsms.txt"), record.into_bytes()));
            }
        }
        PublicFile::CoreImport => files.push((
            format!("{stem}-bitcoin-core.json"),
            faraday_bip::core_import::import_descriptors(
                &w.to_descriptor_checksummed(),
                faraday_bip::core_import::Rescan::Start,
            )
            .into_bytes(),
        )),
        PublicFile::MultisigConfig => {
            if let Some(t) = file_text(c, inp, backing, PublicFile::MultisigConfig) {
                files.push((format!("{stem}-multisig-config.txt"), t.into_bytes()));
            }
        }
        PublicFile::BackupSheet if !bytes => files.push((format!("{stem}-backup.pdf"), Vec::new())),
        // A sheet's PDF goes as its sheet's text: the Outbox makes the PDF from it once it finds
        // the text clean (`PublicFile::Sheet`).
        PublicFile::BackupSheet => {
            let sheet = backing.sheet(c, inp.network, &inp.slots, inp.held);
            files.push((format!("{stem}-backup.pdf"), sheet.into_bytes()));
        }
        PublicFile::SplitShares => {
            let n = inp.quorum.1;
            let plan = split_plan_of(inp, backing);
            for (i, row) in plan.iter().enumerate() {
                if let Some(share) = backing.split_share(row) {
                    // The sheet to print beside each file.
                    let pdf_name = format!("{stem}-share-{}-of-{n}.pdf", i + 1);
                    if !bytes {
                        files.push((pdf_name, Vec::new()));
                    } else {
                        let sheet = backing.sheet_share(i + 1, plan.len(), &share);
                        files.push((pdf_name, sheet.into_bytes()));
                    }
                    files.push((
                        format!("{stem}-share-{}-of-{n}.txt", i + 1),
                        share.into_bytes(),
                    ));
                }
            }
            out.pictures = pictures(inp, backing, PublicFile::SplitShares);
        }
        PublicFile::DescriptorQr | PublicFile::SpecterDiyQr => {
            out.pictures = pictures(inp, backing, what);
        }
        PublicFile::CoreBefore29 => {
            if let Some(t) = faraday_bip::core_import::import_descriptors_pair(w) {
                files.push((
                    format!("{stem}-bitcoin-core-before-29.json"),
                    t.into_bytes(),
                ));
            }
        }
        PublicFile::Electrum => {
            if let Some(t) = faraday_intake::electrum::file(w) {
                files.push((format!("{stem}-electrum.json"), t.into_bytes()));
            }
        }
        PublicFile::Caravan => {
            let net = faraday_intake::wallet::policy_network(w, inp.network).unwrap_or(inp.network);
            if let Some(t) = faraday_intake::caravan::file(&inp.name, w, net) {
                files.push((format!("{stem}-caravan.json"), t.as_bytes().to_vec()));
            }
        }
        PublicFile::SpecterDiy => {
            if let Some(t) = faraday_intake::specter_diy::command(&inp.name, w) {
                files.push((format!("{stem}-specter-diy.txt"), t.into_bytes()));
            }
        }
        PublicFile::Wasabi => {
            if let Some(t) = faraday_intake::single_key::wasabi_file(w) {
                files.push((format!("{stem}-wasabi.json"), t.into_bytes()));
            }
        }
        PublicFile::SpDescriptor => {}
    }
    if !bytes {
        // Names only: each picture's files are named with no bytes, as the removal looks for them.
        for p in std::mem::take(&mut out.pictures) {
            out.files
                .extend(p.codes.names().into_iter().map(|n| (n, Vec::new())));
        }
    }
    out
}

/// The title, the picture's file name and the lines under the code of the wallet's text file
/// `what` as a picture: 2 the multisig config, 6 BIP 129's. `label` is the wallet's label lines
/// (`Faraday::wallet_label`).
#[must_use]
pub fn code_head(name: &str, label: &[String], what: PublicFile) -> (String, String, Vec<String>) {
    let stem = file_stem(name);
    let (title, file) = if what == PublicFile::MultisigConfig {
        (
            fill(EN.code_view_multisig, &[name]),
            format!("{stem}-multisig-config.png"),
        )
    } else {
        (
            fill(EN.code_view_bsms_descriptor, &[name]),
            format!("{stem}-bsms.png"),
        )
    };
    let mut lines = label.to_vec();
    lines.push(EN.code_view_public_watch.to_string());
    (title, file, lines)
}

/// One step of making a set of files, in the order the files go out.
#[derive(Debug)]
pub enum Part {
    /// The files of kind `what` ([`made`]).
    Kind(PublicFile),
    /// The checklist's public file `what`: its labelled `picture` where the form chosen has one,
    /// its text where it has the text or the picture came to nothing; the text's files first,
    /// then the picture.
    Public {
        /// The public file to show.
        what: PublicFile,
        /// Its picture, where the chosen form has one.
        picture: Option<Shown>,
        /// Whether its text is included.
        text: bool,
    },
    /// Files already made (the account keys').
    Ready(Vec<(String, Vec<u8>)>),
}

/// The picture of a public file.
#[derive(Debug)]
pub enum Shown {
    /// The descriptor's code ([`PublicFile::DescriptorQr`]).
    Descriptor,
    /// The code of the wallet's text file `what` (the multisig config or BIP 129's), under
    /// `title`, named `name`, with `lines` beneath it.
    Code {
        /// The public file the code is of.
        what: PublicFile,
        /// The title set under the code.
        title: String,
        /// The name of the picture's file.
        name: String,
        /// The lines set beneath the title.
        lines: Vec<String>,
    },
}

/// Costs what the steps cost. The files of `parts`, in order.
pub fn parts_made(c: &Compute, inp: &Inputs, backing: &dyn Backing, parts: Vec<Part>) -> FilesMade {
    let mut out = FilesMade::default();
    let add = |out: &mut FilesMade, m: FilesMade| {
        out.files.extend(m.files);
        out.pictures.extend(m.pictures);
        out.toast = m.toast.or(out.toast.take());
    };
    for part in parts {
        match part {
            Part::Kind(what) => add(&mut out, made(c, inp, backing, what)),
            Part::Public {
                what,
                picture,
                text,
            } => {
                let mut shown = FilesMade::default();
                match picture {
                    Some(Shown::Descriptor) => {
                        shown = made(c, inp, backing, PublicFile::DescriptorQr);
                    }
                    Some(Shown::Code {
                        what,
                        title,
                        name,
                        lines,
                    }) => {
                        // One static code or none: past version 25 at medium, the text file is
                        // written in its place.
                        shown.pictures.extend(
                            file_text(c, inp, backing, what)
                                .filter(|t| fits_one_code(t))
                                .map(|t| Picture {
                                    title,
                                    lines,
                                    codes: Codes::Whole { name, text: t },
                                }),
                        );
                    }
                    None => {}
                }
                if (shown.files.is_empty() && shown.pictures.is_empty()) || text {
                    add(&mut out, made(c, inp, backing, what));
                }
                add(&mut out, shown);
            }
            Part::Ready(keys) => out.keys.extend(keys),
        }
    }
    out
}

/// What an answer goes on to do once its files are For the stick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    /// A wallet's files of one kind.
    Out,
    /// The backup's checklist opens.
    Checklist,
    /// The checklist's Make the files: the backup's screen is brought up to date with them.
    Files,
}

/// Whether a worker's answer is still applied: dropped where the person is no longer on the
/// screen and sheet they pressed on, where the wallet's id is gone, and, except for
/// [`Then::Out`], where the backup is no longer open for that wallet.
#[must_use]
pub fn answer_kept(same_place: bool, wallet_found: bool, backup_open: bool, then: Then) -> bool {
    same_place && wallet_found && (backup_open || then == Then::Out)
}
