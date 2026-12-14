//! The backup's plan (`docs/BACKUP-FLOW.md` §15 and §17, and `docs/WALLETS.md`
//! §5): the answers a person gives
//! (where the seeds go, how many places keep paper, where the wallet
//! description goes, for which software), the map they draw (what each
//! place keeps on paper and on each of its sticks, each vault, a stick of
//! files and the watch-only software hold), the check computed from it,
//! and the checklist of only what it needs.
//!
//! The check is found the way `wallet_backup::audit` finds what a split
//! achieves: by trying each place lost and each place found, not by
//! trusting arithmetic. Nothing here knows a place's name: names live in
//! the vault alone and are put on screen by the caller.

pub mod age;
pub mod codex32;
mod copies;
mod groups;
pub mod kept;
pub mod question;
pub mod sets;
mod setup_sticks;
pub mod slip39;
pub use groups::REACH_STEPS;
pub mod text;
pub mod waits;
pub mod xor;
use text::fp_code;

pub use text::{at_code, at_read, held_in, renumber_seeds, tag_of, what_code, what_read};

use faraday_crypto::work::Compute;
pub use faraday_forms::{Form as KeyForm, Medium, Writing};

use faraday_strings::EN;
use faraday_text::{Text, text};

/// How many seeds the checklist gives items: each of the copy, codex32,
/// passphrase and Krux-code items is kept for this many seeds. A seed
/// past them has none.
pub const CHECKLIST_SEEDS: usize = 28;

/// The most vaults a plan holds: the checklist gives each vault an item,
/// up to this many. A plan past it is refused.
pub const MAX_VAULTS: usize = 128;

/// The most seeds a plan holds: which seeds are in hand is kept as one
/// 64-bit mask, so a seed past the 64th could never count toward a spend.
/// A plan past it is refused.
pub const MAX_SEEDS: usize = 64;

/// The most sticks a plan holds, which have no item numbers of their own.
pub const MAX_STICKS: usize = 1024;

/// The most places a plan holds.
pub const MAX_PLACES: usize = 1024;

/// The sha-256 or other 32 bytes as lower-case hex.
pub fn hex32(b: &[u8; 32]) -> Text {
    faraday_crypto::hex::encode_string(b)
}

/// 64 hex characters as 32 bytes.
pub fn read_hex32(s: &str) -> Option<[u8; 32]> {
    faraday_crypto::hex::decode_exact(s)
}

thread_local! {
    static MAPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Notes a map of the plan made or a check worked out on this thread: the
/// test counter of costly work reads it through [`maps_counted`].
fn count_map() {
    MAPS.with(|c| c.set(c.get().wrapping_add(1)));
}

/// The maps and checks counted so far on this thread.
pub fn maps_counted() -> u64 {
    MAPS.with(std::cell::Cell::get)
}

/// Which keys each sheet of a split backup carries: sheet `i` carries `d`
/// keys starting at key `i`, wrapping, where `d` is `n` less the keys each
/// sheet leaves off (at most `m − 1`). The split plan.
pub fn split_plan(n: usize, m: usize, omit: usize) -> Vec<Vec<usize>> {
    let max_omit = m.saturating_sub(1).min(n.saturating_sub(1));
    let drop = omit.min(max_omit);
    let d = n - drop;
    (0..n)
        .map(|i| {
            let mut row: Vec<usize> = (0..d).map(|j| (i + j) % n).collect();
            row.sort_unstable();
            row
        })
        .collect()
}

/// Where the seeds go, by row of the seeds question.
pub mod seeds {
    /// On paper, the words by hand.
    pub const WORDS: usize = 0;
    /// On paper, the SeedQR by hand.
    pub const SEEDQR: usize = 1;
    /// Into vaults, a vault per seed unless more are ticked into one.
    pub const VAULT: usize = 2;
    /// As a file, unprotected.
    pub const FILE: usize = 3;
}

/// Where the wallet description goes, by row of its question.
pub mod wallet {
    /// A printed sheet, or share, in each place.
    pub const PAPER: usize = 0;
    /// Into every vault made.
    pub const VAULT: usize = 1;
    /// Into watch-only software.
    pub const SOFTWARE: usize = 2;
    /// As files on a stick.
    pub const FILES: usize = 3;
}

/// The watch-only software, by row of its question.
pub mod software {
    /// Sparrow.
    pub const SPARROW: usize = 0;
    /// Coldcard, Keystone, Passport.
    pub const HARDWARE: usize = 1;
    /// Nunchuk.
    pub const NUNCHUK: usize = 2;
    /// Bitcoin Core.
    pub const CORE: usize = 3;
    /// Not sure: the descriptor, which most read.
    pub const NOT_SURE: usize = 4;
}

/// The form the public files take, by row.
pub mod form {
    /// A QR picture.
    pub const QR: usize = 0;
    /// Text.
    pub const TEXT: usize = 1;
}

/// The plans a backup once started from, kept as plan builders
/// (`docs/BACKUP-FLOW.md` §17.21, F53): The standard way is the plan a new
/// backup opens on; the others are offered nowhere, and are what a saved
/// plan's `preset` line and the tests' plans by presses
/// (`testkit::backup_as`) name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// The standard way (`docs/BACKUP-FLOW.md` §17.6, §17.21 item 12):
    /// paper at one place for a single key, at a place per seed for a
    /// multisig, each holding its seed's words and the whole description;
    /// no SeedQR, no vault, no stick. The board opens on it for a new
    /// plan.
    Standard,
    /// Paper in each place: since §17.21 item 12 the same plan as
    /// [`Preset::Standard`], which a saved plan's `preset 1` named.
    Paper,
    /// Paper, and the seeds and the wallet in the vault.
    PaperVault,
    /// Paper, the vault, and the wallet in watch-only software.
    PaperVaultSoftware,
}

impl Preset {
    /// Every preset, The standard way first.
    pub const ALL: [Preset; 4] = [
        Preset::Standard,
        Preset::Paper,
        Preset::PaperVault,
        Preset::PaperVaultSoftware,
    ];
}

/// One seed of the wallet, as the plan sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seed {
    /// Its fingerprint, or the share's number.
    pub name: Text,
    /// Loaded here from words: it can go on paper, into the vault or a
    /// file. A seed not here is on its own device.
    pub here: bool,
    /// Loaded here with neither words nor a codex32 set (SLIP-39 shares,
    /// a master seed): kept as shares outside the plan, which holds
    /// nothing that restores it. It is not on its own device either, and
    /// counts for no check. Never set with `here`.
    pub shares: bool,
    /// Loaded with a BIP-39 passphrase, which has its own places; for an
    /// Electrum seed, with an extension, which is its passphrase line
    /// (`docs/KEY-FORMS.md` §8.4).
    pub passphrase: bool,
    /// Loaded here from Electrum's seed words: its copy by hand is
    /// Electrum's words on paper (`ew`), never BIP-39 words or a SeedQR
    /// (`docs/KEY-FORMS.md` §8.3, §8.4).
    pub electrum: bool,
}

/// What the plan is for: the wallet's quorum, its seeds, and whether its
/// description splits into shares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    /// Signatures needed.
    pub m: usize,
    /// The ways to spend where `m` alone does not say it (a wallet whose
    /// script lists several): each way is the seeds that must all sign,
    /// as a mask of seed places, and any one way spends. Empty where `m`
    /// seeds of any kind spend.
    pub paths: Vec<u64>,
    /// Keys in the description, which the shares split.
    pub keys: usize,
    /// The seeds, one each.
    pub seeds: Vec<Seed>,
    /// The description splits into shares (a multisig).
    pub splits: bool,
    /// How many vaults were set up before the keys were made
    /// (`docs/BACKUP-FLOW.md` §10.2): the plan has at least this many
    /// vaults to put seeds in, however many seeds there are.
    pub vaults: usize,
    /// The seeds alone do not give this wallet back: an account other
    /// than 0, more keys than distinct seeds, or a wallet that is not one
    /// plain key. Its description is then needed to rebuild it, as for a
    /// multisig.
    pub seed_alone_fails: bool,
    /// The wallet's description is only ever made as a text file, whatever
    /// the form answers say: its QR picture is not made while its key is
    /// held (a silent payments wallet's "descriptor" is its address). The
    /// plan reads the text form in its place; the answers stay as they
    /// were chosen. Derived; saved only in a flow's shape line, so a flow
    /// past its lock keeps the form its files were made in.
    pub text_files: bool,
    /// The wallet is a silent payments wallet, the one whose plan can carry
    /// the mark of a text file written in the picture's place
    /// ([`Tag::PublicText`]): any other plan's text refuses it.
    pub silent: bool,
    /// The sticks already written are being said: a stick whose item the
    /// plan marked as written as the text file ([`Tag::PublicText`]) reads
    /// the text file, the answers staying as chosen. False wherever
    /// anything is made, so the chosen form alone decides the next backup.
    pub said: bool,
}

impl Shape {
    /// Whether seed `i` was loaded from Electrum's seed words.
    pub fn is_electrum(&self, i: usize) -> bool {
        self.seeds.get(i).is_some_and(|s| s.electrum)
    }

    /// Seed `i`'s words by hand: Electrum's for an Electrum seed, else
    /// its BIP-39 words.
    pub fn words(&self, i: usize) -> What {
        if self.is_electrum(i) {
            What::electrum_words(i)
        } else {
            What::words(i)
        }
    }

    /// Rebuilding needs the description, not only the seeds.
    pub fn needs_description(&self) -> bool {
        self.multi() || self.seed_alone_fails
    }

    /// One key whose words are here, with no passphrase, and whose seed
    /// alone gives the wallet back: its Paper only keeps the words alone,
    /// without the wallet sheet (`docs/BACKUP-FLOW.md` §19.1, §19.6).
    pub fn words_alone(&self) -> bool {
        !self.needs_description() && matches!(self.seeds.as_slice(), [s] if s.here && !s.passphrase)
    }

    /// No seed of it is here: nothing to ask about seeds.
    pub fn watch_only(&self) -> bool {
        !self.seeds.iter().any(|s| s.here)
    }

    /// More than one seed signs.
    pub fn multi(&self) -> bool {
        self.seeds.len() > 1
    }

    /// Whether the seeds in `mask` (bit `i` is seed `i`) can sign a spend.
    pub fn spends(&self, mask: u64) -> bool {
        if self.paths.is_empty() {
            mask.count_ones() as usize >= self.m.max(1)
        } else {
            self.paths.iter().any(|&p| p & !mask == 0)
        }
    }

    /// The most seeds a way to spend needs.
    pub fn depth(&self) -> usize {
        self.paths
            .iter()
            .map(|p| p.count_ones() as usize)
            .max()
            .unwrap_or(0)
            .max(self.m)
            .max(1)
    }

    /// The seeds loaded here, by place among the wallet's.
    pub fn here(&self) -> Vec<usize> {
        (0..self.seeds.len())
            .filter(|&i| self.seeds[i].here)
            .collect()
    }

    /// The seeds a vault can hold: those loaded here from words or a
    /// codex32 set, and those kept as shares ([`Seed::shares`]), which a
    /// vault alone holds, as it does any wordless key.
    pub fn vaultable(&self) -> Vec<usize> {
        (0..self.seeds.len())
            .filter(|&i| self.seeds[i].here || self.seeds[i].shares)
            .collect()
    }

    /// No seed of it can go into a vault.
    pub fn nothing_to_vault(&self) -> bool {
        self.vaultable().is_empty()
    }

    /// How many vaults the plan has a section for: one per seed a vault
    /// can hold, and one for the description alone when none is; never
    /// fewer than the vaults set up before the keys.
    pub fn vault_rows(&self) -> usize {
        self.vaultable().len().max(1).max(self.vaults)
    }
}

/// The answers to the plan's questions. Each list is a multi-choice:
/// more than one row may be ticked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answers {
    /// Where the seeds go, by [`seeds`] row.
    pub seeds: [bool; 4],
    /// How many places keep paper.
    pub places: usize,
    /// For a multisig: each place its own share, rather than the whole
    /// wallet sheet.
    pub split: bool,
    /// For vault `v`, which seeds it holds, a flag per seed of the
    /// wallet: one vault per seed loaded here.
    pub vaults: Vec<Vec<bool>>,
    /// For vault `v`, which places keep a stick with it on: a row per
    /// vault of [`Answers::vaults`], at least one.
    pub sticks: Vec<Vec<bool>>,
    /// Where the wallet description goes, by [`wallet`] row.
    pub wallet: [bool; 4],
    /// The watch-only software, by [`software`] row.
    pub software: [bool; 5],
    /// The public files' form, by [`form`] row.
    pub form: [bool; 2],
    /// For each seed with a passphrase, where the passphrase is kept: a
    /// flag per place, then one for the vault. Empty for other seeds.
    pub pass: Vec<Vec<bool>>,
    /// Keys left off each share.
    pub omit: usize,
    /// The map as edited on the wallet's chart (`docs/WALLETS.md` §12):
    /// from the first edit there, the plan itself, which the rest
    /// of the answers no longer spread by rule. `None` while the answers
    /// draw it.
    pub map: Option<Vec<Spot>>,
    /// Places that keep no paper copy of a seed: the place a default
    /// gives a passphrase when every other place keeps a copy of its seed
    /// (`docs/BACKUP-FLOW.md` §10.3).
    pub bare: Vec<usize>,
    /// The board has been opened for changes by **Customize backup**
    /// (§17.6): until then it shows the placement read-only. Kept with
    /// the plan, so a plan customised once reopens customisable.
    pub custom: bool,
    /// The SeedQR copies dropped for the words that stay on the map,
    /// drawn in part (`docs/WALLETS.md` §13), as (place,
    /// seed): each a secret at its place for "One place found", never a
    /// copy that rebuilds, until I destroyed this copy takes it off.
    pub part: Vec<(usize, usize)>,
    /// Each seed kept as codex32 strings: its form (`docs/CODEX32.md`
    /// §9.4).
    pub codex32: Vec<codex32::C32>,
    /// Each seed kept as Seed XOR parts: the set's public facts
    /// (`docs/decisions/F276.md`).
    pub xor: Vec<xor::Xor>,
    /// Each seed's old Seed XOR sets whose parts the plan still keeps
    /// (`docs/decisions/F285.md`), oldest first: the set whole, so a
    /// kept part is named by its fingerprint. At most
    /// [`xor::MAX_OLD_SETS`] a seed, a fingerprint in one of them; a set
    /// with no part on the map is dropped.
    pub xor_old: Vec<xor::Xor>,
    /// Each seed kept as a SLIP-39 set: the set's public facts
    /// (`docs/decisions/F276.md`).
    pub slip39: Vec<slip39::Slip39>,
    /// Each seed's old SLIP-39 sets whose shares the plan still keeps
    /// (`docs/decisions/F293.md`), oldest first: the set whole, so a kept
    /// share is named by its set's identifier. At most
    /// [`xor::MAX_OLD_SETS`] a seed, an identifier in one of them; a set
    /// with no share on the map is dropped.
    pub slip39_old: Vec<slip39::Slip39>,
    /// The codex32 sets of a seed rotated away (**Rotate the set**,
    /// `docs/CODEX32.md` §9.7), each as (seed, threshold, identifier): a
    /// save takes the strings of these sets, and of no other, out of a
    /// vault (§9.5).
    pub rotated: Vec<(usize, u8, [u8; 4])>,
    /// The vaults left out of keeping a copy of the backup plan, by
    /// vault number, ascending: a vault not named here keeps one
    /// (`docs/BACKUP-FLOW.md` §15.7).
    pub unkept: Vec<usize>,
}

impl Default for Answers {
    /// Paper only, in one place, for a wallet not yet known.
    fn default() -> Answers {
        Answers {
            seeds: [true, false, false, false],
            places: 1,
            split: false,
            vaults: Vec::new(),
            sticks: vec![vec![false]],
            wallet: [true, false, false, false],
            software: [false, false, false, false, true],
            form: [true, false],
            pass: Vec::new(),
            omit: 0,
            map: None,
            bare: Vec::new(),
            custom: false,
            part: Vec::new(),
            codex32: Vec::new(),
            xor: Vec::new(),
            xor_old: Vec::new(),
            slip39: Vec::new(),
            slip39_old: Vec::new(),
            rotated: Vec::new(),
            unkept: Vec::new(),
        }
    }
}

impl Answers {
    /// The wallet's defaults: one key, paper words, one place (the most a
    /// single key has, `docs/BACKUP-FLOW.md` §17.19), the sheet there, the descriptor as a QR picture; a multisig, a
    /// place per seed, each with its seed and the whole wallet sheet; no
    /// seed here, no seed on paper. Should the seeds go into vaults, a
    /// vault per seed here, vault `v` holding the `v`th.
    pub fn defaults(shape: &Shape) -> Answers {
        let places = if shape.multi() { shape.seeds.len() } else { 1 };
        let mut a = Answers {
            seeds: [!shape.watch_only(), false, false, false],
            places,
            split: false,
            vaults: shape
                .vaultable()
                .into_iter()
                .map(|i| (0..shape.seeds.len()).map(|j| j == i).collect())
                .chain(
                    (shape.vaultable().len()..shape.vaults).map(|_| vec![false; shape.seeds.len()]),
                )
                .collect(),
            sticks: vec![vec![false; places]; shape.vault_rows()],
            wallet: [true, false, false, false],
            software: [false, false, false, false, true],
            form: [true, false],
            pass: Vec::new(),
            omit: shape.m.saturating_sub(1),
            map: None,
            bare: Vec::new(),
            custom: false,
            part: Vec::new(),
            codex32: Vec::new(),
            xor: Vec::new(),
            xor_old: Vec::new(),
            slip39: Vec::new(),
            slip39_old: Vec::new(),
            rotated: Vec::new(),
            unkept: Vec::new(),
        };
        a.pass = shape
            .seeds
            .iter()
            .map(|s| {
                if s.here && s.passphrase {
                    vec![false; places + 1]
                } else {
                    Vec::new()
                }
            })
            .collect();
        a.place_passphrases(shape);
        a
    }

    /// Costs a map of the plan (through `map`). The board's start
    /// (`docs/BACKUP-FLOW.md` §17.6): one empty place, nothing kept; the
    /// seeds not here on their own devices, as every plan has them. The
    /// rest of the answers are the wallet's defaults, which a preset reads.
    pub fn empty(c: &Compute, shape: &Shape) -> Answers {
        let mut a = Answers::defaults(shape);
        let away: Vec<Spot> = map(c, shape, &a)
            .into_iter()
            .filter(|s| s.at == At::Away)
            .collect();
        let mut m = vec![Spot {
            at: At::Place(0),
            holds: Vec::new(),
        }];
        m.extend(away);
        a.set_map(m);
        a
    }

    /// Whether place `p` keeps a copy of seed `i` in any form: its words
    /// or SeedQR on paper, or the stick of a vault that holds it.
    pub fn seed_at(&self, shape: &Shape, i: usize, p: usize) -> bool {
        self.words_at(shape, p).contains(&i)
            || self
                .vaults_made(shape)
                .into_iter()
                .any(|v| self.stick_at(v, p) && self.vault_seeds(shape, v).contains(&i))
    }

    /// Puts each seed's passphrase at the first place that keeps no copy
    /// of that seed in any form, its vault's stick included; where there
    /// is none, a place is added for it (`docs/BACKUP-FLOW.md` §10.3). A
    /// passphrase the plan already puts somewhere stays.
    pub fn place_passphrases(&mut self, shape: &Shape) {
        self.place_passphrases_up_to(shape, max_places(shape));
    }

    /// [`Answers::place_passphrases`], adding no place past `most`.
    fn place_passphrases_up_to(&mut self, shape: &Shape, most: usize) {
        for i in 0..shape.seeds.len() {
            if !(shape.seeds[i].here && shape.seeds[i].passphrase) {
                continue;
            }
            if self.pass.len() <= i {
                self.pass.resize(i + 1, Vec::new());
            }
            if self.pass[i].is_empty() {
                self.pass[i] = vec![false; self.places + 1];
            }
            if self.pass[i].iter().take(self.places).any(|&b| b) {
                continue;
            }
            let free = (0..self.places).find(|&p| !self.seed_at(shape, i, p));
            // At the most places a plan has (§17.19), the passphrase goes
            // into the vault where the seeds go into one, else beside its
            // seed, which the board warns of.
            let full = self.places >= most;
            if free.is_none() && full {
                let vault = self.seeds[seeds::VAULT];
                let row = &mut self.pass[i];
                match row.last_mut() {
                    Some(v) if vault => *v = true,
                    _ => {
                        if let Some(first) = row.first_mut() {
                            *first = true;
                        }
                    }
                }
                continue;
            }
            let p = match free {
                Some(p) => p,
                None => {
                    let p = self.places;
                    self.set_places(shape, p + 1);
                    // The new place keeps no paper copy.
                    if !self.bare.contains(&p) {
                        self.bare.push(p);
                    }
                    p
                }
            };
            if let Some(slot) = self.pass[i].get_mut(p) {
                *slot = true;
            }
        }
    }

