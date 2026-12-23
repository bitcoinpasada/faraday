//! The options of a Krux code, as both its makers have them (`docs/KEF.md` §10): the Krux tool in
//! Tools and a seed's backup item. What they refuse, the size a code will have with them, and the
//! Rounds field (`main`'s `worker/kef_make.rs`).

use faraday_codec::kef::{Padding, spec_of};
use faraday_codec::qr::{Ecc, alphanumeric_capacity};
use faraday_kernel::{AtLock, Ctx, Holds, Public, View};
use faraday_keys::kef::{
    COUNT_MIN, COUNT_SETTING_MAX, DEFAULT_COUNT, DEFAULT_ID_LEN, DEFAULT_VERSION, ID_MAX,
    LONG_ID_LEN, WRITTEN_VERSIONS,
};
use faraday_organisms::content::Block;
use faraday_organisms::{
    ButtonModel, EmptyModel, FieldEdit, FieldModel, KeyFn, Offered, Pressed, PublicField, RowModel,
    Shown, Style, SwitchModel, Typing,
};
use faraday_port::event::Typed;
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_text_field::{Rules, State as TextField};

use crate::kef_code::{BY_HAND_MAX_SIDE, SHEET_SIDES};

/// What the code's id is (`main`'s `IdChoice`).
#[derive(Public, PartialEq, Eq)]
pub enum IdChoice {
    /// This many fresh random bytes: 8 by default, 16 one level down.
    Random(usize),
    /// A label typed by the person; public, printed on the code.
    Label(Text),
    /// The wallet's fingerprint, public, written as Krux writes it.
    Fingerprint([u8; 4]),
    /// The fingerprint of a seed's words alone, worked out when the code is made.
    WordsFingerprint,
}

impl IdChoice {
    /// How many fresh random bytes the id takes.
    #[must_use]
    pub fn random(&self) -> usize {
        match self {
            IdChoice::Random(n) => *n,
            IdChoice::Label(_) | IdChoice::Fingerprint(_) | IdChoice::WordsFingerprint => 0,
        }
    }
}

/// The options of one code, at the defaults of `docs/KEF.md` §10 (`main`'s `Options`).
#[derive(Public, PartialEq, Eq)]
pub struct Options {
    /// The version of the code.
    pub version: u8,
    /// Low error correction, offered for version 5.
    pub low: bool,
    /// The count asked for; a public id adds Krux's random change.
    pub count: u32,
    /// How the id is chosen.
    pub id: IdChoice,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            version: DEFAULT_VERSION,
            low: false,
            count: DEFAULT_COUNT,
            id: IdChoice::Random(DEFAULT_ID_LEN),
        }
    }
}

/// What is wrong in the options (`main`'s `Options::problem`).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Problem {
    /// The count is wrong.
    Count,
    /// The id is wrong.
    Id,
    /// The version is wrong.
    Version,
}

/// Whether Make takes `count` rounds: the range Krux's own setting has (`docs/KEF.md` §10).
pub fn count_taken(count: u32) -> bool {
    (COUNT_MIN..=COUNT_SETTING_MAX).contains(&count)
}

impl Options {
    /// What a count, id or version wrong in these options is, if any
    /// (`worker/kef_make.rs:74-87`): the count first, then the id, then the version.
    pub fn problem(&self) -> Option<Problem> {
        if !count_taken(self.count) {
            return Some(Problem::Count);
        }
        let bad_id = match &self.id {
            IdChoice::Random(n) => *n != DEFAULT_ID_LEN && *n != LONG_ID_LEN,
            IdChoice::Label(l) => l.is_empty() || l.len() > ID_MAX,
            IdChoice::Fingerprint(_) | IdChoice::WordsFingerprint => false,
        };
        if bad_id {
            return Some(Problem::Id);
        }
        if !WRITTEN_VERSIONS.contains(&self.version) {
            return Some(Problem::Version);
        }
        None
    }

