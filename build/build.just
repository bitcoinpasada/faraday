# The image recipes, imported by the root justfile.


# release=1 makes a published release build: it refuses a dev image, a
# version override and a tree that differs from its commit
# (docs/DECISIONS.md F5). version=X.Y.Z makes a test or dev build claim
# another version, for trying the Starter's Keep data newer-Faraday
# warning between test builds (F5).
release := "0"
version := ""

# The containers' runtime: `docker`, or DOCKER=podman in the environment.
# Rootless is what the builds are written for: container root is you, so
# every file written into out/ belongs to you.
docker := env_var_or_default("DOCKER", "docker")
# The commit date, so what a builder gets depends on the commit and not
# on the day it was built.
source_date_epoch := `git log -1 --format=%ct 2>/dev/null || echo 0`
# Where the containers keep their caches: the cargo registry and the
# cargo target directories. Nothing here is an artifact.
build_cache := "out/build"

# Buildroot's long-term-support series, pinned to a release tag and to the
# commit that tag pointed at when it was taken. The tag is what a person
# reads; the commit is what the build checks, because a tag can be moved
# and a commit cannot. build/image/run-build.sh clones at the tag and
# then fails if HEAD is not this.
buildroot_tag := "2024.02.13"
buildroot_commit := "e687e3815f76c1c5ea9fb52b6558bedfe53ab117"

# Which image to build. These are `just` variables, so they are set on
# the command line before the recipe name (`just dev=1 faraday-stick-image`).
# dev=1 adds build/image/variants/dev, a console and a login, which never
# goes on a device that signs anything.
dev := "0"
# The stick's board and panel.
stick_board := "x86_64-uefi"
stick_panel := "efi-framebuffer"


# Faraday Demo at out/linux/faraday-demo, built in a Debian 11 container
# (build/linux/) against glibc 2.31, so one file runs on Ubuntu 20.04 and
# later, Debian 11 and later, Fedora 32 and later and Arch
# (docs/STARTER.md §1.2). It is a developer's build and the Demo's test
# build: people run Faraday Demo inside the Starter, which carries it
# compiled in (F126). The Wayland and X11 libraries are loaded from the
# desktop it runs on. The binary is searched for the work kept out of the
# app and fails if it holds any (tools/binary-crate.py, F325). dev=1 is
# refused: Faraday Demo's dev build carries the handwriting feature (F326),
# which roots/faraday-demo does not have yet. Parameters are positional:
# the output folder, the cargo target cache, the package and its binary.
#
#   just faraday-linux-bin
[group('build')]
faraday-linux-bin out="out/linux" cache="out/build/run" package="faraday-demo" bin="faraday-demo":
    #!/usr/bin/env bash
    set -euo pipefail
    root="$(pwd)"
    [ "{{dev}}" != 1 ] || { echo "faraday-linux-bin: no dev build yet: roots/faraday-demo has no handwriting feature (F326)" >&2; exit 1; }
    mkdir -p "{{out}}" "{{cache}}/linux" "{{build_cache}}/cargo"
    # Not `export FARADAY_BUILD=$(...)`: with `set -e`, export's own exit
    # status hides a failure of the command inside it.
    FARADAY_BUILD="$(FARADAY_RELEASE={{release}} FARADAY_DEV=0 FARADAY_VERSION={{version}} build/image/build-id.sh)"
    export FARADAY_BUILD
    {{docker}} build -t faraday-build-linux -f build/linux/Containerfile build/linux
    {{docker}} run --rm \
        -e SOURCE_DATE_EPOCH="{{source_date_epoch}}" \
        -e FARADAY_BUILD="$FARADAY_BUILD" \
        -v "$root":/src:ro \
        -v "$root/{{out}}":/out \
        -v "$root/{{cache}}/linux":/build \
        -v "$root/{{build_cache}}/cargo":/cargo \
        faraday-build-linux /src/build/linux/build.sh "{{package}}" "{{bin}}"
    # No build of this recipe holds the work kept out of the app (F325).
    python3 -I -B tools/binary-crate.py absent "{{out}}/{{bin}}"
    file "{{out}}/{{bin}}"
    sha256sum "{{out}}/{{bin}}"


