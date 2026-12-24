//! A wallet opened from what came in: a description, split sheets and seeds alone, with the
//! session's part played by `Desk`, which answers each change the flow asks for.

use std::collections::VecDeque;

use faraday_app_test::{Seen, TestView, seen};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_kernel::session::{
    self, AddRefusal, Arrival, Arrived, Change, Confirm, Done, FileKind, WalletSource, WalletView,
};
use faraday_kernel::shared::{self, AnyChange};
use faraday_kernel::{Carried, Feature, FileId, FlowMsg, ScanFor, StepFlow, WalletId, route};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::bytes::Bytes;
use faraday_present::ShowFlow;
use faraday_strings::EN;
use faraday_testkit::savings;
use faraday_text::Text;

use super::{Held, drawn_in, held_session, loaded_seeds_on, marked, press_in};
use crate::{Came, Kind, Msg, Out, Own, SpendBackup, State, Step};

/// The session's side of the tests: what it holds, the bytes of its files, and what it removed.
pub(super) struct Desk {
    pub(super) tv: TestView,
    pub(super) held: Held,
    files: Vec<Vec<u8>>,
    minted: u32,
    /// What the notes posted say, in order.
    noted: Vec<String>,
}

impl Desk {
    pub(super) fn new() -> Desk {
        let (mut held, _) = held_session();
        held.wallets.clear();
        Desk {
            tv: TestView::device().with_selftest_passed(),
            held,
            files: Vec::new(),
            minted: 10,
            noted: Vec::new(),
        }
    }

    /// A file in the Inbox, its bytes kept.
    pub(super) fn file(&mut self, name: &str, kind: FileKind, bytes: &[u8]) -> FileId {
        let id = FileId::minted(u32::try_from(self.files.len()).unwrap_or(0));
        self.files.push(bytes.to_vec());
        let c = faraday_app_test::test_compute();
        if let Some(psbt) = faraday_psbt::Psbt::read(c, bytes) {
            let seen = faraday_psbt::verify::PsbtSeen::of(&psbt);
            self.held.psbts.push((id, seen));
        }
        if kind == FileKind::Wallet {
            self.describes(id, &Text::from_utf8_lossy(bytes));
        }
        self.held.inbox.push(session::FileView {
            id,
            name: Text::of(name),
            kind,
            secret: false,
        });
        id
    }

    /// The wallet the file describes, once however many files describe it.
    fn describes(&mut self, file: FileId, text: &Text) {
        let c = faraday_app_test::test_compute();
        let Ok(policy) = faraday_intake::wallet::read_wallet(c, text) else {
            return;
        };
        let descriptor = policy.same_text();
        let wallets = &mut self.held.found.wallets;
        match wallets.iter_mut().find(|w| w.descriptor == descriptor) {
            Some(w) => w.files.push(file),
            None => wallets.push(session::FoundWallet {
                name: Text::of("found"),
                descriptor,
                files: vec![file],
                keys: Vec::new(),
                shape: Text::of(""),
                needed: 1,
                seeds_here: 0,
                loaded: None,
            }),
        }
    }

    /// The tab the next process starts with, on what a lock kept.
    pub(super) fn restart(&mut self, into: &mut Carried) -> (State, Vec<Out>) {
        let (mut flow, fx) = {
            let mut cx = self.tv.ctx();
            cx.view.session = &self.held;
            <SpendBackup as Feature>::start(into, &cx)
        };
        let outs = self.settle(&mut flow, seen(fx));
        (flow, outs)
    }

    /// The wallet added; one already held is the one held, as the session has it.
    fn add(&mut self, shown: Confirm) -> WalletId {
        let same = shown.policy.same_text();
        if let Some(held) = self
            .held
            .wallets
            .iter()
            .find(|w| w.policy.same_text() == same)
        {
            return held.id;
        }
        self.minted += 1;
        let id = WalletId::minted(self.minted);
        self.held.wallets.push(WalletView {
            id,
            name: shown.name.unwrap_or_else(|| Text::of("Wallet 1")),
            policy: shown.policy,
            source: shown.source,
            checked: false,
            network: self.held.keys.network(),
            ticks: Vec::new(),
        });
        id
    }

