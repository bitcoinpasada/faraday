use faraday_bip::keys::Fingerprint;
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::session::{SpendOpen, WalletSource};
use faraday_kernel::{AtLock, Flow, Public, Waiting, WalletId};
use faraday_text::Text;

use crate::around::Around;
use crate::guess::{Guess, GuessWay, Stepped};
use crate::tab::{Came, From, Open, Page, Question, Route};
use crate::update::Refusal;

/// The most Show more addresses reaches: five more on each chain a press, to 47.
const MOST_ADDRESSES: u32 = 47;

/// The flow's own state (`main`'s `SpendBackupState`). It holds no secret: the seed words are
/// the session's keys, the typed cosigner text is the seeds piece's, and a passphrase typed
/// for a loaded seed goes to the session (`WithPassphrase`) and is kept nowhere here. So a lock changes nothing here: every
/// field is public, and the scope that held it is dropped.
#[derive(AtLock)]
pub struct SpendBackup {
    /// How the wallet was opened, set from what came in.
    #[lock(public)]
    route: Option<Route>,
    /// The card open.
    #[lock(public)]
    open: Option<Open>,
    /// Pages the person closed as done, by `Page::code`: the map, the stick, the check and the
    /// payment, which no state of the app records.
    #[lock(public)]
    closed: [bool; Page::COUNT],
    /// The list of what each thing in the envelope looks like is open.
    #[lock(public)]
    help: bool,
    /// Cards whose More about this is open, by bit.
    #[lock(public)]
    more: u32,
    /// Addresses shown on each chain beyond the first three.
    #[lock(public)]
    addresses: u32,
    /// The wallet chosen to spend from.
    #[lock(public)]
    wallet: Option<WalletId>,
    /// A PSBT was opened on Spend's page from here: that spend is the tab's.
    #[lock(public)]
    bringing: bool,
    /// The spend begun from here is finished: Bring is done.
    #[lock(public)]
    spent: bool,
    /// The spend open on Spend's page, whoever began it.
    #[lock(public)]
    spend: Option<SpendOpen>,
    /// What a lock keeps that nothing else here holds.
    #[lock(public)]
    pub(crate) lasting: crate::kept::Lasting,
    /// The last refusal.
    #[lock(public)]
    pub(crate) error: Option<Refusal>,
    /// What the wallet on its way to the session is made from.
    #[lock(public)]
    pub(crate) opens: Option<crate::Opens>,
    /// The description's bytes on their way.
    #[lock(session)]
    pub(crate) reading: Waiting,
    /// The wallet on its way to the session.
    #[lock(session)]
    pub(crate) adding: Waiting,
    /// The wallet of several keys held back for the sheet that shows its keys (F254).
    #[lock(session)]
    pub(crate) confirm: Option<crate::Sheet>,
    /// The export of two accounts that waits for one, and the accounts chosen.
    #[lock(session)]
    pub(crate) accounts: crate::Accounts,
    /// The split sheets of Files, read as they come.
    #[lock(session)]
    pub(crate) sheets: crate::Sheets,
    /// A split sheet's bytes on their way.
    #[lock(session)]
    pub(crate) sheet_asked: Waiting,
    /// The wallet of several seeds with no description, shaped by hand.
    #[lock(session)]
    pub(crate) several: Option<crate::Several>,
    /// A key file's bytes on their way to the form.
    #[lock(session)]
    pub(crate) key_asked: Waiting,
    /// What the tab waits for of the vault owner.
    #[lock(public)]
    pub(crate) vault: crate::vault::FromVault,
    /// The walk-through is shown although something is loaded already.
    #[lock(public)]
    walkthrough: bool,
    /// Start over waits on its question: the open spend is begun, and goes with the yes.
    #[lock(public)]
    start_over_asked: bool,
    /// The wallet Start over's yes goes on to spend from, where its card asked.
    #[lock(public)]
    from_next: Option<WalletId>,
    /// The session holds a key or a wallet.
    #[lock(public)]
    loaded: bool,
    /// Entered on a wallet already open, by Spend from this wallet.
    #[lock(public)]
    from_card: bool,
    /// Open from Home or from Wallets: Back goes there.
    #[lock(public)]
    from: Option<From>,
    /// What came in on What do you have?, newest last.
    #[lock(public)]
    came: Vec<Came>,
    /// Each key made with a passphrase here, with the plain seed it replaced.
    #[lock(public)]
    plain_of: Vec<(Fingerprint, Fingerprint)>,
    /// That's everything was pressed on one seed.
    #[lock(public)]
    everything: bool,
    /// I can't find one was pressed: no description to be had.
    #[lock(public)]
    no_description: bool,
    /// The wallet was worked out from seeds alone.
    #[lock(public)]
    guess: Option<Guess>,
    /// The addresses Check the money lists: public, worked out when the wallet or the count
    /// changes.
    #[lock(public)]
    lines: Option<Lines>,
}

