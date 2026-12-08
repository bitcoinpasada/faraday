# The key boundary: how it was built

**Kind:** History

Moved from `docs/KEYS.md` §4, where it was the steps that built `faraday-keys` on `main`. It
names `main`'s crates (faraday-core, the shells) as they were. What still binds is in
`docs/KEYS.md`: §2 says what the boundary is, §4 what holds it, and §4.2 its stated limits.

## The steps

What each step built:

### Step 2 as built

- `faraday-keys` has `session`: `Keys` (the store, with the network and the
  demo's public seeds), `KeyInfo` and `KeyId`, `Reveal` and `Revealed`.
  `Key`'s fields are private to that module.
- faraday-core's `Session` holds `wallets` and `keys: Keys`, since the
  wallets and the keys share one network. Callers address a key by its
  place in the store, as before.
- `Reveal` had eleven variants (fourteen since F125, §2); `OutboxFile`, `BackupStick` and
  `VaultEntry` carry `Part` (the words or the passphrase). A SeedQR
  picture, a paper form, a Lightning key, a BIP-85 child, a vanity find and
  a vault key record are operations of `Keys`, since they cost and take a
  token.
- Until the wallet kinds' derivation tables move in (step 4),
  `Keys::with_master` and `Keys::public_text` hand a key's master key to a
  closure that returns public text. Tests reach it through
  `Keys::master_for_tests` (feature `master-for-tests`, which
  `tools/lint-keys-tests.sh` keeps out of every shipped binary).

### Step 3a as built

Step 3 is two commits. 3a moves where the open vault is kept and how it
is opened and sealed; nothing else changes. 3b narrows what faraday-core
can read.

- **The store.** `faraday-keys::vault::OpenVaults<R>` holds, for each open
  vault, its `Opened` (the slot key), the file the other slots are copied
  from, and its records. faraday-core holds it as `Vaults::store`, beside
  `Vaults::open`, which keeps what the screens say of each vault (name,
  changes, skip, header) and its `VaultId`. They are made and closed
  together (`Vaults::close`, `Vaults::close_all`).
  - It is a sibling of `Keys`, not a field of it, because the records'
    type is faraday-core's `VaultRecords`: the records with the wallet
    descriptions read from them (`Described`), which need faraday-core's
    wallet code. `OpenVaults` is generic over any type that reads as
    `Contents` and is made from it. Held in `Vaults`, a record is read
    through `self.vaults.store` while another field of `self` is in use.
- **Functions of faraday-keys.**
  - `OpenVaults::unlock` (Costs an Argon2id run; keeps the slot and
    returns the `VaultId` and the public header), `sealed`, `close`,
    `clear`.
  - `load_from_vault` and `load_key_record`, which add key records to
    `Keys`, and `passphrase_kept_for`, now theirs.
  - `vault::create`, `vault::measure`, `vault::write_kdbx` (encrypted
    bytes), `seed_of` and `sheet_parts`.
- **Temporary.** `OpenVaults::vault_records` and `vault_records_mut` lent
  the records to faraday-core's reads and edits. Step 3b removed them.
- The slot key is private to `vault`, as before.

### Step 3b as built

faraday-core sees an open vault's public fields and nothing else.

- **The table.** `vault::SECRET_FIELDS` lists the secret fields by record
  type and number, and `vault::is_secret` reads it; everything it does
  not list is public. Secret: a KEY's payload and passphrase, a
  PASSPHRASE's passphrase, a NOTE's text, an ENTRY's password, TOTP
  secret and notes, a ROUND's state, a GPG
  record's two seeds and its revocation certificate, a SECURE_BOOT
  record's three private keys. The revocation certificate is secret
  because whoever has it can revoke the key (F32; owner, 2026-10-21):
  `gpg_keep_revocation` makes and keeps it inside the store,
  `gpg_revocation_file` and `gpg_new_revocation_file` give the `.rev`
  file only as a held value for `Reveal::OutboxFile(Part::Revocation)`,
  and `gpg_revocation_kept_at` gives the date it was made.
- **Reading.** `OpenVaults::records(id)` gives `Records`, whose records are
  `RecordView`s: `kind()`, `public`, `public_text`, `public_all`, `has`,
  `len`, `loads_at_unlock`, `keys_checked`, `size`. `public` is `None` for a secret field.
  `OpenVaults::version(id)` counts the edits of a vault.
- **Revealing.** `OpenVaults::reveal(c, id, record, field, why)` lends a
  secret field as a `Revealed`, for a `Reveal` whose `Part` names it
  (`Password`, `Totp`, `Note`, `EntryNotes`, `Passphrase`, `Words`); a key
  record's words are written out from its payload (it costs a parse).
  `words_of` gives the words as a held `Mnemonic` for the words on screen, a
  SeedQR, a file or a stick,
  `gpg_paperkey` the paperkey text, `totp` the code and account of an
  entry, `kdbx_job` a vault of one entry for a KeePass app, written by `KdbxJob::run`.
- **Operations by record.** `load_from_vault`, `load_key_record`,
  `load_key_with_passphrase`, `same_words`, `stores_passphrase_of`,
  `passphrase_record_is`, `holds_session_words`, `word_count` and
  `words_id` (worked out once per change, inside the store),
  `sb_enrolment`, `sb_sign_image`, the GPG
  certificate, kept revocation, revocation files and signature, and the
  free functions `key_record_id`, `key_identity`, `key_account`,
  `gpg_facts` and `gpg_revocation_kept_at`. faraday-core keeps the caches of those it already kept
  (`Vaults::fingerprints`, `Vaults::accounts`) and asks for them by
  `key_record_id`.
- **Editing.** `insert`, `insert_at`, `replace`, `remove`, `remove_where`,
  `set_public`, `set_public_all`, `set_public_all_in`, `set_secret`,
  `set_fields` (a form), `set_loads_at_unlock`, `set_keys_checked`, `copy_record` and `stage`
  (a copy of a record that waits to go into a vault as a `Staged`,
  readable by `view()` and nothing else), `fits`. A secret field is
  written only from input the caller holds, or copied inside the crate.
- **The cache.** `OpenVaults` is no longer generic. faraday-core keeps the
  wallet descriptions read from the public view in `OpenVault::read`, one
  per open vault, with the version they were read at. `Vaults::store` is
  private: `Vaults::store()` reads, and `Vaults::edit(id, change)` is the
  one way the records change, and drops the cache. Every lookup checks the
  version in a debug build;
  `a_wallet_record_changed_in_an_open_vault_shows_as_it_now_is` changes
  the records to test it. Word counts and words' ids are facts the store
  works out and drops on every edit.
- **Left in faraday-core.** A `Record` it builds from input it holds (a
  typed password, a wallet description); and a key record's words,
  handed as a held `Mnemonic` to the SeedQR, the stick file and the
  screen. (A key made from fresh entropy and a ROUND record's
  `CarrySection` were left here too; step 4a moved them in.)
- **Tests.** Tests read records through the same views; those that need a
  raw record read it through `contents_for_tests`, behind
  `master-for-tests`.

### Step 4a as built

Step 4a closes §4.1's public types. Each type that holds a secret is
now opaque: its secret is in a private field, it is neither `Clone` nor
`Debug`, and the secret leaves only through a method that names a
`Reveal` reason.

- **Silent payments.** `silent::Receiver` wraps BIP-352's receiver.
  Public: `network`, `scan_public_key`, `spend_public_key`, `address`,
  `payments_in`. The scan key leaves through `scan_key(why)`, for
  `VaultEntry` or `OutboxFile` of `Part::ScanKey`.
- **Lightning.** `lightning::Node` gives `public` and `birthday`; the
  private key leaves as hex through `private_hex(why)`, for
  `LightningKey` (on screen), or `VaultEntry` or `OutboxFile` of
  `Part::NodeKey`. `Keys::lightning_node` returns the node itself. A Core Lightning hsm_secret gives the same `Node` (`hsm_secret::node_from_file`, `hsm_node::node_from_words`, `hsm_secret::node_from_secret`).
- **Keys made from fresh entropy.** `gpg::create` and
  `secure_boot::create` make the key and the record every vault of the
  plan takes, as a `vault::MadeKey`: its public fields through `view()`,
  a copy into each vault made inside the crate (`IntoRecord for
  &MadeKey`). They return the public parts beside it: the GPG facts and
  certificate, the owner GUID and the enrolment
  files. `gpg::Key`, `secure_boot::Keys` and `Pair` are the crate's own,
  with every function that takes them.
- **`wallet_seed_bases`.** `Keys::words_record_id` (a hash) and
  `Keys::words_identity` (a PBKDF2) give the id and identity a vault
  record of a key's words alone would have, and faraday-core keeps the
  identity in the vault's cache by that id, as it does a record's. No
  record of the words leaves; `words_record` is gone.
- **`MusigSession`** (faraday-psbt) was already opaque: its secret
  nonces are private fields.

### Step 4b as built

- **`faraday_keys::words`** is where seed words become a `Mnemonic`:
  `from_indices`, `parse`, `from_entropy`, `from_seedqr_digits`,
  `from_compact_seedqr`, and `slip39_split` for fresh entropy made into
  SLIP-39 shares. faraday-core holds what comes back as input in hand
  (§2): to check it, show it for writing down, or hand it to `Keys`. It
  cannot derive a key from one: `to_seed` and the master key are refused
  to it.
- **The master-key test helpers** (`NewKind::key_text`,
  `key_text_account`, `key_text_at`) left `create.rs`. Tests use
  `testkit::KindText` over `Keys::master_for_tests`.
- **A WIF private key** pasted is told by `identity::is_wif`.
- **`IntoRecord`** gives a record's `size`, so faraday-core never takes a
  held record out of its guard to measure it.
- **The testkit was in the desktop app.** The desktop shell turned on
  faraday-core's `testkit` feature for one constant, the network it
  starts on. It names the network itself now, takes the testkit only in
  its tests, and `tools/lint-keys-tests.sh` fails when a shipped binary
  turns the feature on.
- **A secret type derives no `Clone`, `PartialEq` or `Debug` and has no
  `Display`.** A copy is a function of the type (`duplicate`), a comparison
  one that does not branch on the bytes, a `Debug` one that prints a
  redaction. costs-lint's secret-types check finds a secret type by what it
  holds, and rule 3 holds a file that uses one; `clippy.toml` in the
  secret-holding `core/` crates refuses `clone`, `to_string` and `to_owned`
  where a file turns it on (SECRET-LEAKS §6).
- **The lint.** Clippy refuses, outside faraday-keys, with the
  `disallowed-types` and `disallowed-methods` entries marked "key
  boundary" in each layer's `clippy.toml` (`app/clippy.toml`,
  `kit/clippy.toml` and the others; each names the function or type by
  its path, so a re-export or a `use` list is refused as the path is):
  - (a) a key or seed in hand: `MasterKey`, `SecretKey`, `Xpriv`,
    `Keypair`, `PrivateKey`, `DerivedKey`, `SecNonce`, `Mnemonic::to_seed`
    and the codex32 string's;
  - (b) seed words made into a `Mnemonic`, a SeedQR decoded, a SLIP-39
    split, a vault record's words read;
  - (c) the primitive crates' secret-taking functions and types: a GPG
    key, a paperkey read back or restored, Secure Boot keys made or used,
    a vault opened, sealed, created or its slot key derived, a KEF code
    opened or sealed, a PSBT signed, a WIF read into a key, BIP-352's
    receiver, an aezeed decoded;
  - (d) `Held::release` and `into_record`, which no site outside
    faraday-keys uses now;
  - (e) a codex32 set made, split or recovered, and a worksheet of its
    strings.

  A legitimate use carries `#[expect(clippy::disallowed_methods, reason =
  "...")]` (or `disallowed_types`): faraday-intake's reads of text as it
  arrives (b; it keeps none of it, and faraday-keys depends on it), and,
  at the top of the file, the tests, examples, the testkit and the
  snapshot shell, which build keys directly and are never shipped. Clippy
  reads only the nearest `clippy.toml`, so faraday-kef's own file repeats
  the entries but its own; faraday-keys, -vault, -pgp and -sb, which make
  the material, hold none (`tools/clippy.py` fails when the files drift).

### 4.1 Left after step 2, closed by step 4

Step 2 (2026-10-21) removed every API that handed out a master key, a
closure over one, or seed bytes. The operations that return secret
material take their `Reveal` reason and return `Held<T>`, which is not
`Clone` or `Debug`, wipes on drop, and has `release()` for the point
where the secret goes into a vault record.

What was open after step 3:
- Public types holding a secret, and `wallet_seed_bases`: closed by step 4a.
- **`Keys::master_for_tests`**, behind the `master-for-tests` feature,
  stays for tests. `tools/lint-keys-tests.sh` keeps that feature out of
  every binary Faraday ships.
- **Names.** `Faraday.session` remains `Session { wallets, keys }`,
  because the wallets and the keys share one network. Handles are still
  indices and `[u8; 32]` ids. Neither weakens the boundary.
