//! Make a new wallet's rules: the kinds and their shape, the keys a slot takes and refuses, the
//! make and the session's answers, Check, taking back, the steps, what a lock leaves. The tests
//! call the flow's own methods; the runner that drives them is the kernel's.

use faraday_app_test::{Seen, TestView, changed, seen, test_compute};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{
    AddRefusal, Confirm, Done, Follow, Followed, KeyView, WalletSource, WalletView,
};
use faraday_kernel::shared::{AnyChange, Done as Reply};
use faraday_kernel::{AtLock, Ctx, Edits, FlowMsg, KeyId, Onward, StepFlow, WalletId, session};
use faraday_keys::Keys;
use faraday_organisms::content::Block;
use faraday_present::{FlowPress, ShowFlow};
use faraday_testkit::test_seeds;
use faraday_text::Text;

use crate::kind::{NewKind, OLD_SHARES_CODE};
use crate::msg::{Out, Own, Press};
use crate::state::MakeWallet;
use crate::steps::{Answer, Step};
use crate::{CosignerRefusal, Refusal, from_kept_code, key_for_slot};
use faraday_forms::Form;

mod card_making;
mod elsewhere;
mod in_place;
mod key_out;
mod made_of;
mod names;
mod scan_slot;
mod slot_file;
mod slot_pass;
mod stands;
mod vault_first;

/// The session a test reads: seeds added as keys, wallets given, and the keys it holds until
/// their backup is written (made here).
struct Session {
    keys: Keys,
    wallets: Vec<WalletView>,
    held: Vec<usize>,
    waiting: Vec<session::WaitingItem>,
    inbox: Vec<session::FileView>,
}

impl Session {
    fn of(seeds: &[usize]) -> Session {
        let mut keys = Keys::on(Network::Mainnet, true);
        for &i in seeds {
            let seed = &test_seeds()[i];
            keys.add_words(test_compute(), seed.words, seed.name, None)
                .expect("a test seed");
        }
        Session {
            keys,
            wallets: Vec::new(),
            held: Vec::new(),
            waiting: Vec::new(),
            inbox: Vec::new(),
        }
    }

    /// The keys at places `held` are held until their backup is written: keys made here.
    fn kept_until_backup(mut self, held: &[usize]) -> Session {
        self.waiting = held
            .iter()
            .map(|i| session::WaitingItem::Held(self.id(*i)))
            .collect();
        self.held = held.to_vec();
        self
    }

    /// A wallet of `kind` over keys `seeds` (places in this session), `m` to sign, at `account`.
    fn wallet(
        &self,
        id: u32,
        kind: NewKind,
        seeds: &[usize],
        m: usize,
        account: u32,
    ) -> WalletView {
        let texts: Vec<Text> = seeds.iter().map(|i| self.text(*i, kind, account)).collect();
        let policy =
            WalletPolicy::parse_any(test_compute(), &kind.descriptor(m, &texts)).expect("a policy");
        WalletView {
            id: WalletId::minted(id),
            name: Text::of("Held"),
            policy,
            source: WalletSource::Made,
            checked: false,
            network: Network::Mainnet,
            ticks: Vec::new(),
        }
    }

    fn with_wallets(mut self, wallets: Vec<WalletView>) -> Session {
        self.wallets = wallets;
        self
    }

    fn fp(&self, i: usize) -> Fingerprint {
        self.keys.info(i).expect("a key").fingerprint
    }

    fn id(&self, i: usize) -> KeyId {
        let _ = self.fp(i);
        KeyId::minted(u32::try_from(i).expect("few"))
    }

    /// Key `i`'s account text at `kind`'s derivation, account `account`.
    fn text(&self, i: usize, kind: NewKind, account: u32) -> Text {
        let spec = kind.spec(Network::Mainnet, account).expect("a spec");
        self.keys
            .key_text(test_compute(), i, &spec)
            .expect("a key")
            .expect("a key text")
    }
}

impl session::Read for Session {
    fn keys(&self) -> &Keys {
        &self.keys
    }

    fn key(&self, id: KeyId) -> Option<KeyView<'_>> {
        let at = (0..self.keys.len()).find(|i| self.id(*i) == id)?;
        let k = self.keys.info(at)?;
        Some(KeyView {
            fingerprint: k.fingerprint,
            name: &k.label,
            held: self.held.contains(&at),
            sample: false,
            made_online: false,
        })
    }

    fn key_ids(&self) -> Vec<KeyId> {
        (0..self.keys.len()).map(|i| self.id(i)).collect()
    }

    fn wallets(&self) -> &[WalletView] {
        &self.wallets
    }

    fn wallet(&self, id: WalletId) -> Option<&WalletView> {
        self.wallets.iter().find(|w| w.id == id)
    }

    fn waiting(&self) -> &[session::WaitingItem] {
        &self.waiting
    }

    fn inbox(&self) -> &[session::FileView] {
        &self.inbox
    }

    fn outbox(&self) -> &[session::FileView] {
        &[]
    }

    fn seeded(&self) -> bool {
        false
    }

    fn edits(&self) -> Edits {
        Edits::NONE
    }
}

fn view() -> TestView {
    TestView::device().with_selftest_passed()
}

fn cx<'a>(tv: &'a TestView, s: &'a Session) -> Ctx<'a> {
    let mut c = tv.ctx();
    c.view.session = s;
    c
}

type Fx = Seen<FlowMsg<Step, Own>, Out>;

/// A press the flow offers: the message is refused by nothing, and it is sent.
fn press(f: &mut MakeWallet, c: &Ctx<'_>, p: Press) -> Fx {
    let own = Own::from(p);
    assert!(
        StepFlow::refuses(f, &own, &c.view).is_none(),
        "the flow offers this press"
    );
    seen(StepFlow::own(f, own, c))
}

fn refused(f: &MakeWallet, c: &Ctx<'_>, p: Press) -> Option<Refusal> {
    StepFlow::refuses(f, &Own::from(p), &c.view)
}

fn forward(f: &mut MakeWallet, c: &Ctx<'_>) -> Result<Fx, Refusal> {
    StepFlow::forward(f, c).map(seen)
}

fn own_of(msg: FlowMsg<Step, Own>) -> Own {
    match msg {
        FlowMsg::Own(own) => own,
        _ => panic!("an answer is the flow's own message"),
    }
}

/// The session's answer to the first change of `fx`, which `check` reads before the flow gets
/// the answer back: what the flow sent, and the flow told the answer.
fn answer(
    f: &mut MakeWallet,
    c: &Ctx<'_>,
    fx: &mut Fx,
    given: Reply,
    check: impl FnOnce(&AnyChange),
) -> Fx {
    let (change, reply) = changed(fx.changes.remove(0));
    check(&change);
    let (msg, _) = reply(given);
    seen(StepFlow::own(f, own_of(msg), c))
}

fn session_done(d: Done) -> Reply {
    Reply::Session(d)
}

fn some_change(change: &AnyChange) -> &session::Change {
    match change {
        AnyChange::Session(c) => c,
        _ => panic!("a session change"),
    }
}

/// A flow opened on Keys for a multisig of two keys, two of two.
fn multi_keys(f: &mut MakeWallet, c: &Ctx<'_>) {
    let _ = press(f, c, Press::Kind(NewKind::Multi.index()));
    assert_eq!(f.at, Step::Quorum);
    let _ = press(f, c, Press::N(-1));
    let _ = forward(f, c).expect("Quorum moves on");
    assert_eq!(f.at, Step::Keys);
}

fn here(f: &mut MakeWallet, c: &Ctx<'_>, slot: u8, fp: Fingerprint) {
    let _ = press(f, c, Press::SlotHere(slot, fp));
}

/// The slot being picked, whose Scan its xpub the card draws.
fn picked(f: &MakeWallet) -> u8 {
    u8::try_from(f.draft.pick_open().expect("a slot is picked")).expect("a slot's number")
}

/// A cosigner's key text scanned for the slot being picked, taken and followed.
fn cosigner(f: &mut MakeWallet, c: &Ctx<'_>, text: &Text) {
    let slot = picked(f);
    let mut fx = seen(StepFlow::own(f, Own::Offered(slot, text.clone()), c));
    let net = faraday_bip::keys::Network::Mainnet;
    let mut followed = false;
    let after = answer(
        f,
        c,
        &mut fx,
        session_done(Done::Follow(Ok(Followed::Same))),
        |ch| {
            followed =
                matches!(some_change(ch), session::Change::Follow(Follow(n, _)) if *n == net);
        },
    );
    assert!(followed, "the key's network is followed first");
    assert!(after.changes.is_empty());
}

/// Invariant: A kind's number in a flow kept across a lock reads back as the same kind; 8 was a kind since removed and reads as none; 10 reads as a single key backed up as codex32 shares.
/// Regression: MuSig2 is given its place in the list as its number, so a flow kept before a kind was added resumes as another kind.
/// Owner: app
#[test]
fn a_kept_kinds_number_reads_back_as_the_same_kind() {
    for kind in NewKind::ALL {
        assert_eq!(NewKind::from_code(kind.code()), Some(kind));
    }
    assert_eq!(NewKind::MuSig.code(), 9);
    assert_eq!(NewKind::from_code(8), None);
    assert_eq!(NewKind::from_code(11), None);
    assert_eq!(
        from_kept_code(OLD_SHARES_CODE),
        Some((NewKind::NativeSegwit, Some(Form::Codex32)))
    );
}

/// Invariant: A multisig has 2 to 15 keys with a slot for each, and m stays from 1 to n, as the person steps them and as a kind change carries them; a single key has one slot and no quorum.
/// Regression: The stepper runs m past n or n below 2 or above 15, or a kind change keeps the slots of a multisig under a single key, so a wallet is made of a quorum no descriptor holds.
/// Owner: app
#[test]
fn a_multisig_has_two_to_fifteen_keys_and_m_stays_within_them() {
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    let _ = press(&mut f, &c, Press::Kind(NewKind::Multi.index()));
    assert!(matches!(
        StepFlow::answer(&f, Step::Quorum),
        Some(Answer::Quorum { m: 2, n: 3 })
    ));
    // The card draws the minus and plus of each stepper: press them past their ends.
    for _ in 0..4 {
        let _ = press(&mut f, &c, Press::M(-1));
    }
    assert_eq!(f.draft.m, 1);
    for _ in 0..4 {
        let _ = press(&mut f, &c, Press::M(1));
    }
    assert_eq!(f.draft.m, 3);
    for _ in 0..15 {
        let _ = press(&mut f, &c, Press::N(-1));
    }
    assert_eq!((f.draft.m, f.draft.n, f.draft.slots.len()), (2, 2, 2));
    for _ in 0..15 {
        let _ = press(&mut f, &c, Press::N(1));
    }
    assert_eq!((f.draft.m, f.draft.n, f.draft.slots.len()), (2, 15, 15));
    // A single key has one slot and no quorum; the steps are its own.
    let mut one = MakeWallet::past_vault();
    let _ = press(&mut one, &c, Press::Kind(NewKind::NativeSegwit.index()));
    assert_eq!(one.draft.slots.len(), 1);
    assert_eq!(
        StepFlow::steps(&one).list,
        vec![
            Step::Vault,
            Step::Kind,
            Step::BackupForm,
            Step::Keys,
            Step::Check
        ]
    );
    assert!(matches!(
        refused(&one, &c, Press::M(1)),
        Some(Refusal::NotOffered)
    ));
    // Back to Kind with fifteen slots: a single key's kind leaves one.
    let _ = StepFlow::back(&mut f);
    assert_eq!(f.at, Step::Kind);
    let _ = press(&mut f, &c, Press::Kind(NewKind::Taproot.index()));
    assert_eq!(f.draft.slots.len(), 1);
}

/// Invariant: MuSig2's card draws no signatures-needed stepper, and a change of its keys' number carries m with it, so every key signs.
/// Regression: The quorum stepper lets MuSig2's m drop under its n, so a wallet is made that the keys cannot all sign for.
/// Owner: app
#[test]
fn musig_signs_with_every_key() {
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    let _ = press(&mut f, &c, Press::Kind(NewKind::MuSig.index()));
    assert_eq!((f.draft.m, f.draft.n), (3, 3));
    assert!(
        !drawn_presses(&f, &tv, &s)
            .iter()
            .any(|p| matches!(p, Press::M(_)))
    );
    let _ = press(&mut f, &c, Press::N(-1));
    assert_eq!((f.draft.m, f.draft.n), (2, 2));
    let _ = press(&mut f, &c, Press::N(1));
    assert_eq!((f.draft.m, f.draft.n), (3, 3));
}

/// Invariant: A bare xpub without its origin is refused, as a file's key, as an offered one and as a typed one; a key with its origin at the kind's derivation is taken.
/// Regression: A key without `[fingerprint/path]` is taken for a slot on a guessed path, so the wallet's addresses are not the signer's.
/// Owner: app
#[test]
fn a_bare_xpub_without_its_origin_is_refused() {
    let other = Session::of(&[2]);
    let with_origin = other.text(0, NewKind::Multi, 0);
    let bare = Text::of(with_origin.split_once(']').expect("an origin").1);
    assert!(matches!(
        key_for_slot(NewKind::Multi, false, &bare),
        Err(CosignerRefusal::OriginMissing)
    ));
    assert_eq!(
        key_for_slot(NewKind::Multi, false, &with_origin).expect("a key"),
        with_origin
    );
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    let fx = seen(StepFlow::own(&mut f, Own::Offered(0, bare), &c));
    assert!(fx.changes.is_empty(), "no key is followed or taken");
    assert!(matches!(
        f.failed,
        Some(Refusal::Cosigner(CosignerRefusal::OriginMissing))
    ));
    assert_eq!(f.draft.filled(), 0);
    cosigner(&mut f, &c, &with_origin);
    assert_eq!(f.draft.filled(), 1);
}

/// Invariant: A slot takes a key the session holds, or a cosigner's key with its origin given; a key the session does not hold, or one already in another slot, is refused, and a slot left empty or for later stops the make.
/// Regression: A slot takes a fingerprint the session no longer holds, or the same key twice, so the wallet cannot be signed or repeats a signer.
/// Owner: app
#[test]
fn a_slot_takes_a_held_key_once_and_the_make_needs_every_slot() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    let stranger = Session::of(&[2]).fp(0);
    assert!(matches!(
        refused(&f, &c, Press::SlotHere(0, stranger)),
        Some(Refusal::NotHeld)
    ));
    here(&mut f, &c, 0, s.fp(0));
    assert!(matches!(
        refused(&f, &c, Press::SlotHere(1, s.fp(0))),
        Some(Refusal::KeyTaken { slot: 1, other: 0 })
    ));
    assert!(matches!(forward(&mut f, &c), Err(Refusal::SlotEmpty(1))));
    let _ = press(&mut f, &c, Press::SlotLater(1));
    assert!(matches!(forward(&mut f, &c), Err(Refusal::SlotLater(1))));
}

