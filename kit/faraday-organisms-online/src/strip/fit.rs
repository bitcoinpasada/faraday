//! Which of the strip's controls stay when the window is narrow, in the order Faraday Demo's host
//! gave them up: the sticks fold into "Sticks · N" after the boot stick and as many as fit, Size
//! reads "Size" alone, the sticks stand as one pill, and last the mode's name goes and the pill
//! reads "Sticks". What still does not fit scrolls sideways.

/// The widths the strip's controls take, each with the gap after it, in dp.
pub struct Widths<'a> {
    /// The mode's name with its gap; 0 for none.
    pub head: f32,
    /// Each stick pill, boot stick first.
    pub sticks: &'a [f32],
    /// The pill the sticks fold into, for the number of sticks it holds and whether it reads
    /// "Sticks" alone.
    pub fold: &'a dyn Fn(usize, bool) -> f32,
    /// What never folds: Samples.
    pub fixed: f32,
    /// Size with the size's name, and alone.
    pub size: f32,
    /// Size, with a shortened name.
    pub size_short: f32,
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
    /// The mode's name stays.
    pub head: bool,
}

impl Widths<'_> {
    /// The row's width for `fit`.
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
        sticks + self.fixed + size + if fit.head { self.head } else { 0.0 }
    }
}

/// What stays in `room` dp: the first stage whose row fits, or the last where none does.
pub fn fit(w: &Widths<'_>, room: f32) -> Fit {
    let n = w.sticks.len();
    let mut now = Fit {
        sticks: Sticks::All,
        size_short: false,
        head: true,
    };
    let fits = |f: Fit| w.of(f) <= room;
    if fits(now) || n == 0 {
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
    now.sticks = Sticks::Alone;
    if fits(now) {
        return now;
    }
    now.head = false;
    now.sticks = Sticks::AloneShort;
    now
}
