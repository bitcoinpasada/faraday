# Developing Faraday

**Kind:** Spec
**Open:** Faraday Demo's dev build, which the recipe refuses until `roots/faraday-demo` has the handwriting feature (F326); Faraday Demo's tours, since its product cannot be built over the fixtures; nobody has built the Starters (`build/builds.toml` marks them `untried`) or the Pi image from this tree yet.

How anyone builds, checks and tries Faraday. This file holds the stick and Pi
images, Faraday Demo for Linux and Windows, staging a release and the check so
far; the other builds are added as their recipes come to `build/build.just`.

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

## The Pi image

```
just faraday-pi-bin                       out/faraday/pi3/{faraday,faraday-disk,faraday-grant}
just faraday-pi-image                     out/pi/faraday-pi3-any.img
just dev=1 faraday-pi-image               out/pi/faraday-pi3-any-dev.img
```

`faraday-pi-bin` builds the same three programs for the board the `board`
variable names (`pi3`, the default: the Pi 3B, 3B+ and Zero 2 W), for armv7
and static against glibc, in the same container of `build/device/`, from the
same root; `build/image/boards/pi3/board.conf` names the Rust target, the C
compiler and the linker (lld, which the Rust toolchain carries: GNU ld drops
the Thumb bit from glibc's IFUNC resolvers in a binary this large). The
binaries are checked as the stick's are, and the app is started under the
container's qemu-user as the board's CPU (`QEMU_CPU`), which refuses a build
that does not start there. `faraday-pi-image` builds one card image for every
screen the Pi lists, since a boot script finds the screen at start
(`docs/IMAGES.md` §3). Flash it to a microSD card and boot the Pi from it.
`dev=1` adds a console and a root login on the board's serial port;
`release=1` and `version=X.Y.Z` work as for the stick image. Nobody has built
these recipes from this tree yet, so `build/builds.toml` marks the Pi image
`untried`.

## Faraday Demo for Linux

```
just faraday-linux-bin                    out/linux/faraday-demo
```

`faraday-linux-bin` builds Faraday Demo (the `faraday-demo` root) in the
pinned Debian 11 container of `build/linux/`, against glibc 2.31, so the one
file runs on Ubuntu 20.04 and later, Debian 11 and later, Fedora 32 and later
and Arch; the Wayland and X11 libraries are loaded from the desktop it runs on.
The container checks that the binary needs no newer glibc and carries no path
of the container, and the recipe then runs `tools/binary-crate.py absent` over
it, as for the stick's programs. This is the Demo's test build and a
developer's build: people run Faraday Demo inside the Starter, which carries it
compiled in (F126). Its arguments, in order, are the output folder, the cargo
target cache, the package and its binary, so the same recipe builds another
Linux root (`just faraday-linux-bin out/linux out/build/run PACKAGE BINARY`).
`release=1` and `version=X.Y.Z` work as for the stick image; `dev=1` is
refused, since Faraday Demo's dev build carries the handwriting feature (F326),
which the root does not have yet.

## Faraday Demo for Windows

```
just faraday-windows-bin                  out/windows/faraday-demo.exe
just faraday-windows-bin clippy           clippy for the Windows target
```

`faraday-windows-bin` cross-compiles Faraday Demo for `x86_64-pc-windows-gnu`
with mingw-w64 in the pinned container of `build/windows/`, linked by LLD
(F297). The `.exe` carries its icon, its version and an `asInvoker` manifest,
set by `build/windows/resources.rs`, which the root's `build.rs` includes. The
container then checks it: it imports only Windows' own libraries from a fixed
list (nothing of mingw-w64's), it delay-loads exactly `uxtheme.dll` and
`dwmapi.dll` with their slots in a writable section, its load configuration
searches System32 only, and no path of the container or a home folder is left
in its strings. The recipe then runs `tools/binary-crate.py absent` over it,
as for the Linux build. `clippy` as the first argument runs clippy for the
Windows target on the package instead of building it. The arguments, in
order, are the action (`build` or `clippy`), the output folder, the cargo
target cache, the package and its binary, so the same recipe builds the
Starter (below). This is the Demo's test build and a
developer's build, as on Linux. `release=1` and `version=X.Y.Z` work as for
the stick image; `dev=1` is refused, since the dev build is Linux's (F326).

## The Starter

```
FARADAY_STARTER_IMAGES=out/release/0.2.0/IMAGES just faraday-linux-bin out/linux out/build/run faraday-starter-shell faraday-starter
FARADAY_STARTER_IMAGES=out/release/0.2.0/IMAGES just faraday-windows-bin build out/windows out/build/run faraday-starter-shell faraday-starter
```

The Starter's files, `out/linux/faraday-starter` and
`out/windows/faraday-starter.exe`, come from the same two recipes with the
same checks. `FARADAY_STARTER_IMAGES` names the image list the first pass of
staging a release left (`docs/STARTER.md` §1.3), which is built in; without it
the Starter finds no image of a release and offers only `--image`. Nobody has
built these from this tree yet, so `build/builds.toml` marks them `untried`.

## The check

```
just                the whole check: check, clippy, fmt, deny, vet, test, test-doc, test-i686 and lint-all
just check          cargo check over the workspace, every target, and over the two fuzz crates' targets
just clippy         clippy over the workspace, warnings as errors, then over the stick's app alone
just fmt            rustfmt's check
just deny           cargo deny
just vet            cargo vet --locked over the workspace, the keepass-rs cross-check program and the two fuzz crates (F71)
just themes         make the colour tables in kit/faraday-tokens from the vendored material-color-utilities (Node 22 or later)
just psbt-fixtures  write the PSBT fixtures of tools/vectors/psbt/ from faraday-psbt's examples
just lint           every lint of tools/ over the whole workspace, then the lints' own tests
just lint-tests     the lints' own tests, each rule refused on a fixture tree
just lint-carried   the lints that do not pass on next yet (none is left)
just lint-migration the mapping of main's files (not in lint yet)
just lint-parity    main's fixes in built features that no test or held entry accounts for (a report)
just lint-release   before a release: the cross-check has run since the crypto last changed (F197), no crypto action names code on main (MG10), and no crate a root reaches holds a todo!() (08 §3.5)
just lint-all       every lint of lint, each to the end
just lint-carried-all  every lint of lint-carried, each to the end: what still fails, in one run
just vet-refresh    online: fetch the imported audit sets and drop the exemptions they cover
```

`just` runs every part to its end, whatever fails before it (`python3 -I -B
tools/lint-all.py --recipes <recipe>...` runs `just <recipe>` for each, one
after another), then prints the end of each failed part's output and the
command to run it again. Within a part each run also goes to its end:
`check` and `clippy` go on past a crate that fails (`--keep-going`), the tests
past a test that fails (`--no-fail-fast`), and `lint-all` runs every lint.
Clippy runs twice: over the workspace, then over the stick's app alone, since
cargo builds a crate the roots share with the features any of them turns on,
and the stick's app is built without the others'.

`lint` runs the guide lint's own tests, which work on fixture trees, the
guide, standards and builds lints, the crypto manifest's checks of next's
code (`docs/crypto/verified.py`, `check.py` and `gen.py`). A STANDARDS row whose code is
still on main is checked by the tests its actions name on main, which
`check.py` finds at main's frozen commit (MG10); `lint-release` refuses any
such row. `lint-secrets`, `lint-strings` and `costs-lint` run in `lint`; what next's tree still
breaks is held at a count, which only falls: heap text where a secret type is named for each crate
(`tools/lint-secrets.json`), the compute tokens minted outside COMPUTE.md's sites for each crate
(`tools/costs-lint.json`, which holds none now) and the strings no code reads for each strings file
(`tools/strings-unused.counts`). `lint-carried` holds the checks of next's tree that fail until what
they read is ported or the code is changed; none is left.

## Fuzzing

The fuzz targets of `fuzz/` and `fuzz/faraday/` (`fuzz/README.md`,
`fuzz/faraday/README.md`) need `cargo-fuzz` and the dated nightly that
`fuzz/rust-toolchain.toml` pins, both at user level. They run on a
developer's machine, or on GitHub's runners when started by hand
(`.github/workflows/fuzz.yml`, F210); nothing starts them on a push. That
workflow also runs `just test-hostile`, every case of every parser's mutation
sweep (F360), as a job of its own.

```
just fuzz-list                  the targets of both fuzz crates
just fuzz fat                   one target, 60 seconds
just fuzz classify_file 300     one target, 300 seconds
just fuzz-release               the sweeps in full, then every target, 10 minutes each (before a release)
just fuzz-corpus-export         every target's corpus, minimized, in out/fuzz-corpus/
just fuzz-join OUT PART...      the records and corpora of a run split into partitions, joined
```

GitHub Actions runs `just` on every push and pull request (F183), as parallel
jobs that between them run every recipe of the default: `static` (check,
clippy, fmt, deny, vet), `test` as three jobs (`just test count:k/3` runs the
kth of three nextest partitions; `just test` alone runs them all), `test-doc`,
`test-i686` and `lint-all` (with the impact check). A failed job does not stop the others, so
one run lists every failure. Each job restores the compiled dependencies
cached under its own name (the three test jobs share one) and compiles
Faraday's own crates in that run, so the code a check judges is always built
by it; only a push to next saves a cache (F212).

Beside the check, the same runs carry one report: the `parity (report)` job
runs `just lint-parity`, main's fixes in built features that no test or held
entry accounts for (10 §5.3, MG8). It fails while any is left, and its
failure does not fail the run (`continue-on-error`); its log is the list.

## The tests

```
just test [count:k/n]  every workspace test (or one nextest partition of them), then the vendored QR reader's (rqrr is not a workspace member)
just test-quick [-p crate …]   the tests run on every change: all but the slow walks through screens .config/nextest.toml names
just test-doc       the doc tests: the documentation's examples and its compile_fail blocks, which nextest does not run
just test-i686      the parsers of untrusted input as 32-bit programs: faraday-sb, -fat, -files, -disk, -codec, -psbt, -bip and rqrr
just test-hostile   every case of every parser's mutation sweep (in the run before a release)
just test-wall-clock  the tests that assert a wall-clock limit, one at a time, outside the check
```

What a test is for, when one stays and when it goes is
`docs/spec/07-tests.md`. nextest's settings are `.config/nextest.toml`. No
test is retried, and one that has not ended at ten minutes is stopped and
fails. The tests that assert a wall-clock
limit are not part of the check, since beside other tests on a loaded machine
their time is not the code's and nothing is retried: `just test-wall-clock` runs
them, one at a time, and each is rewritten or cut when its crate is judged. No
new test asserts a time (07 §1.4). The dev profile (`Cargo.toml`) builds the
crates the tests drive hardest at `opt-level = 2`, and turns off the debug
assertions and overflow checks of `crypto-bigint`, `crypto-primes` and `rsa`,
whose RSA key generation is otherwise about 35 s a test.

A parser of what the device takes in has a mutation sweep among its crate's
tests (07 §7.4), which runs one case in 16. `FARADAY_HOSTILE_DIVISOR=N` runs
one in N, and `1` every case.

A test that needs a program or a device the machine lacks is skipped with a
reason, and each recipe of tests lists the skips at its end.
`FARADAY_<thing>_REQUIRED=1` makes such a skip a failure, and any other value
but an empty one fails too: `FARADAY_JUDGES_REQUIRED` for the programs that
judge Faraday's answers (below), `FARADAY_VIVID_REQUIRED` for the kernel's test
camera (`modprobe vivid`).

The release profile builds for size (`opt-level = "s"`), except what every
frame passes through, which builds at `opt-level = 3`: the rasteriser
(`tiny-skia`), `faraday-draw`, `faraday-atoms`, `faraday-runtime` and the
stick adapter, whose loops over every byte of a frame `"s"` does not
vectorise. The Pi's board (`build/image/boards/pi3/board.conf`, `RUST_FEATURES`)
adds `+neon,+vfp4` to the Rust target features of its build, which the Rust
target's default (VFPv3, no NEON) leaves out; another board names none.

The Pi is 32-bit, so a `usize` that wraps there is a crash or a wrong bound
that a 64-bit run does not show. `test-i686` needs the `i686-unknown-linux-gnu`
target (`rust-toolchain.toml` installs it) and, on Debian or Ubuntu,
`gcc-multilib`. Both run in `just` and on GitHub.

**The backup model.** `tools/faraday-backup-model` drives Back up, its
flow, the vault owner and the session together, with no screen, through
orders of ordinary steps drawn from a seed (a key removed, a vault locked
or opened as an older copy, the plan changed, a stick swapped), and holds
what they say against what the vaults and the sticks hold, read by the
test itself. The check runs a few fixed seeds; a change to any of those
crates runs it longer by hand:

```
just backup-model               60 seconds, a thread per processor
just backup-model 1800          half an hour, as before a release
BACKUP_MODEL_TRACE=21 just backup-model      one seed, each step and what stood after it
```

## The generators

```
just wordlists      online: the BIP-39 and SLIP-39 wordlists into core/faraday-bip/src/wordlists/
just diceware       the EFF diceware lists of tools/vectors/eff/ into core/faraday-bip/src/diceware/
just fonts          the fonts of tools/fonts/ baked into kit/faraday-draw/assets/ and its fonts_generated.rs
just psbt-fixtures  the PSBTs the policy, wallet, MuSig2, taproot multisig and signer check tests read, in tools/vectors/psbt/
```

Each rewrites files committed in the tree from their sources, and none runs in
the check: run one when its source changes, then the check, whose tests hold
what it wrote (the wordlists' digests in `core/faraday-bip/tests/it/wordlists.rs`,
the fonts' glyphs in `kit/faraday-draw/src/fonts.rs`, the fixtures in
`core/faraday-psbt/tests/it/fixtures.rs`). `wordlists` downloads the lists
from the BIP and SLIP repositories. `fonts` builds the baker
(`tools/fontbake`); the mono face (Iosevka) and the CJK fallback (Noto Sans
CJK) are not committed, and the baker downloads each into `tools/fonts/` the
first time and checks it against the digest pinned in
`tools/fontbake/src/main.rs`. `tools/fonts/README.md` lists every font and
its licence, `tools/fontbake/README.md` the outline format.

## The cross-check

```
just crosscheck [--fresh] [--area NAME] [--jobs N]  Faraday's crypto against the vendored Python references, offline; a pass writes the stamp lint-release reads
just crosscheck-status [--follow] [--log]           how far a running cross-check has got
just crosscheck-test                                the harness's own tests, no Rust and no network
just crosscheck-identity                            the same report under 1 and 4 workers, at a small scale
```

`docs/CROSSCHECK.md` §10 and `tools/crosscheck/README.md` describe it. The run
needs every outside program the tests judge with (GnuPG, paperkey, dosfstools,
mtools, KeePassXC, pykeepass, OpenSSL, sbverify and the rest `judges.py` names)
and stops naming one that is missing; its judged tests (faraday-fat, -files,
-sb, -boot, -vault, the Starter's stick tests) run with `FARADAY_JUDGES_REQUIRED=1`,
under which one whose program is missing fails, where plain `just` skips it. The
recipes are in `tools/crosscheck/crosscheck.just`, which the justfile imports.

## The tours

```
just tour SIZE [TOUR]                  one tour of the device app at one size, into out/tours/device/SIZE/
just product=starter tour SIZE [TOUR]  the same of the Starter, into out/tours/starter/SIZE/
just tours                             every tour of every product at each of the four sizes
```

SIZE is 240x320, 480x640, 1024x600 or 1280x800, each at the dpi the
touch-target ratchet uses; no TOUR runs the default tour. A tour runs the
product's model over the fixture adapters, the test kit's sticks of
`out/testkit` attached at start (`just testkit-sticks` makes them), and writes
a picture at each step. The Starter is rendered as its shell starts it with no
option: Home shown, its Demo not built. A computer gives it a medium or
expanded window, so its sizes are 1024x600 and 1280x800, with 480x640 for its
compact layout:

```
just product=starter tour 1280x800
just product=starter tour 1024x600
just product=starter tour 480x640
```

Faraday Demo's model cannot yet be built over the fixtures, so
`product=demo` ends with the runner's message, which `just tours` names and
goes past.

## The test kit's sticks

```
just testkit-sticks [out] [network]   the test kit's sticks under out (out/testkit by default), one folder each
just testkit-sticks out/testkit mainnet   the same on Mainnet: xpubs at coin type 0
```

The test stick (`out/testkit/test/`) holds each test wallet's descriptor and
unsigned spend, the cosigner's copy where a wallet has one, the three dummy
seeds' words and the test EFI image, and on a test network the test vault.
It is made on testnet unless another network is named (`mainnet`, `testnet`,
`signet` or `regtest`); any other name is refused and nothing is written.
The backup stick waits for the backup feature to make a wallet's public files
(`docs/spec/10-migration.md` §6).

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

`tools/qemu-check.py` and `tools/stick-qemu.py` boot the dev image in QEMU
(with OVMF and `mtools`); they are run by hand. The disk process end to end
has its recipe:

```
just faraday-testkit                                      out/testkit/test, the test stick's files on testnet
just faraday-testkit out/testkit-mainnet mainnet          the same on another network
just faraday-disk-test                                    the disk test, screenshots in out/stick/disk-test/
just faraday-disk-test out/stick/disk-test --no-kvm       the same on a machine without /dev/kvm
```

`faraday-testkit` writes the test stick's files with `faraday-testkit-sticks`:
each test wallet's descriptor and unsigned spend, the cosigner's copy where a
wallet has one, the test seeds' words, the test EFI image and, on a test
network, the test vault. `faraday-disk-test` writes them first, then runs
`tools/disk-test.py` on `out/stick/faraday-x86_64-uefi-dev.img`, so it needs
`just dev=1 faraday-stick-image` first, and QEMU, OVMF and `mtools`: QEMU boots
the dev image, and the script plugs the test stick and others in and out
through QMP and checks what is mounted, who owns each partition and which USB
devices are authorised. Further arguments go to the script (`--stick FILE`
starts from a stick the Starter wrote).

## Staging a release

```
just faraday-release-stage 0.2.0                          out/release/0.2.0/: the images as .xz, boot programs, IMAGES, SHA256SUMS
just faraday-release-stage 0.2.0 --any-build --out DIR    the same from a test build, into DIR
just faraday-release-stage-starter 0.2.0                  adds the two Starters to that folder
```

`faraday-release-stage` runs `tools/stage-release.sh`: it takes every image
`build/builds.toml` marks built with release files, from where its build
leaves it, and stages it as `.xz` under its release name (`docs/IMAGES.md`
§4), with the stick's boot program, `IMAGES` (the release's image list, which
the Starters are built with, `docs/STARTER.md` §1.3) and `SHA256SUMS` for the
owner to sign. Every image must be built first and carry one build ID, the
release's (`release=1`); `--any-build` tries it on a test build. It refuses a
file carrying a home folder, a user name or a host name. Faraday Demo is
compiled into the Starter (F126) and staged nowhere.
`faraday-release-stage-starter` is the second pass: it adds
`out/linux/faraday-starter` and `out/windows/faraday-starter.exe`, built
against that `IMAGES`, as `Faraday-Starter-VERSION-Linux.tar.gz` and
`Faraday-Starter-VERSION-Windows.exe`, and refuses a Starter that does not
carry the list. The Starters are not built from this tree yet (`build/builds.toml`
marks them `untried`), so only the first pass runs today, and the Pi image is
staged once it is marked built.
