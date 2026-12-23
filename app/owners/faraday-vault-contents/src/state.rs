use faraday_codec::qr::QrMatrix;
use faraday_kernel::reveal::Reveal;
use faraday_kernel::{AtLock, Holds};
use faraday_keys::session::Part;
use faraday_keys::vault::VaultId;
use faraday_text::Text;
use faraday_text::secret::SecretText;
use faraday_vault::records::{field, kind};

use crate::code_row::Codes;
use crate::copy::{Copying, Locked};
use crate::export::Exports;
use crate::form::Forms;
use crate::key_file::KeyFiles;
use crate::load::{Load, PassSeeds, Run};
use crate::msg::Secret;
use crate::stick::Stick;
use faraday_pass_field::State as PassField;

/// Where a person is inside the vaults open: which vault, which kind, which item, what is typed
/// in the search box. Nothing here is a secret; a lock leaves none of it.
pub struct Place {
    /// The vaults open, in the order they opened, with the name each shows.
    pub(crate) each: Vec<(VaultId, Text)>,
    /// The open vaults whose copy is not the newest seen since power-on: the copy's seal count,
    /// the highest seen, and the vault whose backup plan records it, where one does.
    pub(crate) older: Vec<(VaultId, u64, u64, Option<Text>)>,
    /// The vault shown: an index of `each`.
    pub(crate) at: usize,
    /// The page is up.
    pub(crate) up: bool,
    /// Add began a key's backup flow from here: the leaving that follows keeps the page up, so
    /// Back from the flow shows the vault again (`main`'s trail).
    pub(crate) away: bool,
    /// The kind chosen, an index of `crate::kinds::KINDS`.
    pub(crate) category: usize,
    /// The record whose page is up, an index into the vault's records.
    pub(crate) item: Option<usize>,
    /// The search box's text, the text-field part's field, and whether typing goes to it.
    pub(crate) query: faraday_text_field::State,
    pub(crate) typing: bool,
    /// What a form, a prompt, a saving panel or a signing page puts over the item: while it is
    /// up no secret is on show (`area.rs:1258-1271`).
    pub(crate) aside: bool,
    /// Another page (the codes screen) is over this one: no secret is held until it is gone.
    pub(crate) covered: bool,
    /// Add's panel of what the session can save (a key or a wallet) is up in the kind shown.
    pub(crate) saving: bool,
    /// What costly work found about the shown vault's records, for the frame.
    pub(crate) found: Found,
}

