# Seed XOR vectors

Coldcard's Seed XOR splits a seed's entropy into parts of the same
length whose bitwise XOR is the seed again. Each part is a valid BIP-39
mnemonic of the same word count, and every part is needed.

| File | Words | Parts |
|---|---|---|
| `12-words-2-parts.txt` | 12 | 2 |
| `18-words-2-parts.txt` | 18 | 2 |
| `24-words-3-parts.txt` | 24 | 3 |
| `coldcard.json` | 24 and 12 | 3 |

Each file lists every part and then the seed, as entropy hex and as the
English mnemonic that entropy encodes.

## Where these numbers come from

Coldcard's worked examples (`coldcard.json`, below) split into three
parts only, and none is of 18 words, which the Seed XOR document of Coldcard's firmware
says it takes ("12-, 18-, or 24-word"). These files are constructed from the definition of Seed
XOR, so that a two-part split is covered too, with values chosen so that
anyone can reproduce them.

The seed and all but the last part are the leading 16, 24 or 32 bytes of the
SHA-256 of a label:

    seed   = sha256("Faraday Seed XOR vector 12 seed")[..16]
    part 1 = sha256("Faraday Seed XOR vector 12 part 1")[..16]
    part 2 = seed XOR part 1

    seed   = sha256("Faraday Seed XOR vector 18 seed")[..24]
    part 1 = sha256("Faraday Seed XOR vector 18 part 1")[..24]
    part 2 = seed XOR part 1

    seed   = sha256("Faraday Seed XOR vector 24 seed")[..32]
    part 1 = sha256("Faraday Seed XOR vector 24 part 1")[..32]
    part 2 = sha256("Faraday Seed XOR vector 24 part 2")[..32]
    part 3 = seed XOR part 1 XOR part 2

The mnemonics are the standard BIP-39 encoding of those bytes.

Because the files were not taken from a published source, the test that
reads them, `core/faraday-entropy/tests/it/xor.rs`, trusts neither the files
nor `faraday_entropy::SeedXor` alone: each part's words and the seed's
are decoded by rust-bitcoin's `bip39`, which checks their checksum, and
must be the file's hex; the parts XORed by a plain byte fold must be the
seed; and `SeedXor` must give the same seed.
`seed_xor_parts_combine_into_the_seeds_words`
(`main`'s `faraday-core` test `forms.rs`, not brought to `next` yet) also uses the 12-word
example's words.

## Coldcard's own examples

`coldcard.json` holds the two worked examples of docs/seed-xor.md in
Coldcard's firmware repository, at commit
`f28e1b267dd61bbe5f0844edcd6dbd7fc28ba5b3`: each part's words and the
seed's, as the document lists them. The crypto cross-check
(`tools/crosscheck/area_xor.py`) combines them with Faraday and with
python-mnemonic and requires the published seed from both.