/// The addresses of one wallet, receive and change, in order.
#[derive(Public, Default)]
pub struct Lines {
    wallet: Option<WalletId>,
    receive: Vec<Text>,
    change: Vec<Text>,
}

impl Lines {
    /// The first receive address, where addresses are listed.
    #[must_use]
    pub fn first_receive(lines: Option<&Lines>) -> Option<&Text> {
        lines?.receive.first()
    }

    #[must_use]
    /// The receive addresses.
    pub fn receive(&self) -> &[Text] {
        &self.receive
    }

    #[must_use]
    /// The change addresses.
    pub fn change(&self) -> &[Text] {
        &self.change
    }
}

/// The state of the flow: the kernel's part and the flow's own.
pub type State = Flow<SpendBackup>;

/// What the wallet chosen is, for the rules that ask whether a guess stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Standing {
    /// No wallet chosen.
    None,
    /// The chosen wallet was worked out from seeds alone (typed words or typed seeds).
    Guessed,
    /// A description, a vault's wallet or any other.
    Described,
}

/// What the question asks of the session.
#[derive(Clone, Copy, Debug)]
pub struct Asked {
    /// A wallet is chosen.
    pub ready: bool,
    /// The wallet chosen came from a description.
    pub described: bool,
    /// The session holds wallets.
    pub wallets: bool,
    /// How many of the seeds that came in are still in the session.
    pub seeds_here: usize,
}

impl SpendBackup {
    pub(crate) fn new() -> SpendBackup {
        SpendBackup {
            route: None,
            open: None,
            closed: [false; Page::COUNT],
            help: false,
            more: 0,
            addresses: 0,
            wallet: None,
            bringing: false,
            spent: false,
            spend: None,
            lasting: crate::kept::Lasting::default(),
            error: None,
            opens: None,
            reading: Waiting::default(),
            adding: Waiting::default(),
            confirm: None,
            accounts: crate::Accounts::default(),
            sheets: crate::Sheets::default(),
            sheet_asked: Waiting::default(),
            several: None,
            key_asked: Waiting::default(),
            vault: crate::vault::FromVault::default(),
            walkthrough: false,
            start_over_asked: false,
            from_next: None,
            loaded: false,
            from_card: false,
            from: None,
            came: Vec::new(),
            plain_of: Vec::new(),
            everything: false,
            no_description: false,
            guess: None,
            lines: None,
        }
    }

    // What `present` and the composite read.

    #[must_use]
    /// How the wallet was opened.
    pub fn route(&self) -> Option<Route> {
        self.route
    }

    #[must_use]
    /// The card open.
    pub fn open(&self) -> Option<Open> {
        self.open
    }

    #[must_use]
    /// Whether the page is closed.
    pub fn closed(&self, page: Page) -> bool {
        self.closed[page.code()]
    }

    #[must_use]
    /// Whether the list of what each thing looks like is open.
    pub fn help(&self) -> bool {
        self.help
    }

    /// Whether the card's More about this is open.
    #[must_use]
    pub fn more(&self, bit: u8) -> bool {
        self.more >> u32::from(bit) & 1 == 1
    }

    #[must_use]
    /// The addresses shown on each chain beyond the first three.
    pub fn addresses(&self) -> u32 {
        self.addresses
    }

