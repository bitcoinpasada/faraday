use faraday_kernel::session::{WalletSource, WalletView};
use faraday_kernel::{Line, Refused, Show, View, Worded};
use faraday_organisms::session_pane::{Group, SessionPaneModel, SessionRow};
use faraday_organisms::{Icon, Shown};
use faraday_present::Present;
use faraday_text::Text;

use crate::wallets::fp_text;
use crate::{Model, Press, Refusal, Session, State};

impl Worded for Refusal {
    fn words(&self, _show: &Show<'_>) -> Line {
        match *self {}
    }
}

impl Refused for Refusal {}

impl Present for Session {
    type Model<'s> = Model<'s>;

    /// The session pane (`docs/SESSION-PANE.md`): Keys, Wallets, and the Waiting band at the foot;
    /// a group with no rows is left out, and nothing loaded shows its one line. Only what the
    /// session holds is here: the flows in progress, the jobs and the vaults' marks are the
    /// frame's to add.
    fn present<'s>(state: &'s State, _view: &View<'s>, show: &Show<'s>) -> Model<'s> {
        let s = show.strings();
        let pane = SessionPaneModel::empty(
            Shown::plain(s.home_box_heading),
            Shown::plain(s.session_nothing_loaded),
            false,
        );
        let wallets = state.wallets.views();
        let mut groups = Vec::new();
        let keys = key_rows(state, show);
        let wallet_rows = wallet_rows(wallets, show);
        let waiting = waiting_rows(state, show);
        for (label, rows, band) in [
            (s.session_group_keys, keys, false),
            (s.session_group_wallets, wallet_rows, false),
            (s.session_group_waiting, waiting, true),
        ] {
            if !rows.is_empty() {
                groups.push(Group {
                    label: Shown::plain(label),
                    rows,
                    band,
                });
            }
        }
        Model {
            pane: pane.holding(groups),
        }
    }
}

/// A row of the card: its second line wraps.
fn row<'s>(icon: Icon, head: Shown<'s>, sub: Shown<'s>, press: Press) -> SessionRow<'s, Press> {
    SessionRow {
        icon: icon.into(),
        head,
        sub,
        trailing: Shown::plain(""),
        accent: false,
        press,
        button: None,
        wrap: true,
        selected: false,
        open: None,
    }
}

/// Keys: every key held, its fingerprint, then its name when that differs, a passphrase mark and
/// the wallet that uses it ("No wallet uses it" otherwise). A press opens the key.
fn key_rows<'s>(state: &'s State, show: &Show<'s>) -> Vec<SessionRow<'s, Press>> {
    let s = show.strings();
    state
        .store
        .infos()
        .map(|(id, k)| {
            let fp = fp_text(k.fingerprint);
            let mut sub = Text::new();
            if !k.label.is_empty() && !k.label.eq_ignore_ascii_case(&fp) {
                sub.push_str(&k.label);
                sub.push_str(" \u{b7} ");
            }
            if k.has_passphrase {
                sub.push_str(s.home_key_passphrase);
                sub.push_str(" \u{b7} ");
            }
            let user = state.wallets.views().iter().find(|w| {
                w.policy
                    .keys()
                    .iter()
                    .any(|key| key.fingerprint() == Some(k.fingerprint))
            });
            match user {
                Some(w) => {
                    sub.push_str(&Text::fill(s.home_key_used_by, &[named(w, show).as_str()]))
                }
                None => sub.push_str(s.home_card_no_wallet_uses_it),
            }
            row(
                Icon::Keys,
                Shown::made(fp),
                Shown::made(sub),
                Press::Key(id),
            )
        })
        .collect()
}

/// A wallet's name: the one it was given, else the default.
fn named<'s>(w: &'s WalletView, show: &Show<'s>) -> Text {
    if w.name.is_empty() {
        Text::of(show.strings().wallet_default_name)
    } else {
        Text::of(w.name.as_str())
    }
}

/// Wallets: every wallet held, and where it came from.
fn wallet_rows<'s>(wallets: &'s [WalletView], show: &Show<'s>) -> Vec<SessionRow<'s, Press>> {
    let s = show.strings();
    wallets
        .iter()
        .map(|w| {
            let source = match &w.source {
                WalletSource::Made => Text::of(s.create_make_made_here),
                WalletSource::TypedWords => {
                    Text::fill(s.wallet_source_tag, &[s.spend_backup_typed_words])
                }
                WalletSource::TypedSeeds => Text::fill(s.wallet_source_tag, &[s.seeds_typed_seeds]),
                WalletSource::Vault(name) | WalletSource::Named(name) => {
                    Text::fill(s.wallet_source_tag, &[name.as_str()])
                }
            };
            row(
                Icon::Wallet,
                Shown::made(named(w, show)),
                Shown::made(source),
                Press::Wallet(w.id),
            )
        })
        .collect()
}

/// Waiting: each key held until its backup is written, then the files waiting to go to a stick.
fn waiting_rows<'s>(state: &'s State, show: &Show<'s>) -> Vec<SessionRow<'s, Press>> {
    use faraday_kernel::session::{Read, WaitingItem};
    let s = show.strings();
    let mut rows: Vec<SessionRow<'s, Press>> = state
        .waiting()
        .iter()
        .filter_map(|item| match item {
            WaitingItem::Held(id) => {
                let k = state.store.infos().find(|(key, _)| key == id)?.1;
                Some(row(
                    Icon::Keys,
                    Shown::made(fp_text(k.fingerprint)),
                    Shown::plain(s.mscheck_yours_waiting),
                    Press::Key(*id),
                ))
            }
            WaitingItem::Psbt(_) => None,
        })
        .collect();
    let files = state.outbox().len();
    if files > 0 {
        let noun = if files == 1 {
            s.compact_file_count_one
        } else {
            s.compact_file_count_many
        };
        rows.push(row(
            Icon::File,
            Shown::made(Text::fill("{} {}", &[&files.to_string(), noun])),
            Shown::plain(""),
            Press::Files,
        ));
    }
    rows
}
