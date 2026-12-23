//! What a wallet's public files do for a person: a config or split sheets that rebuild another
//! wallet are not written, a text too big for one code is written as its text file, the names
//! removal looks for are the names written, a wallet with no public files writes none, a waiting
//! key is said on the pictures, and an answer is the last press's or no one's.

use std::cell::Cell;

use faraday_app_test::{Seen, TestView, changed, seen, test_compute, work};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_bip::silent_wallet::SilentWallet;
use faraday_codec::qr::{Ecc, byte_capacity};
use faraday_crypto::work::Compute;
use faraday_kernel::session::{self, Admit, Change};
use faraday_kernel::shared::{AnyChange, Done};
use faraday_kernel::{Carried, Ctx, Feature, Notice, PublicCode, WalletId, route};
use faraday_plan::Item;

use crate::{
    Backing, CodeRow, Inputs, Msg, Order, Out, Part, Press, PublicFile, PublicFiles, Shown, State,
    files, made, parts_made,
};
use faraday_present::wallet_files::pictures;

const MULTI: &str = "wsh(sortedmulti(2,[6738736c/48h/0h/0h/2h]xpub6FC1fXFP1GXLX5TKtcjHGT4q89SDRehkQLtbKJ2PzWcvbBHtyDsJPLtpLtkGqYNYZdVVAjRQ5kug9CsapegmmeRutpP7PW4u4wVF9JfkDhw/<0;1>/*,[b2b1f0cf/48h/0h/0h/2h]xpub6EWhjpPa6FqrcaPBuGBZRJVjzGJ1ZsMygRF26RwN932Vfkn1gyCiTbECVitBjRCkexEvetLdiqzTcYimmzYxyR1BZ79KNevgt61PDcukmC7/<0;1>/*))";
const SINGLE: &str = "wpkh([0f056943/84h/0h/0h]xpub6CRQzb8u9dmMcq5XAwwRn9gcoYCjndJkhKgD11WKzbVGd932UmrExWFxCAvRnDN3ez6ZujLmMvmLBaSWdfWVn75L83Qxu1qSX4fJNrJg2Gt/<0;1>/*)";

/// A backup that answers as set: whether the config and the sheets rebuild the wallet, and what
/// `held` the sheet was last asked with.
struct Fake {
    config: Option<String>,
    splits: bool,
    /// A share of this many characters, where a share is short otherwise.
    share_len: Option<usize>,
    sheets_rebuild: bool,
    sheet_held: Cell<Option<bool>>,
}

impl Fake {
    fn rebuilding() -> Self {
        Self {
            config: Some("name: Joint\n".to_string()),
            splits: true,
            share_len: None,
            sheets_rebuild: true,
            sheet_held: Cell::new(None),
        }
    }
}

impl Backing for Fake {
    fn has_multisig_config(&self) -> bool {
        true
    }
    fn checked_config(&self, _c: &Compute, _n: Network) -> Option<String> {
        self.config.clone()
    }
    fn splits(&self) -> bool {
        self.splits
    }
    fn split_plan(&self, _n: usize, _m: usize, _omit: usize) -> Vec<Vec<usize>> {
        vec![vec![0], vec![1]]
    }
    fn sheets_rebuild(&self, _c: &Compute, _n: Network, _plan: &[Vec<usize>]) -> bool {
        self.sheets_rebuild
    }
    fn wallet_json(&self) -> String {
        "{}".to_string()
    }
    fn sheet(&self, _c: &Compute, _n: Network, _s: &[Option<Fingerprint>], held: bool) -> String {
        self.sheet_held.set(Some(held));
        "faraday-sheet 1\nkind: wallet\nname: Joint\ndescriptor: wsh()\n".to_string()
    }
    fn split_share(&self, row: &[usize]) -> Option<String> {
        let head = format!("share {row:?}");
        Some(match self.share_len {
            Some(n) => format!("{head} {}", "x".repeat(n)),
            None => head,
        })
    }
    fn sheet_share(&self, i: usize, of: usize, share: &str) -> String {
        format!("faraday-sheet 1\nkind: share\nname: Joint\nindex: {i}\nof: {of}\nshare: {share}\n")
    }
}