    #[must_use]
    /// The wallet chosen to spend from.
    pub fn wallet(&self) -> Option<WalletId> {
        self.wallet
    }

    #[must_use]
    /// The last refusal.
    pub fn error(&self) -> Option<&Refusal> {
        self.error.as_ref()
    }

    #[must_use]
    /// Whether the walk-through is shown although something is loaded already.
    pub fn walkthrough(&self) -> bool {
        self.walkthrough
    }

    #[must_use]
    /// Whether Start over waits on its question.
    pub fn start_over_asked(&self) -> bool {
        self.start_over_asked
    }

    #[must_use]
    /// Whether the tab was entered on a wallet already open.
    pub fn from_card(&self) -> bool {
        self.from_card
    }

    #[must_use]
    /// The screen the tab was opened from, for Back.
    pub fn from(&self) -> Option<From> {
        self.from
    }

    #[must_use]
    /// What came in on What do you have?, newest last.
    pub fn came(&self) -> &[Came] {
        &self.came
    }

    #[must_use]
    /// Each key made with a passphrase, with the plain seed it replaced.
    pub fn plain_of(&self) -> &[(Fingerprint, Fingerprint)] {
        &self.plain_of
    }

    #[must_use]
    /// Whether That's everything was pressed on one seed.
    pub fn everything(&self) -> bool {
        self.everything
    }

    #[must_use]
    /// Whether I can't find one was pressed.
    pub fn no_description(&self) -> bool {
        self.no_description
    }

    /// The seed a one-key guess is made from.
    #[must_use]
    pub fn guess_key(&self) -> Option<Fingerprint> {
        self.guess.as_ref().and_then(Guess::key)
    }

    /// The guessed wallet's ways, and the one tried now: only while the wallet chosen is the one
    /// guessed from seeds alone.
    #[must_use]
    pub fn guess(&self, standing: Standing) -> Option<&Guess> {
        self.guess
            .as_ref()
            .filter(|_| standing == Standing::Guessed)
    }

    /// Whether the tab opens on what is loaded rather than on its walk-through: something is
    /// loaded, and no route has been taken.
    #[must_use]
    pub fn overview(&self) -> bool {
        !self.walkthrough && self.route.is_none() && self.loaded
    }

    /// Whether the session holds a key or a wallet, as it says now.
    pub(crate) fn follow_loaded(&mut self, view: &faraday_kernel::View<'_>) {
        let session = view.session;
        self.loaded = !session.keys().is_empty() || !session.wallets().is_empty();
    }

    /// Walk through from the start: the map opens, whatever is loaded.
    pub(crate) fn walk_through(&mut self) {
        self.walkthrough = true;
        self.from_card = false;
        self.card(Page::Map);
    }

    /// The pages before the spend's steps.
    #[must_use]
    pub fn pages(&self) -> Vec<Page> {
        Page::listed(self.from_card)
    }

    /// The page that brings the transaction here.
    #[must_use]
    pub fn bring_page(&self) -> Page {
        Page::bring(self.from_card)
    }

    /// The question What do you have? asks next, from what came in.
    #[must_use]
    pub fn question(&self, asked: Asked) -> Question {
        if asked.ready || asked.described {
            return Question::None;
        }
        // Several wallets loaded, from a vault say: the choice is asked.
        if asked.wallets && self.route == Some(Route::Vault) {
            return Question::None;
        }
        match asked.seeds_here {
            0 => Question::None,
            1 if self.everything => Question::None,
            1 => Question::Anything,
            _ if self.no_description => Question::Shape,
            _ => Question::Description,
        }
    }

    /// Whether a page is done. Pages past Holding only with a wallet ready (Away never is):
    /// Check and Write are what the person closed; Bring is done with a spend; from a wallet's
    /// card, Check is also done when the wallet is checked this power-on and Write with a spend.
    #[must_use]
    pub fn page_done(&self, page: Page, ready: bool, checked: bool, spend: bool) -> bool {
        if self.from_card {
            match page {
                Page::Check => return ready && (self.closed(page) || checked),
                Page::Write => return spend,
                _ => {}
            }
        }
        match page {
            Page::Holding => ready,
            Page::Check | Page::Write => self.closed(page) && ready,
            Page::Bring => spend,
            Page::Away => false,
            Page::Map | Page::Safe => self.closed(page),
        }
    }

