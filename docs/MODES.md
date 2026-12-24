# Modes, Practice and samples

**Kind:** Spec
**Open:** main's text, not yet checked against next's features, except §3 (the pill and the mode sheet, checked against the frame's one fill, `faraday_device::nav`): the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.

The owner's decisions are F81. This says how they are built. Where it
and `docs/DEMO.md` differ, this holds.

## 1. Words

- **Mode**: what the pill names. One of Practice, Mainnet, Testnet, Signet,
  Regtest. Practice is not a network: it is the key store's public set on
  Testnet.
- **Sample**: a public dummy: a key (in one of the forms of §5.1), a
  wallet with its keys (§5.2), or another input a flow takes (§5.3).
  "Public seed" and "the demo" leave the product's words; the mode's name
  in the product, Learn and these documents is Practice (it was Demo until
  2026-10-26); the code keeps `Demo`.
- **Fresh session**: what a lock leaves (`Faraday::lock`, then the
  shell's restart): no keys, no wallets, no screen state.

## 2. The model (decided)

1. `faraday-core` gains a mode module (modes/mod.rs, its sheet in
   modes/screen.rs; `lib.rs`'s code map names both):

   ```rust
   pub enum Mode { Demo, Mainnet, Testnet, Signet, Regtest }
   impl Mode { pub fn network(self) -> Network /* Demo → Testnet */ }
   ```

   The variant `Mode::Demo` is the mode a person reads as Practice (owner, 2026-10-26);
   the code identifiers keep Demo.

   `Faraday::mode()` reads the state: Practice while `session.keys.demo()`,
   otherwise the session's network. Nothing stores the mode beside the
   session, so it cannot drift from it.
2. `Faraday::modes: &'static [Mode]`, set by the shell: `STICK_MODES`
   (Mainnet, Testnet, Signet, Regtest; `Faraday::new()`'s default) and
   `DESKTOP_MODES` (Practice, Testnet, Signet, Regtest). The desktop sets
   `DESKTOP_MODES`.
3. **Practice in faraday-keys.** `Keys::demo()` becomes "the shell set the
   demo up", with no network condition; `has_demo()` goes (one test,
   one meaning). `Keys::set_demo` takes the public set as values, not
   words: `set_demo(&mut self, handouts: &[(&'static str, u8, Fingerprint)],
   public: &[Fingerprint], nodes: &[[u8; 33]])` (a handout's name, its
   word count, its fingerprint; every sample key's fingerprint; the
   public Lightning node ids; a key that takes a passphrase is in
   `public` twice, with none and with `faraday`, §6.2). It is a lookup now, no probe: the
   fingerprints are literals checked by a test (§5.4). `faraday-keys`
   stays the only code that decides a key is public (`Keys::allowed`,
   `Keys::is_public`, and the new `Keys::is_public_node`). Built:
   a handout is a `faraday_keys::Handout` (name, word count and two
   fingerprints, with none and with `faraday`, so a handout loaded with
   either counts as loaded, §7), and core's `Session::set_demo` takes a
   `faraday_core::samples::Samples` and passes its handouts, public set
   and node ids.
4. **Practice is on Testnet.** A shell that wants Practice makes
   `Session::on(Network::Testnet)` and calls `Session::set_demo`. Every
   key derives at coin type 1 and every address is a real testnet
   address: `Session::shown` and `broken_checksum` go, with the tests
   that encode them.
5. `Faraday::makes_secrets()` is `!session.keys.demo()`: unchanged in
   code, and now it means Practice. `guide.rs`'s two conditions become one
   (`keys.demo()`).
6. **A mode change is a lock.** `Action::Mode(Mode)`:
   - the mode in use, or one not in `self.modes`: closes the sheet,
     nothing else;
   - otherwise `self.next_mode = Some(m)` and the lock's ask, which for a
     mode change always shows its sheet (F333): LockAsk titled "Change to
     X?", **Not now** and **Lock and use X**, with nothing listed when the
     session holds nothing. A mode chosen on the pill's sheet closes that
     sheet first, so the question is asked once. Where what a lock
     carries cannot be kept, the change is not refused: nothing but the
     mode and the input counts is carried by then, so the process ends
     and the next starts afresh in the product's first mode (spec 05
     §7.6); a file in From the stick or For the stick, an unsaved
     key or a changed vault is listed in that same sheet, never a second
     one, and Not now keeps them and the mode.
   `Faraday::mode_after_restart()` is `next_mode.unwrap_or(self.mode())`:
   a lock keeps the mode the person was in; a mode change takes the one
   chosen. The shell reads it before it drops the app.
   A mode change empties more than a lock does (owner, 2026-10-22): the
   Inbox (From the stick) and the Outbox (For the stick) are emptied and
   the shell is told to keep none of them (`SaveBoxes` with nothing), on
   the desktop and on the stick and the Pi alike; nothing the lock keeps
   in memory is carried but the mode. A plain lock keeps both boxes as
   before. Files on a stick are not touched. The Lock sheet of a mode
   change says it keeps nothing but the mode (`lock_mode_keeps_nothing`)
   and lists all that goes as wiped: the files in both boxes, an open
   vault's changes, whose sealed file would wait in the Outbox, the whole
   vault where no stick has it, settings no stick has and a time set by
   hand. It says a thing is safe only where a stick has it, or where a
   copy by hand was checked (spec 05 §1.1); all else is in
   the error tone.
7. **What goes.** `Session::set_network` and `Keys::set_network` leave
   every path a person takes; `Keys::set_network` stays only for
   `Session::follow` (point 8) and a shell's start. Its mainnet refusal
   (`Refusal::NotPublicLoaded`) and the Network row's "Wallets loaded"
   note (`network_row_items`, `network_row_note`) go.
8. **`Session::follow`** (a wallet or a PSBT on another network) moves
   the session only when all hold: no key and no wallet loaded, not
   Practice, and the mode it moves to in the caller's `modes`; it is
   then the same as choosing that mode on an empty session, so no lock
   is needed. Otherwise a wallet or PSBT of
   another network kind is refused with today's `Refusal::Network` text.
   `follow` takes the allowed modes as an argument (`Session` does not
   know `Faraday`).

## 3. The pill and the mode sheet

- **The pill** (DESIGN §4.8, Network): drawn where it is drawn today and
  only off Mainnet, now with a hit target: `Action::ModeSheet` opens
  `Sheet::Mode`. Label: the mode's name ("Testnet", "Signet",
  "Regtest"), and for Practice its name and its network, "Practice · Testnet"
  (owner, 2026-10-22: a person sees that Practice runs on testnet), on the
  wide layout; on the small panel's bar (a compact window, the Pi's 359
  dp) "Practice" alone, as every other mode's pill reads its name, so
  the bar keeps Cancel, the eye and the ? (owner, 2026-10-26;
  DESIGN §4.1); the same caution pill for each. Places:
  `header_network_pill` and `network_pill_left`
  (`faraday/faraday-core/src/screens/mod.rs`), `compact::tools` and
  compact Home (`faraday/faraday-core/src/compact/mod.rs`). The
  comments "a badge … opens nothing" go.
