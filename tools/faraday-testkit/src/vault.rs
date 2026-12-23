//! The test vault: one passphrase at the test cost, holding test key 1, an entry, a note and
//! every test wallet.

#![expect(
    clippy::disallowed_methods,
    reason = "the test kit makes dummy seeds and vault files directly and stays out of every shipped binary (docs/KEYS.md)"
)]

use faraday_bip::bip39::{Language, Mnemonic};
use faraday_bip::keys::Network;
use faraday_keys::Keys;
use faraday_keys::vault::{IntoRecord, OpenVaults, VaultId, gpg_field};
use faraday_text::{Text, text};
use faraday_vault::Record;
use faraday_vault::kdbx;
use faraday_vault::records::{self, field, kind};

use crate::psbts::musig_policy;
use crate::{VAULT_PASSPHRASE, compute, kits, test_seeds};

/// A vault file labelled `label` under `passphrase` holding `records`, at the test cost (8 MiB,
/// one pass, one lane). `id` makes its identifier and the randomness of its seals.
fn kdbx_vault(
    label: &str,
    passphrase: &str,
    id: u8,
    records: Vec<impl IntoRecord>,
) -> Result<Vec<u8>, Text> {
    let some = !records.is_empty();
    let fill = |store: &mut OpenVaults, vid: VaultId| {
        records.into_iter().all(|r| store.insert(vid, r).is_some())
    };
    filled_vault(label, passphrase, id, some.then_some(fill))
}

/// [`kdbx_vault`] with whatever `fill` puts in the open vault, which answers whether all of it went
/// in; empty for `None`.
pub(crate) fn filled_vault(
    label: &str,
    passphrase: &str,
    id: u8,
    fill: Option<impl FnOnce(&mut OpenVaults, VaultId) -> bool>,
) -> Result<Vec<u8>, Text> {
    let c = compute();
    let cost = faraday_vault::Cost {
        memory_kib: *faraday_vault::kdbx::MEMORY_KIB.start(),
        passes: 1,
        lanes: 1,
    };
    let file = faraday_vault::file::create(
        &c,
        [id; 16],
        label,
        cost,
        passphrase,
        &[id; faraday_vault::kdbx::RANDOM_LEN],
        None,
    )
    .map_err(|e| text!("{e:?}"))?;
    let Some(fill) = fill else {
        return Ok(file);
    };
    let mut store = OpenVaults::default();
    let (vid, _) = store
        .unlock(&c, file, passphrase)
        .map_err(|e| text!("{e:?}"))?;
    if !fill(&mut store, vid) {
        return Err(Text::of("not kept"));
    }
    let n = store.uuid_bytes(vid).ok_or_else(|| Text::of("not held"))?;
    let uuids: Vec<u8> = (0..n).map(|i| id.wrapping_add((i / 16) as u8)).collect();
    store
        .seal_job(vid, &[id; faraday_vault::kdbx::RANDOM_LEN], &uuids, None)
        .ok_or_else(|| Text::of("no job"))?
        .run(&c)
        .into_file()
        .map_err(|e| text!("{e:?}"))
}

/// A vault file under `passphrase` whose `faraday.format` is 2, newer than this build writes: one
/// this build opens read only. At the test cost.
pub(crate) fn newer_format_vault(passphrase: &str) -> Result<Vec<u8>, Text> {
    let mut doc = kdbx::xml::Document::new([0x5a; 16], "Newer");
    doc.custom_mut()
        .set("faraday.format", "2")
        .map_err(|e| text!("{e:?}"))?;
    sealed_document(&doc, passphrase)
}

/// A vault file under `passphrase` holding one wallet, titled `title`, whose `policy` is the text
/// given: for a policy this build refuses, one it opens with that item not read. At the test cost.
pub(crate) fn wallet_text_vault(
    passphrase: &str,
    title: &str,
    policy: &str,
) -> Result<Vec<u8>, Text> {
    let mut doc = kdbx::xml::Document::new([0x5a; 16], "Unread");
    doc.custom_mut()
        .set("faraday.format", "1")
        .map_err(|e| text!("{e:?}"))?;
    let mut entry = kdbx::xml::Entry::new([0x5b; 16]);
    entry
        .set_field("Title", title, false)
        .map_err(|e| text!("{e:?}"))?;
    entry
        .set_field("policy", policy, false)
        .map_err(|e| text!("{e:?}"))?;
    entry
        .custom_mut()
        .set("faraday.kind", "wallet")
        .map_err(|e| text!("{e:?}"))?;
    doc.root_mut()
        .push_entry(entry)
        .map_err(|e| text!("{e:?}"))?;
    sealed_document(&doc, passphrase)
}