    // What the presses do.

    /// Open or close a page: a step is always open, so the press on the open one does nothing.
    pub fn card(&mut self, page: Page) {
        self.error = None;
        self.open = Some(Open::Page(page));
    }

    /// Done with a page.
    pub fn close(&mut self, page: Page) {
        self.error = None;
        self.closed[page.code()] = true;
    }

    /// The list of what each thing looks like.
    pub fn unsure(&mut self) {
        self.help = !self.help;
    }

    /// A card's More about this.
    pub fn toggle_more(&mut self, bit: u8) {
        self.more ^= 1 << u32::from(bit);
    }

    /// Five more addresses on each chain, at most to 47.
    pub fn more_addresses(&mut self) {
        self.addresses = (self.addresses + 5).min(MOST_ADDRESSES);
    }

    /// Something came in: listed once, newest last.
    pub fn came_in(&mut self, c: Came) {
        self.walkthrough = true;
        if !self.came.contains(&c) {
            self.came.push(c);
        }
    }

    /// The wallet at `id` is chosen. Another wallet's pages said nothing of this one: choosing a
    /// different wallet opens the money check and the write page again.
    pub fn choose(&mut self, id: WalletId) {
        if self.wallet != Some(id) {
            self.closed[Page::Check.code()] = false;
            self.closed[Page::Write.code()] = false;
            self.addresses = 0;
        }
        self.wallet = Some(id);
    }

    /// The wallet to spend from when the session says which: the only one, or the one a PSBT
    /// waiting in Files spends from. Never when one is chosen and still in the session's list `wallets`.
    #[must_use]
    pub fn only(&self, wallets: &[WalletId], by_psbt: Option<WalletId>) -> Option<WalletId> {
        if self.wallet.is_some_and(|w| wallets.contains(&w)) {
            return None;
        }
        match wallets {
            [one] => Some(*one),
            _ => by_psbt,
        }
    }

    /// That's everything: one seed opens as a single-key wallet, guessed from now on.
    pub fn everything_pressed(&mut self, key: Option<Fingerprint>) {
        self.error = None;
        self.everything = true;
        self.guess = Some(Guess::single(key));
        self.closed[Page::Check.code()] = false;
    }

    /// One seed opens as the single-key wallet a transaction shows: nothing is guessed.
    pub(crate) fn shown_by_transaction(&mut self) {
        self.everything = true;
        self.guess = None;
    }

    /// Another seed came in: what was said to be everything is not.
    pub(crate) fn not_everything(&mut self) {
        self.everything = false;
    }

    /// The tab is opened on a file of Files: What do you have? is in front of the person, where a
    /// refusal is said.
    pub(crate) fn taken_from_files(&mut self) {
        self.open = Some(Open::Page(Page::Holding));
        self.walkthrough = true;
    }

    /// I can't find one: the seeds' wallet is shaped by hand.
    pub fn no_description_pressed(&mut self) {
        self.error = None;
        self.no_description = true;
    }

    /// The wallet just made from seeds alone is a guess: Check the money tries the other kinds.
    pub fn guess_start(&mut self, guess: Guess) {
        self.guess = Some(guess);
        self.closed[Page::Check.code()] = false;
    }

    /// A description came in: the wallet opens from it, and a guess made from seeds before it
    /// goes.
    pub fn described_in(&mut self) {
        if self.route != Some(Route::Vault) {
            self.route = Some(Route::Paper);
        }
        self.walkthrough = true;
        self.guess = None;
        self.several = None;
    }

    /// No money shows on the way tried.
    pub fn no_money(&mut self) -> Option<Stepped> {
        self.error = None;
        let stepped = self.guess.as_mut().map(Guess::no_money);
        if matches!(stepped, Some(Stepped::Way(_))) {
            self.addresses = 0;
            self.closed[Page::Check.code()] = false;
        }
        stepped
    }

