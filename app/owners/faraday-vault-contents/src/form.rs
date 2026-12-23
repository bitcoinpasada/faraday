//! The form of an entry, a note or a vault's name, and the Trim dialog: what is typed and where.
//! A typed secret (a password, an entry's notes, a TOTP secret, a note's text) is held and
//! filtered by `pass_field` alone and never copied but into the `Edit` that saves it; a title, a
//! username, a URL and a name are public and are the text-field part's. `main`'s `Form`
//! (`vault/area.rs:2301-2320`) and `vault_form` (`vault/mod.rs:1917-1978`).

use faraday_crypto::Zeroizing;
use faraday_kernel::{AtLock, Ctx, Holds};
use faraday_keys::session::Reveal;
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_pass_field::{By, Kind, Msg as PassMsg, State as PassField, Which};
use faraday_port::event::Key;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::records::{field, kind};

use crate::edit::{Edit, Refused, part_of};

/// A public field's text: the text-field part's, so a caret, a selection and a delete are the
/// part's.
pub(crate) type TextField = faraday_text_field::State;

fn plain(text: &str) -> TextField {
    TextField::filled(faraday_text_field::Rules::secret(), text)
}

/// What one field holds: public text, or a typed secret.
pub(crate) enum Slot {
    Plain(TextField),
    Secret(PassField),
}

pub(crate) struct FormField {
    pub(crate) number: u8,
    pub(crate) slot: Slot,
}

/// The form up over a vault's page.
pub(crate) struct Form {
    pub(crate) vault: VaultId,
    /// The record type; `kind::SLOT_LABEL` for the vault's name.
    pub(crate) kind: u8,
    /// The record being edited, by place; `None` adds one.
    pub(crate) record: Option<usize>,
    /// The vault's version when the form opened: `record` is a place, good only in that version.
    pub(crate) version: u64,
    pub(crate) fields: Vec<FormField>,
    /// Something was typed in it, or a setup code read into it, since it opened.
    pub(crate) typed: bool,
    /// The field typing goes to.
    pub(crate) focus: usize,
    /// Why the last Save was refused; the form stays.
    pub(crate) error: Option<Refused>,
    /// A Save is with the vault owner and has not been answered.
    pub(crate) saving: bool,
    /// After a Save refused for want of memory: what a copy needs and what this computer has free
    /// when it says (`main`'s `short_text`), MiB.
    pub(crate) memory: Option<Memory>,
}

/// What a Save short of memory needs and what is free, MiB.
pub(crate) struct Memory {
    pub(crate) need: u32,
    pub(crate) free: Option<u32>,
}

/// What a key typed into a form came to.
pub(crate) enum Typed {
    Nothing,
    /// Enter on the last field.
    Save,
    /// Escape.
    Cancel,
}

/// The fields a record of type `k` is typed in, and whether each is a secret.
fn shape(k: u8) -> &'static [(u8, bool)] {
    match k {
        kind::ENTRY => &[
            (field::TITLE, false),
            (field::USERNAME, false),
            (field::PASSWORD, true),
            (field::URL, false),
            (field::NOTES, true),
            (field::TOTP, true),
        ],
        kind::NOTE => &[(field::NOTE, true)],
        kind::SLOT_LABEL => &[(field::LABEL, false)],
        _ => &[],
    }
}

impl Form {
    /// A form for a record of type `k`, filled from record `record` of the vault where it is
    /// edited. Costs a reveal of each secret field it fills. `None` for a type no form is made
    /// for (`vault_form` returns for any but an entry or a note).
    pub(crate) fn open(
        store: &OpenVaults,
        vault: VaultId,
        k: u8,
        record: Option<usize>,
        cx: &Ctx<'_>,
    ) -> Option<Form> {
        let rows = shape(k);
        if rows.is_empty() {
            return None;
        }
        let existing = record.and_then(|i| store.records(vault).get(i));
        let mut fields = Vec::new();
        for (number, secret) in rows {
            let slot = if *secret {
                let mut pass = PassField::new(Kind::Item, faraday_pass_field::Where::VaultItem);
                if let (Some(i), Some(part)) =
                    (record.filter(|_| existing.is_some()), part_of(k, *number))
                {
                    // A secret goes into the form only to be edited.
                    let text =
                        store.reveal(cx.compute, vault, i, *number, Reveal::VaultEntry(part));
                    if !text.is_empty() {
                        let _ = faraday_pass_field::update(
                            &mut pass,
                            PassMsg::FillFirst(SecretText::of(&text)),
                            cx,
                        );
                    }
                }
                Slot::Secret(pass)
            } else {
                Slot::Plain(plain(
                    existing
                        .and_then(|r| r.public_text(*number))
                        .unwrap_or_default(),
                ))
            };
            fields.push(FormField {
                number: *number,
                slot,
            });
        }
        Some(Form {
            vault,
            kind: k,
            record: record.filter(|_| existing.is_some()),
            version: store.version(vault),
            fields,
            typed: false,
            focus: 0,
            error: None,
            saving: false,
            memory: None,
        })
    }

