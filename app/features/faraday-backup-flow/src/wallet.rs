//! A wallet backup's part of the kept state: what the flow of a wallet keeps across a lock beyond
//! the plan, as `main` kept it (`WalletFlow`), line for line. Never a secret: a fingerprint as
//! text, a record's tag, a SHA-256, a wallet's id, its shape and the answers its plan is drawn
//! from. No key, word, passphrase or share is held here; a made key is in the vaults.
//!
//! The kept form is `kept.rs`'s lines, each beginning `w`: a line that does not read spoils its
//! flow, and a made wallet flow that does not name its wallet is dropped (`valid`).

use faraday_bip::policy::WalletId;
use faraday_kernel::Public;
use faraday_plan::{Answers, Mapped, Seed, Shape};
use faraday_present::wallet_files::ReadBack;
use faraday_text::{Text, text};

use crate::handed::Marked;
use crate::kept::{clean, hex, hex_array};
use crate::plan::Target;

/// The most seeds a kept shape may name; more is a corrupt state.
const MAX_SEEDS: usize = 64;

/// A mark, among what a vault was sealed with, for the wallet's description. A seed's mark is its
/// number. The marks are `main`'s, which a kept flow holds.
const WALLET_MARK: usize = 1_000_000;
/// Seed `s`'s passphrase with its seed: this plus `s`.
const PASS_MARK: usize = 2_000_000;
/// Wallet share `j`: this plus `j`.
const SHARE_MARK: usize = 3_000_000;
/// The keys left off each share, where the vault keeps one: this plus their number.
const OMIT_MARK: usize = 4_000_000;
/// Seed `s`'s passphrase kept alone: this plus `s`. A codex32 string's mark is above these
/// (`Mapped::string_marks`).
const PASS_ALONE_MARK: usize = 5_000_000;
/// The first mark past them.
const STRING_MARK: usize = 6_000_000;

/// What a sealed mark stands for.
#[derive(Clone, Copy)]
pub(crate) enum Mark {
    /// This seed.
    Seed(usize),
    /// The wallet's description.
    Wallet,
    /// This seed's passphrase, with the seed.
    Pass(usize),
    /// This share of the wallet.
    Share(usize),
    /// This seed's passphrase, alone.
    PassAlone(usize),
    /// How the shares are split, or a codex32 string.
    Other,
}

impl Mark {
    pub(crate) fn of(mark: usize) -> Mark {
        match mark {
            0..WALLET_MARK => Mark::Seed(mark),
            WALLET_MARK => Mark::Wallet,
            PASS_MARK..SHARE_MARK => Mark::Pass(mark - PASS_MARK),
            SHARE_MARK..OMIT_MARK => Mark::Share(mark - SHARE_MARK),
            PASS_ALONE_MARK..STRING_MARK => Mark::PassAlone(mark - PASS_ALONE_MARK),
            _ => Mark::Other,
        }
    }
}

/// What plan `a`, mapped as `m`, puts in its vault `v`, a mark for each thing: a vault whose marks
/// are not those it was sealed with is filled again (`docs/BACKUP-FLOW.md` §15.8).
pub(crate) fn sealed_marks(m: &Mapped, shape: &Shape, a: &Answers, v: usize) -> Vec<usize> {
    let mut marks = a.vault_seeds(shape, v);
    if a.wallet_in_vault(v) {
        marks.push(WALLET_MARK);
    }
    let shares = m.vault_shares(v);
    marks.extend(shares.iter().map(|j| SHARE_MARK + j));
    if !shares.is_empty() {
        // Another number of keys left off makes each share another text (§17.7).
        marks.push(OMIT_MARK + a.omit);
    }
    marks.extend(
        m.vault_pass(v)
            .into_iter()
            .filter(|&s| shape.seeds.get(s).is_some_and(|x| x.passphrase))
            .map(|s| PASS_MARK + s),
    );
    marks.extend(
        m.vault_passphrases(v)
            .into_iter()
            .map(|s| PASS_ALONE_MARK + s),
    );
    marks.extend(m.string_marks(a, v));
    marks
}