impl Default for Place {
    fn default() -> Place {
        Place {
            each: Vec::new(),
            older: Vec::new(),
            at: 0,
            up: false,
            away: false,
            category: 0,
            item: None,
            query: faraday_text_field::State::new(faraday_text_field::Rules::public()),
            typing: false,
            aside: false,
            covered: false,
            saving: false,
            found: Found::default(),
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

/// The fingerprint, word count and master id (`faraday_keys::KeyId`, the passphrase applied) of
/// each key record of one vault at one version of it.
#[derive(Default)]
pub(crate) struct Found {
    pub(crate) vault: Option<(VaultId, u64)>,
    pub(crate) keys: Vec<(usize, Text, Option<usize>, [u8; 32])>,
    /// The key records that are seeds of a wallet of the same vault: they load with the wallet and
    /// have no setting of their own (F62).
    pub(crate) with_wallet: Vec<usize>,
    /// The key records whose words make a SeedQR: 12 or 24 words of the English list.
    pub(crate) seedqr: Vec<usize>,
    /// When each GPG key ends, Unix seconds; none for one that does not expire.
    pub(crate) gpg: Vec<(usize, Option<u64>)>,
    /// Each wallet record's policy as `WalletPolicy::same_text` gives it, to tell a wallet the
    /// session holds.
    pub(crate) same: Vec<(usize, Text)>,
}

impl Found {
    /// Whether the session holds record `i` of the vault at this version: a key record's master
    /// key, or a wallet record's wallet (the same policy). `None` where it is neither, or was not
    /// worked out for this version (`main`'s `session_key_of` and `vault_wallet_loaded`).
    pub(crate) fn held(
        &self,
        view: &faraday_kernel::View<'_>,
        (vault, version, i): (VaultId, u64, usize),
    ) -> Option<bool> {
        if self.vault != Some((vault, version)) {
            return None;
        }
        if let Some(k) = self.keys.iter().find(|k| k.0 == i) {
            return Some(view.session.keys().all().any(|s| s.id.0 == k.3));
        }
        let same = &self.same.iter().find(|w| w.0 == i)?.1;
        Some(
            view.session
                .wallets()
                .iter()
                .any(|w| w.policy.same_text().as_str() == same.as_str()),
        )
    }
}

impl Found {
    /// What was found for record `i`, only where it was found for this vault at this version.
    pub(crate) fn of(
        &self,
        vault: VaultId,
        version: u64,
        i: usize,
    ) -> Option<&(usize, Text, Option<usize>, [u8; 32])> {
        if self.vault != Some((vault, version)) {
            return None;
        }
        self.keys.iter().find(|k| k.0 == i)
    }
}

impl AtLock for Place {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: false,
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        *self = Place::default();
    }
}

/// One secret on show: the record it is of and which of its secrets, a flag and no text. The
/// text of a stored field is lent from the open vault each frame it is drawn
/// (`OpenVaults::lend`) and never kept. Only what costs work to make, a key's words, is worked
/// out once in `update` and held in `made` while shown, wiped when hidden (F195).
pub(crate) struct Shown {
    pub(crate) vault: VaultId,
    pub(crate) record: usize,
    pub(crate) which: Secret,
    pub(crate) made: Option<SecretText>,
}

/// The secrets on show, never more than the selected record's own.
pub struct Secrets {
    pub(crate) shown: Vec<Shown>,
    /// Show SeedQR's reveal part, keyed by the vault and the key record it is for.
    pub(crate) seedqr: Reveal<(VaultId, usize)>,
    /// The item's eyes (04 §12.6.6), keyed by the vault, the record and which of its secrets: open
    /// exactly while that secret is in `shown`. An eye's press asks the device check and the
    /// secret comes only on the answer to that ask (`main`'s `device_holds`).
    pub(crate) eyes: Reveal<(VaultId, usize, Secret)>,
    /// The notes' first lines, one ask for the page: until its answer a note's row reads "Note"
    /// and its length. Kept while another record is chosen; a hide over the page and another
    /// vault or kind close it.
    pub(crate) notes: Reveal<()>,
    /// The form's eye over text filled from a record (Edit): it opens the form's eye only on the
    /// answer to its own ask.
    pub(crate) form: Reveal<()>,
    /// The SeedQR made from that record's words at the answer, held only while the part is open;
    /// wiped as it drops.
    pub(crate) code: Option<((VaultId, usize), QrMatrix)>,
}

impl Default for Secrets {
    fn default() -> Secrets {
        Secrets {
            shown: Vec::new(),
            seedqr: Reveal::new(0),
            eyes: Reveal::new(1),
            notes: Reveal::new(2),
            form: Reveal::new(3),
            code: None,
        }
    }
}

impl Secrets {
    /// Whether any secret is on show.
    pub fn any(&self) -> bool {
        !self.shown.is_empty() || self.code.is_some()
    }

    /// The SeedQR of record `record` of `vault`, while it is on show.
    pub(crate) fn seedqr(&self, vault: VaultId, record: usize) -> Option<&QrMatrix> {
        self.code
            .as_ref()
            .filter(|(at, _)| *at == (vault, record) && self.seedqr.is_open(*at))
            .map(|(_, m)| m)
    }

    /// Whether this secret of this record is on show.
    pub(crate) fn is_shown(&self, vault: VaultId, record: usize, which: Secret) -> bool {
        self.shown
            .iter()
            .any(|s| s.vault == vault && s.record == record && s.which == which)
    }

    /// The text worked out for this secret, which only a key's words have.
    pub(crate) fn made(&self, vault: VaultId, record: usize, which: Secret) -> Option<&SecretText> {
        self.shown
            .iter()
            .find(|s| s.vault == vault && s.record == record && s.which == which)
            .and_then(|s| s.made.as_ref())
    }

    /// Every one hidden: each text and the SeedQR are wiped as they drop. The asks out stay, for
    /// the device check's own sheet hides the page while it asks.
    pub(crate) fn drop_all(&mut self) {
        self.shown.clear();
        self.eyes.hide();
        self.seedqr.hide();
        self.code = None;
    }

    /// Every one hidden and the asks of the eyes, Show SeedQR and the form dropped: an answer that
    /// comes later opens nothing. The notes' first lines stay as they are: they are the page's,
    /// not the record's (with none open, their ask goes too).
    pub(crate) fn forget(&mut self) {
        self.drop_all();
        self.eyes.forget();
        self.seedqr.forget();
        self.form.forget();
        if !self.notes.is_open(()) {
            self.notes.forget();
        }
    }

    /// The eye of `k` shut, its secret wiped as it drops; nothing is asked.
    pub(crate) fn shut(&mut self, k: (VaultId, usize, Secret)) {
        self.shown.retain(|s| (s.vault, s.record, s.which) != k);
        if self.eyes.is_open(k) {
            // A press on an open key closes it and asks nothing.
            let _ = self.eyes.press(k);
        }
    }
}

impl AtLock for Secrets {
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
        self.drop_all();
        self.notes.hide();
    }

    fn at_lock(&mut self) {
        self.forget();
        self.notes.forget();
    }
}

impl Secret {
    /// The field of a record of kind `k` this secret is, and the part a reveal names for it.
    pub(crate) fn of(self, k: u8) -> Option<(u8, Part)> {
        Some(match (k, self) {
            (kind::KEY, Secret::Words) => (field::KEY, Part::Words),
            (kind::KEY, Secret::Passphrase) => (field::KEY_PASSPHRASE, Part::Passphrase),
            (kind::PASSPHRASE, Secret::Passphrase) => (field::PASSPHRASE, Part::Passphrase),
            (kind::NOTE, Secret::Note) => (field::NOTE, Part::Note),
            (kind::ENTRY, Secret::Password) => (field::PASSWORD, Part::Password),
            (kind::ENTRY, Secret::EntryNotes) => (field::NOTES, Part::EntryNotes),
            (kind::ENTRY, Secret::Totp | Secret::TotpQr) => (field::TOTP, Part::Totp),
            _ => return None,
        })
    }
}

/// A passphrase being typed for a key record's load: the field, and the record it is for. Never
/// kept past the press that loads, or the page.
pub(crate) struct Prompt {
    pub(crate) pass: PassField,
    pub(crate) vault: VaultId,
    pub(crate) record: usize,
    /// The vault's version `record` is a place in: at another, nothing is loaded with it.
    pub(crate) version: u64,
    /// The key's master id, on its own page: it finds the key again where the records moved.
    pub(crate) key: Option<[u8; 32]>,
    /// Asked by the sheet of seeds for a wallet, not by a key's page: the page's changes do not
    /// drop it.
    pub(crate) for_wallet: bool,
}

/// Loading into the session: the Load sheet, the sheet of seeds with no passphrase, the
/// passphrase typed, and the load under way.
#[derive(Default)]
pub(crate) struct Loads {
    pub(crate) sheet: Option<Load>,
    /// The Load sheet was asked for by a page of another owner, and is drawn over that page.
    pub(crate) here: bool,
    pub(crate) pass_seeds: Option<PassSeeds>,
    pub(crate) prompt: Option<Prompt>,
    pub(crate) run: Option<Run>,
    /// The loads started so far: an answer of another is stale.
    pub(crate) n: u32,
}

impl Loads {
    /// The passphrase typed on a key's page is dropped, with what was typed in it (`main`'s
    /// `drop_prompt`): the records it names by place may have moved (a save, a copy). The sheet
    /// of seeds' own prompt stays.
    pub(crate) fn drop_prompt(&mut self) {
        if self.prompt.as_ref().is_some_and(|p| !p.for_wallet) {
            self.prompt = None;
        }
    }