fn inputs(descriptor: &str, blank: bool, held: bool) -> Inputs {
    let c = test_compute();
    let policy = WalletPolicy::parse_any(c, descriptor).expect("a sample descriptor");
    Inputs::new(
        "Joint Savings",
        policy,
        Network::Mainnet,
        Vec::new(),
        "2 of 2",
        (2, 2),
        None,
        blank,
        held,
    )
}

/// Invariant: A wallet with no public files makes none of any kind: no file and no picture.
/// Regression: A silent record a loaded key contradicts still writes its descriptor and sheets.
/// Owner: app
#[test]
fn a_wallet_with_no_public_files_makes_none() {
    let c = test_compute();
    let inp = inputs(SINGLE, true, false);
    let backing = Fake::rebuilding();
    for kind in PublicFile::all() {
        let m = files(c, &inp, &backing, kind, true);
        assert!(m.files.is_empty() && m.pictures.is_empty(), "{kind:?}");
    }
    assert!(pictures(&inp, &backing, PublicFile::DescriptorQr).is_empty());
}

/// Invariant: A silent wallet whose key waits for its backup has no descriptor code, and its sheet is made as waiting; one whose key does not wait has both.
/// Regression: The held flag is dropped, so the sheet carries an address code of a key not yet backed up, or the code of the descriptor is written (main 9dded92c6).
/// Owner: app
#[test]
fn a_held_wallet_has_no_descriptor_code_and_its_sheet_is_made_held() {
    let c = test_compute();
    let backing = Fake::rebuilding();
    let held = inputs(SINGLE, false, true);
    assert!(pictures(&held, &backing, PublicFile::DescriptorQr).is_empty());
    let sheet = files(c, &held, &backing, PublicFile::BackupSheet, true);
    assert_eq!(backing.sheet_held.get(), Some(true));
    assert_eq!(sheet.files.len(), 1);
    let free = inputs(SINGLE, false, false);
    assert_eq!(pictures(&free, &backing, PublicFile::DescriptorQr).len(), 1);
    let _ = files(c, &free, &backing, PublicFile::BackupSheet, true);
    assert_eq!(backing.sheet_held.get(), Some(false));
}

/// Invariant: The checklist's public file is its picture where the form has one and the text where it has the text or the picture came to nothing.
/// Regression: A held wallet's checklist makes no file at all because the picture came to nothing and the text is not made in its place.
/// Owner: app
#[test]
fn a_checklist_file_falls_back_to_its_text_when_the_picture_is_nothing() {
    let c = test_compute();
    let backing = Fake::rebuilding();
    let held = inputs(SINGLE, false, true);
    let step = |text| Part::Public {
        what: PublicFile::Descriptor,
        picture: Some(Shown::Descriptor),
        text,
    };
    let m = parts_made(c, &held, &backing, vec![step(false)]);
    assert_eq!(m.files.len(), 1);
    assert!(m.pictures.is_empty());
    let free = inputs(SINGLE, false, false);
    let m = parts_made(c, &free, &backing, vec![step(false)]);
    assert!(m.files.is_empty());
    assert_eq!(m.pictures.len(), 1);
    let both = parts_made(c, &free, &backing, vec![step(true)]);
    assert_eq!((both.files.len(), both.pictures.len()), (1, 1));
}

/// Invariant: Shares that do not rebuild the wallet are not written however the files are asked for, with their bytes or by name, and whether or not the backup says the wallet is split.
/// Regression: The check on the sheets is skipped by asking `files` directly, or run only where `splits` says so, so shares of another wallet go out under this wallet's name.
/// Owner: app
#[test]
fn shares_that_do_not_rebuild_are_not_written_by_any_route() {
    let c = test_compute();
    let inp = inputs(MULTI, false, false);
    for splits in [true, false] {
        let bad = Fake {
            sheets_rebuild: false,
            splits,
            ..Fake::rebuilding()
        };
        for bytes in [true, false] {
            let m = files(c, &inp, &bad, PublicFile::SplitShares, bytes);
            assert!(
                m.files.is_empty() && m.pictures.is_empty(),
                "{splits} {bytes}"
            );
            assert!(m.toast.is_some(), "why is said");
        }
    }
}

