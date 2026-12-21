//! What a wallet's public files do for a person: a kind read from a message is one of the fifteen
//! and no other, a multisig config or split sheets that rebuild another wallet are not written, a
//! text too big for one code is written as its text file, the names removal looks for are the
//! names written, a wallet with no public files writes none, a silent wallet whose key waits has
//! no descriptor code and its sheet is made as waiting, and Specter DIY's pictures are as many as
//! its numbered parts.

use std::cell::Cell;

use faraday_app_test::{TestView, seen, test_compute};
use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::WalletPolicy;
use faraday_codec::qr::{Ecc, byte_capacity};
use faraday_crypto::work::Compute;
use faraday_kernel::{Carried, Feature, Line, Worded};
use faraday_strings::EN;
use faraday_text::Text;

use crate::{
    Backing, Codes, Inputs, Msg, Part, Press, PublicFile, PublicFiles, Shown, Then, answer_kept,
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

/// Invariant: A kind read from a message is one of the fifteen rows, and any other number names no kind.
/// Regression: A value outside the rows is guessed into the nearest kind, so a stale or forged press makes a file the person never asked for.
/// Owner: app
#[test]
fn a_kind_read_from_a_message_is_one_of_the_fifteen_and_no_other() {
    for n in 0..=255u8 {
        let kind = PublicFile::from_wire(n);
        assert_eq!(kind.is_some(), (1..=15).contains(&n), "value {n}");
        if let Some(k) = kind {
            assert_eq!(k.wire(), n);
        }
    }
}

/// Invariant: A multisig config that does not rebuild the wallet is not written: no file, and the toast says it rebuilds another.
/// Regression: The check on the config is dropped, so a config for another wallet goes to the stick as this wallet's.
/// Owner: app
#[test]
fn a_config_that_rebuilds_another_wallet_is_not_written() {
    let c = test_compute();
    let inp = inputs(MULTI, false, false);
    let bad = Fake {
        config: None,
        ..Fake::rebuilding()
    };
    let m = made(c, &inp, &bad, PublicFile::MultisigConfig);
    assert!(m.files.is_empty());
    assert_eq!(m.toast.as_deref(), Some(EN.backup_config_rebuilds_another));
    let good = made(c, &inp, &Fake::rebuilding(), PublicFile::MultisigConfig);
    assert_eq!(good.files.len(), 1);
    assert_eq!(good.files[0].0, "joint-savings-multisig-config.txt");
    assert!(good.toast.is_none());
}

/// Invariant: Split sheets that do not rebuild the wallet are not written: no file or picture, and the toast says they rebuild another.
/// Regression: The check on the sheets is dropped, so shares of another wallet go out under this wallet's name.
/// Owner: app
#[test]
fn split_sheets_that_rebuild_another_wallet_are_not_written() {
    let c = test_compute();
    let inp = inputs(MULTI, false, false);
    let bad = Fake {
        sheets_rebuild: false,
        ..Fake::rebuilding()
    };
    let m = made(c, &inp, &bad, PublicFile::SplitShares);
    assert!(m.files.is_empty() && m.pictures.is_empty());
    assert_eq!(m.toast.as_deref(), Some(EN.backup_sheets_rebuild_another));
    let good = made(c, &inp, &Fake::rebuilding(), PublicFile::SplitShares);
    let names: Vec<&str> = good.files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "joint-savings-share-1-of-2.pdf",
            "joint-savings-share-1-of-2.txt",
            "joint-savings-share-2-of-2.pdf",
            "joint-savings-share-2-of-2.txt",
        ]
    );
    assert_eq!(good.pictures.len(), 2);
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