    /// The answers a preset fills in, from the wallet's defaults.
    pub fn preset(shape: &Shape, preset: Preset) -> Answers {
        // A place per key, one for a single key; its passphrase's place is
        // added below, up to two (`docs/BACKUP-FLOW.md` §17.19).
        let base = if shape.multi() { shape.seeds.len() } else { 1 };
        Answers::preset_at(shape, preset, base)
    }

    /// The answers a preset fills in over `base` places: [`Answers::preset`]
    /// at a place per key, or as a plan saved before plans kept at most one
    /// place per key had it (two for a single key).
    pub fn preset_at(shape: &Shape, preset: Preset, base: usize) -> Answers {
        let mut a = Answers::defaults(shape);
        // The passphrase's own place is found again below, once the
        // vault's stick has its place.
        if a.places != base {
            a.set_places(shape, base);
        }
        a.bare.clear();
        // The words on paper and no SeedQR, The standard way too: a SeedQR
        // is added on the board (`docs/BACKUP-FLOW.md` §17.21 item 12).
        if !matches!(preset, Preset::Paper | Preset::Standard) {
            a.seeds[seeds::VAULT] = !shape.nothing_to_vault();
            a.wallet[wallet::VAULT] = true;
            a.place_new_sticks(shape, &[]);
        }
        if preset == Preset::PaperVaultSoftware {
            a.wallet[wallet::SOFTWARE] = true;
        }
        // The passphrase's place keeps no copy of its seed, the vault's
        // stick included.
        for row in a.pass.iter_mut().filter(|r| !r.is_empty()) {
            row.iter_mut().for_each(|b| *b = false);
        }
        // A plan over more places than one per key is one saved before
        // (§17.19): its passphrase finds a place as it did then.
        let most = if base > max_places(shape) {
            usize::MAX
        } else {
            max_places(shape)
        };
        a.place_passphrases_up_to(shape, most);
        a
    }

    /// Brings answers made for a wallet's keys-to-be to the shape it turned
    /// out to have: a seed not loaded here is in no vault and keeps no
    /// passphrase, a vault left holding no seed here goes, and a key that
    /// has a row for it (`docs/BACKUP-FLOW.md` §10.2). Nothing is placed:
    /// a default puts a passphrase apart at preset time only, and a plan
    /// the person made keeps its places. Returns, for each vault of the
    /// refitted answers, the vault it was (`usize::MAX` for one added), so
    /// that what is kept by vault number follows.
    pub fn refit(&mut self, shape: &Shape) -> Vec<usize> {
        let n = shape.seeds.len();
        let here = |i: usize| shape.seeds.get(i).is_some_and(|s| s.here || s.shares);
        let mut kept_rows: Vec<usize> = (0..self.vaults.len()).collect();
        if self.map.is_none() {
            // A vault set up before the keys stays, whatever it holds.
            let keep: Vec<usize> = (0..self.vaults.len())
                .filter(|&v| {
                    v < shape.vaults
                        || self.vaults[v]
                            .iter()
                            .enumerate()
                            .any(|(i, &t)| t && here(i))
                })
                .collect();
            let mut vaults: Vec<Vec<bool>> = keep
                .iter()
                .map(|&v| {
                    (0..n)
                        .map(|i| self.vaults[v].get(i) == Some(&true) && here(i))
                        .collect()
                })
                .collect();
            let mut sticks: Vec<Vec<bool>> = keep
                .iter()
                .map(|&v| {
                    let mut row = self.sticks.get(v).cloned().unwrap_or_default();
                    row.resize(self.places, false);
                    row
                })
                .collect();
            let rows = shape.vault_rows();
            vaults.resize_with(rows, || vec![false; n]);
            sticks.resize_with(rows, || vec![false; self.places]);
            self.vaults = vaults;
            self.sticks = sticks;
            kept_rows = keep;
            kept_rows.resize(rows, usize::MAX);
            let left = std::mem::take(&mut self.unkept);
            self.unkept = kept_rows
                .iter()
                .enumerate()
                .filter(|(_, old)| left.contains(old))
                .map(|(new, _)| new)
                .collect();
        }
        if shape.nothing_to_vault() {
            self.seeds[seeds::VAULT] = false;
        }
        let old = std::mem::take(&mut self.pass);
        self.pass = (0..n)
            .map(|i| {
                if shape.seeds[i].here && shape.seeds[i].passphrase {
                    let mut row = old.get(i).cloned().unwrap_or_default();
                    if row.len() != self.places + 1 {
                        row = vec![false; self.places + 1];
                    }
                    row
                } else {
                    Vec::new()
                }
            })
            .collect();
        self.place_new_sticks(shape, &[]);
        kept_rows
    }

    /// Moves the seeds of the answers to where they turned out to be:
    /// `map[old]` is the new place of old seed `old` among `new_n` seeds.
    /// A wallet's keys-to-be are numbered by slot; its seeds are numbered
    /// as its description lists them.
    pub fn remap_seeds(&mut self, map: &[usize], new_n: usize) {
        let to = |old: usize| map.get(old).copied().filter(|&n| n < new_n);
        for row in &mut self.vaults {
            let mut moved = vec![false; new_n];
            for (old, &t) in row.iter().enumerate() {
                if t && let Some(n) = to(old) {
                    moved[n] = true;
                }
            }
            *row = moved;
        }
        let old = std::mem::take(&mut self.pass);
        self.pass = vec![Vec::new(); new_n];
        for (o, row) in old.into_iter().enumerate() {
            if let Some(n) = to(o) {
                self.pass[n] = row;
            }
        }
    }

    /// Costs what `of` costs. The seeds the plan keeps as a file on the
    /// stick of files of a plan saved before the places kept files
    /// (`At::Files`), which the checklist's seed files item makes.
    pub fn seeds_as_files(&self, c: &Compute, shape: &Shape) -> Vec<usize> {
        Mapped::of(c, shape, self).seeds_as_files()
    }

    /// Costs what `of` costs. The seeds the plan keeps as a file on a stick
    /// at a place: see [`Mapped::seeds_on_stick_files`].
    pub fn seeds_on_stick_files(&self, c: &Compute, shape: &Shape) -> Vec<usize> {
        Mapped::of(c, shape, self).seeds_on_stick_files(shape)
    }
}

impl Mapped {
    /// [`Answers::seeds_as_files`] on this map.
    pub fn seeds_as_files(&self) -> Vec<usize> {
        let mut out: Vec<usize> = holds_in(&self.map, At::Files)
            .into_iter()
            .filter_map(|w| match w {
                What::Written(c) if c.is(KeyForm::Words, Writing::Words, Medium::File) => {
                    Some(c.seed)
                }
                _ => None,
            })
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The seeds the plan keeps as a file on a stick at a place (their
    /// words, their SeedQR picture or their passphrase's file), in order:
    /// each made only past the secret sheet's warning that a seed's file
    /// on a stick is not protected (`docs/BACKUP-FLOW.md` §17.12 item 6).
    pub fn seeds_on_stick_files(&self, shape: &Shape) -> Vec<usize> {
        let mut out: Vec<usize> = self
            .map
            .iter()
            .filter(|s| matches!(s.at, At::Stick(..)))
            .flat_map(|s| s.holds.iter())
            .filter_map(|(w, _)| match *w {
                What::Written(c) if c.form == KeyForm::Words && c.medium == Medium::File => {
                    Some(c.seed)
                }
                What::PassphraseFile(i) => Some(i),
                _ => None,
            })
            .filter(|&i| shape.seeds.get(i).is_some_and(|x| x.here))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

impl Answers {
    /// Costs what `of` costs. Whether the plan keeps seed `i` on a stick:
    /// in a vault, or as a file (its words, its SeedQR picture, or its
    /// passphrase's file) on the stick of files or a stick at a place. Such
    /// a seed is held until that stick is written (F6, F31).
    pub fn seed_on_stick(&self, c: &Compute, shape: &Shape, i: usize) -> bool {
        Mapped::of(c, shape, self).seed_on_stick(i)
    }
}

impl Mapped {
    /// [`Answers::seed_on_stick`] on this map.
    pub fn seed_on_stick(&self, i: usize) -> bool {
        self.map.iter().any(|s| match s.at {
            At::Vault(_) => s
                .holds
                .iter()
                .any(|(w, _)| *w == What::Seed(i) || *w == What::SeedPassphrase(i)),
            At::Files | At::Stick(..) => s.holds.iter().any(|(w, _)| match *w {
                What::Written(c) => {
                    c.form == KeyForm::Words && c.medium == Medium::File && c.seed == i
                }
                What::PassphraseFile(j) => j == i,
                _ => false,
            }),
            _ => false,
        })
    }
}

impl Answers {
    /// Costs what `of` costs. The places that keep a stick of files: a
    /// stick with no vault on it, holding a seed's file, the description's
    /// files, a share's or the software's (`docs/BACKUP-FLOW.md` §15.2,
    /// §17.4).
    pub fn file_places(&self, c: &Compute, shape: &Shape) -> Vec<usize> {
        Mapped::of(c, shape, self).file_places()
    }

    /// Costs what `of` costs. The files the stick `s` at place `p` keeps,
    /// in order.
    pub fn stick_files(&self, c: &Compute, shape: &Shape, p: usize, s: usize) -> Vec<What> {
        Mapped::of(c, shape, self).stick_files(p, s)
    }
}

impl Mapped {
    /// [`Answers::file_places`] on this map.
    pub fn file_places(&self) -> Vec<usize> {
        let boxes: &[Spot] = &self.map;
        let mut out: Vec<usize> = boxes
            .iter()
            .filter_map(|s| match s.at {
                At::Stick(p, k)
                    if stick_vault(boxes, p, k).is_none()
                        && s.holds.iter().any(|(w, _)| is_file(*w)) =>
                {
                    Some(p)
                }
                _ => None,
            })
            .collect();
        out.dedup();
        out
    }

    /// [`Answers::stick_files`] on this map.
    pub fn stick_files(&self, p: usize, s: usize) -> Vec<What> {
        holds_in(&self.map, At::Stick(p, s))
            .into_iter()
            .filter(|w| is_file(*w))
            .collect()
    }
}

impl Answers {
    /// Sets how many places keep paper, at least one and as many as the
    /// person adds; the lists by place grow or shrink with it.
    pub fn set_places(&mut self, shape: &Shape, places: usize) {
        let places = places.max(1);
        self.places = places;
        self.bare.retain(|&p| p < places);
        self.part.retain(|&(p, _)| p < places);
        // A vault whose only stick was at a place that goes is given
        // another.
        let lost: Vec<usize> = self
            .vaults_made(shape)
            .into_iter()
            .filter(|&v| {
                self.sticks
                    .get(v)
                    .is_some_and(|r| r.iter().any(|&s| s) && !r.iter().take(places).any(|&s| s))
            })
            .collect();
        for row in &mut self.sticks {
            row.resize(places, false);
        }
        for v in lost {
            self.place_stick(shape, v);
        }
        for row in self.pass.iter_mut().filter(|r| !r.is_empty()) {
            let vault = row.last().copied().unwrap_or(false);
            row.truncate(places.min(row.len() - 1));
            row.resize(places, false);
            row.push(vault);
        }
        // A passphrase never shares a place with its words.
        for i in 0..self.pass.len() {
            for p in 0..places {
                if self.pass[i].get(p) == Some(&true) && self.words_at(shape, p).contains(&i) {
                    self.pass[i][p] = false;
                }
            }
        }
    }

    /// Paper seeds are kept: words, a SeedQR, or both.
    pub fn paper_seeds(&self) -> bool {
        self.seeds[seeds::WORDS] || self.seeds[seeds::SEEDQR]
    }

    /// A vault is part of the plan.
    pub fn vault(&self, shape: &Shape) -> bool {
        !self.vaults_made(shape).is_empty()
    }

    /// What spot `at` of the map edited on the chart holds, a place with
    /// its sticks; `None` while the answers draw the map.
    fn edited_at(&self, at: At) -> Option<Vec<What>> {
        let m = self.map.as_ref()?;
        Some(
            m.iter()
                .filter(|s| match (at, s.at) {
                    (At::Place(p), At::Stick(q, _)) => p == q,
                    (a, b) => a == b,
                })
                .flat_map(|s| s.holds.iter().map(|(w, _)| *w))
                .collect(),
        )
    }

    /// The seeds vault `v` holds: those loaded here and ticked into it,
    /// while the seeds go into vaults.
    pub fn vault_seeds(&self, shape: &Shape, v: usize) -> Vec<usize> {
        if let Some(held) = self.edited_at(At::Vault(v)) {
            return held
                .into_iter()
                .filter_map(|w| match w {
                    What::Seed(i) | What::SeedPassphrase(i) => Some(i),
                    _ => None,
                })
                .collect();
        }
        if !self.seeds[seeds::VAULT] || shape.nothing_to_vault() {
            return Vec::new();
        }
        let Some(row) = self.vaults.get(v) else {
            return Vec::new();
        };
        (0..shape.seeds.len())
            .filter(|&i| {
                (shape.seeds[i].here || shape.seeds[i].shares) && row.get(i) == Some(&true)
            })
            .collect()
    }

    /// The vaults made, by number: each with a seed ticked into it; with
    /// none, one for the wallet description when it goes into a vault.
    pub fn vaults_made(&self, shape: &Shape) -> Vec<usize> {
        if let Some(m) = &self.map {
            // A vault no place keeps a stick of is out of the plan
            // (`docs/BACKUP-FLOW.md` §17.16 item 3).
            let kept = kept_vaults(m);
            return m
                .iter()
                .filter_map(|s| match s.at {
                    At::Vault(v) if kept.contains(&v) => Some(v),
                    _ => None,
                })
                .collect();
        }
        let with: Vec<usize> = (0..self.vaults.len())
            .filter(|&v| !self.vault_seeds(shape, v).is_empty())
            .collect();
        if with.is_empty() && self.wallet[wallet::VAULT] {
            vec![0]
        } else {
            with
        }
    }

    /// Whether vault `v` holds the wallet description: every vault made,
    /// when it goes into the vault; on a map edited on the chart, the
    /// vaults that hold it there.
    pub fn wallet_in_vault(&self, v: usize) -> bool {
        match self.edited_at(At::Vault(v)) {
            Some(held) => held.contains(&What::Wallet),
            None => self.wallet[wallet::VAULT],
        }
    }

    /// Vault `v` as the map and the checklist name it: "Vault 1 ·
    /// 9A6A2580", its number and the seeds it holds.
    pub fn vault_name(&self, shape: &Shape, v: usize) -> Text {
        let names: Vec<&str> = self
            .vault_seeds(shape, v)
            .into_iter()
            .map(|i| shape.seeds[i].name.as_str())
            .collect();
        if names.is_empty() {
            Text::fill(EN.plan_vault, &[&Text::num(v as u64 + 1)])
        } else {
            Text::fill(
                EN.plan_vault_names,
                &[&Text::num(v as u64 + 1), &Text::joined(&names, ", ")],
            )
        }
    }

    /// The first vault whose stick no place keeps that exists already
    /// (set up before the keys): a warning, "Vault n's stick needs a
    /// place" (`docs/BACKUP-FLOW.md` §17.16 item 3). On a map edited on
    /// the board it is out of the plan; a vault the board made has no
    /// warning at no place.
    pub fn stickless(&self, shape: &Shape) -> Option<usize> {
        if let Some(m) = &self.map {
            let kept = kept_vaults(m);
            return m.iter().find_map(|s| match s.at {
                At::Vault(v) if v < shape.vaults && !kept.contains(&v) => Some(v),
                _ => None,
            });
        }
        self.vaults_made(shape)
            .into_iter()
            .find(|&v| !(0..self.places).any(|p| self.stick_at(v, p)))
    }

    /// Whether place `p` keeps a stick with vault `v` on it.
    pub fn stick_at(&self, v: usize, p: usize) -> bool {
        if let Some(held) = self.edited_at(At::Place(p)) {
            return held.contains(&What::VaultStick(v));
        }
        self.sticks
            .get(v)
            .and_then(|r| r.get(p))
            .copied()
            .unwrap_or(false)
    }

    /// The place the answers put vault `v`'s stick, before any edit on
    /// the chart: a stick there is the vault's own, one at any other
    /// place a copy.
    pub fn first_stick(&self, v: usize) -> Option<usize> {
        self.sticks.get(v)?.iter().position(|&s| s)
    }

    /// Puts vault `v`'s stick where it adds no second key to a place: the
    /// first place that keeps no seed's words and no other vault's stick;
    /// failing that, the last place that keeps only its own seeds' words
    /// and no other vault's stick, which for a seed kept in more than one
    /// place is the one with its further copy; failing that, the last
    /// place with its own seeds' words; last, the place holding the
    /// fewest keys. Every vault's stick has a place.
    fn place_stick(&mut self, shape: &Shape, v: usize) {
        let made = self.vaults_made(shape);
        let own = self.vault_seeds(shape, v);
        let other_stick = |a: &Answers, p: usize| made.iter().any(|&u| u != v && a.stick_at(u, p));
        let words = |p: usize| self.words_at(shape, p);
        let pick = (0..self.places)
            .find(|&p| words(p).is_empty() && !other_stick(self, p))
            .or_else(|| {
                (0..self.places).rev().find(|&p| {
                    let w = words(p);
                    !w.is_empty() && w.iter().all(|i| own.contains(i)) && !other_stick(self, p)
                })
            })
            .or_else(|| {
                (0..self.places)
                    .rev()
                    .find(|&p| words(p).iter().any(|i| own.contains(i)))
            })
            .or_else(|| {
                // Last, the place holding the fewest keys: its words and
                // the seeds of the vaults whose sticks it keeps.
                (0..self.places).min_by_key(|&p| {
                    let mut keys = words(p);
                    for &u in made.iter().filter(|&&u| u != v && self.stick_at(u, p)) {
                        keys.extend(self.vault_seeds(shape, u));
                    }
                    keys.sort_unstable();
                    keys.dedup();
                    keys.len()
                })
            });
        if self.sticks.len() <= v {
            self.sticks.resize(v + 1, vec![false; self.places]);
        }
        let row = &mut self.sticks[v];
        row.resize(self.places, false);
        row.iter_mut().for_each(|s| *s = false);
        if let Some(p) = pick {
            row[p] = true;
        }
    }

    /// Gives each vault made now and not in `before` a place for its
    /// stick, when none is ticked.
    fn place_new_sticks(&mut self, shape: &Shape, before: &[usize]) {
        for v in self.vaults_made(shape) {
            let none = !self.sticks.get(v).is_some_and(|r| r.iter().any(|&s| s));
            if !before.contains(&v) && none {
                self.place_stick(shape, v);
            }
        }
    }

    /// The seeds whose paper copy place `p` keeps: seed `i` goes to place
    /// `i` mod the places, and a place past the last seed keeps another
    /// copy of seed `p` mod the seeds. Seeds not here get no paper.
    pub fn words_at(&self, shape: &Shape, p: usize) -> Vec<usize> {
        if let Some(held) = self.edited_at(At::Place(p)) {
            let mut out: Vec<usize> = held
                .into_iter()
                .filter_map(|w| w.words_seed_on(Medium::Paper))
                .collect();
            out.sort_unstable();
            out.dedup();
            return out;
        }
        if !self.paper_seeds() || self.bare.contains(&p) {
            return Vec::new();
        }
        spread(shape.seeds.len(), self.places, p)
            .into_iter()
            .filter(|&i| shape.seeds[i].here)
            .collect()
    }

    /// The shares place `p` keeps, spread as the seeds are.
    pub fn shares_at(&self, shape: &Shape, p: usize) -> Vec<usize> {
        if let Some(held) = self.edited_at(At::Place(p)) {
            return held
                .into_iter()
                .filter_map(|w| match w {
                    What::Share(j) => Some(j),
                    _ => None,
                })
                .collect();
        }
        if !(self.wallet[wallet::PAPER] && self.split && shape.splits) {
            return Vec::new();
        }
        spread(shape.keys, self.places, p)
    }

    /// Whether place `p` keeps the whole wallet sheet.
    pub fn sheet_at(&self, shape: &Shape, p: usize) -> bool {
        if let Some(held) = self.edited_at(At::Place(p)) {
            return held.contains(&What::Sheet);
        }
        self.wallet[wallet::PAPER] && !(self.split && shape.splits)
    }

    /// Whether seed `i`'s passphrase is kept in place `p`.
    pub fn pass_at(&self, i: usize, p: usize) -> bool {
        if let Some(held) = self.edited_at(At::Place(p)) {
            return held.contains(&What::Passphrase(i));
        }
        self.pass
            .get(i)
            .and_then(|r| r.get(p))
            .copied()
            .unwrap_or(false)
    }

    /// Whether seed `i`'s passphrase goes into the vault with it: into
    /// whichever vault holds the seed.
    pub fn pass_in_vault(&self, i: usize) -> bool {
        if let Some(m) = &self.map {
            return m.iter().any(|s| {
                matches!(s.at, At::Vault(_))
                    && s.holds.iter().any(|(w, _)| *w == What::SeedPassphrase(i))
            });
        }
        self.seeds[seeds::VAULT]
            && self.vaults.iter().any(|r| r.get(i) == Some(&true))
            && self
                .pass
                .get(i)
                .and_then(|r| r.last())
                .copied()
                .unwrap_or(false)
    }

    /// Ticks or unticks a row of a question; a passphrase row that would
    /// share a place with its words stays unticked.
    pub fn toggle(&mut self, shape: &Shape, q: Question, row: usize) {
        // With the map the plan (`docs/BACKUP-FLOW.md` §15.2), it is edited
        // on the plan's cards alone: of the questions, only the software
        // and its form, which are no part of the map, are answered here.
        if self.map.is_some() && !matches!(q, Question::Software | Question::Form) {
            return;
        }
        // An answer changed replaces the map edited on the chart: asked
        // before the questions open (`docs/WALLETS.md` §12). The
        // software and the form are no part of the map.
        if !matches!(q, Question::Software | Question::Form) {
            self.map = None;
        }
        let before = self.vaults_made(shape);
        match q {
            Question::Seeds => flip(&mut self.seeds, row),
            Question::Wallet => flip(&mut self.wallet, row),
            Question::Software => flip(&mut self.software, row),
            Question::Form => {
                flip(&mut self.form, row);
                self.files_follow_form(row);
            }
            Question::Split => self.split = row == 1,
            Question::Places => self.set_places(shape, row),
            Question::Vault(v) => {
                let here = shape.seeds.get(row).is_some_and(|s| s.here || s.shares);
                if let Some(s) = self.vaults.get_mut(v).and_then(|r| r.get_mut(row))
                    && here
                {
                    *s = !*s;
                }
            }
            Question::Sticks(v) => {
                if let Some(s) = self.sticks.get_mut(v).and_then(|r| r.get_mut(row)) {
                    *s = !*s;
                }
            }
            Question::Passphrase(i) => {
                let words = row < self.places && self.words_at(shape, row).contains(&i);
                if let Some(v) = self.pass.get_mut(i).and_then(|r| r.get_mut(row))
                    && !words
                {
                    *v = !*v;
                }
            }
        }
        // A vault left with no stick is given a place, unless the person
        // just unticked its last one.
        let before = if matches!(q, Question::Sticks(_)) {
            before
        } else {
            Vec::new()
        };
        self.place_new_sticks(shape, &before);
    }

    /// The description's files and the shares' on the map take form `f`
    /// as the Software card's form answer now says (`docs/BACKUP-FLOW.md`
    /// §17.3): turned on, each such file gains its form `f` on the same
    /// stick; turned off, each loses it where it keeps another form. The
    /// form answer asks for every file at once until the board asks file
    /// by file.
    fn files_follow_form(&mut self, f: usize) {
        let on = self.form.get(f).copied().unwrap_or(false);
        let Some(m) = self.map.as_mut() else {
            return;
        };
        for s in m.iter_mut().filter(|s| matches!(s.at, At::Stick(..))) {
            let had: Vec<What> = s.holds.iter().map(|(w, _)| *w).collect();
            let twin = |w: What, g: usize| match w {
                What::WalletFile(_) => Some(What::WalletFile(g)),
                What::ShareFile(j, _) => Some(What::ShareFile(j, g)),
                _ => None,
            };
            for w in had {
                let (Some(this), Some(other)) = (twin(w, f), twin(w, 1 - f.min(1))) else {
                    continue;
                };
                let here = |x: What, holds: &[(What, Tag)]| holds.iter().any(|(y, _)| *y == x);
                if on && !here(this, &s.holds) {
                    s.holds.push((this, tag_of(s.at, this)));
                } else if !on && here(other, &s.holds) {
                    s.holds.retain(|(y, _)| *y != this);
                }
            }
        }
    }

    /// Makes `m` the plan: the map edited on the chart (§9.7). The
    /// places are the map's; the lists by place follow their count. A
    /// vault's stick or a file `m` gives a place itself goes on a stick
    /// there, as a plan saved before the sticks reads
    /// (`docs/BACKUP-FLOW.md` §17.4).
    pub fn set_map(&mut self, m: Vec<Spot>) {
        let m = tidy_sticks(m);
        let places = m
            .iter()
            .filter(|s| matches!(s.at, At::Place(_)))
            .count()
            .max(1);
        self.places = places;
        self.part.retain(|&(p, _)| p < places);
        for row in &mut self.sticks {
            row.resize(places, false);
        }
        for row in self.pass.iter_mut().filter(|r| !r.is_empty()) {
            let vault = row.last().copied().unwrap_or(false);
            row.truncate(row.len() - 1);
            row.resize(places, false);
            row.push(vault);
        }
        self.map = Some(m);
        self.drop_unkept_old_sets();
    }
}

fn flip<const N: usize>(v: &mut [bool; N], row: usize) {
    if let Some(b) = v.get_mut(row) {
        *b = !*b;
    }
}

/// Of `things` spread over `places`: what place `p` keeps. Thing `i` goes
/// to place `i` mod `places`; a place past the last thing keeps thing
/// `p` mod `things` again.
fn spread(things: usize, places: usize, p: usize) -> Vec<usize> {
    if things == 0 || places == 0 {
        return Vec::new();
    }
    let mut out: Vec<usize> = (0..things).filter(|i| i % places == p).collect();
    if p >= things {
        out.push(p % things);
    }
    out
}

/// A question of the plan, as its rows are ticked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// Where the seeds go.
    Seeds,
    /// How many places keep paper: the row is the count.
    Places,
    /// The whole sheet in each place (row 0) or each place its own share
    /// (row 1).
    Split,
    /// Which seeds vault `v` holds: a row per seed of the wallet.
    Vault(usize),
    /// Which places keep a stick with vault `v`.
    Sticks(usize),
    /// Where the wallet description goes.
    Wallet,
    /// The watch-only software.
    Software,
    /// The public files' form.
    Form,
    /// Where seed `i`'s passphrase is kept: a row per place, then the
    /// vault.
    Passphrase(usize),
}

/// Where something is kept, on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    /// A place, by number from zero: what it keeps on paper.
    Place(usize),
    /// Stick `s` (from zero) at place `p`, written `Stick(p, s)` (`docs/BACKUP-FLOW.md` §17.4):
    /// at most one vault's stick, and any of the stick forms beside it.
    Stick(usize, usize),
    /// Vault `v`, by number from zero.
    Vault(usize),
    /// A stick of unprotected files.
    Files,
    /// Watch-only software.
    Software,
    /// The seeds not here, each on its own device.
    Away,
}

/// Which piece of a key's set a copy is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    /// The key as a whole: its words, a Krux code.
    Whole,
    /// Piece `j`: a codex32 string (its share index's bech32 value), a
    /// Seed XOR part (from 0).
    Part(usize),
    /// Member `m` of group `g`, each from 0: a SLIP-39 share.
    Member(usize, usize),
}

/// A copy of one output of a form (`docs/KEY-FORMS.md` §5): seed `seed`'s
/// `piece` in `form`, written as `writing` on `medium`. A copy is made
/// only of a pair the registry lists in `form.outputs()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    /// The key's form.
    pub form: KeyForm,
    /// The seed.
    pub seed: usize,
    /// Which piece of the form's set.
    pub piece: Piece,
    /// What is written.
    pub writing: Writing,
    /// Where.
    pub medium: Medium,
}

