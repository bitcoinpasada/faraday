//! The Qr sheet: a thing to show made into the codes that carry it, shown one at a time or in
//! turn, with the format, the part size and the pace to choose (`main`'s `QrView`,
//! `docs/QR.md`). What to show is the opener's: it holds the wallet, key or file, and hands it
//! over as a `QrShow`; the refusals of what it may show stay with it.

use faraday_kernel::session::{
    FileKind, FileView, Need, WalletView, held_fingerprints, wallet_need,
};
use faraday_kernel::{CodeOf, Ctx, PublicCode, View, WalletId};
use faraday_port::bytes::Bytes;
use faraday_qr::send::{self, Error, Format, Made, PARTS, SPEEDS, Source};
use faraday_strings::EN;
use faraday_text::Text;

/// The sheet's title: words its opener made, or what a public value's code holds, which the
/// sheet words.
pub enum Title {
    /// The opener's own words.
    Made(Text),
    /// A public value a page offers as a code.
    Of(CodeOf),
}

/// What to show: the opener's request.
pub struct QrShow {
    /// What the code holds, as the title.
    pub title: Title,
    /// What the code or codes hold.
    pub source: Source,
    /// Whoever scans it can use it: a secret's view offers no format and is closed by a hide.
    pub secret: bool,
    /// A caution under the title, never in a picture.
    pub caution: Option<Text>,
    /// The text the code holds, shown whole under it so it can be read against the code.
    pub whole: Option<Text>,
    /// One static code with no choice of format, speed or size.
    pub one_code: bool,
    /// The codes start as numbered parts rather than as a UR.
    pub parts: bool,
    /// The picture its opener words: its file's name and the lines under the code.
    pub picture: Option<(Text, Vec<Text>)>,
    /// The wallet a public code describes: while one of its keys waits for its backup, the
    /// caution says to back up before receiving (`main`'s `warn_held`).
    pub wallet: Option<WalletId>,
}

impl QrShow {
    /// A secret an authenticator or another device reads by scanning (`docs/QR.md` §7): one plain
    /// code of the text, titled with the opener's words, marked Secret, with no choice of format,
    /// no picture and no text shown under it; a text too long for one code makes none.
    #[must_use]
    pub fn secret(title: Text, text: Text) -> QrShow {
        QrShow {
            title: Title::Made(title),
            source: Source::Key(text, None),
            secret: true,
            caution: None,
            whole: None,
            one_code: true,
            parts: false,
            picture: None,
            wallet: None,
        }
    }

    /// A file sent whole (Transfer's Send), titled with its name: its codes in the formats its
    /// source has, and marked Secret where whoever scans them can use it.
    #[must_use]
    pub fn file(name: Text, source: Source, secret: bool) -> QrShow {
        QrShow {
            title: Title::Made(name),
            source,
            secret,
            caution: None,
            whole: None,
            one_code: false,
            parts: false,
            picture: None,
            wallet: None,
        }
    }

    /// A public text in its maker's own words (`main`'s `QrView::public`): a wallet's file or an
    /// account key, with the formats a wallet reads it in and the picture its maker names.
    #[must_use]
    pub fn of_code(code: PublicCode) -> QrShow {
        QrShow {
            title: Title::Made(code.title),
            whole: code.whole.then(|| code.text.clone()),
            source: match code.key {
                Some(account) => Source::Key(code.text, account),
                None => Source::Text(code.text),
            },
            secret: false,
            caution: code.caution,
            one_code: false,
            parts: code.parts,
            picture: Some((code.name, code.lines)),
            wallet: code.wallet,
        }
    }

    /// A file waiting for the stick (`main`'s `qr_source`): what a wallet reads goes as itself,
    /// anything else in the Faraday file envelope, and a secret file's codes are a secret's.
    #[must_use]
    pub(crate) fn waiting(file: &FileView, bytes: &Bytes) -> QrShow {
        let held = bytes.expose();
        let source = match file.kind {
            FileKind::Psbt => Source::Psbt(held.clone().into()),
            FileKind::Wallet | FileKind::Key | FileKind::Message | FileKind::Share => {
                Source::Text(Text::from_utf8_lossy(held))
            }
            _ => Source::File(file.name.clone(), held.clone().into()),
        };
        QrShow::file(file.name.clone(), source, file.secret)
    }

