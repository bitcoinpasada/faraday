//! The lines being typed back against the certificate. Each line lives in `faraday-keys`' restore
//! set from the moment it is checked; the line being typed is transient input, wiped when it is
//! handed in and at a lock.

use faraday_kernel::{AtLock, Ctx, Holds, Wiped};
use faraday_keys::gpg::{Restore, Restored};
use faraday_pgp::{Certificate, fingerprint_text};
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_text_field::{Msg as FieldMsg, Rules, State as Field};

use crate::fault::Fault;

/// The bytes a line holds at paperkey's default width.
const LINE_BYTES: usize = 22;

/// An empty line to type: the text-field part's field, so the caret, the selection, Delete and a
/// press that places the caret are the part's.
fn fresh() -> Field {
    Field::new(Rules::secret())
}

/// The hex digits after a line's colon, or in all of it without one.
fn digits(typed: &str) -> usize {
    let rest = typed.split_once(':').map_or(typed, |(_, r)| r);
    rest.chars().filter(char::is_ascii_hexdigit).count()
}

/// One restore under way. Never `Clone`, never printed: the lines are secret.
#[derive(AtLock)]
pub struct Live {
    /// The key it restores.
    #[lock(public)]
    fingerprint: [u8; 20],
    /// The key's first user ID.
    #[lock(public)]
    user_id: Text,
    /// The lines checked: they stay as a stick arrives, where the line being typed goes.
    #[lock(kept)]
    set: Wiped<Restore>,
    /// The line being typed.
    #[lock(typed)]
    typed: Field,
    /// Why the line typed was not taken.
    #[lock(public)]
    error: Option<Fault>,
    /// Why the key was not restored.
    #[lock(public)]
    refused: Option<Fault>,
    /// The fingerprint line 1 names, in groups of four, once it is checked: public.
    #[lock(public)]
    named: Option<Text>,
    /// The camera was asked for this restore's paperkey code and has not answered. Part of the
    /// restore, so that it ends with it: Left, a new restore and a lock drop the ask.
    #[lock(public)]
    scanning: bool,
    /// The signatures by other keys the key made set aside, said once it is kept.
    #[lock(public)]
    set_aside: usize,
}

impl Live {
    /// Costs a SHA-1 of each key. The restore of the key `file` is the public key of, none typed.
    pub fn new(file: &[u8]) -> Result<Live, Fault> {
        let cert = Certificate::read(file).map_err(|r| Fault::of(&r))?;
        Ok(Live {
            fingerprint: cert.fingerprint(),
            user_id: cert
                .user_ids()
                .first()
                .map(Text::duplicate)
                .unwrap_or_default(),
            set: Wiped::new(
                Restore::new(cert),
                |s| Holds::secret(s.checked() > 0),
                Restore::wipe,
            ),
            typed: fresh(),
            error: None,
            refused: None,
            named: None,
            scanning: false,
            set_aside: 0,
        })
    }

    /// The key it restores.
    #[must_use]
    pub fn fingerprint(&self) -> &[u8; 20] {
        &self.fingerprint
    }

    /// The key's first user ID.
    #[must_use]
    pub fn user_id(&self) -> &Text {
        &self.user_id
    }

    /// The fingerprint line 1 names, in groups of four, once it is checked.
    #[must_use]
    pub fn named(&self) -> Option<&Text> {
        self.named.as_ref()
    }

