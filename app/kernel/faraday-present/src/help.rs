//! The helpers every `present` shares (04 §2).

use faraday_kernel::medium::Words;
use faraday_kernel::{Feature, JobKind, Line, Refused, Running, Show, StepFlow, View};
use faraday_organisms::content::Block;
use faraday_organisms::ways_in::{WayModel, WaysInModel};
use faraday_organisms::{
    BusyModel, ButtonModel, HoldModel, HoldTone, Look, Offered, PassModel, PassView, Pressed,
    Shown, Style,
};
use faraday_pass_field::Press as PassPress;
use faraday_port::values::{Anchor, Medium};
use faraday_strings::Strings;
use faraday_text::Text;

/// A control's press or why not, from the one gate (A10, V11): the kernel's own refusals
/// (Practice, busy) first, then the feature's.
pub fn offer<P: Pressed, F: Feature>(
    state: &F::State,
    msg: &F::Msg,
    press: P,
    view: &View<'_>,
) -> Offered<P> {
    if let Some(withheld) = faraday_kernel::withheld::<F>(state, msg, view) {
        return Offered::Refused(press, refused(&withheld));
    }
    match F::refuses(state, msg, view) {
        None => Offered::Yes(press),
        Some(refusal) => Offered::Refused(press, refused(&refusal)),
    }
}

/// One of a flow's own presses or why not, for the flow's `present`, which draws them: the
/// kernel's own refusals (Practice, busy while a step runs) first, then the flow's `refuses`.
pub fn own_offer<P: Pressed, F: StepFlow>(
    flow: &F,
    own: &F::Own,
    press: P,
    view: &View<'_>,
) -> Offered<P> {
    if let Some(withheld) = faraday_kernel::withheld_own(flow, own, view) {
        return Offered::Refused(press, refused(&withheld));
    }
    match flow.refuses(own, view) {
        None => Offered::Yes(press),
        Some(refusal) => Offered::Refused(press, refused(&refusal)),
    }
}

/// A button the one gate decides: `ButtonModel::new` with `offer`'s answer for `press` (A10, V11).
/// The one way a screen makes a button that sends one of its own presses.
pub fn button<'s, P: Pressed, F: Feature>(
    label: Shown<'s>,
    style: Style,
    (state, msg, press): (&F::State, &F::Msg, P),
    view: &View<'_>,
) -> ButtonModel<'s, P> {
    ButtonModel::new(label, style, offer::<P, F>(state, msg, press, view))
}

/// Memory in MiB as a person reads it: MiB below a GiB, whole or tenths of a GiB above.
pub fn mib(mib: u32, s: &Strings) -> Text {
    if mib >= 1024 && mib.is_multiple_of(1024) {
        Text::fill(s.vaults_gib, &[&Text::num(u64::from(mib / 1024))])
    } else if mib >= 1024 {
        let tenths = (u64::from(mib) * 10 + 512) / 1024;
        Text::fill(
            s.vaults_gib,
            &[&Text::of(&format!("{}.{}", tenths / 10, tenths % 10))],
        )
    } else {
        Text::fill(s.vaults_mib, &[&Text::num(u64::from(mib))])
    }
}

/// What a write refused for want of memory says: what it needs and, once this computer has said,
/// what it has free (`main`'s `short_text`). Every refusal short of memory is worded here.
pub fn memory_short(s: &Strings, need: u32, free: Option<u32>) -> Text {
    match free {
        Some(free) => Text::fill(
            s.vaults_needs_this_computer,
            &[&mib(need, s), &mib(free, s)],
        ),
        None => Text::fill(s.vault_error_memory, &[&Text::num(u64::from(need))]),
    }
}

/// The blocks that ask **Save without encryption?** (F129) before a secret file goes to the stick
/// or card: what goes where, how safe that is, and the hold `offered` carries. Every sender of a
/// secret file asks through this one; a page declares the files' `names` and the hold's `id`.
pub fn plain_hold<'s, P: Pressed>(
    s: &'static Strings,
    medium: Medium,
    names: &Text,
    id: Anchor,
    offered: Offered<P>,
) -> Vec<Block<'s, P>> {
    let noun = Words::of(s, medium).noun();
    vec![
        Block::Headline(Shown::plain(s.plain_title)),
        Block::Heading(Shown::made(Text::fill(
            s.plain_goes_on,
            &[names.as_str(), noun, noun],
        ))),
        Block::Heading(Shown::made(Text::fill(s.plain_as_safe, &[noun]))),
        Block::Heading(Shown::made(Text::fill(
            s.plain_stick_exposed,
            &[noun, noun],
        ))),
        Block::Hold(HoldModel {
            label: Shown::plain(s.plain_hold),
            tone: HoldTone::Warning,
            id,
            offered,
        }),
    ]
}

