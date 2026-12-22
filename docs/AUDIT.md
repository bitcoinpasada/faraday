# What is cryptography, and where it lives

**Kind:** Spec
**Open:** the files it cites in main's `faraday-core` are not on next yet and resolve at main's frozen commit (DOC5); its sections about an app screen wait for that feature.

`core/` is Faraday's code. One row per crate
that touches a key, a seed, a signature, a cipher or a passphrase,
saying what it computes, whether that is written in this tree or taken
from a crate, and what it is checked against. For someone deciding what
to read to audit this device, or how far a change reaches.

Code that defines bytes, or answers a question with no screen in it, is a
`core/` crate (`docs/WALLETS.md` §1 rule 5). Key use is one crate,
`core/faraday-keys`: it holds every key in memory and is the only
code that calls the primitive crates' secret-taking functions. The app (the
crates under `app/`), holds handles, public results and the input a person is
typing; §2 says what that means and how `just` holds it. This file says
which crates compute cryptography, which hold keys, which only carry or
display bytes other crates computed, and which never see a key at all.

Three tiers, used through the rest of this file:

- **Computes** — makes, derives, signs, encrypts or decrypts with a key,
  a seed or a passphrase, or turns user entropy into one. The primitive
  crates compute and keep nothing; `faraday-keys` keeps the keys and
  calls them.
- **Hashes** — calls `faraday-crypto`'s SHA-256 for an integrity check (a
  file's checksum, a QR transfer's envelope) and never holds a private
  key or a passphrase.
- **Carries** — holds or renders bytes that a *Computes* crate already
  produced (an address, a fingerprint, a QR code, a descriptor), and
  computes nothing itself.

## 1. Crates that compute cryptography

### `core/`

