//! Which of the strip's controls stay when the window is narrow, in the order Faraday Demo's host
//! gave them up (DESKTOP-HOST §3): the sticks fold into "Sticks · N" after the boot stick and as
//! many as fit, Size reads "Size" alone, the screen's aids read their short words ("Sample"), the
//! aids with no room go into More (the step's main press keeping its place), the sticks stand as
//! one pill, Samples joins More, and last the mode's name goes, the pill reads "Sticks" and More
//! reads the mode's name. What still does not fit scrolls sideways.

/// The widths the strip's controls take, each with the gap after it, in dp.
pub struct Widths<'a> {
    /// The mode's name with its gap; 0 for none.
    pub head: f32,
    /// Each stick pill, boot stick first.
    pub sticks: &'a [f32],
    /// The pill the sticks fold into, for the number of sticks it holds and whether it reads
    /// "Sticks" alone.
    pub fold: &'a dyn Fn(usize, bool) -> f32,
    /// What folds only into More: Samples.
    pub fixed: f32,
    /// The computer's die and the button of its choices, which keep their place; 0 for none.
    pub die: f32,
    /// Size with the size's name, and alone.
    pub size: f32,
    /// Size, with a shortened name.
    pub size_short: f32,
    /// Each of the screen's aids, with its words and with its short words, in their order; none
    /// where the screen offers none.
    pub aids: &'a [(f32, f32)],
    /// The aid that is the step's main press, by its place in `aids`: it keeps its place.
    pub main: Option<usize>,
    /// More, with its own word and reading the mode's name; none where there is no More, and
    /// then every aid keeps its place.
    pub more: Option<(f32, f32)>,
}

/// How the stick pills stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sticks {
    /// Every stick has its pill.
    All,
    /// This many sticks from the boot stick, then the fold pill holding the rest.
    Folded(usize),
    /// The fold pill alone, holding every stick.
    Alone,
    /// The fold pill alone, reading "Sticks".
    AloneShort,
}

/// What stays in the strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fit {
    /// The sticks the strip shows.
    pub sticks: Sticks,
    /// Size reads "Size" alone.
    pub size_short: bool,
    /// The mode's name stays; without it More reads the mode's name.
    pub head: bool,
    /// The aids read their short words.
    pub aids_short: bool,
    /// How many of the aids other than the main press keep their place, from the first; the rest
    /// are in More.
    pub aids_kept: usize,
    /// Samples is in More.
    pub samples_in_more: bool,
}

impl Fit {
    /// Whether the aid at `at` keeps its place in the strip, `main` being the main press's place.
    #[must_use]
    pub fn keeps(&self, at: usize, main: Option<usize>) -> bool {
        match main {
            Some(m) if m == at => true,
            Some(m) => at - usize::from(m < at) < self.aids_kept,
            None => at < self.aids_kept,
        }
    }
}

impl Widths<'_> {
    /// The aids other than the main press.
    fn others(&self) -> usize {
        let main = self.main.is_some_and(|m| m < self.aids.len());
        self.aids.len() - usize::from(main)
    }

    /// Whether More stands at `fit`: an aid, or Samples, is in it.
    #[must_use]
    pub fn folds(&self, fit: Fit) -> bool {
        self.more.is_some() && (fit.aids_kept < self.others() || fit.samples_in_more)
    }

    /// The aids' width at `fit`: those that keep their place, and More where it stands.
    #[must_use]
    pub fn section(&self, fit: Fit) -> f32 {
        let kept: f32 = self
            .aids
            .iter()
            .enumerate()
            .filter(|(at, _)| self.more.is_none() || fit.keeps(*at, self.main))
            .map(|(_, &(full, short))| if fit.aids_short { short } else { full })
            .sum();
        let more = match self.more {
            Some((own, _)) if fit.head && self.folds(fit) => own,
            Some((_, named)) if self.folds(fit) => named,
            _ => 0.0,
        };
        kept + more
    }

    /// The row's width for `fit`.
    #[must_use]
    pub fn of(&self, fit: Fit) -> f32 {
        let n = self.sticks.len();
        let sticks = match fit.sticks {
            Sticks::All => self.sticks.iter().sum::<f32>(),
            Sticks::Folded(k) => {
                self.sticks.iter().take(k).sum::<f32>() + (self.fold)(n.saturating_sub(k), false)
            }
            Sticks::Alone => (self.fold)(n, false),
            Sticks::AloneShort => (self.fold)(n, true),
        };
        let size = if fit.size_short {
            self.size_short
        } else {
            self.size
        };
        let fixed = if fit.samples_in_more { 0.0 } else { self.fixed };
        let head = if fit.head { self.head } else { 0.0 };
        sticks + fixed + size + head + self.die + self.section(fit)
    }
}

/// What stays in `room` dp: the first stage whose row fits, or the last where none does.
pub fn fit(w: &Widths<'_>, room: f32) -> Fit {
    let n = w.sticks.len();
    let aids = !w.aids.is_empty();
    let folding = aids && w.more.is_some();
    let mut now = Fit {
        sticks: Sticks::All,
        size_short: false,
        head: true,
        aids_short: false,
        aids_kept: w.others(),
        samples_in_more: false,
    };
    let fits = |f: Fit| w.of(f) <= room;
    if fits(now) || (n == 0 && !aids) {
        return now;
    }
    if n > 1 {
        // As many sticks as fit beside the fold pill, the boot stick at least.
        let kept = (1..n)
            .rev()
            .find(|k| {
                fits(Fit {
                    sticks: Sticks::Folded(*k),
                    ..now
                })
            })
            .unwrap_or(1);
        now.sticks = Sticks::Folded(kept);
        if fits(now) {
            return now;
        }
    }
    now.size_short = true;
    if fits(now) {
        return now;
    }
    if aids {
        now.aids_short = true;
        if fits(now) {
            return now;
        }
    }
    if folding {
        // As many aids as fit keep their place, from the first; the rest go into More.
        now.aids_kept = (0..now.aids_kept)
            .rev()
            .find(|k| {
                fits(Fit {
                    aids_kept: *k,
                    ..now
                })
            })
            .unwrap_or(0);
        if fits(now) {
            return now;
        }
    }
    if n > 0 {
        now.sticks = Sticks::Alone;
        if fits(now) {
            return now;
        }
    }
    if folding && w.fixed > 0.0 {
        now.samples_in_more = true;
        if fits(now) {
            return now;
        }
    }
    now.head = false;
    if n > 0 {
        now.sticks = Sticks::AloneShort;
    }
    now
}
