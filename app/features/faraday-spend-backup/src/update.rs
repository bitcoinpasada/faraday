use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{self, PassphraseThen, WalletView, WithPassphrase};
use faraday_kernel::shared::{Changed, vaults};
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FlowFx, FlowMsg, Loss, Notice, Onward, Public,
    StepFlow, Steps, View, WalletId,
};
use faraday_text::secret::SecretText;

use crate::around::{Around, Withheld, strays, withheld};
use crate::slots::{can_sign, held_toward_quorum, slots};
use crate::tab::{Came, Open, Page};
use crate::{Ask, GuessWay, Out, Own, SpendBackup, Stepped, Why};

/// The flow's steps, in order: the tab's pages (`main`'s `page`), Starting from the stick being
/// What do you have?'s own lead. The spend's own steps lie between Bring and Away and are
/// `faraday-spend`'s.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// How to spend bitcoin: the map.
    Map,
    /// What do you have?: everything in the envelope comes in here.
    Holding,
    /// Check the money is really there.
    Check,
    /// Write the payment, online.
    Write,
    /// Bring the transaction here.
    Bring,
    /// Put everything away.
    Away,
}

impl Step {
    /// The tab's page this step is.
    #[must_use]
    pub fn page(self) -> Page {
        match self {
            Step::Map => Page::Map,
            Step::Holding => Page::Holding,
            Step::Check => Page::Check,
            Step::Write => Page::Write,
            Step::Bring => Page::Bring,
            Step::Away => Page::Away,
        }
    }

    /// The step a page is; the stick page is What do you have?'s, as it is on `main`.
    #[must_use]
    pub fn of(page: Page) -> Step {
        match page {
            Page::Map => Step::Map,
            Page::Safe | Page::Holding => Step::Holding,
            Page::Check => Step::Check,
            Page::Write => Step::Write,
            Page::Bring => Step::Bring,
            Page::Away => Step::Away,
        }
    }
}

/// What Cancel loses with a begun spend open.
const SPEND: Loss = Loss::new("spend-backup.spend", |s| s.flow_loss_spend);

/// Why a press or a read is refused.
#[derive(Public, PartialEq)]
pub enum Refusal {
    /// What the intake scanner read is no seed (not a SeedQR or a CompactSeedQR): said, and the
    /// camera stays.
    NotASeed,
    /// The key store refused the key a loaded seed and its passphrase make (a stick in the way, a
    /// key the Practice does not take): "This key was not taken".
    KeyNotTaken,
    /// The session refused the wallet, or the text is none: its own refusal.
    NotAdded(Box<faraday_keys::Refusal>),
    /// Keys load only with the self-test passed and no stick in the way: Type the words, Add its
    /// passphrase and a part of a key wait.
    KeysMayNotLoad,
    /// A cosigner's account key was not taken.
    Cosigner(crate::NotTaken),
    /// What the form lacks for a wallet.
    Lacks(crate::Lacks),
    /// No stick is plugged in to copy from; the medium the device boots from.
    NoStick(faraday_port::values::Medium),
    /// A secret is held or a vault is open: Faraday asks to lock before a stick goes in; the medium
    /// the device boots from.
    LockFirst(faraday_port::values::Medium),
}

impl Refusal {
    /// The session's refusal of a wallet.
    pub(crate) fn not_added(why: faraday_keys::Refusal) -> Refusal {
        Refusal::NotAdded(Box::new(why))
    }
}

/// The value an answered step shows in Your choices.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The map was read.
    Stops,
    /// The wallet is open.
    Wallet,
    /// So many things came in.
    Things(usize),
    /// The money shows.
    MoneyShows,
    /// The wallet is loaded in the wallet app.
    Loaded,
    /// The payment is written.
    Written,
}

