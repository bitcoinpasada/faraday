# The key boundary: faraday-keys

**Kind:** Spec
**Open:** its sections about an app screen wait for that feature.
**Decisions:** F70, F125

F70 decided that one crate, `faraday-keys`, owns every secret in memory,
and that faraday-core holds handles. This document says what the
boundary is.

## 2. What the boundary is

- **Key material** lives in `faraday-keys` and nowhere else:
  - a key's words, passphrase, seed and master key;
  - anything derived from them that is secret;
  - MuSig secret nonces;
  - the master seed bytes of a key loaded from a seed (`Keys::add_seed`:
    codex32, SLIP-39), kept with the key so that
    its paper forms can be written again (what each key form makes, and
    so `Material`'s variants, is to come from the registry of key forms,
    `docs/KEY-FORMS.md` §3.2);
  - a codex32 work set, the set being made by hand (`WorkSet`,
    `core/faraday-keys/src/codex32.rs`): the characters entered, the
    checksum worksheets and strings made from them, and the seed;
  - the codex32 strings of a key's set this session has seen, kept with
    the key (`Keys::keep_codex32`), leaving only as a stick's file
    (`BackupStick(Part::Codex32)`) or a vault's share record
    (`VaultEntry(Part::Codex32)`);
  - GPG and Secure Boot private keys, and a GPG key's paperkey being
    typed back (the restore set, `gpg::Restore`,
    `core/faraday-keys/src/gpg.rs`): the bytes of each line checked;
  - TOTP secrets;
  - a WIF private key being swept (`Keys::sweep_read`,
    `core/faraday-keys/src/sweep.rs`, F171): one at most, never kept,
    erased at the sweep's Done, its sheet's Back or a lock (a page left
    keeps it, A13); it leaves
    only as signatures (`Keys::sweep_sign`), and has no reveal;
  - the whole open vault: every decrypted record, passwords and notes
    included (owner, 2026-10-21: every decrypted vault byte is
    in faraday-keys);
  - the slot key that seals them again.
- **Operations** on key material are functions of `faraday-keys`. They
  return public results: signatures, xpubs, addresses, fingerprints,
  signed files and codes. Each master key's curve operations run in a
  context of its own, randomized once from the key when it is made and
  again from the session's randomness: as the key joins the store, or
  when the session's seed arrives if it joined before, and for every
  key whenever randomness the person adds changes the seed
  (`Keys::reblind`). Blinding changes no result.
- **No key joins while a stick is attached.** Every way of adding a key
  refuses, before anything is derived, while faraday-core says a stick
  is attached (`Keys::set_stick_attached`, set where the sticks the
  shell lists change and where the kernel's view of attached storage
  changes, which also sees a stick the listing does not show;
  `docs/SECURITY-MODEL.md`).
- **The self-test binds every way a key comes in** (owner, 2026-12-09). While the self-test has
  failed, no key joins the session and no secret comes in by any path: adding a key, the sweep of a
  WIF key, an aezeed read, a SLIP-39 set and every other way a key or a secret is taken in refuse
  alike, before anything is derived. The check is one function the ways in share, not a copy
  in each (`Keys::gate`), which a load, a sweep, an aezeed read as a node or held for Convert, and a
  SLIP-39 share held, a share made or a set rotated pass first. It fails closed: a store is made
  only with the self-test's answer (`Keys::on`), so one nobody told takes no key. **Open:** the five
  reveal functions that take a reason and ignore it are to refuse a reason that is not theirs, and
  `lint-leak-reveals` does not yet read `operations.rs`.