/// Whether a vault sealed with the marks `had` holds what `mark` stands for: the thing itself, a
/// passphrase kept alone also from the seed kept with it, a share also from the description.
pub(crate) fn gives(had: &[usize], mark: usize) -> bool {
    had.contains(&mark)
        || match Mark::of(mark) {
            Mark::PassAlone(s) => had.contains(&(PASS_MARK + s)),
            Mark::Share(_) => had.contains(&WALLET_MARK),
            Mark::Seed(_) | Mark::Wallet | Mark::Pass(_) | Mark::Other => false,
        }
}

/// Whether `mark` stands for a secret, which leaves a vault only where it is held elsewhere.
pub(crate) fn secret(mark: usize) -> bool {
    !matches!(Mark::of(mark), Mark::Wallet | Mark::Share(_))
        && !(OMIT_MARK..PASS_ALONE_MARK).contains(&mark)
}

/// Whether a vault sealed with the marks `had` holds the secret `mark` stands for: a passphrase alone
/// or with its seed is one secret.
pub(crate) fn shows(had: &[usize], mark: usize) -> bool {
    match Mark::of(mark) {
        Mark::Pass(s) | Mark::PassAlone(s) => {
            had.contains(&(PASS_MARK + s)) || had.contains(&(PASS_ALONE_MARK + s))
        }
        _ => had.contains(&mark),
    }
}

/// A wallet flow's kept part.
#[derive(Public)]
pub struct WalletPart {
    /// What the plan is for.
    pub(crate) shape: ShapeKept,
    /// The answers the plan is drawn from, as `Answers::to_text` writes them.
    pub(crate) answers: Text,
    /// The wallet's descriptor checksum once the wallet exists.
    pub(crate) checksum: Option<Text>,
    /// The wallet's id (its whole descriptor), as hex.
    pub(crate) id: Option<Text>,
    /// What tells the wallet in any order of its keys (`faraday_kernel::vaults::wallet_same`).
    pub(crate) same: Option<Text>,
    /// The wallet's name.
    pub(crate) name: Text,
    /// The fingerprints, as text, of the keys that spend nothing until the last stick is written.
    pub(crate) held: Vec<Text>,
    /// What each vault of the plan was last sealed whole with, by vault, as [`sealed_marks`] tells it;
    /// and, while it is one to fill, what each plan since put in it.
    pub(crate) sealed: Vec<(usize, Vec<usize>)>,
    /// What earlier plans put in a vault still to fill, as those marks: it may be there by the
    /// person's hand, and no copy or lock is known to have put it there. Kept over a lock.
    pub(crate) put: Vec<(usize, Vec<usize>)>,
    /// What each vault held before this flow first put anything in it, by the vault's salt.
    pub(crate) before: Vec<([u8; 32], Vec<Text>)>,
    /// The keys, by fingerprint, another wallet's record in each vault names, by salt.
    pub(crate) others: Vec<([u8; 32], Vec<Text>)>,
    /// The plan kept the description, a sheet or a share, on paper or as files.
    pub(crate) pieces: bool,
    /// Each seed's fingerprint without its passphrase, as text.
    pub(crate) base: Vec<Text>,
    /// The digest of each share of the description a vault of the plan keeps, by its number, as the
    /// handover told it; empty for one not known. The text itself is not kept.
    pub(crate) shares: Vec<Option<Text>>,
    /// What each vault was last sealed without, by the plan's number, as this start saw it: for the
    /// Write card's words alone, so not kept over the next lock.
    pub(crate) lacks: Vec<(usize, crate::sticks::Lack)>,
    /// What the plan as it is now puts in each vault the round fills, as [`sealed_marks`] tells it:
    /// worked out at each change and each start (`BackupFlow::round_takes`), so not kept.
    pub(crate) takes: Vec<(usize, Vec<usize>)>,
    /// The SHA-256 of each public file and sheet handed over, by name: another file under the name is
    /// not written.
    pub(crate) public: Vec<(Text, [u8; 32])>,
    /// The files made at Lock and write for the sticks at places, each with what of the plan it is.
    pub(crate) stick: Vec<OnStick>,
    /// The files the plan keeps on its sticks that the flow has none to write for, as this start saw
    /// the plan; `None` until it is worked out, which counts as one owed. Not kept over the next lock.
    pub(crate) owed: Option<Vec<Owed>>,
    /// What Make a new wallet or Restore keeps while the vaults are set up across a lock.
    pub(crate) again: Option<Again>,
    /// What each picture the write step puts on a stick must read back as, by its name.
    pub(crate) readback: Vec<(Text, ReadBack)>,
    /// What the person marked done on the wallet's checklist before its Lock and write.
    pub(crate) marks: Marked,
}