    /// The guess goes on to way `at`; the addresses and the money check start again.
    pub fn guess_step(&mut self, at: usize) -> Option<Stepped> {
        self.error = None;
        let g = self.guess.as_mut()?;
        let stepped = g.step(at);
        if matches!(stepped, Stepped::Way(_)) {
            self.addresses = 0;
            self.closed[Page::Check.code()] = false;
        }
        Some(stepped)
    }

    /// The way a guess tries now.
    #[must_use]
    pub fn guess_way(&self) -> Option<GuessWay> {
        self.guess.as_ref().map(|g| g.way(g.at()))
    }

    /// The passphrase question's No: the guess goes on to the next kind. Its Yes changes nothing
    /// here: the sheet that asks for the passphrase opens, and the key it makes comes back as
    /// `made_for_guess`.
    pub fn passphrase_no(&mut self) -> Option<Stepped> {
        self.error = None;
        self.guess_step(2)
    }

    /// The seed's passphrase was typed for the guess and made the key `fp`: the seed is that key
    /// from now on, and native SegWit with it is tried.
    pub fn made_for_guess(&mut self, fp: Fingerprint, plain: Fingerprint) -> Option<Stepped> {
        self.error = None;
        self.made_with(fp, plain);
        let stepped = self.guess.as_mut()?.with_passphrase(fp);
        if matches!(stepped, Stepped::Way(_)) {
            self.addresses = 0;
            self.closed[Page::Check.code()] = false;
        }
        Some(stepped)
    }

    /// The key store refused the key a passphrase makes: said.
    pub fn key_refused(&mut self) {
        self.error = Some(Refusal::KeyNotTaken);
    }

    /// After every kind: back to What do you have?, the guess gone and the questions asked
    /// again.
    pub fn again(&mut self) {
        self.drop_guess();
    }

    fn drop_guess(&mut self) {
        self.wallet = None;
        self.guess = None;
        self.everything = false;
        self.no_description = false;
        self.several = None;
        self.closed[Page::Check.code()] = false;
        self.addresses = 0;
        self.open = Some(Open::Page(Page::Holding));
        self.error = None;
    }

    /// A tab begun again on What do you have?: the map and the stick stay closed, the open spend
    /// is still the one it was last told of, and no answer still on its way is taken for a new
    /// ask's.
    fn begun_again(&mut self) -> SpendBackup {
        let mut closed = [false; Page::COUNT];
        for p in [Page::Map, Page::Safe] {
            closed[p.code()] = self.closed[p.code()];
        }
        SpendBackup {
            open: Some(Open::Page(Page::Holding)),
            closed,
            walkthrough: true,
            spend: self.spend.take(),
            loaded: self.loaded,
            lasting: self.lasting.begun_again(),
            accounts: self.accounts.carry(),
            reading: self.reading.carry(),
            adding: self.adding.carry(),
            sheet_asked: self.sheet_asked.carry(),
            key_asked: self.key_asked.carry(),
            ..SpendBackup::new()
        }
    }

    /// Forget the route and the pages closed, and start again: the map and the stick stay
    /// closed.
    pub fn start_over(&mut self) {
        *self = self.begun_again();
    }

    /// Whether giving up the open spend loses something: a step of it is done.
    #[must_use]
    pub fn spend_begun(&self) -> bool {
        self.spend.as_ref().is_some_and(|s| s.begun)
    }

    /// The spend open on Spend's page, whoever began it.
    #[must_use]
    pub fn spend(&self) -> Option<&SpendOpen> {
        self.spend.as_ref()
    }

    /// Start over's question, put up or away.
    pub(crate) fn ask_start_over(&mut self, asked: bool) {
        self.start_over_asked = asked;
        self.from_next = None;
    }

    /// The same question before the tab turns to another wallet than the open spend's.
    pub(crate) fn ask_to_spend_from(&mut self, from: WalletId) {
        self.start_over_asked = true;
        self.from_next = Some(from);
    }

    /// The wallet the question's yes goes on to spend from.
    pub(crate) fn next_wallet(&self) -> Option<WalletId> {
        self.from_next
    }

