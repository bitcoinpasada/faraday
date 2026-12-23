//! A step's pick (04 §12.6.10, Rule V32): the flow declares what a step takes (`PickDecl`, a
//! `PickTake` per item) and this fill builds the template's `Pick` from it and `View::session`:
//! the groups in the pane's order (Keys, Wallets, Files, then the ways in), each row's icon,
//! head and line the pane's, its radio, checkbox or chevron, and its `Offered` from the flow's
//! gate. The flow is handed one item at a time and never the list.

use faraday_kernel::session::{FileView, KeyView, Mark, WalletView};
use faraday_kernel::{KeyId, Line, Show, View};
use faraday_organisms::session_pane::{PickGroup, PickKind, PickRow};
use faraday_organisms::{Icon, Offered, Pressed, Shown};
use faraday_strings::Strings;
use faraday_templates::flow::Pick;
use faraday_text::Text;

/// What a declaration asks of each item of one kind: the takes, none where it is not listed.
type Ask<'s, I, P> = Box<dyn Fn(&I) -> Vec<PickTake<P>> + 's>;

/// [`Ask`] for a declaration that reads what the step reads (a refusal the flow words from the
/// view and the wording).
type AskIn<'s, I, P> = Box<dyn Fn(&I, &View<'_>, &Show<'_>) -> Vec<PickTake<P>> + 's>;

/// What a declaration asks of each key, by its handle and its view.
type AskKey<'s, P> = Box<dyn Fn(KeyId, &KeyView<'_>) -> Vec<PickTake<P>> + 's>;

/// The ways in a step names: the opener, the part's read view and the flow's press for the
/// part's.
type WaysOf<'s, P> = (
    faraday_ways_in::Opening,
    faraday_ways_in::Read<'s>,
    fn(faraday_ways_in::Press) -> P,
);

/// A step's pick as the flow declares it: the question, which kinds it takes and, for each item
/// the fill hands it, what it takes; and its ways in. It has no order field and names no row
/// type: the fill builds the rows in the pane's order.
pub struct PickDecl<'s, P> {
    question: Line,
    /// The words a declared group with nothing in it shows in its rows' place.
    none: Option<&'static str>,
    keys: Option<AskKey<'s, P>>,
    /// What the flow holds apart from the session's keys (Convert's aezeed), each a row at the
    /// end of Keys.
    apart: Vec<Apart<P>>,
    wallets: Option<AskIn<'s, WalletView, P>>,
    files: Option<Ask<'s, FileView, P>>,
    ways: Option<WaysOf<'s, P>>,
}

impl<'s, P> PickDecl<'s, P> {
    /// A pick under its question, taking nothing yet.
    #[must_use]
    pub fn new(question: &'static str) -> Self {
        PickDecl::asking(Line::Fixed(question))
    }

    /// A pick under a question filled for the item it asks about ("Where does Key 2 come
    /// from?"), taking nothing yet.
    #[must_use]
    pub fn asking(question: Line) -> Self {
        PickDecl {
            question,
            none: None,
            keys: None,
            apart: Vec::new(),
            wallets: None,
            files: None,
            ways: None,
        }
    }

    /// The words a group the pick declares shows, under its heading, while it has nothing in it
    /// ("No cosigner's copy in Files"). Without them an empty group is left out.
    #[must_use]
    pub fn none(mut self, words: &'static str) -> Self {
        self.none = Some(words);
        self
    }