    /// What the session answers: a wallet of several keys waits for its sheet (F254).
    fn answer(&mut self, change: AnyChange) -> Done {
        let AnyChange::Session(change) = change else {
            panic!("the flow asks the session alone");
        };
        match change {
            Change::PutInbox(put) => {
                let bytes = put.bytes.expose().to_vec();
                let kind = if bytes.starts_with(b"psbt") {
                    FileKind::Psbt
                } else if bytes.starts_with(b"# Partial") {
                    FileKind::Share
                } else {
                    FileKind::Wallet
                };
                let file = self.file(put.name.as_str(), kind, &bytes);
                Done::PutInbox(Ok(Arrived {
                    file,
                    name: put.name,
                    how: Arrival::Listed,
                }))
            }
            Change::ReadFile(read) => {
                let at = self.held.inbox.iter().position(|f| f.id == read.0);
                let at = at.unwrap_or_else(|| panic!("the file asked for is in Files"));
                Done::ReadFile(Ok(Bytes::new(self.files[at].clone())))
            }
            Change::AddWallet(add) => {
                let shown = Confirm {
                    policy: add.policy,
                    name: add.name,
                    source: add.source,
                };
                Done::AddWallet(if shown.policy.keys().len() > 1 {
                    Err(AddRefusal::Unconfirmed(shown))
                } else {
                    Ok(self.add(shown))
                })
            }
            Change::ConfirmWallet(confirm) => Done::ConfirmWallet(Ok(self.add(confirm.0))),
            Change::RemoveWallet(gone) => {
                self.held.wallets.retain(|w| w.id != gone.0);
                Done::RemoveWallet(Ok(()))
            }
            Change::MarkChecked(marked) => {
                for w in self.held.wallets.iter_mut().filter(|w| w.id == marked.0) {
                    w.checked = true;
                }
                Done::MarkChecked(Ok(()))
            }
            _ => panic!("the flow asks the session for nothing else here"),
        }
    }

    /// Everything the effects lead to, answered until nothing is left: what went up.
    fn settle(&mut self, flow: &mut State, first: Seen<Msg, Out>) -> Vec<Out> {
        let mut outs = Vec::new();
        let mut left = VecDeque::from([first]);
        while let Some(fx) = left.pop_front() {
            outs.extend(fx.outs);
            for n in &fx.notes {
                self.noted
                    .push(faraday_app_test::with_show(|show| match n.words(show) {
                        faraday_kernel::Line::Fixed(t) => t.to_owned(),
                        faraday_kernel::Line::Filled(t) => t.as_str().to_owned(),
                    }));
            }
            let mut next: Vec<Msg> = fx.thens;
            for change in fx.changes {
                let (request, reply) = faraday_app_test::changed(change);
                let gone = match &request {
                    AnyChange::Session(Change::RemoveWallet(gone)) => Some(gone.0),
                    _ => None,
                };
                next.push(reply(shared::Done::Session(self.answer(request))).0);
                if let Some(id) = gone {
                    outs.extend(self.told_gone(flow, id));
                }
            }
            for msg in next {
                let mut cx = self.tv.ctx();
                cx.view.session = &self.held;
                left.push_back(seen(route::<SpendBackup>(flow, msg, &cx)));
            }
        }
        outs
    }

    pub(super) fn send(&mut self, flow: &mut State, own: Own) -> Vec<Out> {
        let mut cx = self.tv.ctx();
        cx.view.session = &self.held;
        let fx = seen(route::<SpendBackup>(flow, FlowMsg::Own(own), &cx));
        self.settle(flow, fx)
    }

    /// The session tells every feature that a wallet it held is gone.
    fn told_gone(&mut self, flow: &mut State, id: WalletId) -> Vec<Out> {
        let gone = session::Changed::WalletGone(id);
        self.notice(flow, &shared::Changed::Session(gone))
    }

