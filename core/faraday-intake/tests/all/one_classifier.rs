//! The readings features used to make for themselves, made once here: a codex32 string's
//! header, a CompactSeedQR and whether its bytes are text, a secret in text that should hold
//! public keys alone, the network of a key expression, and text as an address.

use faraday_bip::keys::Network;
use faraday_intake::address::{self, Refusal};
use faraday_intake::{Compact, codex32, compact_seedqr, holds_secret, is_compact_text};

use crate::common::compute;

/// BIP 93's second vector: share `a` of the 2-of-n set `name`.
const SHARE: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
/// BIP 93's third vector: the secret of the 3-of-n set `cash`.
const SECRET: &str = "ms13cashsllhdmn9m42vcsamx24zrxgs3qqjzqud4m0d6nln";
/// An extended private key (a master key of the test vectors).
const XPRV: &str = "xprv9s21ZrQH143K25QhxbucbDDuQ4naNntJRi4KUfWT7xo4EKsHt2QJDu7KXp1A3u7Bi1j8ph3EGsZ9Xvz9dGuVrtHHs7pXeTzjuxBrCmmhgC6";
/// A WIF private key (the uncompressed one of the Bitcoin wiki).
const WIF: &str = "5HueCGU8rMjxEXxiPuD5BDku4MkFqeZyd4dZ1jvhTVqvbTLvyTJ";
const WORDS: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const ADDR: &str = "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu";
const TPUB: &str = "tpubDFH9dgzveyD8zTbPUFuLrGmCydNvxehyNdUXKJAQN8x4aZ4j6UZqGfnqFrD4NqyaTVGKbvEW54tsvPTK2UoSbCC1PJY8iCNiwTL3RWZEheQ";
const ORIGIN_XPUB: &str = "[ca9a2b19/48h/0h/0h/2h]xpub6EhbRDNhmMX863W8RujJyAMw1vtM4MHXnsk14paK1ZBEH75k44gWqfaraXCrzg6w9pzC2yLc28vAdUfpB9ShuEB1HA9xMs6BjmRi4PKbt1K";

/// Invariant: A codex32 string's header is read whole through its checksum: threshold, identifier, index as its value and whether it is the secret; a string with one character changed has no header at all, its index character included.
/// Regression: The backup read a string's share index and whether it was the secret from its ninth character, so a string whose checksum fails still had an index.
/// Owner: domain
#[test]
fn a_codex32_header_is_read_only_from_a_whole_string() {
    let h = codex32::header(SHARE).expect("BIP 93's share reads");
    assert_eq!((h.threshold, &h.identifier, h.secret), (2, b"name", false));
    assert_eq!(Some(h.index), codex32::index_of(SHARE));
    assert_eq!(h.index, 29, "`a` is 29 in the bech32 alphabet");
    assert!(codex32::is_secret(SECRET));
    assert!(!codex32::is_secret(SHARE));
    let mut bent = SHARE.to_string();
    bent.replace_range(20..21, "q");
    assert_eq!(codex32::header(&bent), None);
    assert_eq!(codex32::index_of(&bent), None);
    assert!(codex32::read("ms1").is_none());
}

/// Invariant: 16 or 32 bytes no text kind takes are a CompactSeedQR, told apart as text or as bytes that are no UTF-8; a standard SeedQR's digits, a base64 PSBT's head and a codex32 string are not one.
/// Regression: The boot import, the stick visit and the scanner each wrote "a CompactSeedQR that is also text" in their own words, which could drift apart.
/// Owner: domain
#[test]
fn a_compact_seedqr_is_told_apart_as_text_or_bytes() {
    let bytes = [0xffu8; 16];
    assert_eq!(compact_seedqr(&bytes), Some(Compact::Bytes));
    assert!(!is_compact_text(&bytes));
    let text = b"Qm3vT8pLx2RwN6zA";
    assert_eq!(compact_seedqr(text), Some(Compact::Text));
    assert!(is_compact_text(text));
    let wide = [0x80u8; 32];
    assert_eq!(compact_seedqr(&wide), Some(Compact::Bytes));
    assert_eq!(
        compact_seedqr(b"101209810791018202801228107708041164059800370419"),
        None
    );
    assert_eq!(compact_seedqr(b"cHNidP8BAHECAAAA"), None);
    assert_eq!(compact_seedqr(&[0xffu8; 17]), None);
}

