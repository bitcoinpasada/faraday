//! A tool or test-support crate: the test data (09 §8; section 10 §6). The data half of `main`'s
//! `testkit`, over domain types only; it has no application edge.
//!
//! Everything is on testnet, but for [`kits_on`], [`savings_on`] and [`cosigned_on`], which make
//! the test wallets on the network asked (the test kit's Mainnet sticks). The seeds are dummies:
//! each is one word repeated twenty-four times, the QR test kit's signers 1 to 3.

use faraday_bip::keys::Network;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_text::Text;

mod bip352;
mod coldcard;
mod efi;
mod psbts;
mod vault;

pub use bip352::{VectorReceiver, psbt_paying};
pub use vault::open_vault_of;

/// One test seed: its name and its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TestSeed {
    /// The seed's name.
    pub name: &'static str,
    /// The seed's words.
    pub words: &'static str,
}

/// One test wallet (`main`'s `Kit`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestWallet {
    /// The file stem on the test stick and the wallet's short name.
    pub id: &'static str,
    /// The name the wallet is loaded under.
    pub name: &'static str,
    /// The wallet's descriptor.
    pub descriptor: String,
    /// Which test seed signs the cosigner's copy, when there is one.
    pub cosigner: Option<usize>,
    /// The fee, in sat.
    pub fee: u64,
}

/// Why a piece of test data could not be made. It makes public fixtures and dummy seeds only, so
/// its words print in a failing test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KitError(pub String);

impl From<Text> for KitError {
    fn from(text: Text) -> KitError {
        KitError(String::from(text.as_str()))
    }
}

/// A token for a test's costly work, which counts nothing.
#[expect(
    clippy::disallowed_methods,
    reason = "the token that counts nothing, for the test data (docs/COMPUTE.md §3)"
)]
pub(crate) fn compute() -> Compute {
    Compute::unchecked()
}

/// The three test seeds.
#[must_use]
pub fn test_seeds() -> [TestSeed; 3] {
    [
        TestSeed {
            name: "Test key 1",
            words: "bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon bacon",
        },
        TestSeed {
            name: "Test key 2",
            words: "zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra zebra",
        },
        TestSeed {
            name: "Test key 3",
            words: "summer summer summer summer summer summer summer summer summer summer summer summer summer summer summer summer summer summer summer summer summer summer summer summer",
        },
    ]
}

/// The words of a test seed named by a word of its own (`bacon`, `zebra`, `summer`): that word
/// twenty-four times.
#[must_use]
pub fn test_words(word: &str) -> String {
    vec![word; 24].join(" ")
}

/// `[fingerprint/path]xpub` for test seed `n` on `network`, at the testnet account path `path`
/// with its coin type made the network's ([`on`]).
fn key(n: usize, path: &str, network: Network) -> String {
    psbts::key_on(n, &on(path, network), network)
        .map_or_else(|e| String::from(e.as_str()), |t| String::from(t.as_str()))
}

/// The account path `path`, written for testnet (coin type 1, its second step), with the coin type
/// of `network`: `m/84'/1'/0'` is `m/84'/0'/0'` on Mainnet.
fn on(path: &str, network: Network) -> String {
    if network.coin_type() == 1 {
        return String::from(path);
    }
    path.replacen("'/1'", &format!("'/{}'", network.coin_type()), 1)
}

/// The 2-of-3 native SegWit multisig descriptor over the three test seeds at BIP-48 account 0,
/// with its checksum.
#[must_use]
pub fn savings() -> String {
    savings_on(psbts::NET)
}

/// [`savings`] on `network`: the same seeds, at that network's coin type, their keys written for
/// it.
#[must_use]
pub fn savings_on(network: Network) -> String {
    let c = compute();
    let p = "m/48'/1'/0'/2'";
    let d = format!(
        "wsh(sortedmulti(2,{}/<0;1>/*,{}/<0;1>/*,{}/<0;1>/*))",
        key(0, p, network),
        key(1, p, network),
        key(2, p, network)
    );
    WalletPolicy::parse_any(&c, &d)
        .map_or(d, |w| String::from(w.to_descriptor_checksummed().as_str()))
}

/// Coldcard's account export of test seed 1 on `network`, as the device writes one: its BIP-84
/// account with its first receive address and, where `silent`, its silent payments account
/// (BIP-352) beside it.
#[must_use]
pub fn coldcard_export_on(network: Network, silent: bool) -> String {
    coldcard::export_on(network, silent).unwrap_or_else(|e| String::from(e.as_str()))
}