/// The vault in `file`, sealed by Faraday's own seal at its own cost, written again at the test cost,
/// for tests that unlock many.
pub(crate) fn at_test_cost(file: &[u8]) -> Result<Vec<u8>, Text> {
    let opened = faraday_vault::file::open(&compute(), file, VAULT_PASSPHRASE)
        .map_err(|e| text!("{e:?}"))?;
    sealed_document(opened.document(), VAULT_PASSPHRASE)
}

/// `doc` sealed under `passphrase` as a vault file, at the test cost.
fn sealed_document(doc: &kdbx::xml::Document, passphrase: &str) -> Result<Vec<u8>, Text> {
    let random = [9u8; kdbx::RANDOM_LEN];
    let xml = doc.write(kdbx::inner_key_of(&random));
    let contents = kdbx::Contents {
        document: &xml,
        binaries: kdbx::Binaries::all(&[]),
        public_custom_data: None,
    };
    let cost = faraday_vault::Cost {
        memory_kib: *kdbx::MEMORY_KIB.start(),
        passes: 1,
        lanes: 1,
    };
    kdbx::seal(
        &compute(),
        passphrase,
        cost,
        &random,
        &contents,
        2 * faraday_vault::file::STEP,
    )
    .map_err(|e| text!("{e:?}"))
}

/// An open vault under the test passphrase holding `records`, as the vault owner holds one.
pub fn open_vault_of(records: Vec<Record>) -> Result<(OpenVaults, VaultId), Text> {
    let c = compute();
    let cost = faraday_vault::Cost {
        memory_kib: *faraday_vault::kdbx::MEMORY_KIB.start(),
        passes: 1,
        lanes: 1,
    };
    let file = faraday_vault::file::create(
        &c,
        [0x7c; 16],
        "Test vault",
        cost,
        VAULT_PASSPHRASE,
        &[0x7c; faraday_vault::kdbx::RANDOM_LEN],
        None,
    )
    .map_err(|e| text!("{e:?}"))?;
    let mut store = OpenVaults::default();
    let (id, _) = store
        .unlock(&c, file, VAULT_PASSPHRASE)
        .map_err(|e| text!("{e:?}"))?;
    for r in records {
        store.insert(id, r).ok_or_else(|| Text::of("not kept"))?;
    }
    Ok((store, id))
}

/// A vault labelled "Shares vault" under the test passphrase holding one codex32 share record:
/// share A of BIP 93's second vector, the set `name`, kept for that vector's key, which no test
/// vault holds.
pub(crate) fn codex32_share_vault() -> Result<Vec<u8>, Text> {
    let records = vec![
        Record::new(kind::CODEX32_SHARE)
            .with(
                field::CODEX32_STRING,
                b"ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
            )
            .with(field::CODEX32_KEY, &[0xfa, 0xb6, 0x86, 0x8a]),
    ];
    kdbx_vault("Shares vault", VAULT_PASSPHRASE, 0x7a, records)
}

/// A vault under the test passphrase holding test key 1, the Savings wallet (2-of-3, the other
/// two keys a cosigner's) and a backup plan kept for it that holds no answers or notes yet, so the
/// chart's notes are kept in it.
pub(crate) fn savings_vault() -> Result<Vec<u8>, Text> {
    plan_vault("savings", "Savings vault", None)
}

/// A vault under the test passphrase holding one owner's Secure Boot keys and nothing else.
pub(crate) fn secure_boot_vault() -> Result<Vec<u8>, Text> {
    let made = faraday_keys::secure_boot::create(
        &[0x5b; 32],
        &[0x5c; 32],
        "Test owner",
        faraday_sb::Policy::Windows,
        1_760_000_000,
    )
    .map_err(|e| text!("{e:?}"))?;
    kdbx_vault("Secure Boot vault", VAULT_PASSPHRASE, 0x5b, vec![&made.key])
}

/// A vault under the test passphrase holding test key 1, the Inheritance wallet (test key 1 any
/// time, test key 2 alone 52 560 blocks after each coin arrives) and a backup plan kept for it
/// that holds no notes yet.
pub(crate) fn inheritance_vault() -> Result<Vec<u8>, Text> {
    plan_vault("inheritance", "Inheritance vault", None)
}

/// The plan [`files_plan_vault`] keeps: one place with nothing on paper, and the seed's words
/// file and the wallet's description as a QR picture on the stick of files, as
/// a plan saved before the places kept files has it.
const FILES_PLAN: &str = "seeds 1000\nplaces 1\nsplit 0\nwallet 1000\nsoftware 00001\nform 10\nomit 0\nvault 0 1\nsticks 0 0\nspot files file0 wallet\n";

/// A vault under the test passphrase holding test key 1, the Spending wallet and a backup plan
/// kept for it whose seed's words file and the wallet's public files go on the stick of files.
pub(crate) fn files_plan_vault() -> Result<Vec<u8>, Text> {
    plan_vault("spending", "Files vault", Some(FILES_PLAN))
}