/// Invariant: The make adds the wallet the slots describe to the session as made here, and the session's answer opens Check; Check's Continue marks it checked and hands on.
/// Regression: The make sends another policy than the slots, treats a refusal as made, or Check hands on before the session marks the wallet.
/// Owner: app
#[test]
fn the_make_adds_the_wallet_and_check_marks_it() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    here(&mut f, &c, 0, s.fp(0));
    here(&mut f, &c, 1, s.fp(1));
    let mut fx = forward(&mut f, &c).expect("the slots are ready");
    assert!(f.running());
    let mut added = false;
    let _ = answer(
        &mut f,
        &c,
        &mut fx,
        session_done(Done::AddWallet(Ok(WalletId::minted(0)))),
        |ch| {
            added = matches!(some_change(ch), session::Change::AddWallet(a)
                if matches!(a.source, WalletSource::Made)
                    && a.name.as_ref().is_some_and(|n| n.as_str() == "New wallet 1"));
        },
    );
    assert!(added);
    assert_eq!(f.at, Step::Check);
    assert!(
        StepFlow::answer(&f, Step::Check).is_none(),
        "not yet checked"
    );
    // Edits to the wallet once made are refused.
    assert!(matches!(
        refused(&f, &c, Press::N(1)),
        Some(Refusal::NotOffered | Refusal::Made)
    ));
    let mut fx = forward(&mut f, &c).expect("Check marks");
    let after = answer(
        &mut f,
        &c,
        &mut fx,
        session_done(Done::MarkChecked(Ok(()))),
        |ch| assert!(matches!(some_change(ch), session::Change::MarkChecked(_))),
    );
    // It matches leaves Check open; its Continue is now Back up now, which hands it on.
    assert!(after.outs.is_empty(), "Check stays open");
    assert_eq!(f.at, Step::Check);
    assert!(matches!(
        StepFlow::answer(&f, Step::Check),
        Some(Answer::Check(_))
    ));
    let now = forward(&mut f, &c).expect("Back up now");
    assert!(matches!(now.outs.as_slice(), [Out::Checked { .. }]));
}

/// Invariant: A single key backed up as codex32 shares makes its key on the worksheet's cards: New key on its Keys card opens no making of words there and asks the parent for the worksheet, and a words backup makes it on the card, the making standing on the slot with no press.
/// Regression: New key on a codex32 backup is refused, so no codex32 card can be reached from Make a new wallet; or it makes words on the card, a key the shares' cards never see.
/// Owner: app
#[test]
fn a_codex32_single_key_asks_for_the_worksheet() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    let mut one = MakeWallet::past_vault();
    let _ = press(&mut one, &c, Press::Kind(NewKind::NativeSegwit.index()));
    let _ = press(&mut one, &c, Press::Backup(Form::Codex32.code()));
    assert_eq!(one.at, Step::Keys);
    assert!(one.card.is_none(), "no making stands on the slot");
    let asked = press(&mut one, &c, Press::KeyOnCard(0));
    assert!(matches!(asked.outs.as_slice(), [Out::Codex32]));
    assert!(one.card.is_none(), "no words are made on the card");
    let mut words = MakeWallet::past_vault();
    let _ = press(&mut words, &c, Press::Kind(NewKind::NativeSegwit.index()));
    let _ = press(&mut words, &c, Press::Backup(Form::Words.code()));
    assert!(words.card.as_ref().is_some_and(|k| k.slot == 0));
    assert!(
        refused(&words, &c, Press::KeyOnCard(0)).is_some(),
        "New key is not offered over the making in place"
    );
}

/// Invariant: The Backup card offers the registry's forms made here that Create makes a key in, words and codex32, each pressed by its form's code; a press naming SLIP-39, a form not made here or no form is refused.
/// Regression: The card's forms are a hand list that drifts from the registry, or a code the card does not offer is taken as a backup answer.
/// Owner: app
#[test]
fn the_backup_card_offers_the_registrys_forms_made_here_and_refuses_others() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    assert_eq!(crate::backup_forms(), vec![Form::Words, Form::Codex32]);
    let mut one = MakeWallet::past_vault();
    let _ = press(&mut one, &c, Press::Kind(NewKind::NativeSegwit.index()));
    assert_eq!(one.at, Step::BackupForm);
    for code in [
        Form::Slip39.code(),
        Form::Xprv.code(),
        Form::HexSeed.code(),
        0x7f,
    ] {
        assert!(matches!(
            refused(&one, &c, Press::Backup(code)),
            Some(Refusal::NotOffered)
        ));
    }
    for form in crate::backup_forms() {
        assert!(refused(&one, &c, Press::Backup(form.code())).is_none());
    }
}

/// The Continue the flow container draws on the open step: its label and whether it is live,
/// refused (with a reason drawn) or absent.
fn drawn_continue(f: &MakeWallet, tv: &TestView, s: &Session) -> Option<(String, &'static str)> {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        faraday_present::onward_button(f, &c.view, show).map(|b| {
            let label = b.label.as_str().to_string();
            match b.offered {
                faraday_organisms::Offered::Yes(_) => (label, "live"),
                faraday_organisms::Offered::Refused(..) => (label, "refused"),
                faraday_organisms::Offered::No => (label, "dimmed"),
            }
        })
    })
}

/// The press of the Continue the flow container draws on the open step, where it is live.
fn live_continue(f: &MakeWallet, tv: &TestView, s: &Session) -> Option<FlowPress<Step, Press>> {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        faraday_present::onward_button(f, &c.view, show).and_then(|b| match b.offered {
            faraday_organisms::Offered::Yes(p) => Some(p),
            _ => None,
        })
    })
}

/// Invariant: A multisig is walked to its end by what the screen draws: Kind draws no Continue, Quorum a live one, Keys a refused one until the slots are filled by drawn key rows and a live "Make the wallet" after, and Check a live one only once the wallet is made.
/// Regression: Keys and Check never declared a Continue, or Keys' Continue was live with a slot empty, so a new wallet could not be finished by touch or was offered when it would be refused.
/// Owner: app
#[test]
fn a_multisig_is_walked_by_what_the_container_draws() {
    use faraday_kernel::{Carried, Feature, route};
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    // The flow as the runner holds it: every press, the drawn Continue's too, goes through it.
    let mut flow = <MakeWallet as Feature>::start(&mut Carried::empty(), &c).0;
    // The flow opens on the Vault question: No answers it and moves on to Kind.
    let _ = route::<MakeWallet>(
        &mut flow,
        FlowMsg::Own(Own::from(Press::Vault(
            faraday_present::vault_first::VaultPress::No,
        ))),
        &c,
    );
    let tap = |flow: &mut faraday_kernel::Flow<MakeWallet>, p: Press| {
        assert!(
            StepFlow::refuses(flow.inner(), &Own::from(p.clone()), &c.view).is_none(),
            "the flow offers this press"
        );
        seen(route::<MakeWallet>(flow, FlowMsg::Own(Own::from(p)), &c))
    };
    let tap_continue = |flow: &mut faraday_kernel::Flow<MakeWallet>| {
        let press = live_continue(flow.inner(), &tv, &s).expect("a live Continue is drawn");
        seen(route::<MakeWallet>(flow, press.into(), &c))
    };
    assert_eq!(
        drawn_continue(flow.inner(), &tv, &s),
        None,
        "Kind: a choice moves on"
    );
    let _ = tap(&mut flow, Press::Kind(NewKind::Multi.index()));
    assert_eq!(flow.inner().at, Step::Quorum);
    let (label, state) = drawn_continue(flow.inner(), &tv, &s).expect("Quorum draws Continue");
    assert_eq!(
        (label.as_str(), state),
        (faraday_strings::EN.create_continue, "live")
    );
    let _ = tap(&mut flow, Press::N(-1));
    let _ = tap_continue(&mut flow);
    assert_eq!(flow.inner().at, Step::Keys);
    let make = faraday_strings::EN.create_make_the_wallet;
    assert_eq!(
        drawn_continue(flow.inner(), &tv, &s),
        Some((make.into(), "refused"))
    );
    for key in 0..2 {
        let row = drawn_keys(flow.inner(), &tv, &s)
            .into_iter()
            .find_map(|(p, _)| {
                p.filter(|p| matches!(p, Press::SlotHere(_, fp) if *fp == s.fp(key)))
            })
            .expect("the key's row is drawn");
        let _ = tap(&mut flow, row);
    }
    assert_eq!(
        drawn_continue(flow.inner(), &tv, &s),
        Some((make.into(), "live"))
    );
    let mut fx = tap_continue(&mut flow);
    assert!(flow.refused().is_none(), "Keys' Continue makes the wallet");
    assert_eq!(
        flow.inner().at,
        Step::Keys,
        "the make waits for the session"
    );
    let (_, reply) = changed(fx.changes.remove(0));
    let (msg, _) = reply(session_done(Done::AddWallet(Ok(WalletId::minted(0)))));
    let _ = seen(route::<MakeWallet>(&mut flow, msg, &c));
    assert_eq!(flow.inner().at, Step::Check);
    let matches = faraday_strings::EN.create_it_matches;
    assert_eq!(
        drawn_continue(flow.inner(), &tv, &s),
        Some((matches.into(), "live"))
    );
}

/// Invariant: Keys' Continue is refused, as drawn, for the checks that cost nothing (an empty slot, a slot left for later) and live once every slot is filled.
/// Regression: Keys' Continue copied the make's checks and so drew live where the make refused.
/// Owner: app
#[test]
fn keys_continue_is_refused_until_the_slots_are_ready() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    here(&mut f, &c, 0, s.fp(0));
    let make = faraday_strings::EN.create_make_the_wallet;
    assert_eq!(drawn_continue(&f, &tv, &s), Some((make.into(), "refused")));
    let _ = press(&mut f, &c, Press::SlotLater(1));
    assert!(matches!(
        f.onward(&c.view),
        Onward::Refused(Refusal::SlotLater(1))
    ));
    here(&mut f, &c, 1, s.fp(1));
    assert!(matches!(f.onward(&c.view), Onward::Ready));
}

/// Invariant: Continue needs a kind, then goes Kind, Quorum, Keys, Check for a multisig and Kind, Backup form, Keys, Check for a single key; Back walks the same list in reverse, from Kind to the Vault question, and leaves from there.
/// Regression: A kind is skipped, or Continue moves on from an unchosen kind, or Back from the first step stays in the flow.
/// Owner: app
#[test]
fn the_steps_go_forward_and_back_in_the_kinds_order() {
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    assert!(matches!(forward(&mut f, &c), Err(Refusal::NoKind)));
    let _ = press(&mut f, &c, Press::Kind(NewKind::Multi.index()));
    assert_eq!(f.at, Step::Quorum);
    let _ = forward(&mut f, &c).expect("Quorum");
    assert_eq!(f.at, Step::Keys);
    assert!(matches!(
        StepFlow::back(&mut f),
        faraday_kernel::Back::Stepped
    ));
    assert_eq!(f.at, Step::Quorum);
    let _ = StepFlow::back(&mut f);
    assert_eq!(f.at, Step::Kind);
    assert!(matches!(
        StepFlow::back(&mut f),
        faraday_kernel::Back::Stepped
    ));
    assert_eq!(f.at, Step::Vault);
    assert!(matches!(
        StepFlow::back(&mut f),
        faraday_kernel::Back::Leave
    ));
    let mut one = MakeWallet::past_vault();
    let _ = press(&mut one, &c, Press::Kind(NewKind::Taproot.index()));
    assert_eq!(one.at, Step::BackupForm);
    assert!(matches!(
        forward(&mut one, &c),
        Err(Refusal::BackupFormUnanswered)
    ));
    let _ = press(&mut one, &c, Press::Backup(Form::Words.code()));
    assert_eq!(one.at, Step::Keys);
}

/// Invariant: A lock wipes what the flow holds, its kind, its slots and the entries of a key being made on the card, and leaves a flow that has begun nothing; no secret type of the flow is `Clone` or `Debug`.
/// Regression: A lock leaves the chosen keys or the entries of a key made on the card in the flow, or the flow's state is given a copy or a printout that carries them.
/// Owner: app
#[test]
fn a_lock_leaves_the_flow_empty_and_its_state_unprintable() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    here(&mut f, &c, 1, s.fp(0));
    // A count, then a roll on the dice pad: an entry.
    let _ = press(
        &mut f,
        &c,
        Press::Making(faraday_key_making::Press::Words(12)),
    );
    let _ = press(
        &mut f,
        &c,
        Press::Making(faraday_key_making::Press::Roll(3)),
    );
    assert!(f.card.as_ref().is_some_and(|k| k.making.entered_any()));
    assert!(AtLock::holds(&f).typed);
    AtLock::at_lock(&mut f);
    assert!(f.card.is_none());
    assert!(!AtLock::holds(&f).typed);
    assert!(!StepFlow::begun(&f));
    assert_eq!(f.at, Step::Vault);
    assert_eq!(f.draft.filled(), 0);

    trait NotClone<A> {
        fn probe() {}
    }
    impl<T: ?Sized> NotClone<()> for T {}
    impl<T: Clone> NotClone<u8> for T {}
    trait NotDebug<A> {
        fn probe() {}
    }
    impl<T: ?Sized> NotDebug<()> for T {}
    impl<T: core::fmt::Debug> NotDebug<u8> for T {}
    <MakeWallet as NotClone<_>>::probe();
    <MakeWallet as NotDebug<_>>::probe();
    <Own as NotClone<_>>::probe();
}

/// Invariant: A page left keeps a key being made on the card, its entries and its passphrase pair, until a lock; the creation ended by the person (`discard`, which the runner calls at a Cancel) empties them, the making in place standing again fresh with no count and no entries.
/// Regression: A creation resumed came back without the entries and passphrase typed before its page was left, or a cancelled one kept them.
/// Owner: app
#[test]
fn a_page_left_keeps_the_key_on_the_card_and_a_discard_empties_it() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    here(&mut f, &c, 1, s.fp(0));
    let _ = press(
        &mut f,
        &c,
        Press::Making(faraday_key_making::Press::Words(12)),
    );
    let _ = press(
        &mut f,
        &c,
        Press::Making(faraday_key_making::Press::Roll(3)),
    );
    let _ = faraday_pass_field::update(
        f.card.as_mut().expect("the card").making.pass_mut(),
        faraday_pass_field::Msg::Fill(faraday_text::secret::SecretText::of("typed passphrase")),
        &c,
    );
    assert!(f.card.as_ref().is_some_and(|k| k.making.entered_any()));
    assert!(AtLock::holds(&f).typed);
    let _ = faraday_app_test::left(&mut f, &c);
    assert!(
        f.card.as_ref().is_some_and(|k| k.making.entered_any()),
        "the entries are kept while the page is left"
    );
    assert!(AtLock::holds(&f).typed, "the passphrase is kept");
    let _ = faraday_app_test::discarded(&mut f);
    assert!(
        f.card
            .as_ref()
            .is_some_and(|k| k.slot == 0 && !k.length && !k.making.entered_any()),
        "a fresh making stands, its entries gone"
    );
    assert!(!AtLock::holds(&f).typed, "no typed secret is held");
    assert!(f.draft.filled() >= 1, "the answers of the creation stay");
}