    /// The line being typed, as its field draws it.
    #[must_use]
    pub fn line(&self) -> faraday_text_field::Read<'_> {
        self.typed.read(0)
    }

    /// Why the line typed was not taken.
    #[must_use]
    pub fn error(&self) -> Option<&Fault> {
        self.error.as_ref()
    }

    /// Why the key was not restored.
    #[must_use]
    pub fn refused(&self) -> Option<&Fault> {
        self.refused.as_ref()
    }

    /// The key was not restored, or not kept, and why.
    pub fn refuse(&mut self, why: Fault) {
        self.refused = Some(why);
    }

    /// The signatures by other keys the key made set aside.
    #[must_use]
    pub fn set_aside(&self) -> usize {
        self.set_aside
    }

    /// The camera is asked for the paperkey's code.
    pub fn ask_code(&mut self) {
        self.scanning = true;
    }

    /// Whether the code that came was asked for here; it answers the ask.
    pub fn code_asked(&mut self) -> bool {
        core::mem::take(&mut self.scanning)
    }

    /// A press in the line: its caret goes where the press placed it.
    pub fn place(&mut self, at: faraday_text_field::Press, cx: &Ctx<'_>) {
        let _ = faraday_text_field::update(&mut self.typed, FieldMsg::Press(at), cx);
    }

    /// The number of the line being typed.
    #[must_use]
    pub fn next(&self) -> u32 {
        self.set.next()
    }

    /// The lines checked, the CRC line included.
    #[must_use]
    pub fn checked(&self) -> usize {
        self.set.checked()
    }

    /// How many lines the paperkey has, once the lengths are read.
    #[must_use]
    pub fn lines(&self) -> Option<usize> {
        self.set.lines()
    }

    /// Every line is checked.
    #[must_use]
    pub fn complete(&self) -> bool {
        self.set.complete()
    }

    fn sync_named(&mut self) {
        self.named = self.set.fingerprints().first().map(fingerprint_text);
    }

    /// The bytes this line holds when it is whole: 22, fewer for the last data line, none for
    /// the CRC line, once the lengths say.
    fn expected(&self) -> usize {
        self.set.left().map_or(LINE_BYTES, |l| l.min(LINE_BYTES))
    }

    /// A key typed in the line. A character is a hex digit, a space or the one colon, shown in
    /// capitals; any other is refused and the line kept. A line whole and right ends by itself.
    /// Enter hands the line in; every other key is the text-field part's.
    pub fn key(&mut self, key: Key, cx: &Ctx<'_>) {
        match key {
            Key::Char(c) if c.is_control() => {}
            Key::Char(c) => self.push(c, cx),
            Key::Enter => self.hand_in(false),
            k => {
                let _ = faraday_text_field::update(&mut self.typed, FieldMsg::Key(k), cx);
                if matches!(k, Key::Backspace | Key::Delete) {
                    self.error = None;
                }
            }
        }
    }

    fn push(&mut self, c: char, cx: &Ctx<'_>) {
        if self.set.complete() {
            return;
        }
        if !(c.is_ascii_hexdigit() || c == ' ' || c == ':')
            || (c == ':' && self.typed.secret().as_str().contains(':'))
        {
            self.error = Some(Fault::Chars);
            return;
        }
        let key = Key::Char(c.to_ascii_uppercase());
        let _ = faraday_text_field::update(&mut self.typed, FieldMsg::Key(key), cx);
        self.error = None;
        if c.is_ascii_hexdigit() && digits(self.typed.secret().as_str()) == 2 * self.expected() + 6
        {
            self.hand_in(true);
        }
    }

    /// The line handed to the restore set: taken and cleared, or kept with why. `quiet` is a line
    /// that ended by itself: a CRC that does not match then only means the line runs on.
    pub fn hand_in(&mut self, quiet: bool) {
        let n = self.set.next();
        if self.typed.secret().as_str().trim().is_empty() {
            return;
        }
        match self.set.line(n, self.typed.secret().as_str()) {
            Ok(()) => {
                self.typed = fresh();
                self.error = None;
                self.sync_named();
            }
            Err(faraday_keys::gpg::LineRefused::Line(faraday_keys::gpg::LineError::Crc))
                if quiet => {}
            Err(e) => self.error = Some(Fault::of_line(n, &e)),
        }
    }

    /// Costs a CRC-24 over each line and over the whole. A paperkey read from a code: every
    /// line taken at once in place of those typed, or why not, those typed kept.
    pub fn code(&mut self, bytes: &[u8]) {
        match self.set.paperkey_code(bytes) {
            Ok(()) => {
                self.sync_named();
                self.typed = fresh();
                self.error = None;
                self.refused = None;
            }
            Err(e) => self.error = Some(Fault::of_code(&e)),
        }
    }

    /// Line `n` and those after it cleared, to be typed again.
    pub fn again(&mut self, n: u32) {
        self.set.again(n);
        self.sync_named();
        self.typed = fresh();
        self.error = None;
        self.refused = None;
    }

    /// Every line forgotten: a lock's.
    pub fn wipe(&mut self) {
        self.set.wipe();
        self.named = None;
        self.typed = fresh();
        self.error = None;
        self.refused = None;
        self.scanning = false;
    }

    /// Costs what `Restore::finish` costs. The key restored by `make` (which is given the set
    /// and the compute handle: `|set| set.finish(cx.compute)`), or why not, said under the button.
    pub fn finish(
        &mut self,
        make: impl FnOnce(&Restore) -> Result<Restored, faraday_pgp::Refusal>,
    ) -> Option<Restored> {
        match make(&self.set) {
            Ok(r) => {
                self.refused = None;
                self.set_aside = r.set_aside;
                Some(r)
            }
            Err(e) => {
                self.refused = Some(Fault::of(&e));
                None
            }
        }
    }
}
