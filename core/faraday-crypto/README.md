# faraday-crypto

The bottom crate. It holds secrets in memory and is the one place the other
crates call for hashes and key stretching. It has no signing, no curve
operations and no random number generator: entropy is handed in by the shell.

## What it computes

- `sha256`, `hmac_sha256`, `hmac_sha512`, `pbkdf2_hmac_sha256`,
  `pbkdf2_hmac_sha512` (`hash.rs`), `blake2b` and `scrypt`.
- `work.rs`: the `Compute` token and the kinds of costly work
  (`docs/COMPUTE.md`).

## Written in this crate

- `scrypt.rs`: scrypt (RFC 7914) over the PBKDF2 below it. One caller:
  aezeed's passphrase stretch.

SHA-256, HMAC, PBKDF2, ChaCha20-Poly1305 and BLAKE2b (`blake2b.rs`, a
wrapper over `blake2`'s block core; one caller: AEZ's `Extract` in
`faraday-bip`) come from RustCrypto crates.

## Checked against

- `scrypt.rs`, inline tests: the first two RFC 7914 §12 vectors. The aezeed
  tests in `core/faraday-bip/tests/it/aez.rs` run scrypt at aezeed's own
  `N = 32768`.
- `tests/it/primitives.rs`: HKDF against RFC 5869's test cases 1 to 3, the
  stoppable PBKDF2-HMAC-SHA-256 against RFC 7914 §11 and the pbkdf2 crate at
  each edge of its steps, BLAKE2b (the empty message of RFC 7693, input of
  whole and partial blocks and every length 1 to 64, against CPython), hex
  against RFC 4648, and a pinned page's wipe of the value handed to it.
  `tests/it/argon2.rs`: Argon2id against the vault-primitives vectors. The
  SHA-256, HMAC and PBKDF2 wrappers are one call each into the RustCrypto
  crates, checked through the published BIP-39, BIP-85 and SLIP-39 vectors
  in `faraday-bip` and against Python in the cross-check's area `hash`.
- `tests/leak.rs`: each secret type, and each shape of the `Wipe` derive,
  wipes what it held when it drops.

## `unsafe`

Only `src/pinned.rs`; the crate sets `unsafe_code = "deny"` and that file
allows it for itself (the rest of the workspace is `forbid`). The sites:

- the page-aligned allocation in `hold` and its release in
  `release`;
- the two dereferences of the pointer in `Pinned::expose` and
  `expose_mut`;
- `mlock`/`munlock` through `libc` on Unix, behind the `pin-pages` feature;
- the `VirtualLock`/`VirtualUnlock` declarations and calls on Windows.

The crate's doc comment in `lib.rs` counts five blocks; the file has seven
`unsafe` sites because of the Windows pair.

## Secrets and wiping

- `Secret<T>`: owns a value, no `Debug`, `Clone` or serialisation, wiped on
  drop, compared in constant time.
- `WipedBytes`: a large byte buffer (a drawn frame), wiped on drop with its spare
  capacity by code compiled in this crate.
- `Pinned<T>`: a secret on pages of its own, `mlock`ed, zeroized then
  unlocked on drop.
- `SeedBytes`, `MnemonicBytes`: `Zeroize` and `ZeroizeOnDrop`.
- `blake2b` wipes the digest copy; `blake2`'s core and the block buffer wipe
  themselves on drop; `scrypt` zeroizes `ROMix`'s
  `V` (32 MiB at aezeed's parameters), its scratch and its block before
  they are freed.
