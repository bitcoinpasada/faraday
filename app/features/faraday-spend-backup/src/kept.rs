//! What the tab keeps over a lock (`main`'s `spend_backup_kept`): where the person stood, and the
//! files that came in by their names, since a lock mints every file and wallet anew. Nothing
//! secret: a seed comes back from its vault, or not at all. The entry is lines of tab-separated
//! fields; one that does not read whole is none.

use faraday_kernel::session::WalletView;
use faraday_kernel::{Carried, CarryName, CarryValue, Ctx, FileId, FlowFx, Public, WalletId};
use faraday_port::bytes::Bytes;
use faraday_text::{Text, text};

use crate::{Came, Open, Out, Page, Route, SpendBackup};

/// The tab as a lock found it: kept in the mode it was in, as `main` kept nothing over a change of
/// mode.
pub const KEPT: CarryName = CarryName::new("spend_backup.kept", false, false);

/// The first line of the entry: what it is and its version.
const VERSION: &str = "spend-backup\t1";

/// What a lock keeps of the tab: public values only.
#[derive(Public, PartialEq, Eq)]
pub(crate) struct Kept {
    /// The tab was on screen, or the person was typing words for it: it shows again.
    pub(crate) active: bool,
    pub(crate) route: Option<Route>,
    pub(crate) open: Option<Open>,
    pub(crate) closed: Vec<Page>,
    /// The chosen wallet's id, the same in every process.
    pub(crate) wallet: Option<Text>,
    pub(crate) from_card: bool,
    /// The names of the files that came in, newest last.
    pub(crate) came: Vec<Text>,
}

/// A field the entry can hold: no tab and no line break.
fn field(t: &str) -> Option<&str> {
    (!t.is_empty() && !t.contains(['\t', '\n', '\r'])).then_some(t)
}

fn route_word(r: Route) -> &'static str {
    match r {
        Route::Vault => "vault",
        Route::Words => "words",
        Route::Paper => "paper",
    }
}

fn page(code: &str) -> Option<Page> {
    Page::kept(code.parse().ok()?)
}

impl CarryValue for Kept {
    fn encode(&self) -> Bytes {
        let mut out = Text::of(VERSION);
        if self.active {
            out.push_str("\nactive\t1");
        }
        if let Some(r) = self.route {
            out.push_str(&text!("\nroute\t{}", route_word(r)));
        }
        match self.open {
            Some(Open::Page(p)) => out.push_str(&text!("\nopen\t{}", p.code())),
            Some(Open::Spend) => out.push_str("\nopen\tspend"),
            None => {}
        }
        for p in &self.closed {
            out.push_str(&text!("\nclosed\t{}", p.code()));
        }
        if let Some(w) = self.wallet.as_deref().and_then(field) {
            out.push_str(&text!("\nwallet\t{w}"));
        }
        if self.from_card {
            out.push_str("\ncard\t1");
        }
        // A name that would not read back is left out: its file stays in Files.
        for name in self.came.iter().filter_map(|n| field(n)) {
            out.push_str(&text!("\ncame\t{name}"));
        }
        out.push_str("\n");
        Bytes::new(out.as_bytes().to_vec())
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let text = core::str::from_utf8(bytes).ok()?;
        let mut lines = text.lines();
        if lines.next()? != VERSION {
            return None;
        }
        let mut kept = Kept {
            active: false,
            route: None,
            open: None,
            closed: Vec::new(),
            wallet: None,
            from_card: false,
            came: Vec::new(),
        };
        for line in lines {
            match line.split_once('\t')? {
                ("active", "1") => kept.active = true,
                ("route", "vault") => kept.route = Some(Route::Vault),
                ("route", "words") => kept.route = Some(Route::Words),
                ("route", "paper") => kept.route = Some(Route::Paper),
                ("open", "spend") => kept.open = Some(Open::Spend),
                ("open", p) => kept.open = Some(Open::Page(page(p)?)),
                ("closed", p) => kept.closed.push(page(p)?),
                ("wallet", w) => kept.wallet = Some(Text::of(field(w)?)),
                ("card", "1") => kept.from_card = true,
                ("came", name) => kept.came.push(Text::of(field(name)?)),
                _ => return None,
            }
        }
        Some(kept)
    }
}

/// What a lock keeps that the state does not hold otherwise: all of it public.
#[derive(Public, Default)]
pub(crate) struct Lasting {
    /// The name of each file that came in.
    names: Vec<(FileId, Text)>,
    /// The id of the wallet last chosen, the same in every process, and its handle here.
    wallet: Option<Text>,
    of: Option<WalletId>,
    /// The tab is on screen, as far as its own messages say: a press marks it, a page left clears
    /// it.
    pub(crate) on_screen: bool,
    /// Add a key is open for words typed for the tab: leaving the tab for it is no leaving.
    pub(crate) typing: bool,
}

