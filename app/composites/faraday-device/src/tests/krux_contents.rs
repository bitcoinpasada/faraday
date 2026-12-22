//! Where the device sends what a Krux code held, by the page the code was opened for.

use faraday_app_test::{Seen, TestView, seen};
use faraday_kernel::{Carried, Ctx, Feature};
use faraday_keys_area::KruxFor;
use faraday_port::bytes::Bytes;
use faraday_scan::Kind;

use crate::{Device, Msg, Out};

const XPUB: &str = "[e3648d1b/48h/0h/0h/2h]xpub6ELk91LhbGpKrE3YA6CdXSHnxrLXFyTLhAvWFQUF9sTXPbRE2XhgsGW5xSZxR1mwBXZhTBHaxi5ufDAhxtfKqcto7oCj2K3q83jLEQziAAv";
const NSEC: &str = "nsec1vl029mgpspedva04g90vltkh6fvh240zqtv9k0t9af8935ke9laqsnlfe5";
const ELECTRUM: &str =
    "bitter grass shiver impose acquire brush forget axis eager alone wine silver";
const ARMOURED: &str =
    "-----BEGIN PGP PRIVATE KEY BLOCK-----\n\nlQ==\n=AAAA\n-----END PGP PRIVATE KEY BLOCK-----";

/// What the device does with `held`, out of a code opened for `to`, before any of it is passed on.
fn landed(to: Option<KruxFor>, held: &[u8], cx: &Ctx<'_>) -> Seen<Msg, Out> {
    let mut state = Device::start(&mut Carried::empty(), cx).0;
    let held = Bytes::new(held.to_vec());
    seen(Device::update(&mut state, Msg::KruxContents(to, held), cx))
}

/// Whether the one thing that happens is that the contents are named as not taken.
fn only_not_taken(fx: &Seen<Msg, Out>) -> bool {
    use faraday_krux::Handed::NotTaken;
    fx.outs.is_empty()
        && fx.changes.is_empty()
        && matches!(
            &fx.thens[..],
            [Msg::Keys(faraday_keys_area::Msg::KruxHanded(
                _,
                NotTaken(_)
            ))]
        )
}

/// Invariant: A public kind a Krux code held with a secret beside it (an account key over a Nostr key or an Electrum seed, a link over an armoured private key, a wallet export with a Nostr key in it, a payment request with one in its message) is named as not taken and goes nowhere else, whatever page the code was opened for.
/// Regression: The file classifier knows none of these secrets, so the text was filed as a public key or note, not marked as a secret, and as a key it outlived a lock; or it reached a wallet's key slot or Spend from a backup, which file what they are given.
/// Owner: app
#[test]
fn a_public_kind_with_a_secret_beside_it_is_not_taken() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let export = faraday_testkit::coldcard_export_on(faraday_bip::keys::Network::Mainnet, false);
    let export = export.replacen('{', &format!("{{\"note\":\"{NSEC}\","), 1);
    for (kind, held) in [
        (Kind::AccountKey, format!("{XPUB}\n{NSEC}\n")),
        (Kind::AccountKey, format!("{XPUB}\n{ELECTRUM}\n")),
        (Kind::Web, format!("https://example.com/me\n{ARMOURED}\n")),
        (Kind::Wallet, export),
        (
            Kind::PaymentRequest,
            format!("bitcoin:bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq?message={NSEC}"),
        ),
    ] {
        let read = faraday_scan::opened_kind(cx.compute, held.as_bytes());
        assert!(read == kind, "{read:?} is read as {kind:?}: {held}");
        for to in [
            None,
            Some(KruxFor::SeedSheet),
            Some(KruxFor::SeedCard),
            Some(KruxFor::Intake),
            Some(KruxFor::Slot(1)),
            Some(KruxFor::AddKey),
            Some(KruxFor::Wallet(faraday_kernel::WalletId::minted(0))),
        ] {
            assert!(only_not_taken(&landed(to, held.as_bytes(), &cx)), "{held}");
        }
    }
}

/// Invariant: Each public kind Files knows, with nothing secret in it, is filed when a Krux code held it: an account key, a GPG public key, a signed message, a split sheet, an invoice, a silent payments address, labels and a web address.
/// Regression: The look for a secret beside a public kind takes a signature, an armoured public key or a sheet's keys for a secret, and the file is refused.
/// Owner: app
#[test]
fn a_public_kind_with_nothing_beside_it_is_filed() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let (cert, _) = faraday_testkit::gpg_to_restore().expect("a GPG key");
    let signed = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu\nH9L5yLFjti0QTHhPyFrZCT1V/MMnBtXKmoiKDZ78NDBjERki6ZTQZdSMCtkgoNmp17By9ItJr8o7ChX0XxY91nk=\na note\n";
    let sheet = "Name: Split\nPolicy: 2 of 3\nFormat: P2WSH\nDerivation: m/48'/1'/0'/2'\n\n3442193E: xpub661MyMwAqRbcFtXgS5sYJABqqG9YLmC4Q1Rdap9gSE8NqtwybGhePY2gZ29ESFjqJoCu1Rupje8YtGqsefD265TMg7usUDFdp6W1EGMcet8\n";
    for held in [
        XPUB.as_bytes(),
        cert.as_ref(),
        signed.as_bytes(),
        sheet.as_bytes(),
        b"lnbc1pvjluezpp5qqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqqqsyqcyq5rqwzqfqypqdpl2pkx2ctnv5sxxmmwwd5kgetjypeh2ursdae8g6twvus8g6rfwvs8qun0dfjkxaq",
        b"sp1qqgste7k9hx0qftg6qmwlkqtwuy6cycyavzmzj85c6qdfhjdpdjtdgqjuexzk6murw56suy3e0rd2cgqvycxttddwsvgxe2usfpxumr70xc9pkqwv",
        br#"{"type":"addr","ref":"bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq","label":"rent"}"#,
        b"https://example.com/watch",
    ] {
        let fx = landed(Some(KruxFor::AddKey), held, &cx);
        let filed = fx.thens.iter().any(|m| {
            matches!(m, Msg::Files(faraday_files_area::Msg::KeepScanned(_, data)) if data.expose().trim_ascii() == held.trim_ascii())
        });
        assert!(filed, "{}", String::from_utf8_lossy(held));
    }
}

/// Invariant: A file sent in Faraday's envelope, out of a Krux code, is filed as it was sent, under its own name, an account key with a private key under it included.
/// Regression: The look for a secret beside a public kind stops the envelope, so a file sent on purpose does not arrive.
/// Owner: app
#[test]
fn a_file_in_an_envelope_is_filed_as_it_was_sent() {
    let view = TestView::device().with_selftest_passed();
    let cx = view.ctx();
    let wif = "KwDiBf89QgGbjEhKnhXJuH7LrciVrZi3qYjgd9M7rFU73sVHnoWn";
    let file = format!("{XPUB}\n{wif}\n");
    let sent = faraday_qr::envelope::pack("export.txt", file.as_bytes(), "file").expect("sent");
    let fx = landed(Some(KruxFor::AddKey), sent.as_ref(), &cx);
    assert!(fx.thens.iter().any(|m| {
        matches!(m, Msg::Files(faraday_files_area::Msg::KeepScanned(name, data))
            if name.as_str() == "export.txt" && data.expose() == file.as_bytes())
    }));
}