/// The plan [`shares_plan_vault`] keeps: the seed's words at the first place, a split sheet on
/// paper at each of three, and the description's files for Coldcard and Nunchuk, as QR pictures, on
/// the stick of files.
const SHARES_PLAN: &str = "seeds 1000\nplaces 3\nsplit 1\nwallet 1000\nsoftware 01100\nform 10\nomit 1\nvault 0 100\nsticks 0 000\nspot place0 w0 share0\nspot place1 share1\nspot place2 share2\nspot files wallet\n";

/// A vault under the test passphrase holding test key 1, the Savings wallet and a backup plan
/// kept for it with its sheet split between three places and its public files as QR pictures.
pub(crate) fn shares_plan_vault() -> Result<Vec<u8>, Text> {
    plan_vault("savings", "Shares plan vault", Some(SHARES_PLAN))
}

/// The plan [`place_files_vault`] keeps: the seed's words on paper at the first place with a stick of
/// the description as text, and at the second a stick of its picture and Bitcoin Core's file.
const PLACE_FILES: &str = "seeds 1000\nplaces 2\nsplit 0\nwallet 1100\nsoftware 00010\nform 10\nomit 0\nvault 0 1\nsticks 0 00\nspot place0 w0\nspot place1\nspot stick0.0 wallettxt\nspot stick1.0 walletqr softwarefile\n";

/// A vault under the test passphrase holding test key 1, the Spending wallet and a backup plan
/// kept for it with the description's files on a stick at each of two places.
pub(crate) fn place_files_vault() -> Result<Vec<u8>, Text> {
    plan_vault("spending", "Place files vault", Some(PLACE_FILES))
}

/// The plan [`place_seeds_vault`] keeps: at the first place the words on paper and a stick of them with
/// the description, and at the second a stick of the SeedQR.
const PLACE_SEEDS: &str = "seeds 1000\nplaces 2\nsplit 0\nwallet 1000\nsoftware 00000\nform 10\nomit 0\nvault 0 1\nsticks 0 00\nspot place0 w0\nspot place1\nspot stick0.0 file0 wallettxt\nspot stick1.0 qrfile0\n";

/// A vault under the test passphrase holding test key 1, the Spending wallet and a backup plan
/// kept for it with a file of the seed on a stick at each of two places.
pub(crate) fn place_seeds_vault() -> Result<Vec<u8>, Text> {
    plan_vault("spending", "Place seeds vault", Some(PLACE_SEEDS))
}

/// The passphrase of the key [`place_passphrase_vault`] holds.
pub(crate) const PLACE_PASSPHRASE: &str = "Out4711Alone";

/// A vault under the test passphrase holding test key 1 with a passphrase of its own, that key's
/// wallet and a backup plan kept for it: the words on paper, the description and the passphrase each
/// on a stick. Its key's fingerprint is given with it.
pub(crate) fn place_passphrase_vault() -> Result<(Vec<u8>, String), Text> {
    const PLAN: &str = "seeds 1000\nplaces 2\nsplit 0\nwallet 1000\nsoftware 00000\nform 10\nomit 0\nvault 0 1\nsticks 0 00\nspot place0 w0\nspot place1\nspot stick0.0 wallettxt\nspot stick1.0 passfile0\n";
    let c = compute();
    let words = test_seeds()[0].words;
    let mut keys = Keys::on(Network::Testnet, true);
    let fp = keys
        .add_words_with(&c, words, PLACE_PASSPHRASE, "Key", None)
        .map_err(|e| text!("{e:?}"))?;
    let key = key_record(words)?.with(field::KEY_PASSPHRASE, PLACE_PASSPHRASE.as_bytes());
    let label = "Place passphrase vault";
    let vault = key_plan_vault(label, 0x7d, vec![key], &keys, PLAN)?;
    Ok((vault, fp.to_string()))
}

/// Shares A and C of BIP 93's second vector, any two of whose set `name` give its seed.
pub(crate) const PLACE_STRINGS: [&str; 2] = [
    "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm",
    "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn",
];

