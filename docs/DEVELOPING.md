# Developing Faraday

**Kind:** Spec
**Open:** the check, the desktop app and the other images' recipes, which are added to `build/build.just` as they are ported.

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

## The tests

```
just test           every workspace test, then the vendored QR reader's (rqrr is not a workspace member)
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

`tools/disk-test.py`, `tools/qemu-check.py` and `tools/stick-qemu.py` boot the
dev image in QEMU (with OVMF, `mtools` and a test kit) for the disk process
end to end; they are run by hand.