| Crate | What it computes | Written here, or from a crate | Checked against |
|---|---|---|---|
| `faraday-crypto` | The hash/KDF choke point every other crate calls through, except that the session generator (`faraday-session`'s `random.rs`) uses bitcoin_hashes' SHA-256 (`sha256`, `hmac_sha256`/`512`, `hkdf_sha256_expand`, `pbkdf2_hmac_sha256`/`512`, `blake2b`, `scrypt`); `Secret`, `Pinned` (mlock'd pages; `Send` and `Sync` where its value is, by two `unsafe impl`s, so that a signing job on the worker shares a key through an `Arc`, `docs/KEYS.md` §2) that hold a secret in memory; CRC-32 (UR, PNG, the Starter's GPT). No signing, no curve operations, no random number generator: entropy is handed in by the shell. | SHA-256, HMAC, PBKDF2: RustCrypto crates; BLAKE2b is `blake2`'s block core behind a wrapper of about 25 lines. **scrypt is written here** (one caller, LND's `aezeed`) rather than taken as a crate; HKDF-Expand (RFC 5869) is written here over `hmac`. | `core/faraday-crypto/tests/it/primitives.rs` (HKDF-Expand against RFC 5869's test cases 1 to 3); BLAKE2b against RFC 7693's empty message and CPython's digests, also in `tests/it/primitives.rs`, scrypt against RFC 7914's, inline in `scrypt.rs`. |
| `faraday-selftest` | The start-up self-test, run before any key is accepted: BIP-39 words and seed (PBKDF2-HMAC-SHA512), BIP-32 derivation, a BIP-84 address, ECDSA (RFC 6979) and BIP-340 signing, scrypt and Argon2id, each through the function the product itself calls, with fixed vector keys only. A failure names the check and blocks the app. | Nothing computed here: it calls `faraday-bip`, `faraday-psbt` and `faraday-crypto`. | Its expected values are copied from the vector files the integration tests use (`tools/vectors/bip39/`, `tools/vectors/psbt/rfc6979.txt`, `tools/vectors/kdf/`) and from libsecp256k1's copy of the BIP-340 vectors. |
| `faraday-bip` | BIP-32 keys (wraps `bitcoin::bip32`, so private material never gains `Debug`/`Clone`/a text form), BIP-39 mnemonics, BIP-44/49/84/86 accounts, SLIP-132, BIP-380 descriptor checksums, BIP-85 child mnemonics, SLIP-39 Shamir backup, BIP-327 MuSig2, BIP 93 codex32 (its worksheets, fresh sets and error correction), aezeed and AEZ, BIP-352 silent payments. | Keys/addresses: `bitcoin`'s own `bip32` (external, vetted). **BIP-39, SLIP-39, MuSig2, codex32, aezeed with AEZ and silent payments are written here** — BIP-39: the bip39 crate's word lookup takes a time that follows the words; Faraday's is being made constant time, and the crate is what the tests compare it with. MuSig2: libsecp256k1's MuSig2 is in rust-secp256k1 0.32 and later; bitcoin 0.32, which Faraday uses, is on 0.29, and no miniscript release builds on bitcoin 0.33 yet. The others: no vetted `no_std` crate exists for them on this tree's pin. | `tools/vectors/{bip32,bip39,bip85,bip93,bip129,bip327,bip328,bip352,bip387,bip390,bip392}/`; BIP-39 and seed derivation additionally cross-checked against the `bip39` crate as a dev-dependency (`core/faraday-bip/tests/it/crosscheck.rs`). |
| `faraday-psbt` | PSBT parse/serialise, inspection (amounts, fee, verified change, warnings) from non-secret data only, signing (key derived from the PSBT's own origin data, never a guessed path; deterministic nonces; verifies its own signature before writing it; signs twice to check determinism), BIP-137/BIP-322 message signing, finalisation, and verification of signatures already on a transaction. | Signing itself: `faraday-bip`'s keys, over `bitcoin`'s secp256k1. The PSBT format, inspection and verification logic: written here. | `tools/vectors/psbt/`, `tools/vectors/message/`; wallet fixtures built and checked in `core/faraday-psbt/examples/wallet.rs` / `tests/it/wallet_fixtures.rs`. |
| `faraday-entropy` | Turns user-supplied dice, coin flips, hex, playing cards or camera noise into `RawEntropy` of the right size for a BIP-39 key, with the mistakes real hands make checked for and warned on; mixes two or more sources by hashing: SHA-256 over their 32-byte SHA-256 commitments, concatenated in the order taken, truncated to the strength (`mix.rs`). Seed XOR (`xor.rs`) is a separate paper form. | Written here (bit/face accumulation and packing; no external entropy crate fits a fixed-size, erase-on-drop buffer). | Its own unit tests (no published vectors exist for "pack these dice as entropy" — it is deterministic bit-packing, not a named standard); exercised end to end through `faraday-core/tests/all/keygen.rs`. |

`faraday-bip` also uses private keys: BIP-85 derives from one, MuSig2
signs with one, a silent payments wallet holds its scan key, and
the vanity grinder derives keys while it searches.

### `faraday/` (Faraday's own)

| Crate | What it computes | Written here, or from a crate | Checked against |
|---|---|---|---|
| `faraday-keys` | **Holds and uses keys.** The session's keys (words, passphrase, master key), the open vaults' slot keys and decrypted records, and every operation on them: PSBT, message and BSMS signing, BIP-85, Lightning node keys, silent payments, vanity grinding, key texts and fingerprints, paper forms (Seed XOR, codex32, SLIP-39), a typed SLIP-39 set held for Convert a seed (`slip39_set.rs`: a share at a member index, a new set of the same EMS), the GPG and Secure Boot keys and what is signed with them, TOTP codes, unlocking and sealing a vault and writing KDBX. Seed words become a `Mnemonic` only in its `words` module. A secret leaves only through one of sixteen named reasons (§2). | Written here: the opening of Core Lightning's encrypted hsm_secret (libsodium's secretstream pull over RustCrypto's ChaCha20 and Poly1305, `hsm_secret.rs`, F228); every other operation calls a crate in this section or `core/`. Which key is derived, when, and for what is decided here. | `core/faraday-keys/tests/`: BIP-32/39, BIP-85, BIP-137, BIP-352 and RFC 6238 vectors, a vault end to end; `faraday/faraday-core/tests/` for each flow end to end (among others `bip85.rs`, `lightning.rs`, `gpg.rs`); the primitives' own vectors. |
| `faraday-session` | The session's randomness (`random.rs`, `docs/OWN-RANDOMNESS.md` §2.3): the seed and pool from the shell's answers, a person's own randomness mixed in by SHA-256, the seeds of signing rounds. The rest of the session's owner is §4's. | The session's generator is written here, over bitcoin_hashes' SHA-256 (`faraday_bip::bitcoin::hashes::sha256`). | The F79 area `own-randomness` against §2.3 written out over `hashlib`; `main`'s `faraday/faraday-core/tests/` at the tag until the port names `next`'s. |
| `faraday-vault` | The Faraday vault: one KDBX 4 file under one passphrase. Argon2id stretches the passphrase; SHA-256 and SHA-512 take it and the master seed to the encryption key and the HMAC keys as KeePass specifies; ChaCha20 (RFC 8439) is the cipher and the inner stream, and a file a KeePass app saved may also be AES-256-CBC (read only); HMAC-SHA-256 holds the header and each block of the stream. | Argon2id, ChaCha20, AES-CBC (read only), SHA-256, SHA-512, HMAC: RustCrypto crates. TOTP codes (RFC 6238, `totp.rs`) are HMAC over SHA-1, SHA-256 or SHA-512 from `hmac`, `sha1` and `sha2`. The KDBX reader and writer (the part of KDBX 4 Faraday uses), the key schedule over those primitives and the TOTP code derivation: written here. | `core/faraday-vault/tests/it/vectors.rs` against `tools/vectors/vault/`; `tools/vault/open.py` reads the same vectors with pykeepass, a KDBX implementation Faraday did not write (`core/faraday-vault/tests/it/open_py.rs`). |
| `faraday-pgp` | Version-4 OpenPGP packets for one key shape (Ed25519 certification + Ed25519 signing subkey): self-signatures, the subkey's back-signature, detached signatures over SHA-256/512, a revocation certificate and its `.rev` file, a `paperkey`-format export and its reading back, the reader of public armour that decides what Faraday calls a public file (every packet read to its exact end), and a key restored from its paperkey and certificate, every signature of the key's made again and compared byte for byte. | Ed25519: `ed25519-dalek`. SHA-1 (fingerprints only, not signatures), SHA-256/512: `sha1`/`sha2`. The packet format: written here. | `core/faraday-pgp/tests/it/gnupg.rs`: every packet judged by `gpg` 2.4 (imports, verifies including signatures whose r or s starts with a zero byte, rejects other data, takes the revocation, sees a key expire and be renewed, refuses a `.rev` file until its colon is removed) and, in `tests/it/paperkey.rs`, by `paperkey` 1.6 (it restores Faraday's lines to Faraday's secret key, seeds with leading zero bytes); `tests/it/read.rs` and the `pgp_armor` fuzz target for the reader; `tests/it/paperkey.rs` for a key restored from its paperkey and certificate (`docs/GPG-PAPERKEY.md` §8: paperkey's text and raw forms read as paperkey reads them, the same lines refused, paperkey's restore of Faraday's lines, GnuPG's keys refused by algorithm, shape and passphrase, certificates merged, revoked and certified by GnuPG), with the `pgp_paperkey` and `pgp_restore` fuzz targets. |
| `faraday-kef` | Krux's encrypted code (KEF, `docs/KEF.md`): all twelve versions sealed and opened under a key PBKDF2 makes from a passphrase, id and count, with the format's own checks and padding and a limit on what inflates. | AES-256, CBC, CTR and GCM: `aes`, `cbc`, `ctr`, `aes-gcm`; SHA-256 and HMAC: `sha2`, `hmac` through `faraday-crypto`; deflate: `miniz_oxide`. The envelope, the version table, the checks, base43 and PBKDF2's stoppable loop: written here. | `core/faraday-kef/tests/it/kef.rs`: Krux's own test data for versions 5, 15 and 20 (`tools/vectors/kef/`), codes Krux's code made in all twelve versions opened, versions 20 and 5 written as Krux writes them, and the refusals Krux makes; the `kef` fuzz target. Krux's `kef.py` is run against it in the `kef` cross-check area for all twelve versions, and no device is. |
| `faraday-ots` | OpenTimestamps proofs (`.ots`, `docs/decisions/F230.md`): reads a proof and follows every path of its operations from the file's hash to its attestations, and checks a Bitcoin attestation against an 80-byte block header whose hash meets its own target. A path counts only through SHA-256 and RIPEMD-160; SHA-1 and Keccak-256 paths are named and not counted. Holds no secrets. | SHA-256 through `faraday-crypto`; SHA-1, RIPEMD-160 and Keccak-256: `sha1`, `ripemd`, `sha3`. The proof's reader and the walk of its operations: written here. | `core/faraday-ots/tests/it/ots.rs`: the example proofs of the OpenTimestamps client (`tools/vectors/opentimestamps/`) with the headers of the blocks they name, proofs built here for each operation and each refusal, and the `ots` fuzz target with its sweep. No cross-check run reads them with python-opentimestamps yet. |
| `faraday-sqlite` | A SQLite database file read, never written (`docs/decisions/F229.md`): the header, the schema and the table b-tree with its interior, leaf and overflow pages, varints and records, of the part Bitcoin Core writes, in the rollback-journal form. It is not cryptography and holds no secrets. | No library: the reader is Faraday's own, since the one library is SQLite's C code, which would enter the app under `unsafe` calls. | `core/faraday-sqlite/tests/it/`: databases SQLite itself made, at every page size, with overflow pages and deleted rows, the refusals, and a mutation sweep of one that holds each kind of page. SQLite is run against it in the `sqlite` cross-check area, and `faraday/fuzz/fuzz_targets/sqlite.rs` fuzzes it. |
| `faraday-sb` | An owner's PK, KEK and db as RSA-2048 keys with self-signed X.509 certificates, EFI signature lists, signed `.auth` updates, Authenticode signatures over `BOOTX64.EFI`, and checking one against a db certificate. | RSA-2048 (**pinned to `0.10.0-rc.18`, a pre-1.0 release candidate — noted in `docs/deps/rsa.md`**): the `rsa` crate. The RNG `rsa` draws from is a **ChaCha20 keystream written here** (`rng.rs`) over the caller's own seed, implementing `rand_core`'s trait. From `rsa`: key generation, PKCS #1 v1.5 signing and verifying with SHA-256, and PKCS #8 and SubjectPublicKeyInfo encoding of the keys; `sha2` for the digests. From `x509-cert` (RustCrypto): the self-signed X.509 certificate through its `CertificateBuilder`, signing through `rsa`'s `pkcs1v15::SigningKey` (`x509.rs`), and the certificate's reading; from `der`: the types the CMS structures are written and read as (`cms.rs`). Written here: the CMS SignedData and signer info, the EFI signature lists and `.auth` files (`efi.rs`), and the Authenticode image hash, signature and check (`pe.rs`). | `core/faraday-sb/tests/it/judged.rs`: every certificate and `.auth`'s PKCS #7 judged by `openssl`; signed images checked by `sbverify`. |

## 2. The key boundary

`docs/KEYS.md` is the spec and its "as built" sections the record. What an
auditor can state from it:

- **Every key in memory is in `faraday-keys`.** The session's keys and
  the open vaults' records sit in private fields of `Keys` and
  `OpenVaults`. The app addresses a key by its place and a record by
  its vault and index, and reads public values: a key's `KeyInfo`
  (fingerprint, label, word count, share), a record's public fields
  (`vault::SECRET_FIELDS` lists the secret ones).
- **A secret leaves through sixteen named reasons** (`session::Reveal`):
  the words, the passphrase, a SeedQR, copy by hand, a paper form, a
  BIP-85 child, a Lightning node key, a GPG paperkey, a vault entry (into
  a form, onto the screen or into a record), an unprotected file to the
  Outbox, the backup flow writing to a stick, and on Explore, each behind
  its eye, a key's master seed, an extended private key and an address's
  private key (F125), a seed's entropy sealed as a Krux encrypted code, and
  a vault record's secret field lent for drawing with no copy (`VaultLent`). The vault entry, the file and the stick name the
  part they carry (`Part`: words, passphrase, SeedQR picture, password,
  TOTP secret, note, entry notes, revocation certificate, scan key, node
  key, a key file Faraday made for a vault). A secret that leaves is lent (`Revealed`) or held (`Held`): not
  `Clone`, not `Debug`, wiped on drop. Each function that takes a reason refuses one that is not its
  own (`tools/lint-leak-reveals.py` fails on one that never reads it).
- **Types that hold a secret are opaque outside the crate:** the silent
  payments `Receiver`, a Lightning `Node`, a key made from fresh entropy
  (`MadeKey`), and
  faraday-psbt's `MusigSession`. Each gives public values, and its secret
  leaves only through a method that takes a reason.
- **What the app may hold** is the input a person is giving, until
  it is handed in (KEYS §2): typed words and passphrases, a scanned
  SeedQR, a vault passphrase while it is typed, dice and other entropy,
  an Inbox file that is a secret. It holds them in `Zeroizing` buffers
  and hands them to `Keys`; it can derive nothing from them.
- **`just` holds it.** clippy's `disallowed-types` and `disallowed-methods` (each layer's `clippy.toml`, the entries marked "key boundary",
  kept alike by `tools/clippy.py`) refuse, outside `faraday-keys`, a key or seed in hand (`MasterKey`,
  `SecretKey`, `Xpriv`, `to_seed` and the rest), seed words made into a
  `Mnemonic`, the primitive crates' secret-taking functions, and a held
  secret taken out of its guard outside one named site (a GPG paperkey
  drawn while held). Exempt: the primitive crates, tests, examples, fuzz
  targets, the snapshot root and `tools/` (never shipped).
  `tools/lint-keys-tests.sh` fails when a shipped binary turns on
  faraday-keys' `master-for-tests` feature (`Keys::master_for_tests`) or
  faraday-kernel's `testkit`. Rules 1 to 3 of `lint-secrets` refuse
  printing and `Debug` of secret types in every crate under `core/`,
  `app/`, `kit/` and `runtime/`.

To audit key use, read `core/faraday-keys` and the primitive crates of
§1, then the `Reveal` list and every call that names a reason
(`grep -rn "Reveal::" app core`).

## 3. In-house algorithms, named

The highest-leverage single fact for an auditor: everything above marked
"written here" rather than "from a crate". In four lists, one for each
reason: Faraday's own specification, no established implementation
exists, one exists but does not fit the key rules, and only the part
used is written:

<!-- crypto-manifest: begin §3 -->
**Faraday's own specification** (5)

- BIP-39 entry and display: words typed by pinyin, zhuyin, kana or hangul, the last word's candidates, the explorer's view of the checksum (`faraday-bip::bip39`)
- Dice, coin, card, hex and camera entropy accumulation and packing, and the mix of sources (`faraday-entropy`)
- The session's random generator: its seed and pool, and the mixing of a person's own randomness (`faraday-session::random`)
- PSBT inspection, signing orchestration and verification logic (`faraday-psbt`)
- The choice among a script's satisfactions by real signature size (`faraday-psbt::finalize`)

**No established implementation exists** (19)

- BIP-327 MuSig2, with BIP-328 and BIP-390 (`faraday-bip::musig`)
- OpenTimestamps proof reader and walk (`faraday-ots`)
- AEZ v5 and aezeed, with aezeed's CRC-32C (`faraday-bip::aez`, `faraday-bip::aezeed`)
- libsodium's crypto_secretstream_xchacha20poly1305 pull of one message (`faraday-keys::hsm_secret`)
- Bitcoin Core's key from a passphrase and the opening of its encrypted keys (`faraday-keys::core_wallet`)
- BIP-352 silent payments (`faraday-bip::silent`)
- The PSBT version 2 reader (`faraday-psbt::v2`)
- BIP-322 "simple" message signatures (`faraday-psbt::message`)
- The QR encoder, a port of Nayuki's `qrcodegen`, with its GF(256) and Reed-Solomon (`faraday-codec::qr`) (carries)
- BC-UR, with its CBOR (`faraday-codec::ur`, `faraday-codec::cbor`) (carries)
- CRC-32 (`faraday-crypto::crc32`) (carries)
- BBQr (`faraday-qr::bbqr`) (carries)
- SeedQR (`faraday-codec::seedqr`) (carries)
- SLIP-39 Shamir backup (`faraday-bip::slip39`)
- FAT16 and FAT32, read and written (`faraday-fat`) (carries)
- CMS SignedData, Authenticode's image hash and signature, EFI signature lists and `.auth` files (`faraday-sb`)
- The FAT32 formatter for the Starter's data partition (`faraday-fat::format`) (carries)
- GPT and MBR tables, read and rewritten (`faraday-boot::table`) (carries)
- The PDF writer (`faraday-paper::pdf`) (carries)

**One exists but does not fit the key rules** (5)

- BIP-39 mnemonics: entropy to words and back, the checksum, a word's place in its list (`faraday-bip::bip39`): bip39 2.2.2 finds a word by a binary search or a scan that stops at it (`find_word`) and packs entropy with a branch on each bit (`from_entropy_in`), so the time it takes follows the secret words
- The BIP-39 seed, PBKDF2-HMAC-SHA512 over the sentence through `faraday-crypto` (`faraday-bip::bip39`): bip39's `to_seed` returns the seed as a plain `[u8; 64]`, and its own PBKDF2 leaves its HMAC state unwiped (bip39 2.2.2's `src/pbkdf2.rs`)
- scrypt (`faraday-crypto::scrypt`): scrypt 0.12.0 frees its passphrase-derived working buffers (`b`, `v`, `t`) without wiping them
- The PNG writer, with zlib's stored blocks (`faraday-codec::png`) (carries): png 0.18.1 needs `std`, which `faraday-codec` does not have, and does not wipe a picture's rows
- BIP 93 codex32 (`faraday-bip::codex32`): codex32 0.1.0 holds the seed in a `String` that is `Clone` and `Debug` and never wiped, which `tools/lint-secrets.sh` refuses, and needs `std`, which `faraday-bip` does not have

