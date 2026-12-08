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

## Wallets Electrum made

`wallets-generated.json` holds the first receive and change addresses of
Electrum's own wallet for its seed words, standard and segwit, with and
without an extension, for `faraday-wallets`' test of **Load its Electrum
wallet** (`docs/INTEROP.md` §5). Electrum's test suite has no standard
seed with an extension, so these were written by Electrum 4.5.8 itself,
installed from its release tarball
(`https://download.electrum.org/4.5.8/Electrum-4.5.8.tar.gz`) into a
Python virtual environment and run offline. The two cases with no
extension reproduced `test_electrum_seed_standard` and
`test_electrum_seed_segwit` above exactly, which checks the run. The
script, run with that environment's Python:

```python
import json
from electrum import keystore, bitcoin, bip32, version
cases = [(STANDARD, ""), (SEGWIT, ""), (STANDARD, EXT), (SEGWIT, EXT)]
out = []
for w, p in cases:
    ks = keystore.from_seed(w, passphrase=p)
    t = bip32.xpub_type(ks.get_master_public_key())
    txin = {"standard": "p2pkh", "p2wpkh": "p2wpkh"}[t]
    a = lambda ch: bitcoin.pubkey_to_address(txin, ks.derive_pubkey(ch, 0).hex())
    out.append({"words": w, "passphrase": p,
                "type": "standard" if t == "standard" else "segwit",
                "xpub": ks.get_master_public_key(),
                "root_fingerprint": ks.get_root_fingerprint(),
                "derivation": ks.get_derivation_prefix(),
                "receive": a(0), "change": a(1)})
print(json.dumps({"electrum": version.ELECTRUM_VERSION, "cases": out},
                 indent=1, ensure_ascii=False))
```

`STANDARD` and `SEGWIT` are the words of the two cases above, and `EXT`
is "Did you ever hear the tragedy of Darth Plagueis the Wise?".