/// A file made for a stick at a place.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct OnStick {
    /// What of the plan it is, or is a part of (`faraday_plan::what_code`).
    pub(crate) what: Text,
    /// Its name.
    pub(crate) name: Text,
    /// Its SHA-256: another file under the name is not written. None for a secret, of which nothing is
    /// kept.
    pub(crate) sha: Option<[u8; 32]>,
}

/// A file the plan keeps on a stick that the flow does not have.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Owed {
    /// The stick; none where the flow has no such stick.
    pub(crate) on: Option<Target>,
    /// The file as the plan names it; none for the public files.
    pub(crate) file: Option<Text>,
}

/// The state of Make a new wallet or Restore, kept while its vaults are set up across a lock.
/// The kind and the form are the numbers `faraday-create` writes; that crate is not this one's
/// to read, so only a number it writes is kept (`kind_known`).
#[derive(Public, PartialEq, Eq)]
pub struct Again {
    /// Restore, not Make a new wallet.
    pub(crate) restore: bool,
    /// The kind's number in a kept flow.
    pub(crate) kind: u8,
    /// Signatures needed.
    pub(crate) m: usize,
    /// Keys.
    pub(crate) n: usize,
    /// A single key's Backup card as answered: 0 for none, 1 words, 2 codex32 shares.
    pub(crate) backup: usize,
}

/// The kind numbers a kept flow may hold: a kind's own (0 to 7, 9) and the one folded into Single
/// key (10). Eight was a kind since removed and reads as none.
fn kind_known(code: u8) -> bool {
    matches!(code, 0..=7 | 9 | 10)
}

/// The most Backup card answers: none, words, codex32 shares.
const MAX_BACKUP_FORM: usize = 2;

/// What the plan is for, in the parts a kept flow holds.
#[derive(Public, PartialEq, Eq)]
pub struct ShapeKept {
    pub(crate) m: usize,
    pub(crate) keys: usize,
    pub(crate) splits: bool,
    pub(crate) vaults: usize,
    pub(crate) seed_alone_fails: bool,
    pub(crate) text_files: bool,
    pub(crate) silent: bool,
    pub(crate) seeds: Vec<SeedKept>,
}

/// One seed of the wallet, as the plan sees it.
#[derive(Public, PartialEq, Eq)]
pub struct SeedKept {
    pub(crate) name: Text,
    pub(crate) here: bool,
    pub(crate) passphrase: bool,
    pub(crate) shares: bool,
    /// Loaded from Electrum's seed words: its copy by hand is Electrum's words on paper, never a
    /// SeedQR or a file of them (`docs/KEY-FORMS.md` §8.4).
    pub(crate) electrum: bool,
}

impl ShapeKept {
    fn blank() -> ShapeKept {
        ShapeKept {
            m: 1,
            keys: 1,
            splits: false,
            vaults: 0,
            seed_alone_fails: false,
            text_files: false,
            silent: false,
            seeds: Vec::new(),
        }
    }

    /// The plan's shape.
    pub(crate) fn shape(&self) -> Shape {
        Shape {
            paths: Vec::new(),
            m: self.m,
            keys: self.keys,
            seeds: self
                .seeds
                .iter()
                .map(|s| Seed {
                    name: s.name.clone(),
                    here: s.here,
                    shares: s.shares,
                    passphrase: s.passphrase,
                    electrum: s.electrum,
                })
                .collect(),
            splits: self.splits,
            vaults: self.vaults,
            seed_alone_fails: self.seed_alone_fails,
            text_files: self.text_files,
            silent: self.silent,
            said: false,
        }
    }
}