impl Lasting {
    /// The wallet chosen is gone from the session while the tab stands: none comes back.
    pub(crate) fn forget_wallet(&mut self) {
        self.wallet = None;
        self.of = None;
    }

    /// The wallet a lock found chosen has not come back.
    pub(crate) fn waits_for_wallet(&self) -> bool {
        self.wallet.is_some()
    }

    /// The tab begins again where it is.
    pub(crate) fn begun_again(&self) -> Lasting {
        Lasting {
            on_screen: self.on_screen,
            ..Lasting::default()
        }
    }

    /// A page is left: the tab's own, unless it was left for the words typed for it.
    pub(crate) fn left(&mut self) {
        self.on_screen &= core::mem::take(&mut self.typing);
    }
}

impl SpendBackup {
    /// Remembers what a lock keeps that the session alone can say: the names of the files that
    /// came in, and the chosen wallet's id.
    pub(crate) fn remember(&mut self, cx: &Ctx<'_>) {
        let known = |id: &FileId| self.lasting.names.iter().any(|(k, _)| k == id);
        let inbox = cx.view.session.inbox();
        let new: Vec<(FileId, Text)> = self
            .came()
            .iter()
            .filter_map(|c| match c {
                Came::File(id) if !known(id) => inbox.iter().find(|f| f.id == *id),
                Came::File(_) | Came::Seed(_) => None,
            })
            .map(|f| (f.id, f.name.clone()))
            .collect();
        self.lasting.names.extend(new);
        if self.wallet() != self.lasting.of
            && let Some(w) = self.wallet().and_then(|id| cx.view.session.wallet(id))
        {
            self.lasting.of = Some(w.id);
            self.lasting.wallet = Some(w.policy.id().to_hex());
        }
    }

    /// The wallet chosen before the lock is chosen again once the session holds it, its pages as
    /// they were.
    pub(crate) fn wallet_comes_back(&mut self, cx: &Ctx<'_>) {
        let same = |w: &&WalletView| Some(w.policy.id().to_hex()) == self.lasting.wallet;
        if self.wallet().is_none()
            && self.lasting.wallet.is_some()
            && let Some(w) = cx.view.session.wallets().iter().find(same)
        {
            self.lasting.of = Some(w.id);
            self.chosen_again(w.id);
        }
    }

    /// At a lock: the tab where it stood, once something came in or it is on screen.
    pub(crate) fn keep(&self, into: &mut Carried) {
        let active = self.lasting.on_screen;
        if self.route().is_none() && self.came().is_empty() && !active {
            return;
        }
        let named = |c: &Came| match c {
            Came::File(id) => {
                let known = self.lasting.names.iter().find(|(k, _)| k == id);
                known.map(|(_, name)| name.clone())
            }
            Came::Seed(_) => None,
        };
        into.put(
            KEPT,
            &Kept {
                active,
                route: self.route(),
                open: SpendBackup::open(self),
                closed: (0..Page::COUNT)
                    .filter_map(|code| Page::kept(u8::try_from(code).ok()?))
                    .filter(|p| self.closed(*p))
                    .collect(),
                wallet: self.lasting.wallet.clone(),
                from_card: self.from_card(),
                came: self.came().iter().filter_map(named).collect(),
            },
        );
    }

    /// After a lock: the tab where it stood, its files found in Files by their names, shown again
    /// where the lock found it on screen. With nothing kept, a new tab on its first page.
    pub(crate) fn start_kept(
        carried: &mut Carried,
        cx: &Ctx<'_>,
    ) -> (SpendBackup, FlowFx<SpendBackup>) {
        let fx = FlowFx::<SpendBackup>::none();
        let mut flow = SpendBackup::new();
        let Some(kept) = carried.take::<Kept>(KEPT) else {
            flow.card(Page::Map);
            flow.follow_loaded(&cx.view);
            return (flow, fx);
        };
        let inbox = cx.view.session.inbox();
        let came = kept
            .came
            .iter()
            .filter_map(|name| inbox.iter().find(|f| f.name == *name))
            .map(|f| Came::File(f.id))
            .collect();
        flow.stands_at((kept.route, kept.open), &kept.closed, kept.from_card, came);
        flow.lasting.wallet = kept.wallet;
        flow.lasting.on_screen = kept.active;
        let fx = if kept.active { fx.out(Out::Open) } else { fx };
        // Before the cards settle: the page open stays while its wallet is on its way back.
        let fx = fx.and(flow.opens_itself(cx));
        flow.settle(cx);
        let fx = fx.and(flow.sheets_follow(cx));
        (flow, fx)
    }
}