- **One stick gate, at the input route** (owner, 2026-12-09). Whether a stick is attached is
  decided once, where input enters the app, and every field is declared public or secret with no
  default: a secret field takes nothing while a stick is attached or listed (`Facts::stick_in`),
  and a public one is the only kind a feature may declare without saying so. A feature does not
  ask `stick_in()` or `may_load_keys()` for itself, and does not word the refusal itself: the
  frame's one notice, "Remove the stick to keep working", stands on a device page that declares
  itself `Private` whenever a stick is in (`faraday_device::notices`). A stick's arrival empties
  every secret text field once, whichever page holds it (`faraday-text-field`'s
  `AtLock::stick_arrived`); a vault entry's other fields, which hold what the vault keeps, stay
  as edited. A vault page declares the same
  (`Up::typing` in `faraday-vaults`, an exhaustive match), so the notice stands there with
  nothing held too. A press on a vault page that loads a key, opens a vault or a form of
  secrets, makes a vault or a key, or scans a paperkey or a setup code waits under the Pull sheet
  and goes on once the stick is out: the vault area's one gate (`faraday-vaults`' `stick`), which
  asks each vault owner which presses those are (`waits_for_the_stick`); what a press is refused
  for besides the stick it says first. The backup flow's **Make {vault}**, pressed or sent by the
  flow itself once the last stick is bound, waits the same way
  (`faraday_backup_flow::waits_for_the_stick`). **Open:** features other than the vault pages still
  ask for themselves where a press that would load a key is refused before its work; a job's
  answer is dropped, or what was typed is let go at a stick's arrival, by each owner for itself,
  the vault owners included (`lint-layers`' GATE counts every `app/` crate's own `stick_in()`,
  `may_load_keys()` and `no_stick()`, the shared pieces' included, a ratchet per crate that only
  falls); and the declaration is not yet a field every input has.
- **A secret the session needs again is kept until a lock** (owner, 2026-12-09). A vault's
  passphrase is kept in the open vault, in a wiping type and never read back by a screen, for as
  long as the vault is open, so that the vault is sealed again with it; it is wiped when the vault
  is dropped and at a lock, which drops every open vault. The same holds of any secret a held
  thing needs for its next step: it lives with that thing in `faraday-keys`, never in a screen's
  state, and ends with it. A feature does not keep its own copy for the same purpose.
