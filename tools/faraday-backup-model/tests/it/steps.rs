//! The steps a person takes, each a press or a few that go together, with numbers that pick one of
//! what stands when the step comes: a step left out of a run leaves the others with a meaning.

/// One step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The next thing the backup asks for; the number picks the vault to save into.
    Next(u32),
    /// Load a seed's key again.
    Load(u32),
    /// Remove a seed's key and load it again, as the number says it comes.
    Again(u32),
    /// Remove the key in codex32 strings and load it from the other bundle of its papers, two of its
    /// strings or all, as the number says: that one is then the set the person means.
    Other(u32),
    /// Open an older copy of a vault and lock it by itself: its passphrase set again.
    Behind(u32),
    /// Load a key of a seed's words with another passphrase.
    LoadOther(u32),
    /// Remove a key.
    Remove(u32),
    /// Remove every key.
    RemoveAll,
    /// Unlock a vault whose newest file is at hand.
    Unlock(u32),
    /// Open an older copy of a vault.
    Older(u32),
    /// Lock one vault by itself: its passphrase set again.
    LockOne(u32),
    /// Another open vault is the one on show.
    Current(u32),
    /// Delete a record of an open vault.
    Delete(u32, u32),
    /// Move a record to the other open vault.
    Move(u32, u32),
    /// One of the ready plans.
    Ready(u32),
    /// Put a thing of the list in a zone.
    Place(u32, u32),
    /// Move a placed thing to a zone.
    Shift(u32, u32),
    /// Take a placed thing off.
    Off(u32),
    /// Put each thing of the list on the paper of the first place: what a person does who is told
    /// that something is kept nowhere.
    AllOnPaper,
    /// Keep a seed's passphrase in a vault and its words on paper alone.
    Apart(u32),
    /// Add a vault to the plan, with a stick at a place.
    AddVault(u32),
    /// Remove a vault from the plan.
    DropVault(u32),
    /// A vault keeps the plan, or no longer.
    Keeps(u32),
    /// Change the plan: back to the board.
    Change,
    /// Begin Back up, again.
    Begin,
    /// The person's Lock, of everything.
    Lock,
    /// A stick put in, whichever.
    StickIn(u32),
    /// The stick pulled.
    StickOut,
}

/// A generator of the same numbers for the same seed (SplitMix64).
#[derive(Clone)]
pub struct Draw(pub u64);

impl Draw {
    pub fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 32) as u32
    }

    pub fn below(&mut self, n: u32) -> u32 {
        self.next() % n.max(1)
    }

    /// A step on the plan's board.
    pub fn on_the_board(&mut self) -> Step {
        let (a, b) = (self.next() >> 8, self.next() >> 8);
        match self.below(11) {
            10 => Step::Apart(a),
            0..=3 => Step::Place(a, b),
            4..=6 => Step::Shift(a, b),
            7..=8 => Step::Off(a),
            _ => Step::AddVault(a),
        }
    }

    /// A step: more than half of them take the backup on, the rest are everything else a person
    /// does meanwhile.
    pub fn step(&mut self) -> Step {
        let (a, b) = (self.next() >> 8, self.next() >> 8);
        match self.below(100) {
            0..=48 => Step::Next(a),
            49..=51 if (a >> 16).is_multiple_of(4) => Step::Other(a),
            49..=51 => Step::Again(a),
            52..=54 => Step::Behind(a),
            55..=57 => Step::Load(a),
            58 => Step::LoadOther(a),
            59 => Step::Remove(a),
            60..=61 => Step::RemoveAll,
            62..=66 => Step::Unlock(a),
            67 => Step::Older(a),
            68..=70 => Step::LockOne(a),
            71..=72 => Step::Current(a),
            73..=74 => Step::Delete(a, b),
            75 => Step::Move(a, b),
            76..=77 => Step::Ready(a),
            78..=82 => Step::Place(a, b),
            83..=86 => Step::Shift(a, b),
            87..=88 => Step::Off(a),
            89..=90 => Step::AddVault(a),
            91 => Step::DropVault(a),
            92 => Step::Keeps(a),
            93..=94 => Step::Change,
            95 => Step::Begin,
            96 => Step::Lock,
            97..=98 => Step::StickIn(a),
            _ => Step::StickOut,
        }
    }
}
