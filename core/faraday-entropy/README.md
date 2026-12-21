# faraday-entropy

Turns what a person supplies into the 128, 160, 192, 224 or 256 bits a
BIP-39 key of 12 to 24 words takes, and says what looks wrong with it. It
draws no randomness itself; `no_std` + `alloc`.

## What it computes

- `DiceRolls`: three published dice procedures (SHA-256 of the rolls as ASCII
  digits, the same with 6 written as 0, and the BitBox word-by-word one).
- `BookletChar`: the codex32 booklet's dice de-biasing worksheet, ten rolls of five dice to one character.
- `CoinFlips`: one bit a flip, packed MSB first.
- `RawHex`: hex digits taken as they are.
- `CardDraws`: SHA-256 of the cards' indices, with a deck tracker.
- Camera noise: `FrameStats` judges a frame before it is used, and a
  frame already taken is refused. A mix's member or the session's own
  randomness, never a key's only source (F158).
- `SeedXor`: combines or splits BIP-39 seeds by XOR.
- `Warnings`, `DiceStats`, `CoinStats`, `CardStats`: the mistakes real hands
  make (runs, bias, repeats) as warnings.

## Written in this crate

All of it: the accumulation and packing above and the warnings. SHA-256 is
`faraday_crypto::sha256`. No published vector set exists for "pack these
dice as entropy"; the dice procedures reproduce what Coldcard, SeedSigner,
Keystone and BitBox publish.

## Checked against

- `tools/reference/booklet-dice/README.md` quotes the booklet's worksheet and tree; the unit tests in `src/booklet.rs` walk all 32 paths of its tree.
- `tools/reference/dice/README.md` quotes each procedure's source; the
  answers of those tools are `tools/vectors/entropy/dice.json`, read by
  `tests/it/dice.rs`.
- `tools/vectors/xor/` (`12-words-2-parts.txt`, `18-words-2-parts.txt`, `24-words-3-parts.txt`), read by
  `core/faraday-entropy/tests/it/xor.rs`.
- End to end through main's `faraday-core` test `keygen.rs`, not yet brought to
  `next`.

## `unsafe`

None. The workspace sets `unsafe_code = "forbid"`.

## Secrets

`RawEntropy`, `DiceRolls`, `CoinFlips`, `RawHex`, `CardDraws` and `SeedXor`
are fixed buffers that implement `Zeroize` and `ZeroizeOnDrop` and are
erased on drop. Every file of `src/` is held by `tools/lint-secrets.sh` (it names a secret type, or is on its `NAMELESS`).