    /// The message's effects with nothing answered yet.
    fn unanswered(&self, flow: &mut State, msg: Msg) -> Seen<Msg, Out> {
        let mut cx = self.tv.ctx();
        cx.view.session = &self.held;
        seen(route::<SpendBackup>(flow, msg, &cx))
    }

    /// What another owner tells of its change, with everything it leads to.
    pub(super) fn notice(&mut self, flow: &mut State, changed: &shared::Changed) -> Vec<Out> {
        let mut cx = self.tv.ctx();
        cx.view.session = &self.held;
        let notice = faraday_kernel::Notice::Shared(changed);
        let fx = seen(<SpendBackup as Feature>::notice(flow, &notice, &cx));
        self.settle(flow, fx)
    }

    /// The flow's Back.
    pub(super) fn back(&mut self, flow: &mut State) -> Vec<Out> {
        let mut cx = self.tv.ctx();
        cx.view.session = &self.held;
        let fx = seen(route::<SpendBackup>(flow, FlowMsg::Back, &cx));
        self.settle(flow, fx)
    }

    /// Presses the button the card draws with this label.
    pub(super) fn press(&mut self, flow: &mut State, label: &str) -> Vec<Out> {
        let mut cx = self.tv.ctx();
        cx.view.session = &self.held;
        let fx = press_in(flow, &cx, label);
        self.settle(flow, fx)
    }

    pub(super) fn draws(&self, flow: &State, label: &str) -> bool {
        let mut cx = self.tv.ctx();
        cx.view.session = &self.held;
        drawn_in(flow.inner(), &cx)
            .iter()
            .any(|(l, _, offered)| l == label && *offered)
    }

    /// The wallet confirmation sheet's two presses, where it is up.
    pub(super) fn sheet(&self, flow: &State) -> Option<(crate::Press, crate::Press)> {
        let mut cx = self.tv.ctx();
        cx.view.session = &self.held;
        faraday_app_test::with_show(|show| {
            flow.inner()
                .confirm_line(&cx.view, show)
                .map(|line| (line.hold, line.cancel))
        })
    }

    /// The account sheet's presses, where it is up: each account's, and Cancel's.
    pub(super) fn which(&self, flow: &State) -> Option<[crate::Press; 3]> {
        use faraday_present::account::Account;
        let mut cx = self.tv.ctx();
        cx.view.session = &self.held;
        faraday_app_test::with_show(|show| {
            let line = flow.inner().account_line(&cx.view, show)?;
            let choose = line.choose;
            Some([
                choose(Account::SingleSig),
                choose(Account::Silent),
                line.cancel,
            ])
        })
    }

    /// The sheet's hold, with everything it leads to.
    pub(super) fn hold(&mut self, flow: &mut State) {
        let Some((hold, _)) = self.sheet(flow) else {
            panic!("the wallet of several keys waits on its sheet");
        };
        let _ = self.send(flow, hold.into());
    }

    /// The form's count under this label.
    pub(super) fn count(&self, flow: &State, label: &str) -> usize {
        let mut cx = self.tv.ctx();
        cx.view.session = &self.held;
        let shown = faraday_app_test::with_show(|show| {
            let card = ShowFlow::card(flow.inner(), &cx.view, show).0;
            card.into_iter().find_map(|block| match block {
                Block::Stepper(m) if m.label.as_str() == label => Some(m.value),
                _ => None,
            })
        });
        shown.unwrap_or_else(|| panic!("the form counts {label}"))
    }