    /// The records of vault `id` moved (a Delete, a Rename), or it closed: what names one of its
    /// records by place is dropped, and a load of another vault goes on. The sheet of seeds goes
    /// whole, with the passphrase typed on it, whichever vault's seed that is for: nothing typed
    /// is held where no page shows it (`main`'s `pass_seeds_close`).
    pub(crate) fn drop_vault(&mut self, id: VaultId) {
        if self.sheet.as_ref().is_some_and(|l| l.vault == id) {
            self.sheet = None;
        }
        if self
            .pass_seeds
            .as_ref()
            .is_some_and(|p| p.seeds.iter().any(|s| s.vault == id))
        {
            self.pass_seeds = None;
            self.prompt = self.prompt.take().filter(|p| !p.for_wallet);
        }
        if self.prompt.as_ref().is_some_and(|p| p.vault == id) {
            self.prompt = None;
        }
        if self.run.as_ref().is_some_and(|r| r.vault == id) {
            self.run = None;
        }
    }

    /// Another record, kind or vault is shown: a passphrase typed for a key's load stays, with
    /// what was typed in it, its eye closed; keys go to it only on that key's page again (A13).
    pub(crate) fn put_aside(&mut self) {
        AtLock::hide(self);
    }

    /// The page is left: the sheets and a load under way go (a job's answer will find none to
    /// answer); a passphrase typed for a key's load is kept, its eye closed, until a lock (A13).
    /// The sheet of seeds' own passphrase goes with its sheet.
    pub(crate) fn leave(&mut self) {
        let prompt = self.prompt.take().filter(|p| !p.for_wallet);
        self.drop_all();
        self.prompt = prompt;
        AtLock::hide(self);
    }

