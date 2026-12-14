//! The masked secret (`docs/DESIGN.md` §4.10, principle 8): a secret the device holds or made,
//! drawn as bullets until the reveal part opens it. Its two forms are the Masked secret row (a box
//! outlined in the warning colour with the eye at its end) and the Show and Hide button under the
//! rows. The bullets are always [`MASK`], whatever the value's length, so the mask says nothing of
//! the secret. Open, it draws the value or, where the secret is a code (a SeedQR), the code through
//! the QR part. Also the labelled fact every block of facts draws with.

use faraday_atoms::button::ButtonModel;
use faraday_atoms::icon_button::IconButtonModel;
use faraday_atoms::{Icon, Offered, Pressed, Shown, Style, Ui};
use faraday_tokens::dims::{
    BODY_M, BODY_S, FIELD_PAD, GAP, GAP_SMALL, ICON_BUTTON, RADIUS_SMALL, TOUCH,
};
use faraday_tokens::palette::Role;

use crate::buttons::draw_items;
use crate::qr::QrModel;

/// What a shut secret's value is drawn as: eight bullets, never as many as the value has.
pub const MASK: &str = "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}";

/// How the secret is opened and closed.
pub enum Form<'s, A> {
    /// The Masked secret row: the rows in a box outlined faintly in the warning colour, the eye
    /// ("Show", struck and "Hide" while open) in a touch square at the first row's end.
    Masked {
        /// What a press on the eye sends, and whether it is offered.
        offered: Offered<A>,
        /// The eye's tooltip while shut.
        show: Shown<'s>,
        /// The eye's tooltip while open.
        hide: Shown<'s>,
    },
    /// The rows as facts, then one tonal button reading `show` while shut and `hide` while open.
    Button {
        /// What a press on the button sends, and whether it is offered.
        offered: Offered<A>,
        /// The button's label while shut.
        show: Shown<'s>,
        /// The button's label while open.
        hide: Shown<'s>,
    },
}

/// A masked secret: its rows (a label and a value each), the code it shows open where the secret
/// is one, whether it is open, the face of its values and its form. Only the reveal part's mapping
/// in `faraday-present` builds one.
pub struct RevealModel<'s, A> {
    rows: Vec<(Shown<'s>, Shown<'s>)>,
    code: Option<QrModel<'s>>,
    open: bool,
    mono: bool,
    form: Form<'s, A>,
}

impl<'s, A> RevealModel<'s, A> {
    /// The rows, open or shut, in the mono face or not, in its form. Shut, each value is drawn as
    /// [`MASK`] whatever it holds.
    #[must_use]
    pub fn new(
        rows: Vec<(Shown<'s>, Shown<'s>)>,
        open: bool,
        mono: bool,
        form: Form<'s, A>,
    ) -> Self {
        RevealModel {
            rows,
            code: None,
            open,
            mono,
            form,
        }
    }

    /// The same, open on a code: drawn through the QR part above the rows while open, never while
    /// shut.
    #[must_use]
    pub fn with_code(mut self, code: QrModel<'s>) -> Self {
        self.code = Some(code);
        self
    }

    /// The code drawn: the one it holds while open, none while shut.
    #[must_use]
    pub fn code(&self) -> Option<&QrModel<'s>> {
        self.code.as_ref().filter(|_| self.open)
    }

    /// Each row's label and the value drawn for it: the value open, the mask shut.
    pub fn rows(&self) -> impl Iterator<Item = (&Shown<'s>, &str)> {
        self.rows
            .iter()
            .map(|(l, v)| (l, if self.open { v.as_str() } else { MASK }))
    }

    /// Whether the secret is on show.
    #[must_use]
    pub fn open(&self) -> bool {
        self.open
    }

    /// Its form, with the press it takes.
    #[must_use]
    pub fn form(&self) -> &Form<'s, A> {
        &self.form
    }
}

