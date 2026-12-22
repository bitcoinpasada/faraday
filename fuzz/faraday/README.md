# Fuzzing: Faraday's own targets

`cargo fuzz` targets for the parsers that live in Faraday's own
crates, each reading something the device did not write: a stick's
filesystem and files, a scanned code, a camera frame, a screen's EDID, a
USB device's descriptor, another wallet's file. The parsers in the shared
crates (camera frames, PSBTs, descriptors, keys, key shares, JSON) are
fuzzed from `fuzz/` (`fuzz/README.md`).

The targets are split from `fuzz/` by build weight. A target there builds
in about 2 minutes from a cold target directory, one here in about 5,
because these targets pull in the application's crates and their
dependencies. A single crate would make every `fuzz/`
target pay the larger build, and saves time only when both are built cold.

This runs on a developer's machine and nowhere else. There is no hosted
CI. The run before a release is `just fuzz-release`, which runs these
targets and those of `fuzz/` (`fuzz/README.md`, "Before a release").

## Setup

`cargo-fuzz` and the dated nightly that `fuzz/faraday/rust-toolchain.toml`
pins (the same as `fuzz/rust-toolchain.toml`), both at user level; the
workspace itself stays on its pinned stable toolchain.

```
cargo install cargo-fuzz --locked
rustup toolchain install nightly-2026-10-13 --profile minimal
```

(The date is the one in the file; the recipes read it from there.)

## Running

From the repository root:

```
just fuzz-list                          the targets of both directories
just fuzz fat                           one target, 60 seconds
just fuzz classify_file 300             one target, 300 seconds
just fuzz-release                       every target of both, 10 minutes each
```

`just fuzz` finds the directory a target is in and runs
`cargo +NIGHTLY fuzz run --fuzz-dir fuzz/faraday TARGET -- -max_total_time=N`
from the repository root, NIGHTLY being the pinned one. Pass `--fuzz-dir
fuzz/faraday` to `cargo +NIGHTLY fuzz` directly for anything libFuzzer can
do that the recipe does not pass through. Run from inside this directory, `cargo fuzz` finds `fuzz/` instead;
that is why the recipe passes the directory.

This crate is its own workspace, so a sanitizer build shares neither the
lock file nor the target directory with the rest of the repository.
Everything it builds lands in `fuzz/faraday/target`. Its `Cargo.lock` is
committed and was made from the workspace's, so the targets fuzz the
versions that ship (a fresh resolution picks a newer release candidate of a
pinned crate that does not build). `cargo-fuzz` has no `--locked`, so the
recipes run `cargo metadata --locked` on it first. To regenerate it, copy
the root `Cargo.lock` over it and run `cargo +NIGHTLY metadata
--manifest-path fuzz/faraday/Cargo.toml`. Its dependencies are vetted with
the workspace's (`docs/deps/libfuzzer-sys.md`).

The run before a release, the corpora kept and published, and how to
reproduce a release's run from its commit are in `fuzz/README.md`,
"Before a release".

## Layout

- `fuzz_targets/` — one file per target.
- `corpus/<target>/` — the seed inputs, committed, all with an extension.
  A run adds its own entries beside them, named after their SHA-1 and
  ignored by git. `just fuzz-release` grows its corpus elsewhere
  (`fuzz/README.md`, "Before a release").
- `artifacts/<target>/` — an input that crashed. Committed ones have an
  extension and a name: the minimized reproducer of a crash, kept after
  it is fixed. What libFuzzer writes for itself (`crash-<sha1>`, `oom-…`,
  `slow-unit-…`) is ignored.

Inputs that once crashed a target belong in its corpus, so they keep being
run.

## The targets

Targets that drive a feature whole (`app_scanned`, `decode_tx`,
`inbox_found`) run it on the test support's device on testnet
(`tools/faraday-app-test`); no shipped binary links it.