# Faraday Demo for Windows at out/windows/faraday-demo.exe (docs/STARTER.md
# §2), cross-compiled for x86_64-pc-windows-gnu in the pinned container
# (build/windows/), with its icon, version and asInvoker manifest
# (build/windows/resources.rs) and checked there: the libraries it links
# are Windows' own from a fixed list, uxtheme.dll and dwmapi.dll are
# delay-loaded from writable slots, its load configuration searches
# System32 only, and no path of the container or a home folder is left in
# its strings. The recipe then searches it for the work kept out of the
# app (tools/binary-crate.py, F325). Parameters are positional, in this
# order, as faraday-linux-bin's are; the last two default to Faraday Demo,
# whose test build and developer's build this is: the Starter, which
# carries the Demo compiled in (F126), takes them once its root is built.
# There is no dev build for Windows (the dev build is faraday-linux-bin's,
# F326). what `clippy` runs clippy for the Windows target on that package
# instead.
#
#   just faraday-windows-bin
#   just faraday-windows-bin clippy
[group('build')]
faraday-windows-bin what="build" out="out/windows" cache="out/build/run" package="faraday-demo" bin="faraday-demo":
    #!/usr/bin/env bash
    set -euo pipefail
    root="$(pwd)"
    [ "{{dev}}" != 1 ] || { echo "faraday-windows-bin: no dev build for Windows (the dev build is faraday-linux-bin's, F326)" >&2; exit 1; }
    mkdir -p "{{out}}" "{{cache}}/windows" "{{build_cache}}/cargo"
    # Not `export FARADAY_BUILD=$(...)`: with `set -e`, export's own exit
    # status hides a failure of the command inside it.
    FARADAY_BUILD="$(FARADAY_RELEASE={{release}} FARADAY_DEV=0 FARADAY_VERSION={{version}} build/image/build-id.sh)"
    export FARADAY_BUILD
    {{docker}} build -t faraday-build-windows -f build/windows/Containerfile build/windows
    {{docker}} run --rm \
        -e SOURCE_DATE_EPOCH="{{source_date_epoch}}" \
        -e FARADAY_BUILD="$FARADAY_BUILD" \
        -v "$root":/src:ro \
        -v "$root/{{out}}":/out \
        -v "$root/{{cache}}/windows":/build \
        -v "$root/{{build_cache}}/cargo":/cargo \
        faraday-build-windows /src/build/windows/build.sh "{{what}}" "{{package}}" "{{bin}}"
    if [ "{{what}}" != clippy ]; then
        # No build of this recipe holds the work kept out of the app (F325).
        python3 -I -B tools/binary-crate.py absent "{{out}}/{{bin}}.exe"
        sha256sum "{{out}}/{{bin}}.exe"
    fi


# The stick's app for x86-64, static against musl, at
# out/faraday/x86_64-uefi/faraday, and beside it faraday-disk
# and faraday-grant: what build/image/run-build.sh puts in
# the image. The board's board.conf (build/image/boards/) names the
# Rust target and the C compiler; both are built in the pinned container
# build/device/, never with the host's compilers.
[group('build')]
faraday-stick-bin:
    #!/usr/bin/env bash
    set -euo pipefail
    build/device/run.sh "{{docker}}" {{stick_board}} "{{release}}" "{{dev}}" "{{version}}" "{{source_date_epoch}}" "{{build_cache}}"

# The Faraday USB stick image, at out/stick/faraday-x86_64-uefi.img
# (dev=1: -dev.img, with a console and a login on ttyS0), and beside it
# -boot.vfat, its boot partition's exact bytes, for faraday-stick-boot.
# Flash it to a stick and boot the laptop from it. A test release unless
# release=1 (docs/DECISIONS.md F5):
#
#   just faraday-stick-image                  a test release
#   just release=1 faraday-stick-image        a published release
[group('build')]
faraday-stick-image: faraday-stick-bin
    #!/usr/bin/env bash
    set -euo pipefail
    variant="{{stick_board}}-{{stick_panel}}"
    name="faraday-x86_64-uefi"
    if [ "{{dev}}" != "0" ]; then
        variant="$variant-dev"
        name="$name-dev"
    fi
    DOCKER="{{docker}}" FARADAY_RELEASE="{{release}}" FARADAY_VERSION="{{version}}" \
        build/image/run-build.sh \
        "{{stick_board}}" "{{stick_panel}}" "{{dev}}" "{{buildroot_tag}}" \
        "{{buildroot_commit}}"
    mkdir -p out/stick
    cp "out/pi/$variant/output/images/faraday-x86_64-uefi.img" "out/stick/$name.img"
    cp "out/pi/$variant/output/images/esp.vfat" "out/stick/$name-boot.vfat"
    ls -l "out/stick/$name.img" "out/stick/$name-boot.vfat"

# For development, not offered to users (docs/DEVELOPING.md): writes the stick
# image's boot partition over the first partition of a Faraday stick,
# leaving its data partition, vaults and settings as they are.
# Refuses a disk that is not on USB, has anything mounted, or
# whose partition table does not have a Faraday stick's layout
# (docs/STICK-IDENTITY.md §5.1); the device is typed
# back; it reads back and compares. dev=1 writes the -dev image's.
#
#   just faraday-stick-boot /dev/sdX
#   just dev=1 faraday-stick-boot /dev/sdX
#   just faraday-stick-boot --dry-run /dev/sdX    checks, writes nothing
#
# The target may be a regular file holding a stick image, for testing.
# Writes a stick's boot partition alone, for development.
[group('dev')]
faraday-stick-boot +args:
    #!/usr/bin/env bash
    set -euo pipefail
    name="faraday-x86_64-uefi"
    if [ "{{dev}}" != "0" ]; then
        name="$name-dev"
    fi
    dry=""
    set -- {{args}}
    if [ "${1:-}" = "--dry-run" ]; then
        dry="--dry-run"
        shift
    fi
    [ $# -eq 1 ] || { echo "usage: just [dev=1] faraday-stick-boot [--dry-run] /dev/sdX" >&2; exit 1; }
    exec build/image/stick-boot.sh $dry "out/stick/$name-boot.vfat" "$1"