**Only the part used is written** (9)

- The JSON visitor that refuses a key named twice and counts depth (`faraday-bip::json`)
- A 32-byte hash reduced modulo the curve order, without a branch (`faraday-bip::musig`)
- KEF: the envelope, the version table, padding, the two SHA-256 checks and base43 (`faraday-codec::kef`, `faraday-kef`), and PBKDF2's loop over HMAC-SHA-256 for one block, with a cancel check (`faraday-crypto::hash`)
- Seed XOR (`faraday-entropy::xor`)
- The TOML tree inside a vault: duplicates, limits and the names of `docs/VAULT.md` (`faraday-vault::contents`)
- The KDBX 4 container a file vault is: header, VariantDictionary, HMAC block stream, inner header and gzip framing (`faraday-vault::kdbx`)
- TOTP code derivation (`faraday-vault::totp`)
- OpenPGP v4 packets for one key shape, the armour's CRC-24, and the paperkey format (`faraday-pgp`)
- The form of a version 4 UUID (`faraday-boot::table`) (carries)
<!-- crypto-manifest: end §3 -->

The lists are generated from the manifest of cryptographic actions
(`docs/crypto/actions.toml`, each action's `implementation.written_here`
pieces) by `docs/crypto/gen.py`, and are never edited by hand. The four
reasons and each piece's decision are in `docs/STANDARDS.md` §10. Each is checked
against a published vector set, a library or tool Faraday did not
write, a second implementation Faraday's own authors wrote in Python
(not checked against an outside source: `tools/crosscheck/README.md`,
"Others' code and Faraday's second version", F160, F177, F179),
or (BLAKE2b, scrypt) the RFC's own test vectors — see the "Checked
against" column above. Most implement a named, published
algorithm or file format; the vault container, the session's random
generator and the card, camera and mix
entropy procedures are of Faraday's own specification, listed for
outside review in `docs/STANDARDS.md` §7.

