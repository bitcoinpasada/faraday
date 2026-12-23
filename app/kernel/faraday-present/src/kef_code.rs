//! A Krux code made, as both its makers give it (`docs/KEF.md` on `main`, §15): the Krux tool in
//! Tools and a seed's backup item. The picture of the code, the pair the Outbox is given (`main`'s
//! `kef_save_files`) and the Code card's lines (the version and rounds, the picture or its squares
//! to copy by hand, what a blank template can take of it). Worked out once here, so that neither
//! maker words or names a code its own way.

use faraday_codec::qr::QrMatrix;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{Admit, PlacedPair, PublicFile, PutOutboxPairBeside};
use faraday_kernel::{AtLock, Holds, Line, Public, Show, Wiped, Worded};
use faraday_keys::kef::Envelope;
use faraday_organisms::content::{Block, Organism};
use faraday_organisms::qr_grid::{GridWords, QrGridModel, copy_block_name};
use faraday_organisms::{
    ButtonModel, CautionModel, CautionSize, Offered, Pressed, QrModel, Shown, Style,
};
use faraday_strings::{EN, Strings};
use faraday_text::Text;

/// The sides of the Krux code sheets the Starter prints (`docs/KEF.md` §15.5), in modules.
pub const SHEET_SIDES: [usize; 4] = [25, 29, 33, 37];

/// The largest side, in modules, a code can be copied by hand to: the largest blank template.
pub const BY_HAND_MAX_SIDE: usize = SHEET_SIDES[SHEET_SIDES.len() - 1];

/// The largest code written: a descriptor's (`docs/QR.md`).
const LARGEST_CODE: u8 = 25;

/// Costs a QR encode. The picture of the code `bytes` is, as its base43 text; low error correction
/// for version 5 alone. None for a code too large for one picture.
pub fn picture(compute: &Compute, bytes: &[u8], version: u8, low: bool) -> Option<QrMatrix> {
    let text = faraday_codec::kef::base43_encode(bytes);
    let ecc = if low && version == 5 {
        faraday_codec::qr::Ecc::Low
    } else {
        faraday_codec::qr::Ecc::Medium
    };
    faraday_codec::qr::encode_bounded(
        compute,
        faraday_codec::qr::Payload::Alphanumeric(text.as_bytes()),
        ecc,
        LARGEST_CODE,
    )
    .ok()
}

/// Costs what `labelled_png` costs. The pair for the code `bytes` is, a picture and a file that
/// share a stem: names carry the version and the first bytes of the id; `labelled` is a typed id,
/// which the picture says. The picture is labelled with what is on the paper anyway (the version,
/// the rounds and a typed id) and never says what the code holds; a code too large for one
/// picture is a file alone. No hold: a code is sealed (`faraday-secrets` reads a `.kef` as
/// `Sealed`), so neither file is a secret one, and the session refuses either that reads as one.
pub fn pair(
    labelled: bool,
    envelope: Option<&Envelope>,
    bytes: &[u8],
    qr: Option<&QrMatrix>,
    (version, count): (u8, u32),
    compute: &Compute,
) -> PutOutboxPairBeside {
    let id = envelope.map(|e| e.id.clone()).unwrap_or_default();
    let hex = faraday_crypto::hex::encode_string(&id[..id.len().min(4)]);
    let v = Text::num(u64::from(version));
    let name = |template: &'static str| Text::fill(template, &[&v, &hex]);
    let png = qr.map(|code| {
        let mut lines = vec![Text::fill(
            EN.kef_code_label_version,
            &[&v, &Text::num(u64::from(count))],
        )];
        if labelled && let Some(t) = faraday_codec::kef::id_text(&id) {
            lines.push(Text::fill(EN.kef_code_label_id, &[&Text::of(t)]));
        }
        let lines: Vec<&str> = lines.iter().map(Text::as_str).collect();
        (
            name(EN.kef_code_png_name),
            faraday_organisms::labelled_png(compute, code, EN.kef_code_title, &lines),
        )
    });
    PutOutboxPairBeside {
        png,
        file: (
            name(EN.kef_code_file_name),
            faraday_port::bytes::Bytes::new(bytes.to_vec()),
        ),
        admit: Admit::Public(PublicFile::Sealed),
    }
}