/// A vault under the test passphrase holding [`PLACE_STRINGS`], the wallet of the key they give and
/// a backup plan kept for it: share A as text beside the description on one stick, and share C as a
/// picture on another.
pub(crate) fn place_strings_vault() -> Result<Vec<u8>, Text> {
    const PLAN: &str = "seeds 1000\nplaces 2\nsplit 0\nwallet 1000\nsoftware 00000\nform 10\nomit 0\nvault 0 1\nsticks 0 00\nspot place0\nspot place1\nspot stick0.0 xt0.29 wallettxt\nspot stick1.0 xp0.24\ncodex32 0 2 48 ac name 0\n";
    /// The vector's seed.
    const SEED: [u8; 16] = [
        0xd1, 0x80, 0x8e, 0x09, 0x6b, 0x35, 0xb2, 0x09, 0xca, 0x12, 0x13, 0x2b, 0x26, 0x46, 0x62,
        0xa5,
    ];
    let mut keys = Keys::on(Network::Testnet, true);
    keys.add_seed(&compute(), &SEED, "Key")
        .map_err(|e| text!("{e:?}"))?;
    let share = |s: &str| {
        Record::new(kind::CODEX32_SHARE)
            .with(field::CODEX32_STRING, s.as_bytes())
            .with(field::CODEX32_KEY, &[0xfa, 0xb6, 0x86, 0x8a])
    };
    let shares = PLACE_STRINGS.map(share).into();
    key_plan_vault("Place strings vault", 0x7e, shares, &keys, PLAN)
}

/// A vault under the test passphrase holding `records`, the single-key wallet of the one key of
/// `keys` and the backup plan `answers` kept for it.
fn key_plan_vault(
    label: &str,
    id: u8,
    mut records: Vec<Record>,
    keys: &Keys,
    answers: &str,
) -> Result<Vec<u8>, Text> {
    let none = || Text::of("the key of a test wallet");
    let path = "m/84'/1'/0'".parse().map_err(|_| none())?;
    let xpub = keys.xpub_at(&compute(), 0, &path).ok_or_else(none)?;
    let fp = keys.all().next().ok_or_else(none)?.fingerprint;
    let descriptor = format!("wpkh([{fp}/84h/1h/0h]{xpub}/<0;1>/*)");
    let policy = faraday_bip::policy::WalletPolicy::parse_any(&compute(), &descriptor)
        .map_err(|e| text!("{e:?}"))?;
    let descriptor = policy.to_descriptor_checksummed();
    records.push(
        Record::new(kind::WALLET)
            .with(field::WALLET, descriptor.as_bytes())
            .with(field::WALLET_NAME, b"Kept"),
    );
    records.push(
        Record::new(kind::PLAN)
            .with(field::PLAN_WALLET, descriptor.as_bytes())
            .with(field::PLAN_ANSWERS, answers.as_bytes()),
    );
    kdbx_vault(label, VAULT_PASSPHRASE, id, records)
}

/// The plan [`place_shares_vault`] keeps: the seed's words on paper at the first place, and a stick
/// of one share of the description at each of three, the second's a picture.
const PLACE_SHARES: &str = "seeds 1000\nplaces 3\nsplit 1\nwallet 1000\nsoftware 00000\nform 10\nomit 1\nvault 0 100\nsticks 0 000\nspot place0 w0\nspot place1\nspot place2\nspot stick0.0 sharetxt0\nspot stick1.0 shareqr1\nspot stick2.0 sharetxt2\n";

/// A vault under the test passphrase holding test key 1, the Savings wallet and a backup plan
/// kept for it with a share's file on a stick at each of three places.
pub(crate) fn place_shares_vault() -> Result<Vec<u8>, Text> {
    plan_vault("savings", "Place shares vault", Some(PLACE_SHARES))
}

/// Two vaults for the Savings wallet in two key orders, which are the same wallet: the first
/// holds test key 1 and the wallet with its first and last keys swapped, and keeps no plan; the
/// second keeps only a plan of the wallet in its own order whose split sheets each name keys by
/// their place.
pub(crate) fn other_order_vaults() -> Result<[Vec<u8>; 2], Text> {
    let c = compute();
    let seed = test_seeds()[0];
    let m = Mnemonic::parse(&c, Language::English, &Text::of(seed.words))
        .map_err(|e| text!("{e:?}"))?;
    let written = crate::savings();
    let bare = written.split('#').next().unwrap_or_default();
    let inner = bare
        .strip_prefix("wsh(sortedmulti(2,")
        .and_then(|t| t.strip_suffix("))"))
        .ok_or_else(|| Text::of("a 2 of 3"))?;
    let mut keys: Vec<&str> = inner.split(',').collect();
    keys.reverse();
    let swapped = faraday_bip::policy::WalletPolicy::parse_any(
        &c,
        &format!("wsh(sortedmulti(2,{}))", keys.join(",")),
    )
    .map_err(|e| text!("{e:?}"))?
    .to_descriptor_checksummed();
    let wallet = kdbx_vault(
        "Swapped vault",
        VAULT_PASSPHRASE,
        0x71,
        vec![
            Record::new(kind::KEY)
                .with(field::KEY, &records::words_payload(&m))
                .with(field::KEY_LABEL, seed.name.as_bytes()),
            Record::new(kind::WALLET)
                .with(field::WALLET, swapped.as_bytes())
                .with(field::WALLET_NAME, b"Savings"),
        ],
    )?;
    let plan = kdbx_vault(
        "Plan vault",
        VAULT_PASSPHRASE,
        0x72,
        vec![
            Record::new(kind::PLAN)
                .with(field::PLAN_WALLET, written.as_bytes())
                .with(field::PLAN_ANSWERS, SHARES_PLAN.as_bytes()),
        ],
    )?;
    Ok([wallet, plan])
}