## 4. Crates that touch cryptographic bytes but compute none

| Crate | What it does with the bytes |
|---|---|
| `faraday-dice` | Faraday Demo's dice roller: maps bytes the session's generator gives to faces. Computes nothing on them. |
| `faraday-vault-contents` | A vault's page: the files a backup stick and the Outbox get for a key, its words as one line and its SeedQR as a picture, from the secrets `faraday-keys` lends; writes them to a stick's FAT through `faraday-fat`. Computes nothing on them. |
| `faraday-secrets` | The secret sheet: a secret the person holds "save without encryption" for goes to the Outbox, marked with the digest of its bytes the hold covers. Computes nothing else. |
| `faraday-scan-part` | What a scan, paste or file reads as: a seed, a private key or another secret is recognised (through `faraday-intake` and `faraday-keys`) and refused where no secret is taken. Computes nothing on it. |
| `faraday-codec` | QR/UR encoding and decoding, classification, PNG. Calls `faraday-crypto::sha256` only for SeedQR's own integrity check; never holds a private key. |
| `faraday-qr` | BBQr, numbered text parts, the Faraday file envelope, the UR registry's key/wallet types. Calls `sha256` to check an envelope's declared hash against its data; computes no key material. |
| `faraday-draw` | Layout engine and renderer. Takes `faraday-bip`/`faraday-codec` types (a fingerprint, an address, a QR code) to draw; never computes one. |
| `faraday-port` | The one contract between the application and the adapters: events in, effects out, the frame out (`docs/spec/02-port.md`). Carries what the app hands an adapter to write or show; computes nothing on it. |
| `faraday-text` | `Text`, heap text that wipes its whole buffer when it grows, is cleared or is dropped, and `Num`, a number written on the stack. Its one dependency is `zeroize`. | Written here (a byte buffer that only `&str` and `char` are written into). | Its own tests. |
| `faraday-payload` | The Starter's image list and decoder: reads the release's `IMAGES` list, checks an image's `.xz` SHA-256 against its line before a byte is written, decompresses it as a stream (`lzma-rust2`'s xz decoder, which checks xz's own CRCs), and succeeds only if what was written has the list's size and SHA-256. The *Hashes* tier: no key, no signature. |
| `faraday-window` | The desktop app's window adapter: answers the app's request for randomness with 32 bytes of the operating system's generator (`getrandom`), and computes nothing with them. |
| `faraday-starter` | The Starter's composite: its pages, with the online composite (`faraday-online`) for Transfer and Learn. It computes nothing. What `main`'s Starter did beyond it is the operating-system adapter's (`faraday-os-adapter`, §5): it writes images, checking an image's SHA-256 against the release's list through `faraday-payload` before a byte is written and the written stick's against it after, and it reads a BitLocker recovery key (`windows/bitlocker.rs`, `recovery_key`), taking only eight groups of six digits and holding it in a `SecretText`, which wipes when dropped, until it is handed on. The sheet that prints the key is not built, and the crypto manifest's `starter-recovery-key` action still names `main`'s `RecoveryKey::parse` and tests in its `on_main` table until the shape check's function is in the inventory it checks against. |
| `faraday-intake` | Reads every scan, paste and file first: whether it is a seed (SeedQR, CompactSeedQR and whether its bytes are also text, words, checked through `faraday-bip`) or another secret (`secret_text`, and `holds_secret` for text that should hold public keys alone), a codex32 string's header (through `Codex32`'s accessors, the whole string checked), a key expression's network, text as an address, and what a transfer becomes. Holds what it reads in `Zeroizing` buffers until it is handed on; computes no key. An app crate that calls a codec or bip reader itself is counted by `lint-layers` rule INTAKE (`tools/lint-layers-intake.json`; counts only fall). |
| `faraday-core-wallet` | A Bitcoin Core descriptor wallet's records, read from a `wallet.dat` through `faraday-sqlite` (`docs/decisions/F229.md`): descriptors, keys and encrypted keys, and the master key's record. Calls `faraday-crypto::sha256` for each descriptor's id, checked against the record's key; opens no key: the private and encrypted keys go to `faraday-keys`' `core_wallet` checks. |
| `faraday-spend` | The spend flow: reads a MuSig2 participant's public key and an input's x-only output key through `faraday-bip`'s re-export of `secp256k1` (`XOnlyPublicKey::from_slice` in `spend.rs`, which checks the point is on the curve) to tell whether the aggregate signature `faraday-psbt` verified is on that input. Holds no private key, signs nothing and has no primitive crate of its own; the signing is `faraday-keys`'. |
| `faraday-addresses` | The address lists and the address explorer: a wallet's receive and change addresses from its public keys, through `faraday-bip`'s re-export of `secp256k1` in a verification-only context (`list.rs`, `look.rs`; `explore/make.rs`'s Taproot address tweaks the public key). Holds no private key; the derivation is `rust-bitcoin`'s and `secp256k1`'s. |
| `faraday-kernel` | The signed amounts (`shared/vaults/amounts.rs`): the SHA-256 of each signed transaction's unsigned form, through `faraday-bip`'s re-export of `bitcoin_hashes`, as the key its stated amounts are kept under, so the same transaction stating other amounts is refused. Not secret; computes no key. |

## 5. Crates with no cryptographic involvement

`faraday-fat` (FAT16/32), `faraday-disk` (the unprivileged disk process),
`faraday-grant` (the `CAP_CHOWN` helper), `faraday-files` (the Place
trait, the pipe protocol), `faraday-storage` (Inbox/Outbox, PDFs),
`faraday-scanner` (camera frames), `faraday-strings` (the words on
screen), `faraday-plan` (the backup plan: what each place keeps, the
checklist, its codex32 and text forms), `faraday-boot` (the release string the Starter reads a
stick's version by, and the tables the Starter writes to make a stick or a Pi card: §3's GPT and MBR tables and version 4 UUIDs over bytes the caller draws, with `faraday-crypto`'s CRC-32), the kit (`faraday-tokens`, `faraday-atoms`, `faraday-molecules`,
`faraday-organisms`, `faraday-templates`, `faraday-draw`'s drawing beyond §4's row),
`faraday-guide` (Learn pages), the runtime (`faraday-runtime`), every adapter but the
window's (`faraday-camera`, `faraday-v4l2`, `faraday-mediafoundation`, `faraday-desktop-adapter`,
`faraday-os-adapter`, `faraday-stick-adapter`), the roots (`faraday-demo`, `faraday-stick`,
`faraday-snapshot`, `faraday-starter-shell`), and the dev tools (`faraday-testkit`,
`faraday-fontbake`, `costs-lint`). The snapshot root and the testkit build the test
keys and wallets they render and write, and ship in nothing.
These matter to the trust model (`docs/SECURITY-MODEL.md`: privilege separation,
untrusted input, the stick rule) but never see a key, a seed or a
passphrase; that is a property of the process boundaries, not of
anything in this file.