    /// Takes keys: the fill asks once for each key the session holds. No take: the key is not
    /// listed; two or more: a row each (Lightning's two nodes of one key).
    #[must_use]
    pub fn keys<T: IntoIterator<Item = PickTake<P>>>(
        mut self,
        take: impl Fn(KeyId, &KeyView<'_>) -> T + 's,
    ) -> Self {
        self.keys = Some(Box::new(move |id, k| take(id, k).into_iter().collect()));
        self
    }

    /// What the flow holds apart from the session's keys and offers as one (Convert's LND aezeed
    /// or SLIP-39 set it was handed: not a key of the session): a row at the end of Keys with the
    /// head and the line the flow gives it, and its take.
    #[must_use]
    pub fn apart(mut self, head: Text, line: Text, take: PickTake<P>) -> Self {
        self.apart.push(Apart { head, line, take });
        self
    }

    /// Takes wallets, asked once for each loaded wallet.
    #[must_use]
    pub fn wallets<T: IntoIterator<Item = PickTake<P>>>(
        mut self,
        take: impl Fn(&WalletView) -> T + 's,
    ) -> Self {
        self.wallets = Some(Box::new(move |w, _, _| take(w).into_iter().collect()));
        self
    }

    /// Takes wallets as [`wallets`](Self::wallets), the closure given the view and the wording
    /// too: where a wallet is refused for what the session or the product's facts say, and the
    /// flow words why (Sign a message's wallets).
    #[must_use]
    pub fn wallets_in<T: IntoIterator<Item = PickTake<P>>>(
        mut self,
        take: impl Fn(&WalletView, &View<'_>, &Show<'_>) -> T + 's,
    ) -> Self {
        self.wallets = Some(Box::new(move |w, v, sh| {
            take(w, v, sh).into_iter().collect()
        }));
        self
    }

    /// Takes held files, asked once for each file of the Inbox.
    #[must_use]
    pub fn files<T: IntoIterator<Item = PickTake<P>>>(
        mut self,
        take: impl Fn(&FileView) -> T + 's,
    ) -> Self {
        self.files = Some(Box::new(move |f| take(f).into_iter().collect()));
        self
    }

    /// The step's ways in: an opener of the ways-in part, the part's read view, and the flow's
    /// press that carries the part's.
    #[must_use]
    pub fn ways(
        mut self,
        opening: faraday_ways_in::Opening,
        part: faraday_ways_in::Read<'s>,
        lift: fn(faraday_ways_in::Press) -> P,
    ) -> Self {
        self.ways = Some((opening, part, lift));
        self
    }
}

/// One item the flow holds apart from the session: its head, its line and what the step takes.
struct Apart<P> {
    head: Text,
    line: Text,
    take: PickTake<P>,
}

/// What the step takes of one item.
pub struct PickTake<P> {
    chosen: bool,
    press: P,
    refused: Option<Text>,
    line: Option<Text>,
    head: Option<Text>,
    several: bool,
    opens: bool,
}

impl<P> PickTake<P> {
    /// The item, chosen (ticked, where `several`) or not, and what a press on it sends.
    #[must_use]
    pub fn of(chosen: bool, press: P) -> Self {
        PickTake {
            chosen,
            press,
            refused: None,
            line: None,
            head: None,
            several: false,
            opens: false,
        }
    }

    /// Refused for its reason: the row stays, dimmed, the reason as its line, no press.
    #[must_use]
    pub fn refused(mut self, reason: Text) -> Self {
        self.refused = Some(reason);
        self
    }

    /// Refused for the reason a flow's own wording gives (its `Worded` line).
    #[must_use]
    pub fn refused_by(self, why: Line) -> Self {
        self.refused(match why {
            Line::Fixed(s) => Text::of(s),
            Line::Filled(t) => t,
        })
    }

    /// The flow's own second line, in place of the pane's.
    #[must_use]
    pub fn line(mut self, line: Text) -> Self {
        self.line = Some(line);
        self
    }

    /// One of several rows of one key: the row's own head, naming the row and the key
    /// (Lightning's "ldk-node · {key}"); its line stays the pane's key line.
    #[must_use]
    pub fn head(mut self, head: Text) -> Self {
        self.head = Some(head);
        self
    }

    /// The step takes several: a checkbox, `chosen` meaning ticked (Restore's share files).
    #[must_use]
    pub fn several(mut self) -> Self {
        self.several = true;
        self
    }

    /// A press opens the item and chooses nothing: the chevron (Spend from a backup's wallets).
    #[must_use]
    pub fn opens(mut self) -> Self {
        self.opens = true;
        self
    }
}

/// A wallet's name as the pane shows it: its own, or the default where it has none.
#[must_use]
pub fn wallet_name(w: &WalletView, s: &Strings) -> Text {
    Text::of(name_or_default(w.name.as_str(), s))
}

/// `name`, or the default a wallet with none is shown under.
pub(crate) fn name_or_default<'a>(name: &'a str, s: &Strings) -> &'a str {
    if name.is_empty() {
        s.wallet_default_name
    } else {
        name
    }
}

/// A key's line as the pane shows it: its name where it differs from its fingerprint, a
/// passphrase mark, what it carries where a codex32 string of it was corrected
/// (`docs/CODEX32.md` §8.4) and the wallet that uses it ("No wallet uses it" otherwise).
#[must_use]
pub fn key_line(
    k: &faraday_keys::KeyInfo,
    mark: Option<Mark>,
    wallets: &[WalletView],
    s: &Strings,
) -> Text {
    let mut line = Text::new();
    if let Some(name) = k.own_name() {
        line.push_str(name);
        line.push_str(" \u{b7} ");
    }
    if k.has_passphrase {
        line.push_str(s.home_key_passphrase);
        line.push_str(" \u{b7} ");
    }
    if let Some(mark) = mark {
        line.push_str(crate::correction::mark_words(mark));
        line.push_str(" \u{b7} ");
    }
    let user = wallets.iter().find(|w| {
        w.policy
            .keys()
            .iter()
            .any(|key| key.fingerprint() == Some(k.fingerprint))
    });
    match user {
        Some(w) => line.push_str(&Text::fill(
            s.home_key_used_by,
            &[wallet_name(w, s).as_str()],
        )),
        None => line.push_str(s.home_card_no_wallet_uses_it),
    }
    line
}