impl Written {
    /// The copy, if `form` lists that output.
    pub fn new(
        form: KeyForm,
        seed: usize,
        piece: Piece,
        writing: Writing,
        medium: Medium,
    ) -> Option<Written> {
        form.outputs()
            .iter()
            .any(|o| o.writing == writing && o.medium == medium)
            .then_some(Written {
                form,
                seed,
                piece,
                writing,
                medium,
            })
    }

    /// Whether it is a copy of `form` as `writing` on `medium`.
    pub fn is(self, form: KeyForm, writing: Writing, medium: Medium) -> bool {
        self.form == form && self.writing == writing && self.medium == medium
    }

    /// Its seed and part, when its piece is a numbered part.
    pub fn part(self) -> Option<(usize, usize)> {
        match self.piece {
            Piece::Part(j) => Some((self.seed, j)),
            Piece::Whole | Piece::Member(..) => None,
        }
    }

    /// Its seed, group and member, when its piece is a set's member.
    pub fn member(self) -> Option<(usize, usize, usize)> {
        match self.piece {
            Piece::Member(g, m) => Some((self.seed, g, m)),
            Piece::Whole | Piece::Part(_) => None,
        }
    }

    /// Whether it is kept by hand on paper.
    pub fn on_paper(self) -> bool {
        self.medium == Medium::Paper
    }
}

/// What is kept somewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// Seed `i`'s passphrase.
    Passphrase(usize),
    /// The whole wallet sheet.
    Sheet,
    /// Share `j`.
    Share(usize),
    /// A stick with vault `v` on it.
    VaultStick(usize),
    /// Seed `i` in the vault, or on its own device.
    Seed(usize),
    /// Seed `i` in the vault with its passphrase.
    SeedPassphrase(usize),
    /// Seed `i`'s passphrase alone in a vault that does not hold the seed:
    /// a passphrase record (`docs/VAULT.md` §7 type 14,
    /// `docs/BACKUP-FLOW.md` §17.12 item 4).
    PassphraseSealed(usize),
    /// The wallet description.
    Wallet,
    /// Seed `i`'s passphrase as a text file, on a stick at a place.
    PassphraseFile(usize),
    /// The wallet description in [`form`] `f` (text, or a QR picture), on
    /// a stick at a place.
    WalletFile(usize),
    /// Share `j` in [`form`] `f`, on a stick at a place.
    ShareFile(usize, usize),
    /// The chosen watch-only software's own file, on a stick.
    SoftwareFile,
    /// A copy of a form's output (`docs/KEY-FORMS.md` §5): the form, its
    /// seed and piece, what is written and on which medium, each a pair
    /// the registry lists for the form.
    Written(Written),
    /// An old Seed XOR part of seed `i` still kept (`docs/decisions/F285.md`),
    /// named by its own master fingerprint and never its number: written
    /// on paper at a place. It has no check of its own; the old set
    /// rebuilds the seed only while every part of it is kept.
    XorKept(usize, [u8; 4]),
    /// An old SLIP-39 share of seed `i` still kept (`docs/decisions/F293.md`):
    /// seed, its old set's identifier, group and member, each from 0 but
    /// the identifier: written on paper at a place. It has no check of its
    /// own; the old set rebuilds the seed while its thresholds are met by
    /// kept shares.
    Slip39Kept(usize, u16, usize, usize),
}

/// How what is kept may be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tag {
    /// Spends, read as it is.
    Secret,
    /// Read only with the vault's passphrase.
    Sealed,
    /// Spends nothing.
    Public,
    /// Spends nothing, and was written as the text file where the plan
    /// chose the picture ([`Answers::wrote`]). Only in a stored map; the
    /// plan's map ([`map`]) gives it as `Public`.
    PublicText,
}

impl Tag {
    /// The tag as the map writes it.
    pub fn name(self) -> &'static str {
        match self {
            Tag::Secret => "secret",
            Tag::Sealed => "sealed",
            Tag::Public | Tag::PublicText => "public",
        }
    }

    /// The tag as a screen shows it.
    pub fn label(self) -> &'static str {
        match self {
            Tag::Secret => EN.plan_tag_secret,
            Tag::Sealed => EN.plan_tag_sealed,
            Tag::Public | Tag::PublicText => EN.plan_tag_public,
        }
    }
}

/// One box of the map: where, and what it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    /// Where.
    pub at: At,
    /// What it holds, each with its tag.
    pub holds: Vec<(What, Tag)>,
}

impl What {
    /// What it is, as the map and the envelopes list it.
    pub fn label(self, shape: &Shape, medium_cap: &str) -> Text {
        let seed = |i: usize| shape.seeds.get(i).map_or("?", |s| s.name.as_str());
        match self {
            What::Written(w) => w.label(seed(w.seed)),
            What::Passphrase(i) => Text::fill(EN.plan_passphrase_label, &[seed(i)]),
            What::Sheet => Text::of(EN.plan_wallet_sheet),
            What::Share(j) => Text::fill(
                EN.plan_share_count,
                &[&Text::num(j as u64 + 1), &Text::num(shape.keys as u64)],
            ),
            What::VaultStick(v) => {
                Text::fill(EN.plan_with_vault, &[medium_cap, &Text::num(v as u64 + 1)])
            }
            What::Seed(i) => Text::fill(EN.plan_seed, &[seed(i)]),
            What::SeedPassphrase(i) => Text::fill(EN.plan_seed_with_passphrase, &[seed(i)]),
            What::PassphraseSealed(i) => Text::fill(EN.plan_passphrase_label, &[seed(i)]),
            What::Wallet => Text::of(EN.plan_wallet_description),
            What::PassphraseFile(i) => Text::fill(EN.plan_passphrase_file, &[seed(i)]),
            What::WalletFile(f) => Text::fill(EN.plan_wallet_file, &[form_name(f)]),
            What::ShareFile(j, f) => Text::fill(
                EN.plan_share_file,
                &[
                    &Text::num(j as u64 + 1),
                    &Text::num(shape.keys as u64),
                    form_name(f),
                ],
            ),
            What::SoftwareFile => Text::of(EN.plan_software_file),
            What::XorKept(i, fp) => Text::fill(EN.plan_xor_kept, &[seed(i), &fp_code(fp)]),
            What::Slip39Kept(i, _, g, m) => Text::fill(
                EN.plan_slip39_kept,
                &[seed(i), &Text::num(g as u64 + 1), &Text::num(m as u64 + 1)],
            ),
        }
    }
}

/// `line` without its trailing whitespace.
fn trim_end(line: &mut Text) {
    let keep = line.trim_end().len();
    line.truncate(keep);
}

/// A public file's form as a label names it: "Text file", "QR picture".
pub fn form_name(f: usize) -> &'static str {
    if f == form::TEXT {
        EN.plan_form_text_file
    } else {
        EN.plan_form_qr_picture
    }
}

/// Costs a map of the plan: the map as stored ([`stored_map`]) without a
/// vault no place keeps a stick of, which stays on the board's list and
/// out of the plan (`docs/BACKUP-FLOW.md` §17.16 item 3). The checks, the
/// checklist and the flows read this one.
pub fn map(_c: &Compute, shape: &Shape, a: &Answers) -> Vec<Spot> {
    count_map();
    let mut m = in_plan(stored_map(shape, a));
    for s in &mut m {
        let mut out: Vec<(What, Tag)> = Vec::new();
        for (w, t) in std::mem::take(&mut s.holds) {
            // The description's QR picture is not made where the shape
            // says so, or where it was written as the text file and is
            // being said: the plan keeps its text file there.
            let text = shape.text_files || shape.said && t == Tag::PublicText;
            let w = if text && w == What::WalletFile(form::QR) {
                What::WalletFile(form::TEXT)
            } else {
                w
            };
            let t = if t == Tag::PublicText { Tag::Public } else { t };
            if !out.iter().any(|(x, _)| *x == w) {
                out.push((w, t));
            }
        }
        s.holds = out;
    }
    m
}

/// The plan mapped once: its map, the map by place, and its check, for
/// the helpers that read them (`docs/SPEED.md` §3.3). A frame gets one
/// through the drawing memo ([`Kept::plan_mapped`]) and a
/// press makes its own from the state as it is; either way the plan is
/// mapped once and each helper reads the map it is given, never mapping
/// again. It describes the shape and answers it was made from and is not
/// kept past them.
#[derive(Debug)]
pub struct Mapped {
    /// The plan's map ([`map`]).
    pub map: Vec<Spot>,
    /// The map as places keep it ([`place_map`]).
    pub places: Vec<Spot>,
    /// The plan's codex32 thresholds ([`Answers::set_needs`]).
    pub needs: sets::Needs,
    /// The public files are read as the text file ([`Shape::text_files`],
    /// or written so and said).
    pub text_files: bool,
    check: std::cell::OnceCell<Check>,
}

impl Mapped {
    /// Costs a map of the plan: the plan mapped.
    pub fn of(c: &Compute, shape: &Shape, a: &Answers) -> Mapped {
        let map = map(c, shape, a);
        let places = by_place(&map);
        Mapped {
            map,
            places,
            needs: a.set_needs(),
            text_files: shape.text_files || shape.said && a.public_written(),
            check: std::cell::OnceCell::new(),
        }
    }

    /// Costs a search over the places the first time: the check of this
    /// map ([`check`]), worked out the first time it is asked, a lookup
    /// after.
    pub fn check(&self, _c: &Compute, shape: &Shape, a: &Answers) -> Check {
        *self.check.get_or_init(|| {
            count_map();
            check_of(shape, a, &self.places)
        })
    }
}

impl Mapped {
    /// [`Answers::vault_shares`] on this map.
    pub fn vault_shares(&self, v: usize) -> Vec<usize> {
        holds_in(&self.map, At::Vault(v))
            .into_iter()
            .filter_map(|w| match w {
                What::Share(j) => Some(j),
                _ => None,
            })
            .collect()
    }

    /// [`Answers::vault_passphrases`] on this map.
    pub fn vault_passphrases(&self, v: usize) -> Vec<usize> {
        holds_in(&self.map, At::Vault(v))
            .into_iter()
            .filter_map(|w| match w {
                What::PassphraseSealed(i) => Some(i),
                _ => None,
            })
            .collect()
    }

    /// [`Answers::vault_pass`] on this map.
    pub fn vault_pass(&self, v: usize) -> Vec<usize> {
        holds_in(&self.map, At::Vault(v))
            .into_iter()
            .filter_map(|w| match w {
                What::SeedPassphrase(i) => Some(i),
                _ => None,
            })
            .collect()
    }

    /// [`Answers::stick_elsewhere`] on this map.
    pub fn stick_elsewhere(&self, v: usize, p: usize) -> Vec<usize> {
        sticks_of(&self.map, v)
            .into_iter()
            .filter(|&q| q != p)
            .collect()
    }

    /// [`Answers::old_files`] on this map.
    pub fn old_files(&self) -> Vec<What> {
        holds_in(&self.map, At::Files)
    }

    /// [`Answers::software_on`] on this map.
    pub fn software_on(&self) -> bool {
        self.map.iter().any(|s| s.at == At::Software)
    }

    /// [`Answers::whole_at`] on this map.
    pub fn whole_at(&self) -> Vec<usize> {
        let boxes: &[Spot] = &self.places;
        boxes
            .iter()
            .filter_map(|s| match s.at {
                At::Place(p)
                    if s.holds
                        .iter()
                        .any(|(w, _)| matches!(w, What::Sheet | What::WalletFile(_))) =>
                {
                    Some(p)
                }
                _ => None,
            })
            .collect()
    }

    /// [`Answers::row_seeds`] on this map.
    pub fn row_seeds(&self, shape: &Shape, p: usize, row: Row) -> Option<Vec<usize>> {
        let boxes: &[Spot] = &self.places;
        if let Row::Vault(v) = row {
            if !holds_in(boxes, At::Place(p)).contains(&What::VaultStick(v)) {
                return None;
            }
            return Some(vault_seeds_in(boxes, v));
        }
        let held = holds_in(boxes, At::Place(p));
        let out: Vec<usize> = (0..shape.seeds.len())
            .filter(|&i| row.what(shape, i).is_some_and(|w| held.contains(&w)))
            .collect();
        (!out.is_empty()).then_some(out)
    }