    /// Low error correction is for version 5 only (`worker/kef_make.rs:92`).
    pub fn low_offered(&self) -> bool {
        self.version == 5
    }
}

/// The side, in modules, of the code `plaintext_len` bytes make with `options`
/// (`worker/kef_make.rs:111-142`): the smallest version that holds the envelope as base43
/// text. `None` for a version Faraday does not write and for contents too large for one code.
pub fn side(options: &Options, plaintext_len: usize) -> Option<usize> {
    if !WRITTEN_VERSIONS.contains(&options.version) {
        return None;
    }
    let spec = spec_of(options.version)?;
    let id_len = match &options.id {
        IdChoice::Random(n) => *n,
        IdChoice::Label(l) => l.len(),
        IdChoice::Fingerprint(_) | IdChoice::WordsFingerprint => 8,
    };
    let hidden = usize::from(spec.auth.unsigned_abs()) * usize::from(spec.auth < 0);
    let exposed = usize::from(spec.auth.max(0).unsigned_abs());
    let body = plaintext_len + hidden;
    let body = match spec.padding {
        Padding::Nul => body.next_multiple_of(16),
        Padding::Pkcs7 => (body / 16 + 1) * 16,
        Padding::None => body,
    };
    let n = 5 + id_len + spec.iv_len() + body + exposed;
    // The envelope's first byte is the id's length, so the number is below
    // (id length + 1) * 256^(n - 1).
    let bits = ((id_len + 1) as f64).log2() + (8 * (n - 1)) as f64;
    let chars = (bits * std::f64::consts::LN_2 / 43f64.ln()).floor() as usize + 1;
    let ecc = if options.low && options.low_offered() {
        Ecc::Low
    } else {
        Ecc::Medium
    };
    (1..=25u8)
        .find(|&v| alphanumeric_capacity(v, ecc) >= chars)
        .map(|v| 17 + 4 * usize::from(v))
}

/// For each sheet side the contents of `plaintext_len` bytes can take, the preferred options
/// giving exactly that side (`worker/kef_make.rs:155-194`): `base` itself where it already
/// gives the side, else the first candidate that does, version 20 first, then 5. A lookup
/// through [`side`], no seal.
pub fn sizes(base: &Options, plaintext_len: usize) -> Vec<(usize, Options)> {
    let ids: Vec<IdChoice> = match &base.id {
        IdChoice::Random(_) => vec![
            IdChoice::Random(DEFAULT_ID_LEN),
            IdChoice::Random(LONG_ID_LEN),
        ],
        IdChoice::Label(l) => vec![IdChoice::Label(l.clone())],
        IdChoice::Fingerprint(f) => vec![IdChoice::Fingerprint(*f)],
        IdChoice::WordsFingerprint => vec![IdChoice::WordsFingerprint],
    };
    let mut candidates = Vec::new();
    for version in WRITTEN_VERSIONS {
        for low in [false, true] {
            if low && version != 5 {
                continue;
            }
            for id in &ids {
                candidates.push(Options {
                    version,
                    low,
                    count: base.count,
                    id: clone_id(id),
                });
            }
        }
    }
    SHEET_SIDES
        .iter()
        .filter_map(|&want| {
            let pick = if side(base, plaintext_len) == Some(want) {
                Some(clone_options(base))
            } else {
                candidates
                    .iter()
                    .find(|o| side(o, plaintext_len) == Some(want))
                    .map(clone_options)
            };
            pick.map(|o| (want, o))
        })
        .collect()
}

fn clone_id(id: &IdChoice) -> IdChoice {
    match id {
        IdChoice::Random(n) => IdChoice::Random(*n),
        IdChoice::Label(l) => IdChoice::Label(l.clone()),
        IdChoice::Fingerprint(f) => IdChoice::Fingerprint(*f),
        IdChoice::WordsFingerprint => IdChoice::WordsFingerprint,
    }
}