/// A worded line as the kit's text.
pub fn line<'s>(l: &'s Line) -> Shown<'s> {
    match l {
        Line::Fixed(text) => Shown::plain(*text),
        Line::Filled(text) => Shown::plain(text),
    }
}

/// The busy line of a feature's job kind, none when no such job runs or it is quiet.
///
/// The line is the job kind's own working line (`main`'s); a kind with none shows no line. The
/// bar fills by the share done where the job counts, else it moves; the moving phase needs the
/// frame clock, which `Show` does not carry, so it is left to the template. Called only by the
/// step-flow fill and [`foot`] (04 V27).
#[allow(
    clippy::disallowed_methods,
    reason = "V27: the presentation kernel makes every job's busy line"
)]
pub fn busy<'s>(running: &[Running], kind: JobKind, show: &Show<'s>) -> Option<BusyModel<'s>> {
    let job = running.iter().find(|job| job.kind == kind)?;
    let s = show.strings();
    let line = match kind.0 {
        "session.sign" => s.working_signing,
        "session.compare" => s.working_seed_compare,
        "session.kef_open" => s.kef_working,
        "session.kef_seal" => s.kef_making,
        "vault-unlock.stretch" => s.working_vault_open,
        "vault-make" => s.working_vault_make,
        "strip.load" => s.working_samples,
        "ots_check.hash" | "session.held_hash" => s.working_hashing,
        _ => return None,
    };
    let done = (job.of > 0).then(|| (job.done.min(job.of) as f32) / (job.of as f32));
    Some(BusyModel::new(Shown::plain(line), done))
}

/// The job kinds whose busy line is the product frame's: no step flow starts them, so no fill
/// draws their line (04 §12.6.3). Opening a vault (`vault-unlock.stretch`) is not one: its owner
/// says so in the page's own heading.
const FRAME_KINDS: &[&str] = &["vault-make", "strip.load"];

/// The product frame's busy line, along the window's foot: the first running job no step flow
/// starts, none while none runs (04 §12.6.3, V27). Called only by the product frames.
#[allow(
    clippy::disallowed_methods,
    reason = "V27: the frame's line is the presentation kernel's busy"
)]
pub fn foot<'s>(running: &[Running], show: &Show<'s>) -> Option<BusyModel<'s>> {
    running
        .iter()
        .filter(|job| FRAME_KINDS.contains(&job.kind.0))
        .find_map(|job| busy(running, job.kind, show))
}

/// The passphrase part's read view mapped to the kit's model; the text only while the eye is
/// open, through `Shown::secret`. A field that takes no typing offers neither its box nor its
/// eye, and while a stick is attached it says so in place of its content.
pub fn pass_model<'s, A: Pressed>(
    v: faraday_pass_field::Read<'s>,
    to: fn(PassPress) -> A,
) -> PassModel<'s, A> {
    pass_model_keyed(
        v,
        to,
        faraday_organisms::KeyFn::root(faraday_organisms::Typing::Private),
    )
}

