# Developing Faraday

**Kind:** Spec
**Open:** the recipes of Faraday Demo, the Pi's image, the Starter and the tours, which are added to `build/build.just` as they are ported.

How anyone builds, checks and tries Faraday. This file holds the stick image
so far; the check, the desktop app and the other images are added as their
recipes come to `build/build.just`.

## The stick image

```
just faraday-stick-bin                    out/faraday/x86_64-uefi/{faraday,faraday-disk,faraday-grant}
just faraday-stick-image                  out/stick/faraday-x86_64-uefi.img
just dev=1 faraday-stick-image            out/stick/faraday-x86_64-uefi-dev.img
```

`faraday-stick-bin` builds the three programs the image carries (the app,
the disk process and the grant helper) static against musl, in the pinned
container of `build/device/`, never with the host's compilers. The app is the
`faraday` binary of the `faraday-stick` root (`roots/faraday-stick` names its
binary `faraday`, so `cargo run -p faraday-stick` and the root's tests work as
for any root); the image installs it as `/usr/bin/faraday`. The container
runtime is `docker`, or `DOCKER=podman` in the environment.

The recipe then runs `tools/binary-crate.py absent` over the three binaries:
the work kept out of the app (the handwriting reader, F325) must be in none
of them. The same script with `present` is the positive control on a build
that calls the reader.

`faraday-stick-image` builds the image with Buildroot in a container
(`build/image/`) and leaves `-boot.vfat` beside it, the boot partition's exact
bytes. The first image build clones Buildroot at its pinned tag and takes 30
to 60 minutes; later builds redo only what changed. A build is a test release
unless built with `release=1`, which refuses a dev image, a version override
and a tree that differs from its commit (F5). `version=X.Y.Z` makes a test or
dev build claim another version; the default is the version of
`roots/faraday-stick`. `docs/IMAGES.md` describes the image, its partitions,
the boards and panels, and the build. `build/builds.toml` lists every build
the repository makes.

## The check

```
just                the whole check: check, clippy, fmt, deny, vet, test, test-i686 and lint
just check          cargo check over the workspace, every target
just clippy         clippy over the workspace, warnings as errors
just fmt            rustfmt's check
just deny           cargo deny
just vet            cargo vet --locked over the workspace and the keepass-rs cross-check program (F71)
just themes         make the colour tables in kit/faraday-tokens from the vendored material-color-utilities (Node 22 or later)
just lint           every lint of tools/ over the whole workspace, then the lints' own tests
just lint-tests     the lints' own tests, each rule refused on a fixture tree
just lint-carried   the lints that do not pass on next yet
just lint-migration the mapping of main's files (not in lint yet)
just lint-release   before a release: the cross-check has run since the crypto last changed (F197), no crypto action names code on main (MG10), and no crate a root reaches holds a todo!() (08 §3.5)
just lint-all       every lint of lint, each to the end
just vet-refresh    online: fetch the imported audit sets and drop the exemptions they cover
```

`lint` runs the guide lint's own tests, which work on fixture trees, the
crypto manifest's checks of next's code (`docs/crypto/verified.py`,
`check.py` and `gen.py`) and `lint-secrets`. A STANDARDS row whose code is
still on main is checked by the tests its actions name on main, which
`check.py` finds at main's frozen commit (MG10); `lint-release` refuses any
such row. `lint-carried` holds the checks of next's tree that fail until what
they read is ported, such as the fuzz crates (each fuzz folder has only its
corpus yet).

GitHub Actions runs `just` on every push and pull request (F183), as parallel
jobs that between them run every recipe of the default: `static` (check,
clippy, fmt, deny, vet), `test` as three jobs (`just test count:k/3` runs the
kth of three nextest partitions; `just test` alone runs them all), `test-i686`
and `lint` (with the impact check). A failed job does not stop the others, so
one run lists every failure. Each job restores the compiled dependencies
cached under its own name (the three test jobs share one) and compiles
Faraday's own crates in that run, so the code a check judges is always built
by it; only a push to next saves a cache (F212).

## The tests

```
just test [count:k/n]  every workspace test (or one nextest partition of them), then the vendored QR reader's (rqrr is not a workspace member)
just test-i686      the parsers of untrusted input as 32-bit programs: faraday-sb, -fat, -files, -disk, -codec, -psbt, -bip and rqrr
```

The Pi is 32-bit, so a `usize` that wraps there is a crash or a wrong bound
that a 64-bit run does not show. `test-i686` needs the `i686-unknown-linux-gnu`
target (`rust-toolchain.toml` installs it) and, on Debian or Ubuntu,
`gcc-multilib`. Both run in `just` and on GitHub.

## The cross-check

```
just crosscheck [--fresh] [--area NAME] [--jobs N]  Faraday's crypto against the vendored Python references, offline; a pass writes the stamp lint-release reads
just crosscheck-status [--follow] [--log]           how far a running cross-check has got
just crosscheck-test                                the harness's own tests, no Rust and no network
just crosscheck-identity                            the same report under 1 and 4 workers, at a small scale
```

`docs/CROSSCHECK.md` §10 and `tools/crosscheck/README.md` describe it. The
recipes are in `tools/crosscheck/crosscheck.just`, which the justfile imports.

## Trying the image

While working on the stick image, rewrite only the boot partition of a
Faraday stick:

```
just dev=1 faraday-stick-boot --dry-run /dev/sdX     check only
just dev=1 faraday-stick-boot /dev/sdX               write the -dev image's boot partition
```

It refuses a disk that is not a Faraday stick on USB or that has anything
mounted, and asks for the device to be typed back. `dev=1` builds the image
for finding out why a machine does not work, with a console and a root login
on `ttyS0`; never use it for keys that matter.

`tools/disk-test.py`, `tools/qemu-check.py` and `tools/stick-qemu.py` boot the
dev image in QEMU (with OVMF, `mtools` and a test kit) for the disk process
end to end; they are run by hand.