/// A copy of `o`.
pub fn clone_options(o: &Options) -> Options {
    Options {
        version: o.version,
        low: o.low,
        count: o.count,
        id: clone_id(&o.id),
    }
}

/// The most characters the rounds field takes: 500,000 is six, and a seventh is never valid.
const ROUNDS_CHARS: usize = 7;

/// The rounds as the field shows them, the one count Make seals with. The count is public
/// digits, never a typed secret: it holds nothing typed, so the process stays clean and a stick
/// that arrives is offered its visit, and a lock puts back the default count.
pub struct Rounds(TextField);

impl Default for Rounds {
    fn default() -> Rounds {
        Rounds::new()
    }
}

impl Rounds {
    /// The field showing the default count, 100000.
    #[must_use]
    pub fn new() -> Rounds {
        Rounds(TextField::filled(
            Rules::public().digits().capped(ROUNDS_CHARS),
            &DEFAULT_COUNT.to_string(),
        ))
    }

    /// The field, for drawing.
    #[must_use]
    pub fn field(&self) -> &TextField {
        &self.0
    }

    /// The field takes a message.
    pub fn update(&mut self, msg: faraday_text_field::Msg, cx: &Ctx<'_>) {
        let _ = faraday_text_field::update(&mut self.0, msg, cx);
    }

    /// The count the field says: whole digits only, else 0, which the count's refusal names.
    #[must_use]
    pub fn count(&self) -> u32 {
        let t = self.0.secret().as_str();
        if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) {
            t.parse().unwrap_or(0)
        } else {
            0
        }
    }
}

/// The field part marks its own text typed; the count is not secret, so `holds` says session
/// while the count is not the default (a lock loses it) and never typed, and the lock wipes the part
/// and puts back the default count. No field mark can say this of a part that marks itself typed.
impl AtLock for Rounds {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            session: self.count() != DEFAULT_COUNT,
            ..Holds::NONE
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.0.at_lock();
        *self = Rounds::new();
    }
}

/// The option a typed field of the options is for.
#[derive(Debug, Public, Copy, PartialEq, Eq)]
pub enum OptionField {
    /// The rounds.
    Rounds,
    /// The label that is the code's id.
    Label,
}

/// A press on the options.
#[derive(Debug, Public, PartialEq)]
pub enum OptionPress {
    /// A version, 20 or 5.
    Version(u8),
    /// Low error correction.
    Low,
    /// A sheet side, in modules.
    Size(u8),
    /// The id: this many random bytes.
    Random(u8),
    /// The id: the fingerprint of the key's words.
    Fingerprint,
    /// The id: a label the person types.
    Label,
    /// A press on a typed field's box or caret.
    Field(OptionField, faraday_text_field::Press),
}

/// How the options' presses become the screen's.
pub struct OptionWires<A> {
    /// A press.
    pub press: fn(OptionPress) -> A,
    /// A key typed in the Rounds field.
    pub rounds: fn(Typed) -> A,
    /// A key typed in the Label field.
    pub label: fn(Typed) -> A,
}

/// The options of a code made from a loaded key's words, as its form holds them.
#[derive(AtLock)]
pub struct OptionsForm {
    /// The version, low error correction and id chosen; the count is the Rounds field's.
    #[lock(public)]
    chosen: Options,
    /// The rounds.
    #[lock(session)]
    rounds: Rounds,
    /// The label, as typed: public once the code is made, printed on it.
    #[lock(typed)]
    label: TextField,
    /// The field typing goes to.
    #[lock(public)]
    typing: Option<OptionField>,
}

impl Default for OptionsForm {
    fn default() -> OptionsForm {
        OptionsForm {
            chosen: Options {
                id: IdChoice::WordsFingerprint,
                ..Options::default()
            },
            rounds: Rounds::new(),
            label: TextField::new(Rules::public().capped(ID_MAX)),
            typing: None,
        }
    }
}