    /// Nothing of a load is kept, a job's answer will find none to answer.
    pub(crate) fn drop_all(&mut self) {
        let n = self.n;
        *self = Loads::default();
        self.n = n;
    }
}

impl AtLock for Loads {
    fn holds(&self) -> Holds {
        Holds {
            kept: false,
            typed: self
                .prompt
                .as_ref()
                .is_some_and(|p| AtLock::holds(&p.pass).typed),
            session: false,
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    /// The eye of a passphrase being typed closes; what was typed stays.
    fn hide(&mut self) {
        if let Some(p) = self.prompt.as_mut() {
            AtLock::hide(&mut p.pass);
        }
    }

    fn stick_arrived(&mut self) {
        if let Some(p) = self.prompt.as_mut() {
            AtLock::stick_arrived(&mut p.pass);
        }
    }

    fn at_lock(&mut self) {
        self.drop_all();
    }
}

/// What the contents page holds: where the person is, and the secrets on show. A lock wipes both.
#[derive(AtLock)]
pub struct State {
    #[lock(kept)]
    pub(crate) place: Place,
    #[lock(shown)]
    pub(crate) secrets: Secrets,
    #[lock(kept)]
    pub(crate) loads: Loads,
    /// The form and the Trim dialog: what is typed in them is wiped at a lock.
    #[lock(kept)]
    pub(crate) forms: Forms,
    /// Copy to and Move to: the sheet, the item waiting for an unlock, the record waiting at its
    /// dialog. A record held may be a key: wiped at Cancel, when the page is left and at a lock.
    #[lock(kept)]
    pub(crate) copy: Copying,
    /// The one-time code of the entry shown, held while its page shows it.
    #[lock(shown)]
    pub(crate) codes: Codes,
    /// Save to a stick's popup and the Outbox writes it made: public file bytes and names only.
    #[lock(kept)]
    pub(crate) stick: Stick,
    /// The ⋮'s menu and key file dialog, and the step of a key file under way. It holds no key.
    #[lock(kept)]
    pub(crate) key: KeyFiles,
    /// Export for KeePass: the passphrase typed and the file written, held until the check ends.
    /// A lock wipes both.
    #[lock(kept)]
    pub(crate) export: Exports,
    /// Change passphrase and Memory: the dialog up, and a passphrase typed in it, which a lock
    /// wipes.
    #[lock(kept)]
    pub(crate) rekey: crate::rekey::Rekeys,
    /// Save a key and Save a wallet: what the vault shown lacks of the session, and the sheet that
    /// asks what a seed's record keeps. Handles only, no secret.
    #[lock(kept)]
    pub(crate) saving: crate::saving::Saving,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            place: Place::default(),
            secrets: Secrets::default(),
            loads: Loads::default(),
            forms: Forms::default(),
            copy: Copying::default(),
            codes: Codes::default(),
            stick: Stick::default(),
            key: KeyFiles::default(),
            export: Exports::default(),
            rekey: crate::rekey::Rekeys::default(),
            saving: crate::saving::Saving::default(),
        }
    }

