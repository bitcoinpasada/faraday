//! Restore's sheets of a split backup, read and put together (`docs/WALLETS.md` §2, §3.2): what a
//! sheet with no `Format:` line is, a sheet whose key or path line holds more than one, and a
//! share that names one fingerprint twice. The keys are the extended public keys of the pieces'
//! own tests; nothing here is secret.

use faraday_bip::slip132::{Script, encode};
use faraday_codec::pieces::{Format, Pieces, Refusal, read};
use faraday_text::Text;

const KEY: &str = "xpub6EeqK2JLwngrHJEQ4X4iqrySZV9qU3TgwMgf6NStLZa37AfNiHTtTE9ji1F9YQDLArJMLy8sw3Q2samVj5VQQjaaUHr5z2Hz57NWHJCfh31";
const KEY_B: &str = "xpub6EFjRTDekDh2sARTm1vbBFeVFb8srMNspMpgypVTSRnzabCbm5ch3oqiw5K9ah7mo9gLub8yU6ciBnrbFwtrXRJY93CThvb9oqVCK47dBEx";
const KEY_C: &str = "xpub6EvbTisSw8RtWaatFV6xEgY1v1TymXwGfu4kn8PfYcdbPthFWK8McYnVQwxF5EfQQeu6bYpgQ9vG3wgSREeeQSkUzvcidGMjujQroTd1VrT";
const PATH: &str = "m/48'/0'/0'/2'";

/// A sheet of `Name: T`, `Policy: 2 of 3`, the `Format:` line given (none for `None`), and one
/// key line under `Derivation:` for each pair of a derivation and a `fingerprint: key` value.
fn sheet(format: Option<&str>, lines: &[(&str, &str)]) -> String {
    let mut s = String::from("Name: T\nPolicy: 2 of 3\n");
    if let Some(f) = format {
        s.push_str(&format!("Format: {f}\n"));
    }
    for (derivation, line) in lines {
        s.push_str(&format!("\nDerivation: {derivation}\n{line}\n"));
    }
    s
}

/// The `fingerprint: key` line of a key.
fn line(fp: &str, key: &str) -> String {
    format!("{fp}: {key}")
}

/// Invariant: A multisig sheet with no Format line is a P2SH wallet's, as Coldcard reads it: it rebuilds with a P2WSH sheet of the same keys refused as another wallet's, and a key whose SLIP-132 version names a SegWit multisig is refused against it.
/// Regression: A sheet without a Format line is taken as P2WSH, so the wallet rebuilt from it has another wallet's addresses, or a Zpub in it is joined to a P2SH wallet (main 953f62e77)
/// Owner: domain
#[test]
fn a_sheet_without_a_format_is_a_p2sh_wallets() {
    let (a, b, c) = (
        line("9a6a2580", KEY),
        line("5d388376", KEY_B),
        line("cf2e083d", KEY_C),
    );
    let first = sheet(None, &[(PATH, a.as_str()), (PATH, b.as_str())]);
    let mut held = Pieces::new();
    held.add(read(&first).expect("a sheet"))
        .expect("the first sheet");
    assert_eq!(held.format(), Some(Format::P2sh));

    // A sheet of the same wallet that states P2WSH is of another wallet; what is held stays.
    let stated = read(&sheet(Some("P2WSH"), &[(PATH, c.as_str())])).expect("a sheet");
    assert_eq!(held.add(stated), Err(Refusal::OtherWallet));
    assert_eq!(held.keys().len(), 2);

    // The last key with no Format line either: the wallet is whole, and P2SH.
    let last = sheet(None, &[(PATH, c.as_str())]);
    held.add(read(&last).expect("a sheet"))
        .expect("the last sheet");
    assert_eq!(held.format(), Some(Format::P2sh));
    assert!(held.whole().is_some());

    // A native SegWit multisig key (`Zpub`) in a sheet with no Format line.
    let zpub = encode(KEY, Script::NativeMultisig).expect("a Zpub");
    let named = line("9a6a2580", &zpub);
    let piece = read(&sheet(None, &[(PATH, named.as_str())])).expect("a sheet");
    assert_eq!(
        Pieces::new().add(piece),
        Err(Refusal::WrongScript(Text::of("9a6a2580")))
    );
    // The same key stated as P2WSH is the wallet's.
    let piece = read(&sheet(Some("P2WSH"), &[(PATH, named.as_str())])).expect("a sheet");
    assert_eq!(Pieces::new().add(piece), Ok(()));
}

/// Invariant: A sheet's key line holds one extended public key and its Derivation one path; a sheet whose line holds two of either is not read, so the wallet rebuilt from the sheets holds only the keys they name.
/// Regression: A key or Derivation value of two keys or two paths is taken whole and written into the rebuilt wallet (main 2bb9d3a1e)
/// Owner: domain
#[test]
fn a_sheet_with_two_keys_or_two_paths_on_one_line_is_not_read() {
    let one = line("9a6a2580", KEY);
    assert!(read(&sheet(Some("P2WSH"), &[(PATH, one.as_str())])).is_ok());
    let two_keys = [
        line("9a6a2580", &format!("{KEY} {KEY_B}")),
        line("9a6a2580", &format!("{KEY},{KEY_B}")),
    ];
    for l in &two_keys {
        let s = sheet(Some("P2WSH"), &[(PATH, l.as_str())]);
        assert_eq!(read(&s).err(), Some(Refusal::NotAPiece), "{s}");
    }
    let two_paths = [
        format!("{PATH} m/48'/0'/0'/1'"),
        format!("{PATH},m/48'/0'/0'/1'"),
    ];
    for d in &two_paths {
        let s = sheet(Some("P2WSH"), &[(d.as_str(), one.as_str())]);
        assert_eq!(read(&s).err(), Some(Refusal::NotAPiece), "{s}");
    }
}

/// Invariant: A share that names one fingerprint twice is refused as naming a key twice, whatever case its hex digits are written in, and the sheets in hand stay as they were.
/// Regression: Fingerprints in one share are compared as written, so a share listing a key in lower and upper case adds two keys for one fingerprint (main c36e2a142)
/// Owner: domain
#[test]
fn a_share_naming_one_fingerprint_twice_in_any_case_is_refused() {
    let c = line("cf2e083d", KEY_C);
    let mut held = Pieces::new();
    held.add(read(&sheet(Some("P2WSH"), &[(PATH, c.as_str())])).expect("a sheet"))
        .expect("a sheet in hand");
    let before = held.keys().len();
    for (first, second) in [
        (line("9a6a2580", KEY), line("9a6a2580", KEY_B)),
        (line("9a6a2580", KEY), line("9A6A2580", KEY_B)),
        (line("9A6A2580", KEY), line("9a6a2580", KEY)),
    ] {
        let s = sheet(
            Some("P2WSH"),
            &[(PATH, first.as_str()), (PATH, second.as_str())],
        );
        let piece = read(&s).expect("a sheet");
        assert_eq!(
            held.add(piece),
            Err(Refusal::KeyTwice(Text::of("9a6a2580"))),
            "{s}"
        );
        assert_eq!(held.keys().len(), before, "{s}");
    }
}
