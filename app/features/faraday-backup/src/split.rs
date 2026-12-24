//! Seed XOR parts made on Back up (`docs/BACKUP-FLOW.md` §17.26, F276, F285): the split of a
//! seed's words on the system's randomness, **Make new parts** where its key has a set already,
//! the parts on show until they are put away, and Check my copy of a part. The set is recorded
//! on the key first; its parts are shown, and the plan takes them, only once the session has kept
//! it, so no part is written down that the key and the plan do not know.

use faraday_bip::bip39::Language;
use faraday_kernel::session::{Draw, NoRandomness, RecordRefusal, RecordSet, SetMade};
use faraday_kernel::{AtLock, Ctx, FlowFx, FlowMsg, Holds, Ticket, View, Waiting};
use faraday_keys::{Held, Reveal, identity};
use faraday_plan::xor::Xor;
use faraday_plan::{Answers, Item};
use faraday_port::bytes::Bytes;
use faraday_strings::EN;
use faraday_text::Text;
use faraday_vault::xor::XorFacts;

use crate::copy::Of;
use crate::{BackUp, Own, Refusal};

/// The seed the item `item` is of, for the items of one seed.
pub(crate) fn seed_of(item: Item) -> Option<usize> {
    match item {
        Item::Copy(i)
        | Item::Passphrase(i)
        | Item::Codex32(i)
        | Item::Parts(i)
        | Item::KefCode(i) => Some(i),
        _ => None,
    }
}

/// The parts of a seed, made here.
struct Made {
    /// The seed's place in the plan.
    seed: usize,
    /// Each part's master fingerprint.
    parts: Vec<[u8; 4]>,
    /// Each part's words: wiped as they drop.
    lines: Held<Vec<Text>>,
}

/// The parts of one split, or none.
#[derive(Default)]
enum Parts {
    /// None made, or put away.
    #[default]
    Away,
    /// Made, and still here.
    Here(Made),
}

impl Parts {
    /// The parts, while they are here.
    fn here(&self) -> Option<&Made> {
        match self {
            Parts::Here(made) => Some(made),
            Parts::Away => None,
        }
    }
}

impl AtLock for Parts {
    fn holds(&self) -> Holds {
        Holds::secret(self.here().is_some())
    }

    /// What is on show is the reveal part's to hide; the parts stay, as they cannot be shown
    /// again once dropped.
    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = Parts::Away;
    }

    // No passphrase field.
    fn stick_arrived(&mut self) {}
}

/// The split under way and the parts it made.
#[derive(Default, AtLock)]
pub(crate) struct Split {
    /// The draw asked.
    #[lock(session)]
    draw: Waiting,
    /// The seed the draw is for, and how many parts.
    #[lock(session)]
    asked: Option<(usize, u8)>,
    /// The parts made whose set the session has not answered for: not shown yet.
    #[lock(typed)]
    offered: Parts,
    /// The parts on show, until they are put away.
    #[lock(typed)]
    made: Parts,
    /// **Put them away** was pressed with a part not checked: the next press does it.
    #[lock(session)]
    skip: bool,
}

impl Split {
    /// Everything made is wiped and what was asked is no longer waited for, as at a lock.
    pub(crate) fn put_away(&mut self) {
        AtLock::at_lock(self);
    }

    /// The item open is of seed `seed`: the parts of another go.
    pub(crate) fn keep_of(&mut self, seed: usize) {
        let other = |p: &Parts| p.here().is_some_and(|m| m.seed != seed);
        if other(&self.made) || other(&self.offered) || self.asked.is_some_and(|(s, _)| s != seed) {
            self.put_away();
        }
    }

    /// Whether a split waits for its randomness.
    pub(crate) fn waits(&self) -> bool {
        self.draw.live()
    }