/// A flow with the two keys in their slots, made as wallet 0 against a session with no wallet.
fn made_two(tv: &TestView, s: &Session) -> MakeWallet {
    let c = cx(tv, s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    here(&mut f, &c, 0, s.fp(0));
    here(&mut f, &c, 1, s.fp(1));
    let mut fx = forward(&mut f, &c).expect("ready");
    let _ = answer(
        &mut f,
        &c,
        &mut fx,
        session_done(Done::AddWallet(Ok(WalletId::minted(0)))),
        |_| {},
    );
    assert_eq!(f.at, Step::Check);
    f
}

/// Invariant: Check's Path Change takes back a wallet this flow added only while it is the session's last wallet and Back up has not begun; the session removes it, and the keys stay in their slots with the account card open.
/// Regression: A wallet another flow added after this one, or one Back up has begun on, is removed from under that flow, or the keys are lost with the wallet.
/// Owner: app
#[test]
fn a_made_wallet_is_taken_back_only_while_nothing_uses_it() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let mut f = made_two(&tv, &s);
    let mine = s.wallet(0, NewKind::Multi, &[0, 1], 2, 0);
    let later = s.wallet(1, NewKind::Multi, &[0, 1], 2, 1);
    // Another wallet came after it: not offered.
    let after =
        Session::of(&[0, 1]).with_wallets(vec![s.wallet(0, NewKind::Multi, &[0, 1], 2, 0), later]);
    let c = cx(&tv, &after);
    assert!(matches!(
        refused(&f, &c, Press::TakeBack),
        Some(Refusal::NotOffered)
    ));
    // It is the last, and Back up is begun on it wherever it is begun: not offered. One begun on
    // another wallet changes nothing.
    let last = Session::of(&[0, 1]).with_wallets(vec![mine]);
    let c = cx(&tv, &last);
    let mut begun = made_two(&tv, &s);
    let _ = seen(StepFlow::own(
        &mut begun,
        Own::BackUpBegun(WalletId::minted(0)),
        &c,
    ));
    assert!(matches!(
        refused(&begun, &c, Press::TakeBack),
        Some(Refusal::NotOffered)
    ));
    let _ = seen(StepFlow::own(
        &mut f,
        Own::BackUpBegun(WalletId::minted(1)),
        &c,
    ));
    // The session removes it and the card with the account opens.
    let mut fx = press(&mut f, &c, Press::TakeBack);
    let after = answer(
        &mut f,
        &c,
        &mut fx,
        session_done(Done::RemoveWallet(Ok(()))),
        |ch| assert!(matches!(some_change(ch), session::Change::RemoveWallet(_))),
    );
    assert!(after.changes.is_empty());
    assert!(!f.draft.built());
    assert_eq!(f.at, Step::Quorum);
    assert_eq!(f.draft.filled(), 2, "the keys stay in their slots");
    // Back up begun on a wallet: not offered, whatever the session lists.
    let mut g = made_two(&tv, &s);
    let c = cx(&tv, &last);
    let mut fx = forward(&mut g, &c).expect("Check marks");
    let _ = answer(
        &mut g,
        &c,
        &mut fx,
        session_done(Done::MarkChecked(Ok(()))),
        |_| {},
    );
    let _ = forward(&mut g, &c).expect("Back up now");
    assert!(matches!(
        refused(&g, &c, Press::TakeBack),
        Some(Refusal::NotOffered)
    ));
}

/// Invariant: New wallet from a held wallet fills the kind, the quorum and the keys the session holds, at the lowest account those keys and that kind have no wallet at, and opens on Keys.
/// Regression: The new wallet is made at the held wallet's own account, so the session is given the same wallet again, or its slots are empty.
/// Owner: app
#[test]
fn a_wallet_made_from_a_held_one_takes_the_next_free_account() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let held = Session::of(&[0, 1]);
    let s = s.with_wallets(vec![held.wallet(7, NewKind::Multi, &[0, 1], 2, 0)]);
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    let _ = seen(StepFlow::own(&mut f, Own::From(WalletId::minted(7)), &c));
    assert_eq!(f.at, Step::Keys);
    assert_eq!(f.draft.kind, NewKind::Multi);
    assert_eq!((f.draft.m, f.draft.n), (2, 2));
    assert_eq!(f.draft.account, 1);
    assert_eq!(f.draft.filled(), 2);
}

/// Invariant: Make a wallet from this key opens the flow's page on Keys for a single key's native SegWit wallet, the held key in its slot at the lowest account that kind over that key has no wallet at; back on Kind, picking multisig keeps the key in the first slot; a key the session does not hold is refused.
/// Regression: The press opens an empty creation, so the person picks their key again; or the new wallet lands at the account a held wallet uses; or a key since forgotten still begins a wallet.
/// Owner: app
#[test]
fn a_wallet_made_from_a_held_key_opens_on_keys_with_the_key_in_its_slot() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let held = s.wallet(7, NewKind::NativeSegwit, &[0], 1, 0);
    let s = s.with_wallets(vec![held]);
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    let gone = Session::of(&[2]).fp(0);
    assert!(matches!(
        StepFlow::refuses(&f, &Own::FromKey(gone), &c.view),
        Some(Refusal::NotOffered)
    ));
    let fx = seen(StepFlow::own(&mut f, Own::FromKey(s.fp(0)), &c));
    assert!(matches!(fx.outs.as_slice(), [Out::Open]));
    assert_eq!(f.at, Step::Keys);
    assert_eq!(f.draft.kind, NewKind::NativeSegwit);
    assert!(!f.draft.unchosen);
    assert_eq!(f.draft.account, 1);
    assert!(f.draft.slots == vec![crate::Source::Here(s.fp(0))]);
    assert_eq!(f.draft.filled(), 1);
    let _ = StepFlow::back(&mut f);
    let _ = StepFlow::back(&mut f);
    assert_eq!(f.at, Step::Kind);
    let _ = press(&mut f, &c, Press::Kind(NewKind::Multi.index()));
    assert!(f.draft.slots[0] == crate::Source::Here(s.fp(0)));
}

/// Invariant: A cosigner's key of a network the session is not on is not put in a slot: the flow names its keys kept nowhere as its own to carry in `Follow`, and on `Moves` the slot stays empty, no refusal shows, and the next lock carries the draft, the step, the slot and the key; a lock with no `Moves` carries nothing.
/// Regression: The key is kept in a slot of a session that has since moved to another network, so the wallet made of it is refused or made on the wrong network; or the move drops the person's draft and the key they scanned (rule A36), or a plain lock carries a draft across.
/// Owner: app
#[test]
fn a_cosigner_of_another_network_leaves_the_slot_empty_and_is_carried() {
    use faraday_kernel::{Carried, CarryValue};
    let other = Session::of(&[2]);
    let text = other.text(0, NewKind::Multi, 0);
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    let mut plain = Carried::empty();
    StepFlow::carry(&mut f, &mut plain);
    assert!(
        plain
            .take::<crate::kept::Offered>(crate::kept::COSIGNER)
            .is_none()
    );
    let mut fx = seen(StepFlow::own(&mut f, Own::Offered(0, text.clone()), &c));
    let after = answer(
        &mut f,
        &c,
        &mut fx,
        session_done(Done::Follow(Ok(Followed::Moves(Network::Testnet)))),
        |ch| {
            assert!(matches!(
                some_change(ch),
                session::Change::Follow(Follow(_, carries))
                    if carries.iter().any(|l| l == crate::state::KEYS_KEPT_NOWHERE)
            ));
        },
    );
    assert!(after.changes.is_empty());
    assert_eq!(f.draft.filled(), 0);
    assert!(f.failed.is_none());
    let mut carried = Carried::empty();
    StepFlow::carry(&mut f, &mut carried);
    let kept = carried
        .take::<crate::kept::Offered>(crate::kept::COSIGNER)
        .expect("the move carries the cosigner");
    let read = crate::kept::Offered::decode(kept.encode().expose()).expect("the entry reads back");
    assert!(read == kept);
    assert_eq!((kept.at, kept.slot), (Step::Keys, 0));
    assert_eq!(kept.key, text);
    let draft = kept.draft();
    assert_eq!((draft.kind, draft.m, draft.n), (NewKind::Multi, 2, 2));
    let mut again = Carried::empty();
    StepFlow::carry(&mut f, &mut again);
    assert!(
        again
            .take::<crate::kept::Offered>(crate::kept::COSIGNER)
            .is_none()
    );
}

/// Invariant: A build that takes the carried cosigner shows Make a new wallet's page at the step it was on with the draft as it was, follows the key's network again and, on `Same`, fills the slot that asked; an entry that does not read whole starts a new flow and shows nothing.
/// Regression: The carried draft is taken in but the page is never shown or the key never followed, so the person ends on Home in the new mode with their scan gone; or a torn entry brings back half a draft.
/// Owner: app
#[test]
fn a_carried_cosigner_reopens_the_flow_and_fills_its_slot() {
    use faraday_kernel::{Carried, CarryValue};
    let text = Session::of(&[2]).text(0, NewKind::Multi, 0);
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    let _ = press(&mut f, &c, Press::SlotLater(1));
    let kept = crate::kept::Offered::of(&f.draft, f.at, 0, text.clone());
    let mut carried = Carried::empty();
    carried.put(crate::kept::COSIGNER, &kept);
    let (mut g, fx) = <MakeWallet as StepFlow>::start(&mut carried, &c);
    let mut fx = seen(fx);
    assert!(matches!(fx.outs.as_slice(), [Out::Open]));
    assert_eq!(g.at, Step::Keys);
    assert_eq!((g.draft.kind, g.draft.m, g.draft.n), (NewKind::Multi, 2, 2));
    assert!(!g.draft.unchosen);
    let mut followed = false;
    let _ = answer(
        &mut g,
        &c,
        &mut fx,
        session_done(Done::Follow(Ok(Followed::Same))),
        |ch| followed = matches!(some_change(ch), session::Change::Follow(_)),
    );
    assert!(followed, "the key's network is followed again");
    assert!(g.draft.slots[0] == crate::Source::Cosigner(text));
    assert!(g.draft.slots[1] == crate::Source::Later);

    let bytes = kept.encode();
    let torn = &bytes.expose()[..bytes.expose().len() / 2];
    assert!(crate::kept::Offered::decode(torn).is_none());
    let mut carried = Carried::empty();
    carried.put(crate::kept::COSIGNER, &Torn(torn.to_vec()));
    let (h, fx) = <MakeWallet as StepFlow>::start(&mut carried, &c);
    assert!(seen(fx).outs.is_empty());
    assert_eq!(h.at, Step::Vault);
}

/// Bytes put under the cosigner's name as they were cut off.
#[derive(faraday_kernel::Public)]
struct Torn(Vec<u8>);

impl faraday_kernel::CarryValue for Torn {
    fn encode(&self) -> faraday_port::bytes::Bytes {
        faraday_port::bytes::Bytes::new(self.0.clone())
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        Some(Torn(bytes.to_vec()))
    }
}

/// Invariant: The same key in two slots stops the make whatever way it came: a held key and the same key's text given as a cosigner's are refused as one signer twice, and nothing is sent to the session.
/// Regression: The make takes a wallet that repeats a signer, so a quorum of two is signed by one key.
/// Owner: app
#[test]
fn the_same_key_twice_stops_the_make() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    here(&mut f, &c, 0, s.fp(0));
    let _ = press(&mut f, &c, Press::SlotLater(1));
    let _ = press(&mut f, &c, Press::SlotPick(1));
    cosigner(&mut f, &c, &s.text(0, NewKind::Multi, 0));
    assert_eq!(f.draft.filled(), 2);
    assert!(matches!(
        forward(&mut f, &c),
        Err(Refusal::Cosigner(CosignerRefusal::SameKeyTwice))
    ));
    assert!(!f.running());
}

/// Invariant: The same key given for two slots under another origin (another fingerprint in its brackets) is still one signer twice: the make stops and nothing is sent to the session.
/// Regression: A wallet using one key twice (the same key and chain code under another origin) is made, so a quorum of two is signed by one key (main 39896fa44).
/// Owner: app
#[test]
fn the_same_key_under_another_origin_stops_the_make() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    let first = s.text(0, NewKind::Multi, 0);
    let (_, after_origin) = first.split_once(']').expect("an origin");
    let (_, path) = first.split_once('/').expect("a path");
    let (path, _) = path.split_once(']').expect("an origin");
    let again = Text::of(&format!("[aaaaaaaa/{path}]{after_origin}"));
    assert_ne!(first, again);
    cosigner(&mut f, &c, &first);
    cosigner(&mut f, &c, &again);
    assert_eq!(f.draft.filled(), 2);
    assert!(matches!(
        forward(&mut f, &c),
        Err(Refusal::Cosigner(CosignerRefusal::SameKeyTwice))
    ));
    assert!(!f.running());
}

/// Invariant: A key or a wallet description offered for a waiting slot fills it only when its origin is at the kind's derivation and, for a description, it names exactly one key: a key at another kind's path and a description of two keys are refused with their reasons and the slot stays empty.
/// Regression: A scanned descriptor went into any open slot while Make a new wallet waited for a cosigner's key, or a key filled a slot without its origin at the kind's derivation (main 26c383b64).
/// Owner: app
#[test]
fn an_offered_key_fills_a_slot_only_at_the_kinds_derivation_and_one_key() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    let off_path = s.text(0, NewKind::Legacy, 0);
    let fx = seen(StepFlow::own(&mut f, Own::Offered(0, off_path), &c));
    assert!(fx.changes.is_empty(), "no key is followed or taken");
    assert!(matches!(
        f.failed,
        Some(Refusal::Cosigner(CosignerRefusal::OtherPath { .. }))
    ));
    assert_eq!(f.draft.filled(), 0);
    let keys = [s.text(0, NewKind::Multi, 0), s.text(1, NewKind::Multi, 0)];
    let two = NewKind::Multi.descriptor(2, &keys);
    let fx = seen(StepFlow::own(&mut f, Own::Offered(0, Text::of(&two)), &c));
    assert!(fx.changes.is_empty(), "no key is followed or taken");
    assert!(matches!(
        f.failed,
        Some(Refusal::Cosigner(CosignerRefusal::NotOneKey { holds: 2 }))
    ));
    assert_eq!(f.draft.filled(), 0);
    let one = NewKind::Multi.descriptor(1, &keys[..1]);
    cosigner(&mut f, &c, &Text::of(&one));
    assert_eq!(
        f.draft.filled(),
        1,
        "a description of one key at the path is taken"
    );
}

/// Invariant: A kind change empties the slot of a cosigner's key that is not at the new kind's path; going back to the first kind does not bring the emptied key back.
/// Regression: Changing a multisig wallet's kind kept a cosigner's key at the old path, so the wallet was made with a key at another script's derivation (main 64075b4e2).
/// Owner: app
#[test]
fn a_kind_change_empties_a_cosigners_key_not_at_the_new_path() {
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    let key = s.text(0, NewKind::Multi, 0);
    cosigner(&mut f, &c, &key);
    assert_eq!(f.draft.filled(), 1);
    // Back to Kind, as the person goes back to change the kind.
    f.at = Step::Kind;
    let _ = press(&mut f, &c, Press::MoreKinds);
    let _ = press(&mut f, &c, Press::Kind(NewKind::MultiNested.index()));
    assert_eq!(f.draft.filled(), 0, "the key is at the old kind's path");
    // A kind moves on by itself: back to Kind again for the first kind.
    f.at = Step::Kind;
    let _ = press(&mut f, &c, Press::Kind(NewKind::Multi.index()));
    assert_eq!(f.draft.filled(), 0, "it does not come back");
}

/// The held-key rows the Keys step's pick draws: the press each takes (none for a row the pick
/// refuses) and its line.
fn drawn_keys(f: &MakeWallet, tv: &TestView, s: &Session) -> Vec<(Option<Press>, String)> {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        let mut out = Vec::new();
        if let Some(pick) = faraday_present::pick_of(f, StepFlow::at(f), &c.view, show) {
            for row in pick.groups().iter().flat_map(|g| g.rows()) {
                let line = row.line().as_str().to_string();
                let press = match row.offered() {
                    faraday_organisms::Offered::Yes(FlowPress::Own(p)) => Some(p.clone()),
                    _ => None,
                };
                out.push((press, line));
            }
        }
        out
    })
}