impl SpendBackup {
    /// Whether the Check card ends in its Continue: the wallet is chosen, and with it made from
    /// the card, or free of the published-words caution and not mid-guess.
    fn check_continues(&self, view: &View<'_>) -> bool {
        let Some(wallet) = self.wallet().and_then(|id| view.session.wallet(id)) else {
            return false;
        };
        if self.from_card() {
            return true;
        }
        if withheld(wallet, view) == Withheld::Caution {
            return false;
        }
        match self.guess(Around::of(self, view).standing()) {
            Some(g) => !g.none() && !g.asking(),
            None => true,
        }
    }

    /// The steps listed: the tab's pages, then Put everything away.
    fn step_list(&self) -> Vec<Step> {
        let mut list: Vec<Step> = self.pages().into_iter().map(Step::of).collect();
        list.push(Step::Away);
        list
    }

    /// What a press on a card reads of the session.
    fn around(&self, view: &View<'_>) -> Around {
        Around::of(self, view)
    }

    /// The wallet chosen, from the view.
    fn chosen<'v>(&self, view: &'v View<'_>) -> Option<&'v WalletView> {
        self.wallet().and_then(|id| view.session.wallet(id))
    }

    /// Keeps the open card one that can be reached, and the addresses of the wallet chosen.
    pub(crate) fn settle(&mut self, cx: &Ctx<'_>) {
        self.follow_loaded(&cx.view);
        self.wallet_comes_back(cx);
        self.remember(cx);
        let a = self.around(&cx.view);
        // After a lock, the page open waits for the wallet on its way back.
        let coming = !a.ready && self.lasting.waits_for_wallet() && self.on_its_way();
        if !coming {
            self.settle_cards(&a);
        }
        self.shape_follows(cx);
        let wallet = self
            .chosen(&cx.view)
            .map(|w| (w.id, w.policy.clone(), w.network));
        self.card_psbts_follow(cx);
        self.list(cx.compute, wallet.as_ref().map(|(id, p, n)| (*id, p, *n)));
    }

    /// The one seed that came in and is still held, when exactly one is: That's everything's key.
    pub(crate) fn seed_held(&self, view: &View<'_>) -> Option<Fingerprint> {
        let mut held = self.came().iter().filter_map(|c| match c {
            Came::Seed(fp) if view.session.keys().find(*fp).is_some() => Some(*fp),
            Came::Seed(_) | Came::File(_) => None,
        });
        match (held.next(), held.next()) {
            (Some(fp), None) => Some(fp),
            _ => None,
        }
    }

    /// The first seed that came in and is still held: the one Again's passphrase sheet replaces.
    fn first_seed_held(&self, view: &View<'_>) -> Option<Fingerprint> {
        self.came().iter().find_map(|c| match c {
            Came::Seed(fp) if view.session.keys().find(*fp).is_some() => Some(*fp),
            Came::Seed(_) | Came::File(_) => None,
        })
    }

    /// A seed asked for here is in the session (`main`'s `spend_backup_seed_took`,
    /// `spend_backup_key_added`): a described wallet's key fills its slot, and with no description
    /// it waits for the next question. The camera comes
    /// back after a scanned one while the wallet is not open with the keys it needs.
    fn seed_came(&mut self, seed: Fingerprint, scanned: bool, cx: &Ctx<'_>) -> FlowFx<SpendBackup> {
        self.error = None;
        self.came_in(Came::Seed(seed));
        self.by_words();
        let leaving = self.several_seeds(cx);
        self.choose_only(&leaving, cx);
        self.onto_the_money(cx);
        let wants = self.chosen(&cx.view).is_none_or(|w| {
            let (m, stated) = needed(w);
            held_toward_quorum(&slots(w, cx.view.session.keys()), m, stated) < m
        });
        let fx = leaving
            .into_iter()
            .fold(FlowFx::<SpendBackup>::none(), crate::opens::remove);
        if scanned && wants {
            fx.out(Out::Scan(faraday_kernel::ScanFor::Any))
        } else {
            fx
        }
    }