/// Two vaults for the Savings wallet: "Plan vault" keeps a plan of it that records the other
/// sealed 99 times, and "Savings copy", an older copy of that other, holds the wallet.
pub(crate) fn older_copy_vaults() -> Result<[Vec<u8>; 2], Text> {
    let copy = 0x73;
    // `faraday_plan::text::SealLine`'s form: the vault's identifier, the count, the file's hash.
    let answers = text!(
        "{SHARES_PLAN}seals {} 99 {}\n",
        "73".repeat(16),
        "05".repeat(32)
    );
    let descriptor = crate::savings();
    let plan = Record::new(kind::PLAN)
        .with(field::PLAN_WALLET, descriptor.as_bytes())
        .with(field::PLAN_ANSWERS, answers.as_bytes());
    let wallet = Record::new(kind::WALLET)
        .with(field::WALLET, descriptor.as_bytes())
        .with(field::WALLET_NAME, b"Savings");
    Ok([
        kdbx_vault("Plan vault", VAULT_PASSPHRASE, 0x74, vec![plan])?,
        kdbx_vault("Savings copy", VAULT_PASSPHRASE, copy, vec![wallet])?,
    ])
}

/// A vault under the test passphrase holding test key 1, the test wallet `id` and a backup plan
/// kept for it with no notes, and the plan's `answers` where given.
fn plan_vault(id: &str, label: &str, answers: Option<&str>) -> Result<Vec<u8>, Text> {
    let c = compute();
    let seed = test_seeds()[0];
    let m = Mnemonic::parse(&c, Language::English, &Text::of(seed.words))
        .map_err(|e| text!("{e:?}"))?;
    let savings = kits()
        .into_iter()
        .find(|k| k.id == id)
        .ok_or_else(|| Text::of("a test wallet"))?;
    let records = vec![
        Record::new(kind::KEY)
            .with(field::KEY, &records::words_payload(&m))
            .with(field::KEY_LABEL, seed.name.as_bytes()),
        Record::new(kind::WALLET)
            .with(field::WALLET, savings.descriptor.as_bytes())
            .with(field::WALLET_NAME, savings.name.as_bytes()),
        match answers {
            Some(a) => Record::new(kind::PLAN)
                .with(field::PLAN_WALLET, savings.descriptor.as_bytes())
                .with(field::PLAN_ANSWERS, a.as_bytes()),
            None => Record::new(kind::PLAN).with(field::PLAN_WALLET, savings.descriptor.as_bytes()),
        },
    ];
    kdbx_vault(label, VAULT_PASSPHRASE, 0x7b, records)
}

/// The test vault, sealed.
pub(crate) fn test_vault() -> Result<Vec<u8>, Text> {
    let c = compute();
    let seed = test_seeds()[0];
    let words = Text::of(seed.words);
    let m = Mnemonic::parse(&c, Language::English, &words).map_err(|e| text!("{e:?}"))?;
    let mut wallets: Vec<(Text, Text)> = kits()
        .into_iter()
        .map(|k| (Text::of(k.name), Text::of(&k.descriptor)))
        .collect();
    wallets.push((
        Text::of("MuSig2"),
        Text::of(&musig_policy()?.to_descriptor_checksummed()),
    ));
    let mut records = vec![
        Record::new(kind::KEY)
            .with(field::KEY, &records::words_payload(&m))
            .with(field::KEY_LABEL, seed.name.as_bytes()),
        Record::new(kind::ENTRY)
            .with(field::TITLE, b"Email")
            .with(field::USERNAME, b"you@example.com")
            .with(field::PASSWORD, b"correct-horse-battery-staple")
            .with(field::URL, b"https://mail.example.com")
            .with(
                field::TOTP,
                b"otpauth://totp/Example:you?secret=JBSWY3DPEHPK3PXP",
            ),
        Record::new(kind::NOTE).with(field::NOTE, b"Recovery codes\n1111-2222\n3333-4444"),
    ];
    for (name, text) in &wallets {
        records.push(
            Record::new(kind::WALLET)
                .with(field::WALLET, text.as_bytes())
                .with(field::WALLET_NAME, name.as_bytes()),
        );
    }
    kdbx_vault("Test vault", VAULT_PASSPHRASE, 0x7a, records)
}

/// A vault under the test passphrase holding the key of `words` and nothing else.
pub(crate) fn key_vault(words: &str) -> Result<Vec<u8>, Text> {
    kdbx_vault(
        "Key vault",
        VAULT_PASSPHRASE,
        0x6b,
        vec![key_record(words)?],
    )
}