/// Invariant: The Keys card draws each key the session holds as a row, pressing a drawn row fills the open slot, and the row of a key already in a slot then says which slot holds it and is refused.
/// Regression: The card draws a key row that presses another slot or fingerprint than its own, or offers a key twice without saying where it stands, so a second slot takes the signer again.
/// Owner: app
#[test]
fn the_keys_card_draws_held_keys_and_a_drawn_row_fills_the_slot() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    let rows = drawn_keys(&f, &tv, &s);
    assert_eq!(rows.len(), 2);
    let first = rows[0].0.clone().expect("a free key takes a press");
    assert!(matches!(first, Press::SlotHere(0, fp) if fp == s.fp(0)));
    let _ = press(&mut f, &c, first);
    assert_eq!(f.draft.filled(), 1);
    let rows = drawn_keys(&f, &tv, &s);
    assert_eq!(rows.len(), 2);
    assert!(
        rows[0].0.is_none(),
        "the key in another slot takes no press"
    );
    assert_ne!(rows[0].1, rows[1].1, "the key in another slot says where");
    assert!(matches!(
        rows[1].0,
        Some(Press::SlotHere(1, fp)) if fp == s.fp(1)
    ));
    assert!(matches!(
        refused(&f, &c, Press::SlotHere(1, s.fp(0))),
        Some(Refusal::KeyTaken { slot: 1, other: 0 })
    ));
}

/// The presses a card draws as live or refused controls.
fn drawn_presses(f: &MakeWallet, tv: &TestView, s: &Session) -> Vec<Press> {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        let mut out = Vec::new();
        // A question the flow waits on stands over the card: its answers are drawn.
        if let Some(q) = faraday_present::ShowFlow::question(f, &c.view, show) {
            out.extend(q.answers.into_iter().map(|(_, p)| p));
        }
        // A key taken for a slot is a row of Your choices; its press reopens the slot.
        for line in faraday_present::ShowFlow::rows_under(f, StepFlow::at(f), &c.view, show) {
            out.extend(line.press);
        }
        if let Some(pick) = faraday_present::pick_of(f, StepFlow::at(f), &c.view, show) {
            for row in pick.groups().iter().flat_map(|g| g.rows()) {
                if let faraday_organisms::Offered::Yes(FlowPress::Own(p))
                | faraday_organisms::Offered::Refused(FlowPress::Own(p), _) = row.offered()
                {
                    out.push(p.clone());
                }
            }
        }
        for block in f.card(&c.view, show).0 {
            match block {
                Block::Choose(choice) => {
                    for row in choice.rows {
                        if let FlowPress::Own(p) = row.press {
                            out.push(p);
                        }
                    }
                    if let Some((_, FlowPress::Own(p))) = choice.more {
                        out.push(p);
                    }
                }
                Block::Buttons(list) => {
                    for b in list {
                        if let faraday_organisms::Offered::Yes(FlowPress::Own(p))
                        | faraday_organisms::Offered::Refused(FlowPress::Own(p), _) = b.offered
                        {
                            out.push(p);
                        }
                    }
                }
                Block::Pass(pass) => {
                    for offered in [pass.press, pass.eye] {
                        if let faraday_organisms::Offered::Yes(FlowPress::Own(p))
                        | faraday_organisms::Offered::Refused(FlowPress::Own(p), _) = offered
                        {
                            out.push(p);
                        }
                    }
                }
                Block::Hold(hold) => {
                    if let faraday_organisms::Offered::Yes(FlowPress::Own(p))
                    | faraday_organisms::Offered::Refused(FlowPress::Own(p), _) = hold.offered
                    {
                        out.push(p);
                    }
                }
                Block::Stepper(stepper) => {
                    for offered in [stepper.minus, stepper.plus] {
                        if let faraday_organisms::Offered::Yes(FlowPress::Own(p))
                        | faraday_organisms::Offered::Refused(FlowPress::Own(p), _) = offered
                        {
                            out.push(p);
                        }
                    }
                }
                Block::Segmented(row) => {
                    out.extend(row.segments.items.into_iter().filter_map(|(_, p)| match p {
                        FlowPress::Own(p) => Some(p),
                        _ => None,
                    }));
                }
                Block::Reveal(reveal) => {
                    if let faraday_organisms::RevealForm::Button { offered, .. }
                    | faraday_organisms::RevealForm::Masked { offered, .. } = reveal.form()
                        && let faraday_organisms::Offered::Yes(FlowPress::Own(p))
                        | faraday_organisms::Offered::Refused(FlowPress::Own(p), _) = offered
                    {
                        out.push(p.clone());
                    }
                }
                _ => {}
            }
        }
        out
    })
}

/// Invariant: Every slot of a multisig can be reached from what the Keys card draws: a slot left for later is opened again by its row in Your choices and filled with a drawn key row, and a card with every slot filled draws no key rows that would replace Key 1 unasked.
/// Regression: A slot left for someone else, or any slot once all are filled, cannot be reached again, or a drawn key row silently replaces Key 1.
/// Owner: app
#[test]
fn every_slot_is_reached_from_what_the_keys_card_draws() {
    let (tv, s) = (view(), Session::of(&[0, 1, 2]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    let _ = press(&mut f, &c, Press::Kind(NewKind::Multi.index()));
    let _ = forward(&mut f, &c).expect("Quorum");
    here(&mut f, &c, 0, s.fp(0));
    assert!(drawn_presses(&f, &tv, &s).contains(&Press::SlotLater(1)));
    let _ = press(&mut f, &c, Press::SlotLater(1));
    here(&mut f, &c, 2, s.fp(1));
    // Every slot is filled or left for later: no key row is drawn, so none can replace Key 1.
    let drawn = drawn_presses(&f, &tv, &s);
    assert!(!drawn.iter().any(|p| matches!(p, Press::SlotHere(..))));
    assert!(drawn.contains(&Press::SlotPick(1)));
    assert!(drawn.contains(&Press::SlotPick(0)));
    // The row of the slot left for later draws the held keys for that slot.
    let _ = press(&mut f, &c, Press::SlotPick(1));
    assert!(drawn_presses(&f, &tv, &s).contains(&Press::SlotHere(1, s.fp(2))));
    here(&mut f, &c, 1, s.fp(2));
    assert_eq!(f.draft.filled(), 3);
    // A filled slot opened again is emptied by its Clear, then offered its keys again.
    let _ = press(&mut f, &c, Press::SlotPick(0));
    assert!(drawn_presses(&f, &tv, &s).contains(&Press::SlotClear(0)));
    let _ = press(&mut f, &c, Press::SlotClear(0));
    assert!(drawn_presses(&f, &tv, &s).contains(&Press::SlotHere(0, s.fp(0))));
}

/// Invariant: Once a count is chosen and Other ways pressed, every way of the making is drawn live on the card with its pad, and not before; the typed xpub opens on a cosigner's slot, and Show words and Make the words are refused until there are words or enough entries to make them.
/// Regression: The card draws only the generator's way, so a key for a wallet's slot cannot be made from dice, coins, cards or hex, or a cosigner's xpub cannot be typed.
/// Owner: app
#[test]
fn every_way_and_the_typed_xpub_are_drawn_live_on_the_card() {
    use faraday_key_making::{Press as P, WAYS};
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    let _ = press(&mut f, &c, Press::Kind(NewKind::Multi.index()));
    let _ = forward(&mut f, &c).expect("Quorum");
    assert!(drawn_presses(&f, &tv, &s).contains(&Press::XpubOpen(0)));
    let _ = press(&mut f, &c, Press::XpubOpen(0));
    assert!(drawn_presses(&f, &tv, &s).contains(&Press::XpubTake));
    let _ = press(&mut f, &c, Press::XpubOpen(0));
    // The ways stand behind a count and Other ways.
    let way = Press::Making(P::Way(faraday_key_making::Way::Hex.index()));
    assert!(!drawn_presses(&f, &tv, &s).contains(&way));
    assert!(refused(&f, &c, way.clone()).is_some());
    let _ = press(&mut f, &c, Press::Making(P::Words(12)));
    let _ = press(&mut f, &c, Press::Making(P::Typing(false)));
    assert!(!drawn_presses(&f, &tv, &s).contains(&way));
    assert!(refused(&f, &c, way).is_some());
    let _ = press(&mut f, &c, Press::OtherWays);
    let drawn = drawn_presses(&f, &tv, &s);
    for way in WAYS {
        let p = Press::Making(P::Way(way.index()));
        assert!(drawn.contains(&p), "{way:?} is drawn");
        assert!(refused(&f, &c, p).is_none(), "{way:?} is live");
    }
    assert!(refused(&f, &c, Press::Making(P::Finish)).is_some());
    assert!(refused(&f, &c, Press::Making(P::Show)).is_some());
}

/// Invariant: Keys typed while a cosigner's xpub field is open reach that field, and Enter takes the key typed, which fills the slot with the key's origin.
/// Regression: Create's page routes keys nowhere, so a cosigner's xpub can only be scanned.
/// Owner: app
#[test]
fn a_typed_xpub_fills_the_cosigners_slot() {
    use faraday_port::event::Key;
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    here(&mut f, &c, 0, s.fp(0));
    let _ = press(&mut f, &c, Press::XpubOpen(1));
    let text = Session::of(&[1]).text(0, NewKind::Multi, 0);
    for ch in text.as_str().chars() {
        let _ = seen(StepFlow::own(&mut f, Own::Key(Key::Char(ch)), &c));
    }
    let mut fx = seen(StepFlow::own(&mut f, Own::Key(Key::Enter), &c));
    let _ = answer(
        &mut f,
        &c,
        &mut fx,
        session_done(Done::Follow(Ok(Followed::Same))),
        |_| {},
    );
    assert!(
        f.draft.xpub_slot.is_none(),
        "the field closes on the key taken"
    );
    assert_eq!(f.draft.slots[1], crate::draft::Source::Cosigner(text));
}

/// A single key's card with its words made from the generator's answer `byte` repeated.
fn card_with_words(c: &Ctx<'_>, byte: u8) -> MakeWallet {
    let mut f = MakeWallet::past_vault();
    let _ = press(&mut f, c, Press::Kind(NewKind::NativeSegwit.index()));
    let _ = press(&mut f, c, Press::Backup(Form::Words.code()));
    make_words(&mut f, c, byte);
    f
}

fn make_words(f: &mut MakeWallet, c: &Ctx<'_>, byte: u8) {
    use faraday_key_making::{Msg as M, Press as P, Way};
    let _ = press(f, c, Press::Making(P::Words(12)));
    let _ = press(f, c, Press::Making(P::Typing(false)));
    if !f.card.as_ref().is_some_and(|k| k.other_ways) {
        let _ = press(f, c, Press::OtherWays);
    }
    let _ = press(f, c, Press::Making(P::Way(Way::Device.index())));
    let _ = press(f, c, Press::Making(P::Draw));
    let _ = StepFlow::own(
        f,
        Own::Making(M::Drawn(Ok(faraday_port::bytes::Bytes::new(vec![
            byte;
            32
        ])))),
        c,
    );
    let _ = press(f, c, Press::Making(P::Finish));
    assert!(f.card.as_ref().is_some_and(|k| k.making.made()));
}

/// The drawn Show pressed: the gate it asks the device check under.
fn show_asked(f: &mut MakeWallet, c: &Ctx<'_>) -> faraday_kernel::Gate {
    match press(f, c, Press::Making(faraday_key_making::Press::Show))
        .outs
        .as_slice()
    {
        [Out::Reveal(g)] => *g,
        _ => panic!("Show asks the device check"),
    }
}

fn cleared(f: &mut MakeWallet, c: &Ctx<'_>, gate: faraday_kernel::Gate) {
    let _ = StepFlow::own(
        f,
        Own::Reveal(faraday_kernel::reveal::Answer::cleared(gate)),
        c,
    );
}

/// Invariant: The card's words are lent to the drawing only once the device check answered the drawn Show's own ask; an answer after the page was left, after a lock or to another gate shows nothing.
/// Regression: The words of a key made for a wallet's slot show at the press before the device check, or a late answer shows them on a card opened again or after a lock.
/// Owner: app
#[test]
fn the_cards_words_show_only_after_the_device_check_answers_show() {
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut f = card_with_words(&c, 7);
    assert!(
        f.word(0, &view().ctx().view).is_none(),
        "masked before Show"
    );
    let gate = show_asked(&mut f, &c);
    assert!(
        f.word(0, &view().ctx().view).is_none(),
        "masked until the device check answers"
    );
    cleared(&mut f, &c, faraday_kernel::Gate::app(99));
    assert!(
        f.word(0, &view().ctx().view).is_none(),
        "another gate's answer shows nothing"
    );
    cleared(&mut f, &c, gate);
    assert!(
        f.word(0, &view().ctx().view).is_some(),
        "shown once the check answered"
    );
    // Left with an ask waiting: the card and its words are kept for the flow resumed, and the
    // answer opens nothing on it.
    let gate = {
        // The words shown, Show is their Hide; pressed again, it asks anew.
        let _ = press(&mut f, &c, Press::Making(faraday_key_making::Press::Show));
        assert!(f.word(0, &view().ctx().view).is_none(), "hidden");
        show_asked(&mut f, &c)
    };
    let _ = faraday_app_test::left(&mut f, &c);
    assert!(f.card.is_some(), "the card is kept across a leave");
    cleared(&mut f, &c, gate);
    assert!(
        f.word(0, &view().ctx().view).is_none(),
        "an answer after Left shows nothing"
    );
    // A lock with an ask waiting: nothing is shown after it.
    let gate = show_asked(&mut f, &c);
    AtLock::at_lock(&mut f);
    cleared(&mut f, &c, gate);
    assert!(f.card.is_none() && f.word(0, &view().ctx().view).is_none());
}

/// Invariant: Once the words are made and Add a passphrase pressed, the card draws its passphrase pair, each field with its own key route; a passphrase typed on the on-screen keyboard and repeated locks in, and one typed on a hardware keyboard waits for the eye first.
/// Regression: The card's passphrase pair takes no keys, or takes them without where they came from, so every passphrase typed on screen is refused at Lock in until the person shows it.
/// Owner: app
#[test]
fn the_cards_passphrase_pair_takes_keys_with_where_they_came_from() {
    use faraday_key_making::LockRefusal;
    use faraday_port::event::{Key, KeyBy, Typed};
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let type_in = |f: &mut MakeWallet, by: KeyBy| {
        for which in [
            faraday_pass_field::Which::First,
            faraday_pass_field::Which::Again,
        ] {
            let _ = press(f, &c, Press::Pass(faraday_pass_field::Press::Box(which)));
            for ch in "pw".chars() {
                let key = Typed {
                    key: Key::Char(ch),
                    by,
                };
                let _ = press(f, &c, Press::PassKey(key));
            }
        }
    };
    let mut f = card_with_words(&c, 7);
    let _ = press(&mut f, &c, Press::AddPassphrase);
    // Each field of the pair draws its own key route, which the runtime sends keys through.
    let routes = faraday_app_test::with_show(|show| {
        f.card(&c.view, show)
            .0
            .iter()
            .filter(|b| match b {
                Block::Pass(m) => {
                    let t = Typed {
                        key: Key::Char('p'),
                        by: KeyBy::Screen,
                    };
                    m.keys.press(t) == Some(FlowPress::Own(Press::PassKey(t)))
                }
                _ => false,
            })
            .count()
    });
    assert_eq!(routes, 2, "the passphrase and its repeat each take keys");
    type_in(&mut f, KeyBy::Screen);
    assert!(f.card.as_ref().is_some_and(|c| c.making.pass().holds_any()));
    assert!(
        refused(&f, &c, Press::Lock).is_none(),
        "typed on screen, it locks in"
    );
    let mut g = card_with_words(&c, 7);
    let _ = press(&mut g, &c, Press::AddPassphrase);
    type_in(&mut g, KeyBy::Hardware);
    assert!(
        matches!(
            refused(&g, &c, Press::Lock),
            Some(Refusal::Lock(LockRefusal::EyeWaits))
        ),
        "typed blind on a keyboard, the eye comes first"
    );
}

/// Invariant: A lock takes the focus off the card's passphrase pair: the card made again after it draws neither field focused until the person presses one.
/// Regression: The focus outlives the lock, so the passphrase field of the next key's card is drawn focused, taking keys the person did not direct to it.
/// Owner: app
#[test]
fn a_lock_takes_the_focus_off_the_passphrase_pair() {
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let focused = |f: &MakeWallet| {
        faraday_app_test::with_show(|show| {
            f.card(&c.view, show)
                .0
                .iter()
                .filter(|b| matches!(b, Block::Pass(m) if m.focused))
                .count()
        })
    };
    let mut f = card_with_words(&c, 7);
    let _ = press(&mut f, &c, Press::AddPassphrase);
    let _ = press(
        &mut f,
        &c,
        Press::Pass(faraday_pass_field::Press::Box(
            faraday_pass_field::Which::First,
        )),
    );
    assert_eq!(focused(&f), 1, "the pressed field is focused");
    AtLock::at_lock(&mut f);
    // A lock asks the Vault question again.
    let _ = press(
        &mut f,
        &c,
        Press::Vault(faraday_present::vault_first::VaultPress::No),
    );
    let _ = press(&mut f, &c, Press::Kind(NewKind::NativeSegwit.index()));
    let _ = press(&mut f, &c, Press::Backup(Form::Words.code()));
    make_words(&mut f, &c, 7);
    assert_eq!(focused(&f), 0, "no field is focused after the lock");
}

fn asks(f: &MakeWallet) -> bool {
    matches!(StepFlow::cancel(f), faraday_kernel::CancelOffer::Ask(_))
}

/// The name of the loss Cancel asks about, if it asks.
fn asked(f: &MakeWallet) -> Option<&'static str> {
    match StepFlow::cancel(f) {
        faraday_kernel::CancelOffer::Ask(loss) => Some(loss.name()),
        _ => None,
    }
}

/// Invariant: Cancel asks first once there is something to lose (an answered card past Kind, entries made on the card, the wallet made, or the wallet handed to Back up) and not before; only a confirmed Cancel ends the creation, and then the next Lock does not ask; one not confirmed leaves everything.
/// Regression: Cancel ends a creation with no question, so keys made on the card and never written down are lost at once, or the creation is ended in the middle of Back up.
/// Owner: app
#[test]
fn cancel_asks_once_something_is_answered_and_only_a_confirmed_one_ends_the_creation() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    // Nothing answered past Kind: Cancel is at once.
    let mut f = MakeWallet::past_vault();
    assert!(!asks(&f));
    let _ = press(&mut f, &c, Press::Kind(NewKind::Multi.index()));
    assert!(!asks(&f));
    // The Quorum card answered.
    let _ = press(&mut f, &c, Press::N(-1));
    assert!(asks(&f));
    // A key chosen.
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    assert!(f.card.is_some(), "the making stands on Key 1");
    assert_eq!(
        asked(&f),
        Some("create.answers"),
        "a blank making asks the answers' question"
    );
    here(&mut f, &c, 0, s.fp(0));
    assert!(asks(&f));
    // Not confirmed: the question leaves everything as it was.
    assert_eq!(f.draft.filled(), 1);
    assert_eq!(f.at, Step::Keys);
    assert!(!AtLock::holds(&f).asks_first.is_empty());
    // Confirmed: the creation ends and the next Lock does not ask.
    let _ = StepFlow::cancelled(&mut f);
    assert!(!StepFlow::begun(&f));
    assert!(AtLock::holds(&f).asks_first.is_empty());
    assert_eq!(f.at, Step::Vault);
    assert_eq!(f.draft.filled(), 0);
    // Entries made on the card.
    let mut f = MakeWallet::past_vault();
    multi_keys(&mut f, &c);
    let _ = press(
        &mut f,
        &c,
        Press::Making(faraday_key_making::Press::Words(12)),
    );
    let _ = press(
        &mut f,
        &c,
        Press::Making(faraday_key_making::Press::Roll(3)),
    );
    assert!(f.card.as_ref().is_some_and(|k| k.making.entered_any()));
    assert_eq!(
        asked(&f),
        Some("create.entries"),
        "rolls in ask the entries' question"
    );
    // The wallet made.
    let f = made_two(&tv, &s);
    assert!(asks(&f));
}

