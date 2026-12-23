use faraday_kernel::{FileId, Message, Public, ScanFor, Ticket};
use faraday_port::AskId;
use faraday_port::bytes::Bytes;
use faraday_port::camera;
use faraday_port::event::CameraFact;
use faraday_present::Pressed;
use faraday_scan_part::{Gone, Kind};

use crate::QrShow;
use faraday_text::Text;
use faraday_text::secret::SecretText;

#[derive(Message)]
/// What the feature's `update` takes.
pub enum Msg {
    /// A press on one of the sheet's controls.
    Press(Press),
    /// A parent asks for a thing to be shown as a QR code. Withheld: it may be a secret.
    #[withheld]
    Show(QrShow),
    /// The QR sheet `Show` asked for, after the hide it sent went to every feature: a code on the
    /// screen is the only secret on it (F349). Withheld: it may be a secret.
    #[withheld]
    Shown(QrShow),
    /// Files' Show as QR, on a file of the Outbox: its bytes are read and shown.
    File(FileId),
    /// The session's answer to that read, with the ticket of the ask and the file: none where the
    /// file went. Withheld: the file may hold a secret.
    #[withheld]
    FileRead(Ticket, FileId, Option<Bytes>),
    /// The pace chosen on the Qr sheet is kept in the settings.
    Saved,
    /// The Outbox's answer to the code's picture put there under this name: taken or not.
    Written(Text, bool),
    /// A parent asks for a scan of this kind: the scan asks the camera to come on.
    Ask(ScanFor),
    /// A parent shows what a code held, read as this kind, as the read card with the camera never
    /// asked (the contents of a Krux code opened elsewhere that have no place there), with what
    /// the parent knows around it. Scan again goes on as this ask. Withheld: it may be a secret.
    #[withheld]
    Held(ScanFor, Kind, Bytes, Beside),
    /// The parent's answer to `Out::Card`, with its ticket: the code comes back with what the
    /// parent knows around it, and stands on the read card. One of a scan that ended since is
    /// dropped, and wiped. Withheld: it may be a secret.
    #[withheld]
    Card(Ticket, faraday_scan_part::Whole, Beside),
    /// The answer to `Out::Way` with this ticket: the flow the way leads to took the code, and the
    /// scan ends. Nothing else ends it by a way over. One of a scan that ended since is dropped.
    WayTaken(Ticket),
    /// The other answer: the flow did not take the code, and whoever refused it has said why. The
    /// card stays, with the code.
    WayRefused(Ticket),
    /// The wallet description Home's Scan read was not loaded, and why, in words: the scan opens
    /// again for this ask, with the line saying so and the camera on for the next code (F356 point
    /// 9).
    Refused(ScanFor, faraday_text::Text),
    /// The asker's line under the picture while its scan is open (Transfer's Receive: what was
    /// saved), until the next code is read.
    Say(faraday_scan_part::Receive),
    /// The page the sidebar's scan stands beside was left: a scan in the pane ends.
    PaneLeft,
    /// The text the camera's decoder read, and what it is: it goes to the parent, and the camera
    /// goes off.
    #[withheld]
    Read(Kind, SecretText),
    /// The camera's answer to the ask of this ticket: the stream the scan reads from here on, or
    /// why it gives none. One to an ask the scan has made again since is dropped; a stream that
    /// comes with no ask waiting goes up as `Out::Late`.
    #[withheld]
    Answered(Ticket, Result<AskId, camera::Failure>),
    /// The camera gives the scan no frames, or another holder took it: the scan's camera is off
    /// and the sheet stays with Paste and Cancel.
    Unstarted(camera::Failure),
    /// The scan's stream ended without being asked to (`CameraFact::Ended`): its camera is off as
    /// it is when it does not start. Another stream's end is dropped.
    Ended {
        /// The stream that ended.
        stream: AskId,
        /// Why it ended.
        why: camera::Failure,
    },
    /// One code the scanner read in a stream, as its bytes. A code of another stream, or one
    /// that comes when no scan is open, is dropped. Withheld: it may be a seed.
    #[withheld]
    Code {
        /// The stream the code was read in.
        stream: AskId,
        /// The code's bytes.
        code: Bytes,
    },
    /// The clipboard's answer to Paste, of the ticket that asked: the text, or why there is none.
    #[withheld]
    Pasted(Ticket, Result<SecretText, faraday_port::Failure>),
    /// What one scan pass of a stream saw of a code (`CameraFact::Seen`): it read, it looked at
    /// the whole frame, how fine the modules were and where the code's corners were, for the
    /// outline drawn over the picture.
    #[withheld]
    Pass {
        /// The stream the pass was of.
        stream: AskId,
        /// What the pass saw.
        seen: camera::QrSeen,
    },
    /// A frame of a stream, for the picture in the viewfinder. A frame of another stream, or one
    /// that comes when no scan is open, is dropped. Withheld: a frame may picture a seed.
    #[withheld]
    Frame {
        /// The stream the frame is of.
        stream: AskId,
        /// The frame: its size, its luma and its chroma where the camera gives one.
        frame: camera::CameraFrame,
    },
}

impl Press {
    /// Whether the press is a fact the frame or the pane lays (`Room`, `Covered`), not a person's
    /// press: it puts no menu away (`docs/SESSION-PANE.md`, the scan in the pane).
    #[must_use]
    pub fn is_laid(&self) -> bool {
        matches!(self, Press::Room(_) | Press::Covered)
    }
}

