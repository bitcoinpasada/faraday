//! What the person has: the secrets as they typed them, the wallet made of them, and the vaults they
//! had before the backup. Worked out here, and compared as text and bytes with what the vaults and
//! the sticks hold.

#![expect(
    clippy::disallowed_methods,
    reason = "a test's own keys, strings and records, made with no app"
)]

use std::collections::HashMap;
use std::str::FromStr;
use std::sync::{Mutex, PoisonError};

use faraday_bip::bitcoin::bip32::DerivationPath;
use faraday_bip::codex32::{self, Codex32};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_kernel::session::KeyInput;
use faraday_keys::vault::IntoRecord;
use faraday_keys::{Keys, Making, Part, Reveal, WorkSet};
use faraday_plan::codex32::C32;
use faraday_plan::{Answers, At, Seed as PlanSeed, Shape, Spot, Tag, What};
use faraday_port::bytes::Bytes;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::read::Kept;

/// How a key was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// BIP-39 words.
    Words,
    /// Electrum's words.
    Electrum,
    /// Codex32 strings, two of three.
    Codex32,
}

/// One seed.
#[derive(Clone, Debug)]
pub struct Seed {
    pub form: Form,
    pub words: String,
    /// The passphrase, or Electrum's extension; empty for none.
    pub pass: String,
    /// The strings of its set now.
    pub strings: Vec<String>,
    /// The strings of an earlier set of the same seed, whose headers are the same.
    pub old: Vec<String>,
    /// The strings of a set rotated away before the backup, under another identifier.
    pub gone: Vec<String>,
    /// The master seed, for a key that has no words of its own in a vault.
    pub master: Vec<u8>,
    pub fp: Fingerprint,
}

/// The kinds of wallet the model backs up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wallet {
    Words,
    Passphrase,
    Codex32,
    Electrum,
    Multisig,
    /// Several keys, the first of them in codex32 strings.
    Mixed,
}

impl Wallet {
    /// Several keys, two of which spend.
    pub fn several(self) -> bool {
        matches!(self, Wallet::Multisig | Wallet::Mixed)
    }

    /// The first seed has codex32 strings.
    pub fn has_strings(self) -> bool {
        matches!(self, Wallet::Codex32 | Wallet::Mixed)
    }
}

/// How a key comes to the session: a codex32 seed with all its strings, some or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Come {
    /// With everything it has: as a set made here holds each of its strings.
    Whole,
    /// From two strings typed, all but the one of this number.
    Without(usize),
    /// From its seed alone, as a vault that keeps no set gives it.
    Seed,
    /// Not at all.
    Absent,
}

/// The identifier of the set in use, and of the one rotated away.
const NOW: [u8; 4] = *b"cash";
pub const GONE: [u8; 4] = *b"past";

pub const WALLETS: [Wallet; 6] = [
    Wallet::Words,
    Wallet::Passphrase,
    Wallet::Codex32,
    Wallet::Electrum,
    Wallet::Multisig,
    Wallet::Mixed,
];

const PASSPHRASE: &str = "correct horse";
const ELECTRUM: &str =
    "bitter grass shiver impose acquire brush forget axis eager alone wine silver";

/// What the person has.
#[derive(Clone, Debug)]
pub struct Truth {
    pub kind: Wallet,
    pub seeds: Vec<Seed>,
    pub m: usize,
    pub descriptor: String,
    /// The same wallet with its keys written in another order.
    pub reordered: Option<String>,
}

fn c() -> &'static faraday_crypto::work::Compute {
    faraday_app_test::test_compute()
}

/// The session's keys as the seed alone gives them, and its place among them.
pub fn keys_of(seed: &Seed, strings: &[String]) -> Keys {
    let mut keys = Keys::on(Network::Testnet, true);
    match seed.form {
        Form::Words => {
            let pass = &seed.pass;
            keys.add_words_with(c(), &seed.words, pass, "k", None)
                .expect("words");
        }
        Form::Electrum => {
            keys.add_electrum(c(), &seed.words, &seed.pass, "k")
                .expect("Electrum words");
        }
        Form::Codex32 => {
            let set = set_of(strings);
            keys.add_codex32(c(), &set, "k").expect("a set");
        }
    }
    keys
}

