# Electrum seed vectors

Taken from Electrum's own test suite at commit
`1a29ea4a9c68d63ebe62b7446f2a1a37d089f325` (MIT licence), for
`core/faraday-bip/tests/all/electrum.rs` and `docs/INTEROP.md` §5,
Electrum seed words.

| Key | What | Electrum's file |
|---|---|---|
| `seeds` | `SEED_TEST_CASES`: words in five languages, with and without a passphrase (`UNICODE_HORROR` written out), their seed version and the 64-byte seed `mnemonic_to_seed` makes | `tests/test_mnemonic.py` |
| `basic` | `test_mnemonic_to_seed_basic`: the stretch of words that are no seed | `tests/test_mnemonic.py` |
| `types` | `Test_seeds.mnemonics`: text and the type `calc_seed_type` gives it (`old`, `standard`, `segwit`, `2fa`, `2fa_segwit`, or empty for none) | `tests/test_mnemonic.py` |
| `wallets` | `test_electrum_seed_standard`, `_segwit` and `_segwit_passphrase`: the keystore's xpub or zpub and the wallet's first receive and change addresses | `tests/test_wallet_vertical.py` |

Written out by a script that reads those two files with Python's `ast`
module; no value was typed by hand.