- **Samples**: in Practice only, when `Faraday::samples` is set (§5),
  in Faraday Demo's host strip after the sticks, outside the app
  (F118, `docs/DESKTOP-HOST.md` §3); it opens the Load samples sheet.
  The app's bar holds the mode pill alone.
- **Settings**: the Network row (`network_row_items`) is replaced by
  **Mode** (F333). On a wide window its card holds the modes as a
  segmented button of the modes the app offers, the one in use chosen; a press on another asks (point 6), on the one in use does
  nothing. On the small panel it is a row, **Mode**, the mode's name muted
  at its right, a chevron; it opens the sheet below. On Mainnet, where no
  pill shows, it is a door to it.
- **The sheet** (`Sheet::Mode`, modes/screen.rs): title "Mode"; one row
  per mode in `self.modes`, in that order, divided by rules; the mode in
  use marked by a tick in the accent at the row's right; the Practice row
  carries "Testnet" muted before the tick's place; a press on another row is
  `Action::Mode(m)`; **Not now** at the foot. No line says a
  change locks: LockAsk, which always asks (point 6), says what it
  keeps.
- Wide: a sheet centred, at most the Load sheet's width (F62,
  `faraday/faraday-core/src/vault/load_screen.rs`). Compact:
  `compact::scroll_sheet` with `sheet_head`, as the Load sheet.
- Escape and Not now close it; Back lands where it was opened (F77).

Built on next (§3): the pill stands at the end of the bar's first line off mainnet and, on the Pi's
Home, in its head, with a hit target that opens the sheet (`AppPress::ModeMenu`,
`FrameSheet::ModeMenu`); the sidebar's pill has the arrow. The sheet is the screen template's menu
sheet on every window (title "Mode", a row for each mode the app offers, the one in use ticked,
Not now at its foot), centred at most the Load sheet's width on a wide window, and the Practice row
reads "Practice" with "Testnet" muted at its right, as `main` has it; a press on another row is the settings owner's `ModeAsk`, which
brings the Lock sheet up, and the sheet is put away when it does. Settings' compact list's **Mode**
row shows the mode in use and opens the sheet.

## 4. Starting, locking, no warning

**Faraday Demo** (`faraday/shells/demo/src/main.rs`):

- `desktop_app_for(release)` becomes `desktop_app_in(mode, warned)`:
  `Session::on(mode.network())`, `set_demo` when the mode is Practice,
  `app.modes = DESKTOP_MODES`, `app.samples = Some(&SAMPLES)` (with the pill; `set_demo` also takes
  `SAMPLES`).
  Every build starts in Practice, the developer's, the test's and the
  release's.
- `restart` reads `app.mode_after_restart()` from the app before
  replacing it, and builds `desktop_app_in` with it: the mode carries
  across a lock.
- **No online warning** (owner, 2026-10-22). The `Sheet::NotAirgapped`
  goes, with `with_start_warning`, `without_airgap_warning`,
  `airgap_warned`, `test_asked`'s use for it, the `test_network_*`
  strings, the boot import's wait under it and `devices.rs`'s guard;
  `Action::Network` goes. A person can type a seed on an online computer
  in any mode, Practice included (Practice swaps it for a sample only after it
  is typed), so a sheet on one path protects nothing.