/// Invariant: A multisig config or BIP 129 record too big for one code (version 25, medium) is written as its text file, and one that fits is its picture.
/// Regression: The picture is made for any size, so a text past one code gets a code no scanner of ours writes and no text file.
/// Owner: app
#[test]
fn a_config_past_one_code_is_written_as_its_text() {
    let c = test_compute();
    let inp = inputs(MULTI, false, false);
    let cap = byte_capacity(25, Ecc::Medium);
    let step = || Part::Public {
        what: PublicFile::MultisigConfig,
        picture: Some(Shown::Code {
            what: PublicFile::MultisigConfig,
            title: "Joint".to_string(),
            name: "joint-multisig-config.png".to_string(),
            lines: Vec::new(),
        }),
        text: false,
    };
    let at = |len: usize| Fake {
        config: Some("c".repeat(len)),
        ..Fake::rebuilding()
    };
    let fits = parts_made(c, &inp, &at(cap), vec![step()]);
    assert!(fits.files.is_empty());
    assert_eq!(fits.pictures.len(), 1);
    let past = parts_made(c, &inp, &at(cap + 1), vec![step()]);
    assert!(past.pictures.is_empty());
    let names: Vec<&str> = past.files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["joint-savings-multisig-config.txt"]);
}

/// Invariant: The names asked for to remove a kind's files are the names its files are written under, pictures included: a descriptor's code, each share's code in parts, Specter DIY's parts.
/// Regression: The names leave out the pictures, so removing a press leaves its PNGs on the stick.
/// Owner: app
#[test]
fn the_names_for_removal_are_the_names_written() {
    let c = test_compute();
    let inp = inputs(MULTI, false, false);
    let backing = Fake {
        share_len: Some(3000),
        ..Fake::rebuilding()
    };
    for kind in [
        PublicFile::DescriptorQr,
        PublicFile::SplitShares,
        PublicFile::SpecterDiyQr,
    ] {
        let mut written = files(c, &inp, &backing, kind, true).names();
        let by_name = files(c, &inp, &backing, kind, false);
        assert!(by_name.pictures.is_empty(), "{kind:?}");
        let mut named: Vec<String> = by_name.files.iter().map(|(n, _)| n.clone()).collect();
        assert!(named.iter().any(|n| n.ends_with(".png")), "{kind:?}");
        written.sort();
        named.sort();
        assert_eq!(written, named, "{kind:?}");
    }
    let shares = files(c, &inp, &backing, PublicFile::SplitShares, false);
    assert!(
        shares
            .files
            .iter()
            .any(|(n, _)| n.contains("-share-1-of-2-part-1-of-"))
    );
}

/// Invariant: A multisig config that does not rebuild the wallet is not written, and the making says why.
/// Regression: The check on the config is dropped, so a config for another wallet goes to the stick as this wallet's.
/// Owner: app
#[test]
fn a_config_that_rebuilds_another_wallet_is_not_written() {
    let bad = Fake {
        config: None,
        ..Fake::rebuilding()
    };
    let inp = inputs(MULTI, false, false);
    let m = made(test_compute(), &inp, &bad, PublicFile::MultisigConfig);
    assert!(m.files.is_empty() && m.pictures.is_empty());
    assert!(m.toast.is_some());
}

/// Invariant: While a key of a wallet waits for its backup, the pictures of its codes the sheet makes, the descriptor's and Specter DIY's, say one thing more, before all else; a backup's checklist's, which are kept once it is done, do not, and neither does the sheet's while no key waits.
/// Regression: The picture of a new wallet's descriptor, given out or kept, said nothing of the key not yet backed up (main 6b6f01d22).
/// Owner: app
#[test]
fn a_waiting_keys_wallet_says_so_on_its_pictures() {
    let lines = |held: bool, omit: Option<usize>, what: PublicFile| {
        let mut view = TestView::device()
            .with_key(faraday_testkit::test_seeds()[0])
            .with_loaded_wallet(kit(None));
        if held {
            view = view.with_held_key();
        }
        let cx = view.ctx();
        let w = &cx.view.session.wallets()[0];
        let inp = crate::inputs_of(w, omit, &cx);
        pictures(&inp, &Fake::rebuilding(), what).remove(0).lines
    };
    for what in [PublicFile::DescriptorQr, PublicFile::SpecterDiyQr] {
        let free = lines(false, None, what);
        assert_eq!(lines(true, None, what)[1..], free);
        assert_eq!(lines(true, Some(1), what), free);
    }
}