| Target | What it feeds |
|---|---|
| `fat` | `faraday_fat::Volume::open` with the input as a partition image: the boot sector, the FATs and the root directory. Every file listed is read, then a file is created, renamed, deleted and wiped, the label set, the free space zeroed and the volume made empty, so the write paths walk the same structures; a file read before them reads the same after. The seeds are a FAT12 and a small FAT32 image. `boot_sector_label` reads the first sector alone. |
| `read_wallet` | `faraday_intake::wallet::read_wallet` with the input as text: a single-key file, a Caravan config or an Electrum wallet file. The JSON reader under it is fuzzed on its own in `fuzz/` (`json`). |
| `classify_file` | `faraday_scan_part::classify` (`app/parts/faraday-scan-part/src/files.rs`), which Files runs on every file that comes in: the vault, sheet, PSBT, KDBX, EFI image, GPG, signed message, multisig share, Core wallet, wallet, key line, KEF, words, entries, seed part and raw transaction readers in order. The first byte picks the name's extension. |
| `inbox_found` | Several files at once: the input split at each `0x1e` byte, each given to the session owner (`app/owners/faraday-session`) as a stick's file put into the Inbox, which puts together what was found after each (multisig shares merged, SLIP-39 and codex32 groups recovered and given a fingerprint, cosigner keys read). SLIP-39 shares that ask for more than the base number of PBKDF2 rounds are left out. Loading what was found belongs to a composite on `next` and is not reached. |
| `qr_assembler` | Scanned parts: the lines fed to one `faraday_qr::Assembler` (BBQr in base32, hex and inflated; numbered parts), a finished transfer kept as the Inbox keeps it; the whole text to `classify_text` and the transaction-in-hex reader; the bytes to the Faraday file envelope. |
| `ur_registry` | `faraday_qr::registry::read` for each UR type the registry reads (the first byte picks it) and `cbor::Value::decode`. The fountain decoder under it is `ur_receive` in `fuzz/`. |
| `png_qr` | `faraday_files::qr_in_png`: the `png` decoder, the size limit and the QR decoder over what it makes. |
| `app_scanned` | The scan feature (`app/features/faraday-scan`) asked for each kind of scan in turn (the first byte picks it) on the test support's device, every line sent as a code of the camera's stream, then the text pasted: the scan part's assemblers, numbered parts, secret checks and classifier. The flows a scan hands its result to are not reached. |
| `edid` | The kernel's boot parameters (the EDID inside them) and an EDID as a monitor, a KVM or the Starter's display check hands it over (`core/faraday-paper/src/edid.rs`). The Secure Boot byte's reader is private to the stick adapter on `next` and is not fuzzed. |
| `hid_ranges` | `hid::ranges` over a USB touchscreen's HID report descriptor; the stick adapter's `hid.rs` (`adapters/faraday-stick-adapter/src/hid.rs`) is included by path. |
| `v4l2_luma` | A frame as a camera's driver hands it over: the format, width, height and stride it claims, then the buffer, through `luma`, `chroma` and the two downscales; the V4L2 adapter's `convert.rs` and `abi.rs` (`adapters/faraday-v4l2/src/`) are included by path. |
| `bip39_words` | `Mnemonic::parse`, the typed reading (each word matched by `faraday_word_grid::typed_index`, then `faraday_keys::words::from_indices`) and `faraday_intake::file_words` over text, in the language the first byte picks. |
| `kef` | Krux's encrypted code: `recognize` and `unwrap` over any bytes, and `open_with_key` under a fixed key on what unwraps, never past the inflate limit. |
| `plan_text` | A backup plan's text as a vault file keeps it: `faraday_plan::Answers::from_text` for four wallet shapes and `Note::from_text`; what reads is written and reads back as the same. |
| `ots` | OpenTimestamps proofs: any bytes read as a proof and as a block header, and a proof that reads is walked against a fixed real header from its own digest and from a wrong one. |
| `sqlite` | `faraday_sqlite::Database::open` over any bytes, then every table read as two blob columns (read twice, the same rows) and the check that only `main` holds records. Seeds are databases SQLite made (`core/faraday-sqlite/tests/make_fixtures.py`). |
| `vault_header` | `faraday_vault::file::inspect` over any file. |
| `keyfile` | `faraday_vault::kdbx::keyfile::read` over any file a person chooses as a vault's key file. |
| `keys_xprv` | `Keys::add_xprv` over any text on both networks; a key that reads must load with its own fingerprint written before it and be refused with another fingerprint and with a path (seeds are vector 1's keys and hex seeds), and `parse_hex_seed` over the same text (what reads loads as a seed). |
| `vault_entries` | `entries::parse` and `totp::parse`: a vault entries file and a TOTP setup code. |
| `files_proto` | The disk process pipe: `Response::decode` and `Request::decode`, each decoded value encoded and decoded again to the same value, and the framing read as a stream. |
| `vault_parts` | `faraday_files::finish_vault_writes` over a part file of the input's bytes, under a `.kdbx` name and another: the whole-vault check reads it, and what stays is the same bytes. |
| `release_sums` | `faraday_sb::release::check` on sums and a signature from the input, each also beside the fixture's other half, against the GnuPG-made test release key (F134): what it takes, `verify_detached` takes too. |
| `pe_image` | `pe::image_hash`, `check` against a fixed key's certificate and against a certificate from the input, `sign` and `x509::read` on the input as a certificate. |
| `pe_transplant` | `pe::transplant` against a fixed release PE (`faraday-sb`'s `tests/vectors/tiny.efi`) and `pe::signer`, on the input as a signed boot file: whenever it is taken, what is built has the release's image hash and is the release's bytes but for the checksum, the certificate-table entry and the table. |
| `contents` | The TOML inside a vault: `read_plan`, `read_codex32_facts`, `read_child_facts`, `read_xor_facts` and `read_slip39_facts`; a value read is written again and reads back as the same fields. |
| `handwriting_page` | `faraday_handwriting`'s `find_words`, `read_page` and `read_page_with` (with a four-word list of the caller's) over a frame of at most 96 by 96 cut from the input. |
| `handwriting_crop` | `faraday_handwriting`'s `read_crop` and `clean_crop` over a width, a height and a grey crop cut from the input, with a four-word list; and `word_logits`, `log_softmax` and `word_scores_in` over the same bytes as an ink map. |
| `image_list` | `faraday_payload::ImageList::parse` over any bytes, the release's `IMAGES` list. |
| `core_text` | Readers of text in the application: Explore's `faraday_addresses::parse_path`, the settings' `parse_version_output` and `faraday_keys::words::parse` in each language. The time zone reader is private to faraday-settings on `next` and is not fuzzed. |
| `core_wallet_records` | `core_wallet::read` over the records of a Bitcoin Core descriptor wallet: a flags byte (the passphrase `faraday`, the mode's network, the application id as written), four bytes of application id, then records of a one-byte key length, a two-byte value length, the key and the value. |
| `decode_tx` | `faraday_psbt::transaction::decode` on the input, then the input as hex given to the Decode feature (`app/features/faraday-decode`) as a scanned code, which decodes the transaction with no prevouts under the test session's wallets. |
| `qr_specter` | `faraday_qr::specter::parse`, the `pNofM text` header of a Specter animated QR part. |

`classify_file`, `inbox_found`, `read_wallet` and `png_qr` take inputs up to
a megabyte under `just fuzz-release` (`tools/fuzz-release.sh` sets the
limits), since the 4 KiB libFuzzer default cannot show a size that
multiplies. For the same reason the others of the stick's file readers run
with `-max_len=262144`.

Not fuzzed here: the Windows camera converters, the stick
adapter's evdev and keyboard readers (the kernel shapes what they read), and
the Windows writer pipe and BitLocker helper (a line protocol with fixed
line limits).

Not brought to `next` yet, so not fuzzed until their code is: `main`'s
`gpt` (the Starter's GPT reader),
`starter_udisks` and `starter_windows` (the Starter's readers of what
Linux and Windows answer), `recovery_key` (the BitLocker recovery key's
check), `storage_read_parts` (the storage adapter's read in pieces, private
on `next`) and `memory_kept` (the app's kept list, which `next` rewrites).
Each comes back with its target and its corpus from `main` at
`d89dde5de`.