/// Invariant: Cancel still asks once the wallet is handed to Back up, and the Lock question stays until Back up finishes, a confirmed Cancel ending both.
/// Regression: Cancel in the middle of Back up ends the creation without a question and drops the Lock question while the keys are kept nowhere.
/// Owner: app
#[test]
fn cancel_asks_while_back_up_runs_and_a_confirmed_one_ends_the_lock_question() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    let mut f = made_two(&tv, &s);
    let mut fx = forward(&mut f, &c).expect("Check marks");
    let _ = answer(
        &mut f,
        &c,
        &mut fx,
        session_done(Done::MarkChecked(Ok(()))),
        |_| {},
    );
    let _ = forward(&mut f, &c).expect("Back up now");
    assert!(f.draft.made.as_ref().is_some_and(|m| m.handed));
    assert!(asks(&f));
    assert!(!AtLock::holds(&f).asks_first.is_empty());
    let _ = StepFlow::cancelled(&mut f);
    assert!(AtLock::holds(&f).asks_first.is_empty());
}

/// Invariant: A Lock asks while keys made on the card are kept nowhere, until Back up has finished: Check's Continue, which begins Back up, does not end it.
/// Regression: The Lock question stops when Back up begins, so a lock during the checklist wipes keys that no backup holds yet.
/// Owner: app
#[test]
fn the_lock_asks_until_back_up_has_finished() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    let mut f = made_two(&tv, &s);
    let mut fx = forward(&mut f, &c).expect("Check marks");
    let after = answer(
        &mut f,
        &c,
        &mut fx,
        session_done(Done::MarkChecked(Ok(()))),
        |_| {},
    );
    assert!(after.outs.is_empty(), "Check stays open");
    let after = forward(&mut f, &c).expect("Back up now");
    assert!(matches!(after.outs.as_slice(), [Out::Checked { .. }]));
    assert!(
        !AtLock::holds(&f).asks_first.is_empty(),
        "Back up has begun"
    );
    let done = seen(StepFlow::own(&mut f, Own::BackedUp, &c));
    assert!(matches!(
        done.outs.as_slice(),
        [Out::Leave(faraday_kernel::Ending::Finished)]
    ));
    assert!(AtLock::holds(&f).asks_first.is_empty());
}

/// Invariant: The card for a key made on this device opens on the dice that name the words (F282): it is the way chosen, and once a count is pressed its pad's die faces are drawn, with no way list until Other ways.
/// Regression: The card opened on the device's generator, a default no decision set, so a key for a wallet's slot was made from the generator unless the person found the dice.
/// Owner: app
#[test]
fn the_key_card_opens_on_the_dice_that_name_the_words() {
    use faraday_key_making::{Press as P, Way};
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    let _ = press(&mut f, &c, Press::Kind(NewKind::Multi.index()));
    let _ = forward(&mut f, &c).expect("Quorum");
    assert_eq!(
        f.card.as_ref().map(|c| c.making.way()),
        Some(Way::DiceWords)
    );
    let _ = press(&mut f, &c, Press::Making(P::Words(12)));
    let _ = press(&mut f, &c, Press::Making(P::Typing(false)));
    let drawn = drawn_presses(&f, &tv, &s);
    assert!(drawn.contains(&Press::Making(P::Roll(1))));
    assert!(!drawn.contains(&Press::Making(P::Draw)));
    assert!(!drawn.iter().any(|p| matches!(p, Press::Making(P::Way(_)))));
}

/// Invariant: Of each file other wallets write (`tools/vectors/interop/outcomes.txt`), the key a slot of each wallet kind takes is the one the file's `slot` lines record, and a slot no line names takes none.
/// Regression: A key file's key goes into the slot of another kind, or a slot takes a key at a path the file does not hold for it.
/// Owner: app
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "a test reads the repository's vector files"
)]
fn the_slots_a_wallets_key_file_fills_are_those_the_outcomes_record() {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tools/vectors/interop");
    let recorded = std::fs::read_to_string(root.join("outcomes.txt")).expect("outcomes");
    let kinds = [
        NewKind::NativeSegwit,
        NewKind::NestedSegwit,
        NewKind::Legacy,
        NewKind::Multi,
        NewKind::MultiNested,
        NewKind::MultiLegacy,
        NewKind::Taproot,
        NewKind::TapMulti,
        NewKind::MuSig,
    ];
    let mut files: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in recorded.lines() {
        if let Some(name) = line.strip_prefix("== ") {
            files.push((name, Vec::new()));
        } else if line.starts_with("slot ") {
            files.last_mut().expect("a file first").1.push(line);
        }
    }
    let mut slots = 0;
    let mut differ = Vec::new();
    for (name, want) in &files {
        let text =
            String::from_utf8_lossy(&std::fs::read(root.join(name)).expect("file")).into_owned();
        let mut want = want.clone();
        want.sort_unstable();
        let mut got: Vec<String> = kinds
            .iter()
            .filter_map(|k| {
                key_for_slot(*k, false, &text)
                    .ok()
                    .map(|key| format!("slot {k:?} {}", key.as_str()))
            })
            .collect();
        got.sort_unstable();
        slots += got.len();
        if got != want {
            differ.push(format!("== {name}\nwanted: {want:#?}\ngot: {got:#?}"));
        }
    }
    assert!(
        differ.is_empty(),
        "{} differ:\n{}",
        differ.len(),
        differ.join("\n")
    );
    assert_eq!(slots, 38, "the slot lines the outcomes record");
}

/// Invariant: Check's descriptor row sums the made wallet up (its shape, its keys' fingerprints and its checksum) and, once the wallet is made, sends up that wallet's code: its id and its descriptor whole with its checksum; before the wallet is made it is not offered.
/// Regression: The row opens a code of another wallet, or of the descriptor without its checksum, so the online wallet reads another text from the one checked here; or it is offered before any wallet exists.
/// Owner: app
#[test]
fn checks_descriptor_row_opens_the_made_wallets_code() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    assert!(matches!(
        refused(&MakeWallet::past_vault(), &c, Press::Descriptor),
        Some(Refusal::NotOffered)
    ));
    let mut f = made_two(&tv, &s);
    let mine = Session::of(&[0, 1]).with_wallets(vec![s.wallet(0, NewKind::Multi, &[0, 1], 2, 0)]);
    let c = cx(&tv, &mine);
    let want = mine.wallets[0].policy.to_descriptor_checksummed();
    let sum = mine.wallets[0].policy.checksum().to_owned();
    faraday_app_test::with_show(|show| {
        let rows: Vec<String> = f
            .card(&c.view, show)
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Summary { value, .. } => Some(value.as_str().to_owned()),
                _ => None,
            })
            .collect();
        let [row] = rows.as_slice() else {
            panic!("one descriptor row: {rows:?}")
        };
        assert!(row.starts_with("2 of 2 · "), "{row}");
        let fp = faraday_keys::identity::fp_text(s.fp(0));
        assert!(row.contains(fp.as_str()), "{row}");
        assert!(row.ends_with(&format!(" · #{sum}")), "{row}");
    });
    let fx = press(&mut f, &c, Press::Descriptor);
    assert!(
        matches!(
            fx.outs.as_slice(),
            [Out::Code(faraday_kernel::CodeOf::Descriptor(id), text)]
                if *id == WalletId::minted(0) && text.as_str() == want.as_str()
        ),
        "the made wallet's descriptor"
    );
    assert!(want.as_str().ends_with(&format!("#{sum}")));
}

/// A segmented row as drawn: each segment's words and press, and the chosen index.
type DrawnSegments = (Vec<(String, Press)>, Option<usize>);

/// What the Quorum card draws for the path: the Change button's press while the choice is closed, or the segmented row's words, presses and chosen index once it is open; with the Path fact's value.
struct DrawnPath {
    change: Option<Press>,
    row: Option<DrawnSegments>,
    value: String,
}

fn drawn_path(f: &MakeWallet, tv: &TestView, s: &Session) -> DrawnPath {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        let mut out = DrawnPath {
            change: None,
            row: None,
            value: String::new(),
        };
        for block in f.card(&c.view, show).0.into_iter().map(|b| match b {
            Block::Info(inner, _) => *inner,
            other => other,
        }) {
            match block {
                Block::Fact { label, value, .. }
                    if label.as_str() == faraday_strings::EN.create_path =>
                {
                    out.value = value.as_str().to_string();
                }
                Block::Buttons(items) => {
                    for b in items {
                        if let faraday_organisms::Offered::Yes(FlowPress::Own(
                            p @ Press::PathChange,
                        )) = b.offered
                        {
                            out.change = Some(p);
                        }
                    }
                }
                Block::Segmented(m) => {
                    let items = m
                        .segments
                        .items
                        .into_iter()
                        .filter_map(|(l, p)| match p {
                            FlowPress::Own(p) => Some((l.as_str().to_string(), p)),
                            _ => None,
                        })
                        .collect();
                    out.row = Some((items, m.segments.chosen));
                }
                _ => {}
            }
        }
        out
    })
}

/// Invariant: On Quorum for a multisig kind with BIP-87 the path is drawn as the Change button until it is pressed, then as one segmented row of BIP-48 and BIP-87 with the path in use chosen, and pressing the drawn BIP-87 segment chooses it and the path's value follows.
/// Regression: The path choice goes back to two hand-built buttons, shows no chosen segment, or a segment's press does not change the path.
/// Owner: app
#[test]
fn the_path_choice_is_one_segmented_row_with_the_path_in_use_chosen() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    let _ = press(&mut f, &c, Press::Kind(NewKind::Multi.index()));
    let closed = drawn_path(&f, &tv, &s);
    assert!(closed.row.is_none(), "closed: no segmented row");
    let change = closed.change.expect("Change is drawn");
    let _ = press(&mut f, &c, change);
    let open = drawn_path(&f, &tv, &s);
    assert!(open.change.is_none(), "open: Change is gone");
    let (items, chosen) = open.row.expect("the path is one segmented row");
    let words: Vec<&str> = items.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(
        words,
        [
            faraday_strings::EN.create_path_bip48,
            faraday_strings::EN.create_path_bip87
        ]
    );
    assert_eq!(chosen, Some(0));
    assert!(!open.value.contains("87'"));
    let _ = press(&mut f, &c, items[1].1.clone());
    let after = drawn_path(&f, &tv, &s);
    assert_eq!(after.row.map(|r| r.1), Some(Some(1)));
    assert!(after.value.contains("87'"), "{}", after.value);
}