impl WalletPart {
    /// An empty wallet part, filled by the lines that follow.
    pub(crate) fn blank() -> WalletPart {
        WalletPart {
            shape: ShapeKept::blank(),
            answers: Answers::default().to_text(),
            checksum: None,
            id: None,
            same: None,
            name: Text::new(),
            held: Vec::new(),
            sealed: Vec::new(),
            put: Vec::new(),
            before: Vec::new(),
            others: Vec::new(),
            pieces: false,
            base: Vec::new(),
            shares: Vec::new(),
            lacks: Vec::new(),
            takes: Vec::new(),
            public: Vec::new(),
            stick: Vec::new(),
            owed: None,
            again: None,
            readback: Vec::new(),
            marks: Marked::default(),
        }
    }

    /// The answers the plan is drawn from.
    pub(crate) fn answers(&self) -> Option<Answers> {
        Answers::from_text(&self.shape.shape(), self.answers.as_str())
    }
}

fn part(wallet: &mut Option<WalletPart>) -> &mut WalletPart {
    wallet.get_or_insert_with(WalletPart::blank)
}

fn list(items: &[Text]) -> Text {
    Text::joined(items, ",")
}

fn items(s: &str) -> Vec<Text> {
    s.split(',')
        .filter(|x| !x.is_empty())
        .map(Text::of)
        .collect()
}

/// A wallet's lines, appended to `out`: `setup` is the flow's own mark.
pub(crate) fn encode(out: &mut Text, w: &WalletPart, setup: bool) {
    out.push_str(&text!(
        "wallet\t{}\t{}\t{}\n",
        &*clean(w.checksum.as_ref().map_or("", |t| t.as_str())),
        &*clean(&w.name),
        &*list(&w.held.iter().map(|h| clean(h)).collect::<Vec<_>>())
    ));
    if let Some(id) = &w.id {
        out.push_str(&text!("wid\t{}\n", &**id));
    }
    if let Some(same) = &w.same {
        out.push_str(&text!("wsame\t{}\n", &*clean(same)));
    }
    if !w.base.is_empty() {
        out.push_str(&text!(
            "wbase\t{}\n",
            &*list(&w.base.iter().map(|b| clean(b)).collect::<Vec<_>>())
        ));
    }
    if !w.shares.is_empty() {
        let digests = w.shares.iter().map(|d| d.clone().unwrap_or_default());
        out.push_str(&text!(
            "wshares\t{}\n",
            &*list(&digests.collect::<Vec<_>>())
        ));
    }
    for (v, seeds) in &w.sealed {
        let seeds: Vec<Text> = seeds.iter().map(|s| text!("{s}")).collect();
        out.push_str(&text!("wsealed\t{v}\t{}\n", &*list(&seeds)));
    }
    for (v, marks) in &w.put {
        let marks: Vec<Text> = marks.iter().map(|s| text!("{s}")).collect();
        out.push_str(&text!("wput\t{v}\t{}\n", &*list(&marks)));
    }
    if w.pieces {
        out.push_str("wpieces\t1\n");
    }
    for (name, back) in &w.readback {
        match back {
            ReadBack::Codes(sha) => {
                out.push_str(&text!("wqr\t{}\t{}\n", &*clean(name), &*hex(sha)));
            }
            ReadBack::Seed(fp) => {
                out.push_str(&text!("wqs\t{}\t{}\n", &*clean(name), &*clean(fp)));
            }
            ReadBack::Codex32(fp, index) => {
                out.push_str(&text!(
                    "wqc\t{}\t{}\t{}\n",
                    &*clean(name),
                    &*clean(fp),
                    char::from(*index)
                ));
            }
        }
    }
    for (salt, held) in &w.before {
        out.push_str(&text!(
            "wbefore\t{}\t{}\n",
            &*hex(salt),
            &*list(&held.iter().map(|h| clean(h)).collect::<Vec<_>>())
        ));
    }
    for (salt, fps) in &w.others {
        out.push_str(&text!(
            "wothers\t{}\t{}\n",
            &*hex(salt),
            &*list(&fps.iter().map(|h| clean(h)).collect::<Vec<_>>())
        ));
    }
    let s = &w.shape;
    out.push_str(&text!(
        "wshape\t{}\t{}\t{}\t{}\t{}\t{}{}\n",
        s.m,
        s.keys,
        u8::from(s.splits),
        s.vaults,
        u8::from(s.seed_alone_fails),
        u8::from(s.text_files),
        // Only a silent payments wallet's flow has a field more.
        if s.silent { "\t1" } else { "" }
    ));
    for sd in &s.seeds {
        out.push_str(&text!(
            "wseed\t{}\t{}\t{}\t{}{}\n",
            &*clean(&sd.name),
            u8::from(sd.here),
            u8::from(sd.passphrase),
            u8::from(sd.shares),
            // Only an Electrum seed's line has a field more.
            if sd.electrum { "\t1" } else { "" }
        ));
    }
    if setup {
        out.push_str("wsetup\t1\n");
    }
    if let Some(a) = &w.again {
        out.push_str(&text!(
            "wagain\t{}\t{}\t{}\t{}\t{}\n",
            u8::from(a.restore),
            a.kind,
            a.m,
            a.n,
            a.backup
        ));
    }
    for (name, sha) in &w.public {
        out.push_str(&text!("wpub\t{}\t{}\n", &*clean(name), &*hex(sha)));
    }
    for f in &w.stick {
        let sha = f.sha.as_ref().map(hex).unwrap_or_default();
        out.push_str(&text!(
            "wstick\t{}\t{}\t{}\n",
            &*clean(&f.what),
            &*clean(&f.name),
            &*sha
        ));
    }
    if w.marks != Marked::default() {
        out.push_str(&text!("wmarks\t{}\n", &*w.marks.encode()));
    }
    out.push_str(&text!(
        "wans\t{}\n",
        &*clean(&Text::replaced(w.answers.as_str(), "\n", "|"))
    ));
}