    /// Presses the form's plus beside Keys.
    pub(super) fn more_keys(&mut self, flow: &mut State) {
        let mut cx = self.tv.ctx();
        cx.view.session = &self.held;
        let plus = faraday_app_test::with_show(|show| {
            let card = ShowFlow::card(flow.inner(), &cx.view, show).0;
            card.into_iter().find_map(|block| match block {
                Block::Stepper(m) if m.label.as_str() == EN.seeds_keys => match m.plus {
                    Offered::Yes(press) => Some(press),
                    Offered::Refused(..) | Offered::No => None,
                },
                _ => None,
            })
        });
        let press = plus.unwrap_or_else(|| panic!("the form offers one key more"));
        let fx = seen(route::<SpendBackup>(flow, press.into(), &cx));
        let _ = self.settle(flow, fx);
    }

    /// What the card says.
    pub(super) fn said(&self, flow: &State) -> Vec<String> {
        let mut cx = self.tv.ctx();
        cx.view.session = &self.held;
        super::said_in(flow.inner(), &cx)
    }

    /// Whether the card says why the last thing was refused, in these words.
    pub(super) fn says(&self, flow: &State, words: &str) -> bool {
        let mut cx = self.tv.ctx();
        cx.view.session = &self.held;
        faraday_app_test::with_show(|show| {
            flow.inner()
                .failure(&cx.view, show)
                .is_some_and(|line| match line {
                    faraday_kernel::Line::Fixed(t) => t == words,
                    faraday_kernel::Line::Filled(t) => t.as_str() == words,
                })
        })
    }

    /// The flow on What do you have?.
    pub(super) fn holding(&mut self) -> State {
        let mut flow = {
            let mut cx = self.tv.ctx();
            cx.view.session = &self.held;
            <SpendBackup as Feature>::start(&mut Carried::empty(), &cx).0
        };
        {
            let mut cx = self.tv.ctx();
            cx.view.session = &self.held;
            super::start_walk_in(&mut flow, &cx);
        }
        assert_eq!(flow.inner().at(), Step::Holding);
        flow
    }

    fn scanned(&mut self, flow: &mut State, text: &str) -> Vec<Out> {
        let code = Bytes::new(text.as_bytes().to_vec());
        self.send(flow, Own::Scanned { psbt: false, code })
    }
}

/// The savings wallet's split sheet holding these of its keys.
pub(super) fn sheet_of(which: &[usize], name: &str) -> String {
    sheet_as(which, name, "P2WSH")
}

/// The same, of the script `format` names.
fn sheet_as(which: &[usize], name: &str, format: &str) -> String {
    let c = faraday_app_test::test_compute();
    let policy = faraday_bip::policy::WalletPolicy::parse_any(c, &savings())
        .unwrap_or_else(|e| panic!("{e:?}"));
    let mut out = format!("# Partial\nName: {name}\nPolicy: 2 of 3\nFormat: {format}\n");
    for &i in which {
        let key = &policy.keys()[i];
        let fp = key
            .fingerprint()
            .unwrap_or_else(|| panic!("a key with its origin"));
        out.push_str(&format!(
            "\nDerivation: m/48'/1'/0'/2'\n{fp}: {}\n",
            key.xpub()
        ));
    }
    out
}

/// Invariant: A scanned description of several keys is kept in Files and held on the sheet that shows its keys: the hold adds it, named by the session and not for the file the scan made, and opens Check the money; Cancel adds nothing and leaves the person on What do you have?.
/// Regression: The scan was read and nothing opened, or a wallet of several keys came in with no sheet, or its Cancel added it.
/// Owner: app
#[test]
fn a_scanned_description_waits_on_its_sheet_and_the_hold_opens_the_wallet() {
    let mut desk = Desk::new();
    let mut flow = desk.holding();
    let _ = desk.scanned(&mut flow, &savings());
    assert_eq!(desk.held.inbox.len(), 1, "the description is kept in Files");
    let (_, cancel) = desk
        .sheet(&flow)
        .expect("the sheet shows the wallet's keys");
    let _ = desk.send(&mut flow, cancel.into());
    assert!(desk.sheet(&flow).is_none());
    assert!(desk.held.wallets.is_empty());
    assert_eq!(flow.inner().at(), Step::Holding);

    let _ = desk.scanned(&mut flow, &savings());
    let (hold, _) = desk
        .sheet(&flow)
        .expect("the sheet shows the wallet's keys");
    let _ = desk.send(&mut flow, hold.into());
    let [wallet] = desk.held.wallets.as_slice() else {
        panic!("the hold adds the one wallet");
    };
    assert_eq!(wallet.name.as_str(), "Wallet 1", "a scan is no name");
    assert_eq!(flow.inner().wallet(), Some(wallet.id));
    assert_eq!(flow.inner().at(), Step::Check);
}