    /// A public value a page offers as a code (`docs/QR.md` §7.1): one plain code of the text as
    /// the page prints it, with no choice of format, and an address shown whole under it in groups
    /// of four, to read against the code. A wallet's descriptor is shown whole under its code and
    /// offers the formats a wallet reads it in (§1, Sending). A PSBT comes as its base64 and is
    /// shown as the PSBT: `ur:crypto-psbt` or BBQr, one code or several in turn.
    #[must_use]
    pub fn public(of: CodeOf, text: Text) -> QrShow {
        if let CodeOf::SignedPsbt | CodeOf::NextPsbt = of
            && let Some(source) = Source::psbt_of(text.as_str())
        {
            return QrShow {
                title: Title::Of(of),
                source,
                secret: false,
                caution: None,
                whole: None,
                one_code: false,
                parts: false,
                picture: None,
                wallet: None,
            };
        }
        let (whole, one_code) = match of {
            CodeOf::Address => (Some(faraday_organisms::grouped(text.as_str())), true),
            CodeOf::Descriptor(_) => (Some(text.clone()), false),
            CodeOf::Transaction | CodeOf::FinishedTransaction => (None, false),
            CodeOf::SilentAddress(_) => (Some(faraday_organisms::grouped(text.as_str())), true),
            CodeOf::SilentRecord(_) => (Some(text.clone()), false),
            CodeOf::SilentDns(_) => (Some(text.clone()), true),
            CodeOf::PublicKey | CodeOf::ExtendedKey | CodeOf::NodeId(_) => (None, true),
            CodeOf::Message | CodeOf::SentText | CodeOf::SignedPsbt | CodeOf::NextPsbt => {
                (None, false)
            }
        };
        QrShow {
            title: Title::Of(of),
            source: Source::Text(text),
            secret: false,
            caution: None,
            whole,
            one_code,
            parts: false,
            picture: None,
            wallet: match of {
                CodeOf::Descriptor(id) => Some(id),
                _ => None,
            },
        }
    }
}

/// The view on show: its codes and the choices made. Wiped with its codes, source and text when
/// dropped.
pub struct QrView {
    show: QrShow,
    format: Format,
    /// Index into `send::PARTS`.
    part: usize,
    /// Index into `send::SPEEDS`.
    speed: usize,
    made: Made,
    frames: Vec<faraday_codec::qr::QrMatrix>,
    /// When the first frame went up, from the clock the view reads.
    since_ms: u64,
}

/// The index of the speed nearest `ms`, as the settings hold it.
fn speed_of(ms: u32) -> usize {
    SPEEDS.iter().position(|s| *s == u64::from(ms)).unwrap_or(0)
}

impl QrView {
    /// Costs a QR encoding. The view as a UR, or as numbered parts where the opener says, in the
    /// medium part size, at the pace the settings keep; the caution said where a key of the
    /// wallet shown waits for its backup.
    pub fn open(cx: &Ctx<'_>, mut show: QrShow) -> Result<QrView, Error> {
        let format = if show.parts {
            Format::Parts
        } else {
            Format::Ur
        };
        let session = cx.view.session;
        if let Some(w) = show.wallet.and_then(|id| session.wallet(id))
            && wallet_need(w, &[], &held_fingerprints(session)) == Some(Need::NotBackedUp)
        {
            show.caution = Some(Text::of(EN.glance_back_up_before));
        }
        let part = 1;
        let (made, frames) = send::frames(cx.compute, &show.source, format, PARTS[part])?;
        Ok(QrView {
            show,
            format,
            part,
            speed: speed_of(cx.view.settings.qr_frame_ms),
            made,
            frames,
            since_ms: cx.view.clock.now_ms,
        })
    }

    /// Costs a QR encoding. The same thing in another format; the view as it was when none can
    /// be made.
    pub fn format(&mut self, cx: &Ctx<'_>, i: usize) -> Result<(), Error> {
        let Some(format) = self.formats().get(i).copied() else {
            return Ok(());
        };
        self.remake(cx, format, self.part)
    }

    /// Costs a QR encoding. The same thing in parts of another size.
    pub fn part_size(&mut self, cx: &Ctx<'_>, i: usize) -> Result<(), Error> {
        if i >= PARTS.len() || self.show.one_code {
            return Ok(());
        }
        self.remake(cx, self.format, i)
    }

