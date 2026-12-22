//! A cosigner's key scanned at Home while a wallet is being made: it is filed and goes to the slot
//! that waits (`main`'s `create_scan_arrived`).

use super::run::{Run, card, reply};
use super::scan_slot::{change, loaded, said};
use super::vault_key::{about, on_keys, shelf};
use super::*;
use crate::draft::Source;
use faraday_kernel::FileId;
use faraday_kernel::session::{Arrival, Arrived};
use faraday_port::bytes::Bytes;
use faraday_strings::EN;

/// The name the Inbox gives the scanned file.
const NAME: &str = "scanned.txt";

/// The one note of `fx`, in the words the frame shows.
pub(super) fn noted(fx: &Fx) -> String {
    let [note] = fx.notes.as_slice() else {
        panic!("one note");
    };
    faraday_app_test::with_show(|show| match note.words(show) {
        faraday_kernel::Line::Fixed(t) => t.to_string(),
        faraday_kernel::Line::Filled(t) => t.as_str().to_string(),
    })
}

/// `text` scanned at Home: the session files it and reads it back. What the flow does with it.
fn scanned(f: &mut Run, c: &Ctx<'_>, text: &str) -> Fx {
    let bytes = || Bytes::new(text.as_bytes().to_vec());
    let own = FlowMsg::Own(Own::ScannedElsewhere(bytes()));
    let mut fx = seen(faraday_kernel::route::<MakeWallet>(f, own, c));
    let (put, answer) = changed(fx.changes.remove(0));
    assert!(
        matches!(some_change(&put), session::Change::PutInbox(p) if p.bytes.expose() == text.as_bytes()),
        "the key goes to Files as it was read"
    );
    let file = FileId::minted(7);
    let (msg, _) = answer(session_done(Done::PutInbox(Ok(Arrived {
        file,
        name: Text::of(NAME),
        how: Arrival::Listed,
    }))));
    let mut fx = seen(faraday_kernel::route::<MakeWallet>(f, msg, c));
    if fx.changes.is_empty() {
        return fx;
    }
    let (_, answer) = changed(fx.changes.remove(0));
    let (msg, _) = answer(session_done(Done::ReadFile(Ok(bytes()))));
    seen(faraday_kernel::route::<MakeWallet>(f, msg, c))
}

/// The session answers that the key's network is the one it is in: the note that follows.
fn same(f: &mut Run, c: &Ctx<'_>, fx: &mut Fx) -> String {
    let (_, answer) = changed(fx.changes.remove(0));
    let (msg, _) = answer(session_done(Done::Follow(Ok(Followed::Same))));
    noted(&seen(faraday_kernel::route::<MakeWallet>(f, msg, c)))
}

/// Invariant: A cosigner's key scanned at Home while a multisig is being made goes to the first slot left for later, then to the first with no key, never to the one an open vault's key is loading for; each time Make a new wallet opens and the note names the file and the key's number. With no slot waiting, the key is in Files and the note says so.
/// Regression: Home's Scan named an account key as a kind it does not take, so a cosigner's key shown while the wallet waited for it had to be scanned again on its slot.
/// Owner: app
#[test]
fn a_key_scanned_at_home_fills_the_slot_that_waits() {
    let other = Session::of(&[1, 2]);
    let key = |i| other.text(i, NewKind::Multi, 0);
    let tv = view().with_vaults(Box::new(shelf()));
    let ses = Session::of(&[0]);
    let c = cx(&tv, &ses);
    let mut f = on_keys(&tv, &ses);
    // Key 1 and Key 3 are left for later, Key 2 holds nothing; the vault's key loads for Key 1.
    for slot in 0..3 {
        let _ = card(&mut f, &tv, &ses, Press::SlotLater(slot));
    }
    change(&mut f, &tv, &ses, 1);
    let _ = card(&mut f, &tv, &ses, Press::SlotClear(1));
    change(&mut f, &tv, &ses, 0);
    let mut fx = card(&mut f, &tv, &ses, Press::SlotVault(0, about()));
    let (_, vault) = changed(fx.changes.remove(0));

    for (i, number) in [(0, "3"), (1, "2")] {
        assert!(f.inner().awaits_cosigner(), "Key {number} waits");
        let mut fx = scanned(&mut f, &c, &key(i));
        assert!(matches!(fx.outs.as_slice(), [Out::Open]), "the flow opens");
        assert_eq!(
            same(&mut f, &c, &mut fx),
            Text::fill(EN.scanned_is_key, &[NAME, number]).as_str()
        );
    }
    assert_eq!(
        f.inner().draft.slots,
        [
            Source::Later,
            Source::Cosigner(key(1)),
            Source::Cosigner(key(0))
        ]
    );
    assert!(!f.inner().awaits_cosigner(), "Key 1 waits for the vault's");
    loaded(&mut f, &c, vault);
    assert_eq!(f.inner().draft.slots[0], Source::Here(about()));

    let fx = scanned(&mut f, &c, &key(0));
    assert!(fx.changes.is_empty(), "nothing is followed for it");
    assert_eq!(
        noted(&fx),
        Text::fill(EN.scanned_is_in_files, &[NAME]).as_str()
    );
}