/// The rich tips the Backup card's rows and the Quorum card's path row declare: each tip's words and the press its info button sends, with whether the Path fact or the segmented row carries it.
fn tips_drawn(
    f: &MakeWallet,
    tv: &TestView,
    s: &Session,
) -> Vec<(String, String, Press, &'static str)> {
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        let mut out = Vec::new();
        for block in f.card(&c.view, show).0 {
            match block {
                Block::Choose(m) => {
                    for r in m.rows {
                        if let Some(t) = r.tip {
                            let FlowPress::Own(p) = t.press else {
                                panic!("the tip's press is the flow's own")
                            };
                            out.push((
                                r.name.as_str().to_owned(),
                                t.text.as_str().to_owned(),
                                p,
                                "row",
                            ));
                        }
                    }
                }
                Block::Info(inner, tip) => {
                    let FlowPress::Own(p) = tip.press else {
                        panic!("the tip's press is the flow's own")
                    };
                    let on = match *inner {
                        Block::Fact { .. } => "fact",
                        Block::Segmented(_) => "segments",
                        _ => "other",
                    };
                    out.push((String::new(), tip.text.as_str().to_owned(), p, on));
                }
                _ => {}
            }
        }
        out
    })
}

/// Invariant: Make a new wallet's Backup card declares a rich tip on its Shares (codex32) row alone, and the Quorum card of a multisig declares one on the path row, after the value while the choice is closed and after the segmented row once it is open, each saying the string the kit shows and sending the flow's own info press.
/// Regression: A row loses its tip (the kit draws none), the tip lands on the wrong row, or the path row's tip goes when Change opens the choice.
/// Owner: app
#[test]
fn shares_and_the_path_row_declare_their_rich_tips() {
    let (tv, s) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &s);
    let mut f = MakeWallet::past_vault();
    let _ = press(&mut f, &c, Press::Kind(NewKind::NativeSegwit.index()));
    assert_eq!(f.at, Step::BackupForm);
    assert!(
        tips_drawn(&f, &tv, &s)
            == [(
                faraday_strings::EN.create_backup_codex32.to_owned(),
                faraday_strings::EN.create_backup_tip.to_owned(),
                Press::SharesInfo,
                "row"
            )]
    );
    let mut f = MakeWallet::past_vault();
    let _ = press(&mut f, &c, Press::Kind(NewKind::Multi.index()));
    let tip = |on| {
        vec![(
            String::new(),
            faraday_strings::EN.create_path_tip.to_owned(),
            Press::PathInfo,
            on,
        )]
    };
    assert!(tips_drawn(&f, &tv, &s) == tip("fact"));
    let _ = press(&mut f, &c, Press::PathChange);
    assert!(tips_drawn(&f, &tv, &s) == tip("segments"));
}

/// A single native SegWit wallet over the session's key `fp`, made and answered as added.
fn single_made(c: &Ctx<'_>, fp: Fingerprint) -> MakeWallet {
    let mut f = MakeWallet::past_vault();
    let _ = press(&mut f, c, Press::Kind(NewKind::NativeSegwit.index()));
    let _ = press(&mut f, c, Press::Backup(Form::Words.code()));
    here(&mut f, c, 0, fp);
    let mut fx = forward(&mut f, c).expect("the slot is ready");
    let _ = answer(
        &mut f,
        c,
        &mut fx,
        session_done(Done::AddWallet(Ok(WalletId::minted(0)))),
        |_| {},
    );
    assert_eq!(f.at, Step::Check);
    f
}

/// Invariant: Check lists the wallet's first addresses, receive 0/0 and 0/1 and change 1/0, under their own label, each opening its code; for BIP-84's published mnemonic they are BIP-84's published addresses.
/// Regression: Check shows no addresses, or addresses of another path or chain, so the person compares the wrong ones with their online wallet.
/// Owner: app
#[test]
fn check_lists_the_wallets_first_addresses_as_bip84_publishes_them() {
    const BIP84: [&str; 3] = [
        "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu",
        "bc1qnjg0jd8228aq7egyzacy8cys3knf9xvrerkf9g",
        "bc1q8c6fshw2dlwun7ekn9qwf37cu2rn755upcp6el",
    ];
    let tv = view();
    let mut s = Session::of(&[]);
    let words = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon \
                 abandon about";
    let fp = s
        .keys
        .add_words(test_compute(), words, "BIP-84", None)
        .expect("BIP-84's mnemonic");
    let c = cx(&tv, &s);
    let mut f = single_made(&c, fp);
    let drawn: Vec<String> = faraday_app_test::with_show(|show| {
        f.card(&c.view, show)
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Address(a, _) => Some(a.address.as_str().to_owned()),
                _ => None,
            })
            .collect()
    });
    assert_eq!(drawn, BIP84);
    let code = press(&mut f, &c, Press::Address(2));
    assert!(matches!(
        code.outs.as_slice(),
        [Out::Code(faraday_kernel::CodeOf::Address, t)] if t.as_str() == BIP84[2]
    ));
    assert!(matches!(
        refused(&f, &c, Press::Address(3)),
        Some(Refusal::NotOffered)
    ));
}

/// Invariant: While a key of the wallet made here waits for its backup, Check shows no address of the wallet and hands out no code of one, and says to back up first; once the backup is written the addresses stand.
/// Regression: Create's Check showed a receive address of a wallet holding a key made here before its backup was done (main f50c4cf01).
/// Owner: app
#[test]
fn check_shows_no_address_while_a_key_made_here_waits_for_its_backup() {
    let tv = view();
    let blocks = |f: &MakeWallet, c: &Ctx<'_>| {
        faraday_app_test::with_show(|show| {
            let mut addresses = 0;
            let mut caution = false;
            for b in f.card(&c.view, show).0 {
                match b {
                    Block::Address(..) => addresses += 1,
                    Block::Caution(m) => {
                        caution |= m.text.as_str() == faraday_strings::EN.glance_back_up_before
                    }
                    _ => {}
                }
            }
            (addresses, caution)
        })
    };
    for held in [false, true] {
        let mut s = Session::of(&[0]);
        let wallet = s.wallet(0, NewKind::NativeSegwit, &[0], 1, 0);
        s = s.with_wallets(vec![wallet]);
        if held {
            s = s.kept_until_backup(&[0]);
        }
        let c = cx(&tv, &s);
        let mut f = single_made(&c, s.fp(0));
        if held {
            assert_eq!(blocks(&f, &c), (0, true), "no address, and why");
            assert!(matches!(
                refused(&f, &c, Press::Address(0)),
                Some(Refusal::NotOffered)
            ));
        } else {
            assert_eq!(blocks(&f, &c), (3, false), "the addresses stand");
            assert!(press(&mut f, &c, Press::Address(0)).outs.len() == 1);
        }
    }
}

/// Invariant: A single key made on the Keys card is checked as it is made: Lock in makes the wallet, the session is asked to mark it checked at once, and Check opens with Back up now at its foot; a multisig whose key was made on the card still asks It matches.
/// Regression: A key the person has just made here asks them to compare its addresses with other software before Back up now, or every wallet with a key made here skips It matches.
/// Owner: app
#[test]
fn a_single_key_made_on_the_card_is_checked_as_it_is_made() {
    let s = &faraday_strings::EN;
    let (tv, ses) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &ses);
    // Lock in on the card, the session's answer, then the wallet the slot makes.
    let lock_in = |f: &mut MakeWallet| {
        let mut fx = press(f, &c, Press::Lock);
        let after = answer(
            f,
            &c,
            &mut fx,
            session_done(Done::AddKey(Ok(ses.id(0)))),
            |ch| assert!(matches!(some_change(ch), session::Change::AddKey(_))),
        );
        after.thens.iter().any(|m| matches!(m, FlowMsg::Forward))
    };
    let make = |f: &mut MakeWallet| {
        let mut fx = forward(f, &c).expect("the wallet is made");
        answer(
            f,
            &c,
            &mut fx,
            session_done(Done::AddWallet(Ok(WalletId::minted(0)))),
            |ch| assert!(matches!(some_change(ch), session::Change::AddWallet(_))),
        )
    };
    let mut one = card_with_words(&c, 7);
    assert!(lock_in(&mut one), "a single key's Lock in makes the wallet");
    let mut fx = make(&mut one);
    assert_eq!(one.at, Step::Check);
    let _ = answer(
        &mut one,
        &c,
        &mut fx,
        session_done(Done::MarkChecked(Ok(()))),
        |ch| assert!(matches!(some_change(ch), session::Change::MarkChecked(_))),
    );
    assert_eq!(
        drawn_continue(&one, &tv, &ses).map(|(l, _)| l),
        Some(s.wallet_done_back_up_now.to_string()),
        "Check opens on Back up now"
    );
    // A multisig whose Key 1 is made on the card: the wallet waits for It matches.
    let mut multi = MakeWallet::past_vault();
    multi_keys(&mut multi, &c);
    make_words(&mut multi, &c, 7);
    assert!(!lock_in(&mut multi), "a multisig waits for its other keys");
    here(&mut multi, &c, 1, ses.fp(1));
    let fx = make(&mut multi);
    assert!(fx.changes.is_empty(), "nothing is marked");
    assert_eq!(
        drawn_continue(&multi, &tv, &ses).map(|(l, _)| l),
        Some(s.create_it_matches.to_string())
    );
}

mod vault_key {
    use super::*;
    use faraday_kernel::session::{Change, LoadVaultKey};
    use faraday_keys::vault::{OpenVaults, VaultId};

    const ABOUT: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    /// The open vaults a test gives the view, and what the vault owner read of their keys.
    pub(super) struct Shelf(OpenVaults, Vec<faraday_kernel::vaults::VaultKeys>);

    impl faraday_kernel::vaults::Read for Shelf {
        fn open(&self) -> &OpenVaults {
            &self.0
        }
        fn vault_keys(&self) -> &[faraday_kernel::vaults::VaultKeys] {
            &self.1
        }
        fn current(&self) -> Option<VaultId> {
            None
        }
        fn edits(&self) -> faraday_kernel::Edits {
            faraday_kernel::Edits::NONE
        }
    }

    pub(super) fn about() -> Fingerprint {
        fingerprint_of(ABOUT)
    }

