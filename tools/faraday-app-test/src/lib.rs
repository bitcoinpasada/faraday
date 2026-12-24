//! A tool or test-support crate: the application's test support (09 §8; 07 §2.2): `TestView`,
//! `test_compute`, `Seen`, `seen`, `answer`, `done`, and the helpers an update test needs beside
//! them: `asked`, `changed` and `work`, which open an ask, a change and a job the way the
//! runtime does, since a test outside the application directories may call `into_parts` (A16).

use std::cell::RefCell;

use faraday_atoms::ui::testing::canvas_sized;
use faraday_atoms::{MotionStore, Pointer, Pressed, Theme, Ui};
use faraday_bip::keys::Network;
use faraday_crypto::work::{Compute, Hooks, Work};
use faraday_kernel::shared;
use faraday_kernel::{
    AskFor, ChangeFor, ChangeReply, Clock, Ctx, Effects, Facts, Fx, Job, JobKind, Memo, Message,
    Mode, Modes, Note, Reply, Show, Started, View, ViewOrder, session, vaults,
};
use faraday_keys::Keys;
use faraday_port as port;
use faraday_testkit::{TestSeed, TestWallet};

mod codes;
mod facts;

pub use codes::{CodeReader, Given};

/// What an update test reads of the session: the keys added with `with_key`, which a test reads
/// through `Keys` (`faraday-keys`' own reads). A key or a wallet by id, and the lists, are empty:
/// `KeyId` and `WalletId` are minted by the session owner only, which is not built yet.
struct TestSession {
    keys: Keys,
    seeded: bool,
    answers: usize,
    waiting: Vec<session::WaitingItem>,
    inbox: Vec<session::FileView>,
    /// The files of the Inbox read from a stick, by handle.
    from_stick: Vec<faraday_kernel::FileId>,
    /// What files of the Inbox are to Check a timestamp, by handle.
    timestamps: Vec<(faraday_kernel::FileId, session::TimestampFile)>,
    outbox: Vec<session::FileView>,
    /// The session's wallets: the loaded ones, then the silent payments records.
    wallets: Vec<session::WalletView>,
    edits: faraday_kernel::Edits,
    /// The key the Published words caution waits on (`with_published_key`): the place of its
    /// seed, whether it is a sample and whether it was written online.
    published: Option<(usize, bool, bool)>,
    /// What every loaded key carries of a corrected codex32 string (`with_key_mark`).
    key_mark: Option<session::Mark>,
}

/// The vaults as the Lock sheet reads them: none open, the vaults a sealing Lock cannot seal and
/// how many random answers the seals take.
struct TestVaults {
    open: shared::Empty,
    blocks: Vec<vaults::LockBlock>,
    answers: usize,
    kept: Vec<vaults::KeptIn>,
    kept_on_stick: Vec<vaults::KeptIn>,
    unsealed: Vec<faraday_port::Text>,
    names: Vec<faraday_port::Text>,
    sources: Vec<faraday_kernel::FileId>,
    standings: Vec<vaults::Standing>,
    last: vaults::LastSeal,
    key_files: Vec<faraday_port::Text>,
    nonces: vaults::Nonces,
    shas: Vec<(faraday_kernel::FileId, [u8; 32])>,
}

impl vaults::Read for TestVaults {
    fn open(&self) -> &faraday_keys::vault::OpenVaults {
        vaults::Read::open(&self.open)
    }

    fn current(&self) -> Option<faraday_keys::vault::VaultId> {
        None
    }

    fn edits(&self) -> faraday_kernel::Edits {
        faraday_kernel::Edits::NONE
    }

    fn lock_blocks(&self) -> &[vaults::LockBlock] {
        &self.blocks
    }

    fn seal_answers(&self) -> usize {
        self.answers
    }

    fn kept_in(&self) -> &[vaults::KeptIn] {
        &self.kept
    }

    fn kept_on_stick(&self) -> &[vaults::KeptIn] {
        &self.kept_on_stick
    }

    fn unsealed(&self) -> &[faraday_port::Text] {
        &self.unsealed
    }

    fn open_names(&self) -> &[faraday_port::Text] {
        &self.names
    }

    fn open_sources(&self) -> &[faraday_kernel::FileId] {
        &self.sources
    }

    fn standings(&self) -> &[vaults::Standing] {
        &self.standings
    }

    fn file_sha(&self, file: faraday_kernel::FileId) -> Option<[u8; 32]> {
        self.shas.iter().find(|(f, _)| *f == file).map(|(_, s)| *s)
    }

    fn last_seal(&self) -> vaults::LastSeal {
        self.last
    }

    fn key_files_used(&self) -> &[faraday_port::Text] {
        &self.key_files
    }

    fn nonces(&self) -> vaults::Nonces {
        self.nonces.clone()
    }
}

/// The handle of the published key at seed place `n`: apart from the held keys' (`0..`).
fn published_id(n: usize) -> faraday_kernel::KeyId {
    faraday_kernel::KeyId::minted(1000 + n as u32)
}

impl session::Read for TestSession {
    fn read_from_stick(&self, id: faraday_kernel::FileId) -> bool {
        self.from_stick.contains(&id)
    }

    fn keys(&self) -> &Keys {
        &self.keys
    }

    /// Every loaded key is named by a handle, as the session names them: key `n` is the `n`th
    /// loaded (seeds first, then the passphrase keys). It is `held` where `with_held_key` held it.
    fn key(&self, id: faraday_kernel::KeyId) -> Option<session::KeyView<'_>> {
        if let Some((n, sample, made_online)) = self.published
            && id == published_id(n)
        {
            let info = self.keys.info(n)?;
            return Some(session::KeyView {
                fingerprint: info.fingerprint,
                name: &info.label,
                held: false,
                sample,
                made_online,
            });
        }
        let n = (0..self.keys.len()).find(|n| faraday_kernel::KeyId::minted(*n as u32) == id)?;
        let held = self.waiting.iter().any(|w| match w {
            session::WaitingItem::Held(h) => *h == id,
            session::WaitingItem::Psbt(_) => false,
        });
        let info = self.keys.info(n)?;
        Some(session::KeyView {
            fingerprint: info.fingerprint,
            name: &info.label,
            held,
            sample: false,
            made_online: false,
        })
    }

    fn key_mark(&self, _fp: faraday_bip::keys::Fingerprint) -> Option<session::Mark> {
        self.key_mark
    }

    fn published_pending(&self) -> Option<faraday_kernel::KeyId> {
        self.published.map(|(n, ..)| published_id(n))
    }

    fn wallets(&self) -> &[session::WalletView] {
        &self.wallets
    }

    fn wallet(&self, id: faraday_kernel::WalletId) -> Option<&session::WalletView> {
        self.wallets.iter().find(|w| w.id == id)
    }

    /// The handle of every loaded key.
    fn key_ids(&self) -> Vec<faraday_kernel::KeyId> {
        (0..self.keys.len())
            .map(|n| faraday_kernel::KeyId::minted(n as u32))
            .collect()
    }

    fn waiting(&self) -> &[session::WaitingItem] {
        &self.waiting
    }

    fn inbox(&self) -> &[session::FileView] {
        &self.inbox
    }

    fn timestamp_file(&self, id: faraday_kernel::FileId) -> session::TimestampFile {
        self.timestamps
            .iter()
            .find(|(f, _)| *f == id)
            .map(|(_, told)| *told)
            .unwrap_or_default()
    }

    fn outbox(&self) -> &[session::FileView] {
        &self.outbox
    }

    /// A named file's bytes are its name.
    fn file_sha(&self, id: faraday_kernel::FileId) -> Option<[u8; 32]> {
        let file = self.outbox.iter().find(|f| f.id == id && !f.secret)?;
        Some(faraday_crypto::sha256(file.name.as_bytes()))
    }

    fn seeded(&self) -> bool {
        self.seeded
    }

    fn answers(&self) -> usize {
        self.answers
    }

    fn edits(&self) -> faraday_kernel::Edits {
        self.edits
    }
}