    /// [`Answers::shares_here`] on this map.
    pub fn shares_here(&self, p: usize) -> Vec<usize> {
        let boxes: &[Spot] = &self.places;
        let mut out: Vec<usize> = holds_in(boxes, At::Place(p))
            .into_iter()
            .filter_map(|w| match w {
                What::Share(j) | What::ShareFile(j, _) => Some(j),
                _ => None,
            })
            .collect();
        for v in forms_vaults(boxes, p) {
            out.extend(
                holds_in(boxes, At::Vault(v))
                    .into_iter()
                    .filter_map(|w| match w {
                        What::Share(j) => Some(j),
                        _ => None,
                    }),
            );
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// [`Answers::form_at`] on this map.
    pub fn form_at(&self, p: usize, form: Form) -> bool {
        let boxes: &[Spot] = &self.places;
        let held = holds_in(boxes, At::Place(p));
        match form {
            Form::Paper => held
                .iter()
                .any(|w| matches!(w, What::Sheet | What::Share(_))),
            Form::File => held
                .iter()
                .any(|w| matches!(w, What::WalletFile(_) | What::ShareFile(..))),
            Form::Vault(v) => {
                held.contains(&What::VaultStick(v)) && forms_vaults(boxes, p).contains(&v)
            }
        }
    }
}

/// The vaults whose stick place `p` keeps and that hold the
/// description, whole or a share of it.
fn forms_vaults(boxes: &[Spot], p: usize) -> Vec<usize> {
    holds_in(boxes, At::Place(p))
        .into_iter()
        .filter_map(|w| match w {
            What::VaultStick(v)
                if holds_in(boxes, At::Vault(v))
                    .iter()
                    .any(|w| matches!(w, What::Wallet | What::Share(_))) =>
            {
                Some(v)
            }
            _ => None,
        })
        .collect()
}

/// The vaults of the map `m` that a place keeps a stick of, each once,
/// in order.
pub fn kept_vaults(m: &[Spot]) -> Vec<usize> {
    let mut out: Vec<usize> = m
        .iter()
        .filter(|s| matches!(s.at, At::Place(_) | At::Stick(..)))
        .flat_map(|s| s.holds.iter())
        .filter_map(|(w, _)| match w {
            What::VaultStick(v) => Some(*v),
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The map `m` without a vault no place keeps a stick of.
fn in_plan(mut m: Vec<Spot>) -> Vec<Spot> {
    let kept = kept_vaults(&m);
    m.retain(|s| !matches!(s.at, At::Vault(v) if !kept.contains(&v)));
    m
}

/// The map as stored, what the board reads and edits and the plan's text
/// keeps: one box per place, each followed by its sticks (a vault's
/// stick each, in vault order), then each vault, a stick of files, the
/// watch-only software and the seeds on their own devices, each where
/// the plan uses it. A vault no place keeps a stick of is here too.
pub fn stored_map(shape: &Shape, a: &Answers) -> Vec<Spot> {
    if let Some(m) = &a.map {
        return m.clone();
    }
    let made = a.vaults_made(shape);
    let mut out = Vec::new();
    for p in 0..a.places {
        let mut holds = Vec::new();
        for i in a.words_at(shape, p) {
            if a.seeds[seeds::WORDS] {
                holds.push((shape.words(i), Tag::Secret));
            }
            // An Electrum seed has no SeedQR: its words alone go on paper.
            if a.seeds[seeds::SEEDQR] && !shape.is_electrum(i) {
                holds.push((What::seed_qr(i), Tag::Secret));
            }
        }
        for i in 0..shape.seeds.len() {
            if a.pass_at(i, p) {
                holds.push((What::Passphrase(i), Tag::Secret));
            }
        }
        if a.sheet_at(shape, p) {
            holds.push((What::Sheet, Tag::Public));
        }
        for j in a.shares_at(shape, p) {
            holds.push((What::Share(j), Tag::Public));
        }
        for &v in made.iter().filter(|&&v| a.stick_at(v, p)) {
            holds.push((What::VaultStick(v), Tag::Sealed));
        }
        out.push(Spot {
            at: At::Place(p),
            holds,
        });
    }
    for &v in &made {
        let mut holds = Vec::new();
        for i in a.vault_seeds(shape, v) {
            let what = if shape.seeds[i].passphrase && a.pass_in_vault(i) {
                What::SeedPassphrase(i)
            } else {
                What::Seed(i)
            };
            holds.push((what, Tag::Sealed));
        }
        if a.wallet[wallet::VAULT] {
            holds.push((What::Wallet, Tag::Sealed));
        }
        out.push(Spot {
            at: At::Vault(v),
            holds,
        });
    }
    let mut files = Vec::new();
    if a.seeds[seeds::FILE] {
        // An Electrum seed has no file of its words (`docs/KEY-FORMS.md` §8.4).
        for (i, _) in (shape.seeds.iter().enumerate()).filter(|(_, s)| s.here && !s.electrum) {
            files.push((What::seed_file(i), Tag::Secret));
        }
    }
    if a.wallet[wallet::FILES] {
        files.push((What::Wallet, Tag::Public));
    }
    if !files.is_empty() {
        out.push(Spot {
            at: At::Files,
            holds: files,
        });
    }
    if a.wallet[wallet::SOFTWARE] {
        out.push(Spot {
            at: At::Software,
            holds: vec![(What::Wallet, Tag::Public)],
        });
    }
    let away: Vec<(What, Tag)> = (0..shape.seeds.len())
        .filter(|&i| !shape.seeds[i].here && !shape.seeds[i].shares)
        .map(|i| (What::Seed(i), Tag::Secret))
        .collect();
    if !away.is_empty() {
        out.push(Spot {
            at: At::Away,
            holds: away,
        });
    }
    tidy_sticks(out)
}

/// "Any one place lost: the rest rebuild the wallet".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lost {
    /// Some place lost leaves too little.
    No,
    /// Every place lost leaves enough, some only with the vault's
    /// passphrase.
    WithVault,
    /// Every place lost leaves enough.
    Yes,
}

/// "One place found: can spend" and "sees the balance".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Found {
    /// No one place gives it.
    No,
    /// Some place gives it, but only with the vault's passphrase.
    OnlyWithVault,
    /// Some place gives it.
    Yes,
}

impl Lost {
    /// The value as the check writes it.
    pub fn text(self) -> &'static str {
        match self {
            Lost::Yes => EN.plan_yes,
            Lost::WithVault => EN.plan_yes_with_the_vault,
            Lost::No => EN.plan_no,
        }
    }
}

impl Found {
    /// The value as the check writes it.
    pub fn text(self) -> &'static str {
        match self {
            Found::Yes => EN.plan_yes,
            Found::OnlyWithVault => EN.plan_only_with_passphrase,
            Found::No => EN.plan_no,
        }
    }
}

/// The check under the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Check {
    /// Any one place lost: the rest rebuild the wallet.
    pub lost: Lost,
    /// One place found: can spend.
    pub spend: Found,
    /// One place found: sees the balance.
    pub balance: Found,
    /// The place that keeps every secret of the wallet, or a seed with its
    /// passphrase (`docs/BACKUP-FLOW.md` §10.3): a line of fact, never a
    /// block.
    pub one_place: Option<usize>,
    /// The plan has a single place: "Any one place lost" is No by the
    /// nature of it, and reads so, muted (`docs/BACKUP-FLOW.md` §17.19).
    pub single: bool,
    /// A single key with no passphrase, not an Electrum seed's: a
    /// passphrase kept at another place than the seed is recommended.
    pub passphrase_apart: bool,
}

/// The check's three lines, labelled.
pub const CHECK_LINES: [&str; 3] = [
    EN.plan_any_one_place,
    EN.plan_one_place_found_can,
    EN.plan_one_place_found,
];

/// What can be read at once: seeds, passphrases, the whole description,
/// and shares.
#[derive(Clone)]
struct Have {
    seeds: Vec<bool>,
    pass: Vec<bool>,
    wallet: bool,
    shares: Vec<bool>,
    /// The codex32 seeds and how many strings rebuild each, and the
    /// strings seen: a seed is had once enough are (§9.5).
    needs: sets::Needs,
    seen: Vec<What>,
}

impl Have {
    fn none(shape: &Shape, needs: &sets::Needs) -> Have {
        Have {
            seeds: vec![false; shape.seeds.len()],
            pass: vec![false; shape.seeds.len()],
            wallet: false,
            shares: vec![false; shape.keys],
            needs: needs.clone(),
            seen: Vec::new(),
        }
    }

    fn add(&mut self, what: What) {
        match what {
            What::Seed(i) => {
                if let Some(s) = self.seeds.get_mut(i) {
                    *s = true;
                }
            }
            What::Written(c) => match c.form {
                // Electrum's words on paper are the whole seed, as a seed's words are.
                KeyForm::Words | KeyForm::Electrum => {
                    if let Some(s) = self.seeds.get_mut(c.seed) {
                        *s = true;
                    }
                }
                // A Krux code is an extra copy that counts for nothing
                // (`docs/KEF.md` §15.1).
                KeyForm::Krux => {}
                // They have no outputs, so no copy of them is written.
                KeyForm::Xprv | KeyForm::HexSeed => {}
                KeyForm::Codex32 | KeyForm::Xor | KeyForm::Slip39 => self.push_piece(what),
            },
            What::SeedPassphrase(i) => {
                if let Some(s) = self.seeds.get_mut(i) {
                    *s = true;
                }
                if let Some(s) = self.pass.get_mut(i) {
                    *s = true;
                }
            }
            What::Passphrase(i) | What::PassphraseFile(i) | What::PassphraseSealed(i) => {
                if let Some(s) = self.pass.get_mut(i) {
                    *s = true;
                }
            }
            What::Sheet | What::Wallet | What::WalletFile(_) | What::SoftwareFile => {
                self.wallet = true;
            }
            What::Share(j) | What::ShareFile(j, _) => {
                if let Some(s) = self.shares.get_mut(j) {
                    *s = true;
                }
            }
            What::VaultStick(_) => {}
            What::XorKept(..) | What::Slip39Kept(..) => self.push_piece(what),
        }
    }

    /// A piece of a set kept: the seeds the pieces kept so far rebuild.
    fn push_piece(&mut self, what: What) {
        self.seen.push(what);
        for i in self.needs.rebuilt(&self.seen) {
            if let Some(s) = self.seeds.get_mut(i) {
                *s = true;
            }
        }
    }

    /// The seeds that can sign, as a mask of places (the first 64).
    fn ok_mask(&self, shape: &Shape) -> u64 {
        (0..shape.seeds.len().min(64))
            .filter(|&i| self.seeds[i] && (!shape.seeds[i].passphrase || self.pass[i]))
            .fold(0, |m, i| m | 1 << i)
    }

    /// The seeds read here are enough to spend.
    fn spends(&self, shape: &Shape) -> bool {
        shape.spends(self.ok_mask(shape))
    }

    fn seeds_ok(&self, shape: &Shape) -> usize {
        (0..shape.seeds.len())
            .filter(|&i| self.seeds[i] && (!shape.seeds[i].passphrase || self.pass[i]))
            .count()
    }

    /// The description, whole or from shares that together hold every key:
    /// what Restore puts back. A seed kept beside a share is not counted;
    /// no route joins it to the share (`docs/BACKUP-FLOW.md` §17.5).
    fn wallet_ok(&self, shape: &Shape, a: &Answers) -> bool {
        if self.wallet {
            return true;
        }
        if !shape.splits || !self.shares.iter().any(|&s| s) {
            return false;
        }
        let plan = split_plan(shape.keys, shape.m, a.omit);
        (0..shape.keys).all(|k| {
            plan.iter()
                .enumerate()
                .any(|(j, row)| self.shares[j] && row.contains(&k))
        })
    }

    /// The wallet rebuilds: a quorum of seeds, and for more than one seed
    /// the description; one seed rebuilds its own wallet.
    fn rebuilds(&self, shape: &Shape, a: &Answers) -> bool {
        self.spends(shape) && (!shape.needs_description() || self.wallet_ok(shape, a))
    }

    /// The balance can be seen: the description, or the one seed of a
    /// one-key wallet.
    fn sees(&self, shape: &Shape, a: &Answers) -> bool {
        self.wallet_ok(shape, a) || (!shape.multi() && self.seeds_ok(shape) >= 1)
    }
}

/// Where a thing may be lost or found, on the map `boxes`: each place, a
/// stick of files, and each vault's own stick when no place keeps one.
fn spots(boxes: &[Spot]) -> Vec<At> {
    let mut v: Vec<At> = boxes
        .iter()
        .filter(|s| matches!(s.at, At::Place(_)))
        .map(|s| s.at)
        .collect();
    if boxes.iter().any(|s| s.at == At::Files) {
        v.push(At::Files);
    }
    for s in boxes {
        if let At::Vault(u) = s.at
            && sticks_of(boxes, u).is_empty()
        {
            v.push(s.at);
        }
    }
    v
}

/// The places that keep a stick with vault `v` on it, on the map `boxes`,
/// each once.
fn sticks_of(boxes: &[Spot], v: usize) -> Vec<usize> {
    let mut out: Vec<usize> = boxes
        .iter()
        .filter_map(|s| match s.at {
            At::Place(p) | At::Stick(p, _)
                if s.holds.iter().any(|(w, _)| *w == What::VaultStick(v)) =>
            {
                Some(p)
            }
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// What one spot gives whoever finds it alone: whether it spends, and
/// whether it sees the balance, each outright or only with the vault's
/// passphrase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alone {
    /// It spends.
    pub spend: Found,
    /// It sees the balance.
    pub balance: Found,
}

/// How an [`Alone`] line reads for the chart's colour, kept beside the
/// text itself ([`Alone::parts`]) so the two cannot drift apart: a case
/// added to one must be added to the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AloneKind {
    /// A vault's own seal ("Sealed"), not a spot's reach: the vault's
    /// own accent. Not an [`Alone`] case; a vault's spot never computes
    /// one (`glance::backup_nodes`).
    Sealed,
    /// Spends outright, in the clear: a warning.
    CanSpend,
    /// Nothing at all: good.
    Nothing,
    /// Sees the balance outright, without the vault: neutral.
    SeesBalance,
    /// Needs the vault's passphrase, to spend or to see the balance:
    /// the vault's own accent.
    NeedsVault,
}

impl Alone {
    /// The text and its [`AloneKind`] together, so a new case cannot add
    /// one without the other.
    fn parts(self) -> (&'static str, AloneKind) {
        match (self.spend, self.balance) {
            (Found::Yes, _) => (EN.plan_can_spend, AloneKind::CanSpend),
            (Found::OnlyWithVault, Found::Yes) => {
                (EN.plan_sees_the_balance_can, AloneKind::NeedsVault)
            }
            (Found::OnlyWithVault, _) => (EN.plan_can_spend_passphrase, AloneKind::NeedsVault),
            (Found::No, Found::Yes) => (EN.plan_sees_balance, AloneKind::SeesBalance),
            (Found::No, Found::OnlyWithVault) => (EN.plan_sees_the_balance, AloneKind::NeedsVault),
            (Found::No, Found::No) => (EN.plan_nothing, AloneKind::Nothing),
        }
    }

    /// The line the wallet's chart writes under a spot: "Cannot see
    /// balance", "Sees the balance", "Can spend", "Can spend with the
    /// vault's passphrase".
    pub fn text(self) -> &'static str {
        self.parts().0
    }

    /// The balance alone, as a place's header tag reads it beside its
    /// spend tag ([`Reach::tag`], `docs/BACKUP-FLOW.md` §17.22).
    pub fn balance_tag(self) -> (&'static str, AloneKind) {
        match self.balance {
            Found::Yes => (EN.plan_sees_balance, AloneKind::SeesBalance),
            Found::OnlyWithVault => (EN.plan_sees_the_balance, AloneKind::NeedsVault),
            Found::No => (EN.plan_nothing, AloneKind::Nothing),
        }
    }

    /// What [`Alone::text`] reads as, for the chart's colour
    /// (faraday-core's `glance::alone_color`), without the colour reading the
    /// words themselves.
    pub fn kind(self) -> AloneKind {
        self.parts().1
    }
}

/// Costs what `of` costs. What spot `at` gives whoever finds it alone:
/// what it holds, and each vault whose stick it keeps, read with that
/// vault's passphrase. The check's "One place found" lines are the most
/// any spot gives. A place is read with its sticks; a stick alone, as
/// itself.
pub fn alone(c: &Compute, shape: &Shape, a: &Answers, at: At) -> Alone {
    alone_on(shape, a, &Mapped::of(c, shape, a), at)
}

/// [`alone`] on the map `m`.
pub fn alone_on(shape: &Shape, a: &Answers, m: &Mapped, at: At) -> Alone {
    match at {
        At::Stick(..) => alone_in(shape, a, &m.map, at),
        _ => alone_in(shape, a, &with_parts(&m.places, a), at),
    }
}

/// The map `boxes` with each SeedQR drawn in part ([`Answers::part`]) at
/// its place, a secret there: what whoever finds the place finds. Not a
/// copy that rebuilds, so "Any one place lost" never reads this.
pub fn with_parts<'a>(boxes: &'a [Spot], a: &Answers) -> std::borrow::Cow<'a, [Spot]> {
    if a.part.is_empty() {
        return std::borrow::Cow::Borrowed(boxes);
    }
    let mut out = boxes.to_vec();
    for s in out.iter_mut().filter(|s| matches!(s.at, At::Place(_))) {
        for w in parts_at(a, s.at) {
            if !s.holds.iter().any(|(h, _)| *h == w) {
                s.holds.push((w, Tag::Secret));
            }
        }
    }
    std::borrow::Cow::Owned(out)
}

/// The SeedQR copies drawn in part at spot `at` ([`Answers::part`]).
pub(crate) fn parts_at(a: &Answers, at: At) -> Vec<What> {
    a.part
        .iter()
        .filter(|&&(p, _)| at == At::Place(p))
        .map(|&(_, i)| What::seed_qr(i))
        .collect()
}

/// Whether `what` at `at` is a SeedQR drawn in part ([`Answers::part`]).
pub fn is_part(a: &Answers, at: At, what: What) -> bool {
    matches!((at, what), (At::Place(p), What::Written(c))
        if c.is(KeyForm::Words, Writing::SeedQr, Medium::Paper) && a.part.contains(&(p, c.seed)))
}

/// How near place `p` brings a spend, counting seeds alone: the
/// description is public, so it is never what stands in the way
/// (`docs/BACKUP-FLOW.md` §17.22).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    /// The fewest other places that, with this one, hold enough seeds to
    /// sign. 0: this place spends alone.
    pub more: usize,
    /// This place gets there only with its vaults' passphrases; without
    /// them it needs more places, or cannot.
    pub vault: bool,
    /// The seeds this place gives to sign with, its vaults read, at most
    /// the seeds of one way to spend.
    pub seeds: usize,
    /// The seeds that way needs: the quorum, or for a wallet with several
    /// ways the one this place is closest to completing.
    pub of: usize,
    /// The search stopped at its bound ([`REACH_STEPS`]): `more` and
    /// `vault` are not worked out, and the tag says so.
    pub cut: bool,
}

/// Costs a map of the plan and a search over the places, at most the
/// quorum deep and [`REACH_STEPS`] long. What place `p` brings to a
/// spend: `None` when it keeps no seed, or no set of places adds up to a
/// spend. Every other place counts with its vaults read.
pub fn reach(c: &Compute, shape: &Shape, a: &Answers, p: usize) -> Option<Reach> {
    reach_on(shape, &Mapped::of(c, shape, a), p)
}