    /// The vaults the page lists, in the order they opened.
    #[must_use]
    pub fn listed(&self) -> Vec<VaultId> {
        self.place.each.iter().map(|e| e.0).collect()
    }

    /// What the vault composite knows that the page cannot read: the vaults this session knows that
    /// are locked, with the file that unlocks each, and the items moved out of one open vault into
    /// another and not sealed yet. Told before each message the page is given.
    pub fn know(&mut self, locked: Vec<Locked>, moved: Vec<(VaultId, VaultId)>) {
        self.copy.locked = locked;
        self.copy.moved = moved;
    }

    /// Whether the page is up and the vault it shows.
    pub fn shown(&self) -> Option<VaultId> {
        let p = &self.place;
        if p.up {
            p.each.get(p.at).map(|e| e.0)
        } else {
            None
        }
    }

    /// Whether the contents page is up.
    pub fn is_up(&self) -> bool {
        self.place.up && !self.place.each.is_empty()
    }

    /// A form, a saving panel or signing stands over the item.
    #[must_use]
    pub fn aside(&self) -> bool {
        self.place.aside
    }

    /// The vault the next record goes to: the one shown.
    pub fn current(&self) -> Option<VaultId> {
        self.place.each.get(self.place.at).map(|e| e.0)
    }

    /// Every secret off the screen, and none asked for waits.
    pub(crate) fn hide_secrets(&mut self) {
        self.secrets.forget();
        self.codes.clear();
    }

    /// A hide that comes over the page (a sheet, the idle warning, a capture device): every
    /// secret and every note's first line goes off the screen. A press waiting for the device
    /// check stays, for the check answers it (`device_hold`, `devices.rs:680-692`).
    pub(crate) fn hide_shown(&mut self) {
        self.secrets.drop_all();
        AtLock::hide(&mut self.codes);
        self.secrets.notes.hide();
    }

    /// Whether a secret is on show, or a passphrase is typed (for a test and the Lock sheet).
    pub fn holds_a_secret(&self) -> bool {
        self.secrets.any()
            || self.codes.any()
            || AtLock::holds(&self.loads).typed
            || AtLock::holds(&self.rekey).typed
            || AtLock::holds(&self.forms).typed
            || AtLock::holds(&self.copy).typed
            || AtLock::holds(&self.export).typed
    }

    /// Whether another page (the codes screen) is over this one.
    pub fn is_covered(&self) -> bool {
        self.place.covered
    }