/// Invariant: Specter DIY's pictures are named as many as its numbered parts, each part its own file, and a text that fits a part is one unnumbered code.
/// Regression: The names are counted from a different split than the codes, so a part is overwritten or a code has no name.
/// Owner: app
#[test]
fn specter_diy_pictures_are_as_many_as_its_parts() {
    let backing = Fake::rebuilding();
    let (name, text) =
        &faraday_present::wallet_files::specter_diy_parts("joint", "addwallet short")[0];
    assert_eq!(
        (name.as_str(), text.as_str()),
        ("joint-specter-diy.png", "addwallet short")
    );
    let many = pictures(
        &inputs(MULTI, false, false),
        &backing,
        PublicFile::SpecterDiyQr,
    );
    let Codes::Parts(parts) = &many[0].codes else {
        panic!("Specter's pictures are numbered parts");
    };
    let k = parts.len();
    assert!(k > 1, "a two key command is past one code");
    for (j, (name, text)) in parts.iter().enumerate() {
        assert_eq!(
            name,
            &format!("joint-savings-specter-diy-part-{}-of-{k}.png", j + 1)
        );
        assert!(text.starts_with(&format!("p{}of{k} ", j + 1)));
    }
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

/// Invariant: A worker's answer is dropped where the person moved, the wallet is gone, or the backup is no longer open (except for one kind pressed alone).
/// Regression: A late answer lands on another screen or for a wallet that is no longer open.
/// Owner: app
#[test]
fn a_late_answer_is_dropped() {
    assert!(answer_kept(true, true, true, Then::Files));
    assert!(!answer_kept(false, true, true, Then::Files));
    assert!(!answer_kept(true, false, true, Then::Out));
    assert!(!answer_kept(true, true, false, Then::Checklist));
    assert!(answer_kept(true, true, false, Then::Out));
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
            assert_eq!(m.toast.as_deref(), Some(EN.backup_sheets_rebuild_another));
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

/// Invariant: A silent payments descriptor is not written here; the other software's files are named for the wallet.
/// Regression: The silent kind writes the scan key's descriptor into the public files.
/// Owner: app
#[test]
fn the_silent_descriptor_is_not_written_here() {
    let c = test_compute();
    let inp = inputs(SINGLE, false, false);
    let backing = Fake::rebuilding();
    let m = files(c, &inp, &backing, PublicFile::SpDescriptor, true);
    assert!(m.files.is_empty() && m.pictures.is_empty());
    let d = files(c, &inp, &backing, PublicFile::Descriptor, true);
    assert_eq!(d.files[0].0, "joint-savings-descriptor.txt");
    assert!(String::from_utf8_lossy(&d.files[0].1).contains('#'));
}

/// Invariant: In Practice the sp() descriptor, which carries a silent payments wallet's scan key, is refused with the practice words, and the wallet's public descriptor is not; on the device neither is.
/// Regression: The Public files sheet's press on it had no refusal, so a secret could be taken away from a demo.
/// Owner: app
#[test]
fn practice_refuses_the_sp_descriptor() {
    let refused = |view: &TestView, what| {
        let cx = view.ctx();
        let (state, _) = PublicFiles::start(&mut Carried::empty(), &cx);
        PublicFiles::refuses(&state, &Msg::Press(Press::Make(what)), &cx.view)
    };
    let demo = TestView::demo();
    let why = refused(&demo, PublicFile::SpDescriptor).expect("refused");
    let said = demo.showing(|_, show| why.words(show));
    assert!(matches!(said, Line::Fixed(t) if t == EN.practice_refused));
    assert!(refused(&demo, PublicFile::Descriptor).is_none());
    assert!(refused(&TestView::device(), PublicFile::SpDescriptor).is_none());
}

/// Invariant: A file or a code's picture the Outbox would not take is said not to be there, the file by its name.
/// Regression: A put the Outbox refused had no words, so a press on PNG or on a key's row seemed to do nothing.
/// Owner: app
#[test]
fn a_put_the_outbox_refuses_is_said() {
    let view = TestView::device();
    let said = |name: &str| {
        let cx = view.ctx();
        let (mut state, _) = PublicFiles::start(&mut Carried::empty(), &cx);
        let fx = seen(PublicFiles::update(
            &mut state,
            Msg::Put(Text::of(name), false),
            &cx,
        ));
        match view.showing(|_, show| fx.notes[0].words(show)) {
            Line::Fixed(t) => t.to_owned(),
            Line::Filled(t) => t.to_string(),
        }
    };
    assert_eq!(said("xpub-6738736c.png"), EN.krux_not_saved);
    assert_eq!(
        said("xpub-6738736c.txt"),
        "xpub-6738736c.txt is not in the Outbox."
    );
}

/// Invariant: While a key of a wallet waits for its backup, the pictures of its codes the sheet makes say first to back up before receiving, the descriptor's and Specter DIY's; a backup's checklist's, which are kept once it is done, do not, and neither does the sheet's while no key waits.
/// Regression: The picture of a new wallet's descriptor, given out or kept, said nothing of the key not yet backed up (main 6b6f01d22).
/// Owner: app
#[test]
fn a_waiting_keys_wallet_says_so_on_its_pictures() {
    let first = |held: bool, omit: Option<usize>, what: PublicFile| {
        let kit = faraday_testkit::kits()
            .into_iter()
            .find(|k| k.id == "spending")
            .expect("the test wallet");
        let mut view = TestView::device()
            .with_key(faraday_testkit::test_seeds()[0])
            .with_loaded_wallet(kit);
        if held {
            view = view.with_held_key();
        }
        let cx = view.ctx();
        let w = &cx.view.session.wallets()[0];
        let inp = crate::inputs_of(w, omit, &cx);
        let made = pictures(&inp, &Fake::rebuilding(), what);
        made[0].lines[0] == EN.glance_back_up_before
    };
    for what in [PublicFile::DescriptorQr, PublicFile::SpecterDiyQr] {
        assert!(first(true, None, what));
        assert!(!first(true, Some(1), what));
        assert!(!first(false, None, what));
    }
}

/// Invariant: A key of a `wsh` multisig at BIP-87's account path has its own code and signed record from that path, as one at BIP-48's does, and the code is read back as that key.
/// Regression: A multisig wallet at BIP-87's path gave no ur:crypto-account code and no signed BIP 129 key record (main 7299afb3b).
/// Owner: app
#[test]
fn a_key_at_either_multisig_path_has_its_code_and_record() {
    use faraday_bip::keys::MultisigScriptType::NativeSegwit;
    let seeds = faraday_testkit::test_seeds();
    let mut keys = faraday_keys::Keys::on(Network::Testnet, true);
    for s in &seeds[..2] {
        assert!(
            keys.add_words(test_compute(), s.words, s.name, None)
                .is_ok()
        );
    }
    for (bip87, path) in [(false, "48h/1h/0h/2h"), (true, "87h/1h/0h")] {
        let key = |place: usize| {
            let a = keys
                .multisig_account(test_compute(), place, NativeSegwit, 0, bip87)
                .expect("the key")
                .expect("its account");
            let fp = faraday_keys::fp_text(a.fingerprint);
            (
                a.fingerprint.0,
                format!("[{}/{path}]{}", fp.as_str(), a.xpub),
            )
        };
        let (fp, own) = key(0);
        let mut kit = faraday_testkit::kits().remove(0);
        kit.descriptor = format!("wsh(sortedmulti(2,{own}/<0;1>/*,{}/<0;1>/*))", key(1).1);
        let view = TestView::device_on(Network::Testnet)
            .with_key(seeds[0])
            .with_loaded_wallet(kit);
        let cx = view.ctx();
        let w = &cx.view.session.wallets()[0];
        let code = crate::keys::key_code(w, fp, false, &cx).expect("its code");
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
        let record = crate::keys::key_code(w, fp, true, &cx).expect("its record");
        assert!(record.text.as_str().contains(&own));
    }
}