    /// The open spend was given up here: nothing of it is asked again before its owner says so.
    pub(crate) fn given_up(&mut self) {
        self.spend = None;
        self.bringing = false;
        self.spent = false;
    }

    /// The open spend of the wallet chosen goes on on Spend's page: the tab follows it from now
    /// on, whoever began it.
    pub(crate) fn carries_on(&mut self) {
        self.bringing = true;
        self.spent = self.spend.as_ref().is_some_and(|s| s.finished);
        self.open = Some(Open::Page(self.bring_page()));
    }

    /// The loaded seed opens as a single-key wallet, guessed from now on; the map and the stick
    /// count as seen.
    pub(crate) fn seed_alone(&mut self, key: Fingerprint) {
        self.from_card = false;
        self.route = Some(Route::Words);
        self.walkthrough = true;
        self.closed[Page::Map.code()] = true;
        self.closed[Page::Safe.code()] = true;
        self.card(Page::Holding);
        self.everything_pressed(Some(key));
    }

    /// The flow starts again for a wallet taken from file `file` that is not the one chosen: its
    /// own Check, route, pages and way in. Only the file just taken came in for this wallet.
    pub fn fresh_for(&mut self, taken: WalletId, file: faraday_kernel::FileId) {
        if self.wallet.is_some() && self.wallet != Some(taken) {
            *self = SpendBackup {
                from: self.from,
                came: vec![Came::File(file)],
                ..self.begun_again()
            };
        }
    }

    /// A key removed from the session: a guess made from this key, or whose wallet has it in a
    /// slot, goes too (its other kinds have no key to be made from; `in_wallet` and `own_gone`
    /// are the caller's reads), a passphrase key's plain seed takes its place again when still
    /// held, and the seed is no longer one that came in.
    pub fn forget_key(
        &mut self,
        fp: Fingerprint,
        own_gone: bool,
        in_wallet: bool,
        plain_held: bool,
    ) {
        if own_gone || in_wallet {
            self.guess = None;
        }
        let plain = self
            .plain_of
            .iter()
            .find(|(k, _)| *k == fp)
            .map(|(_, p)| *p)
            .filter(|_| plain_held);
        self.plain_of.retain(|(k, _)| *k != fp);
        if let Some(p) = plain {
            for c in &mut self.came {
                if *c == Came::Seed(fp) {
                    *c = Came::Seed(p);
                }
            }
        }
        self.came.retain(|c| *c != Came::Seed(fp));
    }

    /// A vault unlocked from this tab: the wallet is opened from the vault from now on.
    pub fn vault_unlocked(&mut self) {
        self.route = Some(Route::Vault);
        self.walkthrough = true;
    }

    /// Spend from this wallet, from its card (or from the Loaded view): the tab starts at the
    /// check of a wallet already open. The route is the words route for a wallet made from
    /// seeds here (typed words, typed seeds, or a statement whose keys are all held), the vault
    /// route for a vault's, else the paper route. The map and the stick count as seen.
    pub fn spend_from(&mut self, id: WalletId, route: Route) {
        self.choose(id);
        self.from_card = true;
        self.help = false;
        self.route = Some(route);
        self.closed[Page::Map.code()] = true;
        self.closed[Page::Safe.code()] = true;
        self.walkthrough = true;
    }

    /// The route a wallet taken from its card gives: by where it came from and whether its
    /// keys are all held.
    #[must_use]
    pub fn route_of(source: &WalletSource, keys_here: bool) -> Route {
        match source {
            WalletSource::TypedWords | WalletSource::TypedSeeds => Route::Words,
            WalletSource::Made if keys_here => Route::Words,
            WalletSource::Vault(_) => Route::Vault,
            WalletSource::Made | WalletSource::Named(_) => Route::Paper,
        }
    }

    /// A seed came in with no description yet: the wallet is opened from words (`main`'s
    /// `spend_backup_seed_took`).
    pub fn by_words(&mut self) {
        if self.route.is_none() {
            self.route = Some(Route::Words);
        }
    }