impl OptionsForm {
    /// The options as Make seals them: the count and the label are what their fields hold now, so a
    /// label wiped from its field is no code's id.
    #[must_use]
    pub fn options(&self) -> Options {
        let id = match &self.chosen.id {
            IdChoice::Label(_) => IdChoice::Label(Text::of(self.label.secret().as_str())),
            id => clone_id(id),
        };
        Options {
            count: self.rounds.count(),
            id,
            ..clone_options(&self.chosen)
        }
    }

    /// What the options come to, on one line: "Version 20 · 100,000 rounds · fingerprint id ·
    /// 33 × 33" (`main`'s `summary`).
    #[must_use]
    pub fn summary(&self, plain: usize, s: &'static Strings) -> Text {
        let o = self.options();
        let id = match &o.id {
            IdChoice::Random(n) if *n == LONG_ID_LEN => s.kef_id_random16_fact,
            IdChoice::Random(_) => s.kef_id_random8_fact,
            IdChoice::Label(_) => s.kef_id_label_fact,
            IdChoice::Fingerprint(_) | IdChoice::WordsFingerprint => s.kef_id_fingerprint_fact,
        };
        let line = Text::fill(
            s.kef_form_summary,
            &[
                &Text::num(u64::from(o.version)),
                &Text::num(u64::from(o.count)),
                id,
            ],
        );
        match side(&o, plain) {
            Some(n) => {
                let n = Text::num(n as u64);
                Text::fill(s.kef_form_summary_side, &[&line, &n, &n])
            }
            None => line,
        }
    }

    /// A press on the options of a code whose contents are `plain` bytes.
    pub fn press(&mut self, p: OptionPress, plain: usize, cx: &Ctx<'_>) {
        match p {
            OptionPress::Version(v) => {
                if WRITTEN_VERSIONS.contains(&v) {
                    self.chosen.version = v;
                    self.chosen.low &= self.chosen.low_offered();
                }
            }
            OptionPress::Low => {
                if self.chosen.low_offered() {
                    self.chosen.low = !self.chosen.low;
                }
            }
            OptionPress::Size(want) => {
                let found = sizes(&self.options(), plain)
                    .into_iter()
                    .find(|(s, _)| *s == usize::from(want));
                if let Some((_, options)) = found {
                    self.chosen = options;
                }
            }
            OptionPress::Random(n) => {
                if matches!(usize::from(n), DEFAULT_ID_LEN | LONG_ID_LEN) {
                    self.chosen.id = IdChoice::Random(usize::from(n));
                }
            }
            OptionPress::Fingerprint => self.chosen.id = IdChoice::WordsFingerprint,
            OptionPress::Label => {
                self.field(OptionField::Label, faraday_text_field::Msg::Focus, cx);
            }
            OptionPress::Field(f, p) => self.field(f, faraday_text_field::Msg::Press(p), cx),
        }
    }

    /// A message to a typed field, which has the typing from then on.
    pub fn field(&mut self, f: OptionField, msg: faraday_text_field::Msg, cx: &Ctx<'_>) {
        self.typing = Some(f);
        match f {
            OptionField::Rounds => self.rounds.update(msg, cx),
            OptionField::Label => {
                let _ = faraday_text_field::update(&mut self.label, msg, cx);
                self.chosen.id = IdChoice::Label(Text::of(self.label.secret().as_str()));
            }
        }
    }