/// A View for a test: an empty or loaded session, vaults and settings, and Facts for a named
/// product (device, Demo, Starter).
pub struct TestView {
    session: Box<dyn session::Read>,
    vaults: Box<dyn vaults::Read>,
    settings: shared::Settings,
    facts: Facts,
    mode: Mode,
    clock: Clock,
    seeds: Vec<TestSeed>,
    /// The keys `with_passphrase_key` added: the seed's place and the passphrase.
    passphrased: Vec<(usize, &'static str)>,
    /// The aezeed words `with_aezeed` has the session hold as Convert's source, read without a
    /// passphrase.
    aezeed: Option<&'static str>,
    /// The SLIP-39 shares `with_slip39_set` has the session hold as Convert's source.
    slip39: Vec<&'static str>,
    /// The codex32 strings of each set `with_codex32_key` loads a key from, after the passphrased.
    codex32: Vec<Vec<&'static str>>,
    /// The words and extension of each Electrum key `with_electrum_key` loads, after the codex32.
    electrum: Vec<(&'static str, &'static str)>,
    /// The seeds `with_key_under` loads with their passphrase alone, after the Electrum keys.
    under: Vec<(TestSeed, &'static str)>,
    seeded: bool,
    answers: usize,
    wallets: Vec<TestWallet>,
    loaded: Vec<TestWallet>,
    /// The ids of the loaded wallets whose Check step was passed here (`WalletView.checked`).
    checked: Vec<&'static str>,
    started: Started,
    held: u32,
    published: Option<(usize, bool, bool)>,
    /// What every loaded key carries of a corrected codex32 string (`with_key_mark`).
    key_mark: Option<session::Mark>,
    outbox: Vec<String>,
    /// The Inbox's files, by name and kind (a test answers the read of one itself).
    inbox: Vec<(String, session::FileKind)>,
    /// What files of the Inbox are to Check a timestamp, by name.
    timestamps: Vec<(String, session::TimestampFile)>,
    /// The names of the files (either box) held as an unprotected secret.
    secret_files: Vec<String>,
    vault_files: Vec<String>,
    /// The silent payments records the session holds as wallets.
    silent: Vec<faraday_bip::silent_wallet::SilentWallet>,
    running: Vec<faraday_kernel::Running>,
    /// What the session's edit count has moved to.
    edits: faraday_kernel::Edits,
    /// The vaults a sealing Lock cannot seal, and the answers the seals take.
    vault_blocks: Vec<vaults::LockBlock>,
    vault_answers: usize,
    /// The open vaults holding changes a seal would write, by name.
    vault_unsealed: Vec<faraday_port::Text>,
    vault_names: Vec<faraday_port::Text>,
    vault_sources: Vec<faraday_kernel::FileId>,
    /// Where each open vault stands, in the order of `vault_names`; none read where empty.
    vault_standings: Vec<vaults::Standing>,
    vault_shas: Vec<(faraday_kernel::FileId, [u8; 32])>,
    vault_last: vaults::LastSeal,
    /// The files chosen as a key file since power-on, by name.
    vault_key_files: Vec<faraday_port::Text>,
    /// The nonce history the vaults lend (`vaults::Read::nonces`).
    vault_nonces: vaults::Nonces,
    /// What an open vault holds of the session: the vault's name, the loaded wallets (by place)
    /// and the keys (by place) it holds a record of.
    vault_holds: Vec<(String, Vec<u32>, Vec<usize>)>,
    /// What an open vault's file on a stick holds, as `vault_holds` says it.
    stick_holds: Vec<(String, Vec<u32>, Vec<usize>)>,
    /// The Inbox's files read from a stick, by name.
    stick_files: Vec<String>,
    /// The loaded wallets that came from a vault, by place: the vault's name.
    from_vault: Vec<(usize, String)>,
}

impl TestView {
    /// The offline device: Mainnet, a stick, no network.
    #[must_use]
    pub fn device() -> Self {
        TestView::on(
            Network::Mainnet,
            facts::device(),
            Mode {
                network: Network::Mainnet,
                practice: false,
                online: false,
                samples: None,
                offered: Modes::new(&[1, 2, 3, 4]),
            },
        )
    }

    /// The offline device on `network`: a session that signs a regtest or testnet PSBT (a key
    /// of the Practice demo is the only one a Practice session takes, so this is not it).
    #[must_use]
    pub fn device_on(network: Network) -> Self {
        TestView::on(
            network,
            facts::device(),
            Mode {
                network,
                practice: false,
                online: false,
                samples: None,
                offered: Modes::new(&[1, 2, 3, 4]),
            },
        )
    }

    /// Practice, Testnet, online.
    #[must_use]
    pub fn demo() -> Self {
        TestView::on(
            Network::Testnet,
            facts::demo(),
            Mode {
                network: Network::Testnet,
                practice: true,
                online: true,
                samples: None,
                offered: Modes::new(&[0, 2, 3, 4]),
            },
        )
    }

    fn on(network: Network, facts: Facts, mode: Mode) -> Self {
        TestView {
            session: Box::new(TestSession {
                keys: Keys::on(network, true),
                seeded: false,
                answers: 0,
                waiting: Vec::new(),
                inbox: Vec::new(),
                from_stick: Vec::new(),
                timestamps: Vec::new(),
                outbox: Vec::new(),
                wallets: Vec::new(),
                edits: faraday_kernel::Edits::NONE,
                published: None,
                key_mark: None,
            }),
            vaults: Box::new(shared::Empty::new()),
            settings: facts::settings(),
            facts,
            mode,
            clock: Clock {
                now_ms: 0,
                unix_secs: 1_790_000_000,
                offset_secs: 0,
                set: false,
                last_input_ms: 0,
                prev_key_ms: 0,
            },
            seeds: Vec::new(),
            aezeed: None,
            slip39: Vec::new(),
            codex32: Vec::new(),
            electrum: Vec::new(),
            under: Vec::new(),
            passphrased: Vec::new(),
            seeded: false,
            answers: 0,
            wallets: Vec::new(),
            loaded: Vec::new(),
            checked: Vec::new(),
            started: Started::Power,
            held: 0,
            published: None,
            key_mark: None,
            outbox: Vec::new(),
            inbox: Vec::new(),
            timestamps: Vec::new(),
            secret_files: Vec::new(),
            vault_files: Vec::new(),
            silent: Vec::new(),
            running: Vec::new(),
            edits: faraday_kernel::Edits::NONE,
            vault_blocks: Vec::new(),
            vault_answers: 0,
            vault_unsealed: Vec::new(),
            vault_names: Vec::new(),
            vault_sources: Vec::new(),
            vault_standings: Vec::new(),
            vault_shas: Vec::new(),
            vault_last: vaults::LastSeal::NONE,
            vault_key_files: Vec::new(),
            vault_nonces: vaults::Nonces::default(),
            vault_holds: Vec::new(),
            stick_holds: Vec::new(),
            stick_files: Vec::new(),
            from_vault: Vec::new(),
        }
    }

    /// The session's edit count moves, as it does for a change nobody is told of (a file
    /// renamed, a backup marked checked): nothing else of the session differs.
    pub fn edit_session(&mut self) {
        self.edits = self.edits.after();
        self.rebuild_session();
    }

    /// The key the words give, added to the session's keys (the session owner's `AddKey` does
    /// the same through `Keys::add_words`, which is not built yet). Panics on words the keys
    /// refuse: a test names its seeds from `faraday-testkit`.
    #[must_use]
    pub fn with_key(mut self, words: TestSeed) -> Self {
        self.seeds.push(words);
        self.rebuild_session();
        self
    }

    /// The words of key `i` (by the place `with_key` added them in) again with `passphrase`, as
    /// a key of their own after the seeds (`Keys::add_with_passphrase`).
    #[must_use]
    pub fn with_passphrase_key(mut self, i: usize, passphrase: &'static str) -> Self {
        self.passphrased.push((i, passphrase));
        self.rebuild_session();
        self
    }

    /// The key the words give with `passphrase`, added after every other key: the words alone are
    /// not loaded (`Keys::add_words_with`).
    #[must_use]
    pub fn with_key_under(mut self, words: TestSeed, passphrase: &'static str) -> Self {
        self.under.push((words, passphrase));
        self.rebuild_session();
        self
    }

    /// The aezeed of these 24 words (no passphrase) held as Convert's source, as the session
    /// owner's read leaves it (`Keys::aezeed_hold`); a published node, so the view is on the test
    /// network. Panics on words the keys refuse.
    #[must_use]
    pub fn with_aezeed(mut self, words: &'static str) -> Self {
        self.aezeed = Some(words);
        self.rebuild_session();
        self
    }

    /// These SLIP-39 shares held as Convert's source, as the session owner's holds leave them
    /// (`Keys::slip39_set_hold`); the view is on the test network, as the published vectors are
    /// samples. Panics on a share the keys refuse.
    #[must_use]
    pub fn with_slip39_set(mut self, shares: &[&'static str]) -> Self {
        self.slip39 = shares.to_vec();
        self.rebuild_session();
        self
    }

    /// The key of these Electrum seed words and extension (`Keys::add_electrum`), as Add a key's
    /// Electrum form loads it: its place is after the codex32 keys. Panics on words the keys
    /// refuse.
    #[must_use]
    pub fn with_electrum_key(mut self, words: &'static str, extension: &'static str) -> Self {
        self.electrum.push((words, extension));
        self.rebuild_session();
        self
    }

    /// The key these codex32 strings recover (exactly the set's threshold of them), loaded with
    /// its set's facts as a set typed in on Add a key leaves it (`Keys::add_codex32`), one more
    /// string made: its place is after the seeds, the passphrased keys and the codex32 keys added
    /// before it. Panics on strings the keys refuse.
    #[must_use]
    pub fn with_codex32_key(mut self, strings: &[&'static str]) -> Self {
        self.codex32.push(strings.to_vec());
        self.rebuild_session();
        self
    }

    /// The session from what the builders added: the seeds' keys, the held keys, the Outbox
    /// files, whatever the order they were called in.
    #[expect(
        clippy::expect_used,
        reason = "test support: a test seed the keys refuse is the test's own mistake"
    )]
    fn rebuild_session(&mut self) {
        let mut keys = Keys::on(self.mode.network, true);
        for seed in &self.seeds {
            keys.add_words(test_compute(), seed.words, seed.name, None)
                .expect("a test seed");
        }
        // The keys of the same words with a passphrase come after the seeds.
        for (i, pass) in &self.passphrased {
            keys.add_with_passphrase(test_compute(), *i, pass, "passphrased")
                .expect("a test passphrase key");
        }
        for set in &self.codex32 {
            let typed: Vec<faraday_bip::codex32::Codex32> = set
                .iter()
                .map(|s| faraday_bip::codex32::Codex32::parse(s).expect("a test string"))
                .collect();
            let more = u8::try_from(typed.len() + 1).expect("a test set's size");
            let work = faraday_keys::WorkSet::given(
                test_compute(),
                &typed,
                faraday_keys::Making::Rest(more),
            )
            .expect("a test set");
            keys.add_codex32(test_compute(), &work, "codex32")
                .expect("a test codex32 key");
        }
        for (words, extension) in &self.electrum {
            keys.add_electrum(test_compute(), words, extension, "electrum")
                .expect("a test Electrum key");
        }
        for (seed, passphrase) in &self.under {
            keys.add_words_with(test_compute(), seed.words, passphrase, seed.name, None)
                .expect("a test seed with a passphrase");
        }
        if let Some(words) = self.aezeed {
            let mut idx = [0u16; faraday_keys::lightning::AEZEED_WORDS];
            for (slot, w) in idx.iter_mut().zip(words.split_whitespace()) {
                *slot = faraday_bip::bip39::Language::English
                    .index_of(w)
                    .expect("a word of the list");
            }
            let read = keys
                .aezeed_seed_job(&idx, Default::default())
                .run(test_compute());
            keys.aezeed_hold(read).expect("a test aezeed");
        }
        for share in &self.slip39 {
            keys.slip39_set_hold(share).expect("a test share");
        }
        assert!(
            self.held as usize <= self.seeds.len() + self.passphrased.len(),
            "a held key is a loaded key: add the seed with `with_key` (or `with_passphrase_key`) first"
        );
        let waiting = (0..self.held)
            .map(|n| session::WaitingItem::Held(faraday_kernel::KeyId::minted(n)))
            .collect();
        let outbox = (0..self.outbox.len())
            .map(|n| session::FileView {
                id: faraday_kernel::FileId::minted(n as u32),
                name: faraday_port::Text::of(&self.outbox[n]),
                kind: if self.vault_files.contains(&self.outbox[n]) {
                    session::FileKind::Vault
                } else {
                    session::FileKind::Psbt
                },
                secret: self.secret_files.contains(&self.outbox[n]),
            })
            .collect();
        let timestamps = self
            .timestamps
            .iter()
            .filter_map(|(name, told)| {
                let (_, n) = self
                    .inbox
                    .iter()
                    .zip(100..)
                    .find(|((of, _), _)| of == name)?;
                Some((faraday_kernel::FileId::minted(n), *told))
            })
            .collect();
        let from_stick = self
            .inbox
            .iter()
            .zip(100..)
            .filter(|((name, _), _)| self.stick_files.contains(name))
            .map(|(_, n)| faraday_kernel::FileId::minted(n))
            .collect();
        let inbox = self
            .inbox
            .iter()
            .zip(100..)
            .map(|((name, kind), n)| session::FileView {
                id: faraday_kernel::FileId::minted(n),
                name: faraday_port::Text::of(name),
                kind: *kind,
                secret: self.secret_files.contains(name),
            })
            .collect();
        let loaded = self
            .loaded
            .iter()
            .enumerate()
            .map(|(n, kit)| session::WalletView {
                id: faraday_kernel::WalletId::minted(n as u32),
                name: faraday_port::Text::of(kit.name),
                policy: faraday_bip::policy::WalletPolicy::parse_any(
                    test_compute(),
                    &kit.descriptor,
                )
                .expect("a test wallet"),
                source: match self.from_vault.iter().find(|(at, _)| *at == n) {
                    Some((_, vault)) => session::WalletSource::Vault(faraday_port::Text::of(vault)),
                    None => session::WalletSource::Named(faraday_port::Text::of(kit.id)),
                },
                checked: self.checked.contains(&kit.id),
                network: self.mode.network,
                ticks: Vec::new(),
            })
            .collect::<Vec<_>>();
        let silent: Vec<session::WalletView> = self
            .silent
            .iter()
            .zip(self.loaded.len() as u32..)
            .map(|(w, n)| session::WalletView {
                id: faraday_kernel::WalletId::minted(n),
                name: faraday_port::Text::of("silent"),
                policy: faraday_bip::policy::WalletPolicy::of_silent(w.clone()),
                source: session::WalletSource::Made,
                checked: false,
                network: w.network,
                ticks: Vec::new(),
            })
            .collect();
        let wallets = loaded.into_iter().chain(silent).collect();
        self.session = Box::new(TestSession {
            keys,
            seeded: self.seeded,
            answers: self.answers,
            waiting,
            inbox,
            from_stick,
            timestamps,
            outbox,
            wallets,
            edits: self.edits,
            published: self.published,
            key_mark: self.key_mark,
        });
        self.rebuild_vaults();
    }

    /// The vaults' reads from what the builders said: the seals' blocks and answers, and what the
    /// vaults hold of the session's wallets and keys.
    fn rebuild_vaults(&mut self) {
        let holding = |holds: &[(String, Vec<u32>, Vec<usize>)]| -> Vec<vaults::KeptIn> {
            let each = holds.iter().flat_map(|(vault, wallets, keys)| {
                let wallets = wallets.iter().map(|n| vaults::KeptIn {
                    of: vaults::KeptOf::Wallet(faraday_kernel::WalletId::minted(*n)),
                    vault: faraday_port::Text::of(vault),
                });
                let keys = keys.iter().filter_map(|k| {
                    Some(vaults::KeptIn {
                        of: vaults::KeptOf::Key(self.session.keys().info(*k)?.id),
                        vault: faraday_port::Text::of(vault),
                    })
                });
                wallets.chain(keys).collect::<Vec<_>>()
            });
            each.collect()
        };
        let kept = holding(&self.vault_holds);
        let kept_on_stick = holding(&self.stick_holds);
        self.vaults = Box::new(TestVaults {
            open: shared::Empty::new(),
            blocks: self.vault_blocks.clone(),
            answers: self.vault_answers,
            kept,
            kept_on_stick,
            unsealed: self.vault_unsealed.clone(),
            names: self.vault_names.clone(),
            sources: self.vault_sources.clone(),
            standings: self.vault_standings.clone(),
            last: self.vault_last,
            key_files: self.vault_key_files.clone(),
            nonces: self.vault_nonces.clone(),
            shas: self.vault_shas.clone(),
        });
    }

    /// The computer the app runs on, as the system adapter reports it (`SystemFacts::computer`).
    #[must_use]
    pub fn with_computer(mut self, computer: faraday_port::system::Computer) -> Self {
        self.facts.system.computer = Some(computer);
        self
    }

    /// The computer lists these disks (`SystemFacts::disks`).
    #[must_use]
    pub fn with_disks(mut self, disks: Vec<faraday_port::system::Disk>) -> Self {
        self.facts.system.disks = disks;
        self
    }

    /// The session's randomness has arrived (`Read::seeded`).
    #[must_use]
    pub fn with_seeded(mut self) -> Self {
        self.seeded = true;
        self.rebuild_session();
        self
    }

    /// The session's pool holds this many random answers (`Read::answers`).
    #[must_use]
    pub fn with_answers(mut self, answers: usize) -> Self {
        self.answers = answers;
        self.rebuild_session();
        self
    }

    /// The nonce history the open vaults lend (`vaults::Read::nonces`; `Nonces::of_entries`).
    #[must_use]
    pub fn with_nonces(mut self, nonces: vaults::Nonces) -> Self {
        self.vault_nonces = nonces;
        self.rebuild_vaults();
        self
    }

    /// The open vaults, by the name each shows (`vaults::Read::open_names`).
    #[must_use]
    pub fn with_open_vaults(mut self, names: &[&str]) -> Self {
        self.vault_names = names.iter().map(|n| faraday_port::Text::of(n)).collect();
        self.vault_sources = (100..)
            .map(faraday_kernel::FileId::minted)
            .take(names.len())
            .collect();
        self.rebuild_vaults();
        self
    }

    /// An open vault named `name`, unlocked from its file in the Outbox (`with_outbox_vault`
    /// first): the only copy there is.
    #[must_use]
    pub fn with_open_vault_from_outbox(mut self, name: &str) -> Self {
        let at = self
            .outbox
            .iter()
            .position(|n| n == name)
            .expect("the vault's file is in the Outbox");
        self.vault_names.push(faraday_port::Text::of(name));
        self.vault_sources
            .push(faraday_kernel::FileId::minted(at as u32));
        self.rebuild_vaults();
        self
    }

    /// Where each open vault stands, in the order they were opened (`vaults::Read::standings`).
    #[must_use]
    pub fn with_vault_standings(mut self, standings: Vec<vaults::Standing>) -> Self {
        self.vault_standings = standings;
        self.rebuild_vaults();
        self
    }

    /// The SHA-256 taken of the vault file `file` of Files (`vaults::Read::file_sha`).
    #[must_use]
    pub fn with_vault_file_sha(mut self, file: faraday_kernel::FileId, sha: [u8; 32]) -> Self {
        self.vault_shas.push((file, sha));
        self.rebuild_vaults();
        self
    }

    /// What the lock before this build did to the vaults (`vaults::Read::last_seal`).
    #[must_use]
    pub fn with_last_seal(mut self, last: vaults::LastSeal) -> Self {
        self.vault_last = last;
        self.rebuild_vaults();
        self
    }

    /// The open vaults holding changes a seal would write, by the name each shows
    /// (`vaults::Read::unsealed`).
    #[must_use]
    pub fn with_unsealed_vaults(mut self, names: &[&str]) -> Self {
        self.vault_unsealed = names.iter().map(|n| faraday_port::Text::of(n)).collect();
        self.rebuild_vaults();
        self
    }

    /// The files chosen as a key file since power-on (`vaults::Read::key_files_used`).
    #[must_use]
    pub fn with_key_files_used(mut self, names: &[&str]) -> Self {
        self.vault_key_files = names.iter().map(|n| faraday_port::Text::of(n)).collect();
        self.rebuild_vaults();
        self
    }

    /// The Lock sheet's reads of the vaults: each of `blocks` is a vault a sealing Lock cannot
    /// seal, and the seals take `answers` of the session's random answers.
    #[must_use]
    pub fn with_vault_seal(mut self, blocks: Vec<vaults::LockBlock>, answers: usize) -> Self {
        self.vault_blocks = blocks;
        self.vault_answers = answers;
        self.rebuild_vaults();
        self
    }

    /// An open vault named `vault` holds a copy of the loaded wallets `wallets` (by the place
    /// they were loaded in) and of the keys `keys` (by the place their seeds were added in).
    #[must_use]
    pub fn with_vault_holding(mut self, vault: &str, wallets: &[u32], keys: &[usize]) -> Self {
        self.vault_holds
            .push((vault.to_owned(), wallets.to_vec(), keys.to_vec()));
        self.rebuild_vaults();
        self
    }

    /// The file of the open vault `vault`, as a stick holds it, has those wallets and keys
    /// (`vaults::Read::kept_on_stick`), named as `with_vault_holding` names them.
    #[must_use]
    pub fn with_stick_holding(mut self, vault: &str, wallets: &[u32], keys: &[usize]) -> Self {
        self.stick_holds
            .push((vault.to_owned(), wallets.to_vec(), keys.to_vec()));
        self.rebuild_vaults();
        self
    }

    /// The Inbox's file `name` (`with_inbox_file`) was read from a stick.
    #[must_use]
    pub fn with_file_from_stick(mut self, name: &str) -> Self {
        self.stick_files.push(name.to_owned());
        self.rebuild_session();
        self
    }

    /// The settings differ from what the boot stick holds, and the person set the time `offset`
    /// seconds from the computer's clock.
    #[must_use]
    pub fn with_unwritten_settings(mut self, offset: i64) -> Self {
        self.settings.differs_from_stick = true;
        self.settings.offset_secs = offset;
        self
    }

    /// The wallet, loaded in the session from the vault named `vault` (`WalletSource::Vault`).
    #[must_use]
    pub fn with_loaded_wallet_from_vault(mut self, kit: TestWallet, vault: &str) -> Self {
        self.from_vault.push((self.loaded.len(), vault.to_owned()));
        self.with_loaded_wallet_inner(kit)
    }

    fn with_loaded_wallet_inner(mut self, kit: TestWallet) -> Self {
        self.loaded.push(kit);
        self.rebuild_session();
        self
    }

    /// A file waits in the Outbox.
    #[must_use]
    pub fn with_outbox_file(self) -> Self {
        self.with_outbox_named("")
    }

    /// A file of this name waits in the Outbox. Its handle is its place among the Outbox's files,
    /// so a test that lists the same name after another file gives it another handle (the file was
    /// replaced).
    #[must_use]
    pub fn with_outbox_named(mut self, name: &str) -> Self {
        self.outbox.push(name.to_string());
        self.rebuild_session();
        self
    }

    /// A vault file waits in the Outbox.
    #[must_use]
    pub fn with_outbox_vault(self, name: &str) -> Self {
        let mut view = self.with_outbox_named(name);
        view.vault_files.push(name.to_string());
        view.rebuild_session();
        view
    }

    /// A file waits in the Inbox: its name and what it reads as. The file's `FileId` is
    /// `FileId::minted(100 + n)` for the `n`th one added; a test answers its `TakeFile` itself.
    #[must_use]
    pub fn with_inbox_file(mut self, name: &str, kind: session::FileKind) -> Self {
        self.inbox.push((name.to_string(), kind));
        self.rebuild_session();
        self
    }

    /// The Inbox's file of this name is `told` to Check a timestamp, as the session tells it from
    /// the file's bytes. Add it before or after the file.
    #[must_use]
    pub fn with_timestamp_file(mut self, name: &str, told: session::TimestampFile) -> Self {
        self.timestamps.push((name.to_string(), told));
        self.rebuild_session();
        self
    }

    /// Any file of this name in either box is held as an unprotected secret. Add it before or
    /// after the file.
    #[must_use]
    pub fn with_secret_file(mut self, name: &str) -> Self {
        self.secret_files.push(name.to_string());
        self.rebuild_session();
        self
    }

    /// The session holds this silent payments record as a wallet: `WalletId::minted(n)` for the
    /// `n`th one added.
    #[must_use]
    pub fn with_silent_wallet(mut self, record: faraday_bip::silent_wallet::SilentWallet) -> Self {
        self.silent.push(record);
        self.rebuild_session();
        self
    }

    /// The next loaded key is held for its backup (`WaitingItem::Held`): the session lists it as
    /// waiting. Panics where no key is left to hold, as the session holds no key it does not have.
    #[must_use]
    pub fn with_held_key(mut self) -> Self {
        self.held += 1;
        self.rebuild_session();
        self
    }

    /// The first key (the first test seed, added if no key is yet) waits on the Published words
    /// caution, as a sample (`sample`) or a key a vault says was written online
    /// (`made_online`); the two are set independently.
    #[must_use]
    pub fn with_published_key(mut self, sample: bool, made_online: bool) -> Self {
        if self.seeds.is_empty() {
            self.seeds.push(faraday_testkit::test_seeds()[0]);
        }
        self.published = Some((0, sample, made_online));
        self.rebuild_session();
        self
    }

    /// Every loaded key's strings went in by a correction that left `mark` (`docs/CODEX32.md` §8.4).
    #[must_use]
    pub fn with_key_mark(mut self, mark: session::Mark) -> Self {
        self.key_mark = Some(mark);
        self.rebuild_session();
        self
    }

    /// What every top state holds, as the runtime merges it into `Facts::holds`.
    #[must_use]
    pub fn with_holds(mut self, holds: faraday_kernel::Holds) -> Self {
        self.facts.holds = holds;
        self
    }

    /// What the top states name that a move would lose and a plain lock carries, as the runtime
    /// merges it into `Facts::lost_by_move`.
    #[must_use]
    pub fn with_lost_by_move(mut self, losses: faraday_kernel::Losses) -> Self {
        self.facts.lost_by_move = losses;
        self
    }

    /// What the top states say of the backups under way, as the runtime collects it into
    /// `Facts::backups`.
    #[must_use]
    pub fn with_backups(mut self, say: impl FnOnce(&mut faraday_kernel::shared::Backups)) -> Self {
        say(&mut self.facts.backups);
        self
    }

    /// Files the top states hold for something under way (a file in a backup), as the runtime
    /// collects them into `Facts::held_files`.
    #[must_use]
    pub fn with_held_files(mut self, names: &[&str]) -> Self {
        for n in names {
            self.facts.held_files.add(n);
        }
        self
    }

    /// The session holds what was made or typed: the runtime's clean marker is down.
    #[must_use]
    pub fn with_unclean(mut self) -> Self {
        self.facts.clean = false;
        self
    }

    /// The last input came at `last_input_ms`.
    #[must_use]
    pub fn with_last_input(mut self, last_input_ms: u64) -> Self {
        self.clock.last_input_ms = last_input_ms;
        self
    }

    /// The settings' idle lock and idle power-off, in minutes (0: never).
    #[must_use]
    pub fn with_idle(mut self, lock_min: u16, off_min: u16) -> Self {
        self.settings.idle_lock_min = lock_min;
        self.settings.idle_off_min = off_min;
        self
    }

    /// A job runs, of `kind`.
    #[must_use]
    pub fn with_running(self, kind: JobKind) -> Self {
        self.with_running_at(kind, 0)
    }

    /// A job runs, of `kind`, with `done` of its count reached.
    #[must_use]
    pub fn with_running_at(mut self, kind: JobKind, done: u32) -> Self {
        self.running.push(faraday_kernel::Running {
            kind,
            began_ms: 0,
            done,
            of: 0,
        });
        self
    }

    /// The wallet, kept for a test to read with `wallets_held`: the session's own list stays
    /// empty until `WalletId` can be minted by test support.
    #[must_use]
    pub fn with_wallet(mut self, kit: TestWallet) -> Self {
        self.wallets.push(kit);
        self
    }

    /// The wallet, loaded in the session: `wallets`, `wallet` and the id a signing is asked for
    /// (the wallet is not checked). Panics on a descriptor the policy refuses: a test names its
    /// wallets from `faraday-testkit`.
    #[must_use]
    pub fn with_loaded_wallet(self, kit: TestWallet) -> Self {
        self.with_loaded_wallet_inner(kit)
    }

    /// The loaded wallet `id` has passed its Check step here (`WalletView.checked`).
    #[must_use]
    pub fn with_checked_wallet(mut self, id: &'static str) -> Self {
        self.checked.push(id);
        self.rebuild_session();
        self
    }

    /// This build of the scope began as `started` says (a lock, a power-on).
    #[must_use]
    pub fn with_started(mut self, started: Started) -> Self {
        self.started = started;
        self
    }

    /// The sticks the adapter lists.
    #[must_use]
    pub fn with_sticks(mut self, sticks: Vec<port::storage::StickInfo>) -> Self {
        self.facts.sticks.attached = !sticks.is_empty();
        self.facts.sticks.listed = sticks;
        self
    }

    /// The disk process lists sticks the kernel no longer shows attached.
    #[must_use]
    pub fn with_sticks_listed(mut self, sticks: Vec<port::storage::StickInfo>) -> Self {
        self.facts.sticks.listed = sticks;
        self
    }

    /// The kernel shows storage attached that the disk process has not listed.
    #[must_use]
    pub fn with_stick_attached(mut self) -> Self {
        self.facts.sticks.attached = true;
        self
    }

    /// The vaults the view reads: the composite's state, or a stand-in holding open vaults.
    #[must_use]
    pub fn with_vaults(mut self, vaults: Box<dyn vaults::Read>) -> Self {
        self.vaults = vaults;
        self
    }

    /// The self-test has passed: a key may be loaded (`may_load_keys`).
    #[must_use]
    pub fn with_selftest_passed(mut self) -> Self {
        self.facts.selftest = faraday_kernel::SelfTest::Passed;
        self
    }

    /// The self-test has failed, naming this check: the frame shows its page alone.
    #[must_use]
    pub fn with_selftest_failed(mut self, check: &'static str) -> Self {
        self.facts.selftest = faraday_kernel::SelfTest::Failed(check);
        self
    }

    /// The samples Practice takes, as the product gives them.
    #[must_use]
    pub fn with_samples(mut self, samples: &'static faraday_kernel::PracticeSamples) -> Self {
        self.mode.samples = Some(samples);
        self
    }

    /// The adapter's clock reads `now_ms`.
    #[must_use]
    pub fn with_now(mut self, now_ms: u64) -> Self {
        self.clock.now_ms = now_ms;
        self
    }

    /// The computer's clock reads `unix_secs` (0: it gives no reading).
    #[must_use]
    pub fn with_unix_secs(mut self, unix_secs: u64) -> Self {
        self.clock.unix_secs = unix_secs;
        self
    }

    /// The computer's clock reads `unix_secs` and was checked here (Set the time), so a date is
    /// kept.
    #[must_use]
    pub fn with_checked_clock(mut self, unix_secs: u64) -> Self {
        self.clock.unix_secs = unix_secs;
        self.clock.set = true;
        self
    }

    /// The display `width` by `height` wide, in the facts.
    #[must_use]
    pub fn with_display(mut self, width: u16, height: u16) -> Self {
        self.facts.display.width = width;
        self.facts.display.height = height;
        self
    }

    /// The display's density, in dots per inch, in the facts.
    #[must_use]
    pub fn with_dpi(mut self, dpi: u16) -> Self {
        self.facts.display.dpi = dpi;
        self
    }

    /// The machine the adapter read at start, changed by `f`.
    #[must_use]
    pub fn with_machine(mut self, f: impl FnOnce(&mut port::event::Machine)) -> Self {
        f(&mut self.facts.machine);
        self
    }

    /// The cameras the adapter lists.
    #[must_use]
    pub fn with_cameras(mut self, cameras: Vec<port::camera::CameraInfo>) -> Self {
        self.facts.cameras = cameras;
        self
    }

    /// With the test `Compute`.
    #[must_use]
    pub fn ctx(&self) -> Ctx<'_> {
        Ctx {
            view: View {
                session: &*self.session,
                vaults: &*self.vaults,
                settings: &self.settings,
                facts: &self.facts,
                mode: self.mode,
                clock: Clock {
                    now_ms: self.clock.now_ms,
                    unix_secs: self.clock.unix_secs,
                    offset_secs: self.clock.offset_secs,
                    set: self.clock.set,
                    last_input_ms: self.clock.last_input_ms,
                    prev_key_ms: self.clock.prev_key_ms,
                }
                .into(),
                running: &self.running,
                started: self.started,
            },
            compute: test_compute(),
            hold: faraday_kernel::HoldLent::none(),
        }
    }

    /// With the test `Compute` and `hold` lent, as the runtime lends the press of a hold held to
    /// its end ([`hold_done`]).
    #[must_use]
    pub fn ctx_holding<'a>(
        &'a self,
        hold: &'a core::cell::Cell<Option<faraday_kernel::HoldDone>>,
    ) -> Ctx<'a> {
        Ctx {
            hold: faraday_kernel::HoldLent::lent(hold),
            ..self.ctx()
        }
    }
}