/// Check my code: where it stands.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Check {
    /// Not begun.
    Idle,
    /// The passphrase is asked once more.
    Asking,
    /// The code is being opened to compare.
    Comparing,
    /// The code opened under the passphrase typed again and is what it was made from.
    Checked,
    /// The code did not open under that passphrase.
    Failed,
    /// The code opened and holds something other than what it was made from.
    Other,
}

impl Check {
    /// The passphrase is asked: for the first time, or again after a refusal.
    #[must_use]
    pub fn asking(self) -> bool {
        matches!(self, Check::Asking | Check::Failed | Check::Other)
    }
}

/// A code made: its picture, and what it says under it. Public (`docs/QR.md` §7.1).
#[derive(AtLock)]
pub struct Made {
    /// The picture, when the code fits one.
    #[lock(typed)]
    qr: Wiped<Option<QrMatrix>>,
    /// The version it was made in.
    #[lock(public)]
    version: u8,
    /// Its rounds.
    #[lock(public)]
    count: u32,
    /// The code's own bytes, which are public: the file's, and what Check my code opens.
    #[lock(public)]
    wire: Vec<u8>,
}

impl Made {
    /// A code made: the picture is held until a lock empties it.
    #[must_use]
    pub fn new(qr: Option<QrMatrix>, version: u8, count: u32, wire: Vec<u8>) -> Made {
        Made {
            qr: Wiped::new(qr, |q| Holds::secret(q.is_some()), |q| *q = None),
            version,
            count,
            wire,
        }
    }

    /// The picture, when the code fits one.
    #[must_use]
    pub fn picture(&self) -> Option<&QrMatrix> {
        self.qr.as_ref()
    }

    /// The code's own bytes: the file's, and what Check my code opens.
    #[must_use]
    pub fn wire(&self) -> &[u8] {
        &self.wire
    }

    /// Costs what [`pair`] costs: the pair the code went to the Outbox as when it was made.
    #[must_use]
    pub fn pair(&self, c: &Compute) -> PutOutboxPairBeside {
        let envelope = faraday_keys::kef::unwrap(&self.wire).ok();
        let picture = self.picture();
        let made_with = (self.version, self.count);
        pair(false, envelope.as_ref(), &self.wire, picture, made_with, c)
    }
}

/// What a toast says once the Outbox answered the pair.
#[derive(Public)]
pub enum Toast {
    /// The code's picture, or its file where it has none, is in the Outbox under this name.
    Saved(Text),
    /// The Outbox would not take the code's files.
    NotSaved,
}

impl Toast {
    /// The toast for the Outbox's answer: the picture's placed name, or the file's where there is
    /// no picture.
    #[must_use]
    pub fn of(got: Result<PlacedPair, faraday_keys::Refusal>) -> Toast {
        match got {
            Ok(placed) => Toast::Saved(placed.png.map_or(placed.file.name, |p| p.name)),
            Err(_) => Toast::NotSaved,
        }
    }
}

impl Worded for Toast {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Toast::Saved(name) => Line::Filled(Text::fill(s.krux_saved, &[name])),
            Toast::NotSaved => Line::Fixed(s.krux_not_saved),
        }
    }
}

/// Where the squares to copy by hand stand: the block or row marked, and which of the two.
pub struct Copying<A> {
    /// The marked block, or row.
    pub pin: usize,
    /// Row by row, not block by block.
    pub rows: bool,
    /// A press on a block or a row.
    pub pick: fn(usize) -> A,
    /// The Blocks or Rows switch.
    pub mode: fn(bool) -> A,
}

impl<A> Clone for Copying<A> {
    fn clone(&self) -> Self {
        *self
    }
}

// Its presses are function pointers, which copy whatever the press is.
impl<A> Copy for Copying<A> {}

/// The Code card's model: the code made and how its maker offers Copy by hand.
pub struct CodeCard<'s, A> {
    /// The code made.
    pub made: &'s Made,
    /// The squares to copy by hand, while they are shown in place of the picture.
    pub copying: Option<Copying<A>>,
    /// The Copy by hand (or Show the code) press, offered where the code fits a blank template.
    pub copy: Offered<A>,
}