/// [`pass_model`] with the route a key typed in the field takes (04 §12.6.7): the page declares
/// it, the runtime sends the keys through it and the on-screen keyboard is filled from it. Either
/// way a press, a double press or a drag on the field places its caret, which the part keeps.
pub fn pass_model_keyed<'s, A: Pressed>(
    v: faraday_pass_field::Read<'s>,
    to: fn(PassPress) -> A,
    keys: faraday_organisms::KeyFn<A>,
) -> PassModel<'s, A> {
    let typing = v.typing();
    let which = v.which();
    let e = v.edit();
    let view = match v.revealed() {
        Some(text) => PassView::revealed(text),
        None => PassView::dots(v.count()),
    };
    let offer = |press: PassPress| {
        if typing {
            Offered::Yes(to(press))
        } else {
            Offered::No
        }
    };
    let tip = if v.shown() {
        faraday_strings::EN.vault_hide_passphrases
    } else {
        faraday_strings::EN.vault_show_passphrases
    };
    PassModel {
        view,
        focused: v.focused(),
        marked: v.marked(),
        hint: None,
        none: None,
        off_line: v
            .stick_in()
            .then(|| Shown::plain(faraday_strings::EN.vault_pass_stick_in)),
        keys_line: v
            .keys_read_as_us()
            .then(|| Shown::plain(faraday_strings::EN.keys_read_as_us)),
        caution: v
            .online()
            .then(|| Shown::plain(faraday_strings::EN.never_real_seed)),
        eye_tip: Shown::plain(tip),
        press: offer(PassPress::Box(which)),
        eye: offer(PassPress::Eye),
        // A press, a double press or a drag on the field places its caret (04 §12.6.7).
        keys: keys.placed(move |p| to(PassPress::placed(which, p.to, p.double, p.drag))),
        edit: faraday_organisms::FieldEdit {
            first: 0,
            caret: e.caret,
            anchor: e.anchor,
        },
    }
}

/// The caution against a real seed under a field a key's words, shares or entropy are typed in
/// that is neither the passphrase field nor the word grid, which carry it themselves: where the
/// product is `online` (`main`'s `never_below`), in the warning tone. None on the device.
pub fn never_real_seed<'s, A>(online: bool) -> Option<faraday_organisms::content::Block<'s, A>> {
    online.then(|| {
        faraday_organisms::content::Block::Caution(faraday_organisms::CautionModel {
            text: Shown::plain(faraday_strings::EN.never_real_seed),
            size: faraday_organisms::CautionSize::Body,
        })
    })
}

/// A secret typed in a form's field, as the kit's field: the text only while the eye is open,
/// through `Shown::secret`, else one dot for each character; the caret and the selection where
/// the part keeps them, which its keys move (04 §12.6.7). The page declares the label, whether
/// the typing goes to it, its focusing press and its key route; the field itself is built here.
pub fn pass_field_model<'s, A: Pressed>(
    v: faraday_pass_field::Read<'s>,
    label: Shown<'s>,
    focused: bool,
    offered: Offered<A>,
    keys: faraday_organisms::KeyFn<A>,
) -> faraday_organisms::FieldModel<'s, A> {
    let e = v.edit();
    let text = match v.revealed() {
        Some(t) => Shown::secret(t),
        None => Shown::made(Text::of(&"\u{2022}".repeat(v.count()))),
    };
    faraday_organisms::FieldModel {
        keys,
        edit: Some(faraday_organisms::FieldEdit {
            first: 0,
            caret: e.caret,
            anchor: e.anchor,
        }),
        label: Some(label),
        text,
        focused,
        error: None,
        offered,
    }
}

/// A small number typed on a page (how many dice a click rolls), which is no secret: its digits,
/// and `key` the press a key typed in it makes. It has no caret to place: a key adds a digit at
/// its end or takes the last.
pub fn number_field_model<'s, A: Pressed>(
    digits: &str,
    label: Shown<'s>,
    focused: bool,
    offered: Offered<A>,
    key: fn(faraday_port::event::Typed) -> A,
) -> faraday_organisms::FieldModel<'s, A> {
    faraday_organisms::FieldModel {
        keys: faraday_organisms::KeyFn::new(
            faraday_organisms::Typing::Public(faraday_organisms::PublicField::Number),
            key,
        ),
        edit: None,
        label: Some(label),
        text: Shown::made(Text::of(digits)), // public text: a count
        focused,
        error: None,
        offered,
    }
}

/// A plain typed field (a name, a code, a note) as the kit's field, from the text-field part's
/// read view: the characters in view (borrowed from the part, never copied into a `Text`), the
/// caret and the selection the part keeps, and the page's key route with a press, a double press
/// or a drag on the field placing the caret through `to` (04 §12.6.7). The page declares the
/// label, whether the typing goes to it, its focusing press and its key route; the field itself is
/// built here, so no page fills it wrong. A field with an error line sets `error` on the result.
pub fn text_field_model<'s, A: Pressed>(
    v: &faraday_text_field::Read<'s>,
    label: Option<Shown<'s>>,
    focused: bool,
    offered: Offered<A>,
    to: impl Fn(faraday_text_field::Press) -> A + Send + Sync + 'static,
    keys: faraday_organisms::KeyFn<A>,
) -> faraday_organisms::FieldModel<'s, A> {
    let e = v.window_edit();
    faraday_organisms::FieldModel {
        keys: keys.placed(move |p| to(faraday_text_field::Press::placed(p.to, p.double, p.drag))),
        edit: Some(faraday_organisms::FieldEdit {
            first: v.first(),
            caret: e.caret,
            anchor: e.anchor,
        }),
        label,
        text: Shown::secret(v.window()),
        focused,
        error: None,
        offered,
    }
}

