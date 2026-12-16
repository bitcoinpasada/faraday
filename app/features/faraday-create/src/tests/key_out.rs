//! A held key's account key out of its slot, for the cosigners who make the same wallet (`main`'s
//! `CKeyQr`, `Code::Key` and `CKeyOut`).

use super::elsewhere::noted;
use super::run::{Run, card};
use super::scan_slot::change;
use super::vault_key::on_keys;
use super::*;
use crate::draft::Source;
use crate::msg::KeyOut;
use faraday_kernel::FileId;
use faraday_kernel::session::{Admit, Placed, PublicFile, PutOutboxBeside};
use faraday_strings::EN;

/// BIP-39's first English vector, whose keys other wallets' tests publish.
const WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

/// Its account key for a native SegWit multisig on Bitcoin, as those wallets' BIP-48 tests give it.
const XPUB: &str = "xpub6DkFAXWQ2dHxq2vatrt9qyA3bXYU4ToWQwCHbf5XB2mSTexcHZCeKS1VZYcPoBd5X8yVcbXFHJR9R8UCVpt82VX1VhR28mCyxUFL4r6KFrf";

/// The three ways a held key's xpub goes out of slot `slot`.
fn outs(slot: u8) -> [Press; 3] {
    [KeyOut::Code, KeyOut::Picture, KeyOut::File].map(|how| Press::KeyOut(slot, how))
}

/// The file a press puts in the Outbox, and the note once it is there.
fn file(f: &mut Run, tv: &TestView, ses: &Session, press: Press) -> (PutOutboxBeside, String) {
    let mut fx = card(f, tv, ses, press);
    let (change, answer) = changed(fx.changes.remove(0));
    let AnyChange::Session(session::Change::PutOutboxBeside(put)) = change else {
        panic!("a file beside any of its name");
    };
    let (msg, _) = answer(session_done(Done::PutOutboxBeside(Ok(Placed {
        file: FileId::minted(3),
        name: put.name.clone(),
    }))));
    let fx = seen(faraday_kernel::route::<MakeWallet>(f, msg, &cx(tv, ses)));
    (put, noted(&fx))
}

/// Invariant: The slot of a multisig that holds a key of this session gives its account key to the cosigners three ways: a code titled for the key and the kind, with the ur:crypto-account other wallets read; a picture of it and a text file, both public, named for the key, and the note says the file waits. A cosigner's slot and a single key's have none of them.
/// Regression: A multisig's slot had no way to give out the key it holds: the cosigners could not make the same wallet from it.
/// Owner: app
#[test]
fn a_held_keys_xpub_goes_out_of_its_slot_three_ways() {
    let other = Session::of(&[1]);
    let (tv, mut ses) = (view(), Session::of(&[]));
    ses.keys
        .add_words(test_compute(), WORDS, "Published", None)
        .expect("a seed");
    let c = cx(&tv, &ses);
    let mut f = on_keys(&tv, &ses);
    let _ = card(&mut f, &tv, &ses, Press::SlotHere(0, ses.fp(0)));
    cosigner_in(&mut f, &tv, &ses, 1, &other.text(0, NewKind::Multi, 0));
    let drawn = drawn_presses(f.inner(), &tv, &ses);
    assert!(outs(2).iter().all(|p| !drawn.contains(p)), "no key yet");
    change(&mut f, &tv, &ses, 1);
    let drawn = drawn_presses(f.inner(), &tv, &ses);
    assert!(outs(1).iter().all(|p| !drawn.contains(p)), "a cosigner's");
    change(&mut f, &tv, &ses, 0);

    let key = format!("[73c5da0a/48h/0h/0h/2h]{XPUB}");
    let fx = card(&mut f, &tv, &ses, Press::KeyOut(0, KeyOut::Code));
    let [Out::PublicCode(code)] = fx.outs.as_slice() else {
        panic!("the press shows a code");
    };
    let kind = EN.create_multisig_native;
    assert_eq!(code.text.as_str(), key);
    assert_eq!(
        code.title,
        Text::fill(EN.code_view_xpub_kind, &["73c5da0a", kind])
    );
    assert_eq!(
        code.lines[0],
        Text::fill(
            EN.key_label_key_kind_path,
            &["73c5da0a", kind, "m/48h/0h/0h/2h"]
        )
    );
    let ur = code.key.clone().flatten().expect("a crypto-account");
    let mut read = faraday_codec::ur::Decoder::new();
    assert_eq!(read.receive(&ur), Ok(true));
    let Some(faraday_codec::ur::Message::Other { ur_type, cbor }) = read.message() else {
        panic!("a UR of another type");
    };
    let Ok(Some(faraday_qr::registry::Read::Keys(text))) =
        faraday_qr::registry::read(ur_type, cbor)
    else {
        panic!("keys");
    };
    assert!(text.lines().any(|l| l == key), "{text}");

    let (put, said) = file(&mut f, &tv, &ses, Press::KeyOut(0, KeyOut::File));
    assert_eq!(put.name.as_str(), "xpub-73c5da0a.txt");
    assert_eq!(
        String::from_utf8_lossy(put.bytes.expose()),
        format!("# Account xpub 73c5da0a, {kind}\n{key}\n")
    );
    assert!(matches!(put.admit, Admit::Public(PublicFile::AccountKey)));
    assert!(said.contains("xpub-73c5da0a.txt"), "{said}");
    let (put, _) = file(&mut f, &tv, &ses, Press::KeyOut(0, KeyOut::Picture));
    assert_eq!(put.name.as_str(), "xpub-73c5da0a.png");
    assert!(put.bytes.expose().starts_with(b"\x89PNG"));
    assert!(matches!(put.admit, Admit::Public(PublicFile::Picture)));
    assert_eq!(f.inner().draft.slots[0], Source::Here(ses.fp(0)));

    let mut one = super::run::begun(&c);
    for p in [
        Press::Kind(NewKind::NativeSegwit.index()),
        Press::Backup(Form::Words.code()),
        Press::SlotHere(0, ses.fp(0)),
    ] {
        let _ = super::run::send(&mut one, &c, FlowPress::Own(p));
    }
    for press in outs(0) {
        assert!(
            <MakeWallet as faraday_kernel::Feature>::refuses(
                &one,
                &FlowPress::Own(press).into(),
                &c.view
            )
            .is_some(),
            "a single key's slot gives none"
        );
    }
}

/// A cosigner's key scanned on slot `slot`, taken in.
fn cosigner_in(f: &mut Run, tv: &TestView, ses: &Session, slot: u8, text: &Text) {
    let c = cx(tv, ses);
    let own = FlowMsg::Own(Own::Offered(slot, text.clone()));
    let mut fx = seen(faraday_kernel::route::<MakeWallet>(f, own, &c));
    let same = session_done(Done::Follow(Ok(Followed::Same)));
    let _ = super::run::reply(f, &c, &mut fx, same);
    assert_eq!(
        f.inner().draft.slots[usize::from(slot)],
        Source::Cosigner(text.clone())
    );
}