/// The Spending test wallet, or one of `descriptor` in its place.
fn kit(descriptor: Option<String>) -> faraday_testkit::TestWallet {
    let mut kit = faraday_testkit::kits()
        .into_iter()
        .find(|k| k.id == "spending")
        .expect("the test wallet");
    if let Some(descriptor) = descriptor {
        kit.descriptor = descriptor;
    }
    kit
}

fn send(state: &mut State, cx: &Ctx<'_>, msg: Msg) -> Seen<Msg, Out> {
    seen(route::<PublicFiles>(state, msg, cx))
}

/// The Public files sheet of the session's first wallet, up.
fn sheet(cx: &Ctx<'_>) -> (State, WalletId) {
    let (mut state, _) = PublicFiles::start(&mut Carried::empty(), cx);
    let id = cx.view.session.wallets()[0].id;
    let _ = send(&mut state, cx, Msg::Open(id));
    (state, id)
}

/// What the one job `msg` starts ends in, run and not yet given back.
fn answer(state: &mut State, cx: &Ctx<'_>, msg: Msg) -> Msg {
    let mut fx = send(state, cx, msg);
    work(fx.jobs.pop().expect("a job")).1
}

/// The code `press` shows.
fn shown(state: &mut State, cx: &Ctx<'_>, press: Press) -> PublicCode {
    let msg = answer(state, cx, Msg::Press(press));
    let Some(Out::PublicCode(code)) = send(state, cx, msg).outs.pop() else {
        panic!("a code to show");
    };
    *code
}

/// Invariant: The checklist's files are not put in the Outbox where their wallet left the session while they were made, and what is asked for next is made at once, without waiting for them.
/// Regression: The making of a wallet that is gone stays waited for, so the next Make them does nothing; or its late files are put as the next one's.
/// Owner: app
#[test]
fn a_checklists_files_go_with_their_wallet() {
    let order = |wallet, item| {
        Msg::Checklist(Order {
            wallet,
            item,
            split: false,
            software: [false; 5],
            form: [false, true],
            omit: 1,
        })
    };
    let view = TestView::device().with_loaded_wallet(kit(None));
    let cx = view.ctx();
    let (mut state, id) = sheet(&cx);
    let late = answer(&mut state, &cx, order(id, Item::PublicFiles));
    let gone = TestView::device();
    let _ = PublicFiles::notice(&mut state, &Notice::Left, &gone.ctx());
    let next = answer(&mut state, &cx, order(id, Item::Sheets));
    let fx = send(&mut state, &cx, late);
    assert!(fx.changes.is_empty() && fx.outs.is_empty());
    let fx = send(&mut state, &cx, next);
    assert_eq!(fx.changes.len(), 1);
    assert!(matches!(
        &fx.outs[..],
        [Out::Listed { item: Item::Sheets, names, .. }] if names.len() == 1
    ));
}

/// Invariant: A silent payments wallet's sp() descriptor, which carries its scan key, is handed to the Secret out sheet and never put in the Outbox by the press; in Practice the press is refused.
/// Regression: The descriptor is written as the wallet's other files are, or the Public files sheet's press on it has no refusal, so a secret could be taken away from a demo.
/// Owner: app
#[test]
fn the_sp_descriptor_leaves_by_the_secret_sheet_alone() {
    let press = |view: TestView, network| {
        let seed = faraday_testkit::test_seeds()[0];
        let mut keys = faraday_keys::Keys::on(network, true);
        let added = keys.add_words(test_compute(), seed.words, seed.name, None);
        assert!(added.is_ok());
        let r = keys.silent_receiver(test_compute(), 0, 0).expect("a key");
        let view = view.with_key(seed).with_silent_wallet(SilentWallet {
            network,
            fingerprint: keys.info(0).expect("a key").fingerprint,
            account: 0,
            scan: r.scan_public_key(),
            spend: r.spend_public_key(),
            labels: 0,
        });
        let cx = view.ctx();
        let (mut state, _) = sheet(&cx);
        let make = Msg::Press(Press::Make(PublicFile::SpDescriptor));
        let fx = send(&mut state, &cx, make);
        assert!(fx.changes.is_empty() && fx.jobs.is_empty());
        (matches!(&fx.outs[..], [Out::Secret(_)]), fx.refused.len())
    };
    assert_eq!(press(TestView::device(), Network::Mainnet), (true, 0));
    assert_eq!(press(TestView::demo(), Network::Testnet), (false, 1));
}