- **Instead, one line at every place a secret is typed** (owner,
  2026-10-22): where the shell sets `Faraday::seed_line` (a seed typed
  here is on an online computer: the desktop, with `Faraday::online`; never the
  stick or the Pi), every step where a
  seed or a secret can be typed or pasted draws one caution-tone line
  under its field, `never_real_seed` "Never type a seed that holds real
  bitcoin here.", in every mode, Practice included: words (BIP-39, every
  length), a seed scanner's Type and Paste, a SLIP-39 share, a codex32
  string, an LND cipher seed and its passphrase, hex entropy, an xprv or
  a WIF, a BIP-39 passphrase, a vault's passphrase where it
  can be typed (not in Practice, where it is `faraday`, §6.2). A statement
  of fact in the caution tone, as a key card's line is (DESIGN §4.11);
  one string, one placement rule (under the field, above the keyboard,
  on the wide and the compact layout). Not in README or on the website's
  download page: the app says it where it matters.

**Stick and Pi** (`faraday/shells/stick/src/main.rs`): a lock is a new
process (exit code 75, the inittab's loop). Before exiting for a lock,
the shell writes `mode_after_restart()`'s name into a file `mode` in the
run directory it keeps the Inbox and Outbox in; at start it reads it,
takes it only if it names one of `STICK_MODES` exactly, removes it, and
starts the session on that network. No file, or anything else in it:
Mainnet. Settings' file (`faraday-settings.txt`) still holds no network.
That is `main`'s shell. On next there is no `mode` file: the mode crosses
a lock as the settings owner's carry entry (`settings.mode`,
`docs/spec/05-runtime.md` §7.4), which the storage adapter keeps as a file
in its RAM directory, and the root's `Root::mode` reads it
(`docs/spec/05-runtime.md` §7.5; the device's reading is not built).

## 5. The samples

### 5.1 Keys, every form Faraday reads

Each row is one tick in Load samples (none is ticked when the sheet
opens, each time it opens; a person ticks a row by pressing it, and a
second press unticks it) and one candidate for Use a sample. "Public set" means its fingerprint (or node id) is in
`Keys::set_demo`'s list, so Practice takes it however it arrives.

| Sample | Form | Source | Checked against |
|---|---|---|---|
| Guide key · 3dca6805, listed first | BIP-39, 12 words | the user guide's key (the dice rolls are in `tools/vectors/entropy/dice.json`): EntropyLab's dice transcript, `tools/vectors/entropy/dice.json`'s first words vector (F143); not a handout | the vector's entropy, and another implementation's fingerprints |
| bacon, flag, gas, great, slice, solution, summer, they, trade, trap, zebra ×24 | BIP-39 English, 24 words | `demo::SEEDS`; the only words valid 24 times (computed: 11 of 2048) | `Keys::add_words_with` |
| twelve, ocean, piano, silver ×12 | BIP-39, 12 words | new; 130 of the 2048 words are valid 12 times | the same |
| lucky, olive ×15; glad, school ×18; brave, sunset ×21 | BIP-39, 15, 18, 21 words | new; 57, 26 and 17 words are valid at those lengths | the same |
| abandon … about | BIP-39, 12 words, the all-zero entropy | `tools/vectors/bip39/vectors.json`, first English case | the vector's entropy and seed (under its `TREZOR`) |
| Japanese words | BIP-39 Japanese, 12 words | `tools/vectors/bip39/test_JP_BIP39.json`, first case | the vector's entropy and seed (under its own passphrase) |
| SLIP-39, one share | SLIP-39, 1 of 1, 128 bits | `tools/vectors/slip39/vectors.json` case 1 | the vector's master secret (under `TREZOR`) |
| SLIP-39, 2 of 3 | SLIP-39 set; the tick loads its two shares | case 4 | the same |
| SLIP-39, groups | SLIP-39, two levels, 256 bits | case 37 | the same |
| codex32 secret | codex32, k = 0 | `tools/vectors/bip93/vectors.json`, secrets, vector 1 | the vector's seed and xprv |
| codex32, 2 shares | codex32 set; the tick loads both shares | sets, vector 2 | the same |
| Seed XOR, 2 parts | Seed XOR set; the tick loads the combined key | `tools/vectors/xor/12-words-2-parts.txt` (constructed, not Coldcard's; its README says so) | the file's seed words |
| LND cipher seed | aezeed, for Lightning node key only; public node id | LND's published vector, `PRODUCTION_1` in `core/faraday-bip/src/aezeed.rs` (no passphrase) | the node id `aezeed.rs`'s test names |
| Core Lightning hsm_secret, plain | a 32-byte `hsm_secret` put in Files; Lightning node key only; public node id | made for Faraday (F228) | the node id `faraday-samples` gives, which `faraday-keys` derives |
| Core Lightning hsm_secret, encrypted | the same secret sealed by libsodium under `faraday` | the plain sample's node id | the same node id |
| Core wallet.dat, plain | a regtest descriptor wallet's `wallet.dat` put in Files; the Read a Bitcoin Core wallet tile opens with it read, whole, its private keys checked | made by Bitcoin Core (`tools/vectors/core-wallet/plain.dat`) | Core's `listdescriptors` and `getwalletinfo` of it (`plain.json`) |
| Core wallet.dat, encrypted | the same kind of wallet encrypted by Bitcoin Core under `faraday`; read with none, whole with its keys not checked, and with `faraday`, checked | `tools/vectors/core-wallet/encrypted.dat` | its `encrypted.json` |
| Core Lightning hsm_secret, words form | a zero passphrase hash then the guide key's English words; the same words typed, with none and with `faraday` | the Core Lightning node of the guide key and of every other English words sample (the sample words and the abandon vector), with none and with `faraday` | those node ids |

**With a passphrase.** Every key form that takes a passphrase (BIP-39,
SLIP-39) is public twice: with none, and with `faraday` (§6.2). Both
fingerprints are in the public set; the vectors' own passphrases
(`TREZOR`, the Japanese case's) are used only by the test that checks
the sample against its vector, since Practice never takes another
passphrase. codex32 and a master seed take none.

Not separate samples, decided: **SeedQR and CompactSeedQR** are
spellings of words: Use a sample on a scanner that takes a seed hands
over a sample's Standard SeedQR digits, so the scanner's own decoding
runs; **xprv, WIF**: Faraday loads no key from them; **a vault**: §5.3;
**a BIP-85 child**: disabled in Practice (DEMO §4).

**Loading a set.** A set's tick loads exactly its threshold, the parts
the vector gives, and so the key; not one short. Practising the last
part is Add a key's job, with Use a sample filling the next part (§6).

**Paths** (all through what a typed or scanned key takes, never a new
one): words, through `Keys::add_words_with`; SLIP-39 shares and a
codex32 or Seed XOR set, through `inbox::Secret::add` (words,
`slip39_seed` then `add_seed`, `codex32_seed` then `add_seed`); the
cipher seed, through
`faraday_keys::lightning::node_from_aezeed`.

**Constraints already in place.** New key's handout (§7) and
`makes_secrets` (DEMO §4) are unchanged in what they refuse: SLIP-39,
Seed XOR and codex32 *splits* of a key held stay disabled (fresh
randomness), and so does Show for a node's private key. Loading a
sample set is not a split: its parts are published. DEMO §6's LND
cipher seed row opens in Practice, and `node_from_aezeed` refuses a cipher
seed whose node id is not in the public set (`Keys::is_public_node`).

### 5.2 Wallets

The testkit's wallets, testnet, coin type 1, over the test seeds bacon,
zebra and summer: Savings (2 of 3), Spending, Taproot, Nested SegWit,
Legacy, Nested multisig, Legacy multisig, Taproot multisig, Inheritance,
Taproot tree (`testkit::kits`). Also, decided:

- **MuSig2** (`testkit::musig_policy`): its keys are the three test
  seeds; MuSig2 is open in Practice.
- **3 of 5** (`testkit::three_of_five`): its five keys are master seeds
  01…01 to 05…05, keys with no words; they load as keys and join the
  public set. It has no spend.

A wallet's tick loads the wallet and every seed of it that is a sample
(`Session::add_wallet`, then the keys). Each wallet sample carries its
unsigned spend where the testkit makes one (`testkit::unsigned`,
`musig_unsigned`), for §6.

### 5.3 Other inputs

- **Passphrases and passwords**: `faraday`, everywhere (§6.2).
  `demo::PASSPHRASE` becomes `"faraday"` and stays in `faraday-core`;
  `PASSPHRASE_WORDS` goes.
- **A vault file**: a vault made like the testkit's
  (`testkit::test_vault`: test key 1 and the Savings wallet) under the
  one passphrase `faraday`, as a literal file.
- **A signed message**: one made by sample Spending's first receive
  address, as a literal; **an address**: Spending's receive address 0.
- **A TOTP setup code**: the testkit's `ENTRIES_FILE` first line (RFC
  6238's published example secret).
- **Check a signer's pair**: three PSBTs made from sample Spending and
  sample key 1: its unsigned spend as Sent, that spend signed by the key
  as a clean Returned, and the clean one with one proprietary pair
  (prefix `device`, subtype 1) as a second Returned. Both of Check a
  signer's scanners offer them, as Load sample PSBT: the Sent scanner
  hands over the Sent; the Returned scanner hands over the clean one, and
  the proprietary one while the Returned card holds the clean one, so two
  presses show both results.
- **Check a signer's pair signed elsewhere**: `demo-regtest.psbt` as Sent
  and `signer-random-nonce.psbt` as Returned, signed by the "abandon …
  about" key, which Practice does not load at the start, with a nonce RFC
  6979 does not give. Both scanners offer it, as Load sample PSBT, signed
  elsewhere; the Result carries the key's row **Load the seed** (SIGNER-CHECK
  §12).
- **Check a timestamp**: the OpenTimestamps proof of the US Commerce
  Department's gdp2q25-2nd.pdf (`gdp2q25-2nd.pdf.ots` of the reference
  client's examples, `tools/vectors/opentimestamps/`), which reaches its
  Bitcoin block through SHA-256 only; the SHA-256 of that file, in hex,
  which the tile's hash field takes in place of the file; and the real
  80-byte header of block 912095, the block the proof names, in hex. The
  tile opens with the three taken and the proof counted. The block header's
  scanner offers the header as Load sample block header. A test checks that
  the header's double SHA-256 is the block's hash and that the proof's path
  from the file's hash ends at the header's merkle root.

### 5.4 Where they live

- A new crate, core/faraday-samples, of public data only: `&str`,
  `&[u8]` (the vault, `include_bytes!` of a file in the
  crate) and fingerprints as `[u8; 4]`, in the types
  `faraday_core::samples` defines (`SampleKey`, `SampleWallet`,
  `Samples`, plain structs of `&'static` fields). Its one item:
  `pub static SAMPLES: Samples`. It parses nothing and derives nothing,
  so the key boundary's clippy entries have nothing to refuse there.
- Names on screen are not in the crate: each sample carries a key into
  `core/faraday-strings/src/en/` (§8).
- `Faraday::samples: Option<&'static Samples>`, set by Faraday Demo (in
  its own window and inside the Starter, F126). With
  `None` (the stick, the Pi, the Faraday the Starter holds for Transfer
  and Learn)
  no pill, no sheet and no Use a sample is drawn or acted on.
- **Gate**: the crate, not a feature. `tools/lint-keys-tests.sh` gains
  a third check: `cargo tree -i faraday-samples` over faraday-stick,
  faraday-disk, faraday-grant, faraday-boot and the Starter's own crate
  `faraday-starter` (normal edges, every target) must find nothing. The
  desktop depends on it normally, and the Starter's binary
  (`faraday-starter-shell`) through `faraday-demo` alone, since
  Faraday Demo runs inside it (F126); faraday-core never does.
- **The test** (faraday-samples' tests/, faraday-core's `testkit` as a
  dev-dependency): every word sample's fingerprint equals what
  `Keys::add_words_with` gives; every wallet's descriptor equals the
  testkit's; every unsigned spend equals the testkit's bytes; every
  vector sample equals its vector file read at test time (words,
  shares, strings, seed, xprv where the vector has one); the vault
  opens under `faraday` to what the table says;
  the cipher seed's node id is the one `aezeed.rs`'s test names; and
  the handout list holds every length New key offers.
- `demo::SEEDS` and `demo::words` move into the crate; `demo.rs` keeps
  `PASSPHRASE`, `makes_secrets` and `demo_refuses`.
- The testkit stays a test-only feature (F70, `docs/KEYS.md`); the
  desktop's dev-dependency on it is unchanged.

## 6. Use a sample

In Practice, with `samples` set, each step below hands **Use a sample** to
the host strip while its field is empty, and the scanner
its sample (owner, 2026-10-24; §6.3). A
press puts the sample into the step through the function the step's
own input already calls, as if typed or scanned, and the flow goes on
as it would. Which sample, decided: **the next one not used**, by a
cursor on the step's state that a press moves (no picker); a press
again replaces it with the next, wrapping. "Not used" means not
loaded, and for a set, not yet begun.

**Placement.** In Faraday Demo's host strip (DESIGN §4.19,
§6.3), never inside the field or the scanner's band: the field keeps its
caret and placeholder as in every mode. Never drawn on Mainnet,
Testnet, Signet or Regtest. The scanner's button
says what it hands over (Load sample PSBT, wallet, seed, share, key,
SeedQR, code, address). Every scanner that takes a file offers it; a
step that asks for the transaction (the Spend tab's What do you have?,
its first step's shortcut, Write the payment) also hands the card Load
sample PSBT, which hands over the same spend and takes the same path as
a scan of it. The same
transaction read again is the file already in Files, not a second copy.

**The same value again.** Where a flow asks again for a value a sample
filled, the button fills the matching one, read from the state that
already holds it: the next share of the set begun (`forms::Parts`), the
SeedQR of the key a copy check names, a passphrase (always `faraday`,
§6.2). Nothing new is kept for it. A value the person typed is theirs
to remember, as for real.

### 6.1 The field's inner action (faraday-ui)

Since 2026-10-24 (owner) the button stands outside the field, and
since 2026-10-25 in Faraday Demo's host strip (§6.3); it shows while the
field is empty and the person has not typed in it, and a press in the
field no longer hides it. The rest of this section, the table of steps
and what a press puts in, stands.

- `Ui::field_action(x, y, w, h, label, action)`, drawn by every entry
  field of the table below (DESIGN §4.3), inside the field's box: a
  secondary-styled chip, left-aligned at the field's text inset,
  vertically centred, labelled "Use a sample"; its hit target is the
  chip, at least the touch floor's height on compact and the field's
  height on wide. The field's caret and placeholder are not drawn while
  the chip shows.
- **Shown** while the field is empty and the person has not typed in it
  this visit; a press in the field focuses it and leaves the aid
  standing; emptying the field again does not bring it back until the
  step is left and opened again. Pressing the aid fills the field and
  the aid goes.
- **A secret filled by a sample** (a seed's words, a share) is drawn
  unmasked in Practice: samples are public. Typing into the field masks it
  again as the field does today.
- Where the strip is narrow, its label is "Sample" (`samples_aid_short`;
  `docs/DESKTOP-HOST.md` §3).
- The state lives on the step's state beside its field, not in the
  drawing memo: for a passphrase field, the pass field's own state (what
  it holds and its last edit), which `faraday_pass_field::Read::chip`
  reads and `faraday_present::aids::Aids::pass_chip` hands the strip.

On `next` the steps of Add a key (words, parts), New key's Key card, Convert a seed's aezeed card and its Check my copy, My seed makes my wallet's Seed card, passphrase and Compare, and Make codex32 shares' entry are `app/features/faraday-add-key` (`sample.rs`), `faraday-keygen` (`practice.rs`), `faraday-convert`, `faraday-seed-checks` and `faraday-codex-shares`; each only declares its aids (`Present::aids`, `ShowFlow::aids`), the sample data is `PracticeSamples::texts`, and Use faraday is `faraday-pass-field`'s `Msg::UseFaraday`. The paths below are `main`'s.

| Step | Where (file, function) | What a press puts in |
|---|---|---|
| Add a key, BIP-39 words | `faraday/faraday-core/src/screens/entry.rs` `entry_form`, `entry_words`; `forms.rs` `Form::Words` | the next word sample of the word count chosen (`word_count_row`), as typed words |
| Add a key, SLIP-39 / codex32 / Seed XOR | the same; `forms.rs` `Parts` | the next part of the set begun; with none begun, part 1 of the first set not loaded |
| The scanner: a seed, a part, a wallet's missing key, the Spend tab's envelope | `faraday/faraday-core/src/screens/sheets.rs` `scan_sheet`; `qr_view.rs` `ScanPurpose::Seed`, `KeyPart`, `WalletKey`, `Intake`; handed to `Faraday::scanned` | Seed: a word sample's SeedQR digits; KeyPart: as Add a key; WalletKey(n): the sample whose fingerprint is a missing key of wallet n (no tile when none is); Intake: the unsigned spend of the first loaded sample wallet, else Savings' |
| The scanner: a file (a wallet, a PSBT) | `ScanPurpose::Files` from any screen | Restore: the next sample wallet not loaded, as its descriptor; Spend and Decode: the unsigned spend of the wallet in hand, else of the first loaded sample wallet |
| The scanner: a copy to check | `ScanPurpose::CheckCopy(fp)` | the SeedQR of key `fp` when it is a sample; no tile otherwise |
| The scanner: Check a signer's Sent and Returned | `ScanPurpose::CheckSent`, `CheckReturned` | §5.3's pair: the Sent; the clean Returned, then the one with a proprietary pair while the card holds the clean one |
| The scanner: a TOTP code | `ScanPurpose::VaultEntry` | §5.3's setup code |
| The scanner: Check a timestamp's block header | `ScanPurpose::OtsHeader` | §5.3's header, as hex |
| Tools: Check a timestamp, in Practice with no proof in Files | `faraday/faraday-core/src/ots_check/mod.rs` `open_sample` | §5.3's proof, file hash and header, taken |
| Tools: Read a Bitcoin Core wallet, in Practice with no wallet file in Files | `faraday/faraday-core/src/core_wallet/tool.rs` `open_sample` | the plain and the encrypted `wallet.dat` put in Files, the plain one read |
| Scan a key (a wallet's missing key) | `faraday/faraday-core/src/scan_key.rs` | as WalletKey above |
| Restore, seeds first: a cosigner's account key | `faraday/faraday-core/src/seeds/mod.rs` `Focus::Cosigner` | the account key, at the path chosen, of the next sample seed not among the wallet's |
| The Spend tab's words | `faraday/faraday-core/src/spend_backup/mod.rs` | as Add a key |
| New key, a typed key | `faraday/faraday-core/src/keygen/mod.rs` `kstep::TYPED` | as Add a key |
| The Vaults screen with no vault | `Screen::Vaults` | the sample vault, into the Inbox as an item of the session, not written to disk |
| Lightning node key, An LND cipher seed | `faraday/faraday-core/src/lightning/mod.rs`, `lightning/screen.rs` | the sample cipher seed's 24 words |
| Check a signed message; Check an address | `faraday/faraday-core/src/screens/check_message.rs` | §5.3's message; §5.3's address |
| Check a multisig setup, the Setup card | `faraday-seed-checks` `Press::Sample`, answered by `faraday-strip` `load.rs` `sample_setups` (main's `use_sample`) | the sample wallets of several keys, put in the Inbox as files that stand in the Setup card's pick (`main`'s last sample, the first with its checksum changed, is not carried: a file that does not read is no row of the pick) |
| Tools: Convert an xpub, empty | `faraday/faraday-core/src/samples/put.rs` `tools_use_sample` | the account key of the first sample single-key wallet, typed in |
| New key, the dice entry, twelve words named directly by the rolls | `faraday/faraday-core/src/samples/put.rs` `dice_use_sample` | the guide's rolls (`tools/vectors/entropy/dice.json`), pressed one by one; they make Guide key · 3dca6805 |

Not offered, decided: New key's sources (dice but for the guide's rolls
above, coins, cards, hex, camera): the person makes the entropy and §7 replaces the result;
Sign a message's text, a wallet's name, a vault entry's title and
notes, Set the time, the calculators but Convert an xpub: free input, not a sample; Silent
payments' Check a payment: no sample transaction pays a silent
address; every passphrase and password: §6.2.

**Cost.** Whether the chip shows and which sample is next are lookups:
fingerprint literals against keys loaded (`Keys::position`) and
against what the state keeps (a wallet's missing keys are kept on it).
Nothing is derived while drawing. A press derives through the step's
own path, with the handler's `Compute`.

### 6.2 Every passphrase field offers `faraday`

In Practice every passphrase and password field works as it does outside
Practice: empty, typed by the person, masked, with the eye and with the
caution line "Never type a seed that holds real bitcoin here." under it
where the shell is online. In addition an empty field hands the host
strip **Use faraday** (owner, 2026-10-24; §6.3); a
passphrase and its repeat hand one, which fills both where they are
empty. Nothing is drawn inside the field, which keeps its caret and,
where it is optional, its **No passphrase** pill. It is gone once the
field holds something. A press on it puts `faraday` (all lowercase; owner, 2026-10-22)
in the field, drawn unmasked in the mono face inside a code box (a
token-padded, tinted, rounded box, as inline code is drawn), so its
exact characters are plain; the eye is not drawn on it. A press in that
field lets the person clear or replace it; what the person types is
masked and is theirs. A second field that types a passphrase back, and
an unlock, offer the same chip, so `faraday` is always one press away,
and "The two passphrases differ" shows only when they do. Optional
fields stay optional (**No passphrase** as before). The Load samples
sheet and the Learn page each say once what the chip is: "In Practice, the
sample passphrase is" followed by `faraday` in the same code box. No
field explains it.

The KeePass export's passphrase has no chip: `faraday` is under its
minimum of 8 characters, which is unchanged, so it is typed by the
person, masked, with the eye and the caution line.

`Faraday::demo_passphrase()` (true in Practice) is the one test;
`Faraday::pass_chip` and `pass_chip_draw` draw the chip and
`Action::PassChip(PassField)` fills the field. Nothing is prefilled and
no typing is swallowed.

| Field (`demo::PassField`) | Where |
|---|---|
| `KeyGen(0 or 1)`: New key's BIP-39 passphrase and its repeat | `faraday/faraday-core/src/keygen/mod.rs`, `keygen/screen.rs` (`KPassField`) |
| `Entry`: Add a key's passphrase | `faraday/faraday-core/src/screens/entry.rs`, `compact/screen.rs` |
| `SeedCheck(0 or 1)`: My seed makes my wallet's passphrase and its repeat | `faraday/faraday-core/src/seed_check/screen.rs`, `act.rs` (`fill_demo_pass`) |
| `SeedRead(0 or 1)`: a seed read's passphrase and repeat | `faraday/faraday-core/src/seeds/read.rs` (`Sheet::SeedRead`) |
| `InboxWallet`: the passphrase of a seed in Files made a wallet, and its repeat | `app/composites/faraday-files-area/src/potential.rs` |
| `Slot(0 or 1)`: Make a new wallet's passphrase slot | `faraday/faraday-core/src/create.rs` (`pass_slot`, `pass_focus`) |
| `Phrase(i, again)`: Create a vault's passphrases (every slot) and their repeats | `faraday/faraday-core/src/vault/mod.rs` (`CreateForm::phrases`), `vault/screen.rs` |
| `Unlock`: unlock, the boot import's passphrase | `vault/mod.rs` `Focus::Passphrase` (`Sheet::Import`, the passphrase step only; the list step is a card on Files, F328) |
| `Prompt`: a passphrase prompt | `vault/mod.rs` `Focus::Prompt` (`Sheet::PassphraseSeeds`); not the KeePass export's |
| `Unlock`: the Spend tab's vault passphrase | `faraday/faraday-core/src/spend_backup/mod.rs` |
| `Check`: Check my copy's passphrase | `faraday/faraday-core/src/screens/backup.rs` (`check.passphrase`) |
| `Password(k)`: a vault entry's password field | Vault contents' entry form (`vault/screen.rs`) |
| `Aezeed`: an aezeed's passphrase | `faraday/faraday-core/src/lightning/mod.rs` |
| A KeePass export's password: no chip | the vault's KeePass export (`vault/out.rs`) |

**Generate with dice** (§7.1) still takes the rolls and shows the
words; when the last word is in, both fields take `faraday` in place
of them, and the card's one line says so (`vault_demo_uses_public`).
"or type your own below" stays beside it.

**Refusals of a weak passphrase.** There are none to loosen: Faraday
refuses an empty passphrase and a repeat that differs
(`Vaults::phrase_ok`, `pass_pair_differ`), and measures
strength only for words the dice made (`Vaults::phrase_bits`; a typed
passphrase's is not measured). The dice count (how many rolls make a
word, how many words) is unchanged. In Practice `phrase_bits` gives `None`
for `faraday` (the dice's words are dropped), so no strength line is
drawn for it and the "weakest passphrase" line is left out while every
passphrase is `faraday`; `PASSPHRASE_WORDS` goes. Outside
Practice nothing changes: a test types a short passphrase on Testnet and on
the stick and sees it taken as typed, masked and editable, with the
dice's strength line where the dice made it.

### 6.3 What the strip holds

Everything that exists only for Practice stands in Faraday Demo's host
strip at the window's foot, under "Practice", in the host's own look
(F118, `docs/DESKTOP-HOST.md` §3); it shows only the aids of the screen
or sheet on show. A page's or sheet's `present` hands each item to the
frame (`faraday_present::aids`: `Present::aids` into `Aids`, a step flow's
`ShowFlow::aids`, each composite's `Hands`), which stands the aids of the
sheet on show, else the page, in the strip; nothing practice-only is drawn
in a page. Practice is the one condition (owner, 2026-10-24): in Testnet,
Signet, Regtest and Mainnet, on Faraday Demo too, the aids are gone, and
the computer's dice rollers are Practice's alone (`Faraday::roller_offered`).

| Screen | Element | Why it is practice-only |
|---|---|---|
| Add a key (and the Spend tab's Type the words) | **Use a sample** | Puts a public sample in place of the person's own key |
| Add a key | **Use faraday** for the BIP-39 passphrase | Practice's public passphrase (§6.2) |
| Add a key's words, a Restore slot's, New key's typed key | **Paste words**, in Practice and on the test networks (Ctrl+V too) | A whole key's words from the clipboard, checked as typed (F75) |
| New key, a typed key | **Use a sample** | As Add a key |
| New key, the Key card | **Use faraday** for the passphrase and its repeat; the line "Lock in adds sample ... in place of these words", or "These words are sample ..." for words that are a sample's own | The public passphrase; the line says Practice replaces the key made, or keeps a sample's words (§7) |
| New key, the dice entry | The dice roller, "Rolled by this computer" | The computer's dice stand in for the person's own (F96) |
| Make codex32 shares, the entry | Its own card: **Use a sample** | `docs/CODEX32.md` §12 |
| Make codex32 shares, the cards after the entry | "Practice puts sample NAME in place of these strings" | Practice replaces the strings made (`docs/CODEX32.md` §12) |
| Vaults, no vault in Files | **Use a sample** (the sample vault) | A public file in place of the person's own |
| Create a vault | **Use faraday** for each passphrase and its repeat; the Generate with dice roller; "Practice puts faraday in place of these words" | §7.1 |
| Unlock; the boot import's passphrase; a passphrase prompt; the Spend tab's vault passphrase; the backup flow's unlock | **Use faraday** | §6.2 |
| Vault contents, an entry's password; Make a new wallet, a slot's passphrase; a seed read's passphrase sheet; the potential wallet's sheet | **Use faraday** | §6.2 |
| The scanner, every purpose that takes a sample | **Load sample seed**, **share**, **key**, **wallet**, **PSBT**, **SeedQR**, **code**, **Krux code**, **address** | A public sample in place of a scan |
| The Spend tab: What do you have?, the first step's shortcut, Write the payment | **Load sample PSBT** | A public transaction in place of the person's own |
| Restore, seeds first, a cosigner's box | **Use a sample**, for the first empty box | A public account key in place of a cosigner's |
| Lightning node key, the LND cipher seed | **Use a sample**; **Use faraday** for its passphrase | LND's published seed |
| Explore, Find an address | **Use a sample** | The sample address |
| Back up, Check my copy | **Fill words**; **Use faraday** for the passphrase typed back | The sample's own words |

What stays where it is: **Samples** and its sheet stand in the host
strip after the sticks and open over the app as the mode's. Check a
signed message's Tools tile takes the sample message (in Practice with no
message in the Inbox the sample stands in). The dimmed actions of
§2 stay on their screens, dimmed. "Never type a seed that
holds real bitcoin here." stands under every field that takes a seed, in
every mode on an online shell. The toast "Added sample ... in place of the
key made" is a notice, in no column. The Practice · Testnet pill and the
mode sheet stay in the app's top bar.

## 7. New key in Practice

Every source still runs and shows its words. At Lock in, the key made
is replaced by the next handout **of the word count chosen**:
`Keys::next_handout(words: u8)`, the first handout of that length not
loaded (§5.1: eleven of 24, four of 12, two each of 15, 18, 21). The
Key card's line, a statement of fact in the warning tone as now
(`keygen/screen.rs`): "Lock in adds sample ocean ×12 (1a2b3c4d) in place
of these words"; after Lock in, the toast "Added sample ocean ×12
(1a2b3c4d) in place of the key made". With every handout of that length
loaded, Lock in is dimmed (`demo_refuses`, `Action::KLock`). Ticking in
Load samples skips nothing: the handout takes the first not loaded,
whatever loaded it; a handout counts as loaded with or without
`faraday`. A passphrase chosen on the Key card is `faraday` (§6.2),
and the handout is added with it. A typed key (`KeyGen::typed`) is not
replaced.

Words made that are a sample's own, word for word (the guide's dice
rolls make Guide key · 3dca6805), are kept as made (F143): the Key
card's line reads "These words are sample Guide key · 3dca6805", Lock in
is not dimmed for them, and it adds them as made, with the passphrase
chosen; after Lock in the same line stands under the fingerprint.
`Faraday::made_sample_now` compares the words made with the samples'
words (a lookup); the store still takes only the public set's
fingerprints, so nothing else is let through.

### 7.1 Generate with dice in Practice

**Generate with dice** on Create a vault is open: the person rolls and
types the numbers, and the words appear as on the device. When the last
word is in, both passphrase fields hold `faraday` in place of the rolled
words, and the card says so in one line (`vault_demo_uses_public`), as
New key's Key card does. No strength line is drawn for it. On Faraday
Demo the dice roller (F96), in the host strip (§6.3), rolls into the same
entries for New key's dice and Generate with dice; the outcome is
unchanged: the sample, or `faraday`. `faraday` is `demo::PASSPHRASE` in
`faraday-core/src/demo.rs`, the one constant every Practice passphrase
field and the samples (`faraday-samples`, the sample vault and backup)
use. SLIP-39 shares are not New key: they stay disabled, since no sample
stands in for a dealt set of shares.

### 7.2 The backup plan in Practice

The plan's form choices that need a split (Seed XOR parts, SLIP-39
shares) are dimmed in its multi-choice lists, so a plan made in Practice
is one whose checklist can be finished there. A plan read from a vault
made elsewhere that names such a form keeps its item, with its Make
action disabled; the item can be marked done by hand as any copy made
away from the device is.

## 8. Strings

All in `core/faraday-strings/src/en/`, each with its doc line as
the file has them.

## 11. Settled with the owner (2026-10-22)

1. A lock comes back in the mode the person was in, a test network as
   Practice; leaving a mode is always a choice made on the pill.
2. Practice's addresses are real testnet addresses: the broken checksum
   goes (§2 item 4).
