# build

The containers that build Faraday's programs and images, the recipes that
start them, write the test kit, run the disk test and stage a release
(`build.just`, imported by the root justfile) and the list of every build
(`builds.toml`, checked by `tools/lint-builds.py`). How to run each recipe
is `docs/DEVELOPING.md`.

- `device/`: the programs the stick and the Pi carry (the app,
  `faraday-disk` and `faraday-grant`), static, in a pinned Debian container.
  Run by `just faraday-stick-bin` and `just faraday-pi-bin`.
- `image/`: the Buildroot images for the stick and the Pi, whole operating
  system images with the app inside (`just faraday-stick-image`,
  `just faraday-pi-image`). See
  `image/README.md` and `docs/IMAGES.md`.
- `linux/`: Debian 11 (glibc 2.31), so one binary runs on Ubuntu 20.04 and
  later, Debian 11 and later, Fedora 32 and later and Arch. `build.sh`
  builds one package, by default Faraday Demo (`faraday-demo`, binary
  `faraday-demo`). Run by `just faraday-linux-bin`.
- `windows/`: a Debian container that cross-compiles for
  `x86_64-pc-windows-gnu` with mingw-w64, linked by LLD. `build.sh` builds
  Faraday Demo by default (`faraday-demo`, `faraday-demo.exe`), or another
  package, checks what the `.exe` imports, delay-loads and carries, and has
  a `clippy` mode for the Windows target. Run by `just faraday-windows-bin`.
  `resources.rs` is the code a Windows root's `build.rs` includes to set
  the `.exe`'s icon, version, manifest and load configuration.

Both build Faraday Demo unless told otherwise; the Starter is the package
`faraday-starter-shell` and the binary `faraday-starter`, given as arguments
(`builds.toml`).

Every container pins its base image by digest and refuses a Rust toolchain
other than the one in `rust-toolchain.toml`. Output is under `out/`.