fn set_of(strings: &[String]) -> WorkSet {
    let two: Vec<Codex32> = strings[..2]
        .iter()
        .map(|s| Codex32::parse(s).expect("a string"))
        .collect();
    WorkSet::given(c(), &two, Making::Rest(3)).expect("a set")
}

/// Three strings of a set of the 16-byte seed named `id`, two of which give it back, drawn from
/// `random`: a person may name a new set like the one before.
fn split(seed: &[u8], id: [u8; 4], random: u8) -> Vec<String> {
    let fresh: Vec<u8> = (0..codex32::symbols_for(seed.len()))
        .map(|n| (n as u8).wrapping_mul(29).wrapping_add(random))
        .collect();
    let secret = Codex32::from_seed(2, id, seed).expect("a secret");
    let made = secret.split(2, 3, &fresh).expect("a split");
    made.iter()
        .map(|s| s.encode().as_str().to_lowercase())
        .collect()
}

impl Truth {
    pub fn new(kind: Wallet) -> Truth {
        let tests = faraday_testkit::test_seeds();
        let seed = |n: usize, pass: &str| Seed {
            form: Form::Words,
            words: tests[n].words.to_string(),
            pass: pass.to_string(),
            strings: Vec::new(),
            old: Vec::new(),
            gone: Vec::new(),
            master: Vec::new(),
            fp: Fingerprint([0; 4]),
        };
        let strings = || {
            let bytes = vec![0x5a; 16];
            Seed {
                form: Form::Codex32,
                words: String::new(),
                strings: split(&bytes, NOW, 7),
                old: split(&bytes, NOW, 91),
                gone: split(&bytes, GONE, 33),
                master: bytes,
                ..seed(0, "")
            }
        };
        let mut seeds = match kind {
            Wallet::Words => vec![seed(0, "")],
            Wallet::Passphrase => vec![seed(0, PASSPHRASE)],
            Wallet::Electrum => vec![Seed {
                form: Form::Electrum,
                words: ELECTRUM.to_string(),
                ..seed(0, PASSPHRASE)
            }],
            Wallet::Codex32 => vec![strings()],
            Wallet::Mixed => vec![strings(), seed(1, PASSPHRASE), seed(2, "")],
            Wallet::Multisig => vec![seed(0, PASSPHRASE), seed(1, ""), seed(2, "")],
        };
        let path = match kind {
            Wallet::Electrum => "0h",
            Wallet::Multisig | Wallet::Mixed => "48h/1h/0h/2h",
            _ => "84h/1h/0h",
        };
        let derived = DerivationPath::from_str(&path.replace('h', "'")).expect("a path");
        let mut accounts = Vec::new();
        for s in &mut seeds {
            let keys = keys_of(s, &s.strings);
            s.fp = keys.info(0).expect("a key").fingerprint;
            let xpub = keys.xpub_at(c(), 0, &derived).expect("an account");
            accounts.push(format!(
                "[{}/{path}]{xpub}/<0;1>/*",
                &*faraday_keys::fp_text(s.fp)
            ));
            if s.form == Form::Electrum {
                let record = keys
                    .key_record(c(), 0, None, true, &[], Reveal::VaultEntry(Part::Words))
                    .expect("a record")
                    .into_record();
                s.master = record.field(field::KEY).unwrap_or_default().to_vec();
            }
        }
        let (descriptor, reordered) = if kind.several() {
            let of = |a: &[String]| format!("wsh(sortedmulti(2,{}))", a.join(","));
            let first = of(&accounts);
            accounts.rotate_left(1);
            (first, Some(of(&accounts)))
        } else {
            (format!("wpkh({})", accounts[0]), None)
        };
        Truth {
            kind,
            m: if kind.several() { 2 } else { 1 },
            seeds,
            descriptor,
            reordered,
        }
    }

    /// Whether the two sets of a codex32 seed read as one by their headers and are not.
    pub fn sets_share_a_header(&self) -> bool {
        let s = &self.seeds[0];
        let pairs = s.strings.iter().zip(&s.old);
        !s.old.is_empty() && pairs.clone().all(|(a, b)| a[..9] == b[..9] && a != b)
    }