/// Invariant: A key scanned at Home that the slot that waits cannot take fills nothing: it stays in Files, and the note names the file, the key's number and why. A wallet's description is the slot's only where it holds a key the slot can take.
/// Regression: The key was dropped with nothing said; every description scanned while a wallet was being made was taken for a cosigner's, so Home's Scan loaded no wallet.
/// Owner: app
#[test]
fn a_key_the_waiting_slot_cannot_take_stays_in_files() {
    let other = Session::of(&[1, 2]);
    let (tv, ses) = (view(), Session::of(&[0]));
    let c = cx(&tv, &ses);
    let mut f = on_keys(&tv, &ses);
    let texts = [
        other.text(0, NewKind::Multi, 0),
        other.text(1, NewKind::Multi, 0),
    ];
    let two = NewKind::Multi.descriptor(2, &texts);
    assert!(!f.inner().awaits_key_of(&two, &c), "a wallet of two keys");
    assert!(f.inner().awaits_key_of(&texts[0], &c), "one key");
    // A single key's account key, which a multisig's slot does not take.
    let fx = scanned(&mut f, &c, &other.text(0, NewKind::NativeSegwit, 0));
    assert!(fx.changes.is_empty(), "nothing is followed for it");
    let why = Text::fill(
        EN.create_scan_not_for,
        &["84h/0h/0h", EN.create_multisig_native],
    );
    assert_eq!(
        noted(&fx),
        Text::fill(EN.create_scan_not_in_slot, &[NAME, "1", &why]).as_str()
    );
    assert_eq!(f.inner().draft.filled(), 0);

    // A single key's wallet waits for no cosigner.
    let mut one = super::run::begun(&c);
    let _ = card(
        &mut one,
        &tv,
        &ses,
        Press::Kind(NewKind::NativeSegwit.index()),
    );
    assert!(!one.inner().awaits_cosigner());
    assert!(!one.inner().awaits_key_of(&texts[0], &c));
    // Nor does one whose first scanned key is still being taken.
    let mut fx = scanned(&mut f, &c, &texts[0]);
    assert!(!f.inner().awaits_cosigner());
    let _ = reply(
        &mut f,
        &c,
        &mut fx,
        session_done(Done::Follow(Ok(Followed::Same))),
    );
    assert!(f.inner().awaits_cosigner());
}