/// A caution line in the body's size.
fn lost<'s, A>(text: &'static str) -> Block<'s, A> {
    Block::Lost(CautionModel {
        text: Shown::plain(text),
        size: CautionSize::Body,
    })
}

/// The Code card's lines: the version and rounds; the picture, or its squares to copy by hand;
/// the Size and By hand lines, and Largest or Copy by hand (`worker/kef_make.rs:295-330`).
pub fn code_blocks<'s, A: Pressed>(
    card: CodeCard<'s, A>,
    s: &'static Strings,
) -> Vec<Block<'s, A>> {
    let mut blocks = vec![Block::Heading(Shown::made(Text::fill(
        s.kef_code_label_version,
        &[
            &Text::num(u64::from(card.made.version)),
            &Text::num(u64::from(card.made.count)),
        ],
    )))];
    match (card.made.picture(), card.copying) {
        (Some(code), Some(c)) => blocks.push(grid(code, c, s)),
        (Some(code), None) => blocks.push(Block::Code(QrModel {
            code,
            caption: Shown::plain(""),
        })),
        (None, _) => blocks.push(lost(s.krux_too_big)),
    }
    let Some(side) = card.made.picture().map(QrMatrix::size) else {
        return blocks;
    };
    let n = Text::num(side as u64);
    let size = Text::fill(s.kef_opt_side, &[&n, &n]);
    blocks.push(Block::Heading(Shown::made(Text::fill(
        s.krux_pair,
        &[&Text::of(s.kef_opt_size), &size],
    ))));
    let by_hand = if side <= BY_HAND_MAX_SIDE {
        Text::fill(s.kef_by_hand_sheet, &[&n, &n])
    } else {
        Text::of(s.kef_opt_by_hand_no)
    };
    blocks.push(Block::Heading(Shown::made(Text::fill(
        s.krux_pair,
        &[&Text::of(s.kef_opt_by_hand), &by_hand],
    ))));
    if side > BY_HAND_MAX_SIDE {
        let big = Text::num(BY_HAND_MAX_SIDE as u64);
        blocks.push(Block::Heading(Shown::made(Text::fill(
            s.krux_pair,
            &[
                &Text::of(s.kef_largest),
                &Text::fill(s.kef_opt_side, &[&big, &big]),
            ],
        ))));
    } else {
        let copying = card.copying.is_some();
        blocks.push(Block::Buttons(vec![ButtonModel {
            label: Shown::plain(if copying {
                s.kef_show_code
            } else {
                s.kef_copy_by_hand
            }),
            style: Style::Outlined,
            offered: card.copy,
            chosen: copying,
            icon: None,
        }]));
    }
    blocks
}

/// The code's squares to copy by hand: the marked block and the grid, blocks lettered as the
/// Starter's Krux sheet letters them, the structure its blank prints in grey.
fn grid<'s, A: Pressed>(code: &'s QrMatrix, c: Copying<A>, s: &'static Strings) -> Block<'s, A> {
    let n = code.size();
    let name = if c.rows {
        Text::fill(s.seed_grid_row, &[Text::num(c.pin as u64).as_str()])
    } else {
        Text::fill(
            s.copy_grid_block,
            &[copy_block_name(c.pin, n, true).as_str()],
        )
    };
    Block::Part(Organism::QrGrid(QrGridModel {
        code,
        printed: faraday_paper::pdf::structural_fixed,
        lettered: true,
        rows: c.rows,
        pin: c.pin,
        pick: c.pick,
        mode: c.mode,
        words: GridWords {
            blocks: Shown::plain(s.copy_grid_blocks),
            rows: Shown::plain(s.copy_grid_rows),
            printed: Shown::plain(s.copy_grid_printed),
            draw: Shown::plain(s.copy_grid_draw),
            previous: Shown::plain(s.copy_grid_prev),
            next: Shown::plain(s.copy_grid_next),
        },
        name: Shown::made(name),
    }))
}
