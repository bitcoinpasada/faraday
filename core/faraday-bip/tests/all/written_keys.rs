//! What the domain writes with a key's origin in it, byte for byte: an
//! account's descriptor, a BIP 129 key record, the keys a Coldcard file
//! offers a cosigner and the wallets its files and a descriptor read as.
//! Each is the text written before fingerprints, origins and paths had
//! one owner; a writer keeps the hardened mark it wrote (`'` or `h`).

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::bsms;
use faraday_bip::coldcard::{self, Cosigner};
use faraday_bip::keys::{MasterKey, MultisigScriptType, Network, ScriptType};
use faraday_bip::multisig_config;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;

const ABANDON: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const MK4: &str =
    include_str!("../../../../tools/vectors/interop/bluewallet/coldcardmk4-generic.json");
const UNCHAINED: &str = include_str!("../../../../tools/vectors/interop/bluewallet/unchained.json");
const CCXP: &str =
    include_str!("../../../../tools/vectors/interop/sparrow/cc-multisig-keystore-1.json");
const CC_CONFIG: &str =
    include_str!("../../../../tools/vectors/interop/sparrow/cc-multisig-export-1.txt");

/// Each output against the text written before, every difference listed.
fn same_as_before(outputs: &[(&str, String)], before: &[(&str, &str)]) {
    let changed: Vec<String> = outputs
        .iter()
        .filter(|(name, got)| before.iter().find(|(n, _)| n == name).map(|(_, b)| *b) != Some(got))
        .map(|(name, got)| format!("(\"{name}\", {got:?}),"))
        .collect();
    assert!(
        changed.is_empty(),
        "written otherwise:\n{}",
        changed.join("\n")
    );
}

/// Invariant: A key's origin in an account's descriptor, a BIP 129 key record, a Coldcard cosigner key and the wallets read from Coldcard files and a descriptor is written as before, each hardened step with the mark that writer wrote.
/// Regression: The one origin writer writes `h` where a writer wrote `'` (or the file's own mark), so an exported key or wallet another device compares changes.
/// Owner: domain
#[test]
fn every_written_key_origin_reads_as_it_did() {
    let c = Compute::unchecked();
    let mnemonic = Mnemonic::parse(&c, Language::English, ABANDON).unwrap();
    let master = MasterKey::from_seed(&c, &mnemonic.to_seed(&c, b"").unwrap(), Network::Mainnet);
    let single = master
        .account_xpub(&c, ScriptType::NativeSegwit, 0)
        .unwrap();
    let multi = master
        .multisig_account_xpub(&c, MultisigScriptType::NativeSegwit, 0)
        .unwrap();
    let record = bsms::signer_record(
        master.secp(),
        &multi,
        master.derive(&c, multi.path()).secret_key(),
        bsms::NO_ENCRYPTION,
        "Faraday key",
    )
    .unwrap();
    let typed = format!(
        "wpkh([73C5DA0A/84'/0'/0']{}/<0;1>/*)",
        single.xpub_string().as_str()
    );
    let outputs = [
        ("account", String::from(&*single.descriptor())),
        ("bsms record", String::from(&*record.to_text())),
        (
            "coldcard cosigner p2wsh",
            coldcard::cosigner_key(CCXP, Cosigner::Multisig(MultisigScriptType::NativeSegwit))
                .unwrap(),
        ),
        (
            "coldcard cosigner h",
            coldcard::cosigner_key(
                UNCHAINED,
                Cosigner::Multisig(MultisigScriptType::NativeSegwit),
            )
            .unwrap(),
        ),
        (
            "coldcard cosigners",
            coldcard::cosigner_keys(MK4).join("\n"),
        ),
        (
            "coldcard cosigners ccxp",
            coldcard::cosigner_keys(CCXP).join("\n"),
        ),
        (
            "coldcard wallet",
            String::from(
                &*coldcard::read(&c, MK4)
                    .unwrap()
                    .0
                    .to_descriptor_checksummed(),
            ),
        ),
        (
            "multisig config",
            String::from(
                &*multisig_config::parse(&c, CC_CONFIG)
                    .unwrap()
                    .to_descriptor_checksummed(),
            ),
        ),
        (
            "descriptor typed",
            String::from(
                &*WalletPolicy::from_descriptor(&c, &typed)
                    .unwrap()
                    .to_descriptor_checksummed(),
            ),
        ),
    ];
    same_as_before(&outputs, BEFORE);
}