- **Leaving.** Key material leaves only through `reveal(id, Reveal::…)`.
  It returns a guard that borrows the store and wipes its copy on drop,
  but for `VaultLent`, below, which makes no copy.
  The list of reasons is closed, sixteen `Reveal` variants
  (`core/faraday-keys/src/session.rs`; owner, 2026-10-21;
  the three before the last, owner, 2026-10-26, F125; the last, F219):
  the words shown; the typed passphrase shown; SeedQR; a copy-by-hand
  check; paper forms (Seed XOR, codex32, SLIP-39 shares, a master seed as hex,
  an xprv, and the work
  set's worksheets and strings); a BIP-85 child
  shown; a Lightning node key shown; GPG paperkey; a vault entry's secret
  (a password or TOTP code); an unprotected file to the Outbox; the
  backup flow writing words or a SeedQR picture to a stick; and on
  Explore, each behind its eye, a key's master seed (`SeedShown`), an
  extended private key (`ExtendedPrivateKey`) and an address's private
  key (`AddressKey`); and a seed's entropy sealed as a Krux encrypted code
  (`KefCode`); and a secret field of an open vault's record lent for
  drawing while its eye is open (`VaultLent`): only `OpenVaults::lend`
  takes it, and it lends the store's own text for the borrow's life,
  with no copy made or kept (a key's words are not lent; its leak test
  is in `core/faraday-keys/tests/it/vault.rs`). A new reason is a new
  variant, seen in review.
  A reason gives only its own text: `Reveal::part` names the stored
  text a reason lends, and Explore's three lend none, so `reveal` and
  a vault record's reveal give them nothing. `words_of` serves the
  words and SeedQR reasons and a vault entry's, a file's or a stick's
  words or SeedQR; `totp` serves a vault entry's TOTP; `gpg_paperkey`
  serves `GpgPaperkey`; any other reason gets `None`. Every function
  that takes a reason checks it, or hands it to one that does, and
  refuses one that does not fit (`None`, `Paper::Failed`,
  `Convert::NotGiven`).
- **Transient input** stays where it arrives, under lint-secrets' rules,
  until it is handed in:
  - typed words at Done;
  - a scanned SeedQR when it is read;
  - a vault passphrase at Open;
  - an Inbox secret file when it is loaded.
- **A typed passphrase** is held in one place, the pass field
  (`faraday-pass-field`, `State`), for every place the code names in
  `Where`: Add a key's passphrase and its repeat (`AddKey`), the seed read
  sheet's (`SeedRead`), the Krux read's (`KefRead`), the Krux code form's
  passphrase, its check and its text to seal (`KefMake`, `KefCheck`,
  `KefText`), Make a new
  wallet's key slot (`MakeSlot`), New key's Key card (`NewKey`), the seed
  check's (`SeedCheck`), a passphrase on paper typed back for Check my copy
  (`CopyCheck`), the Inbox's possible wallet (`WalletChart`), Lightning's
  (`Lightning`), the converter's aezeed passphrase (`Convert`), a Bitcoin Core wallet file's (`CoreWallet`), the boot
  import's (`BootImport`), a vault's Unlock (`Unlock`), Create a vault's
  (`VaultCreate`), a vault entry's or note's secret field (`VaultItem`), the
  prompt for a key's passphrase (`VaultPrompt`) and the KeePass export's
  (`Export`). It wraps
  `SecretText`, which wipes what it drops; it takes what its standard
  allows (a BIP-39 passphrase is printable ASCII and at most 256 bytes,
  F155; a Krux code's passphrase being read takes any character that is not a
  control character, as the code may be made elsewhere; Lightning's aezeed and `hsm_secret` passphrases have no most, their
  standards set none; Electrum's extension, a kind of its own (`Electrum`), takes any character that is not a
  control character with no most, and is put through Electrum's normalisation once, whole, where it leaves the field for
  the stretch, so case and accents do not change the key: `docs/KEY-FORMS.md` §8.2) and says why it refused a key. While a stick is attached or listed (`Facts::stick_in`) it takes
  no key and the field says so, and a stick's arrival empties every one: the runtime calls `AtLock::stick_arrived` on each top state once, and no owner sends its own clear for it (the Krux code item also drops its jobs and starts its fields afresh). A field whose screen or
  sheet is left keeps what was typed, masked, until a lock, however it was left
  (F347); a field of a flow the person cancels or discards is emptied then,
  and a lock drops it with its area. What a field takes is its `Kind`,
  one enum with no wildcard arm (a vault's, a KeePass export's, a Bitcoin
  Core wallet's and a vault entry's secret fields among them). A passphrase leaves its field in one of two ways:
  moved out (`take`) where the screen ends with it, or one copy for a job
  (`job_copy`) where the screen keeps its field for a Back or an error,
  which wipes with the job. Drawing reads it. Each field's eye
  shows or masks it (a pair's two together), closes at a lock, at the idle warning and when
  its screen is left, and a passphrase being made and typed on a hardware
  keyboard waits for it to be opened once. `lint-layers` rule K9 a
  (`docs/spec/01-layers.md` §6.4) refuses, outside the part and
  `faraday-present`'s `pass_model`, a passphrase held in a `SecretText`
  or text box field of its own, built as a `PassModel` or `PassView`, or
  filtered to printable ASCII; its count only falls.
- **A stretch job** (`core/faraday-keys/src/job.rs`, WORKERS §6) is
  where a vault passphrase goes on to be stretched on the worker. An
  Open's passphrase is moved into a `StretchJob` (a `SecretText`, taken
  out of the typed box, so no copy is made); Create's passphrase is
  moved out of the vault list's state into the job when the draw comes
  back, and nothing of it is kept for an unlock: a vault just made ends
  locked and is unlocked once with the passphrase typed again (F301). The answer, `Stretched`, holds the slot key and the records of
  a vault opened, or the bytes of a vault made. It leaves job.rs only
  into `OpenVaults::adopt`, on the main thread. Everything wipes as it
  drops: at the job's end on the worker, or where a stale or locked
  answer is dropped. The Argon2id call is `faraday_vault::open` and
  `create`, unchanged.
  An aezeed read (`lightning::AezeedJob`) and a KeePass export
  (`job::KdbxJob`) are jobs of the same kind: the word indices and the
  passphrase, or the entry's text and password and the passphrase, are
  copied in once (the screen keeps its fields for a Back or an error)
  and wipe with the job. The node key comes back inside faraday-keys'
  `Node`, through `Keys::aezeed_node`, which applies the demo's refusal
  on the main thread; the KeePass file is encrypted, so public. The
  scrypt and Argon2id calls are unchanged. A Core Lightning hsm_secret
  (`hsm_secret::HsmJob`, F228; `hsm_node::Keys::hsm_node`) is a job of the same kind: the file's
  bytes and the passphrase are copied in once and wipe with the job, the
  node key comes back through `Keys::hsm_node` with the same demo
  refusal. The mnemonic form (a passphrase hash, then English words) is read by the same job, which says whether it asks for a passphrase (`hsm_secret::needs_passphrase`). English BIP-39 words give the node key without a job through
  `Keys::hsm_words_node`, with the same demo refusal, and a loaded key's
  words through `Keys::hsm_key_node`; words in another language, typed
  (told as Add a key tells them) or of a loaded key, are refused
  (`WordsRefusal::NotEnglish`), as Core Lightning refuses them.
  A new passphrase for an open vault's next seal
  (`OpenVaults::set_passphrase`) is moved into the vault's slot as a
  `SecretText`, never read back, and replaced or wiped with the slot; a
  `SealJob` gets one copy that wipes with the job, so a seal that fails
  keeps the pending passphrase for a retry.
  A vault's key file (32 bytes) is held
  in the same way (`faraday_vault::kdbx::Components`, neither `Clone` nor
  `Debug`, read from the key file's bytes by
  `UnlockParts::read` and moved into `StretchJob::keyed`, then into
  `OpenVaults::unlock_with` and the opened file, wiped as it drops, never
  shown; no second copy is kept, and each seal makes a short-lived copy
  of it (`Components::changed`) that wipes as it drops; a key file added
  to an open vault is read in faraday-keys by `OpenVaults::set_key_file_from`,
  so faraday-core never holds its key; the `impl Into<UnlockParts>` argument
  of `StretchJob::keyed` and `From<Components> for UnlockParts` stay public
  only because faraday-keys/tests/it/vault_keyed.rs and
  `testkit::kdbx_vault_keyed` build a `Components` directly): every seal writes them back
  unless `set_key_file` (add, replace or remove) is
  pending, and a `SealJob` gets one copy of a pending key file that wipes
  with the job. `OpenVaults::needs` says which the next seal writes. A
  key file leaves only if Faraday made it (`OpenVaults::make_key_file`, or
  `StretchJob::making_key_file` at a make; "made" means the caller drew
  fresh randomness for it, which the store cannot check), as its KeePass document through
  `OpenVaults::key_file_document` or `Stretched::key_file_document`, held
  for `Reveal::OutboxFile(Part::KeyFile)` like `gpg_revocation_file`. A
  drawn key is written only after its document is taken: until then a seal,
  a lock's included, writes the file under the key file it had, and
  `needs` says so. A document comes only from the draw that made the
  vault's key, and a failed make gives none; `OpenVaults::key_file_document`
  hands it out once (a second call gives none until another key is made)
  and not while the vault seals, and `OpenVaults::unmake_key_file` takes a
  made key back where its document was not kept. The key file's key of a
  vault just made (its `UnlockParts`, never its passphrase) waits in
  `OpenVaults` (`hold_made_parts`), taken once by the unlock that F301
  asks for (`take_made_parts`) and wiped by `clear_made_parts` or
  `OpenVaults::clear` at a lock; the screens keep none. A
  key file chosen (`set_key_file`) or opened with has no way out.
- **A signing job** (`job::SignJob`, WORKERS §6) shares the keys, it does
  not copy them. The store holds each master key behind an `Arc` that is
  never opened for change: a change of network makes a new key
  (`MasterKey::for_network`), and `Keys::reblind` reblinds a key only when
  the store's is the only `Arc`, and marks any other as owing. `Keys::sign_job` gives the job a clone of
  the `Arc` of each selected key, with the PSBT, the context's key
  references and policies (public), the dangers held past, the seed
  (`Zeroizing`) and the MuSig2 round, all owned. A key forgotten or a lock
  while it signs drops the store's `Arc`; the job's keeps the key until the
  job ends, and `Pinned` wipes it as the last one drops. A key a job holds
  keeps the context the job started with and is reblinded
  (`Keys::reblind_owed`) as soon as the job's answer is applied or dropped
  (blinding changes no result). No master key
  crosses the thread other than by `Arc`; `Pinned` is `Send` and `Sync`
  where its value is, as a `Box` is. The signing call is
  `faraday_psbt::sign`, unchanged.
  The MuSig2 round moves into the job and comes back with the answer
  (`Signing::into_parts`), to be put back on the spend on the main thread.
  A stale answer (Back, or a lock) drops the round with its secret nonces:
  none is used again, none was shared (the PSBT that carried the public
  nonce is dropped too), and a round that had begun is lost, so the next
  press opens a new one from a new seed. A round is never put back from a
  stale answer.
  After it signs, the job also works the spend out on a view of every
  loaded key, as a Collect's does, and the view is dropped before the
  answer is sent; the round's public view (`Signing::round_view`, no
  nonce) is all of it the work reads.