/// [`reach`] on the map `mapped`. Costs a search over the places, at most
/// the quorum deep and [`REACH_STEPS`] long.
pub fn reach_on(shape: &Shape, mapped: &Mapped, p: usize) -> Option<Reach> {
    let boxes: &[Spot] = &mapped.places;
    let m = shape.depth();
    let n = shape.seeds.len().min(64);
    let need: u64 = (0..n)
        .filter(|&i| shape.seeds[i].passphrase)
        .fold(0, |acc, i| acc | 1 << i);
    // A place as two masks: the seeds it keeps, the passphrases.
    let masks = |h: &Have| -> (u64, u64) {
        let bits = |v: &[bool]| {
            (0..n)
                .filter(|&i| v.get(i) == Some(&true))
                .fold(0u64, |acc, i| acc | 1 << i)
        };
        (bits(&h.seeds), bits(&h.pass))
    };
    let signs = |(s, ps): (u64, u64)| s & (ps | !need);
    let spends = |h: (u64, u64)| shape.spends(signs(h));
    let read = |q: usize, vaults: bool| -> (u64, u64) {
        let at = At::Place(q);
        let mut have = Have::none(shape, &mapped.needs);
        holds_in(boxes, at).into_iter().for_each(|w| have.add(w));
        if vaults {
            have = opened_in(boxes, &have, &reads_in(boxes, at));
        }
        masks(&have)
    };
    let places: Vec<usize> = spots(boxes)
        .into_iter()
        .filter_map(|at| match at {
            At::Place(q) => Some(q),
            _ => None,
        })
        .collect();
    if !places.contains(&p) {
        return None;
    }
    let open = read(p, true);
    if open.0 == 0 {
        return None;
    }
    let others: Vec<(u64, u64)> = places
        .iter()
        .filter(|&&q| q != p)
        .map(|&q| read(q, true))
        .collect();
    // Groups of places looked at, against the bound.
    let steps = std::cell::Cell::new(0usize);
    // `Err` once the bound is reached.
    let fewest = |start: (u64, u64)| -> Result<Option<usize>, ()> {
        // Only places that add something can help.
        let useful: Vec<(u64, u64)> = others
            .iter()
            .copied()
            .filter(|&(s, ps)| s & !start.0 != 0 || ps & !start.1 != 0)
            .collect();
        let most = useful.len().min(m);
        for k in 0..=most {
            if groups::reach_search(&useful, start, k, &spends, &steps)? {
                return Ok(Some(k));
            }
        }
        Ok(None)
    };
    let held = signs(open);
    let (seeds, of) = if shape.paths.is_empty() {
        ((held.count_ones() as usize).min(m), shape.m.max(1))
    } else {
        // The way this place has most of, the smaller on a tie.
        shape
            .paths
            .iter()
            .map(|&w| ((w & held).count_ones() as usize, w.count_ones() as usize))
            .max_by_key(|&(have, need)| (have, std::cmp::Reverse(need)))
            .unwrap_or((0, m))
    };
    let cut = Reach {
        more: 0,
        vault: false,
        seeds,
        of,
        cut: true,
    };
    let Ok(with) = fewest(open) else {
        return Some(cut);
    };
    let with = with?;
    let plain = read(p, false);
    let without = if plain == open {
        Some(with)
    } else {
        match fewest(plain) {
            Ok(w) => w,
            Err(()) => return Some(cut),
        }
    };
    Some(Reach {
        more: with,
        vault: without != Some(with),
        seeds,
        of,
        cut: false,
    })
}

/// What spot `at` holds on the map `boxes`, in order.
pub fn holds_at(boxes: &[Spot], at: At) -> Vec<What> {
    holds_in(boxes, at)
}

/// What a spot holds, on the map `boxes`.
fn holds_in(boxes: &[Spot], at: At) -> Vec<What> {
    boxes
        .iter()
        .filter(|s| s.at == at)
        .flat_map(|s| s.holds.iter().map(|(w, _)| *w))
        .collect()
}

/// The vaults a spot can be read from: the ones whose stick a place keeps,
/// or a vault's own stick.
fn reads_in(boxes: &[Spot], at: At) -> Vec<usize> {
    let made = |v: usize| boxes.iter().any(|s| s.at == At::Vault(v));
    match at {
        At::Vault(v) if made(v) => vec![v],
        At::Vault(_) => Vec::new(),
        at => holds_in(boxes, at)
            .into_iter()
            .filter_map(|w| match w {
                What::VaultStick(v) if made(v) => Some(v),
                _ => None,
            })
            .collect(),
    }
}

/// `have`, with what `vaults` hold read too.
fn opened_in(boxes: &[Spot], have: &Have, vaults: &[usize]) -> Have {
    let mut with = have.clone();
    for &v in vaults {
        holds_in(boxes, At::Vault(v))
            .into_iter()
            .for_each(|w| with.add(w));
    }
    with
}

fn alone_in(shape: &Shape, a: &Answers, boxes: &[Spot], at: At) -> Alone {
    let mut have = Have::none(shape, &a.set_needs());
    if !matches!(at, At::Vault(_)) {
        holds_in(boxes, at).into_iter().for_each(|w| have.add(w));
    }
    let with = opened_in(boxes, &have, &reads_in(boxes, at));
    let found = |ok: &dyn Fn(&Have) -> bool| {
        if ok(&have) {
            Found::Yes
        } else if ok(&with) {
            Found::OnlyWithVault
        } else {
            Found::No
        }
    };
    Alone {
        // Seeds alone spend: the description is public (§17.22).
        spend: found(&|h| h.spends(shape)),
        balance: found(&|h| h.sees(shape, a)),
    }
}

/// Costs a map of the plan and a search over its places: computes the
/// check, every place lost in turn, and every place found. Each vault is
/// read, with its passphrase, from a place that keeps its stick, or from
/// its own stick. A place is lost or found with its sticks.
pub fn check(c: &Compute, shape: &Shape, a: &Answers) -> Check {
    Mapped::of(c, shape, a).check(c, shape, a)
}

/// The check of the map `boxes`.
fn check_of(shape: &Shape, a: &Answers, boxes: &[Spot]) -> Check {
    let places = spots(boxes);
    let lost = places
        .iter()
        .map(|&gone| lost_one(shape, a, boxes, &places, Some(gone)))
        .min()
        .unwrap_or(Lost::Yes);
    let mut spend = Found::No;
    let mut balance = Found::No;
    // A SeedQR drawn in part is a secret at its place when the place is
    // found, and no copy when another is lost (§14.7 item 3).
    let found_in = with_parts(boxes, a);
    for &at in &places {
        let found = alone_in(shape, a, &found_in, at);
        spend = spend.max(found.spend);
        balance = balance.max(found.balance);
    }
    Check {
        lost,
        spend,
        balance,
        // A single key has one place at most: its every secret there is
        // no warning (§17.19).
        one_place: one_place_in(shape, &found_in, &a.set_needs())
            .filter(|_| codex32::max_places_of(shape, a) > 1),
        single: places.len() == 1,
        // An Electrum seed's extension is set when its key is made: none is added after.
        passphrase_apart: shape.seeds.len() == 1
            && shape.seeds[0].here
            && !shape.seeds[0].passphrase
            && !shape.seeds[0].electrum,
    }
}

/// Costs what `of` costs. The place that holds every secret of the
/// wallet: every seed of the wallet, loaded here or not, in any form
/// (words, SeedQR, a seed file on the place's stick of files, a vault
/// whose stick is there; a seed file on the stick of files, and a seed
/// kept on its own device, are at no place), and every passphrase of
/// those seeds (on paper there, or in a vault whose stick is there). It
/// is also the place that holds a seed with its own passphrase,
/// whatever else is elsewhere (`docs/BACKUP-FLOW.md` §10.3).
pub fn all_at_one_place(c: &Compute, shape: &Shape, a: &Answers) -> Option<usize> {
    all_at_one_place_on(shape, &Mapped::of(c, shape, a))
}

/// [`all_at_one_place`] on the map `m`.
pub fn all_at_one_place_on(shape: &Shape, m: &Mapped) -> Option<usize> {
    one_place_in(shape, &m.places, &m.needs)
}

/// [`all_at_one_place`] on the map `boxes`.
fn one_place_in(shape: &Shape, boxes: &[Spot], needs: &sets::Needs) -> Option<usize> {
    if shape.watch_only() {
        return None;
    }
    let seeds: Vec<usize> = (0..shape.seeds.len()).collect();
    let places: Vec<usize> = boxes
        .iter()
        .filter_map(|s| match s.at {
            At::Place(p) => Some(p),
            _ => None,
        })
        .collect();
    let holds = |s: &Spot, f: &dyn Fn(What) -> bool| s.holds.iter().any(|(w, _)| f(*w));
    // A vault holding `f`, whose stick is at place `p`.
    let in_vault_at = |p: usize, f: &dyn Fn(What) -> bool| {
        boxes.iter().any(|s| match s.at {
            At::Vault(v) => holds(s, f) && sticks_of(boxes, v).contains(&p),
            _ => false,
        })
    };
    // Enough pieces of a seed's set at `p`, on paper or in a vault
    // whose stick is there, are the seed.
    let pieces_at = |p: usize| -> Vec<What> {
        boxes
            .iter()
            .filter(|s| {
                s.at == At::Place(p)
                    || matches!(s.at, At::Vault(v) if sticks_of(boxes, v).contains(&p))
            })
            .flat_map(|s| s.holds.iter().map(|(w, _)| *w))
            .filter(|&w| sets::piece_of(w).is_some())
            .collect()
    };
    let seed_at = |i: usize, p: usize| {
        boxes
            .iter()
            .any(|s| s.at == At::Place(p) && holds(s, &|w| seed_form(w) == Some(i)))
            || in_vault_at(p, &|w| w == What::Seed(i) || w == What::SeedPassphrase(i))
            || (needs.covers(i) && needs.enough(i, &pieces_at(p)))
    };
    let pass_at = |i: usize, p: usize| {
        boxes.iter().any(|s| {
            s.at == At::Place(p)
                && holds(s, &|w| {
                    w == What::Passphrase(i) || w == What::PassphraseFile(i)
                })
        }) || in_vault_at(p, &|w| {
            w == What::SeedPassphrase(i) || w == What::PassphraseSealed(i)
        })
    };
    for &p in &places {
        if seeds
            .iter()
            .all(|&i| seed_at(i, p) && (!shape.seeds[i].passphrase || pass_at(i, p)))
        {
            return Some(p);
        }
    }
    places.iter().copied().find(|&p| {
        seeds
            .iter()
            .any(|&i| shape.seeds[i].passphrase && seed_at(i, p) && pass_at(i, p))
    })
}

/// What is left with spot `gone` lost (none: with nothing lost), of
/// `places` on the map `boxes`.
fn lost_one(shape: &Shape, a: &Answers, boxes: &[Spot], places: &[At], gone: Option<At>) -> Lost {
    let mut have = Have::none(shape, &a.set_needs());
    let mut readable: Vec<usize> = Vec::new();
    for &at in places.iter().filter(|&&at| Some(at) != gone) {
        if !matches!(at, At::Vault(_)) {
            holds_in(boxes, at).into_iter().for_each(|w| have.add(w));
        }
        readable.extend(reads_in(boxes, at));
    }
    holds_in(boxes, At::Software)
        .into_iter()
        .for_each(|w| have.add(w));
    holds_in(boxes, At::Away)
        .into_iter()
        .for_each(|w| have.add(w));
    if have.rebuilds(shape, a) {
        Lost::Yes
    } else if !readable.is_empty() && opened_in(boxes, &have, &readable).rebuilds(shape, a) {
        Lost::WithVault
    } else {
        Lost::No
    }
}

/// The seed a copy outside a vault is of: its words or SeedQR by hand,
/// its words file or its SeedQR picture.
fn seed_form(w: What) -> Option<usize> {
    match w {
        What::Written(c) if matches!(c.form, KeyForm::Words | KeyForm::Electrum) => Some(c.seed),
        _ => None,
    }
}

/// Where seed `i` is kept on the map `boxes` (by place): each place with
/// its words, SeedQR or a file of it on a stick there, the stick of files,
/// each vault that holds it.
fn seed_spots(boxes: &[Spot], i: usize, needs: &sets::Needs) -> Vec<At> {
    let has = |s: &Spot, f: &dyn Fn(What) -> bool| s.holds.iter().any(|(w, _)| f(*w));
    // A seed kept as a set is kept where its pieces are, once enough are
    // kept anywhere to rebuild it (§9.5).
    if needs.covers(i) {
        let all: Vec<What> = boxes
            .iter()
            .flat_map(|s| s.holds.iter().map(|(w, _)| *w))
            .collect();
        if needs.enough(i, &all) {
            return boxes
                .iter()
                .filter(|s| {
                    has(s, &|w| {
                        sets::piece_of(w) == Some(i) && needs.counts(i, w, &all)
                    })
                })
                .map(|s| s.at)
                .collect();
        }
    }
    let mut out: Vec<At> = boxes
        .iter()
        .filter(|s| matches!(s.at, At::Place(_)) && has(s, &|w| seed_form(w) == Some(i)))
        .map(|s| s.at)
        .collect();
    if boxes
        .iter()
        .any(|s| s.at == At::Files && has(s, &|w| w == What::seed_file(i)))
    {
        out.push(At::Files);
    }
    out.extend(
        boxes
            .iter()
            .filter(|s| {
                matches!(s.at, At::Vault(_))
                    && has(s, &|w| w == What::Seed(i) || w == What::SeedPassphrase(i))
            })
            .map(|s| s.at),
    );
    out
}

/// Where seed `i`'s passphrase is kept on the map `boxes` (by place):
/// each place that keeps it written or as a file on a stick there, each
/// vault that holds it with its seed.
fn pass_spots(boxes: &[Spot], i: usize) -> Vec<At> {
    boxes
        .iter()
        .filter(|s| {
            s.holds.iter().any(|(w, _)| match s.at {
                At::Place(_) => *w == What::Passphrase(i) || *w == What::PassphraseFile(i),
                At::Vault(_) => *w == What::SeedPassphrase(i) || *w == What::PassphraseSealed(i),
                _ => false,
            })
        })
        .map(|s| s.at)
        .collect()
}

/// Costs what `of` costs. Why "Any one place lost" reads No, as a line
/// under the check: the first spot whose loss leaves too little, and
/// the seed or passphrase kept only there. `name` names a place, `noun`
/// is the medium ("stick"). None when the check does not read No.
pub fn lost_why(
    c: &Compute,
    shape: &Shape,
    a: &Answers,
    name: &dyn Fn(usize) -> Text,
    noun: &str,
) -> Option<Text> {
    lost_why_on(shape, a, &Mapped::of(c, shape, a), name, noun)
}

/// [`lost_why`] on the map `m`.
pub fn lost_why_on(
    shape: &Shape,
    a: &Answers,
    m: &Mapped,
    name: &dyn Fn(usize) -> Text,
    noun: &str,
) -> Option<Text> {
    let boxes: &[Spot] = &m.places;
    let places = spots(boxes);
    // A single place: "No: a single place" says why (§17.19); a seed kept
    // nowhere still says so.
    if places.len() == 1 {
        return kept_nowhere_on(shape, m, &shape.here());
    }
    let gone = places
        .iter()
        .copied()
        .find(|&g| lost_one(shape, a, boxes, &places, Some(g)) == Lost::No)?;
    let stick_text = |v: usize| -> Text {
        let at: Vec<Text> = sticks_of(boxes, v).into_iter().map(name).collect();
        if at.is_empty() {
            Text::of(EN.plan_at_no_place)
        } else {
            Text::fill(EN.plan_lost_at, &[&Text::joined(&at, ", ")])
        }
    };
    // A thing kept at `at` is lost with `gone`: there, or in a vault whose
    // every stick is there.
    let with_gone = |at: At| -> bool {
        at == gone
            || matches!(at, At::Vault(v) if sticks_of(boxes, v)
                .into_iter()
                .all(|p| At::Place(p) == gone))
    };
    let only = |list: &[At]| -> Option<Text> {
        match list {
            [At::Vault(v)] => Some(Text::fill(
                EN.plan_lost_vault_medium,
                &[&Text::num(*v as u64 + 1), noun, &stick_text(*v)],
            )),
            [At::Place(p)] => Some(name(*p)),
            [At::Files] => Some(Text::fill(EN.plan_the_of_files, &[noun])),
            _ => None,
        }
    };
    for i in shape.vaultable() {
        let seed = &shape.seeds[i].name;
        let kept = seed_spots(boxes, i, &m.needs);
        // A seed kept as shares that no vault of the plan holds is the
        // plan's board line, not a seed kept nowhere.
        if kept.is_empty() && shape.seeds[i].shares {
            continue;
        }
        if kept.is_empty() {
            return Some(Text::fill(EN.plan_seed_is_kept_nowhere, &[seed]));
        }
        if kept.iter().all(|&at| with_gone(at)) {
            let (template, what) = match only(&kept) {
                Some(w) if matches!(kept[0], At::Vault(_)) => (EN.plan_lost_in, w),
                Some(w) if kept[0] == At::Files => (EN.plan_lost_on, w),
                Some(w) => (EN.plan_lost_at, w),
                None => (EN.plan_lost_with, name_at(gone, name, noun)),
            };
            let line = Text::fill(template, &[&what]);
            return Some(Text::fill(EN.plan_seed_is_kept_only, &[seed, &line]));
        }
        if shape.seeds[i].passphrase {
            let pass = pass_spots(boxes, i);
            if pass.is_empty() {
                return Some(Text::fill(EN.plan_the_passphrase, &[seed]));
            }
            if pass.iter().all(|&at| with_gone(at)) {
                return Some(Text::fill(
                    EN.plan_lost_passphrase_only,
                    &[seed, &name_at(gone, name, noun)],
                ));
            }
        }
    }
    // The seeds are there without it, the description is not (§17.19
    // item 5): the line names the description.
    let mut have = Have::none(shape, &a.set_needs());
    let mut readable: Vec<usize> = Vec::new();
    for &at in places.iter().filter(|&&at| at != gone) {
        if !matches!(at, At::Vault(_)) {
            holds_in(boxes, at).into_iter().for_each(|w| have.add(w));
        }
        readable.extend(reads_in(boxes, at));
    }
    for at in [At::Software, At::Away] {
        holds_in(boxes, at).into_iter().for_each(|w| have.add(w));
    }
    let have = opened_in(boxes, &have, &readable);
    if have.spends(shape) && !have.wallet_ok(shape, a) {
        return Some(Text::fill(
            EN.plan_without_no_description,
            &[&name_at(gone, name, noun)],
        ));
    }
    Some(Text::fill(
        EN.plan_without_the_rest,
        &[&name_at(gone, name, noun)],
    ))
}

/// A spot as the why line names it.
fn name_at(at: At, name: &dyn Fn(usize) -> Text, noun: &str) -> Text {
    match at {
        At::Place(p) | At::Stick(p, _) => name(p),
        At::Vault(v) => Text::fill(EN.plan_vault, &[&Text::num(v as u64 + 1)]),
        At::Files => Text::fill(EN.plan_the_of_files, &[noun]),
        At::Software => Text::of(EN.plan_the_software),
        At::Away => Text::of(EN.plan_the_devices),
    }
}

/// Costs what `of` costs. The first of `seeds` (made here) the plan
/// keeps no copy of, or whose passphrase it keeps nowhere: the line
/// said in place of Make the checklist (`docs/WALLETS.md` §13). A
/// copy on a stick counts as kept: a seed's file or SeedQR picture, its
/// passphrase's file, a vault on a stick (F31: the hold lasts until
/// that stick is written).
pub fn kept_nowhere(c: &Compute, shape: &Shape, a: &Answers, seeds: &[usize]) -> Option<Text> {
    kept_nowhere_on(shape, &Mapped::of(c, shape, a), seeds)
}

/// [`kept_nowhere`] on the map `m`, a seed past the checklist's numbers first.
pub fn kept_nowhere_on(shape: &Shape, m: &Mapped, seeds: &[usize]) -> Option<Text> {
    if let Some(past) = text::past_checklist(shape) {
        return Some(past);
    }
    let boxes: &[Spot] = &m.places;
    for &i in seeds {
        let Some(seed) = shape.seeds.get(i).filter(|s| s.here) else {
            continue;
        };
        if seed_spots(boxes, i, &m.needs).is_empty() {
            return Some(Text::fill(EN.plan_seed_is_kept_nowhere, &[&seed.name]));
        }
        if seed.passphrase && pass_spots(boxes, i).is_empty() {
            return Some(Text::fill(EN.plan_the_passphrase, &[&seed.name]));
        }
    }
    None
}

/// Costs what `of` costs. Whether the plan needs the stick of public
/// files that goes to an online computer (`docs/BACKUP-FLOW.md` §10.2):
/// sheets or shares on paper to print, the description as files on the
/// stick of files, or the software given its text form. Files kept at a
/// place go on a stick there instead (§17.2, §17.4).
pub fn public_stick(c: &Compute, shape: &Shape, a: &Answers) -> bool {
    public_stick_on(a, &Mapped::of(c, shape, a))
}