const BEFORE: &[(&str, &str)] = &[
    (
        "account",
        "wpkh([73c5da0a/84h/0h/0h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*)#qf45pmyh",
    ),
    (
        "bsms record",
        "BSMS 1.0\n00\n[73c5da0a/48h/0h/0h/2h]xpub6DkFAXWQ2dHxq2vatrt9qyA3bXYU4ToWQwCHbf5XB2mSTexcHZCeKS1VZYcPoBd5X8yVcbXFHJR9R8UCVpt82VX1VhR28mCyxUFL4r6KFrf\nFaraday key\nH0TnvNWpxT1LOXjiesOE06cSp1+OgtApKSD0y4d/z8UsbOzBenYH3pdawGPpbYiFciUbbVOrRGwD8lxpQ2wOJfw=",
    ),
    (
        "coldcard cosigner p2wsh",
        "[0f056943/48'/1'/0'/2']tpubDF2rnouQaaYrXF4noGTv6rQYmx87cQ4GrUdhpvXkhtChwQPbdGTi8GA88NUaSrwZBwNsTkC9bFkkC8vDyGBVVAQTZ2AS6gs68RQXtXcCvkP",
    ),
    (
        "coldcard cosigner h",
        "[b68af6e4/48h/0h/0h/2h]xpub6ENXu6jP3XgXCMgRq1Pb1bNXKjRZ7JnM8R17W8dH6GSmM4VokYExQX8mtSwnjqyxJ8qNdrT1Us8jNwz8Y9mvBkmLhzTzwKKYEtZFMszFScb",
    ),
    (
        "coldcard cosigners",
        "[086ee178/48h/0h/0h/2h]xpub6FAiR9GaPmCUfYtaQCR8Q8GH3bz5h9AQX8wu7up4MUdRdpY63R1KM9jJM6AqFiRpHn5dN15ewLxomv2UZ34aXsSB4b2SpgasgwPYBTwSJW9\n[086ee178/48h/0h/0h/1h]xpub6FAiR9GaPmCUdaQsWZuFEAMHiQnucQWs3681hXX3HnFDRXaksPSpFXD7Fw1216kng1uRCU8J5ULsfyoepFcu6foFEfFHQC8cFJUMLvy8gLd\n[086ee178/45h]xpub67x6MAer9yqzxozdhCAd1LNV2m8c34Vahi8AfNjRu8tndg3BvTb2FpotopkC1w98q29nUnGZ1eq6vWCjGMjx5m62Jk1L2koGDjnR69C1HcK\n[086ee178/84h/0h/0h]xpub6CqWTnie1ut9ZDD9xDeCn1VXk83VdAPSm8ZPfPNbb8w5z1e7jyy8zuX721uKj8u4GNxXqAevgEZjciUansnyz6ZhnSKyQWZwx2dpAxuCuDe\n[086ee178/49h/0h/0h]xpub6CryNpp881kryGrBGvt2PB7gxCueY5bejof1qFcW1jMXPmcUByWeuhR2PAAhdTZe5viheDXkbvLY1jewwr7e1BMdBH1GiPnJU5A6JGHyV95\n[086ee178/44h/0h/0h]xpub6DNdnDgd2ULEUeRfpQhqJ8S9aqxZCWi9e4YijwPX1DsVfzPRPn2fk9jy72pn7rS2SAMWgfQK1JU3WsusseeConHH2LVjPEZkhxRBhFTdX69",
    ),
    (
        "coldcard cosigners ccxp",
        "[0f056943/48h/1h/0h/2h]tpubDF2rnouQaaYrXF4noGTv6rQYmx87cQ4GrUdhpvXkhtChwQPbdGTi8GA88NUaSrwZBwNsTkC9bFkkC8vDyGBVVAQTZ2AS6gs68RQXtXcCvkP\n[0f056943/48h/1h/0h/1h]tpubDF2rnouQaaYrUEy2JM1YD3RFzew4onawGM4X2Re67gguTf5CbHonBRiFGe3Xjz7DK88dxBFGf2i7K1hef3PM4cFKyUjcbJXddaY9F5tJBoP\n[0f056943/45h]tpubD8NXmKsmWp3a3DXhbihAYbYLGaRNVdTnr6JoSxxfXYQcmwVtW2hv8QoDwng6JtEonmJoL3cNEwfd2cLXMpGezwZ2vL2dQ7259bueNKj9C8n",
    ),
    (
        "coldcard wallet",
        "wpkh([086ee178/84h/0h/0h]xpub6CqWTnie1ut9ZDD9xDeCn1VXk83VdAPSm8ZPfPNbb8w5z1e7jyy8zuX721uKj8u4GNxXqAevgEZjciUansnyz6ZhnSKyQWZwx2dpAxuCuDe/<0;1>/*)#mthwej8w",
    ),
    (
        "multisig config",
        "wsh(sortedmulti(2,[0f056943/48h/0h/0h/2h]xpub6EfEGa5isJbQFSswM5Uptw5BSq2Td1ZDJr3QUNUcMySpC7itZ3ccypVHtLPnvMzKQ2qxrAgH49vhVxRcaQLFbixAVRR8RACrYTp88Uv9h8Z/<0;1>/*,[6ba6cfd0/48h/0h/0h/2h]xpub6FFEQVG6QR28giDuML74Y7EMPwqEiKftNjScLzg5WKM41bf6LMP2XspjBgNp28tvkNUZdokmTY4TcRbuGZBSMvNoUECrKW1y3TBPeQJVmAg/<0;1>/*,[747b698e/48h/0h/0h/2h]xpub6Eb6Z1xtmWRiWKgRpHf6dHiEagGd6FLiBXrnma1nFK4PGRYqSVqVyJaxna5Mb8etSP4ATKVAvKnXG1a9HZauoAawuSDJT5RgH2HqEVHZVHY/<0;1>/*,[7bb026be/48h/0h/0h/2h]xpub6FMGmJccz6dqLo9TMmXYPpZ7HUDm71RHHSTXqTUgkyP9TZmF2uexoB7qttEBtHaotopPwfAVfKfwmdEjCGabVpND1m7ix2AW2LxPuNfLZhi/<0;1>/*))#c82r9ncn",
    ),
    (
        "descriptor typed",
        "wpkh([73C5DA0A/84h/0h/0h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*)#pvfv37jc",
    ),
];