    fn remake(&mut self, cx: &Ctx<'_>, format: Format, part: usize) -> Result<(), Error> {
        let (made, frames) = send::frames(cx.compute, &self.show.source, format, PARTS[part])?;
        self.format = format;
        self.part = part;
        self.made = made;
        self.frames = frames;
        self.since_ms = cx.view.clock.now_ms;
        Ok(())
    }

    /// The pace: a frame every `SPEEDS[i]` ms. Returns the pace in ms for the settings to keep.
    pub fn speed(&mut self, i: usize, now_ms: u64) -> Option<u32> {
        let ms = *SPEEDS.get(i)?;
        self.speed = i;
        self.since_ms = now_ms;
        u32::try_from(ms).ok()
    }

    /// The formats offered: Specter's numbered parts carry text alone; a secret's view is UR
    /// alone; a one-code view has no choice.
    pub fn formats(&self) -> Vec<Format> {
        if self.show.one_code || self.show.secret {
            return Vec::new();
        }
        Format::ALL
            .into_iter()
            .filter(|f| *f != Format::Parts || self.show.source.is_text())
            .collect()
    }

    /// The format the codes are shown in.
    pub fn format_now(&self) -> Format {
        self.format
    }

    /// The part shown, among the codes of a set.
    pub fn part_now(&self) -> usize {
        self.part
    }

    /// The pace the codes change at, as a place in the list of paces.
    pub fn speed_now(&self) -> usize {
        self.speed
    }

    /// Whether the content is shown as one code.
    pub fn one_code(&self) -> bool {
        self.show.one_code
    }

    /// Whether whoever scans the code can use it.
    pub fn secret(&self) -> bool {
        self.show.secret
    }

    /// The title shown over the code.
    pub fn title(&self) -> &Title {
        &self.show.title
    }

    /// The caution shown with the code, if any.
    pub fn caution(&self) -> Option<&Text> {
        self.show.caution.as_ref()
    }

    /// The whole text the codes hold, if shown.
    pub fn whole(&self) -> Option<&Text> {
        self.show.whole.as_ref()
    }

    /// What the codes were made of.
    pub fn made(&self) -> Made {
        self.made
    }

    /// The number of codes made.
    pub fn count(&self) -> usize {
        self.frames.len()
    }

    /// The frame on show at `now_ms`: each is up for the pace, in turn, the first from when the
    /// view was made.
    pub fn frame_at(&self, now_ms: u64) -> usize {
        let n = self.frames.len().max(1) as u64;
        let each = SPEEDS.get(self.speed).copied().unwrap_or(SPEEDS[0]).max(1);
        usize::try_from((now_ms.saturating_sub(self.since_ms) / each) % n).unwrap_or(0)
    }

    /// When the next frame goes up, after the one on show at `now_ms`; none for a single code.
    pub fn next_at(&self, now_ms: u64) -> Option<u64> {
        if self.frames.len() < 2 {
            return None;
        }
        let each = SPEEDS.get(self.speed).copied().unwrap_or(SPEEDS[0]).max(1);
        let shown = now_ms.saturating_sub(self.since_ms) / each;
        Some(self.since_ms + (shown + 1) * each)
    }

    /// The code at this place, if there is one.
    pub fn code(&self, i: usize) -> Option<&faraday_codec::qr::QrMatrix> {
        self.frames.get(i)
    }

    /// Whether the view's code is kept as a picture (`main`'s `offers_png`): one static code of
    /// public content whose opener gives the picture's words: the descriptor of a wallet the
    /// session holds (not a silent payments wallet's, whose descriptor is its address) and a
    /// Lightning node's id and a silent payments address. A lookup.
    pub fn offers_png(&self, view: &View<'_>) -> bool {
        self.wallet(view).is_some() || self.public_picture().is_some()
    }

    /// The picture its opener words, or a node id's or a silent payments address's: the view's
    /// one public code.
    fn public_picture(&self) -> Option<crate::words::Picture> {
        if self.show.secret || self.frames.len() != 1 {
            return None;
        }
        if let (Title::Made(title), Some((name, lines))) = (&self.show.title, &self.show.picture) {
            return Some(crate::words::Picture {
                name: name.clone(),
                title: title.clone(),
                lines: lines.clone(),
            });
        }
        let Source::Text(text) = &self.show.source else {
            return None;
        };
        match self.show.title {
            Title::Of(CodeOf::NodeId(kind)) => {
                Some(crate::words::node_picture(kind, text.as_str(), &EN))
            }
            Title::Of(CodeOf::SilentAddress(fp)) => Some(crate::words::silent_picture(fp, &EN)),
            Title::Of(CodeOf::SilentRecord(fp)) => {
                Some(crate::words::silent_record_picture(fp, &EN))
            }
            _ => None,
        }
    }