/// Invariant: Check the money says over the receive and the change addresses how many of the wallet's keys nothing vouches for: a key loaded here is not among them, nor one the person ticked, and with none left the line is gone.
/// Regression: The addresses of a wallet whose keys nobody had compared were shown with no caution, so another's key in the description went unseen.
/// Owner: app
#[test]
fn check_the_money_counts_the_keys_nothing_vouches_for() {
    let mut desk = Desk::new();
    let mut flow = desk.holding();
    let _ = desk.scanned(&mut flow, &savings());
    desk.hold(&mut flow);
    assert_eq!(flow.inner().at(), Step::Check);
    let many = |n: &str| faraday_strings::fill(EN.keycheck_receive_many, &[n]);
    let times = |desk: &Desk, flow: &State, words: &str| {
        let said = desk.said(flow);
        said.iter().filter(|l| *l == words).count()
    };
    assert_eq!(times(&desk, &flow, &many("3")), 2);

    desk.held.keys = loaded_seeds_on(Network::Testnet, 1);
    assert_eq!(times(&desk, &flow, &many("2")), 2);
    desk.held.wallets[0].ticks = vec![false, true, false];
    assert_eq!(times(&desk, &flow, EN.keycheck_receive_one), 2);
    desk.held.wallets[0].ticks = vec![false, true, true];
    assert_eq!(times(&desk, &flow, EN.keycheck_receive_one), 0);
}

/// Invariant: A text that describes no wallet is refused in words on the card and adds nothing, and the next thing read takes the words away.
/// Regression: A file that did not read did nothing at all, or its refusal stayed under the wallet opened after it.
/// Owner: app
#[test]
fn a_file_that_is_no_wallet_is_refused_in_words() {
    let mut desk = Desk::new();
    let mut flow = desk.holding();
    let words = |desk: &Desk, flow: &State| {
        let mut cx = desk.tv.ctx();
        cx.view.session = &desk.held;
        faraday_app_test::with_show(|show| flow.inner().failure(&cx.view, show).is_some())
    };
    let _ = desk.scanned(&mut flow, "wsh(not a wallet)");
    assert!(words(&desk, &flow));
    assert!(desk.held.wallets.is_empty());
    let _ = desk.scanned(&mut flow, &savings());
    assert!(!words(&desk, &flow));
}

/// Invariant: The split sheets that come in are put together by themselves: with a key still missing nothing opens and Rebuild is not drawn; with the last one the wallet stands on its sheet under the name the sheets carry, a Taproot one's too.
/// Regression: Rebuild was drawn for sheets that do not make the wallet, or the rebuilt wallet lost its name.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn split_sheets_open_the_wallet_once_they_are_whole() {
    for format in ["P2WSH", "P2TR"] {
        let mut desk = Desk::new();
        let mut flow = desk.holding();
        let _ = desk.scanned(&mut flow, &sheet_as(&[0, 1], "Ours", format));
        assert!(desk.sheet(&flow).is_none());
        assert!(!desk.draws(&flow, EN.spend_backup_rebuild_wallet));
        let _ = desk.scanned(&mut flow, &sheet_as(&[1, 2], "Ours", format));
        desk.hold(&mut flow);
        assert_eq!(desk.held.wallets.len(), 1);
        assert_eq!(desk.held.wallets[0].name.as_str(), "Ours");
        assert_eq!(flow.inner().at(), Step::Check);
    }
}