/// The rows of one item's takes, each from its take: its own head or the item's, its own line,
/// its reason where refused, or the item's line.
fn rows<'s, P, A: Pressed>(
    takes: Vec<PickTake<P>>,
    (icon, head, line): (Icon, &Text, &Text),
    own: &dyn Fn(P) -> Offered<A>,
) -> Vec<PickRow<'s, A>> {
    takes
        .into_iter()
        .map(|t| {
            let kind = if t.opens {
                PickKind::Opens
            } else if t.several {
                PickKind::Tick { ticked: t.chosen }
            } else {
                PickKind::Pick { chosen: t.chosen }
            };
            let head = t.head.unwrap_or_else(|| head.duplicate());
            let (line, offered) = match t.refused {
                Some(why) => (why, Offered::No),
                None => (t.line.unwrap_or_else(|| line.duplicate()), own(t.press)),
            };
            #[allow(
                clippy::disallowed_methods,
                reason = "V32: the fill is the one builder of a pick's rows"
            )]
            let row = PickRow::new(icon, Shown::made(head), Shown::made(line), kind, offered);
            row
        })
        .collect()
}

/// The template's `Pick` from the step's declaration and what the session holds: Keys, Wallets,
/// Files, then the ways in, under "Other ways in" while anything is listed and "Ways in" when
/// nothing is; an empty group is left out, or stands with the declaration's words for none.
/// `own` is the flow's gate for its own presses, `wrap` the flow's press that carries one of its
/// own (a way in's, which the part answers).
pub(crate) fn build<'s, P: Pressed, A: Pressed>(
    decl: PickDecl<'s, P>,
    view: &View<'s>,
    show: &Show<'s>,
    own: &dyn Fn(P) -> Offered<A>,
    wrap: fn(P) -> A,
) -> Pick<'s, A> {
    let s = show.strings();
    let session = view.session;
    let mut groups = Vec::new();
    let mut listed = false;
    let none = decl.none;
    #[allow(
        clippy::disallowed_methods,
        reason = "V32: the fill is the one builder of a pick's groups"
    )]
    let mut group = |head: &'static str, rows: Vec<PickRow<'s, A>>| match (rows.is_empty(), none) {
        (false, _) => {
            listed = true;
            groups.push(PickGroup::new(Shown::plain(head), rows));
        }
        (true, Some(words)) => {
            groups.push(PickGroup::empty(Shown::plain(head), Shown::plain(words)));
        }
        (true, None) => {}
    };
    if decl.keys.is_some() || !decl.apart.is_empty() {
        let keys = session.keys();
        let mut found = Vec::new();
        for id in session.key_ids() {
            let Some(take) = &decl.keys else { break };
            let Some(k) = session.key(id) else { continue };
            let head = faraday_organisms::fp_text(k.fingerprint.0);
            let line = keys
                .position_of(k.fingerprint.0)
                .and_then(|i| keys.info(i))
                .map_or_else(Text::new, |info| {
                    key_line(info, session.key_mark(k.fingerprint), session.wallets(), s)
                });
            found.extend(rows(take(id, &k), (Icon::Keys, &head, &line), own));
        }
        for a in decl.apart {
            found.extend(rows(vec![a.take], (Icon::Keys, &a.head, &a.line), own));
        }
        group(s.session_group_keys, found);
    }
    if let Some(take) = &decl.wallets {
        let mut found = Vec::new();
        for w in session.wallets() {
            let head = wallet_name(w, s);
            let line = faraday_kernel::session::shape(&w.policy, s);
            found.extend(rows(take(w, view, show), (Icon::Wallet, &head, &line), own));
        }
        group(s.session_group_wallets, found);
    }
    if let Some(take) = &decl.files {
        let mut found = Vec::new();
        for f in session.inbox() {
            found.extend(rows(take(f), (Icon::File, &f.name, &Text::new()), own));
        }
        group(s.session_group_files, found);
    }
    let ways = decl.ways.map(|(opening, part, lift)| {
        let m = crate::help::ways_model(&crate::help::Ways::of(&part, opening, lift, |_| true));
        let head = if listed {
            s.pick_other_ways_in
        } else {
            s.pick_ways_in
        };
        (Shown::plain(head), m.map(wrap))
    });
    let question = match decl.question {
        Line::Fixed(words) => Shown::plain(words),
        Line::Filled(words) => Shown::made(words),
    };
    #[allow(
        clippy::disallowed_methods,
        reason = "V32: the fill is the one builder of a step's pick"
    )]
    let pick = Pick::new(question, groups, ways);
    pick
}