/// Invariant: A key's file the Outbox would not take is told, as one it took is, and not as waiting there.
/// Regression: A put the Outbox refused had no words, so a press on a key's row seemed to do nothing, or was told as done.
/// Owner: app
#[test]
fn a_put_the_outbox_refuses_is_said() {
    let (view, fp, _) = at_bip87();
    let cx = view.ctx();
    let (mut state, _) = sheet(&cx);
    let mut told = |answer: fn(session::PutOutboxBeside) -> session::Done| {
        let press = Msg::Press(Press::Key(CodeRow::Key(fp)));
        let mut fx = send(&mut state, &cx, press);
        let (any, reply) = changed(fx.changes.pop().expect("a file to put"));
        let AnyChange::Session(Change::PutOutboxBeside(put)) = any else {
            panic!("a file put in the Outbox");
        };
        let (msg, _) = reply(Done::Session(answer(put)));
        let fx = send(&mut state, &cx, msg);
        assert_eq!(fx.notes.len(), 1);
        view.showing(|_, show| match fx.notes[0].words(show) {
            faraday_kernel::Line::Fixed(t) => t.to_owned(),
            faraday_kernel::Line::Filled(t) => t.to_string(),
        })
    };
    let taken = told(|put| {
        session::Done::PutOutboxBeside(Ok(session::Placed {
            file: faraday_kernel::FileId::minted(0),
            name: put.name,
        }))
    });
    let refused = told(|_| session::Done::PutOutboxBeside(Err(faraday_keys::Refusal::Unconfirmed)));
    assert_ne!(taken, refused);
}

/// A 2-of-2 `wsh` wallet at BIP-87's path whose first key is loaded here: its fingerprint and the
/// key as the descriptor writes it.
fn at_bip87() -> (TestView, [u8; 4], String) {
    use faraday_bip::keys::MultisigScriptType::NativeSegwit;
    let c = test_compute();
    let seeds = faraday_testkit::test_seeds();
    let mut keys = faraday_keys::Keys::on(Network::Testnet, true);
    for s in &seeds[..2] {
        assert!(keys.add_words(c, s.words, s.name, None).is_ok());
    }
    let key = |place: usize| {
        let a = keys
            .multisig_account(c, place, NativeSegwit, 0, true)
            .expect("the key")
            .expect("its account");
        let fp = faraday_keys::fp_text(a.fingerprint);
        (
            a.fingerprint.0,
            format!("[{}/87h/1h/0h]{}", fp.as_str(), a.xpub),
        )
    };
    let (fp, own) = key(0);
    let descriptor = format!("wsh(sortedmulti(2,{own}/<0;1>/*,{}/<0;1>/*))", key(1).1);
    let view = TestView::device_on(Network::Testnet)
        .with_key(seeds[0])
        .with_loaded_wallet(kit(Some(descriptor)));
    (view, fp, own)
}

/// Invariant: A key of a `wsh` multisig at BIP-87's account path has its own code and its signed record from that path, and the code is read back as that key.
/// Regression: A multisig wallet at BIP-87's path gave no ur:crypto-account code and no signed BIP 129 key record (main 7299afb3b).
/// Owner: app
#[test]
fn a_key_at_bip_87s_path_has_its_code_and_record() {
    let (view, fp, own) = at_bip87();
    let cx = view.ctx();
    let (mut state, _) = sheet(&cx);
    let code = shown(&mut state, &cx, Press::Show(CodeRow::Key(fp)));
    let ur = code.key.flatten().expect("as ur:crypto-account");
    let mut decoder = faraday_codec::ur::Decoder::new();
    assert_eq!(decoder.receive(&ur), Ok(true));
    let Some(faraday_codec::ur::Message::Other { cbor, .. }) = decoder.into_message() else {
        panic!("an account");
    };
    let Ok(Some(faraday_qr::registry::Read::Keys(read))) =
        faraday_qr::registry::read("crypto-account", &cbor)
    else {
        panic!("keys");
    };
    assert!(read.lines().any(|l| l == own), "{read}");
    let record = shown(&mut state, &cx, Press::Show(CodeRow::Record(fp)));
    assert!(record.text.as_str().contains(&own));
}