    fn typed<'s, A: Pressed>(
        &'s self,
        f: OptionField,
        label: &'static str,
        wires: &OptionWires<A>,
        view: &View<'_>,
    ) -> Block<'s, A> {
        let (field, typing, keys) = match f {
            OptionField::Rounds => (self.rounds.field(), PublicField::Number, wires.rounds),
            OptionField::Label => (&self.label, PublicField::Label, wires.label),
        };
        let read = field.read(view.clock.now_ms);
        let edit = read.window_edit();
        let press = wires.press;
        Block::Field(FieldModel {
            keys: KeyFn::new(Typing::Public(typing), keys).placed(move |p| {
                press(OptionPress::Field(
                    f,
                    faraday_text_field::Press::placed(p.to, p.double, p.drag),
                ))
            }),
            label: Some(Shown::plain(label)),
            text: Shown::made(Text::of(read.window())),
            focused: self.typing == Some(f),
            error: None,
            offered: Offered::Yes(press(OptionPress::Field(
                f,
                faraday_text_field::Press::Field,
            ))),
            edit: Some(FieldEdit {
                first: read.first(),
                caret: edit.caret,
                anchor: edit.anchor,
            }),
        })
    }

    /// The options as a sheet draws them, for contents of `plain` bytes: the sizes a blank
    /// template takes, the version, the rounds and the id (`main`'s Options sheet).
    #[must_use]
    pub fn blocks<'s, A: Pressed>(
        &'s self,
        plain: usize,
        wires: &OptionWires<A>,
        view: &View<'_>,
        s: &'static Strings,
    ) -> Vec<Block<'s, A>> {
        let o = &self.options();
        let press = wires.press;
        let now = side(o, plain);
        let choice = |label: &'static str, p: OptionPress, on: bool| ButtonModel {
            chosen: on,
            ..ButtonModel::new(Shown::plain(label), Style::Tonal, Offered::Yes(press(p)))
        };
        let sides = |n: usize| {
            let n = Text::num(n as u64);
            Text::fill(s.kef_opt_side, &[&n, &n])
        };
        let rows = sizes(o, plain).into_iter().filter_map(|(n, _)| {
            let t = Text::num(n as u64);
            Some(RowModel {
                headline: Shown::made(sides(n)),
                supporting: Shown::made(Text::fill(s.kef_by_hand_sheet, &[&t, &t])),
                trailing: None,
                offered: Offered::Yes(press(OptionPress::Size(u8::try_from(n).ok()?))),
                chosen: now == Some(n),
                whole: false,
                chevron: false,
            })
        });
        let mut blocks = vec![
            Block::Heading(Shown::plain(s.kef_opt_size)),
            Block::List {
                rows: rows.collect(),
                empty: EmptyModel {
                    line: Shown::made(Text::fill(s.krux_no_sheet, &[&sides(BY_HAND_MAX_SIDE)])),
                    ways: Vec::new(),
                },
            },
            Block::Heading(Shown::plain(s.kef_opt_version)),
            Block::Buttons(vec![
                choice(s.kef_mode_gcm, OptionPress::Version(20), o.version == 20),
                choice(s.kef_mode_ecb, OptionPress::Version(5), o.version == 5),
            ]),
        ];
        if o.low_offered() {
            blocks.push(Block::Switch(SwitchModel {
                on: o.low,
                offered: Offered::Yes(press(OptionPress::Low)),
                label: Shown::plain(s.kef_opt_low),
            }));
        }
        blocks.push(self.typed(OptionField::Rounds, s.kef_opt_rounds, wires, view));
        blocks.push(Block::Heading(Shown::plain(s.kef_opt_id)));
        let labelled = matches!(o.id, IdChoice::Label(_));
        blocks.push(Block::Buttons(vec![
            choice(
                s.kef_opt_id_random8,
                OptionPress::Random(8),
                o.id == IdChoice::Random(DEFAULT_ID_LEN),
            ),
            choice(
                s.kef_opt_id_random16,
                OptionPress::Random(16),
                o.id == IdChoice::Random(LONG_ID_LEN),
            ),
            choice(
                s.kef_opt_id_fingerprint,
                OptionPress::Fingerprint,
                o.id == IdChoice::WordsFingerprint,
            ),
            choice(s.kef_opt_id_label, OptionPress::Label, labelled),
        ]));
        if labelled {
            blocks.push(self.typed(OptionField::Label, s.kef_opt_label, wires, view));
        }
        blocks
    }
}