    /// The passphrase typed for seed `plain`: with none, the guess goes on without one (Replace
    /// has nothing to do); else the session works out the key and adds it beside the seed.
    fn typed(
        &mut self,
        plain: Fingerprint,
        passphrase: SecretText,
        why: Why,
    ) -> FlowFx<SpendBackup> {
        if passphrase.is_empty() {
            return match why {
                Why::Guess => {
                    let stepped = self.passphrase_no();
                    self.stepped(stepped)
                }
                Why::Replace => FlowFx::<SpendBackup>::none(),
            };
        }
        FlowFx::<SpendBackup>::none().change(
            WithPassphrase {
                key: plain.0,
                passphrase,
                then: PassphraseThen::Add,
            },
            (plain, why),
            |(plain, why), done| {
                FlowMsg::Own(Own::Made {
                    plain,
                    why,
                    made: done.ok().map(|k| k.fingerprint),
                })
            },
        )
    }

    /// Spend from this wallet (`main`'s `SpendFrom`, whose other wallet's spend gave way unasked):
    /// a begun spend of another wallet goes only by the question's yes, and one nothing was done
    /// in goes at once.
    fn turn_to(&mut self, from: WalletId) -> FlowFx<SpendBackup> {
        let fx = FlowFx::<SpendBackup>::none();
        let begin = FlowMsg::Own(Own::Begin { from });
        match self.spend().filter(|s| s.wallet != Some(from)) {
            Some(other) if other.begun => {
                self.ask_to_spend_from(from);
                fx
            }
            Some(_) => {
                self.given_up();
                fx.out(Out::GiveUp).then(begin)
            }
            None => fx.then(begin),
        }
    }

    /// Costs a script derivation for each PSBT in Files and place stated. The tab starts on a
    /// wallet already open: its open spend goes on, else the transaction of it that waits in Files
    /// opens, else its first page not done.
    fn begin(&mut self, from: WalletId, cx: &Ctx<'_>) -> FlowFx<SpendBackup> {
        let fx = FlowFx::<SpendBackup>::none();
        let Some(w) = cx.view.session.wallet(from) else {
            return fx;
        };
        let here = can_sign(w, cx.view.session.keys());
        self.spend_from(from, SpendBackup::route_of(&w.source, here));
        if self.spend().is_some_and(|s| s.wallet == Some(from)) {
            self.carries_on();
            return fx.out(Out::CarryOn);
        }
        if self.spend().is_none()
            && let Some(file) = self.psbt_for(w, cx)
        {
            self.card(self.bring_page());
            self.bring();
            return fx.out(Out::UsePsbt(file));
        }
        let a = self.around(&cx.view);
        self.advance(Page::Holding, &a);
        fx
    }

    /// Spend as a single-key wallet: the loaded seed opens as one, guessed from there (`main`'s
    /// `SeedWallet`).
    fn seed_wallet(&mut self, key: Fingerprint, cx: &Ctx<'_>) -> FlowFx<SpendBackup> {
        if cx.view.session.keys().find(key).is_none() {
            return FlowFx::<SpendBackup>::none();
        }
        self.seed_alone(key);
        FlowFx::<SpendBackup>::none().then(FlowMsg::Own(Own::Remake(
            GuessWay {
                kind: crate::Kind::NativeSegwit,
                passphrase: false,
            },
            Some(key),
        )))
    }

    /// What the guess asks of the wallets: the wallet made again as the next way.
    fn stepped(&self, stepped: Option<Stepped>) -> FlowFx<SpendBackup> {
        match stepped {
            Some(Stepped::Way(way)) => {
                let key = self.guess_key();
                FlowFx::<SpendBackup>::none().then(FlowMsg::Own(Own::Remake(way, key)))
            }
            Some(Stepped::Done | Stepped::Asking) | None => FlowFx::<SpendBackup>::none(),
        }
    }
}