- **A Collect job** (`signing/collect.rs`, WORKERS §6) is given a view of
  every loaded key, not a selection: `Keys::job_view` makes a store whose
  entries hold an `Arc` clone of each master, as `SignJob` does, and the
  key's public facts; its words, passphrase, seed, codex32 set and every
  other record are empty. It reveals nothing and is not a reveal. The
  nonce check's recompute and the signature count's extended public keys
  at hardened paths use the masters; the MuSig2 round does not go, only
  its public view. The view is dropped on the worker before the answer is
  sent, the answer holds public values and verdicts, and a reblind owed
  meanwhile is paid as the answer is applied or dropped, as for a signing
  job.
- **What wiping does not reach.** Faraday's types wipe what they hold;
  five things are outside them: a secret
  held in a plain type while it is live; a copy in freed heap until its
  block is reused or the process ends (on the device the next lock, or
  power-off for faraday-disk; in Faraday Demo and the Starter, until the
  program exits); the stack and registers, including copies of `Copy`
  types and the slots a value was moved from; memory other code
  allocates itself (C libraries, the graphics stack, the window system's
  text input and clipboard, the kernel's pipe buffers, files written);
  and swap, sleep images and crash dumps, none on the stick and the Pi,
  the desktop operating system's for Faraday Demo and the Starter. How a
  leftover copy in freed heap is found by test is `docs/SECRET-LEAKS.md`.
- **The crates that compute and keep nothing** stay as they are:
  faraday-bip, -psbt, -crypto, -backup, -vault, -pgp and -sb. Only
  faraday-keys calls their secret-taking functions.

The crate is core/faraday-keys (new). It sits beside faraday-vault,
faraday-pgp and faraday-sb, which it uses, and holds no flow
and no wording.

## 3. The API, in outline

```rust
pub struct Keys { /* session keys, nonces, the open vault's secrets */ }

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyId([u8; 32]); // today's master_id: a hash of public values

pub struct KeyInfo {        // kept values: public, and read by drawing
    pub id: KeyId,
    pub fingerprint: Fingerprint,
    pub label: String,
    pub language: Language,
    pub word_count: Option<u8>,
    pub has_passphrase: bool,
    pub share: Option<PublicKey>,
    pub child_of: Option<ChildOf>, // the BIP-85 parent, when recorded (F166)
    pub xor: Option<XorFacts>,     // a Seed XOR set's public facts: each part's fingerprint, no part
    pub slip39: Option<Slip39Facts>, // a SLIP-39 set's public facts, no share
}

impl Keys {
    // In: costs, so each takes the token.
    pub fn add_words(&mut self, c: &Compute, words: &Mnemonic,
                     passphrase: Option<&SecretText>, label: &str) -> KeyId;
    pub fn add_seed(&mut self, c: &Compute, seed: &[u8], label: &str) -> KeyId;
    pub fn forget(&mut self, id: KeyId);

    // Public reads.
    pub fn info(&self, id: KeyId) -> Option<&KeyInfo>;
    pub fn all(&self) -> impl Iterator<Item = &KeyInfo>;
    pub fn same_words(&self, a: KeyId, b: KeyId) -> bool;
    pub fn xpub_text(&self, c: &Compute, id: KeyId, at: &Path) -> String;

    // Operations (one per group), for example:
    pub fn sign_psbt(&mut self, c: &Compute, psbt: &mut Psbt,
                     seed: &SignSeed) -> SignReport;
    pub fn sign_message(&self, c: &Compute, id: KeyId, at: &Path,
                        msg: &str) -> Result<MessageSig, Error>;
    pub fn bip85(&self, c: &Compute, id: KeyId, app: Bip85App) -> Child;

    // Out: the only way words, passphrases or private keys leave.
    pub fn reveal(&self, id: KeyId, why: Reveal) -> Revealed<'_>;
}
```

- A codex32 work set is a new secret in the same way: `WorkSet::new`
  takes a public `Scheme`; `push` hands it the person's characters one
  at a time as each is complete (the rolls of the character in progress
  stay on the pad, as keygen's do); it computes the worksheet rows, the
  checksums, the derived shares, the secret and the seed there and keeps
  them in step with the characters at every push and pop. It leaves only
  as a paper form: `worksheet`, `translation` and `strings` lend their
  results for `Reveal::PaperForm` and for no other reason (no variant
  of its own), and as a key through `Keys::add_codex32`, which hands the
  seed to `add_seed`. It wipes on drop.
- A SLIP-39 set typed into Convert a seed (`slip39_set.rs`, F204) is held
  as an aezeed is: `Keys::slip39_set_hold` takes one share at a time,
  refusing what SLIP-39 refuses; the set is never a key, and is wiped by
  `slip39_set_forget`, by an aezeed held and on lock. What it shows a
  screen (`slip39_set_facts`) holds no secret. It leaves only as the
  shares `slip39_set_share` (a share at a member index) and
  `slip39_set_rotated` (a new set of the same EMS) make, for
  `Reveal::PaperForm` and no other reason; no passphrase is taken and
  nothing is decrypted.
- A key loaded by `add_seed` keeps its seed bytes (`holds_seed_bytes`
  tells whether), wiped when the key is dropped.
- A GPG key restored from its paperkey (`docs/GPG-PAPERKEY.md` §6) is
  held the same way: `gpg::Restore::new` takes the public certificate;
  `line` takes each line as it is ended, checks its CRC and what the
  data's headers say, and keeps its bytes or refuses it and keeps
  nothing; `paperkey_code` takes a paperkey read from a code (paperkey's lines or
  its raw form), every line checked as typed, whole or not at all; what
  it tells is public (the lines checked, the count, the
  fingerprints read). The lines are never shown again, so it has no
  reveal. `finish` makes the key and gives it as `create` does, a
  `MadeKey` with its facts and certificate; `wipe` forgets the lines and
  keeps the certificate, for a lock. It wipes on drop.
  `Keys::codex32_shares(i, k, n, draw, why)` makes any `k` (2 to 9)
  of `n` (`k` to 31) shares, or with `k` 0 and `n` 1 the secret alone,
  from the seed bytes of a key without words, at that seed's own length.
  A key with words is refused (`Paper::Words`): its 64-byte BIP-39 seed
  has the passphrase merged in and would give back neither the words nor
  the passphrase.
- A BIP-85 child or a vanity find is a new secret. It comes
  back as a `Child` held inside the crate, which leaves only by `add_*` or
  `reveal`.
- **Explore's eyes** (F125; `app/features/faraday-addresses`).
  Explore shows a loaded key's secrets, on every build and network, each
  behind its own eye: one press shows, the next hides, and every eye is
  closed when Explore opens. The eyes and what each gives, to Explore
  alone:
  - the key's own secret: for a key of words, its words and passphrase,
    lent each frame by `reveal(i, Reveal::Words)` and
    `reveal(i, Reveal::Passphrase)` (a borrow, nothing kept or made);
    for a key with no words, `Keys::seed_shown(i, Reveal::SeedShown)`:
    the master seed in hex, and where its codex32 set is known, the
    set's secret recovered from the strings this session holds (BIP 93,
    as written, padding included) and those strings. A codex32 recovery
    and a checksum per string;
  - the extended private keys: `Keys::xprv_at(c, i, path,
    Reveal::ExtendedPrivateKey)`, the root's (the empty path) and the
    one at the explored path's account (the path itself where it is in
    none). Costs a key derivation each, so it takes the token;
  - an address's private key: `Keys::wif_at(c, i, path,
    Reveal::AddressKey)`, compressed WIF on the store's network, for the
    address at the path and for each address on the Addresses page, each
    its own eye. Costs a key derivation;
  - a seed's entropy for a Krux encrypted code: `Keys::kef_entropy(c, i,
    Reveal::KefCode)`, 16 bytes for a seed of 12 English words and 32 for 24,
    held and wiped on drop (the seed's Krux code item and the Krux code tool's **This key's words** both seal it), and nothing for a seed of 15, 18 or 21 words, another
    list's or a key with no words (`docs/KEF.md` §6). Costs a parse of the words.
  - whether what a Krux encrypted code opened to is a seed's entropy:
    `Keys::kef_matches(c, i, Reveal::KefCode, plaintext)`, a yes or a no; the
    entropy is held for the comparison and wiped, and never leaves
    `faraday-keys` (`docs/KEF.md` §15.1). Costs a parse of the words.
  - the private keys of a Bitcoin Core descriptor wallet (`faraday-keys/src/core_wallet.rs`,
    F229): `core_wallet::check_private_key(c, pubkey, value)` for a
    `walletdescriptorkey` record and `check_encrypted_keys(c, mkey,
    passphrase, keys)` for an encrypted wallet's `walletdescriptorckey`
    records, opened with the master key the passphrase gives. Each key is
    wiped as it is checked and only a pass or a fail (`KeyVerdict`)
    leaves, never the key; a wrong passphrase is `OpenError`. The `_accounts`
    forms (`check_private_key_accounts`, `check_encrypted_keys_accounts`)
    also derive each cached account key (`AccountCheck`) along its hardened
    path from the key and say whether it matches, wiping each step; one
    hardened derivation per step. Costs the
    master key's rounds (at most 10,000,000), so both take the token.
    `faraday-core-wallet`'s `read` calls them.
    The passphrase's SHA-512 chain is written round over round into one
    wiping array, the records' values are held in wiping buffers from the
    SQLite reader on, and the AES key schedules wipe as they drop. What
    stays unwiped is inside rust-bitcoin's `derive_priv` (its HMAC-SHA-512
    state and the intermediate keys on its stack) and the `Xpriv` it
    returns by value.

  Each comes back as `Held` (an `XprivAscii`, a `WifAscii`, or
  `Zeroizing` strings, every one wiped on drop) and is made once, at the
  eye's press, and kept on Explore's state (`Shown`) with the key and
  network it is of. Drawing reads it and derives nothing, never per
  frame. What is no longer on screen is dropped after every press and
  key on Explore (another key, another path or account, another page);
  closing its eye, leaving Explore, the idle warning and a lock drop all
  of it.
- **Drawing.** `View` gets `&Keys` read-only and reaches secret text only
  through `View::reveal`. That is one named accessor, and it joins
  COMPUTE's `Allowed` list beside `SecretShown`.
- **Event code** holds `&mut Keys` through `Faraday` as today, with the
  `keys` field in place of `session`.

## 4. What holds the boundary

How the boundary was built, step by step, is in `docs/history/KEYS-STEPS.md`. What holds it now:

- **A secret type wipes through the one derive.** `#[derive(Wipe)]`
  (faraday-crypto, from `faraday-crypto-derive`) writes the type's `Zeroize`
  over every field (a field that cannot be wiped does not compile), the
  `Drop` that calls it, the `ZeroizeOnDrop` marker and a `Debug` that prints
  the type's name alone; `#[wipe(duplicate)]` adds `duplicate`, a copy that
  wipes as the first does, field by field through `faraday_crypto::Duplicate`.
  It is the one way: a type does not write the trio by hand. `lint-layers`
  rule WIPE counts each hand-written `impl Drop` that zeroizes, per crate,
  against `tools/lint-layers-wipe.json` (counts only fall); the crates that
  still write it move onto the derive crate by crate. `Pinned` keeps its own
  `Drop`, which also unlocks and frees its pages.