/// Invariant: What a file came to is said where the list does not tell it: a split sheet says how many of the wallet's keys are in hand while it is not whole, a description read with a described wallet open says one is open already, and a public key says it cannot sign.
/// Regression: Each was only listed, so a person took the second description as used, or a public key as one that signs.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn what_a_file_came_to_is_said() {
    let mut desk = Desk::new();
    let mut flow = desk.holding();
    let _ = desk.scanned(&mut flow, &sheet_of(&[0, 1], "Ours"));
    let part = faraday_strings::fill(EN.spend_backup_part_read_progress, &["1", "2", "3"]);
    assert_eq!(desk.noted, [part]);

    let mut desk = Desk::new();
    let mut flow = desk.holding();
    let _ = desk.scanned(&mut flow, &savings());
    desk.hold(&mut flow);
    assert!(desk.noted.is_empty(), "the wallet opened: {:?}", desk.noted);
    let _ = desk.scanned(&mut flow, &savings());
    let key = desk.file("key.txt", FileKind::Key, b"a public key");
    let _ = desk.send(&mut flow, Own::Filed(Some(key)));
    let said = [
        EN.spend_backup_wallet_description_read,
        EN.spend_backup_a_public_key,
    ];
    assert_eq!(desk.noted, said);
    assert_eq!(desk.held.wallets.len(), 1);
}

/// Invariant: Sheets of two wallets open nothing; with the one of another wallet removed from Files, the rest are read again and can be rebuilt.
/// Regression: Sheets of two wallets were put together as one, or a sheet removed kept spoiling the others.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn sheets_of_two_wallets_open_nothing_until_the_other_ones_go() {
    let mut desk = Desk::new();
    let mut flow = desk.holding();
    let _ = desk.scanned(&mut flow, &sheet_of(&[0, 1], "Ours"));
    let _ = desk.scanned(&mut flow, &sheet_of(&[2], "Theirs"));
    let _ = desk.scanned(&mut flow, &sheet_of(&[1, 2], "Ours"));
    assert!(desk.sheet(&flow).is_none());
    assert!(!desk.draws(&flow, EN.spend_backup_rebuild_wallet));

    let gone = desk.held.inbox.remove(1).id;
    desk.files.remove(1);
    let fx = {
        let mut cx = desk.tv.ctx();
        cx.view.session = &desk.held;
        let gone = shared::Changed::Session(session::Changed::FileGone(gone));
        let notice = faraday_kernel::Notice::Shared(&gone);
        seen(<SpendBackup as Feature>::notice(&mut flow, &notice, &cx))
    };
    let _ = desk.settle(&mut flow, fx);
    assert!(desk.draws(&flow, EN.spend_backup_rebuild_wallet));
    let _ = desk.press(&mut flow, EN.spend_backup_rebuild_wallet);
    assert!(desk.sheet(&flow).is_some());
}

/// The first test seed loaded on the test network, where its published words stand behind no
/// caution.
pub(super) fn one_seed() -> (Desk, Fingerprint) {
    let mut desk = Desk::new();
    desk.held.keys = loaded_seeds_on(Network::Testnet, 1);
    (desk, held_session().1[0])
}