    /// Seed `i` as Add a key takes it, come as `come`, with its passphrase or `pass` in its place.
    pub fn input(
        &self,
        i: usize,
        come: Come,
        pass: Option<&str>,
    ) -> (KeyInput, Option<SecretText>) {
        let s = &self.seeds[i];
        let words = SecretText::of(&s.words);
        let key = match s.form {
            Form::Words => KeyInput::Words(words),
            Form::Electrum => KeyInput::Electrum(words),
            Form::Codex32 => match come {
                Come::Without(n) => {
                    let typed = s.strings.iter().enumerate().filter(|x| x.0 != n % 3);
                    KeyInput::Shares(typed.map(|x| SecretText::of(x.1)).collect())
                }
                Come::Seed => KeyInput::Seed(Bytes::new(s.master.clone())),
                _ => KeyInput::Codex32(set_of(&s.strings).key().expect("a set made")),
            },
        };
        let pass = pass.unwrap_or(&s.pass);
        (key, (!pass.is_empty()).then(|| SecretText::of(pass)))
    }

    /// What a plan of the wallet is for, as the person's own keys make it: no key need be loaded.
    pub fn shape(&self) -> Shape {
        Shape {
            paths: Vec::new(),
            m: self.m,
            keys: self.seeds.len(),
            seeds: self
                .seeds
                .iter()
                .map(|s| PlanSeed {
                    name: Text::of(&faraday_keys::fp_text(s.fp)),
                    here: true,
                    shares: false,
                    passphrase: !s.pass.is_empty(),
                    electrum: s.form == Form::Electrum,
                })
                .collect(),
            splits: self.kind.several(),
            vaults: 0,
            seed_alone_fails: self.kind.several() || self.kind == Wallet::Electrum,
            text_files: false,
            silent: false,
            said: false,
        }
    }

    /// The plan of a backup made once the first set of seed 0 was rotated away.
    fn earlier_plan(&self, stored: Stored) -> Answers {
        let shape = self.shape();
        let made = keys_of(&self.seeds[0], &self.seeds[0].strings);
        let facts = made.info(0).expect("a key").codex32.clone();
        let mut plan = if stored == Stored::Paper {
            let mut sets = vec![None; shape.seeds.len()];
            sets[0].clone_from(&facts);
            let plain = Answers::defaults(&shape);
            faraday_plan::codex32::standard_over(c(), &shape, &sets, plain)
        } else {
            let form = C32::of_set(0, &facts.expect("a set"));
            let string = |n: usize| What::codex32_share(0, form.indices[n]);
            let (kept, second) = match stored {
                Stored::StringD => (2, 1),
                _ => (1, 2),
            };
            let mut paper = vec![vec![string(0)], vec![string(second)]];
            let vaults = if matches!(stored, Stored::StringC | Stored::StringD) {
                vec![vec![string(kept)], vec![What::Wallet]]
            } else {
                paper.push(vec![string(1)]);
                vec![vec![What::SeedPassphrase(1), What::Wallet]]
            };
            for i in 2..self.seeds.len() {
                paper[0].push(shape.words(i));
            }
            let mut spots = Vec::new();
            for (v, holds) in vaults.into_iter().enumerate() {
                paper[v].push(What::VaultStick(v));
                spots.push((At::Vault(v), holds));
            }
            let places = paper.len();
            let paper = paper.into_iter().enumerate();
            spots.extend(paper.map(|(p, holds)| (At::Place(p), holds)));
            let tagged = |w| (w, Tag::Secret);
            let spots = spots.into_iter().map(|(at, holds)| Spot {
                at,
                holds: holds.into_iter().map(tagged).collect(),
            });
            Answers {
                places,
                custom: true,
                codex32: vec![form],
                map: Some(spots.collect()),
                ..Answers::defaults(&shape)
            }
        };
        // The vault of the string keeps no plan: only what the item asks tells a copy of it.
        plan.set_keeps_plan(0, !matches!(stored, Stored::StringC | Stored::StringD));
        plan.rotated.push((0, 2, GONE));
        plan
    }

    /// Whether key record `k` is seed `i`, whatever passphrase it keeps.
    pub fn is_seed(&self, i: usize, k: &Kept) -> bool {
        let s = &self.seeds[i];
        match k {
            Kept::Key { words, payload, .. } => match s.form {
                Form::Words => words.as_deref() == Some(&s.words),
                Form::Electrum => {
                    words.as_deref() == Some(&s.words) || (words.is_none() && *payload == s.master)
                }
                Form::Codex32 => payload.windows(s.master.len()).any(|w| w == s.master),
            },
            _ => false,
        }
    }