/// The ten test wallets, in the order the session loads them.
#[must_use]
pub fn kits() -> Vec<TestWallet> {
    kits_on(psbts::NET)
}

/// [`kits`] on `network`: the same wallets over the same seeds, at that network's coin type, their
/// keys written for it.
#[must_use]
pub fn kits_on(network: Network) -> Vec<TestWallet> {
    let k1 = |p: &str| key(0, p, network);
    let multi = |p: &str| {
        format!(
            "{}/<0;1>/*,{}/<0;1>/*,{}/<0;1>/*",
            key(0, p, network),
            key(1, p, network),
            key(2, p, network)
        )
    };
    let wallet = |id, name, descriptor, cosigner, fee| TestWallet {
        id,
        name,
        descriptor,
        cosigner,
        fee,
    };
    vec![
        wallet("savings", "Savings", savings_on(network), Some(1), 2_140),
        wallet(
            "spending",
            "Spending",
            format!("wpkh({}/<0;1>/*)", k1("m/84'/1'/0'")),
            None,
            1_410,
        ),
        wallet(
            "taproot",
            "Taproot",
            format!("tr({}/<0;1>/*)", k1("m/86'/1'/0'")),
            None,
            1_540,
        ),
        wallet(
            "nested",
            "Nested SegWit",
            format!("sh(wpkh({}/<0;1>/*))", k1("m/49'/1'/0'")),
            None,
            1_660,
        ),
        wallet(
            "legacy",
            "Legacy",
            format!("pkh({}/<0;1>/*)", k1("m/44'/1'/0'")),
            None,
            2_260,
        ),
        wallet(
            "vault-nested",
            "Nested multisig",
            format!("sh(wsh(sortedmulti(2,{})))", multi("m/48'/1'/0'/1'")),
            Some(1),
            2_560,
        ),
        wallet(
            "vault-legacy",
            "Legacy multisig",
            format!("sh(sortedmulti(2,{}))", multi("m/45'/1'/0'")),
            Some(2),
            3_380,
        ),
        wallet(
            "taproot-multisig",
            "Taproot multisig",
            format!(
                "tr({},sortedmulti_a(2,{}))",
                psbts::NUMS,
                multi("m/48'/1'/0'/3'")
            ),
            Some(1),
            1_820,
        ),
        wallet(
            "inheritance",
            "Inheritance",
            format!(
                "wsh(or_d(pk({}/<0;1>/*),and_v(v:pkh({}/<0;1>/*),older(52560))))",
                key(0, "m/48'/1'/1'/2'", network),
                key(1, "m/48'/1'/1'/2'", network)
            ),
            None,
            1_980,
        ),
        wallet(
            "tree",
            "Taproot tree",
            format!(
                "tr({}/<0;1>/*,{{and_v(v:pk({}/<0;1>/*),older(4320)),pk({}/<0;1>/*)}})",
                key(0, "m/86'/1'/1'", network),
                key(1, "m/86'/1'/1'", network),
                key(2, "m/86'/1'/1'", network)
            ),
            None,
            1_540,
        ),
    ]
}

/// A spend of the wallet, unsigned, as PSBT bytes.
pub fn unsigned(kit: &TestWallet) -> Result<Vec<u8>, KitError> {
    Ok(psbts::unsigned_psbt(kit)?.to_bytes())
}

/// The unsigned spend, as PSBT bytes, of the mainnet single-sig wallet (native SegWit, BIP-84)
/// over `words` whose first receive address is `address`; none where no account of the first few
/// thousand makes that address.
pub fn unsigned_for_address(words: &str, address: &str) -> Result<Option<Vec<u8>>, KitError> {
    Ok(psbts::unsigned_for_address(words, address)?.map(|p| p.to_bytes()))
}

/// A PSBT's bytes read back, for a test to look at what a signing wrote.
#[must_use]
pub fn read_psbt(bytes: &[u8]) -> Option<faraday_psbt::bitcoin::Psbt> {
    faraday_psbt::Psbt::parse_bytes(&compute(), bytes)
        .ok()
        .map(faraday_psbt::Psbt::into_inner)
}