/// Invariant: That's everything opens the one seed as a native segwit wallet with no sheet, and each "no money" opens the next kind in the place of the one before: the session never holds two wallets of one guess.
/// Regression: The ways of the guess made no wallet, or each way tried left its wallet in the session.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn each_way_of_the_guess_takes_the_place_of_the_wallet_before() {
    let (mut desk, seed) = one_seed();
    let mut flow = desk.holding();
    let _ = desk.send(
        &mut flow,
        Own::Came {
            seed,
            scanned: false,
        },
    );
    let _ = desk.press(&mut flow, EN.spend_backup_that_s_everything);
    assert_eq!(flow.inner().at(), Step::Check);
    let first = desk.held.wallets[0].policy.clone();
    assert!(matches!(
        desk.held.wallets[0].source,
        WalletSource::TypedWords
    ));
    let says = |desk: &Desk, flow: &State, words: &str| desk.said(flow).iter().any(|l| l == words);
    assert!(says(&desk, &flow, EN.spend_backup_open_online_wallet));

    let _ = desk.press(&mut flow, EN.spend_backup_no_money_shows);
    let _ = desk.press(&mut flow, EN.spend_backup_no_button);
    assert!(says(&desk, &flow, EN.spend_backup_open_this_one));
    let [second] = desk.held.wallets.as_slice() else {
        panic!("the wallet before is gone");
    };
    assert_ne!(second.policy.same_text(), first.same_text());
    assert_eq!(flow.inner().wallet(), Some(second.id));
    assert_eq!(
        flow.inner().guess_way().map(|w| w.kind),
        Some(Kind::Taproot)
    );
}

/// Invariant: A scanned seed brings the camera back while the wallet or its keys are missing and not once the wallet has all it needs; a typed one never does.
/// Regression: The camera closed after the first seed of several, or came back over a wallet that was ready.
/// Owner: app
#[test]
fn the_camera_comes_back_only_while_more_is_needed() {
    let (mut desk, seed) = one_seed();
    let mut flow = desk.holding();
    let outs = desk.send(
        &mut flow,
        Own::Came {
            seed,
            scanned: false,
        },
    );
    assert!(outs.is_empty(), "a typed seed opens no camera");
    let outs = desk.send(
        &mut flow,
        Own::Came {
            seed,
            scanned: true,
        },
    );
    assert!(matches!(outs.as_slice(), [Out::Scan(ScanFor::Any)]));
    let _ = desk.press(&mut flow, EN.spend_backup_that_s_everything);
    let outs = desk.send(
        &mut flow,
        Own::Came {
            seed,
            scanned: true,
        },
    );
    assert!(outs.is_empty());
    assert_eq!(flow.inner().came(), [Came::Seed(seed)]);
}

/// Invariant: A PSBT used from Bring is the tab's spend: while it is unfinished the tab stays on Bring, and once every signature is in, Put everything away is open, whose Done gives the finished spend up. A spend begun elsewhere moves nothing.
/// Regression: The finished spend left the person on Bring, or another page's spend moved the walk.
/// Owner: app
#[test]
fn the_finished_spend_opens_put_everything_away() {
    let mut desk = Desk::new();
    let policy = held_session().0.wallets.remove(0);
    let id = policy.id;
    desk.held.wallets.push(policy);
    let psbt = desk.file("pay.psbt", FileKind::Psbt, b"psbt");
    let mut flow = desk.holding();
    let _ = desk.send(&mut flow, Own::Choose(id));
    {
        let mut cx = desk.tv.ctx();
        cx.view.session = &desk.held;
        assert_eq!(
            marked(press_in(&mut flow, &cx, EN.spend_backup_yes_my_money)),
            id
        );
        let _ = seen(route::<SpendBackup>(
            &mut flow,
            FlowMsg::Open(Step::Bring),
            &cx,
        ));
    }
    let spending = |finished| {
        Own::Spending(Some(session::SpendOpen {
            wallet: Some(id),
            source: Text::of("pay.psbt"),
            txid: [0; 32],
            begun: true,
            finished,
        }))
    };
    let _ = desk.send(&mut flow, spending(true));
    assert_eq!(flow.inner().at(), Step::Bring, "another page's spend");
    let outs = desk.send(&mut flow, Own::UsePsbt(psbt));
    assert!(matches!(outs.as_slice(), [Out::UsePsbt(f)] if *f == psbt));
    let _ = desk.send(&mut flow, spending(false));
    assert_eq!(flow.inner().at(), Step::Bring);
    let _ = desk.send(&mut flow, spending(true));
    assert_eq!(flow.inner().at(), Step::Away);
    // Done ends the finished spend with the tab, which begins again the next time.
    let outs = desk.press(&mut flow, EN.app_done);
    assert!(matches!(
        outs.as_slice(),
        [Out::GiveUp, Out::Leave(faraday_kernel::Ending::Finished)]
    ));
    assert_eq!(flow.inner().wallet(), None);
}