    /// The string of seed `i` whose share index is `index`.
    pub fn string(&self, i: usize, index: char) -> Option<&str> {
        let of = |s: &&String| s.chars().nth(8) == Some(index.to_ascii_lowercase());
        self.seeds[i].strings.iter().find(of).map(String::as_str)
    }
}

/// A descriptor with no checksum and the keys of a `sortedmulti` in one order: the same wallet reads
/// the same however its keys were written.
pub fn wallet_text(descriptor: &str) -> String {
    let text = descriptor.split('#').next().unwrap_or_default();
    let text = text.replace('\'', "h");
    let Some((head, rest)) = text.split_once("sortedmulti(") else {
        return text;
    };
    let Some((inner, tail)) = rest.split_once(')') else {
        return text;
    };
    let mut parts: Vec<&str> = inner.split(',').collect();
    parts[1..].sort_unstable();
    format!("{head}sortedmulti({}){tail}", parts.join(","))
}

/// What a vault the person had may hold before the backup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Had {
    /// Seed `n`, with its passphrase where it has one.
    Seed(usize),
    /// Seed `n`'s words without the passphrase.
    Bare(usize),
    /// String `n` of seed 0's earlier set.
    Old(usize),
    /// String `n` of seed 0's set.
    String(usize),
    /// The wallet, its keys in another order where there is one.
    Wallet,
    /// String `n` of seed 0's set that was rotated away.
    Gone(usize),
    /// The plan of an earlier backup, which says that set was rotated away.
    Plan(Stored),
}

/// What an earlier backup's plan has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stored {
    /// A string a place, on paper.
    Paper,
    /// String C in one vault, the others on paper, the description in another vault.
    StringC,
    /// As that, with string D in the vault and C on paper.
    StringD,
    /// The second seed and the description in one vault, the first seed's strings on paper.
    SecondSeed,
}

/// The vault files made: by what they hold and their label.
type Made = HashMap<(Wallet, String, Vec<Had>), Vec<u8>>;

/// The file of a vault labelled `label` that holds `had`, made once.
pub fn vault(truth: &Truth, label: &str, id: u8, had: &[Had]) -> Vec<u8> {
    static MADE: Mutex<Option<Made>> = Mutex::new(None);
    let name = (truth.kind, label.to_string(), had.to_vec());
    let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
    made.get_or_insert_default()
        .entry(name)
        .or_insert_with(|| made_vault(truth, label, id, had))
        .clone()
}

fn made_vault(truth: &Truth, label: &str, id: u8, had: &[Had]) -> Vec<u8> {
    let file = faraday_testkit::vault_filled(label, id, |store, v| {
        had.iter().all(|h| {
            let record: Option<Record> = match *h {
                Had::Seed(n) | Had::Bare(n) => {
                    let keys = keys_of(&truth.seeds[n], &truth.seeds[n].strings);
                    let with = matches!(h, Had::Seed(_));
                    let why = Reveal::VaultEntry(Part::Words);
                    keys.key_record(c(), 0, None, with, &[], why)
                        .map(IntoRecord::into_record)
                }
                Had::Old(n) | Had::String(n) | Had::Gone(n) => {
                    let s = &truth.seeds[0];
                    let of = match h {
                        Had::Old(_) => &s.old,
                        Had::Gone(_) => &s.gone,
                        _ => &s.strings,
                    };
                    let keys = keys_of(s, of);
                    let index = of[n].as_bytes()[8];
                    keys.codex32_share_record(0, index, false, Reveal::VaultEntry(Part::Codex32))
                        .map(IntoRecord::into_record)
                }
                Had::Plan(stored) => {
                    let answers = truth.earlier_plan(stored).to_text();
                    Some(
                        Record::new(kind::PLAN)
                            .with(field::PLAN_WALLET, truth.descriptor.as_bytes())
                            .with(field::PLAN_ANSWERS, answers.as_bytes()),
                    )
                }
                Had::Wallet => {
                    let text = truth.reordered.as_ref().unwrap_or(&truth.descriptor);
                    Some(
                        Record::new(kind::WALLET)
                            .with(field::WALLET, text.as_bytes())
                            .with(field::WALLET_NAME, b"Kept"),
                    )
                }
            };
            record.is_some_and(|r| store.insert(v, r).is_some())
        })
    });
    file.unwrap_or_else(|_| panic!("the vault {label}"))
}