    /// A TOTP setup code the camera read, into a new entry's form: the code in the TOTP secret
    /// field, and the issuer and the account its label names in the title and username fields
    /// where nothing is typed yet.
    pub(crate) fn fill_setup(&mut self, code: SecretText, cx: &Ctx<'_>) {
        let names = faraday_vault::entries::otpauth_names(code.as_str());
        self.typed = true;
        for f in &mut self.fields {
            match (&mut f.slot, f.number) {
                (Slot::Plain(t), field::TITLE) if t.is_empty() => {
                    if let Some((title, _)) = &names {
                        *t = plain(title.as_str());
                    }
                }
                (Slot::Plain(t), field::USERNAME) if t.is_empty() => {
                    if let Some((_, account)) = &names {
                        *t = plain(account.as_str());
                    }
                }
                (Slot::Secret(pass), field::TOTP) => {
                    let _ = faraday_pass_field::update(
                        pass,
                        PassMsg::FillFirst(SecretText::of(code.as_str())),
                        cx,
                    );
                }
                _ => {}
            }
        }
    }

    /// Whether the vault changed since the form opened over a record, whose place may now be
    /// another's. A name's form uses no place: the vault has one name.
    pub(crate) fn stale(&self, store: &OpenVaults) -> bool {
        self.holds_secrets() && self.record.is_some() && self.version != store.version(self.vault)
    }

    /// Whether what is typed in it is secret: an entry's or a note's form. A name is not.
    pub(crate) fn holds_secrets(&self) -> bool {
        self.kind != kind::SLOT_LABEL
    }

    /// Whether giving the form up would lose what a person gave it.
    pub(crate) fn in_use(&self) -> bool {
        self.record.is_some()
            || self.fields.iter().any(|f| match &f.slot {
                Slot::Plain(t) => !t.is_empty(),
                Slot::Secret(p) => p.holds_any(),
            })
    }

    /// Every secret field's eye is open.
    pub(crate) fn eye_open(&self) -> bool {
        self.fields
            .iter()
            .any(|f| matches!(&f.slot, Slot::Secret(p) if p.shown()))
    }

    /// The eye of every secret field, open or shut together.
    pub(crate) fn toggle_eye(&mut self, cx: &Ctx<'_>) {
        let open = self.eye_open();
        for f in &mut self.fields {
            if let Slot::Secret(p) = &mut f.slot
                && p.shown() == open
            {
                let _ = faraday_pass_field::update(
                    p,
                    PassMsg::Press(faraday_pass_field::Press::Eye),
                    cx,
                );
            }
        }
    }

    /// Whether the focused field is multiline: a note's text, an entry's Notes.
    fn multiline(&self) -> bool {
        self.fields.get(self.focus).is_some_and(|f| {
            (self.kind == kind::NOTE && f.number == field::NOTE)
                || (self.kind == kind::ENTRY && f.number == field::NOTES)
        })
    }

    /// One key into the focused field. Tab and Shift-Tab move; Enter moves, and on the last field
    /// saves; Escape gives the form up. A field of a secret takes its characters by `pass_field`'s
    /// own rule, a public one any non-control character.
    pub(crate) fn key(&mut self, key: Key, stick: bool, cx: &Ctx<'_>) -> Typed {
        let last = self.fields.len().saturating_sub(1);
        match key {
            Key::Tab => {
                self.focus = (self.focus + 1).min(last);
                return Typed::Nothing;
            }
            Key::BackTab => {
                self.focus = self.focus.saturating_sub(1);
                return Typed::Nothing;
            }
            Key::Escape => return Typed::Cancel,
            // Enter in a note's text and an entry's notes types a line break; Save is the button.
            Key::Enter if !stick && !self.multiline() => {
                if self.focus >= last {
                    return Typed::Save;
                }
                self.focus += 1;
                return Typed::Nothing;
            }
            _ => {}
        }
        let secret = self.holds_secrets();
        let multiline = self.multiline();
        let Some(f) = self.fields.get_mut(self.focus) else {
            return Typed::Nothing;
        };
        match &mut f.slot {
            Slot::Secret(p) => {
                // Only a multiline field takes a line break; no other field is sent one.
                let key = match key {
                    Key::Enter if multiline => Key::Char('\n'),
                    Key::Char('\n') if !multiline => return Typed::Nothing,
                    k => k,
                };
                let _ = faraday_pass_field::update(p, PassMsg::Key(key, By::Hardware), cx);
                self.typed |= p.last() == faraday_pass_field::Last::Typed;
            }
            // With a stick attached no field of an entry or note takes typing (`stick::refuses`).
            Slot::Plain(_) if stick && secret => {}
            Slot::Plain(text) => {
                let _ = faraday_text_field::update(text, faraday_text_field::Msg::Key(key), cx);
                self.typed |= text.last() == faraday_text_field::Last::Typed;
            }
        }
        Typed::Nothing
    }

