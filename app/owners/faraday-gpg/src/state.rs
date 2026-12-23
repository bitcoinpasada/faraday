use faraday_kernel::reveal::Reveal;
use faraday_kernel::vaults::GpgBackup;
use faraday_kernel::{AtLock, Holds, Public, View, Waiting, Wiped};
use faraday_keys::Held;
use faraday_keys::vault::{VaultId, gpg_facts};
use faraday_port::Text;

use crate::sheet::Sheet;
use crate::sign::Page;

/// A revocation being made: the reason GnuPG's menu numbers and the description typed. Public:
/// neither is a secret; the certificate made of them is.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Revoking {
    /// GnuPG's menu number: 0 none, 1 compromised, 2 superseded, 3 no longer used.
    pub(crate) reason: u8,
    /// The description typed, optional.
    pub(crate) text: Text,
}

/// A key's paperkey, made when its eye was pressed and held while shown: secret, wiped as it
/// drops. Never `Clone`, never printed.
pub(crate) struct Paperkey {
    pub(crate) vault: VaultId,
    pub(crate) record: usize,
    pub(crate) text: Held<Text>,
}

/// What a lock does to a paperkey on show: counts as a secret on its way, and goes.
fn paperkey_held(p: &Option<Paperkey>) -> Holds {
    Holds::secret(p.is_some())
}

fn paperkey_wipe(p: &mut Option<Paperkey>) {
    *p = None;
}

/// What a lock does to the signing page: the hashes and small texts of files read are held, and go.
fn sign_held(p: &Option<Page>) -> Holds {
    Holds::secret(p.as_ref().is_some_and(|p| !p.files.is_empty()))
}

fn sign_wipe(p: &mut Option<Page>) {
    *p = None;
}

/// What GPG keys hold: the key shown, its paperkey while shown, the signing page and the sheet a
/// restore begins on.
#[derive(AtLock)]
pub struct State {
    /// The paperkey of the key shown, while its eye is open.
    #[lock(kept)]
    pub(crate) paperkey: Wiped<Option<Paperkey>>,
    /// The signing page of the key shown: the files read, the ticks and the signing under way.
    #[lock(kept)]
    pub(crate) sign: Wiped<Option<Page>>,
    /// The listing of the Inbox's files the session has been asked and not answered.
    #[lock(session)]
    pub(crate) reads: Waiting,
    /// The files read for the signing, asked and not answered: its own counter.
    #[lock(session)]
    pub(crate) signs: Waiting,
    /// The listing of the sheet of public keys, asked and not answered.
    #[lock(session)]
    pub(crate) peeks: Waiting,
    /// The sheet of Files' public keys a restore begins from, while it is up.
    #[lock(public)]
    pub(crate) sheet: Option<Sheet>,
    /// The key shown: its vault and place in it.
    #[lock(public)]
    pub(crate) shown: Option<(VaultId, usize)>,
    /// The fingerprint of the key shown, read when its page was opened: it finds the key again
    /// where the vault's records moved, and goes with every edit of its record. None for a record
    /// that reads as no key, which is edited nowhere.
    #[lock(public)]
    pub(crate) key: Option<[u8; 20]>,
    /// The paperkey's eye (04 §12.6.6): it asks the device check, and the paperkey is made only
    /// on the answer to that ask. Its count of asks goes on across a lock, so an answer to an ask
    /// made before one opens nothing.
    #[lock(shown)]
    pub(crate) reveal: Reveal<()>,
    /// The new term chosen for Renew, in years (0: never): spent by a renewal.
    #[lock(public)]
    pub(crate) term: Option<u32>,
    /// The revocation being made for the key shown: its reason and description.
    #[lock(public)]
    pub(crate) revoking: Option<Revoking>,
    /// **Sign with {key}**'s Set the time was pressed: the page's leaving that follows is the trip
    /// to Set the time and back (F63), which keeps the key shown, its files and ticks and the
    /// sheet, without the files' text. Any other press forgets it; a lock builds it again unset.
    #[lock(public)]
    pub(crate) away: bool,
    /// The backups of the keys the app's backup flow made, as the root last told them
    /// (`Msg::Backups`): a key whose backup is not written everywhere neither signs nor renews.
    #[lock(public)]
    pub(crate) backups: Vec<GpgBackup>,
}

impl State {
    pub(crate) fn new() -> State {
        State {
            paperkey: Wiped::new(None, paperkey_held, paperkey_wipe),
            sign: Wiped::new(None, sign_held, sign_wipe),
            reads: Waiting::default(),
            signs: Waiting::default(),
            peeks: Waiting::default(),
            sheet: None,
            shown: None,
            key: None,
            reveal: Reveal::new(0),
            term: None,
            revoking: None,
            away: false,
            backups: Vec::new(),
        }
    }

    /// **Sign with {key}** has gone to Set the time and is to be shown again when it is done
    /// (F63): the page's next leaving is that trip, not an end.
    pub fn away_for_time(&self) -> bool {
        self.away
    }

    /// The backups of the keys the app's backup flow made, as last told.
    pub fn backups(&self) -> &[GpgBackup] {
        &self.backups
    }

    /// The backup of the key shown, where a backup flow made it.
    pub(crate) fn backup(&self, view: &View<'_>) -> Option<GpgBackup> {
        if self.backups.is_empty() {
            return None;
        }
        let (vault, record) = self.shown?;
        let f = gpg_facts(view.vaults.open().records(vault).get(record)?)?;
        let is = |b: &&GpgBackup| b.fingerprint == f.fingerprint;
        self.backups.iter().find(is).copied()
    }

    /// The key shown, by its vault and place in it.
    pub fn shown(&self) -> Option<(VaultId, usize)> {
        self.shown
    }

    /// A revocation's reason and description are being given.
    pub fn is_revoking(&self) -> bool {
        self.revoking.is_some()
    }

    /// The paperkey is on show.
    pub fn shows_paperkey(&self) -> bool {
        self.paperkey.is_some()
    }

    /// The page is up: a key is shown. The sheet of public keys is a sheet over the contents
    /// (`sheet`), never the page.
    pub fn is_up(&self) -> bool {
        self.shown.is_some()
    }

    /// Whether the eye waits on the device check's answer.
    pub fn asked(&self) -> bool {
        self.reveal.asked(())
    }
}