/// What [`ways_model`] draws: one opener's ways, and how they are pressed and shown.
pub struct Ways<A> {
    /// The opener.
    pub opening: faraday_ways_in::Opening,
    /// A press of the part as the screen's own press.
    pub to: fn(faraday_ways_in::Press) -> A,
    /// The ways whose screen is built, so no way is drawn that cannot be finished.
    pub drawn: fn(faraday_ways_in::Way) -> bool,
    /// The form being typed, drawn chosen.
    pub chosen: Option<faraday_forms::Form>,
    /// Other forms is open.
    pub open: bool,
    /// How a way that is not chosen looks.
    pub look: Look,
}

impl<A> Ways<A> {
    /// The ways of a screen that holds the ways-in part: the form it is typing drawn chosen and
    /// Other forms open as the part has it, the rest tonal.
    pub fn of(
        v: &faraday_ways_in::Read<'_>,
        opening: faraday_ways_in::Opening,
        to: fn(faraday_ways_in::Press) -> A,
        drawn: fn(faraday_ways_in::Way) -> bool,
    ) -> Self {
        Ways {
            opening,
            to,
            drawn,
            chosen: Some(v.form()),
            open: v.other_forms(),
            look: Look::Tonal,
        }
    }
}

/// The words of a scan on each opener, as `main` worded them.
fn scan_label(opening: faraday_ways_in::Opening) -> &'static str {
    use faraday_ways_in::Opening;
    let s = &faraday_strings::EN;
    match opening {
        Opening::AddAKey | Opening::CheckBackup => s.entry_scan_a_seedqr,
        Opening::SeedMakesWallet | Opening::SeedAgainst => s.seed_check_scan,
        Opening::CheckSigner => s.keygen_scan_a_seedqr,
        Opening::SpendSign => s.step_scan_a_seedqr,
        Opening::SpendSigners => s.step_scan_a_key,
        Opening::RestoreSlot => s.restore_open_slot_scan,
        Opening::MultisigSetup => s.mscheck_scan,
        // Convert's From has no scan of its own: a key is scanned in Add a key.
        Opening::ConvertFrom => s.entry_scan_a_seedqr,
    }
}

/// An opener's ways mapped to the kit's model (`docs/KEY-FORMS.md` §4.1): the ways the opener
/// shows first, then Other forms, with its chevron or, opened, its rows; the form being typed
/// drawn chosen. Only the ways `drawn` keeps are drawn, and Other forms not at all when it would
/// hold none. A holder is a way its own screen draws.
pub fn ways_model<'s, A: Pressed>(w: &Ways<A>) -> WaysInModel<'s, A> {
    use faraday_ways_in::{Press, Way};
    let way = |x: &Way| -> Option<WayModel<'s, A>> {
        if !(w.drawn)(*x) {
            return None;
        }
        let (label, press) = match *x {
            Way::Scan => (scan_label(w.opening), Press::Scan),
            Way::SeedQr => (faraday_strings::EN.check_menu_seedqr, Press::SeedQr),
            // Add a key names its forms; every other opener types the words (`main`'s words).
            Way::Form(faraday_forms::Form::Words)
                if w.opening != faraday_ways_in::Opening::AddAKey =>
            {
                (
                    faraday_strings::EN.entry_type_the_words,
                    Press::Form(faraday_forms::Form::Words.code()),
                )
            }
            Way::Form(f) => (f.name(), Press::Form(f.code())),
            Way::AddAKey => (faraday_strings::EN.convert_add_a_key, Press::AddAKey),
            Way::Aezeed => (faraday_strings::EN.convert_lnd_aezeed, Press::Aezeed),
            Way::Holder(_) => return None,
        };
        let chosen = matches!(*x, Way::Form(f) if Some(f) == w.chosen);
        Some(WayModel {
            label: Shown::plain(label),
            look: if chosen { Look::Selected } else { w.look },
            press: (w.to)(press),
            refused: None,
        })
    };
    WaysInModel {
        first: w.opening.up_front().iter().filter_map(way).collect(),
        others: w.opening.others(0).iter().filter_map(way).collect(),
        other_label: Shown::plain(faraday_strings::EN.entry_other_forms),
        other_open: w.open,
        sheet_only: w.opening.sheet_only(),
        open_others: (w.to)(Press::OtherForms),
    }
}