/// A hold held to its end, for a test of an owner or feature alone: what the runtime lends the
/// dispatch of a completed hold's press (`TestView::ctx_holding`).
#[must_use]
pub fn hold_done() -> core::cell::Cell<Option<faraday_kernel::HoldDone>> {
    core::cell::Cell::new(Some(faraday_kernel::HoldDone::mint()))
}

impl TestView {
    /// Runs `f` with the view and the `Show` a frame would give `present`: the English wording and
    /// a memo of its own, no note up and no refusal kept.
    pub fn showing<R>(&self, f: impl FnOnce(&View<'_>, &Show<'_>) -> R) -> R {
        let memo = Memo::new();
        let ctx = self.ctx();
        let show = Show::new(&faraday_strings::EN, &memo, None, None);
        f(&ctx.view, &show)
    }

    /// The wallets given to `with_wallet`.
    #[must_use]
    pub fn wallets_held(&self) -> &[TestWallet] {
        &self.wallets
    }
}

thread_local! {
    static COUNTED: RefCell<Vec<Work>> = const { RefCell::new(Vec::new()) };
    static PROGRESS: std::cell::Cell<Option<(u32, u32)>> = const { std::cell::Cell::new(None) };
    static COMPUTE: &'static Compute = mint();
}

/// A token whose stop is asked from the start: a mint of this crate's, counting nothing.
#[expect(
    clippy::disallowed_methods,
    reason = "a mint: the test support's own token whose stop was asked, as a lock asks it (R2)"
)]
fn stopped_compute() -> &'static Compute {
    thread_local! {
        static STOPPED: &'static Compute = Box::leak(Box::new(Compute::new(Hooks {
            count: |_| {},
            stop: || true,
            progress: |_, _| {},
        })));
    }
    STOPPED.with(|compute| *compute)
}