/// Invariant: The key a seed or a share read on a slot's Scan loads fills that slot alone. A slot filled while it loaded keeps its key and the card says so; a key another slot holds fills no second one; and a key the session does not hold fills none.
/// Regression: The key replaced a cosigner's that had come in meanwhile, or went to the first slot waiting instead of the one pressed.
/// Owner: app
#[test]
fn a_key_read_on_a_slots_scan_fills_that_slot_alone() {
    let other = Session::of(&[2]);
    let cosigner = other.text(0, NewKind::Multi, 0);
    let (tv, ses) = (view(), Session::of(&[0, 1]));
    let c = cx(&tv, &ses);
    let mut f = on_keys(&tv, &ses);
    for slot in 0..3 {
        let _ = card(&mut f, &tv, &ses, Press::SlotLater(slot));
    }
    let loaded = |f: &mut Run, slot, fp| {
        let own = FlowMsg::Own(Own::SlotKey(slot, fp));
        let _ = seen(faraday_kernel::route::<MakeWallet>(f, own, &c));
    };
    let [a, b] = [ses.fp(0), ses.fp(1)];
    loaded(&mut f, 1, other.fp(0));
    assert_eq!(
        f.inner().draft.slots,
        [Source::Later, Source::Later, Source::Later]
    );
    loaded(&mut f, 1, a);
    let held = [Source::Later, Source::Here(a), Source::Later];
    assert_eq!(f.inner().draft.slots, held);
    assert_eq!(said(&f, &tv, &ses), None);
    loaded(&mut f, 2, a);
    assert_eq!(f.inner().draft.slots, held, "the same key twice");
    assert!(said(&f, &tv, &ses).is_some());

    let mut fx = scanned(&mut f, &c, &cosigner);
    let _ = same(&mut f, &c, &mut fx);
    let held = f.inner().draft.slots.clone();
    assert!(matches!(held.first(), Some(Source::Cosigner(_))));
    loaded(&mut f, 0, b);
    assert_eq!(
        f.inner().draft.slots,
        held,
        "Key 1 keeps the cosigner's key"
    );
    assert!(
        said(&f, &tv, &ses).is_some_and(|t| t.contains('1')),
        "the card says Key 1 was filled"
    );
}

/// The entries counted on the card's pad, as it draws them: "1 of 50 rolls".
pub(super) fn counted(f: &Run, tv: &TestView, s: &Session) -> Option<String> {
    use faraday_organisms::content::Organism;
    let c = cx(tv, s);
    faraday_app_test::with_show(|show| {
        let drawn = faraday_present::ShowFlow::card(f.inner(), &c.view, show).0;
        drawn.into_iter().find_map(|b| match b {
            Block::Part(Organism::DiceCount(m)) => Some(m.line.as_str().to_string()),
            _ => None,
        })
    })
}

/// Invariant: A cosigner's key scanned at Home goes to a slot nothing is being made for, and the rolls of another slot stay on it, also where that slot held a key and was opened again; where the only slot with no key has rolls, the key is not placed, the rolls stay and the note says why.
/// Regression: The key scanned takes the slot the person is rolling a key for, and the rolls are gone.
/// Owner: app
#[test]
fn a_key_scanned_at_home_never_wipes_a_key_being_made() {
    use faraday_key_making::Press as P;
    let other = Session::of(&[1, 2]);
    let key = |i| other.text(i, NewKind::Multi, 0);
    let (tv, ses) = (view(), Session::of(&[0]));
    let c = cx(&tv, &ses);
    let roll = |f: &mut Run| {
        let _ = card(f, &tv, &ses, Press::Making(P::Words(12)));
        let _ = card(f, &tv, &ses, Press::Making(P::Typing(false)));
        let _ = card(f, &tv, &ses, Press::Making(P::Roll(2)));
        counted(f, &tv, &ses).expect("the pad counts it")
    };
    for held in [false, true] {
        let mut f = on_keys(&tv, &ses);
        if held {
            let _ = card(&mut f, &tv, &ses, Press::SlotHere(0, ses.fp(0)));
            change(&mut f, &tv, &ses, 0);
            let _ = card(&mut f, &tv, &ses, Press::KeyOnCard(0));
        }
        let one = roll(&mut f);
        for (i, number) in [(0, "2"), (1, "3")] {
            assert!(f.inner().awaits_cosigner());
            let mut fx = scanned(&mut f, &c, &key(i));
            assert_eq!(
                same(&mut f, &c, &mut fx),
                Text::fill(EN.scanned_is_key, &[NAME, number]).as_str()
            );
            assert_eq!(counted(&f, &tv, &ses), Some(one.clone()), "held: {held}");
        }
        if held {
            continue;
        }
        assert!(f.inner().awaits_cosigner(), "Home still sends the key here");
        let fx = scanned(&mut f, &c, &key(0));
        assert!(fx.changes.is_empty(), "nothing is followed for it");
        let why = EN.create_scan_being_made;
        assert_eq!(
            noted(&fx),
            Text::fill(EN.create_scan_not_in_slot, &[NAME, "1", why]).as_str()
        );
        assert_eq!(counted(&f, &tv, &ses), Some(one), "the roll stays");
    }
}