/// [`key_vault`] labelled "Online", its record saying it was written on an online computer.
pub(crate) fn online_key_vault(words: &str) -> Result<Vec<u8>, Text> {
    let record = key_record(words)?.with(field::KEY_FLAGS, &[records::MADE_ONLINE]);
    kdbx_vault("Online", VAULT_PASSPHRASE, 0x44, vec![record])
}

/// The key record of `words`, with no label.
fn key_record(words: &str) -> Result<Record, Text> {
    let words = Text::of(words);
    let m = Mnemonic::parse(&compute(), Language::English, &words).map_err(|e| text!("{e:?}"))?;
    Ok(Record::new(kind::KEY).with(field::KEY, &records::words_payload(&m)))
}

/// A vault under the test passphrase holding the key of `words` and the wallet of `descriptor`.
pub(crate) fn wallet_vault(words: &str, descriptor: &str) -> Result<Vec<u8>, Text> {
    let wallet = Record::new(kind::WALLET)
        .with(field::WALLET, descriptor.as_bytes())
        .with(field::WALLET_NAME, b"Kept");
    let records = vec![key_record(words)?, wallet];
    kdbx_vault("Wallet vault", VAULT_PASSPHRASE, 0x6c, records)
}

/// A vault under the test passphrase holding the key of `words` and a share record for each of
/// `shares`: the wallet's name, the sheet and the wallet's description.
pub(crate) fn share_vault(words: &str, shares: &[(&str, &str, &str)]) -> Result<Vec<u8>, Text> {
    let mut records = vec![key_record(words)?];
    records.extend(shares.iter().map(|(name, sheet, descriptor)| {
        Record::new(kind::WALLET_SHARE)
            .with(field::SHARE, sheet.as_bytes())
            .with(field::SHARE_WALLET_NAME, name.as_bytes())
            .with(field::SHARE_WALLET, descriptor.as_bytes())
    }));
    kdbx_vault("Share vault", VAULT_PASSPHRASE, 0x6f, records)
}

/// A vault under the test passphrase, empty, that Faraday opens read-only: its format is newer
/// than the one this build writes (`docs/VAULT.md` §7), so no record is put in it and a lock
/// closes it as it is.
pub(crate) fn read_only_vault() -> Result<Vec<u8>, Text> {
    use faraday_vault::kdbx::xml::Document;
    use faraday_vault::kdbx::{self, Binaries, Components, Contents, items};
    let c = compute();
    let cost = faraday_vault::Cost {
        memory_kib: *faraday_vault::kdbx::MEMORY_KIB.start(),
        passes: 1,
        lanes: 1,
    };
    let mut doc = Document::new([0x7d; 16], "Read only vault");
    items::stamp(&mut doc, 1, None).map_err(|e| text!("{e:?}"))?;
    doc.custom_mut()
        .set("faraday.format", "2")
        .map_err(|e| text!("{e:?}"))?;
    let random = [0x7d; kdbx::RANDOM_LEN];
    let xml = doc.write(kdbx::inner_key_of(&random));
    let contents = Contents {
        document: &xml,
        binaries: Binaries::all(&[]),
        public_custom_data: None,
    };
    kdbx::seal_with(
        &c,
        VAULT_PASSPHRASE,
        &Components::default(),
        cost,
        &random,
        &contents,
        65_536,
    )
    .map_err(|e| text!("{e:?}"))
}

/// A vault under the test passphrase holding `n` entries, each with a one-time code secret.
pub(crate) fn vault_of_codes(n: usize) -> Result<Vec<u8>, Text> {
    let records = (0..n)
        .map(|i| {
            Record::new(kind::ENTRY)
                .with(field::TITLE, format!("Account {i:02}").as_bytes())
                .with(field::USERNAME, b"you@example.com")
                .with(
                    field::TOTP,
                    b"otpauth://totp/Example:you?secret=JBSWY3DPEHPK3PXP",
                )
        })
        .collect();
    kdbx_vault("Codes vault", VAULT_PASSPHRASE, 0x7b, records)
}

/// A vault under the test passphrase holding one GPG key, `Test <test@example.org>`, made at
/// 2023-11-14 from fixed seeds, with the revocation certificate kept with it.
pub(crate) fn gpg_vault() -> Result<Vec<u8>, Text> {
    use faraday_keys::vault::IntoRecord;
    let made = faraday_keys::gpg::create(
        &faraday_crypto::Zeroizing::new([0x31; 32]),
        &faraday_crypto::Zeroizing::new([0x42; 32]),
        1_700_000_000,
        Text::of("Test <test@example.org>"),
        0,
    );
    kdbx_vault(
        "GPG vault",
        VAULT_PASSPHRASE,
        0x7d,
        vec![(&made.key).into_record()],
    )
}