/// A spend of the multisig wallet with its cosigners' keys and origins in the PSBT's global map:
/// the PSBT whose wallet it offers to register, as PSBT bytes.
pub fn registrable(kit: &TestWallet) -> Result<Vec<u8>, KitError> {
    Ok(psbts::registrable_psbt(kit)?.to_bytes())
}

/// A spend of the Mainnet 2-of-3 multisig over the key of `words` and test seeds 2 and 3, with
/// every cosigner's key and origin in the PSBT's global map: the PSBT whose wallet it offers to
/// register, for a key no standard or sample publishes, as PSBT bytes.
pub fn registrable_with(words: &str) -> Result<Vec<u8>, KitError> {
    registrable_under(words, "")
}

/// [`registrable_with`] as the wallet's second signer (test seed 2) signs it, as PSBT bytes: one of
/// the two signatures it needs.
pub fn registrable_signed(words: &str) -> Result<Vec<u8>, KitError> {
    Ok(psbts::registrable_signed(words)?.to_bytes())
}

/// [`registrable_with`], the key of `words` under `passphrase`.
pub fn registrable_under(words: &str, passphrase: &str) -> Result<Vec<u8>, KitError> {
    Ok(psbts::registrable_with(words, passphrase)?.to_bytes())
}

/// The Savings spend: the unsigned and the cosigned PSBT bytes.
pub fn spend() -> Result<(Vec<u8>, Vec<u8>), KitError> {
    let kits = kits();
    let savings = &kits[0];
    let cosigner = savings
        .cosigner
        .ok_or_else(|| KitError(String::from("Savings has a cosigner")))?;
    Ok((
        psbts::unsigned_psbt(savings)?.to_bytes(),
        psbts::cosigned(savings, cosigner)?.to_bytes(),
    ))
}

/// The Savings spend signed by its cosigner and by test seed 0, the key a session of the test
/// keys holds: as many signatures as it needs, as PSBT bytes.
pub fn spend_complete() -> Result<Vec<u8>, KitError> {
    let kits = kits();
    let savings = &kits[0];
    let cosigner = savings
        .cosigner
        .ok_or_else(|| KitError(String::from("Savings has a cosigner")))?;
    let cosigned = psbts::cosigned(savings, cosigner)?;
    Ok(psbts::sign_by(savings, 0, psbts::NET, cosigned)?.to_bytes())
}

/// The Savings spend as its cosigner signs it after `edit` changed what the unsigned spend
/// states (an output it spends stated falsely, say): the PSBT bytes.
pub fn spend_signed_over(
    edit: impl FnOnce(&mut faraday_bip::bitcoin::Psbt),
) -> Result<Vec<u8>, KitError> {
    let kits = kits();
    let savings = &kits[0];
    let cosigner = savings
        .cosigner
        .ok_or_else(|| KitError(String::from("Savings has a cosigner")))?;
    Ok(psbts::cosigned_edited(savings, cosigner, psbts::NET, edit)?.to_bytes())
}

/// The cosigner's copy of a spend of `kit`, a wallet [`kits_on`] made on `network`: the cosigner's
/// fingerprint and the PSBT bytes it signed; none where the wallet has no cosigner.
pub fn cosigned_on(
    kit: &TestWallet,
    network: Network,
) -> Result<Option<(String, Vec<u8>)>, KitError> {
    let Some(n) = kit.cosigner else {
        return Ok(None);
    };
    let fingerprint = psbts::master_on(n, network)?.fingerprint().to_string();
    Ok(Some((
        fingerprint,
        psbts::cosigned_on(kit, n, network)?.to_bytes(),
    )))
}

/// Test seed `n`'s fingerprint, in hex: the same on every network.
pub fn fingerprint(n: usize) -> Result<String, KitError> {
    Ok(psbts::master(n)?.fingerprint().to_string())
}

/// The MuSig2 wallet's policy.
pub fn musig_policy() -> Result<WalletPolicy, KitError> {
    Ok(psbts::musig_policy()?)
}

/// The MuSig2 wallet's unsigned spend.
pub fn musig_unsigned() -> Result<Vec<u8>, KitError> {
    Ok(psbts::musig_unsigned_psbt()?.to_bytes())
}

