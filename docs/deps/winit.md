# winit

**Purpose.** The desktop window: creating the window, the event loop,
keyboard, mouse, touch and wheel input, scale factor and the frame pacing
call `Window::pre_present_notify` (`docs/MOTION.md`). Used by
`adapters/faraday-window` (`input.rs`, `view.rs`, `pace.rs`), which runs
the event loop for the desktop app (`roots/faraday-demo`) and the Starter
(`roots/faraday-starter-shell`).

**Where it ships.** The desktop app and the Starter, on Linux (Wayland and
X11) and Windows. It is not in the stick or Pi images, which have no
window system.

**Why this crate.** Opening a window and receiving input on four platforms
is the work of the platform APIs (Wayland, X11, Win32, AppKit), each with
its own quirks. `winit` is the standard cross-platform layer, and
`softbuffer` (`docs/deps/softbuffer.md`) presents pixels in its windows.
Its platform crates (`windows-sys`, `x11rb`, `wayland-*`, `objc2` and the
Android crates it locks) are the bulk of the desktop dependency tree; that
is why the stack is exempted as one and kept out of every `core/` crate
and the device images (`docs/deps/README.md`).

**Version and features.** `winit = "0.30"` in the workspace
`Cargo.toml`, with its default features except the Wayland frame's title:
`wayland-csd-adwaita-notitle` in place of `wayland-csd-adwaita`, so the
client-side frame some Wayland desktops (GNOME) ask for is drawn without
title text and no font is built into the Linux binaries (the titled frame
brings `ab_glyph` and a copy of Cantarell). It also brings `getrandom` into the graph, which
the desktop shell uses (`docs/deps/getrandom.md`).

**Review.** Not reviewed: an exemption in `supply-chain/config.toml` (F71).

**Reopen when** the 0.31 line is released and the shells move to it, when
a platform needs something `winit` does not give, or when the desktop
shells leave windows for a framebuffer.