/// What loading key `n` (from 0) of a wallet says, with how many more a spend from it needs
/// (`main`'s `wallet_key_said`).
#[must_use]
pub fn wallet_key_added(n: usize, short: usize) -> Text {
    let s = &faraday_strings::EN;
    let n = Text::num(n as u64 + 1);
    if short > 0 {
        Text::fill(s.scan_key_key_added_more, &[&n, &Text::num(short as u64)])
    } else {
        Text::fill(s.scan_key_key_added, &[&n])
    }
}

/// `Refused::drawn` to the kit's own `Drawn`.
pub fn refused(r: &impl Refused) -> faraday_organisms::Drawn {
    match r.drawn() {
        faraday_kernel::Drawn::Dimmed => faraday_organisms::Drawn::Dimmed,
        faraday_kernel::Drawn::AsUsual => faraday_organisms::Drawn::AsUsual,
    }
}

/// The kit's text size the person's choice names (`docs/TEXT-SIZE.md` §2).
pub fn text_size(t: faraday_kernel::settings::TextSize) -> faraday_templates::TextSize {
    use faraday_kernel::settings::TextSize as Chosen;
    match t {
        Chosen::Standard => faraday_templates::TextSize::Standard,
        Chosen::Large => faraday_templates::TextSize::Large,
        Chosen::Larger => faraday_templates::TextSize::Larger,
    }
}

/// What the window's size in dp at the display's density is divided by to read its class and its
/// navigation: the person's Display scale times the text size's factor (`docs/TEXT-SIZE.md` §4),
/// as the frame draws it.
pub fn window_by(view: &View<'_>) -> f32 {
    let settings = view.settings;
    f32::from(settings.scale_pct) / 100.0 * text_size(settings.appearance.text).factor()
}

/// Whether the window is compact, as the screen template tells it (`Ui::compact`).
pub fn compact_window(view: &View<'_>) -> bool {
    let d = &view.facts.display;
    faraday_templates::screen::compact_window(d.width, d.height, d.dpi, window_by(view))
}

/// What the window holds of Guide: the pane, the strip at the foot, or the sheet.
pub fn guide_fit(view: &View<'_>) -> faraday_templates::screen::GuideFit {
    let d = &view.facts.display;
    faraday_templates::screen::guide_fit(d.width, d.height, d.dpi, window_by(view))
}

/// Whether the display is the small panel, the Pi's: a compact window that is short, which gets
/// the Pi's menu (`main`'s `Nav::Menu`, 04 V10), as the frame lays it out.
pub fn small_panel(view: &View<'_>) -> bool {
    let d = &view.facts.display;
    let by = window_by(view);
    faraday_templates::screen::nav_of(d.width, d.height, d.dpi, by)
        == faraday_templates::screen::Nav::Menu
}

/// The Pi's Home's head (`docs/HOME.md` §1): the mark and the name with the app's word, and, off
/// mainnet, the mode pill (Practice reads Practice, `docs/MODES.md` §3) whose press is
/// `mode_press` (the frame's mode sheet), and the mark a wireless receiver leaves while one is
/// attached (its press and tooltip).
pub fn head<'s, R: Pressed>(
    view: &View<'_>,
    show: &Show<'s>,
    suffix: faraday_organisms::NameSuffix,
    mode_press: R,
    receiver: Option<(R, Shown<'s>)>,
) -> faraday_organisms::nav::HeadModel<'s, R> {
    let s = show.strings();
    let mode = &view.mode;
    let pill = (mode.index() != 1).then(|| faraday_organisms::nav::ModePill {
        label: Shown::plain(if mode.practice {
            s.mode_demo
        } else {
            faraday_strings::network_name(mode.network)
        }),
        press: mode_press,
        arrow: false,
    });
    faraday_organisms::nav::HeadModel {
        suffix,
        pill,
        right: f32::MAX,
        receiver,
        bar: false,
    }
}