## 6. The dependency chain

```
external, vetted crates (RustCrypto: sha2, hmac, pbkdf2, argon2,
chacha20(poly1305); ed25519-dalek; rsa; bitcoin's secp256k1; rqrr)
        │
        ▼
   faraday-crypto            (the hash/KDF choke point; scrypt written here)
        │
   ┌────┴─────┐
   ▼          ▼
faraday-bip   faraday-entropy     (BIP-32/39/44.., in-house BIP-39/SLIP-39/MuSig2/codex32)
   │
   ├──────────┬───────────┬──────────┐
   ▼          ▼           ▼          ▼
faraday-psbt  faraday-vault  faraday-codec
   │          │           │
   │      faraday-pgp     │     (Faraday's own: HKDF, OpenPGP, X.509/Authenticode)
   │      faraday-sb      │
   │          │           │
   └──────────┴─────┬─────┘
                     ▼
              faraday-keys               (every key held and used; the reveals)
                     │
                     ▼
              the app (app/)             (flows and wording; handles and public results)
                     │
                     ▼
   the kit, the runtime, the adapters, the roots   (drawing, input, storage; zero cryptography)
```

A change below the first horizontal line can change what a key, a
signature or a ciphertext *is*. A change in `faraday-keys` can change
which key signs, and when and why a secret leaves. A change in
the app, the kit, the runtime, an adapter or a root can change what the person sees
and when, and which handle and reason it passes to `faraday-keys`, never
the bytes underneath it.