/// One `w` line of a flow; `None` for a line that is not a wallet's. `Some(false)` when it does
/// not read.
pub(crate) fn read_line(
    wallet: &mut Option<WalletPart>,
    setup: &mut bool,
    f: &[&str],
) -> Option<bool> {
    Some(match *f {
        ["wallet", checksum, name, held] => {
            let w = part(wallet);
            w.checksum = (!checksum.is_empty()).then(|| Text::of(checksum));
            w.name = Text::of(name);
            w.held = items(held);
            true
        }
        ["wid", id] => match WalletId::from_hex(id) {
            Some(id) => {
                part(wallet).id = Some(id.to_hex());
                true
            }
            None => false,
        },
        ["wsame", same] => match faraday_crypto::hex::decode_exact::<16>(same) {
            Some(_) => {
                part(wallet).same = Some(Text::of(same));
                true
            }
            None => false,
        },
        ["wbase", l] => {
            part(wallet).base = l.split(',').map(Text::of).collect();
            true
        }
        ["wshares", l] => {
            let digests = l.split(',');
            part(wallet).shares = digests
                .map(|d| (!d.is_empty()).then(|| Text::of(d)))
                .collect();
            true
        }
        ["wqr", name, sha] => match hex_array(sha) {
            Some(sha) => {
                part(wallet)
                    .readback
                    .push((Text::of(name), ReadBack::Codes(sha)));
                true
            }
            None => false,
        },
        ["wqs", name, fp] => {
            part(wallet)
                .readback
                .push((Text::of(name), ReadBack::Seed(Text::of(fp))));
            true
        }
        ["wqc", name, fp, index] => match index.as_bytes() {
            [index] => {
                part(wallet)
                    .readback
                    .push((Text::of(name), ReadBack::Codex32(Text::of(fp), *index)));
                true
            }
            _ => false,
        },
        ["wpieces", on] => {
            part(wallet).pieces = on == "1";
            true
        }
        ["wbefore" | "wothers", salt, l] => match hex_array(salt) {
            Some(salt) => {
                let w = part(wallet);
                if f[0] == "wbefore" {
                    w.before.push((salt, items(l)));
                } else {
                    w.others.push((salt, items(l)));
                }
                true
            }
            None => false,
        },
        [kind @ ("wsealed" | "wput"), v, marks] => match v.parse::<usize>() {
            Ok(v) => {
                let marks = marks.split(',').filter_map(|x| x.parse().ok()).collect();
                let part = part(wallet);
                let of = if kind == "wput" {
                    &mut part.put
                } else {
                    &mut part.sealed
                };
                of.push((v, marks));
                true
            }
            Err(_) => false,
        },
        ["wshape", m, keys, splits, vaults]
        | ["wshape", m, keys, splits, vaults, _]
        | ["wshape", m, keys, splits, vaults, _, _]
        | ["wshape", m, keys, splits, vaults, _, _, _] => {
            let (Ok(m), Ok(keys), Ok(vaults)) = (m.parse(), keys.parse(), vaults.parse()) else {
                return Some(false);
            };
            if vaults > faraday_plan::MAX_VAULTS {
                return Some(false);
            }
            let s = &mut part(wallet).shape;
            s.m = m;
            s.keys = keys;
            s.splits = splits == "1";
            s.vaults = vaults;
            s.seed_alone_fails = f.get(5) == Some(&"1");
            // Missing in a flow kept before it was written.
            s.text_files = f.get(6) == Some(&"1");
            s.silent = f.get(7) == Some(&"1");
            true
        }
        // Whether the key is kept as shares is missing in a flow kept before it was written; the
        // last field, whether the seed is Electrum's, is written for an Electrum seed alone.
        ["wseed", name, here, pass, ref rest @ ..] if rest.len() <= 2 => {
            let s = &mut part(wallet).shape;
            if s.seeds.len() >= MAX_SEEDS {
                return Some(false);
            }
            s.seeds.push(SeedKept {
                name: Text::of(name),
                here: here == "1",
                passphrase: pass == "1",
                shares: rest.first() == Some(&"1"),
                electrum: rest.get(1) == Some(&"1"),
            });
            true
        }
        ["wagain", restore, kind, m, n, ref rest @ ..] if rest.len() <= 1 => {
            let (Ok(kind), Ok(m), Ok(n)) = (kind.parse::<u8>(), m.parse(), n.parse()) else {
                return Some(false);
            };
            let backup = match rest.first().map(|f| f.parse::<usize>()) {
                None => 0,
                Some(Ok(f)) if f <= MAX_BACKUP_FORM => f,
                Some(_) => return Some(false),
            };
            if !kind_known(kind) {
                return Some(false);
            }
            part(wallet).again = Some(Again {
                restore: restore == "1",
                kind,
                m,
                n,
                backup,
            });
            true
        }
        ["wmarks", ref rest @ ..] => match Marked::read(rest) {
            Some(marks) => {
                part(wallet).marks = marks;
                true
            }
            None => false,
        },
        ["wpub", name, sha] => match hex_array(sha) {
            Some(sha) => {
                part(wallet).public.push((Text::of(name), sha));
                true
            }
            None => false,
        },
        ["wstick", what, name, sha] => {
            let sha = match (sha, hex_array(sha)) {
                ("", _) => None,
                (_, Some(sha)) => Some(sha),
                _ => return Some(false),
            };
            part(wallet).stick.push(OnStick {
                what: Text::of(what),
                name: Text::of(name),
                sha,
            });
            true
        }
        ["wsetup", on] => {
            part(wallet);
            *setup = on == "1";
            true
        }
        ["wans", answers] => {
            let w = part(wallet);
            let t = Text::replaced(answers, "|", "\n");
            if Answers::from_text(&w.shape.shape(), t.as_str()).is_none() {
                return Some(false);
            }
            w.answers = t;
            true
        }
        _ => return None,
    })
}