    fn fingerprint_of(words: &str) -> Fingerprint {
        let mut keys = faraday_keys::Keys::on(faraday_bip::keys::Network::Mainnet, true);
        keys.add_words(test_compute(), words, "", None)
            .expect("the words make a key")
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "A35: the vaults' owner opens a vault; the test opens one to keep a key record in it"
    )]
    /// A vault open with the key of each of `kept`, read by the vault owner as "Vault A".
    fn shelf_of(kept: &[&str]) -> Shelf {
        use faraday_crypto::Zeroizing;
        use faraday_keys::job::StretchJob;
        use faraday_keys::vault::SEAL_RANDOM_LEN;
        use faraday_text::secret::SecretText;
        use faraday_vault::records::{field, kind, words_payload};
        use faraday_vault::{Cost, Record};
        let c = test_compute();
        let made = StretchJob::make(
            [7; 16],
            Text::of("t"),
            Cost {
                memory_kib: 64 * 1024,
                passes: 3,
                lanes: faraday_vault::file::LANES,
            },
            SecretText::of("abc"),
            Zeroizing::new([9; SEAL_RANDOM_LEN]),
            None,
        )
        .run(c)
        .into_made()
        .unwrap_or_default();
        let mut store = OpenVaults::default();
        let Ok((id, _)) = store.adopt(StretchJob::open(made, SecretText::of("abc")).run(c)) else {
            panic!("the vault file opens")
        };
        for words in kept {
            let Ok(m) = faraday_keys::words::parse(c, faraday_bip::bip39::Language::English, words)
            else {
                panic!("the words parse")
            };
            store.insert(
                id,
                Record::new(kind::KEY)
                    .with(field::KEY, &words_payload(&m))
                    .with(field::KEY_LABEL, b"Cold"),
            );
        }
        let keys = store
            .records(id)
            .of(kind::KEY)
            .map(|(i, _)| i)
            .zip(kept)
            .map(|(record, words)| faraday_kernel::vaults::VaultKey {
                record,
                fingerprint: fingerprint_of(words),
                no_passphrase: false,
            })
            .collect();
        let read = faraday_kernel::vaults::VaultKeys {
            vault: id,
            version: store.version(id),
            name: Text::of("Vault A"),
            keys,
            wallet_keys: Vec::new(),
        };
        Shelf(store, vec![read])
    }

    /// A vault open with the key of `ABOUT` kept.
    pub(super) fn shelf() -> Shelf {
        shelf_of(&[ABOUT])
    }

    /// The rows a card draws: (press, name), in the order drawn, and the headings.
    fn drawn(f: &MakeWallet, tv: &TestView, s: &Session) -> (Vec<(Press, String)>, Vec<String>) {
        let c = cx(tv, s);
        faraday_app_test::with_show(|show| {
            let (mut rows, mut heads) = (Vec::new(), Vec::new());
            for block in f.card(&c.view, show).0 {
                match block {
                    Block::Choose(choice) => {
                        for row in choice.rows {
                            if let FlowPress::Own(p) = row.press {
                                rows.push((p, row.name.as_str().to_string()));
                            }
                        }
                    }
                    Block::Heading(h) => heads.push(h.as_str().to_string()),
                    _ => {}
                }
            }
            (rows, heads)
        })
    }

    /// Invariant: Under a slot's keys the Keys card lists each open vault's key that the session does not hold, under the vault's name; a press asks the session to load that record's key, and the key it loads fills the slot.
    /// Regression: A key kept in an open vault cannot be used for a slot without leaving Make a new wallet to load it, or a press loads another record's key or fills no slot (main 30e145c10).
    /// Owner: app
    #[test]
    fn an_open_vaults_key_fills_a_slot() {
        let tv = view().with_vaults(Box::new(shelf()));
        let ses = Session::of(&[0]);
        let c = cx(&tv, &ses);
        let mut f = MakeWallet::past_vault();
        multi_keys(&mut f, &c);
        let (rows, heads) = drawn(&f, &tv, &ses);
        let vault = Press::SlotVault(0, about());
        assert!(
            rows.iter().any(|(p, name)| *p == vault && name == "Cold"),
            "the vault's key is drawn by its label: {heads:?}"
        );
        assert!(
            heads.iter().any(|h| h == "Vault A"),
            "under the vault's name"
        );
        let mut fx = press(&mut f, &c, vault);
        let (change, reply) = changed(fx.changes.remove(0));
        let AnyChange::Session(Change::LoadVaultKey(LoadVaultKey { fingerprint, .. })) = &change
        else {
            panic!("the session loads the vault's key");
        };
        assert_eq!(*fingerprint, about());
        let (msg, _) = reply(session_done(Done::LoadVaultKey(Ok(about()))));
        let _ = seen(StepFlow::own(&mut f, own_of(msg), &c));
        assert_eq!(f.draft.slots[0], crate::draft::Source::Here(about()));
        // A fingerprint no open vault keeps is not offered.
        assert!(refused(&f, &c, Press::SlotVault(1, ses.fp(0))).is_some());
    }

    /// Invariant: New wallet from a held wallet loads every one of its keys an open vault keeps into its slot, one load after another.
    /// Regression: Only a key already in the session filled its slot, so each key the vault kept had to be pressed by hand (main 2eeaa102a).
    /// Owner: app
    #[test]
    fn a_wallet_made_from_a_held_one_loads_its_keys_from_the_open_vault() {
        use crate::draft::Source;
        let second = test_seeds()[1].words;
        let tv = view().with_vaults(Box::new(shelf_of(&[second, ABOUT])));
        let mut all = Session::of(&[0, 1]);
        all.keys
            .add_words(test_compute(), ABOUT, "", None)
            .expect("the words make a key");
        let wallet = all.wallet(7, NewKind::Multi, &[0, 1, 2], 2, 0);
        let ses = Session::of(&[0]).with_wallets(vec![wallet]);
        let c = cx(&tv, &ses);
        let mut f = MakeWallet::past_vault();
        let mut fx = seen(StepFlow::own(&mut f, Own::From(WalletId::minted(7)), &c));
        for fp in [fingerprint_of(second), about()] {
            let (change, reply) = changed(fx.changes.remove(0));
            let AnyChange::Session(Change::LoadVaultKey(LoadVaultKey { fingerprint, .. })) =
                &change
            else {
                panic!("the session loads the vault's key");
            };
            assert_eq!(*fingerprint, fp);
            let (msg, _) = reply(session_done(Done::LoadVaultKey(Ok(fp))));
            fx = seen(StepFlow::own(&mut f, own_of(msg), &c));
        }
        assert!(fx.changes.is_empty(), "nothing more is wanted");
        assert_eq!(f.draft.slots[1], Source::Here(fingerprint_of(second)));
        assert_eq!(f.draft.slots[2], Source::Here(about()));
    }

    /// Invariant: A vault key's answer fills its slot only while that load is still out and the slot holds what it held when the key was pressed; a slot the person filled or cleared another way meanwhile keeps their choice.
    /// Regression: The load's answer, which a heavy job makes late, silently replaces the key the person put in the slot while it ran.
    /// Owner: app
    #[test]
    fn a_late_vault_key_answer_never_replaces_the_persons_choice() {
        use crate::draft::Source;
        let tv = view().with_vaults(Box::new(shelf()));
        let ses = Session::of(&[0, 1]);
        let c = cx(&tv, &ses);
        let vault = Press::SlotVault(0, about());
        for cleared in [false, true] {
            let mut f = MakeWallet::past_vault();
            multi_keys(&mut f, &c);
            assert!(drawn(&f, &tv, &ses).0.iter().any(|(p, _)| *p == vault));
            let mut fx = press(&mut f, &c, vault.clone());
            let (_, reply) = changed(fx.changes.remove(0));
            here(&mut f, &c, 0, ses.fp(0));
            if cleared {
                let _ = press(&mut f, &c, Press::SlotClear(0));
            }
            let (msg, _) = reply(session_done(Done::LoadVaultKey(Ok(about()))));
            let _ = seen(StepFlow::own(&mut f, own_of(msg), &c));
            let kept = if cleared {
                Source::Empty
            } else {
                Source::Here(ses.fp(0))
            };
            assert_eq!(f.draft.slots[0], kept, "the person's choice stands");
        }
    }

    /// Invariant: A vault key's load asked before Cancel fills nothing in the Make a new wallet begun after it; a load asked in the new one fills its slot.
    /// Regression: The answer to a load asked before Cancel fills a slot of the next wallet, so a key the person never chose there is in it.
    /// Owner: app
    #[test]
    fn a_vault_key_asked_before_cancel_fills_nothing_after_it() {
        use super::run::*;
        use crate::draft::Source;
        let tv = view().with_vaults(Box::new(shelf()));
        let ses = Session::of(&[0, 1]);
        let c = cx(&tv, &ses);
        let to_keys = |f: &mut Run| {
            // A Make a new wallet begun after Cancel asks its Vault question again.
            if f.inner().at == Step::Vault {
                let _ = card(
                    f,
                    &tv,
                    &ses,
                    Press::Vault(faraday_present::vault_first::VaultPress::No),
                );
            }
            let _ = card(f, &tv, &ses, Press::Kind(NewKind::Multi.index()));
            let _ = onward(f, &tv, &ses);
            assert_eq!(f.inner().at, Step::Keys);
        };
        let mut f = begun(&c);
        to_keys(&mut f);
        let mut fx = card(&mut f, &tv, &ses, Press::SlotVault(0, about()));
        let (_, old) = changed(fx.changes.remove(0));
        let _ = send(&mut f, &c, FlowPress::Cancel);
        if f.asking().is_some() {
            let _ = send(&mut f, &c, FlowPress::CancelSure);
        }
        to_keys(&mut f);
        let (msg, _) = old(session_done(Done::LoadVaultKey(Ok(about()))));
        let _ = seen(faraday_kernel::route::<MakeWallet>(&mut f, msg, &c));
        assert_eq!(f.inner().draft.slots[0], Source::Empty, "nothing filled");
        let mut fx = card(&mut f, &tv, &ses, Press::SlotVault(0, about()));
        let _ = reply(
            &mut f,
            &c,
            &mut fx,
            session_done(Done::LoadVaultKey(Ok(about()))),
        );
        assert_eq!(f.inner().draft.slots[0], Source::Here(about()));
    }

    /// Make a new wallet begun and on Keys for a multisig, each press a drawn one.
    pub(super) fn on_keys(tv: &TestView, ses: &Session) -> super::run::Run {
        use super::run::*;
        let mut f = begun(&cx(tv, ses));
        let _ = card(&mut f, tv, ses, Press::Kind(NewKind::Multi.index()));
        let _ = onward(&mut f, tv, ses);
        assert_eq!(f.inner().at, Step::Keys);
        f
    }

    /// The vault key pressed for Key 1: the answer the session will give its load.
    pub(super) fn vault_pressed(
        f: &mut super::run::Run,
        tv: &TestView,
        ses: &Session,
    ) -> faraday_kernel::ChangeReply<FlowMsg<Step, Own>> {
        let mut fx = super::run::card(f, tv, ses, Press::SlotVault(0, about()));
        let (_, answer) = changed(fx.changes.remove(0));
        answer
    }

    /// Invariant: A key's card opened on a slot while an open vault's key is loading for it is the person's choice: the load's answer fills nothing and closes nothing, and the card stays open with the words made on it.
    /// Regression: The late answer fills the slot with the vault's key and closes the card, wiping the words the person was making for that slot.
    /// Owner: app
    #[test]
    fn a_card_opened_on_the_slot_keeps_its_words_over_a_late_vault_key() {
        use super::run::*;
        use crate::draft::Source;
        use faraday_key_making::{Msg as M, Press as P};
        let tv = view().with_vaults(Box::new(shelf()));
        let ses = Session::of(&[0, 1]);
        let c = cx(&tv, &ses);
        let mut f = on_keys(&tv, &ses);
        let answer = vault_pressed(&mut f, &tv, &ses);
        let _ = card(&mut f, &tv, &ses, Press::KeyOnCard(0));
        let _ = card(&mut f, &tv, &ses, Press::Making(P::Words(12)));
        let _ = card(&mut f, &tv, &ses, Press::Making(P::Typing(false)));
        let _ = card(&mut f, &tv, &ses, Press::OtherWays);
        let device = Press::Making(P::Way(faraday_key_making::Way::Device.index()));
        let _ = card(&mut f, &tv, &ses, device);
        let _ = card(&mut f, &tv, &ses, Press::Making(P::Draw));
        let drawn = M::Drawn(Ok(faraday_port::bytes::Bytes::new(vec![5; 32])));
        let _ = seen(faraday_kernel::route::<MakeWallet>(
            &mut f,
            FlowMsg::Own(Own::Making(drawn)),
            &c,
        ));
        let _ = card(&mut f, &tv, &ses, Press::Making(P::Finish));
        let (msg, _) = answer(session_done(Done::LoadVaultKey(Ok(about()))));
        let _ = seen(faraday_kernel::route::<MakeWallet>(&mut f, msg, &c));
        assert_eq!(f.inner().draft.slots[0], Source::Empty, "Key 1 stays empty");
        assert!(
            f.inner()
                .card
                .as_ref()
                .is_some_and(|k| k.slot == 0 && k.making.made()),
            "the card stays open with its words"
        );
    }

    /// Invariant: The typed-xpub field opened on a slot while an open vault's key is loading for it is the person's choice: the load's answer fills nothing and the field stays open.
    /// Regression: The late answer fills the slot with the vault's key under the field the person is typing a cosigner's xpub into.
    /// Owner: app
    #[test]
    fn the_xpub_field_opened_on_the_slot_stands_over_a_late_vault_key() {
        use super::run::*;
        use crate::draft::Source;
        let tv = view().with_vaults(Box::new(shelf()));
        let ses = Session::of(&[0, 1]);
        let c = cx(&tv, &ses);
        let mut f = on_keys(&tv, &ses);
        let answer = vault_pressed(&mut f, &tv, &ses);
        let _ = card(&mut f, &tv, &ses, Press::XpubOpen(0));
        let (msg, _) = answer(session_done(Done::LoadVaultKey(Ok(about()))));
        let _ = seen(faraday_kernel::route::<MakeWallet>(&mut f, msg, &c));
        assert_eq!(f.inner().draft.slots[0], Source::Empty, "Key 1 stays empty");
        assert_eq!(f.inner().draft.xpub_slot, Some(0), "the field stays open");
    }

    /// Invariant: The answer to a vault key's load asked earlier and voided is dropped when the same key is asked again for the same slot: only the answer to the load still out fills it.
    /// Regression: The earlier load's answer (here, that the key is gone) is taken as the answer to the load still out, so the refusal shows and the key the person asked for again never fills the slot.
    /// Owner: app
    #[test]
    fn an_earlier_vault_keys_answer_never_answers_the_load_still_out() {
        use super::run::*;
        use crate::draft::Source;
        use faraday_kernel::session::VaultKeyRefusal;
        let tv = view().with_vaults(Box::new(shelf()));
        let ses = Session::of(&[0, 1]);
        let c = cx(&tv, &ses);
        let mut f = on_keys(&tv, &ses);
        let old = vault_pressed(&mut f, &tv, &ses);
        // The card opened and put away again: the slot holds what it held, and the first load is
        // void.
        let _ = card(&mut f, &tv, &ses, Press::KeyOnCard(0));
        let _ = card(&mut f, &tv, &ses, Press::CardAway);
        let mut fx = card(&mut f, &tv, &ses, Press::SlotVault(0, about()));
        let (msg, _) = old(session_done(Done::LoadVaultKey(Err(VaultKeyRefusal::Gone))));
        let _ = seen(faraday_kernel::route::<MakeWallet>(&mut f, msg, &c));
        assert!(
            f.inner().failed.is_none(),
            "the earlier answer says nothing"
        );
        let _ = reply(
            &mut f,
            &c,
            &mut fx,
            session_done(Done::LoadVaultKey(Ok(about()))),
        );
        assert_eq!(f.inner().draft.slots[0], Source::Here(about()));
    }
}

/// The flow run by the kernel's runner and drawn by the template's fill: presses are the drawn
/// ones, sent through `route`, and a dialog is read from the filled flow model.
mod run {
    use super::*;
    use faraday_kernel::{Carried, Feature, Flow, route};
    use faraday_organisms::Offered;

    pub(super) type Run = Flow<MakeWallet>;
    pub(super) type Pressing = FlowPress<Step, Press>;

    /// Make a new wallet as the composite starts it, its first question, the Vault, answered No
    /// as a person would: on Kind.
    pub(super) fn begun(c: &Ctx<'_>) -> Run {
        let mut run = <MakeWallet as Feature>::start(&mut Carried::empty(), c).0;
        let _ = send(
            &mut run,
            c,
            FlowPress::Own(Press::Vault(faraday_present::vault_first::VaultPress::No)),
        );
        assert_eq!(run.inner().at, Step::Kind);
        run
    }

    /// A drawn press sent through the runner, which refuses nothing of it.
    pub(super) fn send(run: &mut Run, c: &Ctx<'_>, p: Pressing) -> Fx {
        let fx = seen(route::<MakeWallet>(run, p.into(), c));
        assert!(fx.refused.is_empty(), "the press is offered");
        fx
    }

    /// A press the open card draws, sent.
    pub(super) fn card(run: &mut Run, tv: &TestView, s: &Session, p: Press) -> Fx {
        assert!(
            drawn_presses(run.inner(), tv, s).contains(&p),
            "the card draws the press"
        );
        send(run, &cx(tv, s), FlowPress::Own(p))
    }

    /// The step's Continue, drawn live, sent.
    pub(super) fn onward(run: &mut Run, tv: &TestView, s: &Session) -> Fx {
        let p = live_continue(run.inner(), tv, s).expect("a live Continue");
        send(run, &cx(tv, s), p)
    }

    /// The session's answer to the first change of `fx`, through the runner: the change.
    pub(super) fn reply(run: &mut Run, c: &Ctx<'_>, fx: &mut Fx, given: Reply) -> AnyChange {
        let (change, reply) = changed(fx.changes.remove(0));
        let (msg, _) = reply(given);
        let _ = seen(route::<MakeWallet>(run, msg, c));
        change
    }

    /// The dialog the template places over the flow, as drawn: its lines in order, its hold's
    /// press where offered, its actions' presses and its close.
    pub(super) struct Dialog {
        pub(super) lines: Vec<String>,
        pub(super) hold: Option<Pressing>,
        pub(super) actions: Vec<(String, Pressing)>,
        pub(super) close: faraday_organisms::Close<Pressing>,
    }

    pub(super) fn dialog(run: &Run, tv: &TestView, s: &Session) -> Option<Dialog> {
        let c = cx(tv, s);
        faraday_app_test::with_show(|show| {
            let model = faraday_present::fill(run, &c.view, show);
            let sheet = &model.asking_sheet()?.sheet;
            let mut d = Dialog {
                lines: Vec::new(),
                hold: None,
                actions: Vec::new(),
                close: sheet.close.clone(),
            };
            if let Some(h) = &sheet.head {
                d.lines.push(h.title.as_str().into());
            }
            for b in &sheet.body.0 {
                match b {
                    Block::Headline(t) | Block::Heading(t) => d.lines.push(t.as_str().into()),
                    Block::Para(p) => d
                        .lines
                        .push(p.runs.iter().map(|(t, _)| t.as_str()).collect()),
                    Block::Lost(m) | Block::Good(m) => d.lines.push(m.text.as_str().into()),
                    Block::Fact { label, value, .. } => {
                        d.lines
                            .push(format!("{} {}", label.as_str(), value.as_str()));
                    }
                    Block::Rows(rows) => {
                        for r in rows {
                            d.lines.push(r.headline.as_str().into());
                            d.lines.push(r.supporting.as_str().into());
                        }
                    }
                    Block::Address(m, _) => d.lines.push(m.address.as_str().into()),
                    Block::Hold(h) => {
                        d.lines.push(h.label.as_str().into());
                        if let Offered::Yes(p) = &h.offered {
                            d.hold = Some(p.clone());
                        }
                    }
                    _ => {}
                }
            }
            for b in &sheet.foot.items {
                if let Offered::Yes(p) = &b.offered {
                    d.actions.push((b.label.as_str().into(), p.clone()));
                }
            }
            Some(d)
        })
    }
}

