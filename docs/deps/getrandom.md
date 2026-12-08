# getrandom

**Cryptography:** computes

**Purpose.** The desktop shell's answer to `Command::RequestEntropy`: 32 bytes from the operating system's
random number generator, consumed into the core's session key.

**Shell only.** The core has no random number generator by design (§4.2:
the shell is the only thing that talks to the OS). `getrandom` is a
dependency of Faraday's desktop shells (`adapters/faraday-window`) alone;
it does not appear in any `core/` crate. The
stick shell reads `/dev/random`. On `main` the Starter's shell also drew
each stick's own disk and partition GUIDs and FAT serials from it
(`docs/STICK-IDENTITY.md` §4.2; they are not secret); on `next` the
Starter's writer is `adapters/faraday-os-adapter`, which does not depend
on it.

**Why this crate.** It is the standard binding to `getrandom(2)`,
`getentropy`, `BCryptGenRandom` and friends, with the fallbacks (older
kernels, `/dev/urandom`) handled, and it is already in the dependency
graph twice through `winit`'s platform crates, so it costs nothing.

**Cost.** Version 0.4, one crate plus `libc` on Unix, already present.

**Reopen when** the desktop shell moves to a platform layer that
exposes an RNG of its own.

**Review.** Trusted under F71 by F180: the Rand project's publisher (`github:rust-random/getrandom`) is a trusted publisher (`supply-chain/audits.toml`), which covers 0.4.3. 0.3.4, which `ahash` in the window stack takes, is an exemption, not reviewed by a human; an AI model read it for the project, the Linux and Windows backends in full, recorded under `ai-says-safe-to-deploy`, which grants no trust (F71).
