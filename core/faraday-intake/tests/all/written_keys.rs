//! The descriptors read from other wallets' files and the files Faraday
//! writes for them (Caravan, Electrum, Cobo, Wasabi), byte for byte: each
//! is the text written before fingerprints, origins and paths had one
//! owner, every hardened step with the mark that writer wrote.

use crate::common::{interop, parse};
use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_intake::wallet::read_wallet;
use faraday_intake::{caravan, electrum, single_key};

fn wallet(path: &str) -> WalletPolicy {
    let c = crate::common::compute();
    read_wallet(&c, &interop(path)).unwrap_or_else(|e| panic!("{path}: {}", &*e.text()))
}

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

/// Invariant: A descriptor read from a Caravan, Electrum, Cobo or Wasabi file, and the Caravan, Electrum and Wasabi files Faraday writes, are written as before, each hardened step with the mark that writer wrote.
/// Regression: The one origin writer writes `h` where a file's `'` was passed through or written, so a file another wallet reads changes.
/// Owner: domain
#[test]
fn every_file_and_descriptor_with_key_origins_is_written_as_it_was() {
    let caravan_text = parse(&interop("sparrow/caravan-multisig-export-1.json"));
    let electrum_one = parse(&interop("sparrow/electrum-singlesig-wallet.json"));
    let electrum_multi = parse(&interop("sparrow/electrum-multisig-wallet.json"));
    let cobo = single_key::read(&parse(&interop("sparrow/cobo-singlesig-keystore-1.json")))
        .unwrap()
        .unwrap();
    let wasabi = single_key::read(&parse(&interop("bluewallet/coldcardmk4-wasabi.json")))
        .unwrap()
        .unwrap();
    let outputs = [
        (
            "caravan descriptor",
            String::from(&*caravan::descriptor(&caravan_text).unwrap()),
        ),
        (
            "caravan file",
            String::from(
                &*caravan::file(
                    "Vault",
                    &wallet("sparrow/caravan-multisig-export-1.json"),
                    Network::Mainnet,
                )
                .unwrap(),
            ),
        ),
        (
            "electrum descriptor",
            electrum::descriptor(&electrum_one).unwrap(),
        ),
        (
            "electrum descriptor multisig",
            electrum::descriptor(&electrum_multi).unwrap(),
        ),
        (
            "electrum file",
            electrum::file(&wallet("sparrow/electrum-multisig-wallet.json")).unwrap(),
        ),
        ("cobo key", cobo.key.clone()),
        ("cobo descriptor", cobo.descriptor().unwrap()),
        ("wasabi key", wasabi.key.clone()),
        (
            "wasabi file",
            single_key::wasabi_file(&wallet("bluewallet/coldcardmk4-generic.json")).unwrap(),
        ),
        (
            "coldcard config wallet",
            String::from(&*wallet("sparrow/cc-multisig-export-1.txt").to_descriptor_checksummed()),
        ),
    ];
    same_as_before(&outputs, BEFORE);
}

