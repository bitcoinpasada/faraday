use faraday_kernel::{AtLock, Holds};
use faraday_keys::vault::VaultId;
use faraday_text::Text;

/// What one row shows in place of its title: the code and its time left, or the badge saying why
/// there is none. Never `Clone`, never printed: the code is wiping text and lives only here.
#[expect(
    clippy::enum_variant_names,
    reason = "the variant that holds a code is named for it beside the badges"
)]
pub(crate) enum Code {
    /// The code at one period of the entry, grouped for reading.
    Code {
        grouped: Text,
        /// Seconds until it changes, kept up by the clock's second.
        left: u32,
        /// The period it lasts, in seconds.
        period: u64,
        /// Which period of the clock it was worked out for: `now / period`.
        counter: u64,
    },
    /// A counter-based entry: no code.
    Hotp,
    /// A secret this does not read (a Steam URI, a repeated parameter): no code.
    Unreadable,
    /// The clock is not known or was not checked: no code was worked out.
    NoClock,
    /// The code was taken off the screen (the idle warning, a sheet over the page); the next
    /// press works it out again.
    Hidden,
}

/// One entry with a TOTP secret in an open vault, as the list draws it.
pub(crate) struct Row {
    pub(crate) vault: VaultId,
    pub(crate) record: usize,
    /// The vault's name where more than one is open, else empty.
    pub(crate) vault_name: Text,
    pub(crate) title: Text,
    pub(crate) account: Text,
    pub(crate) code: Code,
}

/// The codes worked out for the screen, held for it to read: every entry with a TOTP secret
/// whatever the search query (which filters at drawing), made once for each period of each
/// entry and again after an edit. Dropped when the screen is left, hidden or locked.
#[derive(Default)]
pub(crate) struct Held {
    pub(crate) rows: Vec<Row>,
    /// Each vault the rows were made over, with the version of its records then.
    pub(crate) versions: Vec<(VaultId, u64)>,
    /// The codes were taken off the screen; nothing is worked out until a press.
    pub(crate) hidden: bool,
}

impl Held {
    /// Whether any row holds a code in clear.
    pub(crate) fn any(&self) -> bool {
        self.rows
            .iter()
            .any(|r| matches!(r.code, Code::Code { .. }))
    }

    /// Every code gone, each wiped as it drops; the rows stay to be drawn without one.
    pub(crate) fn hide_codes(&mut self) {
        for r in &mut self.rows {
            if matches!(r.code, Code::Code { .. }) {
                r.code = Code::Hidden;
            }
        }
        self.hidden = true;
    }

    /// Every row gone.
    pub(crate) fn clear(&mut self) {
        self.rows.clear();
        self.versions.clear();
        self.hidden = false;
    }
}

impl AtLock for Held {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.any(),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {
        self.hide_codes();
    }

    fn at_lock(&mut self) {
        self.clear();
    }
}

/// Where a person is on the screen. Nothing here is a secret.
pub struct Place {
    /// The vaults open, in the order they opened, with the name each shows.
    pub(crate) each: Vec<(VaultId, Text)>,
    /// The screen is up.
    pub(crate) up: bool,
    /// The search box's text, the text-field part's field, and whether typing goes to it. The
    /// titles searched are public: nothing typed is a secret.
    pub(crate) query: faraday_text_field::State,
    pub(crate) typing: bool,
    /// The device check cleared the Show: until then no code is made.
    pub(crate) cleared: bool,
    /// The gate the Show asked for, waiting for the device check.
    pub(crate) waiting: Option<faraday_kernel::Gate>,
    /// The gates asked for so far.
    pub(crate) gates: u32,
}

impl Default for Place {
    fn default() -> Place {
        Place {
            each: Vec::new(),
            up: false,
            query: faraday_text_field::State::new(faraday_text_field::Rules::public()),
            typing: false,
            cleared: false,
            waiting: None,
            gates: 0,
        }
    }
}

impl Place {
    /// The words typed in the search box.
    pub(crate) fn query_text(&self) -> &str {
        self.query.secret().as_str()
    }

    /// The search box emptied.
    pub(crate) fn forget_query(&mut self) {
        self.query = faraday_text_field::State::new(faraday_text_field::Rules::public());
    }
}

impl AtLock for Place {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds::NONE
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = Place::default();
    }
}

/// What the feature holds.
#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    pub(crate) place: Place,
    #[lock(shown)]
    pub(crate) held: Held,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            place: Place::default(),
            held: Held::default(),
        }
    }

    /// The codes screen is up: what the vault composite reads to draw it.
    pub fn is_up(&self) -> bool {
        self.place.up
    }

    /// The rows the search leaves, by place in the list: those whose public title holds the query
    /// (live, case-insensitive); every row for an empty query.
    pub(crate) fn visible(&self) -> Vec<usize> {
        let want = faraday_text::Text::lowercase(self.place.query_text());
        self.held
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                want.is_empty() || faraday_text::Text::lowercase(r.title.as_str()).contains(&*want)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// The gate the screen's Show waits on, for the device check to answer.
    pub fn asked(&self) -> Option<faraday_kernel::Gate> {
        self.place.waiting
    }

    /// A code is held in clear.
    pub fn holds_a_code(&self) -> bool {
        self.held.any()
    }
}