/// [`public_stick`] on the map `m`.
pub fn public_stick_on(a: &Answers, m: &Mapped) -> bool {
    let boxes: &[Spot] = &m.map;
    let software = boxes.iter().any(|s| s.at == At::Software);
    boxes.iter().any(|s| {
        (matches!(s.at, At::Place(_))
            && s.holds
                .iter()
                .any(|(w, _)| matches!(w, What::Sheet | What::Share(_))))
            || (s.at == At::Files && s.holds.iter().any(|(w, _)| *w == What::Wallet))
    }) || (software && (a.form[form::TEXT] || m.text_files))
}

/// Whether `w` is a file: kept on a stick, never on paper or in a vault.
pub fn is_file(w: What) -> bool {
    match w {
        What::Written(c) => c.medium == Medium::File,
        What::PassphraseFile(_)
        | What::WalletFile(_)
        | What::ShareFile(..)
        | What::SoftwareFile => true,
        What::Passphrase(_)
        | What::Sheet
        | What::Share(_)
        | What::VaultStick(_)
        | What::Seed(_)
        | What::SeedPassphrase(_)
        | What::PassphraseSealed(_)
        | What::Wallet
        | What::XorKept(..)
        | What::Slip39Kept(..) => false,
    }
}

/// One thing the checklist asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// Print the blank templates: one per paper seed copy.
    Templates,
    /// Copy seed `i` by hand and check it.
    Copy(usize),
    /// Seed `i`'s codex32 strings on paper: each copy checked
    /// (`docs/CODEX32.md` §9.4).
    Codex32(usize),
    /// Seed `i`'s Seed XOR parts on paper: each part checked by its
    /// words typed back (`docs/decisions/F276.md`).
    Parts(usize),
    /// Write seed `i`'s passphrase on paper and check it
    /// (`docs/WALLETS.md` §13).
    Passphrase(usize),
    /// Make vault `v` and save into it its seeds, and the wallet where
    /// the plan puts it there.
    Vault(usize),
    /// The seeds as files on the stick of files of a plan saved before
    /// the places kept files, past the secret sheet.
    SeedFiles,
    /// Seed `i`'s Krux code, made and checked (`docs/KEF.md` §15.1): one
    /// per seed with a code anywhere on the map.
    KefCode(usize),
    /// The wallet sheet or the shares, on paper.
    Sheets,
    /// The public files for the software and form chosen.
    PublicFiles,
    /// Show the descriptor to the watch-only software.
    ShowDescriptor,
    /// One envelope per place.
    Envelopes,
    /// Write to sticks: one lock, then each stick by place
    /// (`docs/BACKUP-FLOW.md` §10.2), each with the files the plan keeps
    /// on it, made then (§17.12 item 6).
    Sticks,
}

/// Costs a map of the plan: the checklist, only what the plan needs, in
/// the order to do it. A stick's files are no item of their own: they are
/// made and written with their stick (`docs/BACKUP-FLOW.md` §17.12 item
/// 6).
pub fn checklist(c: &Compute, shape: &Shape, a: &Answers) -> Vec<Item> {
    checklist_on(shape, a, &Mapped::of(c, shape, a))
}

/// [`checklist`] on the map `m`.
pub fn checklist_on(shape: &Shape, a: &Answers, m: &Mapped) -> Vec<Item> {
    let boxes: &[Spot] = &m.map;
    let at_places = |f: &dyn Fn(What) -> bool| {
        boxes
            .iter()
            .filter(|s| matches!(s.at, At::Place(_)))
            .any(|s| s.holds.iter().any(|(w, _)| f(*w)))
    };
    let mut out = Vec::new();
    // Each seed here: its copy by hand, then its passphrase on paper.
    let mut paper = Vec::new();
    for i in shape.here() {
        if at_places(&|w| w.words_seed_on(Medium::Paper) == Some(i)) {
            paper.push(Item::Copy(i));
        }
        if at_places(
            &|w| matches!(w, What::Written(c) if c.form == KeyForm::Codex32 && c.on_paper() && c.seed == i),
        ) {
            paper.push(Item::Codex32(i));
        }
        if at_places(&|w| matches!(w, What::Written(c) if c.form == KeyForm::Xor && c.seed == i)) {
            paper.push(Item::Parts(i));
        }
        if at_places(&|w| w == What::Passphrase(i)) {
            paper.push(Item::Passphrase(i));
        }
    }
    let kef_paper = shape.here().into_iter().any(|i| kef_paper_on(m, i));
    // A copy of an Electrum seed's words has no blank template.
    let words_paper = at_places(&|w| w.templated_words_seed().is_some());
    if kef_paper || words_paper || paper.iter().any(|i| matches!(i, Item::Codex32(_))) {
        out.push(Item::Templates);
    }
    out.extend(paper);
    out.extend(boxes.iter().filter_map(|s| match s.at {
        At::Vault(v) => Some(Item::Vault(v)),
        _ => None,
    }));
    let files = holds_in(boxes, At::Files);
    if files.iter().any(
        |w| matches!(w, What::Written(c) if c.is(KeyForm::Words, Writing::Words, Medium::File)),
    ) {
        out.push(Item::SeedFiles);
    }
    // A Krux code on a stick or on Paper: one item for the seed, made once.
    for i in shape.here() {
        if boxes.iter().any(|s| {
            s.holds.iter().any(
                |(w, _)| matches!(w, What::Written(c) if c.form == KeyForm::Krux && c.seed == i),
            )
        }) {
            out.push(Item::KefCode(i));
        }
    }
    if at_places(&|w| matches!(w, What::Sheet | What::Share(_))) {
        out.push(Item::Sheets);
    }
    let software = boxes.iter().any(|s| s.at == At::Software);
    let forms = a.form_in(shape);
    if files.contains(&What::Wallet) || (software && forms[form::TEXT]) {
        out.push(Item::PublicFiles);
    }
    if software && forms[form::QR] {
        out.push(Item::ShowDescriptor);
    }
    out.push(Item::Envelopes);
    // A stick to write: a stick at a place, the stick of files, or the
    // public files and sheets to take to an online computer.
    let stick = boxes
        .iter()
        .any(|s| matches!(s.at, At::Files | At::Stick(..)))
        || out
            .iter()
            .any(|i| matches!(i, Item::Sheets | Item::PublicFiles));
    if stick {
        out.push(Item::Sticks);
    }
    out
}

/// What a check of a copy by hand was of, as it is kept: the output
/// typed back or scanned (`docs/KEY-FORMS.md` §5), or the passphrase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyOf {
    /// The seed's copy written as this: the words checked by typing them
    /// back, a SeedQR by scanning the drawn grid.
    Output(Writing),
    /// The passphrase on paper, checked by typing it back
    /// (`docs/WALLETS.md` §13): no output of the key, so not a copy of
    /// the seed.
    Passphrase,
}

impl CopyOf {
    /// The words.
    pub const WORDS: CopyOf = CopyOf::Output(Writing::Words);
    /// The SeedQR.
    pub const SEED_QR: CopyOf = CopyOf::Output(Writing::SeedQr);
}

/// The forms seed `i`'s copies by hand take on the map: the words, a
/// SeedQR, or both (`docs/WALLETS.md` §13).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CopyForms {
    /// A copy of the words at a place.
    pub words: bool,
    /// A copy of the SeedQR at a place.
    pub seedqr: bool,
}

/// What checking seed `i`'s copies asks for (`docs/WALLETS.md` §13).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CopyChecks {
    /// The words are typed back.
    pub typed: bool,
    /// The drawn SeedQR is scanned.
    pub scan: bool,
}

impl CopyForms {
    /// What checking asks for. A scan needs a camera and a SeedQR the
    /// seed's list has (`english`: the list is the English one); a SeedQR
    /// copy checked another way is checked by its typed words.
    pub fn checks(self, camera: bool, english: bool) -> CopyChecks {
        let scan = self.seedqr && camera && english;
        CopyChecks {
            typed: self.words || (self.seedqr && !scan),
            scan,
        }
    }
}

/// Costs what `of` costs. The forms of seed `i`'s copies at the places
/// of the plan's map: the map's `Words(i)` and `SeedQr(i)`, whether
/// from the seeds question or from the board's placed chips and the
/// chart's edits. Builds the map.
pub fn copy_forms(c: &Compute, shape: &Shape, a: &Answers, i: usize) -> CopyForms {
    copy_forms_on(&Mapped::of(c, shape, a), i)
}

/// [`copy_forms`] on the map `m`.
pub fn copy_forms_on(m: &Mapped, i: usize) -> CopyForms {
    let boxes: &[Spot] = &m.map;
    let at = |f: &dyn Fn(What) -> bool| {
        boxes
            .iter()
            .filter(|s| matches!(s.at, At::Place(_)))
            .any(|s| s.holds.iter().any(|(h, _)| f(*h)))
    };
    CopyForms {
        // BIP-39's words or Electrum's.
        words: at(&|h| h.is_words() && h.words_seed_on(Medium::Paper) == Some(i)),
        seedqr: at(&|h| h == What::seed_qr(i)),
    }
}

/// Costs what `of` costs. How many blank templates of words the plan
/// prints: one per paper copy of a seed's BIP-39 words or SeedQR, in every
/// place (an Electrum seed's words have none).
pub fn templates(c: &Compute, shape: &Shape, a: &Answers) -> usize {
    templates_on(shape, &Mapped::of(c, shape, a))
}

/// [`templates`] on the map `m`.
pub fn templates_on(shape: &Shape, m: &Mapped) -> usize {
    m.map
        .iter()
        .filter(|s| matches!(s.at, At::Place(_)))
        .map(|s| {
            (0..shape.seeds.len())
                .filter(|&i| {
                    s.holds
                        .iter()
                        .any(|(w, _)| w.templated_words_seed() == Some(i))
                })
                .count()
        })
        .sum()
}

/// Whether seed `i`'s Krux code is on Paper at some place of the map
/// (`docs/KEF.md` §15.1).
pub fn kef_paper_on(m: &Mapped, i: usize) -> bool {
    kef_paper_places(m, i) > 0
}

/// How many places of the map hold seed `i`'s Krux code on Paper: one
/// blank template each (`docs/KEF.md` §15.5).
pub fn kef_paper_places(m: &Mapped, i: usize) -> usize {
    m.map
        .iter()
        .filter(|s| matches!(s.at, At::Place(_)))
        .filter(|s| s.holds.iter().any(|(w, _)| *w == What::kef_code_paper(i)))
        .count()
}

/// **Not on Paper** for seed `i`'s Krux code (`docs/KEF.md` §15.1): the
/// code on Paper comes off every place, and the plan is the edited map
/// from then on (§9.7). A copy on a stick stays. Costs a map of the plan.
pub fn kef_not_on_paper(shape: &Shape, a: &Answers, i: usize) -> Answers {
    let mut out = a.clone();
    let mut m = stored_map(shape, a);
    let at: Vec<At> = m
        .iter()
        .filter(|s| matches!(s.at, At::Place(_)))
        .filter(|s| s.holds.iter().any(|(w, _)| *w == What::kef_code_paper(i)))
        .map(|s| s.at)
        .collect();
    if at.is_empty() {
        return out;
    }
    for p in at {
        m = without(&m, p, What::kef_code_paper(i));
    }
    out.set_map(m);
    out
}

/// **Keep the words only** for seed `i` (`docs/WALLETS.md` §13):
/// each place's SeedQR of the seed becomes its words, not added where
/// the place keeps them already, and stays on the map drawn in part
/// ([`Answers::part`]): the device cannot tell how much of the grid was
/// drawn. A plan with no edits, where no other seed keeps a SeedQR,
/// stays its answers: the seeds question's SeedQR row unticked and its
/// words row ticked. Else the map is edited and is the plan from then on
/// (§9.7). Costs a map of the plan.
pub fn keep_words(shape: &Shape, a: &Answers, i: usize) -> Answers {
    let mut out = a.clone();
    let stored = stored_map(shape, a);
    let at: Vec<usize> = stored
        .iter()
        .filter_map(|s| match s.at {
            At::Place(p) if s.holds.iter().any(|(w, _)| *w == What::seed_qr(i)) => Some(p),
            _ => None,
        })
        .collect();
    if at.is_empty() {
        return out;
    }
    let others = stored.iter().any(|s| {
        s.holds
            .iter()
            .any(|(w, _)| matches!(w, What::Written(c) if c.is(KeyForm::Words, Writing::SeedQr, Medium::Paper) && c.seed != i))
    });
    if a.map.is_none() && !others {
        out.seeds[seeds::SEEDQR] = false;
        out.seeds[seeds::WORDS] = true;
    } else {
        let mut m = stored;
        for &p in &at {
            m = without(&m, At::Place(p), What::seed_qr(i));
            m = with_added(&m, At::Place(p), What::words(i));
        }
        out.set_map(m);
    }
    for p in at {
        if !out.part.contains(&(p, i)) {
            out.part.push((p, i));
        }
    }
    out
}

// ---------------------------------------------------------------------
// Edits on the chart (`docs/WALLETS.md` §12)
// ---------------------------------------------------------------------

/// A change to where things are kept, made on the wallet's chart. Each
/// makes the map itself the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// Add a thing at a spot: another copy, or a thing saved into a
    /// vault. A place past the last is a new place.
    Add(At, What),
    /// Move a thing from one spot to another; a place past the last is
    /// a new place.
    Move(At, What, At),
    /// Take a thing off the map: the copy destroyed, or removed from the
    /// plan.
    Drop(At, What),
    /// Remove place `p`, each thing in it moved to the place
    /// [`Edit::RemovePlace`]'s caller chose, or off the map.
    RemovePlace(usize),
    /// Take a stick of files, or the software, off the plan with all it
    /// holds.
    Clear(At),
}

/// The number of places on the map `boxes`.
pub fn places_of(boxes: &[Spot]) -> usize {
    boxes
        .iter()
        .filter(|s| matches!(s.at, At::Place(_)))
        .count()
}

/// Whether `w` is kept on a stick rather than on paper: a vault's stick,
/// or a file (`docs/BACKUP-FLOW.md` §17.3).
pub fn on_stick(w: What) -> bool {
    matches!(w, What::VaultStick(_)) || is_file(w)
}

/// The number of sticks place `p` keeps on the map `boxes`.
pub fn sticks_at(boxes: &[Spot], p: usize) -> usize {
    boxes
        .iter()
        .filter(|s| matches!(s.at, At::Stick(q, _) if q == p))
        .count()
}