    /// The wallet whose descriptor the view's one public code is, where it offers a picture.
    fn wallet<'v>(&self, view: &'v View<'_>) -> Option<&'v WalletView> {
        if self.show.secret || self.frames.len() != 1 {
            return None;
        }
        match self.show.title {
            Title::Of(CodeOf::Descriptor(id)) => view
                .session
                .wallet(id)
                .filter(|w| w.policy.silent().is_none()),
            Title::Of(
                CodeOf::Address
                | CodeOf::PublicKey
                | CodeOf::ExtendedKey
                | CodeOf::NodeId(_)
                | CodeOf::SilentAddress(_)
                | CodeOf::SilentRecord(_)
                | CodeOf::SilentDns(_)
                | CodeOf::Transaction
                | CodeOf::FinishedTransaction
                | CodeOf::SignedPsbt
                | CodeOf::NextPsbt
                | CodeOf::Message
                | CodeOf::SentText,
            )
            | Title::Made(_) => None,
        }
    }

    /// The words of the picture the view offers. A wallet's descriptor's says first what the sheet
    /// cautions, as `main`'s does.
    pub(crate) fn picture(&self, view: &View<'_>) -> Option<crate::words::Picture> {
        if let Some(p) = self.public_picture() {
            return Some(p);
        }
        let mut p = crate::words::descriptor_picture(self.wallet(view)?, &EN);
        if let Some(caution) = self.caution() {
            p.lines.insert(0, caution.clone());
        }
        Some(p)
    }

    /// Costs what `labelled_png` costs. The code on show as a labelled picture, its file's name
    /// and bytes, where the view offers one ([`QrView::offers_png`]).
    pub fn png(&self, cx: &Ctx<'_>) -> Option<(Text, Bytes)> {
        let p = self.picture(&cx.view)?;
        let code = self.frames.first()?;
        let lines: Vec<&str> = p.lines.iter().map(Text::as_str).collect();
        let bytes = faraday_organisms::labelled_png(cx.compute, code, &p.title, &lines);
        Some((p.name, bytes))
    }
}

/// Why the sender made no codes, as a note holds it.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum Fault {
    /// The content is too large for BBQr.
    TooLargeForBbqr,
    /// The code could not be made.
    Code,
    /// The file envelope was refused.
    Envelope(Enveloped),
}

/// Why a Faraday file envelope was refused.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum Enveloped {
    /// The file is empty or too large.
    Size,
    /// The kind is not one Faraday writes.
    Kind,
    /// The name is not 1 to 128 letters, digits, dots, hyphens or underscores.
    Name,
    /// The envelope is over BBQr's size limit.
    TooLarge,
    /// It is not a Faraday file envelope.
    NotEnvelope,
    /// The envelope has no name.
    NoName,
    /// The envelope has no kind.
    NoKind,
    /// The envelope has no data.
    NoData,
    /// The envelope's data is not base64.
    NotBase64,
    /// The envelope's size, hash or fields do not match its file.
    Mismatch,
}

impl From<Error> for Fault {
    fn from(e: Error) -> Fault {
        use faraday_qr::envelope::Error as E;
        match e {
            Error::TooLargeForBbqr => Fault::TooLargeForBbqr,
            Error::Code => Fault::Code,
            Error::Envelope(e) => Fault::Envelope(match e {
                E::Size => Enveloped::Size,
                E::Kind => Enveloped::Kind,
                E::Name => Enveloped::Name,
                E::TooLarge => Enveloped::TooLarge,
                E::NotEnvelope => Enveloped::NotEnvelope,
                E::NoName => Enveloped::NoName,
                E::NoKind => Enveloped::NoKind,
                E::NoData => Enveloped::NoData,
                E::NotBase64 => Enveloped::NotBase64,
                E::Mismatch => Enveloped::Mismatch,
            }),
        }
    }
}