impl Msg {
    /// What a camera fact of the stream the scan holds is to the scan: a frame for the picture, a
    /// code read, a pass seen, the stream's end. The camera list is the facts', and is dropped.
    #[must_use]
    pub fn camera(fact: CameraFact) -> Option<Msg> {
        match fact {
            CameraFact::Code { stream, bytes } => Some(Msg::Code {
                stream,
                code: bytes,
            }),
            CameraFact::Seen { stream, seen } => Some(Msg::Pass { stream, seen }),
            CameraFact::Ended { stream, why } => Some(Msg::Ended { stream, why }),
            CameraFact::Frame { stream, frame } => Some(Msg::Frame { stream, frame }),
            CameraFact::Listed(_) => None,
        }
    }
}

impl From<Press> for Msg {
    fn from(press: Press) -> Msg {
        Msg::Press(press)
    }
}

/// What the parent knows around a code read, which no `View` tells the scan: the read card's ways
/// over depend on it (`docs/SCANNING.md` §5.3).
#[derive(Public, PartialEq, Eq, Default)]
pub struct Beside {
    /// The loaded wallet the PSBT spends from, by its name.
    pub spends_from: Option<Text>,
    /// The code is a PSBT of the spend under way.
    pub same_spend: bool,
    /// Sign a message has a wallet to offer.
    pub signs_messages: bool,
}

/// What the feature tells its parent.
#[derive(Message)]
pub enum Out {
    /// The camera on or off.
    Camera(bool),
    /// The camera came on for an ask the scan has ended since: the parent, who knows whether
    /// another child holds the camera now, turns it off where none does.
    Late,
    /// A code this scan does not take is to stand on the read card: the parent answers with what
    /// it knows around it (`Msg::Card`), by this ticket. The code goes with the ask and comes back
    /// with the answer. Withheld: it may be a secret.
    #[withheld]
    Card(Ticket, faraday_scan_part::Whole),
    /// The text a scan read, and what the one classifier read it as (`docs/SCANNING.md` §4.6),
    /// so the parent routes Home's Scan by it without reading the code again.
    #[withheld]
    Read(Kind, SecretText),
    /// A whole code the ask takes that is not UTF-8 (a raw Krux code, a binary PSBT), as its
    /// bytes and what it is.
    #[withheld]
    Code(Kind, Bytes),
    /// A whole file Transfer's Receive read, its parts together: the scan stays open for the next.
    #[withheld]
    Received(faraday_scan_part::Whole),
    /// A way over pressed on the read card, with a copy of the code. The parent answers with this
    /// ticket (`Msg::WayTaken`, `Msg::WayRefused`); until it does, and where it refuses, the card
    /// stands.
    #[withheld]
    Way(Ticket, Gone),
    /// Type the words instead, from a scan of a seed: the scan has ended as Cancel ends it and
    /// the area that asked chooses its way of typing the words.
    TypeWords,
    /// Practice's sample on the Krux code item's Scan my copy: the scan has ended, and the area
    /// that asked takes the code it made as the copy read.
    OwnCode,
    /// Cancel or Done: the scan ended with no answer, and the area that asked hears it (a
    /// sheet's own scanner stops waiting).
    Closed,
    /// A QR sheet is about to come up: every secret on show goes off the screen first.
    Hide,
}

/// What a press on this feature's page sends.
#[derive(Clone, PartialEq, Pressed)]
pub enum Press {
    /// The eye on the read card's unrecognised text.
    Eye,
    /// Way over `i` from the read card.
    Go(usize),
    /// Scan again, from the read card.
    Again,
    /// Cancel or Done: the scan ends and the camera goes off.
    Cancel,
    /// Type the words instead, on a scan of a seed: the scan ends as Cancel ends it and the area
    /// that asked goes on to its own way of typing them.
    WordsInstead,
    /// A QR view's format, as the nth of the formats offered.
    QrFormat(usize),
    /// A QR view's part size, as the nth of the sizes.
    QrPart(usize),
    /// A QR view's pace, as the nth of the paces.
    QrSpeed(usize),
    /// The QR view is put away.
    QrDone,
    /// The code on show is kept as a labelled picture in the Outbox.
    QrPng,
    /// Paste: the clipboard's text is read as a code (where the shell has a clipboard).
    Paste,
    /// Practice's Load sample PSBT on a Check a signer scanner: the scan ends with the sample as
    /// what it read; `true` is the pair signed elsewhere (`docs/MODES.md` §5.3).
    Sample(bool),
    /// Practice's Load sample Krux code on the Krux code item's Scan my copy: the scan ends, and
    /// the item takes the code it made as the copy read.
    OwnCode,
    /// The camera listed `n`th is the scan's camera, where more than one is listed.
    Camera(usize),
    /// The viewfinder takes the window (the button in its corner).
    Enlarge,
    /// The enlarged viewfinder goes back to its place.
    PutBack,
    /// A fact the frame lays: whether the page stood the session pane (`Laid::Room`). Where the
    /// scan stands in the pane and it does not any more (the window is now compact, or the page
    /// has none), the scan goes on in the sheet.
    Room(bool),
    /// A fact the pane's scan lays: another sheet came over the page. The scan in the pane ends
    /// (`docs/SESSION-PANE.md`).
    Covered,
}