    /// The seeds whose parts are here or asked for.
    fn seeds(&self) -> impl Iterator<Item = usize> + '_ {
        let of = |p: &Parts| p.here().map(|m| m.seed);
        [
            of(&self.made),
            of(&self.offered),
            self.asked.map(|(s, _)| s),
        ]
        .into_iter()
        .flatten()
    }

    /// The words of the parts made of seed `seed` while they are here and are the set `set`.
    fn lines_of(&self, seed: usize, set: &Xor) -> Option<&[Text]> {
        let made = self.made.here().filter(|m| m.seed == seed)?;
        (made.parts == set.parts).then(|| made.lines.as_slice())
    }

    /// The words of each part made of seed `seed`, while they are not put away.
    pub(crate) fn lines(&self, seed: usize) -> Option<&[Text]> {
        let made = self.made.here().filter(|m| m.seed == seed)?;
        Some(made.lines.as_slice())
    }

    /// Whether the next **Put them away** goes past a part not checked.
    pub(crate) fn skips(&self) -> bool {
        self.skip
    }
}

impl BackUp {
    /// A key was removed: the parts of a seed whose key is no longer here go with it, made, offered
    /// or asked for, as they rebuild it.
    pub(crate) fn split_gone(&mut self, view: &View<'_>) {
        let here = |seed| self.copy_place(Of::Words(seed), view).is_some();
        if !self.split().seeds().all(here) {
            self.split_mut().put_away();
        }
    }

    /// Whether the key of seed `seed` records a Seed XOR set the plan has neither as its set nor
    /// as an old one, read from the key as it is: Convert can have recorded it since Begin. New
    /// parts would replace it and leave its parts recorded nowhere.
    pub(crate) fn set_not_on_plan(&self, seed: usize, view: &View<'_>) -> bool {
        let info = self
            .copy_place(Of::Words(seed), view)
            .and_then(|place| view.session.keys().info(place));
        let Some(set) = info.and_then(|k| k.xor.as_ref()) else {
            return false;
        };
        let plan = self.answers();
        !plan
            .xor(seed)
            .into_iter()
            .chain(plan.old_sets(seed))
            .any(|x| x.parts == set.parts)
    }

    /// Why seed `seed` is not split: its key has no words here, or not of the English list, on
    /// which alone the parts are restored; the plan does not have the set the key records; or the
    /// plan cannot keep the set it has as one more old set (four a seed). A key with no set takes
    /// its first. Past the lock paper stays as made, and the quick paper backup makes no parts.
    pub(crate) fn parts_refusal(&self, seed: usize, view: &View<'_>) -> Option<Refusal> {
        if self.quick().is_some() {
            return Some(Refusal::NotListed);
        }
        let info = self
            .copy_place(Of::Words(seed), view)
            .and_then(|place| view.session.keys().info(place))
            .filter(|k| k.has_words());
        let Some(info) = info else {
            return Some(Refusal::NoWordsToSplit);
        };
        if info.language != Language::English {
            return Some(Refusal::PartsEnglishOnly);
        }
        if self.past_lock() {
            return Some(Refusal::FilesAfterLock);
        }
        if self.set_not_on_plan(seed, view) {
            return Some(Refusal::SetNotOnPlan);
        }
        (self.answers().xor(seed).is_some() && !self.keeps_one_more(seed))
            .then_some(Refusal::NoMoreOldParts)
    }

    /// Whether the plan can keep the set it has of seed `seed` as one more old set.
    fn keeps_one_more(&self, seed: usize) -> bool {
        self.answers()
            .xor(seed)
            .cloned()
            .is_some_and(|cur| self.takes(cur))
    }

    /// Whether the plan can take `new` in place of the set it has of the same seed.
    fn takes(&self, new: Xor) -> bool {
        let mut trial = self.answers().clone();
        trial.make_new_parts(self.shape(), new.seed, new).is_some()
    }

