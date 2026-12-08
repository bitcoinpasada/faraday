# Dependencies

The dependency policy (F71). It was §6 of `main`'s structure pass document, which stays at `main`'s
frozen commit `d89dde5de`; this page holds it for `next`.

## What `just lint` checks

`just lint` runs `cargo vet --locked` (F71): every outside crate is
trusted by a publisher F71 names, covered by an imported audit, or an
exemption whose page in `docs/deps/` says "not reviewed". Every direct
dependency has a page there, with a **Review.** line saying what covers it.
An exemption is a crate taken at the version it was added, not a review of it.
`Cargo.lock` pins every source by its checksum, and every build and
check passes `--locked`. `cargo deny check`, also in `just lint`, checks
advisories, licences, duplicates and sources against `deny.toml`.

## Trust

Trust is by the publisher of each locked version, and every publisher
trusted is in one of F71's named groups: rust-bitcoin's (`bitcoin`,
`bitcoin-io`, `bitcoin-internals`, `bech32`, `miniscript` and the crates
around them), RustCrypto's (the hashes, MACs, AEADs, password hashes,
`rsa`, `der`, `spki`, the `pkcs*` crates, `crypto-bigint`, `signature`,
`ed25519`, `zeroize`), dalek's (`curve25519-dalek`, `ed25519-dalek`), and
the publishers Mozilla, ISRG and the Bytecode Alliance already trust.
The trust entries are the `[[trusted.*]]` tables of `supply-chain/audits.toml`.

**Every trust entry ends on 2027-10-01.** They are renewed a month before,
by 2027-09-01: each publisher is weighed again against F71's groups and
its end date moved on. A trust entry left to lapse turns its crates into
failures of `cargo vet --locked`, and `just lint` fails from that day.

## Faraday's own reads grant no trust

Faraday's own reads are recorded under the criteria
`ai-says-safe-to-deploy`, defined in `supply-chain/audits.toml` as not
implying `safe-to-deploy`: each was read by an AI model for the project,
and its notes say what was read. It is not a human audit and grants no
trust. Every crate it covers stays an exemption in `supply-chain/config.toml`,
and its page says "not reviewed" by a person. The reads are of exempt crates
the shipped programs reach: whole crates, or the change from a version an
imported audit covers.

## Refreshing the imports

`just vet-refresh` (online, `tools/vet-refresh.py`) fetches the imported
audit sets, prunes the exemptions they now cover, and vets the store
again offline. It is run when chosen, never by `just lint`.
`third_party/rqrr` carries `[policy.rqrr] audit-as-crates-io = false`
in `supply-chain/config.toml`: offline, cargo vet takes the vendored copy as
first-party already, but `cargo vet` online refuses it without the line,
since it matches a published version.

## Pages of crates not in `next`'s lock

`rustbus.md` and `ttf-parser.md` are `main`'s pages for crates that are not
in `next`'s `Cargo.lock` yet: each comes with the code that brings it, and its
page says which. A page brought from `main` keeps its citations of code not
yet ported (paths under faraday/ and `faraday-core`): they name `main`'s files at
`d89dde5de` until the code they name is ported
(`docs/spec/08-conventions.md` §4.4).