/// Test seed `n`'s pass over `psbt` (bytes), a spend of the MuSig2 wallet, as a cosigner's own
/// device makes it: round 1 shares its nonce and keeps the secret in `round`; once every nonce is
/// in, round 2 writes its partial signature from `round`. `seed` is where its nonces are drawn
/// from.
pub fn musig_pass(
    n: usize,
    psbt: &[u8],
    round: &mut Option<faraday_psbt::MusigSession>,
    seed: [u8; 32],
) -> Result<Vec<u8>, KitError> {
    let c = compute();
    let psbt = faraday_psbt::Psbt::parse_bytes(&c, psbt).map_err(|e| KitError(format!("{e:?}")))?;
    Ok(psbts::musig_pass(n, psbt, round, seed)?.to_bytes())
}

/// The passphrase of the test vault.
pub const VAULT_PASSPHRASE: &str = "test vault";

/// A test vault, sealed: one passphrase at the test cost, holding test key 1, an entry, a note
/// and every test wallet.
pub fn test_vault() -> Result<Vec<u8>, KitError> {
    Ok(vault::test_vault()?)
}

/// A vault labelled "Key vault" under the test vault's passphrase holding the key of `words` alone.
pub fn key_vault(words: &str) -> Result<Vec<u8>, KitError> {
    Ok(vault::key_vault(words)?)
}

/// A vault labelled `label` under the test passphrase, its identifier made of `id`, holding what
/// `fill` puts in it, at the test cost; `fill` answers whether all of it went in.
pub fn vault_filled(
    label: &str,
    id: u8,
    fill: impl FnOnce(&mut faraday_keys::vault::OpenVaults, faraday_keys::vault::VaultId) -> bool,
) -> Result<Vec<u8>, KitError> {
    let file = vault::filled_vault(label, VAULT_PASSPHRASE, id, Some(fill))?;
    Ok(vault::at_test_cost(&file)?)
}

/// An empty vault labelled `label` under the test vault's passphrase, its identifier made of `id`.
pub fn empty_vault(label: &str, id: u8) -> Result<Vec<u8>, KitError> {
    Ok(vault::empty_vault(label, id)?)
}

/// A vault labelled "Online" under the test passphrase holding the key of `words`, its record saying
/// it was written on an online computer.
pub fn online_key_vault(words: &str) -> Result<Vec<u8>, KitError> {
    Ok(vault::online_key_vault(words)?)
}

/// A vault labelled `label` under the test passphrase, its identifier made of `id`, that holds codex32
/// string `string` of the key of fingerprint `key`.
pub fn string_vault(label: &str, id: u8, string: &str, key: [u8; 4]) -> Result<Vec<u8>, KitError> {
    use faraday_vault::records::{field, kind};
    let record = faraday_vault::Record::new(kind::CODEX32_SHARE)
        .with(field::CODEX32_STRING, string.as_bytes())
        .with(field::CODEX32_KEY, &key);
    vault_filled(label, id, |store, v| store.insert(v, record).is_some())
}

/// The private keys (PK, KEK, db, PKCS #8 DER) of the Secure Boot records that vault file `file`
/// under the test vault's passphrase holds, for a test that looks for them in memory.
pub fn secure_boot_private(file: &[u8]) -> Result<Vec<Vec<u8>>, KitError> {
    Ok(vault::secure_boot_private(file)?)
}

/// What vault file `file` under the test vault's passphrase keeps of a backup, a line for each
/// record as the file holds it, sorted: `words` (then `+` and the passphrase or extension stored
/// with them, and `, a child` where the record names the key it comes from), `passphrase`, `string`,
/// `share`, `wallet`, `plan` (its answers, then its notes), `gpg` (the fingerprint and the user IDs), `secure boot` (the
/// certificates of PK, KEK and db).
pub fn backup_lines(file: &[u8]) -> Result<Vec<String>, KitError> {
    backup_lines_under(file, VAULT_PASSPHRASE)
}

/// [`backup_lines`] of a vault file under `passphrase`.
pub fn backup_lines_under(file: &[u8], passphrase: &str) -> Result<Vec<String>, KitError> {
    Ok(vault::backup_lines(file, passphrase)?)
}

/// A vault labelled "Wallet vault" under the test vault's passphrase holding the key of `words` and
/// the wallet of `descriptor`.
pub fn wallet_vault(words: &str, descriptor: &str) -> Result<Vec<u8>, KitError> {
    Ok(vault::wallet_vault(words, descriptor)?)
}