    /// Seed `seed` is to be split into `parts`: the randomness is asked for. The press was
    /// screened (`parts_refusal`).
    pub(crate) fn parts_ask(&mut self, seed: usize, parts: u8, cx: &Ctx<'_>) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        if cx.view.mode.practice || !(2..=4).contains(&parts) || self.split().waits() {
            return none;
        }
        if let Some(why) = self.parts_refusal(seed, &cx.view) {
            return none.note(why);
        }
        let split = self.split_mut();
        split.asked = Some((seed, parts));
        let ticket = split.draw.begin();
        let n = faraday_keys::seed_xor_random_len(parts);
        none.change(
            Draw {
                what: "seed xor",
                n,
            },
            ticket,
            |ticket, got| FlowMsg::Own(Own::PartsDrawn { ticket, got }),
        )
    }

    /// Costs a split of the words, read back, and a PBKDF2 and a derivation for each part. The
    /// randomness came: the parts are made and their set offered to the key. Nothing is shown
    /// until the session answers that it kept it.
    pub(crate) fn parts_drawn(
        &mut self,
        ticket: Ticket,
        got: Result<Bytes, NoRandomness>,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        if !self.split_mut().draw.take(ticket) {
            return none;
        }
        let Some((seed, n)) = self.split_mut().asked.take() else {
            return none;
        };
        if cx.view.mode.practice || self.wallet().is_none() {
            return none;
        }
        // The keys or the plan may have changed while the randomness was drawn.
        if let Some(why) = self.parts_refusal(seed, &cx.view) {
            return none.note(why);
        }
        let Ok(bytes) = got else {
            return none.note(Refusal::NoRandomness);
        };
        if bytes.expose().len() < faraday_keys::seed_xor_random_len(n) {
            return none.note(Refusal::NoRandomness);
        }
        let (Some(place), Some(key)) = (
            self.copy_place(Of::Words(seed), &cx.view),
            self.fingerprint_of(seed),
        ) else {
            return none.note(Refusal::NoWordsToSplit);
        };
        let keys = cx.view.session.keys();
        let Ok(lines) =
            keys.seed_xor_converted(cx.compute, place, n, bytes.expose(), Reveal::PaperForm)
        else {
            return none.note(Refusal::PartsEnglishOnly);
        };
        let parts: Option<Vec<[u8; 4]>> = lines
            .iter()
            .map(|l| {
                identity::fingerprint_of_words(cx.compute, l, "")
                    .ok()
                    .map(|fp| fp.0)
            })
            .collect();
        let Some(parts) = parts else {
            return none.note(Refusal::PartsEnglishOnly);
        };
        // The plan is asked with the very set made, before the key's record changes.
        let new = Xor {
            seed,
            parts: parts.clone(),
        };
        if self.answers().xor(seed).is_some_and(|x| *x != new) && !self.takes(new) {
            return none.note(Refusal::NoMoreOldParts);
        }
        let facts = XorFacts {
            parts: parts.clone(),
        };
        let has = keys.info(place).is_some_and(|k| k.xor.is_some());
        let made = if has {
            SetMade::XorAgain(facts)
        } else {
            SetMade::Xor(facts)
        };
        self.split_mut().offered = Parts::Here(Made {
            seed,
            parts: parts.clone(),
            lines,
        });
        none.change(
            RecordSet { key, made },
            (seed, parts),
            |(seed, parts), kept| FlowMsg::Own(Own::PartsMade { seed, parts, kept }),
        )
    }

    /// The session's answer to the set made of seed `seed`: recorded, the plan takes it, the set
    /// it had kept as an old one where its parts are placed, and the parts are shown. Refused,
    /// the parts are wiped and nothing changes. An answer for a set the plan can no longer take
    /// is dropped, and the person is told.
    pub(crate) fn parts_made(
        &mut self,
        seed: usize,
        parts: Vec<[u8; 4]>,
        kept: Result<(), RecordRefusal>,
        cx: &Ctx<'_>,
    ) -> FlowFx<BackUp> {
        let none = FlowFx::<BackUp>::none();
        let offered = std::mem::take(&mut self.split_mut().offered);
        let same = offered
            .here()
            .is_some_and(|m| m.seed == seed && m.parts == parts);
        if self.wallet().is_none() {
            // The backup ended while the parts were being made: nothing to join them to.
            return none;
        }
        if let Err(why) = kept {
            return none.note(match why {
                RecordRefusal::NotHeld => Refusal::KeyNotLoaded,
                _ => Refusal::SetNotRecorded,
            });
        }
        let new = Xor { seed, parts };
        let mut answers: Answers = self.answers().clone();
        // Make new parts: the old set's placed parts stay as kept old parts, and a note on a part
        // of the set replaced follows the part to its kept old place when the plan is saved.
        // Nothing of another seed changes: its key can record another set than the plan's by now, and
        // what was checked here is of the plan's.
        let old = answers.xor(seed).filter(|x| **x != new).cloned();
        if old.is_none() {
            answers.first_parts(self.shape(), new);
        } else if answers.make_new_parts(self.shape(), seed, new).is_none() {
            return none.note(Refusal::NoMoreOldParts);
        }
        // The session answers before the next event (A15), so nothing puts the parts away between
        // the offer and this. Were they gone, the plan would not take a set nobody saw.
        if !same {
            return none;
        }
        if let Some(old) = old {
            self.note_replaced(seed, old);
        }
        // The seed's checked parts were of the set before, and its old parts' answers too.
        self.marks_mut().parts.retain(|&(s, _)| s != seed);
        self.old_answered_mut()
            .retain(|o| !matches!(o, crate::Old::Part(s, _) if *s == seed));
        self.set_answers(answers, cx);
        let split = self.split_mut();
        split.skip = false;
        split.made = offered;
        none
    }

    /// **Put them away**: the parts go once each is checked, or at a second press.
    pub(crate) fn parts_away(&mut self) {
        let Some(made) = self.split().made.here() else {
            return;
        };
        let seed = made.seed;
        let checked = (0..made.parts.len()).all(|j| self.marks().parts.contains(&(seed, j)));
        if checked || self.split().skip {
            self.split_mut().put_away();
        } else {
            self.split_mut().skip = true;
        }
    }

    /// The fingerprint of part `j` of the plan's current set of seed `seed`. Never the key's own
    /// record: a key loaded from a vault sealed before Make new parts still records the old set,
    /// whose parts the plan keeps as old ones.
    pub(crate) fn part_wanted(&self, seed: usize, j: usize) -> Option<[u8; 4]> {
        self.answers().xor(seed)?.parts.get(j).copied()
    }

    /// **Check my copy of part `j`** of the open item's seed: the typed check opens for it, with
    /// nothing typed; nothing where one is open or the plan's set has no such part.
    pub(crate) fn part_check(&mut self, j: usize, view: &View<'_>) {
        let item = self
            .open_row()
            .and_then(|n| self.rows().get(n))
            .map(|r| r.item);
        let Some(Item::Copy(seed) | Item::Parts(seed)) = item else {
            return;
        };
        if self.copy().part().is_some() || self.part_wanted(seed, j).is_none() {
            return;
        }
        let count = self.copy_words(Of::Words(seed), view);
        self.copy_mut().open_check(Of::Part(seed, j), count, false);
    }

    /// Costs, with the parts put away, a PBKDF2 and an elliptic-curve multiplication. The words
    /// typed of part `j` are whole: compared with the part word by word while it is here, else by
    /// the fingerprint the plan keeps of it. A match marks and dates the part, and nothing typed
    /// is kept.
    pub(crate) fn part_typed(&mut self, seed: usize, j: usize, cx: &Ctx<'_>) {
        let Some(typed) = self.copy_mut().part_words() else {
            return;
        };
        let n = Text::num(j as u64 + 1);
        let set = self.answers().xor(seed);
        let here = set.and_then(|s| self.split().lines_of(seed, s));
        let differs = match here.and_then(|l| l.get(j)) {
            Some(line) => line
                .split_whitespace()
                .zip(typed.as_slice())
                .position(|(w, t)| Language::English.index_of(w) != Some(*t))
                .map(|k| {
                    let word = Text::num(k as u64 + 1);
                    let said = &[word.as_str(), n.as_str()];
                    (k + 1, Text::fill(EN.paper_section_word_differs, said))
                }),
            None => {
                let made = faraday_keys::words::from_indices(Language::English, typed.as_slice())
                    .ok()
                    .and_then(|m| identity::fingerprint_of_mnemonic(cx.compute, &m, "").ok())
                    .map(|fp| fp.0);
                let wanted = self.part_wanted(seed, j);
                (wanted.is_none() || made != wanted)
                    .then(|| (1, Text::fill(EN.backups_part_differs, &[n.as_str()])))
            }
        };
        match differs {
            Some((k, line)) => self.copy_mut().part_differs(k, line, cx),
            None => {
                self.copy_mut().part_done();
                self.copy_matched(Of::Part(seed, j), &cx.view);
            }
        }
    }
}