/// The vaults stick `s` at place `p` carries, in vault order.
pub fn stick_vaults(boxes: &[Spot], p: usize, s: usize) -> Vec<usize> {
    let mut out: Vec<usize> = holds_in(boxes, At::Stick(p, s))
        .into_iter()
        .filter_map(|w| match w {
            What::VaultStick(v) => Some(v),
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out
}

/// The first of [`stick_vaults`].
pub fn stick_vault(boxes: &[Spot], p: usize, s: usize) -> Option<usize> {
    stick_vaults(boxes, p, s).first().copied()
}

/// The map `boxes` with each place's sticks folded into the place: what
/// a place keeps, on paper or on any stick there, each thing once. The
/// checks read a place this way: whoever finds a place finds its sticks.
pub fn by_place(boxes: &[Spot]) -> Vec<Spot> {
    let mut out: Vec<Spot> = boxes
        .iter()
        .filter(|s| !matches!(s.at, At::Stick(..)))
        .cloned()
        .collect();
    for s in boxes {
        let At::Stick(p, _) = s.at else {
            continue;
        };
        if let Some(place) = out.iter_mut().find(|x| x.at == At::Place(p)) {
            for &(w, t) in &s.holds {
                if !place.holds.iter().any(|(x, _)| *x == w) {
                    place.holds.push((w, t));
                }
            }
        }
    }
    out
}

/// Costs a map of the plan (through `map`). The map as places keep it:
/// [`map`] with each place's sticks folded into it ([`by_place`]).
pub fn place_map(c: &Compute, shape: &Shape, a: &Answers) -> Vec<Spot> {
    by_place(&map(c, shape, a))
}

/// The map `boxes` with its sticks in order (`docs/BACKUP-FLOW.md`
/// §17.4): a vault's stick or a file held by a place itself, as a plan
/// saved before the sticks keeps them, goes on a stick there, each vault
/// on a stick of its own in vault order and the files on a stick of files
/// after them; a stick that holds nothing goes; each place's sticks are
/// numbered from 0 in order and follow their place; a stick at no place
/// goes.
fn tidy_sticks(boxes: Vec<Spot>) -> Vec<Spot> {
    // Each stick's place and what it holds, in order: the sticks the map
    // has, then those a place itself held.
    let mut sticks: Vec<(usize, Holds)> = Vec::new();
    let mut moved: Vec<(usize, Holds)> = Vec::new();
    let mut ordered: Vec<(usize, Spot)> = boxes.into_iter().enumerate().collect();
    // Sticks in their own order, whatever order the spots came in.
    ordered.sort_by_key(|(n, s)| match s.at {
        At::Stick(_, k) => (1, k, *n),
        _ => (0, 0, *n),
    });
    let mut rest: Vec<Spot> = Vec::new();
    for (_, mut s) in ordered {
        match s.at {
            At::Stick(p, _) => sticks.push((p, s.holds)),
            At::Place(p) => {
                let (on, paper): (Holds, Holds) =
                    s.holds.into_iter().partition(|(w, _)| on_stick(*w));
                s.holds = paper;
                let (mut vaults, files): (Holds, Holds) = on
                    .into_iter()
                    .partition(|(w, _)| matches!(w, What::VaultStick(_)));
                vaults.sort_by_key(|(w, _)| match w {
                    What::VaultStick(v) => *v,
                    _ => 0,
                });
                moved.extend(vaults.into_iter().map(|v| (p, vec![v])));
                moved.push((p, files));
                rest.push(s);
            }
            _ => rest.push(s),
        }
    }
    sticks.extend(moved);
    sticks.retain(|(_, holds)| !holds.is_empty());
    let mut out = Vec::with_capacity(rest.len() + sticks.len());
    for s in rest {
        let at = s.at;
        out.push(s);
        if let At::Place(p) = at {
            let mine = sticks.iter().filter(|(q, _)| *q == p);
            for (k, (_, holds)) in mine.enumerate() {
                out.push(Spot {
                    at: At::Stick(p, k),
                    holds: holds.clone(),
                });
            }
        }
    }
    out
}

/// What a spot holds, each with its tag.
type Holds = Vec<(What, Tag)>;

/// Where at place `p` of the map `boxes` a thing kept on a stick goes
/// when it is added to the place itself: nowhere when a stick there
/// keeps it already; a vault's stick on a stick of its own; a file on
/// the place's first stick with no vault (its stick of files), or a new
/// one.
fn stick_for(boxes: &[Spot], p: usize, w: What) -> Option<usize> {
    let n = sticks_at(boxes, p);
    if (0..n).any(|s| holds_in(boxes, At::Stick(p, s)).contains(&w)) {
        return None;
    }
    if matches!(w, What::VaultStick(_)) {
        return Some(n);
    }
    Some(
        (0..n)
            .find(|&s| stick_vault(boxes, p, s).is_none())
            .unwrap_or(n),
    )
}

/// The map `boxes` with `what` added at `at`: into its spot, or a new
/// spot made for it (a new place after the last, a stick, a stick of
/// files, a vault). Nothing is added twice to one spot. A thing kept on a
/// stick added to a place goes on a stick there ([`stick_for`]); a paper
/// form added to a stick goes to its place; a vault joins a stick's vaults.
pub fn with_added(boxes: &[Spot], at: At, what: What) -> Vec<Spot> {
    // A passphrase in a vault (`docs/BACKUP-FLOW.md` §17.12 item 4): with
    // its seed, in the key record; without it, a passphrase record. A seed
    // added where its passphrase is alone takes it into its record.
    if let At::Vault(_) = at {
        let held = holds_in(boxes, at);
        match what {
            What::Passphrase(i) | What::PassphraseFile(i) | What::PassphraseSealed(i) => {
                if held.contains(&What::SeedPassphrase(i)) {
                    return boxes.to_vec();
                }
                if held.contains(&What::Seed(i)) {
                    let m = without(boxes, at, What::Seed(i));
                    return with_added(&m, at, What::SeedPassphrase(i));
                }
                if what != What::PassphraseSealed(i) {
                    return with_added(boxes, at, What::PassphraseSealed(i));
                }
            }
            What::Seed(i) if held.contains(&What::PassphraseSealed(i)) => {
                let m = without(boxes, at, What::PassphraseSealed(i));
                return with_added(&m, at, What::SeedPassphrase(i));
            }
            _ => {}
        }
    }
    let mut out = boxes.to_vec();
    let places = places_of(&out);
    let at = match at {
        At::Place(p) if p >= places => At::Place(places),
        At::Stick(p, _) if p >= places => At::Stick(places, 0),
        at => at,
    };
    let at = match (at, what) {
        (At::Place(p), w) if on_stick(w) => {
            ensure_place(&mut out, p);
            match stick_for(&out, p, w) {
                Some(s) => At::Stick(p, s),
                None => return out,
            }
        }
        (At::Stick(p, _), w) if !on_stick(w) => At::Place(p),
        (At::Stick(p, s), _) => At::Stick(p, s.min(sticks_at(&out, p))),
        (at, _) => at,
    };
    if let At::Place(p) | At::Stick(p, _) = at {
        ensure_place(&mut out, p);
    }
    let pos = match out.iter().position(|s| s.at == at) {
        Some(i) => i,
        None => {
            // A new spot: a place after the last place, a stick after its
            // place's, anything else after the places and vaults.
            let after = out
                .iter()
                .rposition(|s| match at {
                    At::Place(_) => matches!(s.at, At::Place(_) | At::Stick(..)),
                    At::Stick(p, _) => matches!(s.at, At::Place(q) | At::Stick(q, _) if q == p),
                    _ => matches!(s.at, At::Place(_) | At::Stick(..) | At::Vault(_)),
                })
                .map_or(0, |i| i + 1);
            out.insert(
                after,
                Spot {
                    at,
                    holds: Vec::new(),
                },
            );
            after
        }
    };
    if !out[pos].holds.iter().any(|(w, _)| *w == what) {
        out[pos].holds.push((what, tag_of(at, what)));
    }
    tidy_sticks(out)
}

/// Place `p` on the map `boxes`, made (empty, after the last place) when
/// it is the next place.
fn ensure_place(boxes: &mut Vec<Spot>, p: usize) {
    if p == places_of(boxes) {
        let after = boxes
            .iter()
            .rposition(|s| matches!(s.at, At::Place(_) | At::Stick(..)))
            .map_or(0, |i| i + 1);
        boxes.insert(
            after,
            Spot {
                at: At::Place(p),
                holds: Vec::new(),
            },
        );
    }
}

/// The map `boxes` with vault `v`'s stick put at place `p` as the board
/// drops it (`docs/BACKUP-FLOW.md` §17.2, §17.12 item 7): on the place's
/// first stick with no vault, or on a new stick when every stick there
/// carries one, its own included; so a place that keeps the vault already
/// gets a second stick of it.
pub fn with_vault_stick(boxes: &[Spot], p: usize, v: usize) -> Vec<Spot> {
    let p = p.min(places_of(boxes));
    let n = sticks_at(boxes, p);
    let s = (0..n)
        .find(|&s| stick_vault(boxes, p, s).is_none())
        .unwrap_or(n);
    with_added(boxes, At::Stick(p, s), What::VaultStick(v))
}

/// The map `boxes` with `what` taken off spot `at`. A thing kept on a
/// stick taken off a place goes from every stick there. A stick, a stick
/// of files or software left holding nothing goes; a place stays, empty.
pub fn without(boxes: &[Spot], at: At, what: What) -> Vec<Spot> {
    let mut out = boxes.to_vec();
    for s in out.iter_mut() {
        let here = match (at, s.at) {
            (At::Place(p), At::Stick(q, _)) => p == q && on_stick(what),
            (a, b) => a == b,
        };
        if here {
            s.holds.retain(|(w, _)| *w != what);
        }
    }
    out.retain(|s| !(s.holds.is_empty() && matches!(s.at, At::Files | At::Software | At::Away)));
    tidy_sticks(out)
}

/// The map `boxes` with place `p` removed, its sticks with it: each thing
/// it held goes to the place `dest` names for it (by the place's number
/// before the removal), or off the map; the places after it move down
/// one.
pub(crate) fn without_place(boxes: &[Spot], p: usize, dest: &[(What, Option<usize>)]) -> Vec<Spot> {
    let mut out = boxes.to_vec();
    for &(what, to) in dest {
        if let Some(to) = to.filter(|&to| to != p) {
            out = with_added(&out, At::Place(to), what);
        }
    }
    out.retain(|s| !matches!(s.at, At::Place(q) | At::Stick(q, _) if q == p));
    for s in &mut out {
        match s.at {
            At::Place(q) if q > p => s.at = At::Place(q - 1),
            At::Stick(q, k) if q > p => s.at = At::Stick(q - 1, k),
            _ => {}
        }
    }
    tidy_sticks(out)
}

/// The map `boxes` with `edit` made; for [`Edit::RemovePlace`], `dest`
/// says where each thing goes.
pub fn edited(boxes: &[Spot], edit: Edit, dest: &[(What, Option<usize>)]) -> Vec<Spot> {
    match edit {
        Edit::Add(at, what) => with_added(boxes, at, what),
        Edit::Move(from, what, to) => with_added(&without(boxes, from, what), to, what),
        Edit::Drop(at, what) => without(boxes, at, what),
        Edit::RemovePlace(p) => without_place(boxes, p, dest),
        Edit::Clear(at) => tidy_sticks(boxes.iter().filter(|s| s.at != at).cloned().collect()),
    }
}

// ---------------------------------------------------------------------
// The plan by place (`docs/BACKUP-FLOW.md` §15)
// ---------------------------------------------------------------------

/// A row of a place's card: what the place keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// Seed words by hand.
    Words,
    /// SeedQR by hand.
    SeedQr,
    /// Seed as a file, unprotected, on the place's stick of files.
    File,
    /// A seed's passphrase.
    Passphrase,
    /// The stick of vault `v`.
    Vault(usize),
}

impl Row {
    /// The row as an action carries it: 0 to 3, then 16 and up for the
    /// vaults.
    pub fn code(self) -> u8 {
        match self {
            Row::Words => 0,
            Row::SeedQr => 1,
            Row::File => 2,
            Row::Passphrase => 3,
            Row::Vault(v) => 16u8.saturating_add(v.min(239) as u8),
        }
    }

    /// [`Row::code`] read back.
    pub fn from_code(c: u8) -> Option<Row> {
        Some(match c {
            0 => Row::Words,
            1 => Row::SeedQr,
            2 => Row::File,
            3 => Row::Passphrase,
            c if c >= 16 => Row::Vault(usize::from(c - 16)),
            _ => return None,
        })
    }

    /// What the row holds of seed `i` at a place: an Electrum seed's
    /// words are Electrum's.
    fn what(self, shape: &Shape, i: usize) -> Option<What> {
        match self {
            Row::Words => Some(shape.words(i)),
            Row::SeedQr => Some(What::seed_qr(i)),
            Row::File => Some(What::seed_file(i)),
            Row::Passphrase => Some(What::Passphrase(i)),
            Row::Vault(_) => None,
        }
    }
}

/// A form the wallet description takes at a place
/// (`docs/BACKUP-FLOW.md` §15.1, Where the description goes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// The sheet, or the shares, on paper.
    Paper,
    /// The public files, or the shares' files, on the place's stick of
    /// files.
    File,
    /// In vault `v`, whose stick the place keeps.
    Vault(usize),
}

impl Form {
    /// The form as an action carries it: 0, 1, then 16 and up.
    pub fn code(self) -> u8 {
        match self {
            Form::Paper => 0,
            Form::File => 1,
            Form::Vault(v) => 16u8.saturating_add(v.min(239) as u8),
        }
    }

    /// [`Form::code`] read back.
    pub fn from_code(c: u8) -> Option<Form> {
        Some(match c {
            0 => Form::Paper,
            1 => Form::File,
            c if c >= 16 => Form::Vault(usize::from(c - 16)),
            _ => return None,
        })
    }
}

impl Answers {
    /// A lock's writing, marked on the plan's items: every mark of an
    /// earlier writing is cleared, then where `shape` makes the
    /// description as the text file, each stick's QR picture is marked
    /// written as the text file, and the public files too while the answers
    /// chose no text form. The mark is the item's: it goes with it and is
    /// dropped with it, and the chosen form alone decides what the next
    /// backup makes. A plan with no stored map gets one only when it has a
    /// software or files wallet to mark; its stored map is the same.
    pub fn wrote(&mut self, shape: &Shape) {
        if let Some(m) = &mut self.map {
            for s in m.iter_mut() {
                for h in s.holds.iter_mut().filter(|h| h.1 == Tag::PublicText) {
                    h.1 = Tag::Public;
                }
            }
        }
        if !shape.text_files {
            return;
        }
        let public = !self.form[form::TEXT];
        let marks = |at: At, w: What| match at {
            At::Stick(..) => w == What::WalletFile(form::QR),
            At::Software | At::Files => public && w == What::Wallet,
            _ => false,
        };
        if self.map.is_none() {
            let has = stored_map(shape, self)
                .iter()
                .any(|s| s.holds.iter().any(|h| marks(s.at, h.0)));
            if !has {
                return;
            }
            self.ensure_map(shape);
        }
        if let Some(m) = &mut self.map {
            for s in m.iter_mut() {
                let at = s.at;
                for h in s.holds.iter_mut().filter(|h| marks(at, h.0)) {
                    h.1 = Tag::PublicText;
                }
            }
        }
    }

    /// Whether any item of the plan was written as the text file in the
    /// picture's place ([`Tag::PublicText`]).
    pub fn written_text(&self) -> bool {
        self.map
            .iter()
            .flatten()
            .any(|s| s.holds.iter().any(|h| h.1 == Tag::PublicText))
    }

    /// Whether an item at `at` was written as the text file in the
    /// picture's place.
    pub fn written_on(&self, at: At) -> bool {
        self.map
            .iter()
            .flatten()
            .any(|s| s.at == at && s.holds.iter().any(|h| h.1 == Tag::PublicText))
    }

    /// Whether the public files (the software's description, or a stick of
    /// files) were written as the text file in the picture's place.
    pub fn public_written(&self) -> bool {
        self.written_on(At::Software) || self.written_on(At::Files)
    }

    /// The map the cards edit: from the first answer on a card after the
    /// presets, the plan itself (`docs/BACKUP-FLOW.md` §15.2).
    pub fn ensure_map(&mut self, shape: &Shape) {
        if self.map.is_none() {
            let m = stored_map(shape, self);
            self.set_map(m);
        }
    }

    /// The map with `f` made to it, as the plan.
    fn edit_map(&mut self, shape: &Shape, f: impl FnOnce(Vec<Spot>) -> Vec<Spot>) {
        self.ensure_map(shape);
        let m = f(self.map.take().unwrap_or_default());
        self.set_map(m);
    }