- **A secret type derives no `Clone`, `PartialEq` or `Debug` and has no
  `Display`.** A copy is a function of the type (`duplicate`), a comparison
  one that does not branch on the bytes, a `Debug` one that prints a
  redaction (the derive's). costs-lint's secret-types check finds a secret type by what it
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
  - (d) `Held::release` and `into_record`, which outside faraday-keys
    only a key file's document (`Held::release`, for the vault contents'
    key file) and the GPG restore (`into_record`, the restored key leaving
    its guard once for the vault owner's Put, `docs/GPG-PAPERKEY.md` §6)
    use, the test kit aside;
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
- **Each reveal checks its reason.** `tools/lint-leak-reveals.py` reads
  every file of faraday-keys with a function that takes a `Reveal`, and
  fails on one that names it `_…` or never reads it (`operations.rs` among them; the lint fails
  if it finds no reveal there). It also refuses a reveal's text turned into a `Text` or passed to
  `Memo::get` (`docs/SECRET-LEAKS.md` §4).
- **`Keys::master_for_tests`**, behind the `master-for-tests` feature,
  stays for tests. `tools/lint-keys-tests.sh` fails when a binary
  Faraday ships turns that feature, or the testkit, on.

### 4.2 Stated limits: the HMAC and PBKDF2 calls

`hmac_sha256`, `hmac_sha512`, `hkdf_sha256`, `hkdf_sha256_expand`,
`pbkdf2_hmac_sha512` (the BIP-39 seed stretch) and `pbkdf2_hmac_sha256`
(SLIP-39 and scrypt) go through the `hmac` and `pbkdf2` crates. Their hash
states wipe on drop (`sha2`'s `zeroize` feature is on), but each call
leaves things on the stack, unwiped: the key padded to one hash block, the
inner hash (the first of the two hashes an HMAC takes), and in the two
PBKDF2 calls the latest round's output `U_i`, which `pbkdf2` 0.13 keeps in
a plain local, and each round's HMAC output, which `finalize_fixed()`
returns by value. The running sum is added straight into the caller's
output buffer.
The key or password they come from is the caller's and is wiped there.
`pbkdf2_hmac_sha256_block` (the key stretch of KEF, Krux's encrypted code,
`docs/KEF.md`) is written by hand: its own copies (the padded key block,
the inner hash, the states and the sum) are wiped. `sha2`'s software
compression, which runs on a processor without SHA instructions, keeps
each block's sixteen message words and its eight working variables in
its own frame, unwiped, under every one of these calls.

## 5. What does not change

- No format: vaults, KDBX, PSBTs and files written to sticks.
- No screen and no string: every test passes unchanged, except where a
  test reached a secret field directly. That test moves to an operation
  or `reveal`.
- The compute token's rules. Every costly function still counts itself,
  and drawing still cannot mint a token.

## 6. Tests

- Tests may build keys directly: `tests/` is exempt from the lint.
  - 5 test files call `MasterKey::from_seed` or `to_seed`.
  - 22 build a `Mnemonic`.
  - `testkit` does the same behind a feature.
- The samples (F81, `docs/MODES.md` §5): `core/faraday-samples` is the
  public set Practice takes (keys in every form Faraday reads, the testkit's
  wallets, a vault, a signed message), as data only: strings, bytes and
  fingerprints in the shapes `faraday_core::samples` defines. It derives
  nothing, so the key boundary's clippy entries have nothing to refuse there. The testkit and the
  samples crate are the two bodies of dummy data, and neither is key
  code: the testkit stays out of every shipped binary by
  `lint-keys-tests.sh`'s first two checks, and the samples crate by its
  third, which lets only Faraday Demo's two binaries depend on it: the
  desktop app, and the Starter, in whose window it runs (F126), through
  `faraday-demo` alone. Its tests check
  every value against the testkit, the published vectors and another
  implementation of BIP-39 and BIP-32. `Keys::set_demo` takes the
  fingerprints as literals; nothing derives at the desktop's start.
- `faraday-keys` gets its own `tests/`, one per operation group. Each says
  what a person or wallet would notice (a signature that verifies, a key
  that loads back from a vault) and checks against the vectors the
  primitive crates already use.

## 8. What it buys

An auditor reads core/faraday-keys and the primitive crates, plus
the reveal list, and can state:
- every byte of key material lives in one crate;
- it leaves through these sixteen named reasons;
- `just` fails if any other code touches a secret type.

Before F70 that took reading 36 files of faraday-core. As built, the
three statements are `docs/AUDIT.md` §2.

## 10. Checklist for a change

Read by whoever makes or reviews a change in this area; no script holds these.

- A file that starts to hold secrets names a secret type, and lint-secrets holds it; one that cannot is added to its NAMELESS, with why.
- An entry in tools/leak-entries.toml, or a form the leak tests look for, is added only in a commit that says why, with the flow, form, place, reason and the fix it waits for; a copy live after Lock has no entry.
- That a seed is a BIP-85 child of another is kept only in a vault, and only when recorded; nothing written outside one says so, nor of a BIP-85 password.
- A kind any scanner or form takes by QR, Home's Scan takes too and routes to its flow, scanned and pasted alike; a precondition is said in one line, or on the read card for a TOTP setup code with no vault open.
- A GPG key's paperkey reaches a code only as one static code of its base16 lines on the QR sheet marked Secret: no format choice, no parts, no picture, no file, made at the press through the existing reveal.
- A change to what opening or sealing a file vault holds in memory keeps the one function that checks it first true, and its factor only falls by a measurement.
- A file vault's seal writes a file that needs what the copy opened needed: a key file's key and a YubiKey's secret go with the passphrase through every path that seals, and one function makes the composite key.
- A KDBX file's contents never refuse it: a damaged or ambiguous item is Unreadable and kept as read, and only the format limits, a wrong passphrase, damage and XML not well formed refuse a file.
- A vault write goes over a file nothing proves only after the person's hold on the dialog, naming the SHA-256 of the file shown; a proved copy is replaced with no dialog, and no hash of an earlier seal is kept inside a vault.
- A field a signer adds to a returned PSBT is stated only when its content is checked in full against the unchanged transaction or Sent, never Returned's own copy, and is a finding otherwise; the words state it without "change" or "mine".
- A fee bump is said only when every rule of COMPARE §3.2 holds, a rule that cannot be worked out is Cannot tell, the result never stops signing, and the comparison's differences carry no tone; a change to a rule is a decision.
