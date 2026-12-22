//! The checklist: the plan's items in order, each with its title and done mark, and what an
//! item waits for (`docs/WALLETS.md` §13).

use faraday_kernel::Public;
use faraday_plan::{Answers, Item, Mapped, Shape};
use faraday_text::Text;

/// What a title says, without its words: the words are `present`'s.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Print the blank templates.
    Templates,
    /// Copy a seed by hand.
    Copy,
    /// Make codex32 strings.
    Codex32,
    /// Split a seed into Seed XOR parts.
    Parts,
    /// Write a passphrase on paper.
    Passphrase,
    /// The step of making a vault to hold the backup.
    Vault,
    /// Write the seed files.
    SeedFiles,
    /// Make a Krux code.
    KefCode,
    /// Keep the shares.
    Shares,
    /// Back up the wallet.
    Wallet,
    /// Write the public files.
    PublicFiles,
    /// The step of showing the wallet's descriptor to write down.
    ShowDescriptor,
    /// Put the copies in envelopes.
    Envelopes,
    /// Write the sticks.
    Sticks,
    /// Write the sticks and cards.
    SticksCards,
}

/// An item's title as a value: its kind and what the words fill in.
#[derive(Public)]
pub struct Title {
    pub(crate) kind: Kind,
    /// The blank templates the plan prints, for Templates; the vault's number, for a vault.
    pub(crate) n: usize,
    /// The seed's name, or the names of a vault's seeds joined.
    pub(crate) names: Text,
}

impl Title {
    fn plain(kind: Kind) -> Title {
        Title {
            kind,
            n: 0,
            names: Text::new(),
        }
    }

    fn of_seed(kind: Kind, name: &Text) -> Title {
        Title {
            kind,
            n: 0,
            names: name.clone(),
        }
    }
}

/// One line of the checklist.
#[derive(Debug, Clone)]
pub(crate) struct Row {
    pub(crate) item: Item,
    pub(crate) done: bool,
    pub(crate) title: Title,
}

/// What the person has done in this visit that the plan does not show.
#[derive(Debug, Clone, Default)]
pub(crate) struct Marks {
    /// The blank templates are printed from Faraday Starter.
    pub(crate) printed: bool,
    /// The descriptor was shown to the watch-only software.
    pub(crate) shown: bool,
    /// One envelope per place is ready.
    pub(crate) envelopes: bool,
    /// The seeds whose words were typed back and matched.
    pub(crate) typed: Vec<usize>,
    /// The seeds whose drawn SeedQR was scanned and matched.
    pub(crate) scanned: Vec<usize>,
    /// The scans of each seed's drawn SeedQR that did not match: the seed and the count.
    pub(crate) misses: Vec<(usize, u8)>,
    /// The copy each check named by **Which copy was this?**: the seed and the place.
    pub(crate) which: Vec<(usize, usize)>,
    /// The seeds whose passphrase on paper was checked.
    pub(crate) phrased: Vec<usize>,
    /// Each Seed XOR part typed back right: the seed and the part.
    pub(crate) parts: Vec<(usize, usize)>,
    /// Each codex32 string checked or skipped past: the seed and the string's index.
    pub(crate) strings: Vec<(usize, usize)>,
    /// Those of them skipped past, not checked.
    pub(crate) skipped: Vec<(usize, usize)>,
    /// The seeds whose Krux code was checked (and its drawn copy scanned, where it is on Paper).
    pub(crate) kef: Vec<usize>,
    /// Each plan vault Save into wrote, with what the plan put in it then.
    pub(crate) vaults: Vec<(usize, Want)>,
    /// The files the sheets' and the public files' Make put in the Outbox, by item.
    pub(crate) files: Vec<(Item, Vec<Text>)>,
    /// The items whose files are each in the Outbox now.
    pub(crate) out: Vec<Item>,
    /// The items whose files the wallet's backup flow wrote to sticks past the lock, as it
    /// carried them across it: done though the Outbox no longer holds the files.
    pub(crate) written: Vec<Item>,
}

/// What the plan puts in one of its vaults: what Save into writes, and what its done mark is read
/// against.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Want {
    /// Each seed, and whether its passphrase goes in with it.
    pub(crate) seeds: Vec<(usize, bool)>,
    /// The wallet's description.
    pub(crate) wallet: bool,
    /// A copy of the plan.
    pub(crate) plan: bool,
}

/// What the plan puts in each of its vaults, by the vault's number.
/// A seed's passphrase goes only into the vaults the plan keeps it in, whatever another one holds.
pub(crate) fn wants(shape: &Shape, answers: &Answers, mapped: &Mapped) -> Vec<Want> {
    let n = answers
        .vaults_made(shape)
        .into_iter()
        .max()
        .map_or(0, |v| v + 1);
    (0..n)
        .map(|v| (v, mapped.vault_pass(v)))
        .map(|(v, passes)| Want {
            seeds: answers
                .vault_seeds(shape, v)
                .into_iter()
                .map(|i| {
                    let pass = shape.seeds.get(i).is_some_and(|s| s.passphrase);
                    (i, pass && passes.contains(&i))
                })
                .collect(),
            wallet: answers.wallet_in_vault(v),
            plan: answers.keeps_plan(v),
        })
        .collect()
}

/// What the current plan asks of each seed, worked out with the map: what an item's done mark is
/// read against.
#[derive(Clone, Copy)]
pub(crate) struct Asks<'a> {
    /// How many parts seed `i`'s Seed XOR set has, none where it has no set.
    pub(crate) parts: &'a [usize],
    /// The strings of seed `i`'s codex32 set placed on paper.
    pub(crate) paper: &'a [Vec<usize>],
    /// What checking seed `i`'s copies by hand asks for, by the forms the plan copies it in.
    pub(crate) copies: &'a [faraday_plan::CopyChecks],
    /// What the plan puts in each of its vaults.
    pub(crate) vaults: &'a [Want],
}