/// A GPG key Faraday made from fixed seeds that no test vault holds: its public certificate,
/// armoured as Files holds a public key, and its paperkey's text, one line per row, for a restore
/// typed back.
pub(crate) fn gpg_to_restore() -> Result<(Vec<u8>, String), Text> {
    public_and_paperkey([0x51; 32], [0x62; 32], "Restored <restored@example.org>")
}

/// The same of the key [`gpg_vault`] holds.
pub(crate) fn gpg_held_to_restore() -> Result<(Vec<u8>, String), Text> {
    public_and_paperkey([0x31; 32], [0x42; 32], "Test <test@example.org>")
}

/// The text of the file of the revocation certificate kept with the key [`gpg_vault`] holds.
pub(crate) fn gpg_held_revocation() -> Result<String, Text> {
    use faraday_keys::vault::IntoRecord;
    use faraday_keys::{Part, Reveal};
    let made = faraday_keys::gpg::create(
        &faraday_crypto::Zeroizing::new([0x31; 32]),
        &faraday_crypto::Zeroizing::new([0x42; 32]),
        1_700_000_000,
        Text::of("Test <test@example.org>"),
        0,
    );
    let (store, id) = open_vault_of(vec![(&made.key).into_record()])?;
    let (record, _) = store
        .records(id)
        .of(faraday_vault::records::kind::GPG)
        .next()
        .ok_or_else(|| Text::of("no record"))?;
    let file = store
        .gpg_revocation_file(id, record, Reveal::OutboxFile(Part::Revocation))
        .ok_or_else(|| Text::of("no revocation kept"))?;
    Ok(file.as_str().to_owned())
}

/// The armoured certificate and the paperkey of the key made at 1,700,000,000 of these seeds.
fn public_and_paperkey(
    primary: [u8; 32],
    subkey: [u8; 32],
    user_id: &str,
) -> Result<(Vec<u8>, String), Text> {
    use faraday_keys::vault::IntoRecord;
    let made = faraday_keys::gpg::create(
        &faraday_crypto::Zeroizing::new(primary),
        &faraday_crypto::Zeroizing::new(subkey),
        1_700_000_000,
        Text::of(user_id),
        0,
    );
    let certificate = faraday_pgp::armor(faraday_pgp::Armor::PublicKey, &made.certificate)
        .as_bytes()
        .to_vec();
    let (store, id) = open_vault_of(vec![(&made.key).into_record()])?;
    let (_, record) = store
        .records(id)
        .of(faraday_vault::records::kind::GPG)
        .next()
        .ok_or_else(|| Text::of("no record"))?;
    let paperkey = store
        .gpg_paperkey(record, faraday_keys::session::Reveal::GpgPaperkey)
        .ok_or_else(|| Text::of("no paperkey"))?;
    Ok((certificate, paperkey.as_str().to_owned()))
}

/// A vault under the test passphrase holding one GPG key, made at 1,780,000,000 from fixed seeds,
/// with no revocation kept.
pub(crate) fn vault_of_gpg() -> Result<Vec<u8>, Text> {
    let at = 1_780_000_000u32.to_le_bytes();
    let key = Record::new(kind::GPG)
        .with(gpg_field::PRIMARY, &[0x31; 32])
        .with(gpg_field::CREATED, &at)
        .with(gpg_field::SUBKEY, &[0x32; 32])
        .with(gpg_field::SUBKEY_CREATED, &at)
        .with(gpg_field::USER_ID, b"Faraday test");
    kdbx_vault("GPG vault", VAULT_PASSPHRASE, 0x7d, vec![key])
}

/// An empty vault labelled `label` under the test passphrase, its identifier made of `id`.
pub(crate) fn empty_vault(label: &str, id: u8) -> Result<Vec<u8>, Text> {
    kdbx_vault(label, VAULT_PASSPHRASE, id, Vec::<Record>::new())
}

/// What `of` gives of each record of vault file `file` under `passphrase`, as the file holds them.
fn of_records<T, I: IntoIterator<Item = T>>(
    file: &[u8],
    passphrase: &str,
    of: impl Fn(&Record) -> I,
) -> Result<Vec<T>, Text> {
    let opened =
        faraday_vault::file::open(&compute(), file, passphrase).map_err(|e| text!("{e:?}"))?;
    let read = opened.read();
    let items = read.items.iter().filter_map(|i| match &i.body {
        kdbx::items::Body::Record(r) => Some(r),
        _ => None,
    });
    let records = items.chain(read.custom.iter().map(|c| &c.record));
    Ok(records.flat_map(of).collect())
}

