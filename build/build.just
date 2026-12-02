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