fn note(work: Work) {
    COUNTED.with(|counted| counted.borrow_mut().push(work));
}

/// The test token: a mint of this crate's, which counts what it is asked to do by kind.
#[expect(
    clippy::disallowed_methods,
    reason = "a mint: the test support's own token, which counts by kind (R2)"
)]
fn mint() -> &'static Compute {
    Box::leak(Box::new(Compute::new(Hooks {
        count: note,
        stop: || false,
        progress: |done, of| PROGRESS.with(|p| p.set(Some((done, of)))),
    })))
}

/// Minted once per thread (a `Compute` is `!Send`); counts costly work by kind, read with
/// `counted` and cleared with `forget_counts`.
#[must_use]
pub fn test_compute() -> &'static Compute {
    COMPUTE.with(|compute| *compute)
}

/// The costly work the test token on this thread has counted since the last `forget_counts`, in
/// order.
#[must_use]
pub fn counted() -> Vec<Work> {
    COUNTED.with(|counted| counted.borrow().clone())
}

/// The last progress (done, of) this thread's test token was told since the last
/// `forget_counts`.
#[must_use]
pub fn progressed() -> Option<(u32, u32)> {
    PROGRESS.with(std::cell::Cell::get)
}

/// Clears the count and the progress of this thread's test token.
pub fn forget_counts() {
    COUNTED.with(|counted| counted.borrow_mut().clear());
    PROGRESS.with(|p| p.set(None));
}