const BEFORE: &[(&str, &str)] = &[
    (
        "caravan descriptor",
        "wsh(sortedmulti(2,[8188029f/48'/0'/0'/2']xpub6EMVvcTUbaABdaPLaVWE72CjcN72URa5pKK1knrKLz1hKaDwUkgddc3832a8MHEpLyuow7MfjMRomt2iMtwPH4pWrFLft4JsquHjeZfKsYp/<0;1>/*,[a15e8133/48'/0'/0'/2']xpub6EbTHAgvzZtVppjLPXia2prt6T2w7DD2VQ8gysgV6ECzmKkA6zt4WR3hX4bgciTDrnaneZoJbA19tYKBMrWuA89SbgYAdbMNWmtzrgLhqco/<0;1>/*,[d31cf7f9/48'/0'/0'/2']xpub6Ea6qWGr6BWpCSyLo8ggypvXg1MwadiAGZxAHvrBUwvT2ki6pNVG61bg3YEdxkj7FRJ1cLFK7Vvqd9rcDvwCLX7VfEMfJJfdbA1NGsFazvz/<0;1>/*))",
    ),
    (
        "caravan file",
        "{\n  \"name\": \"Vault\",\n  \"addressType\": \"P2WSH\",\n  \"network\": \"mainnet\",\n  \"client\": {\n    \"type\": \"public\"\n  },\n  \"quorum\": {\n    \"requiredSigners\": 2,\n    \"totalSigners\": 3\n  },\n  \"extendedPublicKeys\": [\n    {\n      \"name\": \"8188029f\",\n      \"bip32Path\": \"m/48'/0'/0'/2'\",\n      \"xpub\": \"xpub6EMVvcTUbaABdaPLaVWE72CjcN72URa5pKK1knrKLz1hKaDwUkgddc3832a8MHEpLyuow7MfjMRomt2iMtwPH4pWrFLft4JsquHjeZfKsYp\",\n      \"xfp\": \"8188029f\"\n    },\n    {\n      \"name\": \"a15e8133\",\n      \"bip32Path\": \"m/48'/0'/0'/2'\",\n      \"xpub\": \"xpub6EbTHAgvzZtVppjLPXia2prt6T2w7DD2VQ8gysgV6ECzmKkA6zt4WR3hX4bgciTDrnaneZoJbA19tYKBMrWuA89SbgYAdbMNWmtzrgLhqco\",\n      \"xfp\": \"a15e8133\"\n    },\n    {\n      \"name\": \"d31cf7f9\",\n      \"bip32Path\": \"m/48'/0'/0'/2'\",\n      \"xpub\": \"xpub6Ea6qWGr6BWpCSyLo8ggypvXg1MwadiAGZxAHvrBUwvT2ki6pNVG61bg3YEdxkj7FRJ1cLFK7Vvqd9rcDvwCLX7VfEMfJJfdbA1NGsFazvz\",\n      \"xfp\": \"d31cf7f9\"\n    }\n  ],\n  \"startingAddressIndex\": 0\n}\n",
    ),
    (
        "electrum descriptor",
        "sh(wpkh([ab543c67/49h/0h/0h]xpub6FFEQVG6QR28chQzgSJ7Gjx5j5BGLkCMgZ9bc41YJCXfwYiCKUQdcwm4Fe1stvzRjosz5udMedYZFRL56AeZXCsiVmnVUysio4jkAKTukmN/<0;1>/*))",
    ),
    (
        "electrum descriptor multisig",
        "sh(wsh(sortedmulti(2,[0f056943/48h/1h/0h/1h]tpubDF2rnouQaaYrUEy2JM1YD3RFzew4onawGM4X2Re67gguTf5CbHonBRiFGe3Xjz7DK88dxBFGf2i7K1hef3PM4cFKyUjcbJXddaY9F5tJBoP/<0;1>/*,[6ba6cfd0/48h/1h/0h/1h]tpubDFcrvj5n7gyatVbr8dHCUfHT4CGvL8hREBjtxc4ge7HZgqNuPhFimPRtVg6fRRwfXiQthV9EBjNbwbpgV2VoQeL1ZNXoAWXxP2L9vMtRjax/<0;1>/*,[747b698e/48h/1h/0h/1h]tpubDExj5FnaUnPAjjgzELoSiNRkuXJG8Cm1pbdiA4Hc5vkAZHphibeVcUp6mqH5LuNVKbtLVZxVSzyja5X26Cfmx6pzRH6gXBUJAH7MiqwNyuM/<0;1>/*,[7bb026be/48h/1h/0h/1h]tpubDFiuHYSJhNbHaGtB5skiuDLg12tRboh2uVZ6KGXxr8WVr28pLcS7F3gv8SsHFa2tm1jtx3VAuw56YfgRkdo6DXyfp51oygTKY3nJFT5jBMt/<0;1>/*)))",
    ),
    (
        "electrum file",
        "{\n    \"x1/\": {\n        \"type\": \"bip32\",\n        \"xpub\": \"Upub5T4XUooQzDXL58NCHk8ZCw9BsRSLCtnyHeZEExAq1XdnBFXiXVrHFuvvmh3TnCR7XmKHxkwqdACv68z7QKT1vwru9L1SZSsw8B2fuBvtSa6\",\n        \"xprv\": null,\n        \"derivation\": \"m/48'/1'/0'/1'\",\n        \"root_fingerprint\": \"0f056943\",\n        \"label\": \"\"\n    },\n    \"x2/\": {\n        \"type\": \"bip32\",\n        \"xpub\": \"Upub5TeXciynXKx4VP1282QDUZ1NvxnBjEuTFVEcB8bRXxESQRqRKuJDqseZzj6bTeFZkMbYi4qo9rsQij79EJZUGywajDod8etFscpgaTSShLd\",\n        \"xprv\": null,\n        \"derivation\": \"m/48'/1'/0'/1'\",\n        \"root_fingerprint\": \"6ba6cfd0\",\n        \"label\": \"\"\n    },\n    \"x3/\": {\n        \"type\": \"bip32\",\n        \"xpub\": \"Upub5SzPmFgatRMeLd6ADjvTiG9gnHoXXJy3qu8RNapLymh3GtHDeogzgy2nGtH1P7gPYF4zW9f4R8UYMCoUqUjSpSSZb8NWVKpbesbtP21e6Z4\",\n        \"xprv\": null,\n        \"derivation\": \"m/48'/1'/0'/1'\",\n        \"root_fingerprint\": \"747b698e\",\n        \"label\": \"\"\n    },\n    \"x4/\": {\n        \"type\": \"bip32\",\n        \"xpub\": \"Upub5TkZyYLK71ZmBAHM5Gsju74bsoPgzuu4vo3oXo4hjyTNZcbLGpUcKXubdVsDHnLnyevYxdBjt4ZuKnxtVurm5sbEyvHdwpod2eGpubnG9yQ\",\n        \"xprv\": null,\n        \"derivation\": \"m/48'/1'/0'/1'\",\n        \"root_fingerprint\": \"7bb026be\",\n        \"label\": \"\"\n    },\n    \"seed_version\": 17,\n    \"use_encryption\": false,\n    \"wallet_type\": \"2of4\"\n}\n",
    ),
    (
        "cobo key",
        "[73c5da0a/84h/0h/0h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V",
    ),
    (
        "cobo descriptor",
        "wpkh([73c5da0a/84h/0h/0h]xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/<0;1>/*)",
    ),
    (
        "wasabi key",
        "[086ee178/84h/0h/0h]xpub6CqWTnie1ut9ZDD9xDeCn1VXk83VdAPSm8ZPfPNbb8w5z1e7jyy8zuX721uKj8u4GNxXqAevgEZjciUansnyz6ZhnSKyQWZwx2dpAxuCuDe",
    ),
    (
        "wasabi file",
        "{\"ColdCardFirmwareVersion\": \"5.2.2\", \"MasterFingerprint\": \"086EE178\", \"ExtPubKey\": \"xpub6CqWTnie1ut9ZDD9xDeCn1VXk83VdAPSm8ZPfPNbb8w5z1e7jyy8zuX721uKj8u4GNxXqAevgEZjciUansnyz6ZhnSKyQWZwx2dpAxuCuDe\"}\n",
    ),
    (
        "coldcard config wallet",
        "wsh(sortedmulti(2,[0f056943/48h/0h/0h/2h]xpub6EfEGa5isJbQFSswM5Uptw5BSq2Td1ZDJr3QUNUcMySpC7itZ3ccypVHtLPnvMzKQ2qxrAgH49vhVxRcaQLFbixAVRR8RACrYTp88Uv9h8Z/<0;1>/*,[6ba6cfd0/48h/0h/0h/2h]xpub6FFEQVG6QR28giDuML74Y7EMPwqEiKftNjScLzg5WKM41bf6LMP2XspjBgNp28tvkNUZdokmTY4TcRbuGZBSMvNoUECrKW1y3TBPeQJVmAg/<0;1>/*,[747b698e/48h/0h/0h/2h]xpub6Eb6Z1xtmWRiWKgRpHf6dHiEagGd6FLiBXrnma1nFK4PGRYqSVqVyJaxna5Mb8etSP4ATKVAvKnXG1a9HZauoAawuSDJT5RgH2HqEVHZVHY/<0;1>/*,[7bb026be/48h/0h/0h/2h]xpub6FMGmJccz6dqLo9TMmXYPpZ7HUDm71RHHSTXqTUgkyP9TZmF2uexoB7qttEBtHaotopPwfAVfKfwmdEjCGabVpND1m7ix2AW2LxPuNfLZhi/<0;1>/*))#c82r9ncn",
    ),
];