    /// The seeds that came in whose key is gone from the session are no longer the tab's, and a
    /// guess made from one goes (`forget_key`).
    pub(crate) fn keys_follow(&mut self, view: &faraday_kernel::View<'_>) {
        let keys = view.session.keys();
        let held = |fp: Fingerprint| keys.find(fp).is_some();
        let gone: Vec<Fingerprint> = self
            .came
            .iter()
            .filter_map(|c| match c {
                Came::Seed(fp) if !held(*fp) => Some(*fp),
                Came::Seed(_) | Came::File(_) => None,
            })
            .collect();
        for fp in gone {
            let own_gone = self.guess_key().is_some_and(|k| !held(k));
            let in_wallet = self
                .wallet
                .and_then(|id| view.session.wallet(id))
                .is_some_and(|w| w.policy.keys().iter().any(|k| k.fingerprint() == Some(fp)));
            let plain_held = self
                .plain_of
                .iter()
                .any(|(k, plain)| *k == fp && held(*plain));
            self.forget_key(fp, own_gone, in_wallet, plain_held);
        }
    }

    /// The seed `plain` is now the key `fp` (made with a passphrase): what came in is renamed
    /// by its fingerprint, and the plain seed it replaced is remembered.
    pub fn made_with(&mut self, fp: Fingerprint, plain: Fingerprint) {
        self.plain_of.push((fp, plain));
        for c in &mut self.came {
            if *c == Came::Seed(plain) {
                *c = Came::Seed(fp);
            }
        }
    }

    /// The wallet of the way tried is held back for its sheet: the way shown stays the one before,
    /// whose wallet still stands, until the hold.
    pub(crate) fn guess_waits(&mut self) {
        if let Some(g) = self.guess.as_mut().filter(|g| g.multi()) {
            g.hold_at(g.at().saturating_sub(1));
        }
    }

    /// The wallet of `way` is in: a guess of several keys stands at it. Says whether there is one.
    pub(crate) fn guess_goes_to(&mut self, way: GuessWay) -> bool {
        let Some(g) = self.guess.as_mut() else {
            return false;
        };
        if let Some(at) = (0..g.total()).find(|at| g.way(*at) == way) {
            g.hold_at(at);
        }
        true
    }

    /// The page open: the one named, or where the spend's steps stand, Bring; with none open, the
    /// first the tab lists.
    #[must_use]
    pub fn open_page(&self) -> Page {
        match self.open {
            Some(Open::Page(p)) => p,
            Some(Open::Spend) => self.bring_page(),
            None => self.pages().first().copied().unwrap_or(Page::Away),
        }
    }

    /// The first page after `from` that is not done (any, with none given); with every page done,
    /// the last, Put everything away. The spend's own steps (`faraday-spend`) lie between the
    /// pages and the last one and are not this crate's.
    fn first_open(&self, from: Option<Page>, a: &Around) -> Open {
        let next = self.pages().into_iter().find(|p| {
            from.is_none_or(|f| p.code() > f.code())
                && !self.page_done(*p, a.ready, a.checked, a.spend)
        });
        Open::Page(next.unwrap_or(Page::Away))
    }

    /// The page after `from` opens (`main`'s `spend_backup_advance`).
    pub fn advance(&mut self, from: Page, a: &Around) {
        self.open = Some(self.first_open(Some(from), a));
    }

    /// Keeps the open card one that can be reached: no page past What do you have? without a
    /// wallet, and no spend step without a spend; the wallet's card gives way when the wallet is
    /// gone, and a guess goes with its wallet (`main`'s `spend_backup_settle_cards`).
    pub fn settle_cards(&mut self, a: &Around) {
        if self.from_card && !a.ready {
            self.from_card = false;
        }
        // A guess is of the wallet it made: gone with it. One begun by That's everything has no
        // wallet yet, and waits for the one made from its key.
        if self.guess.is_some() && self.wallet.is_some() && !a.guessed {
            self.guess = None;
        }
        let open = match self.open {
            Some(Open::Page(Page::Safe)) => Some(Open::Page(Page::Holding)),
            Some(Open::Page(p))
                if p.code() > Page::Holding.code() && p != Page::Away && !a.ready =>
            {
                Some(Open::Page(Page::Holding))
            }
            Some(Open::Spend) if !a.spend => Some(Open::Page(if a.ready {
                self.bring_page()
            } else {
                Page::Holding
            })),
            o => o,
        };
        self.open = open.or_else(|| Some(self.first_open(None, a)));
    }