/// A vault labelled "Share vault" under the test vault's passphrase holding the key of `words` and a
/// share record for each of `shares`: the wallet's name, the sheet and the wallet's description.
pub fn share_vault(words: &str, shares: &[(&str, &str, &str)]) -> Result<Vec<u8>, KitError> {
    Ok(vault::share_vault(words, shares)?)
}

/// A vault under the test vault's passphrase holding test key 1, the Savings wallet and a backup
/// plan record kept for it, which holds no notes yet.
pub fn savings_vault() -> Result<Vec<u8>, KitError> {
    Ok(vault::savings_vault()?)
}

/// A vault under the test vault's passphrase holding one owner's Secure Boot keys, which no backup
/// flow made here, and nothing else.
pub fn secure_boot_vault() -> Result<Vec<u8>, KitError> {
    Ok(vault::secure_boot_vault()?)
}

/// A vault under the test vault's passphrase holding test key 1, the Spending wallet and a backup
/// plan kept for it, saved before the places kept files: the seed's words file and the wallet's
/// public files go on the stick of files.
pub fn files_plan_vault() -> Result<Vec<u8>, KitError> {
    Ok(vault::files_plan_vault()?)
}

/// A vault under the test vault's passphrase holding test key 1, the Savings wallet and a backup
/// plan kept for it: a split sheet at each of three places, and the files Coldcard and Nunchuk
/// read, as QR pictures, on the stick of files.
pub fn shares_plan_vault() -> Result<Vec<u8>, KitError> {
    Ok(vault::shares_plan_vault()?)
}

/// A vault under the test vault's passphrase holding test key 1, the Spending wallet and a backup
/// plan kept for it: the description as text on a stick at the first of two places, and as a
/// picture with Bitcoin Core's file on one at the second.
pub fn place_files_vault() -> Result<Vec<u8>, KitError> {
    Ok(vault::place_files_vault()?)
}

/// A vault under the test vault's passphrase holding test key 1, the Spending wallet and a backup
/// plan kept for it: the seed's words and the description on a stick at the first of two places, and its SeedQR
/// as a picture on one at the second.
pub fn place_seeds_vault() -> Result<Vec<u8>, KitError> {
    Ok(vault::place_seeds_vault()?)
}

/// A vault under the test vault's passphrase holding test key 1 with a passphrase, that
/// key's wallet and a backup plan kept for it: the words on paper, the description on one stick and the
/// passphrase on another. With it, the passphrase and the key's fingerprint.
pub fn place_passphrase_vault() -> Result<(Vec<u8>, &'static str, String), KitError> {
    let (file, fingerprint) = vault::place_passphrase_vault()?;
    Ok((file, vault::PLACE_PASSPHRASE, fingerprint))
}