/// Invariant: An answer still on its way when Start over is pressed, a file's bytes or a wallet added, is not taken for the file opened after it: that file's own wallet is the one chosen.
/// Regression: The tab begun again counts its asks from the start, so the old file's answer comes under the new ask's number and its wallet is the one checked and spent from.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn a_late_answer_is_not_taken_for_the_file_opened_after_start_over() {
    for added in [false, true] {
        let (mut desk, seed) = one_seed();
        let [old, new] = [Kind::NativeSegwit, Kind::NestedSegwit].map(|kind| {
            let (text, _) = super::payers::paid_from(&desk, seed, kind);
            desk.file("wallet.txt", FileKind::Wallet, text.as_bytes())
        });
        let mut flow = desk.holding();
        let ask = |desk: &mut Desk, flow: &mut State, file| {
            let mut fx = desk.unanswered(flow, FlowMsg::Own(Own::UseFile(file)));
            if added {
                let (request, reply) = faraday_app_test::changed(fx.changes.remove(0));
                let msg = reply(shared::Done::Session(desk.answer(request))).0;
                fx = desk.unanswered(flow, msg);
            }
            assert_eq!(fx.changes.len(), 1, "one answer is on its way");
            fx
        };
        let late = ask(&mut desk, &mut flow, old);
        let _ = desk.send(&mut flow, crate::Press::StartOver.into());
        let own = ask(&mut desk, &mut flow, new);
        let _ = desk.settle(&mut flow, late);
        assert_eq!(flow.inner().wallet(), None);
        let _ = desk.settle(&mut flow, own);
        let chosen = flow.inner().wallet().expect("the new file's wallet");
        let chosen = desk.held.wallets.iter().find(|w| w.id == chosen);
        let found = &desk.held.found.wallets;
        let of_new = found.iter().find(|w| w.files.contains(&new));
        assert_eq!(
            chosen.map(|w| w.policy.same_text()),
            of_new.map(|w| w.descriptor.clone())
        );
    }
}

/// Invariant: Once every way of the guess showed no money, Scan more and Type a passphrase drop the guess and take its wallet out of the session; the first opens the camera, the second the sheet that replaces the seed that came in.
/// Regression: The wallet last guessed stayed loaded and chosen after its guess was given up, or the passphrase was asked for no seed.
/// Owner: app
/// Slow (over 0.1 s): each seed loaded and each wallet made derives keys.
#[test]
fn asking_again_takes_the_guessed_wallet_out() {
    for label in [EN.spend_backup_scan_more, EN.spend_backup_type_a_passphrase] {
        let (mut desk, seed) = one_seed();
        let mut flow = desk.holding();
        let came = Own::Came {
            seed,
            scanned: false,
        };
        let _ = desk.send(&mut flow, came);
        let _ = desk.press(&mut flow, EN.spend_backup_that_s_everything);
        let _ = desk.press(&mut flow, EN.spend_backup_no_money_shows);
        let _ = desk.press(&mut flow, EN.spend_backup_no_button);
        for _ in 0..3 {
            let _ = desk.press(&mut flow, EN.spend_backup_no_money_shows);
        }
        assert_eq!(desk.held.wallets.len(), 1);
        let outs = desk.press(&mut flow, label);
        assert!(desk.held.wallets.is_empty() && flow.inner().wallet().is_none());
        assert_eq!(flow.inner().at(), Step::Holding);
        if label == EN.spend_backup_scan_more {
            assert!(matches!(outs.as_slice(), [Out::Scan(ScanFor::Any)]));
        } else {
            let [Out::Ask(crate::Ask::ReplacePassphrase(of))] = outs.as_slice() else {
                panic!("the passphrase sheet is asked for");
            };
            assert_eq!(*of, seed);
        }
    }
}