/// Invariant: A wallet made over a key recorded as a BIP-85 child seed opens the child seed notice over Check as the flow's dialog, naming that key by its fingerprint, until its OK or its close, once; a key not recorded opens none (F166).
/// Regression: The template never places the notice, so a person who relies on Faraday to remember a child seed's parent never sees it, or it shows for every key, or again after OK or after it was closed.
/// Owner: app
#[test]
fn a_wallet_over_a_recorded_child_seed_draws_the_notice_once() {
    use run::*;
    let e = &faraday_strings::EN;
    let tv = view();
    for (record, by_close) in [(true, false), (true, true), (false, false)] {
        let mut s = Session::of(&[0]);
        let child = s
            .keys
            .add_bip85_child(test_compute(), 0, 12, 0, record)
            .expect("a child of the test key");
        let c = cx(&tv, &s);
        let mut f = begun(&c);
        let _ = card(&mut f, &tv, &s, Press::Kind(NewKind::NativeSegwit.index()));
        let _ = card(&mut f, &tv, &s, Press::Backup(Form::Words.code()));
        let _ = card(&mut f, &tv, &s, Press::SlotHere(0, child));
        let mut fx = onward(&mut f, &tv, &s);
        let _ = reply(
            &mut f,
            &c,
            &mut fx,
            session_done(Done::AddWallet(Ok(WalletId::minted(0)))),
        );
        assert_eq!(f.inner().at, Step::Check);
        if !record {
            assert!(dialog(&f, &tv, &s).is_none(), "a key not recorded: none");
            continue;
        }
        let d = dialog(&f, &tv, &s).expect("the notice is drawn");
        assert_eq!(
            d.lines.first().map(String::as_str),
            Some(e.create_child_head)
        );
        let fp = faraday_organisms::fp_text(child.0);
        assert!(
            d.lines.iter().any(|l| l.contains(fp.as_str())),
            "it names the key: {:?}",
            d.lines
        );
        let ok = d
            .actions
            .iter()
            .find(|(l, _)| l == e.create_child_ok)
            .map(|(_, p)| p.clone())
            .expect("its OK");
        let out = match (by_close, d.close) {
            (false, _) => ok,
            (true, faraday_organisms::Close::Press(p)) => p,
            (true, faraday_organisms::Close::Held) => panic!("the notice closes"),
        };
        let _ = send(&mut f, &c, out);
        assert!(dialog(&f, &tv, &s).is_none(), "once, until OK or its close");
        let again = seen(faraday_kernel::route::<MakeWallet>(
            &mut f,
            FlowPress::<Step, Press>::Own(Press::NoticeOk).into(),
            &c,
        ));
        assert_eq!(again.refused.len(), 1, "an OK sent again is refused");
    }
}

/// The Keys card of a two-of-three multisig, every slot filled from the session's keys 0, 1, 2
/// by drawn rows, made, and held back by the session for its sheet: the change the make sent.
fn held_for_its_sheet(run: &mut run::Run, tv: &TestView, s: &Session) -> AnyChange {
    use run::*;
    let c = cx(tv, s);
    let _ = card(run, tv, s, Press::Kind(NewKind::Multi.index()));
    let _ = onward(run, tv, s);
    // The picker stands for the first empty slot, so each drawn row fills the next.
    for k in 0..3u8 {
        let _ = card(run, tv, s, Press::SlotHere(k, s.fp(usize::from(k))));
    }
    let mut fx = onward(run, tv, s);
    let (change, reply) = changed(fx.changes.remove(0));
    let session::Change::AddWallet(add) = some_change(&change) else {
        panic!("the wallet is added");
    };
    let held = Confirm {
        policy: add.policy.clone(),
        name: None,
        source: WalletSource::Made,
    };
    let (msg, _) = reply(session_done(Done::AddWallet(Err(AddRefusal::Unconfirmed(
        held,
    )))));
    let _ = seen(faraday_kernel::route::<MakeWallet>(run, msg, &c));
    change
}

/// Invariant: A wallet the session holds back for its sheet (F254) is shown on the wallet confirmation sheet the template places over Keys: each key the wallet is made of with its fingerprint and whole extended key, the descriptor checksum, the line to compare them by, Hold to add this wallet and Cancel; nothing under it takes a press and Continue is not drawn; the hold adds exactly the wallet the sheet lists.
/// Regression: The hold is drawn on the card without the keys it adds, so a person holds to add a wallet they are not shown, or a slot pressed under the sheet changes the wallet while the sheet still adds the old one, or a plain Continue adds a wallet of several keys.
/// Owner: app
#[test]
fn the_held_wallet_is_added_by_the_sheet_that_lists_its_keys() {
    use run::*;
    let e = &faraday_strings::EN;
    let (tv, s) = (view(), Session::of(&[0, 1, 2]));
    let c = cx(&tv, &s);
    let mut f = begun(&c);
    let made = held_for_its_sheet(&mut f, &tv, &s);
    let session::Change::AddWallet(add) = some_change(&made) else {
        panic!("the wallet is added");
    };
    let d = dialog(&f, &tv, &s).expect("the sheet is drawn");
    assert_eq!(
        d.lines.first().map(String::as_str),
        Some(e.wallet_confirm_head)
    );
    for k in add.policy.keys() {
        let fp = faraday_organisms::fp_text(k.fingerprint().expect("an origin").0);
        let xpub = k.xpub().to_string();
        assert!(
            d.lines.iter().any(|l| l.contains(fp.as_str())),
            "{} listed",
            fp.as_str()
        );
        assert!(d.lines.contains(&xpub), "its key listed whole");
    }
    assert!(d.lines.iter().any(|l| l.contains(add.policy.checksum())));
    assert!(d.lines.iter().any(|l| l == e.wallet_confirm_compare));
    assert!(
        d.actions.iter().any(|(l, _)| l == e.wallet_confirm_cancel),
        "Cancel is the sheet's action"
    );
    // Modal: nothing under it is live, and Continue is not drawn.
    assert!(live_continue(f.inner(), &tv, &s).is_none());
    for p in [Press::SlotPick(2), Press::SlotClear(2)] {
        assert!(
            matches!(refused(f.inner(), &c, p), Some(Refusal::NotOffered)),
            "a slot's press under the sheet"
        );
    }
    let mut fx = send(&mut f, &c, d.hold.expect("the hold is live"));
    let confirmed = reply(
        &mut f,
        &c,
        &mut fx,
        session_done(Done::ConfirmWallet(Ok(WalletId::minted(0)))),
    );
    let session::Change::ConfirmWallet(session::ConfirmWallet(sent)) = some_change(&confirmed)
    else {
        panic!("the hold confirms the wallet");
    };
    assert!(
        sent.policy == add.policy,
        "exactly the wallet the sheet listed"
    );
    assert_eq!(f.inner().at, Step::Check);
}

/// Invariant: While the wallet waits for the person's hold on its confirmation sheet, no reason of an earlier refusal stands beside the sheet; the hold still adds the wallet.
/// Regression: Create showed a reason beside the confirmation sheet while its wallet waited for the hold (main e4347e8d4).
/// Owner: app
#[test]
fn no_reason_stands_beside_the_confirmation_sheet() {
    use run::*;
    let (tv, s) = (view(), Session::of(&[0, 1, 2]));
    let c = cx(&tv, &s);
    let mut f = begun(&c);
    let _ = card(&mut f, &tv, &s, Press::Kind(NewKind::Multi.index()));
    let _ = onward(&mut f, &tv, &s);
    for k in 0..3u8 {
        let _ = card(&mut f, &tv, &s, Press::SlotHere(k, s.fp(usize::from(k))));
    }
    let said = |f: &Run| {
        faraday_app_test::with_show(|show| ShowFlow::failure(f.inner(), &c.view, show).is_some())
    };
    // The session refuses the wallet first: its reason stands.
    let mut fx = onward(&mut f, &tv, &s);
    let _ = reply(
        &mut f,
        &c,
        &mut fx,
        session_done(Done::AddWallet(Err(AddRefusal::Refused(
            faraday_keys::Refusal::Words(Text::of("x")),
        )))),
    );
    assert!(said(&f), "the refusal is shown");
    // The wallet is made again and held back for its sheet: the old reason goes.
    let mut fx = onward(&mut f, &tv, &s);
    let (change, answer) = changed(fx.changes.remove(0));
    let session::Change::AddWallet(add) = some_change(&change) else {
        panic!("the wallet is added");
    };
    let held = Confirm {
        policy: add.policy.clone(),
        name: None,
        source: WalletSource::Made,
    };
    let (msg, _) = answer(session_done(Done::AddWallet(Err(AddRefusal::Unconfirmed(
        held,
    )))));
    let _ = seen(faraday_kernel::route::<MakeWallet>(&mut f, msg, &c));
    assert!(dialog(&f, &tv, &s).is_some_and(|d| d.hold.is_some()));
    assert!(!said(&f), "no reason beside the sheet");
}

/// Invariant: A slot that changes while the wallet confirmation sheet stands (a key of the wallet leaves the session) takes the sheet down, and nothing is added; Cancel takes it down too and adds nothing.
/// Regression: The sheet stays up after its wallet's keys changed, so Hold to add this wallet adds the wallet the slots no longer show, or a key removed from the session still fills a slot (main 083d29bc5).
/// Owner: app
#[test]
fn a_slot_changed_under_the_sheet_takes_it_down_and_adds_nothing() {
    use run::*;
    let (tv, s) = (view(), Session::of(&[0, 1, 2]));
    let c = cx(&tv, &s);
    // Key 3 leaves the session while the sheet stands: its slot empties.
    let mut f = begun(&c);
    let _ = held_for_its_sheet(&mut f, &tv, &s);
    assert!(dialog(&f, &tv, &s).is_some());
    let fewer = Session::of(&[0, 1]);
    let fc = cx(&tv, &fewer);
    let gone = faraday_kernel::shared::Changed::Session(session::Changed::KeyGone(s.id(2)));
    let _ = seen(<MakeWallet as faraday_kernel::Feature>::notice(
        &mut f,
        &faraday_kernel::Notice::Shared(&gone),
        &fc,
    ));
    assert!(dialog(&f, &tv, &fewer).is_none(), "the sheet is gone");
    assert_eq!(
        f.inner().draft.filled(),
        2,
        "the removed key's slot is empty"
    );
    let hold = seen(faraday_kernel::route::<MakeWallet>(
        &mut f,
        FlowPress::<Step, Press>::Own(Press::Confirm).into(),
        &fc,
    ));
    assert!(
        hold.changes.is_empty() && hold.refused.len() == 1,
        "nothing is added"
    );
    // Cancel on the sheet: gone, nothing added.
    let mut g = begun(&c);
    let _ = held_for_its_sheet(&mut g, &tv, &s);
    let d = dialog(&g, &tv, &s).expect("the sheet");
    let (_, cancel) = d.actions.into_iter().next().expect("Cancel");
    let fx = send(&mut g, &c, cancel);
    assert!(fx.changes.is_empty() && dialog(&g, &tv, &s).is_none());
}

/// A flow on a multisig's first slot, its Keys card open with 12 words chosen.
fn on_the_card(tv: &TestView, s: &Session) -> MakeWallet {
    let c = cx(tv, s);
    let mut f = MakeWallet::past_vault();
    let _ = press(&mut f, &c, Press::Kind(NewKind::Multi.index()));
    let _ = forward(&mut f, &c).expect("Quorum");
    let _ = press(
        &mut f,
        &c,
        Press::Making(faraday_key_making::Press::Words(12)),
    );
    f
}

/// Invariant: While the device's generator has not answered the one press that asked, the card draws its Generator button dimmed, and draws it live again once the answer is in.
/// Regression: The button stays live while the ask is open, so a second press is taken and refused with no sign of why, or it stays dimmed after the answer.
/// Owner: app
#[test]
fn the_generators_button_is_dimmed_until_it_answers() {
    use faraday_key_making::{Msg as M, Press as P, Way};
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = on_the_card(&tv, &s);
    let _ = press(&mut f, &c, Press::OtherWays);
    let _ = press(&mut f, &c, Press::Making(P::Way(Way::Device.index())));
    assert!(drawn_presses(&f, &tv, &s).contains(&Press::Making(P::Draw)));
    let _ = StepFlow::own(&mut f, Own::Making(M::Press(P::Draw)), &c);
    assert!(
        !drawn_presses(&f, &tv, &s).contains(&Press::Making(P::Draw)),
        "no Generator press while the answer is awaited"
    );
    let _ = StepFlow::own(
        &mut f,
        Own::Making(M::Drawn(Ok(faraday_port::bytes::Bytes::new(vec![5; 32])))),
        &c,
    );
    assert!(drawn_presses(&f, &tv, &s).contains(&Press::Making(P::Draw)));
}

/// Invariant: Once the last entry of a source is in, the pad's keys are drawn dimmed and take no press, while Undo stays live.
/// Regression: The pad keeps its keys live after the count is reached, so a press the flow ignores looks as if it were taken.
/// Owner: app
#[test]
fn the_pad_is_dimmed_after_its_last_entry() {
    use faraday_key_making::{Press as P, Way};
    let (tv, s) = (view(), Session::of(&[0]));
    let c = cx(&tv, &s);
    let mut f = on_the_card(&tv, &s);
    let _ = press(&mut f, &c, Press::OtherWays);
    let _ = press(&mut f, &c, Press::Making(P::Way(Way::Hex.index())));
    for _ in 0..31 {
        let _ = press(&mut f, &c, Press::Making(P::Hex('0')));
    }
    assert!(drawn_presses(&f, &tv, &s).contains(&Press::Making(P::Hex('0'))));
    let _ = press(&mut f, &c, Press::Making(P::Hex('0')));
    let drawn = drawn_presses(&f, &tv, &s);
    assert!(!drawn.contains(&Press::Making(P::Hex('0'))));
    assert!(drawn.contains(&Press::Making(P::Undo)));
}

/// Invariant: Showing the card's made words works nothing out: the press that asks the device check, its answer and a note of the time count no costly work, the words having been made before the press.
/// Regression: The words were made or turned to words again for the answer or for each message while they showed, a costly call on the path of a press that shows a secret.
/// Owner: app
#[test]
fn showing_the_cards_words_works_nothing_out() {
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    let mut f = card_with_words(&c, 7);
    faraday_app_test::forget_counts();
    let gate = show_asked(&mut f, &c);
    cleared(&mut f, &c, gate);
    assert!(f.word(0, &view().ctx().view).is_some(), "the words show");
    let _ = StepFlow::notice(
        &mut f,
        &faraday_kernel::Notice::Facts(faraday_kernel::FactsChanged::Time),
        &c,
    );
    assert!(f.word(0, &view().ctx().view).is_some(), "they still show");
    assert_eq!(faraday_app_test::counted(), [], "nothing worked out");
}

/// Invariant: A Tools tile of one kind of wallet opens Make a new wallet on that kind: taken on the Kind card where the flow stands there, and held ticked under the Vault question, so that answering it lands on Kind with the kind chosen; a wallet already under way keeps its kind.
/// Regression: The Single key, Multisig, Taproot multisig and MuSig2 tiles opened nothing, and a press of a kind on the flow's Vault step is refused.
/// Owner: app
#[test]
fn a_tile_of_one_kind_of_wallet_opens_the_flow_on_that_kind() {
    let (tv, s) = (view(), Session::of(&[]));
    let c = cx(&tv, &s);
    // On the Vault question the kind is held, and the answer moves on to Kind with it chosen.
    let mut f = MakeWallet::new();
    assert_eq!(f.at, Step::Vault);
    let _ = seen(StepFlow::own(&mut f, Own::OpenOn(NewKind::Multi), &c));
    assert_eq!((f.at, f.draft.kind), (Step::Vault, NewKind::Multi));
    let _ = press(
        &mut f,
        &c,
        Press::Vault(faraday_present::vault_first::VaultPress::No),
    );
    assert_eq!((f.at, f.draft.kind), (Step::Kind, NewKind::Multi));
    // On the Kind card it is taken and the flow moves on.
    let mut f = MakeWallet::past_vault();
    let _ = seen(StepFlow::own(&mut f, Own::OpenOn(NewKind::MuSig), &c));
    assert_eq!(f.draft.kind, NewKind::MuSig);
    assert_ne!(f.at, Step::Kind);
    // A wallet under way keeps its kind.
    let _ = seen(StepFlow::own(&mut f, Own::OpenOn(NewKind::TapMulti), &c));
    assert_eq!(f.draft.kind, NewKind::MuSig);
}