/// Invariant: What a worker made is given only for the last press: not after the sheet was put away or its page left, not where the wallet is gone, and never as the answer to a press made since, on the same row or another.
/// Regression: A code asked for to show, its sheet closed and opened again, came up in answer to PNG on the same row, and the picture asked for was never kept.
/// Owner: app
#[test]
fn a_late_answer_is_never_taken_for_a_later_press() {
    let view = TestView::device().with_loaded_wallet(kit(Some(MULTI.to_owned())));
    let cx = view.ctx();
    let row = CodeRow::File(PublicFile::Bsms);
    let nothing =
        |fx: Seen<Msg, Out>| fx.outs.is_empty() && fx.changes.is_empty() && fx.notes.is_empty();
    for ask in [Press::Show(row), Press::Make(PublicFile::Bsms)] {
        let (mut state, id) = sheet(&cx);
        let late = answer(&mut state, &cx, Msg::Press(ask.clone()));
        let _ = send(&mut state, &cx, Msg::Press(Press::Close));
        let _ = send(&mut state, &cx, Msg::Open(id));
        let picture = answer(&mut state, &cx, Msg::Press(Press::Png(row)));
        assert!(nothing(send(&mut state, &cx, late)));
        let mut fx = send(&mut state, &cx, picture);
        let (any, _) = changed(fx.changes.pop().expect("the picture is kept"));
        assert!(matches!(
            any,
            AnyChange::Session(Change::PutOutbox(put))
                if put.admit == Admit::Public(session::PublicFile::Picture)
        ));

        let left = answer(&mut state, &cx, Msg::Press(ask.clone()));
        let _ = PublicFiles::notice(&mut state, &Notice::Left, &cx);
        assert!(nothing(send(&mut state, &cx, left)));

        let _ = send(&mut state, &cx, Msg::Open(id));
        let gone = answer(&mut state, &cx, Msg::Press(ask));
        assert!(nothing(send(&mut state, &TestView::device().ctx(), gone)));
    }
}

/// Invariant: Split sheets made again on the sheet of a wallet whose backup is past its lock are the backup's own, byte for byte, as many keys left off each as its plan says; the sheet's own Make leaves off its usual number.
/// Regression: They were made with the usual number under the same names, so the backup's stick took shares the plan did not ask for, or none that could be made again.
/// Owner: app
#[test]
fn split_sheets_made_again_are_the_plans() {
    let c = test_compute();
    let mut keys = faraday_keys::Keys::on(Network::Testnet, true);
    let xpubs: Vec<_> = (0..3)
        .map(|n| {
            let s = faraday_testkit::test_seeds()[n];
            assert!(keys.add_words(c, s.words, s.name, None).is_ok());
            let account = keys.multisig_account(
                c,
                n,
                faraday_bip::keys::MultisigScriptType::NativeSegwit,
                0,
                true,
            );
            let a = account.expect("the key").expect("its account");
            let fp = faraday_keys::fp_text(a.fingerprint);
            format!("[{}/87h/1h/0h]{}/<0;1>/*", fp.as_str(), a.xpub)
        })
        .collect();
    let descriptor = format!("wsh(sortedmulti(3,{}))", xpubs.join(","));
    let view = TestView::device_on(Network::Testnet).with_loaded_wallet(kit(Some(descriptor)));
    let cx = view.ctx();
    let (mut state, wallet) = sheet(&cx);
    let mut files = |msg| match answer(&mut state, &cx, msg) {
        Msg::Made(ticket, ready, _) => {
            assert!(state.take(ticket));
            ready.files
        }
        Msg::Listed(_, _, ready, _) => ready.files,
        _ => panic!("files"),
    };
    let what = PublicFile::SplitShares;
    let again = files(Msg::AsPlanned(what, 1));
    let usual = files(Msg::Press(Press::Make(what)));
    let plans = files(Msg::Checklist(Order {
        wallet,
        item: Item::Sheets,
        split: true,
        software: [false; 5],
        form: [false, true],
        omit: 1,
    }));
    assert!(!plans.is_empty() && again == plans);
    assert!(usual != plans);
}