    /// The form as an edit. Costs a copy of each typed secret into bytes that wipe when dropped;
    /// the form keeps its own until it closes.
    pub(crate) fn edit(&self) -> Edit {
        if self.kind == kind::SLOT_LABEL {
            let name = match self.fields.first().map(|f| &f.slot) {
                Some(Slot::Plain(t)) => Text::of(t.secret().as_str()),
                _ => Text::new(),
            };
            return Edit::Rename(name);
        }
        let fields = self
            .fields
            .iter()
            .map(|f| {
                let bytes = match &f.slot {
                    Slot::Plain(t) => t.secret().as_str().as_bytes().to_vec(),
                    Slot::Secret(p) => p.secret().as_str().as_bytes().to_vec(),
                };
                (f.number, Zeroizing::new(bytes))
            })
            .collect();
        Edit::Form {
            at: self.record,
            version: self.version,
            kind: self.kind,
            fields,
        }
    }

    /// Everything typed is wiped.
    pub(crate) fn wipe(&mut self, cx: Option<&Ctx<'_>>) {
        for f in &mut self.fields {
            match (&mut f.slot, cx) {
                (Slot::Secret(p), Some(cx)) => {
                    let _ = faraday_pass_field::update(p, PassMsg::Clear, cx);
                }
                (Slot::Secret(p), None) => AtLock::at_lock(p),
                (Slot::Plain(t), _) => AtLock::at_lock(t),
            }
        }
    }

    /// The field takes `Which::First`'s view; kept here so `present` names no part.
    pub(crate) const WHICH: Which = Which::First;
}

/// The dialog that asks before a seed's codex32 set or BIP-85 origin is taken off (`trim.rs`).
/// The press waits at it for the vault to be at the version it was asked at.
pub(crate) struct Trim {
    pub(crate) vault: VaultId,
    pub(crate) record: usize,
    /// `field::KEY_CODEX32` or `field::KEY_CHILD`.
    pub(crate) field: u8,
    pub(crate) version: u64,
}

/// What the page holds of an edit under way: the form, the Trim dialog.
#[derive(Default)]
pub(crate) struct Forms {
    pub(crate) form: Option<Form>,
    pub(crate) trim: Option<Trim>,
    /// A form went with something typed in it, by neither its Save nor its Cancel: said once, at
    /// the end of the message or notice that took it.
    pub(crate) lost: bool,
}

impl Forms {
    /// Whether the form holds any typed secret.
    fn typed(&self) -> bool {
        self.form.as_ref().is_some_and(|f| {
            f.fields
                .iter()
                .any(|x| matches!(&x.slot, Slot::Secret(p) if p.holds_any()))
        })
    }

    /// The form is given up, with what was typed in it.
    pub(crate) fn close_form(&mut self, cx: Option<&Ctx<'_>>) {
        if let Some(mut f) = self.form.take() {
            f.wipe(cx);
        }
    }

    pub(crate) fn drop_all(&mut self) {
        self.close_form(None);
        self.trim = None;
    }
}

impl AtLock for Forms {
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self.typed(),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    /// The eyes close; what was typed stays.
    fn hide(&mut self) {
        if let Some(f) = self.form.as_mut() {
            for x in &mut f.fields {
                if let Slot::Secret(p) = &mut x.slot {
                    AtLock::hide(p);
                }
            }
        }
    }

    /// The passphrase fields empty; a kept entry's other fields stay as they were edited, as in
    /// `main`, which only took the typing off them: they hold what is in the vault.
    fn stick_arrived(&mut self) {
        if let Some(f) = self.form.as_mut() {
            for x in &mut f.fields {
                if let Slot::Secret(p) = &mut x.slot {
                    AtLock::stick_arrived(p);
                }
            }
        }
    }

    fn at_lock(&mut self) {
        self.drop_all();
    }
}