/// Whether item `item` is done, by what the person did against what the plan now asks.
pub(crate) fn done(item: Item, marks: &Marks, asks: Asks<'_>) -> bool {
    let Asks {
        parts,
        paper,
        copies,
        vaults,
    } = asks;
    match item {
        Item::Templates => marks.printed,
        // Every form the plan copies the seed in now has matched: a form the plan added since
        // (a SeedQR beside the words) is still to check.
        Item::Copy(i) => {
            let c = copies.get(i).copied().unwrap_or_default();
            (c.typed || c.scan)
                && (!c.typed || marks.typed.contains(&i))
                && (!c.scan || marks.scanned.contains(&i))
        }
        Item::Passphrase(i) => marks.phrased.contains(&i),
        Item::Parts(i) => {
            let n = parts.get(i).copied().unwrap_or(0);
            n > 0 && (0..n).all(|j| marks.parts.contains(&(i, j)))
        }
        Item::ShowDescriptor => marks.shown,
        Item::Envelopes => marks.envelopes,
        // Every string placed on paper checked, typed back or skipped (`docs/CODEX32.md` §9.4).
        Item::Codex32(i) => {
            let paper = paper.get(i).map_or(&[][..], Vec::as_slice);
            !paper.is_empty() && paper.iter().all(|&j| marks.strings.contains(&(i, j)))
        }
        Item::KefCode(i) => marks.kef.contains(&i),
        // Save into wrote what the plan now puts in the vault.
        Item::Vault(v) => vaults
            .get(v)
            .is_some_and(|want| marks.vaults.iter().any(|(u, w)| *u == v && w == want)),
        // Every file the item's Make put in the Outbox is there, or was written past the lock
        // (`main`'s rule).
        Item::Sheets | Item::PublicFiles | Item::SeedFiles => {
            marks.out.contains(&item) || marks.written.contains(&item)
        }
        Item::Sticks => false,
    }
}

/// The rows of the checklist the plan asks for, each with its done mark.
pub(crate) fn rows(
    shape: &Shape,
    answers: &Answers,
    mapped: &Mapped,
    marks: &Marks,
    asks: Asks<'_>,
    cards: bool,
) -> Vec<Row> {
    faraday_plan::checklist_on(shape, answers, mapped)
        .into_iter()
        .map(|item| Row {
            item,
            done: done(item, marks, asks),
            title: title(item, shape, answers, mapped, cards),
        })
        .collect()
}

/// The place of the first row not done: the rows after it wait for it.
pub(crate) fn waiting(rows: &[Row]) -> Option<usize> {
    rows.iter().position(|r| !r.done)
}

/// Whether row `at` may open: every row before it is done.
pub(crate) fn reachable(rows: &[Row], at: usize) -> bool {
    at < rows.len() && rows[..at].iter().all(|r| r.done)
}

/// The blank templates the plan prints: those of the words, the codex32 strings and the Krux
/// codes, at least one.
pub(crate) fn templates(shape: &Shape, answers: &Answers, mapped: &Mapped) -> usize {
    let words = faraday_plan::templates_on(shape, mapped);
    let c32: usize = faraday_plan::codex32::templates_of(answers, mapped)
        .iter()
        .map(|&(_, _, n)| n)
        .sum();
    let kef: usize = shape
        .here()
        .into_iter()
        .map(|i| faraday_plan::kef_paper_places(mapped, i))
        .sum();
    (words + c32 + kef).max(1)
}

/// The title of `item`, as the plan stands.
pub(crate) fn title(
    item: Item,
    shape: &Shape,
    answers: &Answers,
    mapped: &Mapped,
    cards: bool,
) -> Title {
    let seed = |i: usize| {
        shape
            .seeds
            .get(i)
            .map_or_else(Text::new, |s| s.name.clone())
    };
    match item {
        Item::Templates => Title {
            kind: Kind::Templates,
            n: templates(shape, answers, mapped),
            names: Text::new(),
        },
        Item::Codex32(i) => Title::of_seed(Kind::Codex32, &seed(i)),
        Item::Copy(i) => Title::of_seed(Kind::Copy, &seed(i)),
        Item::Parts(i) => Title::of_seed(Kind::Parts, &seed(i)),
        Item::Passphrase(i) => Title::of_seed(Kind::Passphrase, &seed(i)),
        Item::KefCode(i) => Title::of_seed(Kind::KefCode, &seed(i)),
        Item::Vault(v) => {
            let names: Vec<Text> = answers
                .vault_seeds(shape, v)
                .into_iter()
                .map(seed)
                .collect();
            let names: Vec<&str> = names.iter().map(Text::as_str).collect();
            Title {
                kind: Kind::Vault,
                n: v + 1,
                names: Text::joined(&names, ", "),
            }
        }
        Item::SeedFiles => Title::plain(Kind::SeedFiles),
        Item::Sheets if answers.split && shape.splits => Title::plain(Kind::Shares),
        Item::Sheets => Title::plain(Kind::Wallet),
        Item::PublicFiles => Title::plain(Kind::PublicFiles),
        Item::Sticks if cards => Title::plain(Kind::SticksCards),
        Item::Sticks => Title::plain(Kind::Sticks),
        Item::ShowDescriptor => Title::plain(Kind::ShowDescriptor),
        Item::Envelopes => Title::plain(Kind::Envelopes),
    }
}