/// Invariant: Text meant to hold public keys holds a secret when it is a seed's words, holds a whole extended private key, a private key's head on a piece cut short, a WIF key among other words, or a silent payments spend key; a wallet's public keys alone hold none.
/// Regression: The setup check and the compare check read "holds a secret" each its own way: one did not take a whole SLIP-132 private key, the other's own heuristics sat beside the intake's.
/// Owner: domain
#[test]
fn text_of_public_keys_holds_a_secret_by_one_reading() {
    let c = compute();
    let c = &c;
    assert!(holds_secret(c, WORDS));
    assert!(holds_secret(c, XPRV));
    assert!(holds_secret(
        c,
        &format!("wsh(sortedmulti(2,{XPRV}/0/*,{TPUB}/0/*))")
    ));
    // Cut short: no checksum, still a private key's head on a long piece.
    assert!(holds_secret(c, &format!("key: {}", &XPRV[..105])));
    assert!(holds_secret(c, &format!("cosigner {WIF} here")));
    assert!(holds_secret(c, "sp(spspend1qexample)"));
    assert!(!holds_secret(c, ORIGIN_XPUB));
    assert!(!holds_secret(
        c,
        &format!("wsh(sortedmulti(2,{ORIGIN_XPUB}/0/*,{TPUB}/0/*))")
    ));
}

/// Invariant: A key expression's network is its version's, a test key taking a test session's network and testnet on mainnet; text that is no key expression has none.
/// Regression: The wallet maker read a cosigner's network from its version bytes itself, beside the intake's reading.
/// Owner: domain
#[test]
fn a_key_expressions_network_is_read_once() {
    use faraday_intake::wallet::key_network;
    assert_eq!(
        key_network(ORIGIN_XPUB, Network::Testnet),
        Some(Network::Mainnet)
    );
    assert_eq!(key_network(TPUB, Network::Mainnet), Some(Network::Testnet));
    assert_eq!(key_network(TPUB, Network::Signet), Some(Network::Signet));
    assert_eq!(key_network("no key", Network::Mainnet), None);
}

/// Invariant: Text is an address on the network in use, alone or in a `bitcoin:` link; an address of another network names both; a checksum fault is told apart from text that is no address; a link that needs what the device does not read is refused; a search takes a link's address; a file's addresses are found each once.
/// Regression: The address reading lived in the Addresses feature, so no other place that takes an address read it the same way.
/// Owner: domain
#[test]
fn text_reads_as_an_address_in_one_place() {
    let main = Network::Mainnet;
    assert!(matches!(address::read(ADDR, main), Some(Ok(_))));
    assert!(matches!(
        address::read(&format!("bitcoin:{ADDR}?amount=1"), main),
        Some(Ok(_))
    ));
    assert_eq!(
        address::read(ADDR, Network::Testnet).and_then(Result::err),
        Some(Refusal::WrongNetwork {
            of: Network::Mainnet,
            here: Network::Testnet
        })
    );
    let bad = format!("{}x", &ADDR[..ADDR.len() - 1]);
    assert_eq!(
        address::read(&bad, main).and_then(Result::err),
        Some(Refusal::ChecksumFails)
    );
    assert_eq!(
        address::read(&format!("bitcoin:{ADDR}?req-pop=x"), main).and_then(Result::err),
        Some(Refusal::UriRequired)
    );
    assert!(address::read("hello", main).is_none());
    assert_eq!(address::searched(&format!("bitcoin:{ADDR}")), ADDR);
    assert_eq!(address::searched("hello"), "hello");
    let found = address::in_text(&format!("pay {ADDR}\nagain {ADDR}\n"));
    assert_eq!((found.addresses.len(), found.total), (1, 1));
}
