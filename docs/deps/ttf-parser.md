# ttf-parser

**Purpose.** Reading glyph outlines out of a font file in
`tools/fontbake` (`faraday-fontbake`), the build-time baker that turns the
fonts in `tools/fonts/` into the outline data `faraday-draw` draws text from
(`kit/faraday-draw/assets/` and `kit/faraday-draw/src/fonts_generated.rs`).
`Face`, `OutlineBuilder` and glyph metrics are the parts used.

**Where it ships.** Nowhere. The baker is run by hand with `just fonts`
(`justfile`) and never runs on a device. Its output is data checked into
the tree; the device, Faraday Demo and Starter builds contain no font
parser, and no root depends on the baker (a tool, 01 T1).

**Why this crate.** A font file is a table-driven binary format (`glyf`,
`CFF`, `cmap`, `hmtx`) with composite glyphs and hinting data. Reading
outlines from it is a parser of its own, and doing that once at build time
with a maintained crate keeps the device free of it. `ttf-parser` is pure
Rust, safe, with no allocations. On `main` it was already in the lock
through `winit`; on `next` the baker is what brings it.

**Version and features.** `ttf-parser = "0.25.1"` in the workspace
`Cargo.toml`, default features, the version `main` pinned. `deny.toml`
names its advisory (unmaintained) and why it is accepted: no device binary
links it, and it reads only the fonts committed in `tools/fonts/` and the
downloads the baker checks against pinned digests.

**Review.** Not reviewed: an exemption in `supply-chain/config.toml` (F71).

**Reopen when** the baker is replaced by prebuilt outlines checked in
from another source, or when the fonts used need a table `ttf-parser`
does not read.