    /// The vaults a place's card offers: one per vault of the plan
    /// (`Shape::vault_rows`), and any further one the map names.
    pub fn vault_count(&self, shape: &Shape) -> usize {
        let named = stored_map(shape, self)
            .iter()
            .filter_map(|s| match s.at {
                At::Vault(v) => Some(v + 1),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        shape.vault_rows().max(named)
    }

    /// Whether vault `v` keeps a copy of the backup plan: every vault
    /// does unless it is left out.
    #[must_use]
    pub fn keeps_plan(&self, v: usize) -> bool {
        !self.unkept.contains(&v)
    }

    /// Vault `v` set to keep a copy of the backup plan, or left out.
    pub fn set_keeps_plan(&mut self, v: usize, keeps: bool) {
        self.unkept.retain(|&u| u != v);
        if !keeps {
            self.unkept.push(v);
            self.unkept.sort_unstable();
        }
    }

    /// Costs what `of` costs. What row `row` of place `p`'s card holds: the
    /// seeds, by place among the wallet's; `None` while it is not ticked. A
    /// vault's row is ticked while the place keeps its stick, and holds the
    /// vault's seeds.
    pub fn row_seeds(&self, c: &Compute, shape: &Shape, p: usize, row: Row) -> Option<Vec<usize>> {
        Mapped::of(c, shape, self).row_seeds(shape, p, row)
    }

    /// Costs what `of` costs. The shares vault `v` keeps
    /// (`docs/BACKUP-FLOW.md` §15.6).
    pub fn vault_shares(&self, c: &Compute, shape: &Shape, v: usize) -> Vec<usize> {
        Mapped::of(c, shape, self).vault_shares(v)
    }

    /// Costs what `of` costs. The seeds whose passphrase vault `v` keeps
    /// alone, without the seed: each a passphrase record
    /// (`docs/BACKUP-FLOW.md` §17.12 item 4).
    pub fn vault_passphrases(&self, c: &Compute, shape: &Shape, v: usize) -> Vec<usize> {
        Mapped::of(c, shape, self).vault_passphrases(v)
    }

    /// Costs what `of` costs. The seeds vault `v` keeps with their
    /// passphrase.
    pub fn vault_pass(&self, c: &Compute, shape: &Shape, v: usize) -> Vec<usize> {
        Mapped::of(c, shape, self).vault_pass(v)
    }

    /// Costs what `of` costs. The places other than `p` that keep vault
    /// `v`'s stick.
    pub fn stick_elsewhere(&self, c: &Compute, shape: &Shape, v: usize, p: usize) -> Vec<usize> {
        Mapped::of(c, shape, self).stick_elsewhere(v, p)
    }

    /// Vault `v`'s stick dropped on place `p` as the board drops it
    /// ([`with_vault_stick`]): on the place's first stick with no vault,
    /// else a new stick, so a place may keep two sticks of one vault
    /// (`docs/BACKUP-FLOW.md` §17.12 item 7). The vault is made where the
    /// plan has none yet.
    pub fn add_vault_stick(&mut self, shape: &Shape, p: usize, v: usize) {
        self.edit_map(shape, |m| with_vault_stick(&with_vault(m, v), p, v));
    }

    /// Vault `v` taken off the plan, every stick of it with it
    /// (`docs/BACKUP-FLOW.md` §17.12 item 7): a stick that carried only
    /// the vault goes, one with files beside it stays a stick of files.
    pub fn remove_vault(&mut self, shape: &Shape, v: usize) {
        self.unkept.retain(|&u| u != v);
        self.edit_map(shape, |m| {
            let places = places_of(&m);
            let mut out: Vec<Spot> = m.into_iter().filter(|s| s.at != At::Vault(v)).collect();
            for p in 0..places {
                out = without(&out, At::Place(p), What::VaultStick(v));
            }
            out
        });
    }

    /// The first vault of the map that holds nothing: no seed, no
    /// description, no share. It holds The plan until it holds something
    /// or goes.
    pub fn empty_vault(&self) -> Option<usize> {
        let m = self.map.as_ref()?;
        // Only a vault kept at a place (`docs/BACKUP-FLOW.md` §17.16
        // item 3): one just added by **+ vault** holds nothing back.
        let kept = kept_vaults(m);
        m.iter().find_map(|s| match s.at {
            At::Vault(v) if s.holds.is_empty() && kept.contains(&v) => Some(v),
            _ => None,
        })
    }

    /// Another place, empty, after the last.
    pub fn add_place(&mut self, shape: &Shape) {
        self.edit_map(shape, |mut m| {
            let n = places_of(&m);
            let after = m
                .iter()
                .rposition(|s| matches!(s.at, At::Place(_)))
                .map_or(0, |i| i + 1);
            m.insert(
                after,
                Spot {
                    at: At::Place(n),
                    holds: Vec::new(),
                },
            );
            m
        });
    }

    /// Place `p` removed with what it held, its sticks with it
    /// (`Edit::RemovePlace` with no destination); the places after it
    /// move down one. One place stays (`docs/BACKUP-FLOW.md` §17.1).
    pub fn remove_place(&mut self, shape: &Shape, p: usize) {
        self.ensure_map(shape);
        let n = self.map.as_deref().map_or(0, places_of);
        if n > 1 && p < n {
            self.edit_map(shape, |m| edited(&m, Edit::RemovePlace(p), &[]));
        }
    }

    /// The number a vault added now would have: the one after the plan's
    /// last vault and the vaults set up before the keys.
    fn next_vault(&self, shape: &Shape) -> usize {
        let named = stored_map(shape, self)
            .iter()
            .filter_map(|s| match s.at {
                At::Vault(v) => Some(v + 1),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        named.max(shape.vaults)
    }

    /// Whether another vault can be added: a plan holds [`MAX_VAULTS`].
    #[must_use]
    pub fn vault_room(&self, shape: &Shape) -> bool {
        self.next_vault(shape) < MAX_VAULTS
    }

    /// A vault more, holding nothing and kept at no place yet: the board's
    /// **+ vault** (`docs/BACKUP-FLOW.md` §17.1). Its number is the one
    /// after the plan's last vault and the vaults set up before the keys.
    /// With [`MAX_VAULTS`] already, no vault is added and nothing changes,
    /// and the number returned is the limit.
    pub fn add_vault(&mut self, shape: &Shape) -> usize {
        let v = self.next_vault(shape);
        if v < MAX_VAULTS {
            self.edit_map(shape, |m| with_vault(m, v));
        }
        v
    }

    /// The public files' form as the plan reads it: the answers' own, or
    /// the text form only where the shape says the description is made as
    /// text ([`Shape::text_files`]).
    pub fn form_in(&self, shape: &Shape) -> [bool; 2] {
        if shape.text_files || shape.said && self.public_written() {
            [false, true]
        } else {
            self.form
        }
    }

    /// Costs what `of` costs. The shares place `p` keeps, in any form: on
    /// paper, as files, or in a vault whose stick it keeps.
    pub fn shares_here(&self, c: &Compute, shape: &Shape, p: usize) -> Vec<usize> {
        Mapped::of(c, shape, self).shares_here(p)
    }

    /// Costs what `of` costs. Whether place `p` keeps the description in
    /// form `form`.
    pub fn form_at(&self, c: &Compute, shape: &Shape, p: usize, form: Form) -> bool {
        Mapped::of(c, shape, self).form_at(p, form)
    }

    /// The forms the description's files take where Where the
    /// description goes adds them (`docs/BACKUP-FLOW.md` §17.3): each the
    /// `form` answers have on, the QR picture when none is.
    fn file_forms(&self) -> Vec<usize> {
        let on: Vec<usize> = [form::QR, form::TEXT]
            .into_iter()
            .filter(|&f| self.form[f])
            .collect();
        if on.is_empty() { vec![form::QR] } else { on }
    }

    /// Costs what `of` costs. What a plan saved before the cards keeps on
    /// the stick of files (`At::Files`), in its order.
    pub fn old_files(&self, c: &Compute, shape: &Shape) -> Vec<What> {
        Mapped::of(c, shape, self).old_files()
    }

    /// Costs what `of` costs. Whether the description goes into watch-only
    /// software.
    pub fn software_on(&self, c: &Compute, shape: &Shape) -> bool {
        Mapped::of(c, shape, self).software_on()
    }

    /// Costs what `software_on` costs. Into watch-only software, ticked or
    /// unticked.
    pub fn toggle_software(&mut self, c: &Compute, shape: &Shape) {
        let on = !self.software_on(c, shape);
        self.edit_map(shape, |m| {
            if on {
                with_added(&m, At::Software, What::Wallet)
            } else {
                edited(&m, Edit::Clear(At::Software), &[])
            }
        });
    }

    /// Costs what `of` costs. The software and the files' form are asked:
    /// the description goes into watch-only software, or as files
    /// somewhere.
    pub fn asks_software(&self, c: &Compute, shape: &Shape) -> bool {
        Mapped::of(c, shape, self).asks_software()
    }
}

impl Mapped {
    /// [`Answers::asks_software`] on this map.
    pub fn asks_software(&self) -> bool {
        self.map.iter().any(|s| {
            s.at == At::Software
                || s.holds.iter().any(|(w, _)| {
                    matches!(
                        w,
                        What::WalletFile(_) | What::ShareFile(..) | What::SoftwareFile
                    ) || (s.at == At::Files && *w == What::Wallet)
                })
        })
    }
}

/// The map `m` with vault `v` in it, empty where it had none.
pub fn with_vault(mut m: Vec<Spot>, v: usize) -> Vec<Spot> {
    if !m.iter().any(|s| s.at == At::Vault(v)) {
        let after = m
            .iter()
            .rposition(|s| matches!(s.at, At::Place(_) | At::Stick(..) | At::Vault(_)))
            .map_or(0, |i| i + 1);
        m.insert(
            after,
            Spot {
                at: At::Vault(v),
                holds: Vec::new(),
            },
        );
    }
    m
}

/// The seeds vault `v` holds on the map `boxes`.
fn vault_seeds_in(boxes: &[Spot], v: usize) -> Vec<usize> {
    holds_in(boxes, At::Vault(v))
        .into_iter()
        .filter_map(|w| match w {
            What::Seed(i) | What::SeedPassphrase(i) => Some(i),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------------
// What is kept with the plan, in the vault alone (§9.5)
// ---------------------------------------------------------------------

/// What a thing of the map is marked: lost, or found by someone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Lost: gone.
    Lost,
    /// Exposed: someone has seen it, or has it.
    Exposed,
    /// A SeedQR drawn in part and dropped for the words
    /// (`docs/WALLETS.md` §13): kept by the plan's answers
    /// ([`Answers::part`]), not as a note.
    Part,
}

impl Mark {
    /// The mark as the chart writes it.
    pub fn name(self) -> &'static str {
        match self {
            Mark::Lost => "lost",
            Mark::Exposed => "exposed",
            Mark::Part => "part",
        }
    }

    /// The mark as a screen shows it.
    pub fn label(self) -> &'static str {
        match self {
            Mark::Lost => EN.plan_mark_lost,
            Mark::Exposed => EN.plan_mark_exposed,
            Mark::Part => EN.plan_mark_drawn_in_part,
        }
    }
}

/// One note the plan's record keeps on a thing of its map, in the vault
/// alone: a date it was checked here, a mark, a key's holder, a vault's
/// name. Never a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// The thing at a spot was last checked here on this date
    /// (`YYYY-MM-DD`, empty when the clock was not known).
    Checked(At, What, Text),
    /// The key with this fingerprint was confirmed backed up by its
    /// holder on this date.
    KeyChecked([u8; 4], Text),
    /// The thing at a spot is marked.
    Marked(At, What, Mark),
    /// Who holds the key with this fingerprint: "Alice's Coldcard".
    Holder([u8; 4], Text),
    /// What the plan's vault `v` is called.
    VaultName(usize, Text),
    /// Every coin of the wallet was moved on this date (`YYYY-MM-DD`): the
    /// person's word, one per wallet (`docs/BACKUP-FLOW.md` §18.4).
    Moved(Text),
}

impl Note {
    /// The note as the plan's record keeps it, a line: `checked place0 w0
    /// 2026-10-10`, `lost place0 w0`, `holder 9a6a2580 Alice's Coldcard`.
    pub fn to_text(&self) -> Text {
        let clean = |s: &str| -> Text {
            s.chars()
                .map(|c| {
                    if matches!(c, '\n' | '\r' | '\t') {
                        ' '
                    } else {
                        c
                    }
                })
                .collect()
        };
        match self {
            Note::Checked(at, w, d) => {
                let mut line = text!(
                    "checked {} {} {}",
                    &*at_code(*at),
                    &*what_code(*w),
                    &*clean(d)
                );
                trim_end(&mut line);
                line
            }
            Note::KeyChecked(fp, d) => {
                let mut line = text!("keychecked {} {}", &*fp_code(*fp), &*clean(d));
                trim_end(&mut line);
                line
            }
            Note::Marked(at, w, m) => {
                text!("{} {} {}", m.name(), &*at_code(*at), &*what_code(*w))
            }
            Note::Holder(fp, n) => text!("holder {} {}", &*fp_code(*fp), &*clean(n)),
            Note::VaultName(v, n) => text!("vaultname {v} {}", &*clean(n)),
            Note::Moved(d) => text!("moved {}", &*clean(d)),
        }
    }

    /// [`Note::to_text`] read back for a wallet of `seeds` seeds: None for
    /// a note on a seed it does not have, and for text the writer would
    /// change.
    pub fn from_text(s: &str, seeds: usize) -> Option<Note> {
        let note = text::note_read(s)?;
        let on_seed = note.on().and_then(|(_, w)| w.seed_index());
        // A note the writer would change (a tab or line break in a free text,
        // a trailing space) is refused: what is read is what is kept.
        let kept = text::note_read(&note.to_text()).as_ref() == Some(&note);
        (on_seed.is_none_or(|i| i < seeds) && kept).then_some(note)
    }

    /// The thing of the map it is on, when it is on one.
    pub fn on(&self) -> Option<(At, What)> {
        match self {
            Note::Checked(at, w, _) | Note::Marked(at, w, _) => Some((*at, *w)),
            _ => None,
        }
    }
}

/// The notes as they follow an edit of the map: a thing dropped loses
/// its notes, a thing moved takes them with it (a thing kept on a stick has
/// its notes on the stick's place), and a place removed
/// takes its things' notes to where they went, the places after it
/// numbered down one.
pub fn notes_after(notes: &[Note], edit: Edit, dest: &[(What, Option<usize>)]) -> Vec<Note> {
    // A note of a thing kept on a stick is on its place, as the chart marks
    // it; the board's edits name the stick.
    let here = |a: At| match a {
        At::Stick(p, _) => At::Place(p),
        a => a,
    };
    let moved = |at: At, w: What| -> Option<At> {
        match edit {
            Edit::Drop(a, x) if here(a) == here(at) && x == w => None,
            Edit::Clear(a) if a == at => None,
            Edit::Move(a, x, to) if here(a) == here(at) && x == w => Some(here(to)),
            Edit::RemovePlace(p) => match at {
                At::Place(q) if q == p => dest
                    .iter()
                    .find(|(x, _)| *x == w)
                    .and_then(|(_, to)| *to)
                    .filter(|&to| to != p)
                    .map(|to| At::Place(if to > p { to - 1 } else { to })),
                At::Place(q) if q > p => Some(At::Place(q - 1)),
                at => Some(at),
            },
            _ => Some(at),
        }
    };
    notes
        .iter()
        .filter_map(|n| match n {
            Note::Checked(at, w, d) => Some(Note::Checked(moved(*at, *w)?, *w, d.clone())),
            Note::Marked(at, w, m) => Some(Note::Marked(moved(*at, *w)?, *w, *m)),
            other => Some(other.clone()),
        })
        .collect()
}

// ---------------------------------------------------------------------
// Lost and exposed (§9.6)
// ---------------------------------------------------------------------

/// What follows from what is marked lost and exposed on a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Follows {
    /// What whoever has every exposed thing can do with it.
    pub found: Alone,
    /// Whether the wallet rebuilds from what is not lost.
    pub rebuilds: Lost,
    /// Every lost thing has a copy elsewhere on the map.
    pub elsewhere: bool,
    /// Something is lost.
    pub any_lost: bool,
}

/// The map `boxes` without `gone`; a vault every stick of which is gone
/// goes with them.
fn without_all(boxes: &[Spot], gone: &[(At, What)]) -> Vec<Spot> {
    let mut out = boxes.to_vec();
    for s in &mut out {
        s.holds.retain(|(w, _)| !gone.contains(&(s.at, *w)));
    }
    let lost_vaults: Vec<usize> = boxes
        .iter()
        .filter_map(|s| match s.at {
            At::Vault(v) if !sticks_of(boxes, v).is_empty() && sticks_of(&out, v).is_empty() => {
                Some(v)
            }
            _ => None,
        })
        .collect();
    out.retain(|s| !matches!(s.at, At::Vault(v) if lost_vaults.contains(&v)));
    out
}

/// Costs what `of` costs. What follows on the plan `a` from the things
/// `marks` lists: the lost ones gone, the exposed ones in one finder's
/// hands.
pub fn follows(c: &Compute, shape: &Shape, a: &Answers, marks: &[(At, What, Mark)]) -> Follows {
    follows_on(shape, a, &Mapped::of(c, shape, a), marks)
}

/// [`follows`] on the map `m`.
pub fn follows_on(
    shape: &Shape,
    a: &Answers,
    mapped: &Mapped,
    marks: &[(At, What, Mark)],
) -> Follows {
    let boxes: &[Spot] = &mapped.places;
    let lost: Vec<(At, What)> = marks
        .iter()
        .filter(|m| m.2 == Mark::Lost)
        .map(|m| (m.0, m.1))
        .collect();
    let exposed: Vec<(What, Tag)> = marks
        .iter()
        .filter(|m| m.2 == Mark::Exposed)
        .map(|m| (m.1, tag_of(m.0, m.1)))
        .collect();
    let left = without_all(boxes, &lost);
    let rebuilds = lost_one(shape, a, &left, &spots(&left), None);
    // Whoever found the exposed things holds them as one place would.
    let finder = At::Place(usize::MAX);
    let mut with = boxes.to_vec();
    with.push(Spot {
        at: finder,
        holds: exposed
            .iter()
            .filter(|(w, _)| !matches!(w, What::Seed(_) | What::SeedPassphrase(_)))
            .copied()
            .collect(),
    });
    let mut found = alone_in(shape, a, &with, finder);
    // A seed sealed in a vault, exposed: the vault's passphrase guards it.
    let sealed: Vec<What> = exposed
        .iter()
        .map(|(w, _)| *w)
        .filter(|w| matches!(w, What::Seed(_) | What::SeedPassphrase(_)))
        .collect();
    if !sealed.is_empty() {
        let mut have = Have::none(shape, &a.set_needs());
        holds_in(&with, finder)
            .into_iter()
            .chain(sealed)
            .for_each(|w| have.add(w));
        let spend = have.spends(shape) && (!shape.multi() || have.wallet_ok(shape, a));
        if spend && found.spend == Found::No {
            found.spend = Found::OnlyWithVault;
        }
        if have.sees(shape, a) && found.balance == Found::No {
            found.balance = Found::OnlyWithVault;
        }
    }
    let same = |x: What, y: What| match (x, y) {
        (
            What::Passphrase(i) | What::PassphraseFile(i) | What::PassphraseSealed(i),
            What::Passphrase(j)
            | What::PassphraseFile(j)
            | What::PassphraseSealed(j)
            | What::SeedPassphrase(j),
        ) => i == j,
        (x, y) if holds_seed(x).is_some() && holds_seed(y).is_some() => {
            holds_seed(x) == holds_seed(y)
        }
        (
            What::Sheet | What::Wallet | What::WalletFile(_) | What::SoftwareFile,
            What::Sheet | What::Wallet | What::WalletFile(_) | What::SoftwareFile,
        ) => true,
        (What::Share(i) | What::ShareFile(i, _), What::Share(j) | What::ShareFile(j, _)) => i == j,
        (x, y) => x == y,
    };
    let elsewhere = lost.iter().all(|&(_, w)| {
        left.iter()
            .any(|s| s.holds.iter().any(|(x, _)| same(w, *x)))
    });
    Follows {
        found,
        rebuilds,
        elsewhere,
        any_lost: !lost.is_empty(),
    }
}

/// The most places a plan for `shape` has (`docs/BACKUP-FLOW.md` §17.19):
/// one per key of the wallet, one for a single key, two for a single key
/// whose seed has a passphrase (the second place is for the passphrase
/// alone; owner, 2026-10-19). Fewer are allowed.
pub fn max_places(shape: &Shape) -> usize {
    let keys = shape.keys.max(shape.seeds.len()).max(1);
    let passphrase = shape.seeds.len() == 1 && shape.seeds[0].here && shape.seeds[0].passphrase;
    if keys == 1 && passphrase { 2 } else { keys }
}

/// How the description's shares are handed out to a plan's places
/// (`docs/BACKUP-FLOW.md` §17.19 items 2 and 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandOut {
    /// The keys each share leaves off.
    pub omit: usize,
    /// The share each place keeps, by place.
    pub shares: Vec<usize>,
    /// Every group of places that holds enough seeds to spend, and every
    /// group of `m` places, can rebuild the description.
    pub rebuilds: bool,
    /// The places that can see the balance from their own share and
    /// seeds though they cannot spend: none where the search could avoid
    /// it.
    pub sees: Vec<usize>,
}

/// The keys place `p` gives by its seeds on the map `boxes` (by place,
/// [`by_place`]), as a bit per key: a seed's words, SeedQR or file there,
/// or in a vault whose stick it keeps.
fn seed_keys(boxes: &[Spot], p: usize) -> u64 {
    let at = At::Place(p);
    let mut held = holds_in(boxes, at);
    for v in reads_in(boxes, at) {
        held.extend(holds_in(boxes, At::Vault(v)));
    }
    held.iter().fold(0u64, |acc, &w| match holds_seed(w) {
        Some(i) if i < 64 => acc | (1 << i),
        _ => acc,
    })
}

/// The seed a thing holds a way to: its words, SeedQR or file, or the
/// seed in a vault, with or without its passphrase.
fn holds_seed(w: What) -> Option<usize> {
    match w {
        What::Written(c) if matches!(c.form, KeyForm::Words | KeyForm::Electrum) => Some(c.seed),
        What::Seed(i) | What::SeedPassphrase(i) => Some(i),
        _ => None,
    }
}

/// Costs a map of the plan (through `place_map`). Works out which share
/// goes where (`docs/BACKUP-FLOW.md` §17.19 item 3): tries the ways of
/// handing one share to each place, as many keys left off as can be
/// (from `M − 1` down to 1), and keeps the first in a fixed order where
/// every group of places that holds enough seeds to spend, and every
/// group of `M` places, rebuilds the description, and no place that
/// cannot spend sees the balance alone; failing that, the first where
/// the groups rebuild. Every group of places is tried for each way: a
/// search, bounded by a step budget, once, on the press (above 16 places
/// the groups are checked within a budget, `groups.rs`).
pub fn hand_out(c: &Compute, shape: &Shape, a: &Answers) -> HandOut {
    let boxes = place_map(c, shape, a);
    let places = places_of(&boxes).max(1);
    let n = shape.keys.clamp(1, 63);
    let m = shape.m.max(1);
    let all: u64 = (1u64 << n) - 1;
    let seeds: Vec<u64> = (0..places).map(|p| seed_keys(&boxes, p)).collect();
    let most = m.saturating_sub(1).min(n.saturating_sub(1)).max(1);
    let groups = groups::Groups::new(shape, &seeds, m, all);
    let masks = |omit: usize| -> Vec<u64> {
        split_plan(n, m, omit)
            .iter()
            .map(|row| row.iter().fold(0u64, |k, &i| k | (1 << i)))
            .collect()
    };
    let can_spend = |p: usize| shape.spends(seeds[p]);
    let sees_alone = |shares: &[u64], pick: &[usize]| -> Vec<usize> {
        (0..places)
            .filter(|&p| !can_spend(p) && (seeds[p] | shares[pick[p]]) == all)
            .collect()
    };
    let mut budget: u32 = 20_000;
    for strict in [true, false] {
        for omit in (1..=most).rev() {
            let shares = masks(omit);
            let mut pick: Vec<usize> = Vec::with_capacity(places);
            let found = search(
                &shares,
                places,
                &mut pick,
                &mut budget,
                &|p, j| !(strict && !can_spend(p) && (seeds[p] | shares[j]) == all),
                &|pick| groups.rebuild(&shares, pick),
            );
            if found {
                return HandOut {
                    omit,
                    sees: sees_alone(&shares, &pick),
                    shares: pick,
                    rebuilds: true,
                };
            }
        }
    }
    // Nothing rebuilds: one share each in order, a key left off each.
    let shares = masks(1);
    let pick: Vec<usize> = (0..places).map(|p| p % shares.len().max(1)).collect();
    HandOut {
        omit: 1,
        sees: sees_alone(&shares, &pick),
        shares: pick,
        rebuilds: false,
    }
}

/// [`hand_out`]'s search: a share for each place in turn, each tried from
/// the place's own number on and none twice while there are shares
/// enough, `ok` deciding a place's share and `done` the whole. Returns
/// whether it found one, leaving it in `pick`.
fn search(
    shares: &[u64],
    places: usize,
    pick: &mut Vec<usize>,
    budget: &mut u32,
    ok: &dyn Fn(usize, usize) -> bool,
    done: &dyn Fn(&[usize]) -> bool,
) -> bool {
    let p = pick.len();
    if p == places {
        *budget = budget.saturating_sub(1);
        return done(pick);
    }
    let n = shares.len().max(1);
    for k in 0..n {
        if *budget == 0 {
            return false;
        }
        let j = (p + k) % n;
        if (places <= n && pick.contains(&j)) || !ok(p, j) {
            continue;
        }
        pick.push(j);
        if search(shares, places, pick, budget, ok, done) {
            return true;
        }
        pick.pop();
    }
    false
}

/// Whether everything the plan keeps, anywhere, puts the description back together, on the map `m`.
pub fn description_kept_on(shape: &Shape, a: &Answers, m: &Mapped) -> bool {
    let mut have = Have::none(shape, &m.needs);
    for s in &m.places {
        s.holds.iter().for_each(|(w, _)| have.add(*w));
    }
    have.wallet_ok(shape, a)
}

/// Costs what `of` costs. The shares the plan keeps, each with how many
/// places, vaults and the software keep it, in share order.
pub fn shares_kept(c: &Compute, shape: &Shape, a: &Answers) -> Vec<(usize, usize)> {
    shares_kept_on(shape, &Mapped::of(c, shape, a))
}

/// [`shares_kept`] on the map `m`.
pub fn shares_kept_on(shape: &Shape, m: &Mapped) -> Vec<(usize, usize)> {
    let boxes = &m.places;
    (0..shape.keys)
        .map(|j| {
            let n = boxes
                .iter()
                .filter(|s| {
                    s.holds.iter().any(
                        |(w, _)| matches!(w, What::Share(k) | What::ShareFile(k, _) if *k == j),
                    )
                })
                .count();
            (j, n)
        })
        .filter(|&(_, n)| n > 0)
        .collect()
}

impl Answers {
    /// Costs a map of the plan (through `hand_out`).
    ///
    /// **Add partial descriptions to this backup** (`docs/BACKUP-FLOW.md`
    /// §17.19 item 1): any share kept taken off, then one share of the
    /// description on each place's paper, handed out by [`hand_out`], the
    /// keys left off each as it found. The whole description stays where
    /// it is. Works out the hand-out, a search.
    pub fn add_partials(&mut self, c: &Compute, shape: &Shape) -> HandOut {
        self.edit_map(shape, |m| without_shares(&m));
        let out = hand_out(c, shape, self);
        self.omit = out.omit;
        let shares = out.shares.clone();
        self.edit_map(shape, |m| {
            shares
                .iter()
                .enumerate()
                .fold(m, |m, (p, &j)| with_added(&m, At::Place(p), What::Share(j)))
        });
        self.split = shape.splits;
        out
    }

    /// **Remove partial descriptions**: every share of the description
    /// taken off, wherever it is kept.
    pub fn remove_partials(&mut self, shape: &Shape) {
        self.edit_map(shape, |m| without_shares(&m));
        self.split = false;
    }

    /// The whole description taken off every place, on paper and on its
    /// sticks (`docs/BACKUP-FLOW.md` §17.19 item 4): vaults and the
    /// software keep theirs.
    pub fn whole_off_places(&mut self, shape: &Shape) {
        self.edit_map(shape, |mut m| {
            for s in m.iter_mut() {
                if matches!(s.at, At::Place(_) | At::Stick(..)) {
                    s.holds
                        .retain(|(w, _)| !matches!(w, What::Sheet | What::WalletFile(_)));
                }
            }
            tidy_sticks(m)
        });
    }

    /// Costs what `of` costs. The places that keep the whole description,
    /// on paper or on a stick there.
    pub fn whole_at(&self, c: &Compute, shape: &Shape) -> Vec<usize> {
        Mapped::of(c, shape, self).whole_at()
    }

    /// Partial descriptions are on: a share of the description is kept.
    pub fn partials_on(&self) -> bool {
        self.split
    }
}

/// The map `m` with every share of the description taken off.
fn without_shares(m: &[Spot]) -> Vec<Spot> {
    let mut out = m.to_vec();
    for s in out.iter_mut() {
        s.holds
            .retain(|(w, _)| !matches!(w, What::Share(_) | What::ShareFile(..)));
    }
    out.retain(|s| !(s.holds.is_empty() && matches!(s.at, At::Files | At::Software | At::Away)));
    tidy_sticks(out)
}

#[cfg(test)]
mod sticks_of_tests {
    use super::*;

    /// Invariant: A vault stick kept at several places, given out of order, lists each place once.
    /// Regression: A place is listed twice or dropped, so the plan says a stick is somewhere it is not.
    /// Owner: domain
    #[test]
    fn a_vault_stick_kept_at_places_out_of_order_lists_each_place_once() {
        let spot = |at| Spot {
            at,
            holds: vec![(What::VaultStick(0), Tag::Secret)],
        };
        let boxes = [
            spot(At::Place(2)),
            spot(At::Place(1)),
            spot(At::Stick(2, 0)),
            spot(At::Place(1)),
        ];
        assert_eq!(sticks_of(&boxes, 0), vec![1, 2]);
    }
}