## 7. The external dependency layer

Every crate named "from a crate" above is pinned in `Cargo.lock` and
carries its own note under `docs/deps/` (why it was chosen, what it
replaces or what it is pinned against): `argon2.md`, `chacha20.md`,
`ed25519-dalek.md`, `hmac.md`, `pbkdf2.md`,
`rand_core.md`, `rsa.md`, `sha1.md`, `sha2.md`, `sha3.md`, `keccak.md`, `ripemd.md`, `subtle.md`, `getrandom.md`,
`zeroize.md`, `rqrr.md`, `miniscript.md`, plus non-cryptographic
build/platform deps (`cc.md`, `libc.md`,
`windows-sys.md`, `miniz_oxide.md`, `lzma-rust2.md`), and `bitcoin.md`. `deny.toml`
(advisories, licences, duplicate and source checks) and `cargo vet --locked` run in
`just lint`; `supply-chain/` holds cargo vet's files, and `docs/deps/README.md` says what
trust, an imported audit and an exemption each mean there (F71).

## 8. Reading a change

A diff under `core/faraday-crypto`, `faraday-bip`, `faraday-psbt`,
`faraday-entropy`, or `core/faraday-vault`, `faraday-pgp`, `faraday-sb`
or `faraday-keys`, can change cryptographic output and
needs §1 and §3's scrutiny:
re-run the vectors named above, and for anything marked "written here",
read the diff against the standard it implements, not just against its
own tests.

A diff in `faraday-keys` that adds a `Reveal` variant or `Part`, a public
function returning a secret, or a public field on a type that holds one,
widens the boundary: read it against §2.

A diff under `faraday-codec`/`faraday-qr` that stays inside existing
functions needs only an integrity-check read (§4); a new function there
that starts touching a key would move it into §1 and this file would be
wrong until updated.

A diff under `app/`, `kit/`, `runtime/`, `adapters/`, `roots/` or anything in §5
changes a screen, a flow or a process boundary, never a cryptographic
result, unless it changes which handle, input or reason it passes to
`faraday-keys`: worth noticing, since that is the one way a "flows only"
change can matter here. A diff that changes `tools/lint-secrets.sh` rule
4's patterns or exemptions changes what `just` holds, and is read as a
change to the boundary.