    /// Whether a form is up over the page.
    pub fn form_is_up(&self) -> bool {
        self.forms.form.is_some()
    }

    /// Whether a form is up that a person gave something: a record being edited, or a new one with
    /// a field typed in.
    #[must_use]
    pub fn form_in_use(&self) -> bool {
        self.forms
            .form
            .as_ref()
            .is_some_and(crate::form::Form::in_use)
    }

    /// Whether a sheet a page of any owner asked for is up, drawn over that page and taking its
    /// keys: the sheet of seeds kept with no passphrase, for a wallet short of a key, or the Load
    /// sheet, for a page that wants what an open vault holds.
    pub fn seeds_asked(&self) -> bool {
        self.loads.pass_seeds.is_some() || (self.loads.here && self.loads.sheet.is_some())
    }

    /// Whether the Load sheet of vault `id` is up.
    pub fn load_sheet_of(&self, id: VaultId) -> bool {
        self.loads.sheet.as_ref().is_some_and(|l| l.vault == id)
    }

    /// Whether the Load sheet, or the sheet of seeds kept with no passphrase, is up.
    pub fn sheet_is_up(&self) -> bool {
        self.other_sheet_up() || self.rekey.up.is_some()
    }

    /// A sheet other than Change passphrase's or Memory's is up.
    pub(crate) fn other_sheet_up(&self) -> bool {
        self.loads.sheet.is_some()
            || self.loads.pass_seeds.is_some()
            || self.forms.trim.is_some()
            || self.copy.sheet.is_some()
            || self.copy.hold.is_some()
            || self.stick.save.is_some()
            || self.key.more.is_some()
            || self.saving.ask.is_some()
    }

    /// A form, a saving panel or signing is up over the item: the page shows no secret. The one
    /// place `Place::aside` is set. (A prompt is read by `secrets_allowed` as it stands.)
    pub(crate) fn set_aside(&mut self, aside: bool) {
        self.place.aside = aside;
        if aside {
            self.hide_secrets();
        }
    }

    /// The form, or Add's panel, goes for something else than its own Save or Cancel: as
    /// [`State::end_form`], and where something was typed in it that is said (`say_lost`).
    pub(crate) fn drop_form(&mut self, cx: Option<&faraday_kernel::Ctx<'_>>) {
        self.forms.lost |= self.forms.form.as_ref().is_some_and(|f| f.typed);
        self.end_form(cx);
    }

    /// The form, or Add's panel, is done with: what was typed in the form is wiped, and nothing is
    /// put over the item.
    pub(crate) fn end_form(&mut self, cx: Option<&faraday_kernel::Ctx<'_>>) {
        self.forms.close_form(cx);
        self.place.saving = false;
        self.place.aside = false;
        self.secrets.form.forget();
    }

    /// A passphrase typed for a load is on the screen it was asked on: keys go to it only there.
    pub(crate) fn prompt_shown(&self) -> bool {
        self.loads.prompt.as_ref().is_some_and(|p| {
            if p.for_wallet {
                self.loads.pass_seeds.is_some()
            } else {
                self.current() == Some(p.vault) && self.place.item == Some(p.record)
            }
        })
    }

    /// The KeePass export's prompt is on its entry's own page, up: it is drawn and takes keys
    /// only there (A13).
    pub(crate) fn export_shown(&self) -> bool {
        self.is_up()
            && self.export.prompt.as_ref().is_some_and(|p| {
                self.current() == Some(p.vault) && self.place.item == Some(p.record)
            })
    }

    /// Whether a secret of record `i` of the vault shown may be on show now: the page is up on
    /// that record's own page and nothing is put over it.
    pub(crate) fn secrets_allowed(&self, record: usize) -> bool {
        self.is_up()
            && self.place.item == Some(record)
            && !self.place.aside
            && !self.place.covered
            && !self.sheet_is_up()
            && !self.prompt_shown()
            && !self.export_shown()
    }
}