    /// The PSBT opens on Spend's page: the spend is this tab's from now on.
    pub fn bring(&mut self) {
        self.bringing = true;
        self.spent = false;
    }

    /// Whether the spend begun from here is finished.
    #[must_use]
    pub fn spent(&self) -> bool {
        self.spent
    }

    /// The open spend changed or went: the one begun from here chooses the wallet it spends from,
    /// and finished it opens Put everything away. Another spend changes no page here, and what a
    /// spend that goes finished stays done.
    pub fn spending(&mut self, open: Option<SpendOpen>) {
        self.spend = open;
        let Some(open) = &self.spend else {
            // Nothing is left for the question to ask of.
            self.ask_start_over(false);
            return;
        };
        let (wallet, finished) = (open.wallet, open.finished);
        if !self.bringing {
            return;
        }
        if let Some(id) = wallet.filter(|id| self.wallet != Some(*id)) {
            // The money's Check was of the wallet chosen before, so it is asked again for this
            // one where the person goes back to it; Bring stays open.
            self.choose(id);
        }
        self.spent = finished;
        if finished && self.open_page() == self.bring_page() {
            self.open = Some(Open::Page(Page::Away));
        }
    }

    /// The wallet chosen is gone from the session.
    pub fn drop_wallet(&mut self) {
        self.wallet = None;
        self.guess = None;
        self.lasting.forget_wallet();
    }

    /// The wallet chosen before a lock, under its new handle: its pages stand.
    pub(crate) fn chosen_again(&mut self, id: WalletId) {
        self.wallet = Some(id);
    }

    /// The wallet that opens after a lock is not the one chosen before it: What do you have? leads
    /// on from it.
    pub(crate) fn another_than_kept(&mut self) {
        self.open = Some(Open::Page(Page::Holding));
        self.from_card = false;
    }

    /// The tab where a lock found it: its way in and page open, the pages closed, whether it was
    /// entered from a wallet's card, and the files that came in.
    pub(crate) fn stands_at(
        &mut self,
        (route, open): (Option<Route>, Option<Open>),
        closed: &[Page],
        from_card: bool,
        came: Vec<Came>,
    ) {
        self.route = route;
        self.open = open;
        for p in closed {
            self.closed[p.code()] = true;
        }
        self.from_card = from_card;
        self.came = came;
    }

    /// Done with the open page: closed, and the next one that is not done opens.
    pub fn next(&mut self, a: &Around) {
        self.error = None;
        let page = self.open_page();
        self.close(page);
        self.advance(page, a);
    }

    /// The addresses listed for the wallet chosen.
    #[must_use]
    pub fn lines(&self) -> Option<&Lines> {
        self.lines.as_ref()
    }

    /// Costs an address derivation for each one new. The addresses Check the money lists, three
    /// on each chain and five more a press: kept while the wallet and the count stand, extended
    /// for a count that grew, worked out again for another wallet.
    pub fn list(&mut self, c: &Compute, wallet: Option<(WalletId, &WalletPolicy, Network)>) {
        let Some((id, policy, network)) = wallet else {
            self.lines = None;
            return;
        };
        let want = (3 + self.addresses) as usize;
        let mut lines = match self.lines.take() {
            Some(l) if l.wallet == Some(id) => l,
            _ => Lines {
                wallet: Some(id),
                ..Lines::default()
            },
        };
        for (change, list) in [(false, &mut lines.receive), (true, &mut lines.change)] {
            list.truncate(want);
            while list.len() < want {
                let Ok(index) = u32::try_from(list.len()) else {
                    break;
                };
                match policy.address_at(c, network, change, index) {
                    Ok(address) => list.push(Text::of(&address.to_string())),
                    Err(_) => break,
                }
            }
        }
        self.lines = Some(lines);
    }

    /// The tab is opened from Home or Wallets: Back goes there.
    pub fn opened_from(&mut self, from: Option<From>) {
        self.from = from;
    }
}