/// A label over its value, each wrapped. Returns the height, without a gap after.
fn lines<A: Pressed>(
    ui: &mut Ui<'_, A>,
    at: (f32, f32, f32),
    row: (&Shown<'_>, &Shown<'_>, bool),
) -> f32 {
    toned(ui, at, row, Role::OnSurface)
}

/// The label over the value, the value in `tone`.
fn toned<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    (label, value, mono): (&Shown<'_>, &Shown<'_>, bool),
    tone: Role,
) -> f32 {
    let value_role = if mono { BODY_M.mono() } else { BODY_M };
    ui.showing(label, |ui| {
        ui.showing(value, |ui| {
            let vy =
                ui.wrap_as((x, y, w), BODY_S, Role::OnSurfaceVariant, label.as_str()) + GAP_SMALL;
            vy + ui.wrap_as((x, y + vy, w), value_role, tone, value.as_str())
        })
    })
}

/// A fact: its label over its value, each wrapped, a rule under. Returns the height it took,
/// without the gap that follows a block.
pub fn fact<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    row: (&Shown<'_>, &Shown<'_>, bool),
) -> f32 {
    let h = lines(ui, (x, y, w), row);
    ui.rule(x, y + h + GAP_SMALL, w, Role::OutlineVariant);
    h + GAP_SMALL
}

/// A fact whose value is said in the warning tone: a date that is due (`docs/BACKUP-FLOW.md`
/// §18.4, Coins last moved past its margin). Drawn as [`fact`] otherwise.
pub fn fact_warned<A: Pressed>(
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
    (label, value): (&Shown<'_>, &Shown<'_>),
) -> f32 {
    let h = toned(ui, (x, y, w), (label, value, false), Role::Warning);
    ui.rule(x, y + h + GAP_SMALL, w, Role::OutlineVariant);
    h + GAP_SMALL
}

/// The value a row draws: as given while open, the mask while shut.
fn value<'v>(m: &RevealModel<'v, impl Sized>, v: &Shown<'v>) -> Shown<'v> {
    if m.open {
        v.clone()
    } else {
        Shown::plain(MASK)
    }
}

/// Draws the masked secret from (x, y), `w` wide. Returns the height it took.
pub fn draw<A: Pressed>(m: &RevealModel<'_, A>, ui: &mut Ui<'_, A>, at: (f32, f32, f32)) -> f32 {
    match &m.form {
        Form::Button {
            offered,
            show,
            hide,
        } => buttoned(m, (offered, show, hide), ui, at),
        Form::Masked {
            offered,
            show,
            hide,
        } => boxed(m, (offered, show, hide), ui, at),
    }
}

/// The Show and Hide form: each row a fact, then the tonal button.
fn buttoned<A: Pressed>(
    m: &RevealModel<'_, A>,
    (offered, show, hide): (&Offered<A>, &Shown<'_>, &Shown<'_>),
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let mut cy = y;
    if let Some(code) = m.code() {
        cy += crate::qr::draw(code, ui, (x, cy, w)) + GAP;
    }
    for (label, v) in &m.rows {
        cy += fact(ui, (x, cy, w), (label, &value(m, v), m.mono)) + GAP;
    }
    let button = ButtonModel {
        label: if m.open { hide.clone() } else { show.clone() },
        style: Style::Tonal,
        offered: offered.clone(),
        chosen: false,
        icon: None,
    };
    cy += draw_items(&[button], &[], false, ui, (x, cy, w));
    cy - y
}