/// Runs `f` with a `Show` made as the runtime makes one: the English strings, an empty memo and
/// no note on show nor refusal kept, for a test of what `present` draws.
pub fn with_show<R>(f: impl FnOnce(&Show<'_>) -> R) -> R {
    let memo = Memo::new();
    let show = Show::new(&faraday_strings::EN, &memo, None, None);
    f(&show)
}

/// The controls a frame leaves: what `draw` puts on a canvas of `width` by `height` pixels at 160
/// dpi, in the order drawn, with nothing pressed. [`hit_at`] says which a press at a point takes.
pub fn hits_of<A: Pressed>(
    (width, height): (u16, u16),
    draw: impl FnOnce(&mut Ui<'_, A>),
) -> Vec<Hit<A>> {
    let mut c = canvas_sized(160, (width, height));
    let mut store = MotionStore::new();
    let pointer = Pointer {
        at: None,
        down: false,
        focused: None,
        hovered: None,
        pressed: None,
        left: None,
    };
    let mut ui = Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
    draw(&mut ui);
    ui.finish().hits
}

/// The presses `draw` puts on a canvas of `width` by `height` pixels as holds: each is sent only by
/// holding it to its end, never by a lift or a key (04 V31), as the runtime routes them.
pub fn holds_of<A: Pressed>(
    (width, height): (u16, u16),
    draw: impl FnOnce(&mut Ui<'_, A>),
) -> Vec<A> {
    let mut c = canvas_sized(160, (width, height));
    let mut store = MotionStore::new();
    let pointer = Pointer {
        at: None,
        down: false,
        focused: None,
        hovered: None,
        pressed: None,
        left: None,
    };
    let mut ui = Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
    draw(&mut ui);
    ui.finish().holds
}

/// The press a key typed on the keyboard makes on the frame `draw` puts on a canvas of `width` by
/// `height` pixels, as the runtime routes it: to the field typing goes to (`Ui::typing_field`,
/// 04 §12.6.7), through that field's own route. None where no field drawn takes keys.
pub fn typed_press_of<A: Pressed>(
    (width, height): (u16, u16),
    draw: impl FnOnce(&mut Ui<'_, A>),
    typed: faraday_port::event::Typed,
) -> Option<A> {
    let mut c = canvas_sized(160, (width, height));
    let mut store = MotionStore::new();
    let pointer = Pointer {
        at: None,
        down: false,
        focused: None,
        hovered: None,
        pressed: None,
        left: None,
    };
    let mut ui = Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
    draw(&mut ui);
    let (_, keys) = ui.typing_field()?;
    keys.press(typed)
}

/// The lines of text `draw` puts on a canvas of `width` by `height` pixels at 160 dpi, in the
/// order drawn: what a test of an owner's `present` reads of what its model shows.
pub fn texts_of<A: Pressed>(
    (width, height): (u16, u16),
    draw: impl FnOnce(&mut Ui<'_, A>),
) -> Vec<String> {
    let mut c = canvas_sized(160, (width, height));
    let mut store = MotionStore::new();
    let pointer = Pointer {
        at: None,
        down: false,
        focused: None,
        hovered: None,
        pressed: None,
        left: None,
    };
    let mut ui = Ui::new(&mut c, Theme::default(), 1.0, &mut store, &pointer, true);
    draw(&mut ui);
    let _ = ui.finish();
    c.ink()
        .iter()
        .filter_map(|i| match &i.kind {
            faraday_draw::canvas::InkKind::Text { text, .. } => Some(text.as_str().to_string()),
            _ => None,
        })
        .collect()
}

pub use faraday_atoms::{Hit, hit_at};
pub use faraday_testkit::test_seeds;

/// The kind of one effect, for the order an update returned them in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An order to an adapter.
    Order,
    /// A request to an adapter.
    Ask,
    /// A change for a shared owner.
    Change,
    /// The answer to a change.
    Done,
    /// A job the update started.
    Job,
    /// A stop of a job.
    Stop,
    /// A message to the same feature.
    Then,
    /// A message to the parent.
    Out,
    /// A note the update posted.
    Note,
    /// A press the update refused, with the reason it gave.
    Refused,
    /// A withdrawal of notes.
    DropNotes,
    /// An order to the view.
    View,
    /// What the state shows changed at a wall second.
    Shown,
}

/// What an update returned, by kind, in order.
pub struct Seen<M, O> {
    /// The orders to the view the update returned.
    pub orders: Vec<port::Order>,
    /// The requests.
    pub asks: Vec<AskFor<M>>,
    /// The changes for shared owners the update returned.
    pub changes: Vec<ChangeFor<M>>,
    /// The jobs the update started.
    pub jobs: Vec<Job<M>>,
    /// The messages to the same feature.
    pub thens: Vec<M>,
    /// The messages to the parent.
    pub outs: Vec<O>,
    /// The notes the update posted.
    pub notes: Vec<Note>,
    /// A refused message's reason, the kernel's `route` its only giver (A9).
    pub refused: Vec<Note>,
    /// An owner's answers to a change it was given.
    pub dones: Vec<(shared::ChangeId, shared::Done)>,
    /// The jobs asked to stop.
    pub stops: Vec<JobKind>,
    /// What the update asked of the view.
    pub views: Vec<ViewOrder>,
    /// Every effect's kind, in the order the update returned them across the kinds.
    pub order: Vec<Kind>,
}

/// The page of a flow left, as the flow runner does it: the flow's `notice` of `Left`, then its
/// `hide`. The flow keeps what it was given until a lock (A13).
pub fn left<F: faraday_kernel::StepFlow>(flow: &mut F, cx: &Ctx<'_>) -> faraday_kernel::FlowFx<F> {
    let fx = flow.notice(&faraday_kernel::Notice::Left, cx);
    flow.hide();
    fx
}

/// A flow the person ended (a Cancel, Back from its first step), as the flow runner does it:
/// its `owes`, then `discard` and `hide`.
pub fn discarded<F: faraday_kernel::StepFlow>(flow: &mut F) -> faraday_kernel::FlowFx<F> {
    let fx = flow.owes().into_effects();
    flow.discard();
    flow.hide();
    fx
}

/// Sorts the effects an update returned by kind.
#[must_use]
pub fn seen<M: Message, O: Message>(fx: Effects<M, O>) -> Seen<M, O> {
    let mut seen = Seen {
        orders: Vec::new(),
        asks: Vec::new(),
        changes: Vec::new(),
        jobs: Vec::new(),
        thens: Vec::new(),
        outs: Vec::new(),
        notes: Vec::new(),
        refused: Vec::new(),
        dones: Vec::new(),
        stops: Vec::new(),
        views: Vec::new(),
        order: Vec::new(),
    };
    for one in fx.into_list() {
        match one {
            Fx::Order(o) => {
                seen.order.push(Kind::Order);
                seen.orders.push(o);
            }
            Fx::Ask(a) => {
                seen.order.push(Kind::Ask);
                seen.asks.push(a);
            }
            Fx::Change(c) => {
                seen.order.push(Kind::Change);
                seen.changes.push(c);
            }
            Fx::Done(id, d) => {
                seen.order.push(Kind::Done);
                seen.dones.push((id, d));
            }
            Fx::Job(j) => {
                seen.order.push(Kind::Job);
                seen.jobs.push(j);
            }
            Fx::Stop(k) => {
                seen.order.push(Kind::Stop);
                seen.stops.push(k);
            }
            Fx::Then(m) => {
                seen.order.push(Kind::Then);
                seen.thens.push(m);
            }
            Fx::Out(o) => {
                seen.order.push(Kind::Out);
                seen.outs.push(o);
            }
            Fx::Note(n) => {
                seen.order.push(Kind::Note);
                seen.notes.push(n);
            }
            Fx::Refused(n) => {
                seen.order.push(Kind::Refused);
                seen.refused.push(n);
            }
            Fx::DropNotes(_) => seen.order.push(Kind::DropNotes),
            Fx::View(v) => {
                seen.order.push(Kind::View);
                seen.views.push(v);
            }
            Fx::Shown => seen.order.push(Kind::Shown),
        }
    }
    seen
}

/// The request an ask carries and the reply that turns its answer into the asker's message.
#[must_use]
pub fn asked<M: Message>(ask: AskFor<M>) -> (port::Ask, Reply<M>) {
    ask.into_parts()
}

/// The change an owner is given and the reply that turns its `Done` into the asker's message.
#[must_use]
pub fn changed<M: Message>(change: ChangeFor<M>) -> (shared::AnyChange, ChangeReply<M>) {
    change.into_parts()
}

/// A job's work run inline with the test `Compute`: its kind and the message it ends in.
#[must_use]
pub fn work<M: Message>(job: Job<M>) -> (JobKind, M) {
    let parts = job.into_parts();
    let message = (parts.run)(test_compute());
    (parts.kind, message)
}

/// A job's work run inline with a token whose stop was asked, as the runtime does at a lock.
#[must_use]
pub fn work_stopped<M: Message>(job: Job<M>) -> (JobKind, M) {
    let parts = job.into_parts();
    let message = (parts.run)(stopped_compute());
    (parts.kind, message)
}

/// The ticket a feature's `Waiting` gives its `n`th ask (from 1), for a test that drives a parent
/// by messages and answers a child's ask whose reply it does not hold.
#[must_use]
pub fn nth_ticket(n: u32) -> faraday_kernel::Ticket {
    let mut waiting = faraday_kernel::Waiting::default();
    for _ in 1..n {
        let _ = waiting.begin();
    }
    waiting.begin()
}

/// Answers an ask as an adapter would.
#[must_use]
pub fn answer<M: Message>(ask: AskFor<M>, a: port::Answer) -> M {
    let (_request, reply) = ask.into_parts();
    reply(a).0
}

/// Answers a change as an owner would.
#[must_use]
pub fn done<M: Message>(change: ChangeFor<M>, d: shared::Done) -> M {
    let (_change, reply) = change.into_parts();
    reply(d).0
}

/// The line of text a frame's ink record draws highest on the screen (the first of them where
/// several stand level): the top app bar's title, where a product test reads what the bar names.
#[must_use]
pub fn ink_topmost_text(ink: Option<&faraday_draw::canvas::Ink>) -> Option<String> {
    ink?.0
        .iter()
        .filter_map(|i| match &i.kind {
            faraday_draw::canvas::InkKind::Text { text, .. } => Some((i.rect.y, text.as_str())),
            _ => None,
        })
        .min_by_key(|(y, _)| *y)
        .map(|(_, text)| text.to_string())
}

/// The box, in pixels, of the first line of text `text` in a frame's ink record: where a product
/// test reads that a line was drawn.
#[must_use]
pub fn ink_text_at(
    ink: Option<&faraday_draw::canvas::Ink>,
    text: &str,
) -> Option<faraday_draw::geom::Rect> {
    ink?.0.iter().find_map(|i| match &i.kind {
        faraday_draw::canvas::InkKind::Text { text: t, .. } if t.as_str() == text => Some(i.rect),
        _ => None,
    })
}

/// What the ink record drew wholly inside the box (x, y, w, h): its lines of text and the number
/// of icon glyphs.
pub fn ink_in(
    ink: Option<&faraday_draw::canvas::Ink>,
    (x, y, w, h): (i32, i32, i32, i32),
) -> (Vec<String>, usize) {
    let mut texts = Vec::new();
    let mut icons = 0;
    for i in ink.map(|k| k.0.as_slice()).unwrap_or_default() {
        let r = i.rect;
        if r.x < x || r.y < y || r.x + r.w > x + w || r.y + r.h > y + h {
            continue;
        }
        match &i.kind {
            faraday_draw::canvas::InkKind::Text { text, .. } => {
                texts.push(text.as_str().to_string())
            }
            faraday_draw::canvas::InkKind::Icon(_) => icons += 1,
            _ => {}
        }
    }
    (texts, icons)
}

/// The lines of text the ink record drew wholly inside the box (x, y, w, h), each with the colour
/// it was drawn in, written as the colour's debug form: two lines drawn alike read alike, which
/// is how a test tells a lit destination's label from the others'.
pub fn ink_colours_in(
    ink: Option<&faraday_draw::canvas::Ink>,
    (x, y, w, h): (i32, i32, i32, i32),
) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    for i in ink.map(|k| k.0.as_slice()).unwrap_or_default() {
        let r = i.rect;
        if r.x < x || r.y < y || r.x + r.w > x + w || r.y + r.h > y + h {
            continue;
        }
        if let faraday_draw::canvas::InkKind::Text { text, color, .. } = &i.kind {
            lines.push((text.as_str().to_string(), format!("{color:?}")));
        }
    }
    lines
}

/// How many badge dots (no label: the small badge on a destination) the ink record drew inside
/// the box (x, y, w, h), in whole or in part.
pub fn dots_in(
    ink: Option<&faraday_draw::canvas::Ink>,
    (x, y, w, h): (i32, i32, i32, i32),
) -> usize {
    ink.map(|k| k.0.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|i| matches!(i.kind, faraday_draw::canvas::InkKind::Dot))
        .filter(|i| {
            let r = i.rect;
            r.x < x + w && r.x + r.w > x && r.y < y + h && r.y + r.h > y
        })
        .count()
}

/// Where the ink record drew the line of text `text`: x, y, width and height in pixels.
pub fn ink_text_rect(
    ink: Option<&faraday_draw::canvas::Ink>,
    text: &str,
) -> Option<(i32, i32, i32, i32)> {
    ink?.0.iter().find_map(|i| match &i.kind {
        faraday_draw::canvas::InkKind::Text { text: t, .. } if t.as_str() == text => {
            Some((i.rect.x, i.rect.y, i.rect.w, i.rect.h))
        }
        _ => None,
    })
}

pub use faraday_draw::canvas::Ink;

/// The lines of text a frame's ink record notes as cut off at the left or right side of their clip.
#[must_use]
pub fn ink_cut_texts(ink: Option<&faraday_draw::canvas::Ink>) -> Vec<String> {
    ink.map(|ink| {
        ink.0
            .iter()
            .filter_map(|i| match &i.kind {
                faraday_draw::canvas::InkKind::Text {
                    text, cut: true, ..
                } => Some(text.as_str().to_string()),
                _ => None,
            })
            .collect()
    })
    .unwrap_or_default()
}

/// Pairs of lines of text in a frame's ink record whose boxes cross by more than a pixel each
/// way. A line that `under` (the frame before a sheet came up) drew at the same place is skipped:
/// a sheet stands over the page by design.
#[must_use]
pub fn ink_overlapping_texts(
    ink: Option<&faraday_draw::canvas::Ink>,
    under: Option<&faraday_draw::canvas::Ink>,
) -> Vec<(String, String)> {
    let Some(ink) = ink else {
        return Vec::new();
    };
    let lines: Vec<_> = ink
        .0
        .iter()
        .filter(|i| matches!(i.kind, faraday_draw::canvas::InkKind::Text { .. }))
        .filter(|i| under.is_none_or(|u| !u.0.contains(i)))
        .collect();
    let name = |i: &faraday_draw::canvas::Inked| match &i.kind {
        faraday_draw::canvas::InkKind::Text { text, .. } => text.as_str().to_string(),
        _ => String::new(),
    };
    let mut crossed = Vec::new();
    for (n, a) in lines.iter().enumerate() {
        for b in &lines[n + 1..] {
            let w = (a.rect.x + a.rect.w).min(b.rect.x + b.rect.w) - a.rect.x.max(b.rect.x);
            let h = (a.rect.y + a.rect.h).min(b.rect.y + b.rect.h) - a.rect.y.max(b.rect.y);
            if w > 1 && h > 1 {
                crossed.push((name(a), name(b)));
            }
        }
    }
    crossed
}

/// The lines of text a frame's ink record holds, in drawing order: what a product test reads of
/// the screen (`Runtime::seen().ink`).
#[must_use]
pub fn ink_texts(ink: Option<&faraday_draw::canvas::Ink>) -> Vec<String> {
    ink.map(|ink| {
        ink.0
            .iter()
            .filter_map(|i| match &i.kind {
                faraday_draw::canvas::InkKind::Text { text, .. } => Some(text.as_str().to_string()),
                _ => None,
            })
            .collect()
    })
    .unwrap_or_default()
}