/// A vault under the test vault's passphrase holding the two codex32 shares given, the wallet of
/// the key they make and a backup plan kept for it: the first share as text beside the description on
/// one stick, the second as a picture on another.
pub fn place_strings_vault() -> Result<(Vec<u8>, [&'static str; 2]), KitError> {
    Ok((vault::place_strings_vault()?, vault::PLACE_STRINGS))
}

/// A vault under the test vault's passphrase holding test key 1, the Savings wallet and a backup
/// plan kept for it: a share of the description on a stick at each of three places.
pub fn place_shares_vault() -> Result<Vec<u8>, KitError> {
    Ok(vault::place_shares_vault()?)
}

/// Two vaults under the test vault's passphrase: one holds test key 1 and the Savings wallet with
/// its first and last keys swapped, the other only a split backup plan kept for the wallet in its
/// own key order.
pub fn other_order_vaults() -> Result<[Vec<u8>; 2], KitError> {
    Ok(vault::other_order_vaults()?)
}

/// Two vaults under the test vault's passphrase for the Savings wallet: "Plan vault" keeps a plan
/// of it that records the other sealed 99 times; "Savings copy" holds the wallet, an older copy.
pub fn older_copy_vaults() -> Result<[Vec<u8>; 2], KitError> {
    Ok(vault::older_copy_vaults()?)
}

/// A vault under the test vault's passphrase, empty, that Faraday opens read-only (a newer
/// format): no Save is offered for it and a lock closes it as it is.
pub fn read_only_vault() -> Result<Vec<u8>, KitError> {
    Ok(vault::read_only_vault()?)
}

/// A vault under the test vault's passphrase holding test key 1, the Inheritance wallet (a
/// recovery path of 52 560 blocks) and a backup plan record kept for it, which holds no notes yet.
pub fn inheritance_vault() -> Result<Vec<u8>, KitError> {
    Ok(vault::inheritance_vault()?)
}

/// A vault file under `passphrase` whose format is newer than this build writes, which it opens
/// read only.
pub fn newer_format_vault(passphrase: &str) -> Result<Vec<u8>, KitError> {
    Ok(vault::newer_format_vault(passphrase)?)
}

/// A vault file under `passphrase` holding one wallet, titled `title`, whose policy is the text
/// given: one Faraday refuses is an item the vault does not read.
pub fn wallet_text_vault(passphrase: &str, title: &str, policy: &str) -> Result<Vec<u8>, KitError> {
    Ok(vault::wallet_text_vault(passphrase, title, policy)?)
}

/// A vault labelled "Shares vault" under the test vault's passphrase holding one codex32 share
/// record: share A of BIP 93's second vector (the set `name`).
pub fn codex32_share_vault() -> Result<Vec<u8>, KitError> {
    Ok(vault::codex32_share_vault()?)
}

/// A vault under the test vault's passphrase holding `n` entries, each with a one-time code.
pub fn vault_of_codes(n: usize) -> Result<Vec<u8>, KitError> {
    Ok(vault::vault_of_codes(n)?)
}

/// A vault under the test vault's passphrase holding one GPG key, with its revocation kept.
pub fn gpg_vault() -> Result<Vec<u8>, KitError> {
    Ok(vault::gpg_vault()?)
}

/// A GPG key no test vault holds: its armoured public certificate and its paperkey's text.
pub fn gpg_to_restore() -> Result<(Vec<u8>, String), KitError> {
    Ok(vault::gpg_to_restore()?)
}

/// The GPG key [`gpg_vault`] holds: its armoured public certificate and its paperkey's text.
pub fn gpg_held_to_restore() -> Result<(Vec<u8>, String), KitError> {
    Ok(vault::gpg_held_to_restore()?)
}

/// The revocation certificate kept with the GPG key [`gpg_vault`] holds, as the text of its file.
pub fn gpg_held_revocation() -> Result<String, KitError> {
    Ok(vault::gpg_held_revocation()?)
}

/// A vault under the test vault's passphrase holding one GPG key.
pub fn vault_of_gpg() -> Result<Vec<u8>, KitError> {
    Ok(vault::vault_of_gpg()?)
}

/// A Krux encrypted code of `plaintext` (`docs/KEF.md`): version 20 at Krux's lowest count,
/// under `passphrase`, with `id` in its header and a fixed IV, as its envelope's bytes.
///
/// # Errors
///
/// When KEF refuses the passphrase, the id or an empty plaintext.
#[expect(
    clippy::disallowed_methods,
    reason = "test data: a code of a known plaintext, sealed for the tests that open it"
)]
pub fn krux_code(plaintext: &[u8], passphrase: &str, id: &[u8]) -> Result<Vec<u8>, KitError> {
    let how = faraday_kef::Sealing {
        version: 20,
        id,
        count: faraday_kef::COUNT_MIN,
        iv: &[7; 12],
    };
    faraday_kef::seal(
        &compute(),
        passphrase.as_bytes(),
        plaintext,
        &how,
        &mut |_| true,
    )
    .map_err(|e| KitError(format!("{e:?}")))
}

/// What the Krux encrypted code `envelope` holds, opened with `passphrase`.
///
/// # Errors
///
/// When the bytes are no code, or the passphrase does not open it.
#[expect(
    clippy::disallowed_methods,
    reason = "a test's own read of a code the app made"
)]
pub fn krux_code_opened(envelope: &[u8], passphrase: &str) -> Result<Vec<u8>, KitError> {
    let envelope = faraday_kef::unwrap(envelope).map_err(|e| KitError(format!("{e:?}")))?;
    faraday_kef::open(&compute(), passphrase.as_bytes(), &envelope, &mut |_| true)
        .map(|opened| opened.plaintext.to_vec())
        .map_err(|e| KitError(format!("{e:?}")))
}

/// The test EFI image: a minimal PE32+ EFI application for Secure Boot signing, which does
/// nothing if started.
#[must_use]
pub fn test_efi() -> Vec<u8> {
    efi::image()
}