/// The private keys (PK, KEK, db, PKCS #8 DER) of the Secure Boot records that vault file `file`
/// under the test passphrase holds, as the file holds them.
pub(crate) fn secure_boot_private(file: &[u8]) -> Result<Vec<Vec<u8>>, Text> {
    use faraday_keys::vault::sb_field::{DB_KEY, KEK_KEY, PK_KEY};
    of_records(file, VAULT_PASSPHRASE, |r| {
        let keys = [PK_KEY, KEK_KEY, DB_KEY]
            .iter()
            .filter(|_| r.kind == kind::SECURE_BOOT);
        let keys = keys.filter_map(|n| r.field(*n).map(<[u8]>::to_vec));
        keys.collect::<Vec<_>>()
    })
}

/// What vault file `file` under `passphrase` keeps of a backup, a line for each record as
/// the file holds it, sorted: the secrets themselves, so that a test compares them with what a
/// person typed and never with what Faraday says a vault holds.
pub(crate) fn backup_lines(file: &[u8], passphrase: &str) -> Result<Vec<String>, Text> {
    let mut lines = of_records(file, passphrase, backup_line)?;
    lines.extend(gpg_lines(file, passphrase)?);
    lines.sort_unstable();
    Ok(lines)
}

/// Record `r` as [`backup_lines`] says it; none for one no backup writes.
fn backup_line(r: &Record) -> Option<String> {
    let of = |n: u8| r.text(n).unwrap_or_default();
    Some(match r.kind {
        kind::KEY => {
            let words = records::words_of(r).map(|m| {
                let word = |&i: &u16| m.language().word(i);
                m.indices().iter().map(word).collect::<Vec<_>>().join(" ")
            });
            let words = words.unwrap_or_else(|| of(field::KEY_ELECTRUM).to_string());
            let kept = [of(field::KEY_PASSPHRASE), of(field::KEY_EXTENSION)].concat();
            let child = if r.field(field::KEY_CHILD).is_some() {
                ", a child"
            } else {
                ""
            };
            match (words.is_empty(), kept.is_empty()) {
                (true, _) => format!("master seed{child}"),
                (false, true) => format!("words {words}{child}"),
                (false, false) => format!("words {words} + {kept}{child}"),
            }
        }
        kind::SECURE_BOOT => secure_boot_line(r),
        kind::PASSPHRASE => format!("passphrase {}", of(field::PASSPHRASE)),
        kind::CODEX32_SHARE => format!("string {}", of(field::CODEX32_STRING)),
        kind::WALLET => format!("wallet {}", of(field::WALLET)),
        kind::WALLET_SHARE => format!("share {}", of(field::SHARE)),
        kind::PLAN => {
            let notes = r.fields.iter().filter(|f| f.number == field::PLAN_NOTE);
            let notes = notes.map(|f| format!("; {}", String::from_utf8_lossy(&f.bytes)));
            let answers = of(field::PLAN_ANSWERS).replace('\n', "; ");
            format!("plan {answers}{}", notes.collect::<String>())
        }
        _ => return None,
    })
}

/// The GPG keys of vault file `file` as [`backup_lines`] says them: `gpg`, the fingerprint of the key
/// its secret seed makes, and its user IDs, then `, expires` and its seconds where it expires. A
/// GPG key is no record of the file but an entry of its own, so the store opens it.
fn gpg_lines(file: &[u8], passphrase: &str) -> Result<Vec<String>, Text> {
    let mut store = OpenVaults::default();
    let (id, _) = store
        .unlock(&compute(), file.to_vec(), passphrase)
        .map_err(|e| text!("{e:?}"))?;
    let keys = store.records(id).of(kind::GPG);
    Ok(keys
        .map(|(_, r)| {
            faraday_keys::vault::gpg_facts(r).map_or_else(
                || String::from("gpg, no key"),
                |f| {
                    let ids: Vec<&str> = f.user_ids.iter().map(Text::as_str).collect();
                    let key = format!("gpg {} {}", hex(&f.fingerprint), ids.join(", "));
                    match f.expiry {
                        0 => key,
                        seconds => format!("{key}, expires {seconds}"),
                    }
                },
            )
        })
        .collect())
}

/// A Secure Boot record as [`backup_lines`] says it: `secure boot`, then the certificates of PK, KEK
/// and db in hex; one whose private key is not in the record reads `no key`.
fn secure_boot_line(r: &Record) -> String {
    use faraday_keys::vault::sb_field as f;
    let pairs = [
        (f::PK_KEY, f::PK_CERT),
        (f::KEK_KEY, f::KEK_CERT),
        (f::DB_KEY, f::DB_CERT),
    ];
    let certs = pairs.map(|(key, cert)| match (r.field(key), r.field(cert)) {
        (Some(k), Some(c)) if !k.is_empty() => hex(c),
        _ => String::from("no key"),
    });
    format!("secure boot {}", certs.join(" "))
}

/// `bytes` in lower-case hex.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
