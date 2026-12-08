# Developing Faraday

**Kind:** Spec
**Open:** the recipes of the Starter, Faraday Demo's dev build and the tours, which are added to `build/build.just` as they are ported; the Pi image has its recipes, and nobody has built them from this tree yet.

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
same root; `build/image/boards/pi3/board.conf` names the Rust target and the C
compiler. The binaries are checked as the stick's are. `faraday-pi-image`
builds one card image for every screen the Pi lists, since a boot script finds
the screen at start (`docs/IMAGES.md` §3). Flash it to a microSD card and boot
the Pi from it. `dev=1` adds a console and a root login on the board's serial
port; `release=1` and `version=X.Y.Z` work as for the stick image. Nobody has
built these recipes from this tree yet, so `build/builds.toml` marks the Pi
image `untried`.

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
target cache, the package and its binary, so the same recipe builds another
Windows root once one has a body. This is the Demo's test build and a
developer's build, as on Linux. `release=1` and `version=X.Y.Z` work as for
the stick image; `dev=1` is refused, since the dev build is Linux's (F326).

## The check

```
just                the whole check: check, clippy, fmt, deny, vet, test, test-i686 and lint
just check          cargo check over the workspace, every target
just clippy         clippy over the workspace, warnings as errors
just fmt            rustfmt's check
just deny           cargo deny
just vet            cargo vet --locked (F71)
just themes         make the colour tables in kit/faraday-tokens from the vendored material-color-utilities (Node 22 or later)
just lint           every lint of tools/ over the whole workspace, then the lints' own tests
just lint-tests     the lints' own tests, each rule refused on a fixture tree
just lint-carried   the lints that do not pass on next yet
just lint-migration the mapping of main's files (not in lint yet)
just lint-release   before a release: the cross-check has run since the crypto last changed (F197), no crypto action names code on main (MG10), and no crate a root reaches holds a todo!() (08 §3.5)
just lint-all       every lint of lint, each to the end
just vet-refresh    online: fetch the imported audit sets and drop the exemptions they cover
```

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
carry the list. The Starters are not built on next yet (`build/builds.toml`
marks them planned), so only the first pass runs today, and the Pi image is
staged once it is marked built.