/// The Masked secret row: the rows in the box, the eye at the first row's end.
fn boxed<A: Pressed>(
    m: &RevealModel<'_, A>,
    (offered, show, hide): (&Offered<A>, &Shown<'_>, &Shown<'_>),
    ui: &mut Ui<'_, A>,
    (x, y, w): (f32, f32, f32),
) -> f32 {
    let side = ui.touch.max(TOUCH);
    let mut cy = y + GAP;
    // The code, where open, stands first and leaves the eye its square.
    if let Some(code) = m.code() {
        cy +=
            crate::qr::draw(code, ui, (x + FIELD_PAD, cy, w - 2.0 * FIELD_PAD - side)) + GAP_SMALL;
    }
    let first = m.code().is_none();
    for (i, (label, v)) in m.rows.iter().enumerate() {
        if i > 0 {
            cy += GAP_SMALL;
        }
        // The first row leaves the eye its square.
        let room = w - 2.0 * FIELD_PAD - if i == 0 && first { side } else { 0.0 };
        cy += lines(ui, (x + FIELD_PAD, cy, room), (label, &value(m, v), m.mono));
    }
    let h = (cy + GAP - y).max(side);
    let edge = if m.open {
        Role::Warning
    } else {
        Role::WarningContainer
    };
    ui.stroke(x, y, w, h, RADIUS_SMALL, edge);
    let inset = (side - ICON_BUTTON) / 2.0;
    let eye = IconButtonModel {
        icon: if m.open { Icon::EyeOff } else { Icon::Eye },
        tip: if m.open { hide.clone() } else { show.clone() },
        offered: offered.clone(),
        tonal: false,
    };
    faraday_atoms::icon_button::draw(&eye, ui, (x + w - side + inset, y + inset));
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use faraday_atoms::ui::testing::{P, at_rest, canvas};
    use faraday_draw::canvas::InkKind;

    /// What a model draws: its texts, its icons and its tooltips.
    fn drawn(m: &RevealModel<'_, P>) -> (Vec<String>, Vec<Icon>, Vec<String>) {
        let mut c = canvas(200);
        let mut store = faraday_atoms::MotionStore::new();
        let pointer = at_rest(None);
        let mut ui: Ui<'_, P> = Ui::new(
            &mut c,
            faraday_atoms::Theme::default(),
            1.0,
            &mut store,
            &pointer,
            true,
        );
        let _ = draw(m, &mut ui, (16.0, 16.0, 300.0));
        let tips = ui.take_tips().into_iter().map(|t| t.text).collect();
        let _ = ui.finish();
        let (mut texts, mut icons) = (Vec::new(), Vec::new());
        for i in c.ink() {
            match &i.kind {
                InkKind::Text { text, .. } => texts.push(text.as_str().to_owned()),
                InkKind::Icon(icon) => icons.push(*icon),
                _ => {}
            }
        }
        (texts, icons, tips)
    }

    fn model(open: bool, masked: bool) -> RevealModel<'static, P> {
        let (show, hide) = (Shown::plain("Show"), Shown::plain("Hide"));
        let offered = Offered::Yes(P(1));
        let form = if masked {
            Form::Masked {
                offered,
                show,
                hide,
            }
        } else {
            Form::Button {
                offered,
                show,
                hide,
            }
        };
        RevealModel::new(
            vec![(Shown::plain("Note"), Shown::secret("a note of some length"))],
            open,
            false,
            form,
        )
    }

    /// Invariant: Shut, a masked secret draws eight bullets in place of its value whatever its length, and the eye with its Show tooltip in the Masked form or the Show label in the Button form; open, the value, the struck eye or the Hide label.
    /// Regression: The value is drawn while shut, the bullets count the value's characters, or a form loses the eye or the label that opens it.
    /// Owner: kit
    #[test]
    fn a_masked_secret_draws_the_mask_and_its_forms_control() {
        let (texts, icons, tips) = drawn(&model(false, true));
        assert!(texts.contains(&MASK.to_owned()), "{texts:?}");
        assert!(!texts.iter().any(|t| t.contains("a note")), "{texts:?}");
        assert!(
            icons.contains(&Icon::Eye) && tips == ["Show"],
            "{icons:?} {tips:?}"
        );
        let (texts, icons, tips) = drawn(&model(true, true));
        assert!(texts.iter().any(|t| t.contains("a note")), "{texts:?}");
        assert!(
            icons.contains(&Icon::EyeOff) && tips == ["Hide"],
            "{icons:?} {tips:?}"
        );
        let (texts, icons, _) = drawn(&model(false, false));
        assert!(texts.contains(&MASK.to_owned()) && texts.contains(&"Show".to_owned()));
        assert!(!icons.contains(&Icon::Eye), "{icons:?}");
        let (texts, _, _) = drawn(&model(true, false));
        assert!(texts.iter().any(|t| t.contains("a note")) && texts.contains(&"Hide".to_owned()));
    }

    /// Draws `m` over a mid grey and gives the pure white and pure black pixels' rows, and the
    /// top of the button's label `label`.
    fn coded(m: &RevealModel<'_, P>, label: &str) -> (Vec<usize>, Vec<usize>, i32) {
        let mut c = canvas(200);
        let mut store = faraday_atoms::MotionStore::new();
        let pointer = at_rest(None);
        let mut ui: Ui<'_, P> = Ui::new(
            &mut c,
            faraday_atoms::Theme::default(),
            1.0,
            &mut store,
            &pointer,
            true,
        );
        ui.fill(
            0.0,
            0.0,
            640.0,
            480.0,
            0.0,
            faraday_tokens::palette::Color::rgb(128, 128, 128),
        );
        let _ = draw(m, &mut ui, (16.0, 16.0, 300.0));
        let _ = ui.finish();
        let top = c
            .ink()
            .iter()
            .find_map(|i| match &i.kind {
                InkKind::Text { text, .. } if text.as_str() == label => Some(i.rect.y),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{label} is drawn"));
        let f = c.pixels();
        let (mut white, mut black) = (Vec::new(), Vec::new());
        for (i, px) in f.rgba.chunks(4).enumerate() {
            let row = i / usize::from(f.width);
            match (px[0], px[1], px[2]) {
                (255, 255, 255) => white.push(row),
                (0, 0, 0) => black.push(row),
                _ => {}
            }
        }
        (white, black, top)
    }

    /// Invariant: A masked secret that is a code draws nothing of the code while shut, only the mask and Show; open, it draws the code's modules on its white card inside its own block, above its Hide.
    /// Regression: The code is drawn while shut, or a page has to place an open code itself outside the reveal, so it can stand apart from the reveal's Hide or without its gate.
    /// Owner: kit
    #[test]
    #[expect(clippy::disallowed_methods, reason = "a test's cost token, no secret")]
    fn a_code_secret_draws_its_code_only_while_open_inside_its_block() {
        let compute = faraday_crypto::work::Compute::unchecked();
        let qr = faraday_codec::qr::encode(
            &compute,
            faraday_codec::Payload::Numeric(b"000000000000000000000000000000000000000000000003"),
            faraday_codec::Ecc::Low,
        )
        .expect("a code");
        let model = |open| {
            let form = Form::Button {
                offered: Offered::Yes(P(1)),
                show: Shown::plain("Show"),
                hide: Shown::plain("Hide"),
            };
            let rows = if open {
                Vec::new()
            } else {
                vec![(Shown::plain("SeedQR"), Shown::plain(""))]
            };
            RevealModel::new(rows, open, true, form).with_code(QrModel {
                code: &qr,
                caption: Shown::plain("SeedQR"),
            })
        };
        let (white, black, _) = coded(&model(false), "Show");
        assert!(white.is_empty() && black.is_empty(), "the code drawn shut");
        assert!(model(false).code().is_none());
        let (white, black, hide) = coded(&model(true), "Hide");
        assert!(white.len() > 100 && black.len() > 100, "no code drawn open");
        let hide = usize::try_from(hide).expect("on the canvas");
        assert!(
            white.iter().chain(&black).all(|&row| row < hide),
            "the code stands below its Hide"
        );
    }
}