impl StepFlow for SpendBackup {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;
    const JOBS: &'static [faraday_kernel::JobKind] =
        &[faraday_kernel::JobKind("session.with_passphrase")];

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: self.step_list(),
            known: true,
        }
    }

    fn begins(m: &Own) -> bool {
        matches!(m, Own::Begin { .. })
    }

    fn at(&self) -> Step {
        // With something loaded and no way in taken, what is loaded leads the tab.
        if self.overview() {
            return Step::Map;
        }
        let list = self.step_list();
        let at = Step::of(self.open_page());
        if list.contains(&at) {
            at
        } else {
            list.first().copied().unwrap_or(Step::Away)
        }
    }

    /// Each step's section of the Guide.
    fn guide_part(&self, s: Step) -> Option<&'static str> {
        Some(match s {
            Step::Map => "spend-from-backup.map",
            Step::Holding => "spend-from-backup.holding",
            Step::Check => "spend-from-backup.check",
            Step::Write => "spend-from-backup.write",
            Step::Bring => "spend-from-backup.bring",
            Step::Away => "spend-from-backup.away",
        })
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        let chosen = self.wallet().is_some();
        match s {
            Step::Map => self.closed(Page::Map).then_some(Answer::Stops),
            Step::Holding if chosen => Some(Answer::Wallet),
            Step::Holding => match self.came().len() {
                0 => None,
                n => Some(Answer::Things(n)),
            },
            Step::Check if chosen && self.closed(Page::Check) && self.from_card() => {
                Some(Answer::Loaded)
            }
            Step::Check => (chosen && self.closed(Page::Check)).then_some(Answer::MoneyShows),
            Step::Write => (chosen && self.closed(Page::Write)).then_some(Answer::Written),
            Step::Bring | Step::Away => None,
        }
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.route().is_some() || !self.came().is_empty() || self.wallet().is_some()
    }

    /// The tab and Spend's page are one flow on `main`: a begun spend goes with the tab, so Cancel
    /// asks first.
    fn cancel(&self) -> CancelOffer {
        if self.spend_begun() {
            CancelOffer::Ask(SPEND)
        } else {
            CancelOffer::Now
        }
    }

    /// After a lock, the tab where it stood (`main`'s `spend_backup_restore`).
    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (SpendBackup, FlowFx<SpendBackup>) {
        SpendBackup::start_kept(carried, cx)
    }

    fn carry(&mut self, into: &mut Carried) {
        self.keep(into);
    }

    /// Done with the open page: the next one that is not done opens. The last page's Done ends
    /// the flow where it was opened from; What do you have? goes on by choosing a wallet.
    fn onward(&self, view: &View<'_>) -> Onward<Refusal> {
        let has = match self.at() {
            // What is loaded has its own ways on.
            Step::Map if self.overview() => false,
            // Start, and Done at the end, stand under their cards.
            Step::Map | Step::Away => true,
            // The money question: its card draws no way to answer while a caution, a guess
            // being asked or one left without a way is on it.
            Step::Check => self.check_continues(view),
            // Pasting the transaction in comes by Sparrow's file, not by Continue.
            Step::Write => !self.from_card(),
            Step::Holding | Step::Bring => false,
        };
        if has { Onward::Ready } else { Onward::Hidden }
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<SpendBackup>, Refusal> {
        self.lasting.on_screen = true;
        let page = self.open_page();
        match page {
            Page::Away => {
                let left = FlowFx::<SpendBackup>::none();
                // A spend still under way is kept, and the tab with it: only Cancel and Start
                // over give it up, and they ask.
                let under_way = self.spend().is_some_and(|s| s.begun && !s.finished);
                let left = if under_way {
                    left
                } else {
                    let open = self.spend().is_some();
                    self.forget_opening();
                    self.start_over();
                    if open { left.out(Out::GiveUp) } else { left }
                };
                return Ok(left.out(Out::Leave(Ending::Finished)));
            }
            Page::Holding | Page::Safe => return Ok(FlowFx::<SpendBackup>::none()),
            Page::Map | Page::Check | Page::Write | Page::Bring => {}
        }
        let a = self.around(&cx.view);
        // A wallet that waits on the published-words caution shows no money to say yes to.
        if page == Page::Check
            && !self.from_card()
            && self
                .chosen(&cx.view)
                .is_some_and(|w| withheld(w, &cx.view) == Withheld::Caution)
        {
            return Ok(FlowFx::<SpendBackup>::none());
        }
        // "Yes, my money shows": this wallet is checked this power-on. "It is loaded" says less.
        let checked = (page == Page::Check && !self.from_card())
            .then(|| self.wallet())
            .flatten()
            .filter(|_| a.ready);
        self.next(&a);
        self.settle(cx);
        let fx = self.sheets_follow(cx);
        Ok(match checked {
            Some(id) => fx.change(session::MarkChecked(id), (), |(), _| {
                FlowMsg::Own(Own::Marked)
            }),
            None => fx,
        })
    }

    fn back(&mut self) -> Back {
        // Back over Start over's question puts it away unanswered.
        if self.start_over_asked() {
            self.ask_start_over(false);
            return Back::Stepped;
        }
        // Back over the wallet confirmation sheet or the account sheet closes it: the wallet is not
        // added.
        if self.confirm.take().is_some() || self.accounts.forget_asked() {
            self.opens = None;
            return Back::Stepped;
        }
        let list = self.step_list();
        match list.iter().position(|s| *s == self.at()) {
            Some(i) if i > 0 => {
                self.card(list[i - 1].page());
                Back::Stepped
            }
            _ => Back::Leave,
        }
    }

    /// A row of Your choices opens where its page is reachable: What do you have? and the map
    /// always, the later pages with a wallet chosen.
    fn open(&mut self, s: Step) -> bool {
        self.lasting.on_screen = true;
        let reachable = match s {
            Step::Map | Step::Holding | Step::Away => true,
            Step::Check | Step::Write | Step::Bring => self.wallet().is_some(),
        };
        if reachable && self.step_list().contains(&s) {
            self.card(s.page());
        }
        reachable
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<SpendBackup> {
        let fx = FlowFx::<SpendBackup>::none();
        // What comes while another page may be up says nothing of this one; all else is a press
        // on the tab or an answer given on it.
        if !matches!(m, Own::Spending(_) | Own::Marked) {
            self.lasting.on_screen = true;
        }
        self.lasting.typing = matches!(m, Own::TypeWords);
        let fx = match m {
            Own::Begin { from } => self.begin(from, cx),
            Own::SpendFrom(from) => self.turn_to(from),
            Own::Walkthrough => {
                self.walk_through();
                fx
            }
            Own::SeedWallet(key) => self.seed_wallet(key, cx),
            Own::OpenWallet(id) => fx.out(Out::OpenWallet(id)),
            Own::Restore => fx.out(Out::Restore),
            Own::CarryOn => fx.out(Out::CarryOn),
            // That it is on screen is what `on_screen` above says.
            Own::Shown => self.shown(cx),
            Own::Unlock(file) => self.unlock(file, cx),
            Own::LoadFrom(file) => self.load_from(file, cx),
            Own::Scan => fx.out(Out::Scan(faraday_kernel::ScanFor::Any)),
            Own::ScanDescription => fx.out(Out::Scan(faraday_kernel::ScanFor::Description)),
            Own::ScanPsbt => fx.out(Out::Scan(faraday_kernel::ScanFor::Psbt)),
            Own::PowerOff => fx.out(Out::Ask(Ask::PowerOff)),
            Own::TypeWords => fx.out(Out::Ask(Ask::TypeWords)),
            Own::Unsure => {
                self.unsure();
                fx
            }
            Own::Everything => {
                // That's everything is drawn only with one seed of the envelope still held: its
                // fingerprint is the key every way of the guess is made from.
                let key = self.seed_held(&cx.view);
                self.everything_pressed(key);
                fx.then(FlowMsg::Own(Own::Remake(
                    GuessWay {
                        kind: crate::Kind::NativeSegwit,
                        passphrase: false,
                    },
                    key,
                )))
            }
            Own::NoDescription => {
                self.no_description_pressed();
                fx
            }
            Own::Shape(press) => self.form(press, cx),
            Own::Field(m) => self.form_field(m, cx),
            Own::KeyScanned(text) => {
                self.key_scanned(&text, cx);
                fx
            }
            Own::KeyRead { ticket, got } => {
                self.key_read(ticket, got, cx);
                fx
            }
            // A stray seed of the described wallet is asked for (`main` drew nothing else).
            Own::StrayPass(fp) if strays(self, &cx.view).contains(&fp) => {
                fx.out(Out::Ask(Ask::Passphrase(fp)))
            }
            Own::StrayPass(_) => fx,
            Own::NoMoney => {
                let stepped = self.no_money();
                self.stepped(stepped)
            }
            Own::Passphrase(true) => {
                // Asked only while the guess asks (`main`'s `spend_backup_words_key`).
                let standing = self.around(&cx.view).standing();
                if self.guess(standing).is_some_and(|g| g.asking()) {
                    fx.out(Out::Ask(Ask::GuessPassphrase))
                } else {
                    fx
                }
            }
            Own::Passphrase(false) => {
                let stepped = self.passphrase_no();
                self.stepped(stepped)
            }
            Own::Again(scan) => {
                // The seed that came in and is held, for the passphrase sheet that replaces it.
                let seed = self.first_seed_held(&cx.view);
                let fx = self.guess_wallet_goes(&cx.view);
                self.again();
                match (scan, seed) {
                    (true, _) => fx.out(Out::Scan(faraday_kernel::ScanFor::Any)),
                    (false, Some(fp)) => fx.out(Out::Ask(Ask::ReplacePassphrase(fp))),
                    (false, None) => fx,
                }
            }
            // The passphrase typed on the sheet: the session works out the key the loaded seed and
            // it make, and adds it beside the seed (`main`'s `spend_backup_seed_with`).
            Own::Typed {
                plain,
                passphrase,
                why,
            } => self.typed(plain, passphrase, why),
            Own::Made { plain, why, made } => match (made, why) {
                (Some(fp), Why::Guess) => {
                    let stepped = self.made_for_guess(fp, plain);
                    self.stepped(stepped)
                }
                (Some(fp), Why::Replace) => {
                    self.made_with(fp, plain);
                    fx
                }
                (None, _) => {
                    self.key_refused();
                    fx
                }
            },
            // A wallet gone meanwhile is dropped by its notice; there is nothing else to say.
            Own::Marked => fx,
            Own::More(bit) => {
                self.toggle_more(bit);
                fx
            }
            Own::MoreAddresses => {
                self.more_addresses();
                fx
            }
            Own::Choose(id) => {
                if cx.view.session.wallet(id).is_some() {
                    self.choose(id);
                    if SpendBackup::open(self) == Some(Open::Page(Page::Holding)) {
                        let a = self.around(&cx.view);
                        self.advance(Page::Holding, &a);
                    }
                }
                fx
            }
            Own::UseFile(file) => {
                if self.overview() {
                    self.taken_from_files();
                }
                self.use_file(file, false, cx)
            }
            Own::Rebuild => self.rebuild(cx),
            Own::Scanned { psbt, code } => self.file_scanned(psbt, code),
            Own::Filed(Some(file)) => self.filed(file, cx),
            Own::Filed(None) => fx,
            Own::Read { ticket, got } => self.read(ticket, got, cx),
            Own::SheetRead { ticket, file, got } => self.sheet_read(ticket, file, got, cx),
            Own::TakeFile(file) => {
                self.taken_from_files();
                self.use_file(file, true, cx)
            }
            Own::TakeWords => {
                self.taken_from_files();
                fx
            }
            Own::Remake(way, key) => self.remake(way, key, cx),
            Own::Added { ticket, done } => self.added(ticket, done, cx),
            Own::Confirm => self.confirm_sheet(),
            Own::Which(account) => self.account_chosen(account),
            Own::Decline => {
                self.confirm = None;
                self.accounts.forget_asked();
                self.opens = None;
                fx
            }
            Own::Confirmed { ticket, done } => self.confirmed(ticket, done, cx),
            Own::Came { seed, scanned } => self.seed_came(seed, scanned, cx),
            Own::CameAs { key, from } => match cx.view.session.key(key).map(|k| k.fingerprint) {
                // Only the intake scanner and a stray seed's passphrase load one this way: the key
                // made from the stray takes its place, and no other key does.
                Some(fp) => {
                    if let Some(plain) = from {
                        self.made_with(fp, plain);
                    }
                    self.seed_came(fp, from.is_none(), cx)
                }
                None => fx,
            },
            Own::NotASeed => {
                self.error = Some(Refusal::NotASeed);
                fx
            }
            Own::NotLoaded(why) => {
                self.error = Some(Refusal::NotAdded(why));
                fx
            }
            Own::KeysWait => {
                self.error = Some(Refusal::KeysMayNotLoad);
                fx
            }
            Own::UsePsbt(file) => {
                self.bring();
                fx.out(Out::UsePsbt(file))
            }
            Own::Spending(open) => {
                self.spending(open);
                fx
            }
            Own::Stick => fx.out(Out::Ask(Ask::Stick)),
            Own::Lock => fx.out(Out::Ask(Ask::Lock)),
            Own::ShowWallet => match self.wallet() {
                Some(id) => fx.out(Out::ShowWallet(id)),
                None => fx,
            },
            Own::StartOver if self.spend_begun() => {
                self.ask_start_over(true);
                fx
            }
            Own::StartOver => {
                self.forget_opening();
                self.start_over();
                fx
            }
            Own::StartOverSure if self.start_over_asked() => {
                let next = self.next_wallet();
                self.forget_opening();
                self.start_over();
                self.given_up();
                let fx = fx.out(Out::GiveUp);
                match next {
                    Some(from) => fx.then(FlowMsg::Own(Own::Begin { from })),
                    None => fx,
                }
            }
            // A press on a question already put away.
            Own::StartOverSure => fx,
            Own::StartOverNot => {
                self.ask_start_over(false);
                fx
            }
            Own::Sample => fx.out(Out::Sample(faraday_kernel::SampleAsk::Spend)),
        };
        self.settle(cx);
        self.load_follows(cx);
        fx.and(self.sheets_follow(cx))
    }

    /// A key or wallet that goes is dropped from what the tab holds.
    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<SpendBackup> {
        if let Notice::Shared(Changed::Session(
            session::Changed::KeyGone(_) | session::Changed::WalletGone(_),
        )) = n
        {
            if self
                .wallet()
                .is_some_and(|id| cx.view.session.wallet(id).is_none())
            {
                self.drop_wallet();
                self.vault.wallet_went = true;
            }
            self.keys_follow(&cx.view);
            self.settle(cx);
        }
        if let Notice::Shared(Changed::Session(
            session::Changed::KeyCame(_) | session::Changed::WalletCame(_),
        )) = n
        {
            self.follow_loaded(&cx.view);
        }
        if let Notice::Left = n {
            self.lasting.left();
        }
        if self.lasting.on_screen
            && let Notice::Shared(Changed::Vaults(changed)) = n
        {
            return match changed {
                vaults::Changed::Loaded(_) => self.vault_loaded(cx),
                vaults::Changed::Keys(_) => self.vault_read(cx),
                vaults::Changed::Opened(_)
                | vaults::Changed::Closed(_)
                | vaults::Changed::Edited(_)
                | vaults::Changed::Nonces
                | vaults::Changed::WalletSaved(..) => FlowFx::<SpendBackup>::none(),
            };
        }
        if let Notice::Shared(Changed::Session(
            session::Changed::FileCame(_) | session::Changed::FileGone(_),
        )) = n
        {
            self.card_psbts_follow(cx);
        }
        // A sheet that came in by a stick is read too, while What do you have? may show it.
        if let Notice::Shared(Changed::Session(
            session::Changed::FileCame(_) | session::Changed::FileGone(_),
        )) = n
            && self.open_page() == Page::Holding
        {
            let fx = self.sheets_follow(cx);
            return fx.and(if self.vault_lacks_wallet(cx) {
                self.opens_itself(cx)
            } else {
                FlowFx::<SpendBackup>::none()
            });
        }
        FlowFx::<SpendBackup>::none()
    }

    /// The person ended the flow: it holds no secret, only public values (the seed words and
    /// any passphrase are the session's).
    fn discard(&mut self) {}

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        match m {
            Own::TypeWords | Own::StrayPass(_) if !view.facts.may_load_keys() => {
                Some(Refusal::KeysMayNotLoad)
            }
            Own::Stick => stick_refusal(view),
            Own::Begin { .. }
            | Own::SpendFrom(_)
            | Own::Walkthrough
            | Own::SeedWallet(_)
            | Own::OpenWallet(_)
            | Own::Restore
            | Own::CarryOn
            | Own::Shown
            | Own::Scan
            | Own::ScanDescription
            | Own::ScanPsbt
            | Own::PowerOff
            | Own::TypeWords
            | Own::Unsure
            | Own::Everything
            | Own::NoDescription
            | Own::NoMoney
            | Own::Shape(_)
            | Own::Field(_)
            | Own::KeyScanned(_)
            | Own::KeyRead { .. }
            | Own::StrayPass(_)
            | Own::Passphrase(_)
            | Own::Again(_)
            | Own::Typed { .. }
            | Own::Made { .. }
            | Own::Marked
            | Own::Spending(_)
            | Own::Scanned { .. }
            | Own::Filed(_)
            | Own::Read { .. }
            | Own::SheetRead { .. }
            | Own::TakeFile(_)
            | Own::TakeWords
            | Own::Remake(..)
            | Own::Added { .. }
            | Own::Confirm
            | Own::Which(_)
            | Own::Decline
            | Own::Confirmed { .. }
            | Own::Came { .. }
            | Own::CameAs { .. }
            | Own::NotASeed
            | Own::KeysWait
            | Own::NotLoaded(_)
            | Own::More(_)
            | Own::MoreAddresses
            | Own::Choose(_)
            | Own::UseFile(_)
            | Own::Rebuild
            | Own::UsePsbt(_)
            | Own::Unlock(_)
            | Own::LoadFrom(_)
            | Own::Lock
            | Own::ShowWallet
            | Own::StartOver
            | Own::StartOverSure
            | Own::StartOverNot
            | Own::Sample => None,
        }
    }

    fn cancelled(&mut self) -> Ending {
        self.forget_opening();
        self.start_over();
        Ending::Cancelled
    }
}

/// What a spend of a wallet needs, and whether its script states it: the quorum of a multisig, else
/// the fewest seeds of any way to spend, every seed of a MuSig2 wallet among them (`main`'s
/// `Session::quorum`).
#[must_use]
pub fn needed(w: &WalletView) -> (usize, bool) {
    let stated = session::stated_quorum(&w.policy).is_some();
    (session::seeds_needed(&w.policy), stated)
}

/// Why a stick's files cannot be copied now (`main`'s `stick_row`): no stick is listed (storage
/// attached but not listed is none), or something secret is held or a vault is open and the lock
/// comes first.
fn stick_refusal(view: &View<'_>) -> Option<Refusal> {
    let sticks = &view.facts.sticks;
    if sticks.listed.is_empty() {
        return Some(Refusal::NoStick(view.facts.medium));
    }
    (view.session.keys().holds_secret() || view.vaults.current().is_some())
        .then_some(Refusal::LockFirst(view.facts.medium))
}
