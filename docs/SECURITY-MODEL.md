# Security model

**Kind:** Reference

What runs on a Faraday stick or Pi, as whom, what each part can reach,
and what Faraday does not defend against. `docs/AUDIT.md` says which
crate computes which cryptography.


## One program, not a desktop

What is on the screen is not a desktop environment. There is no X11, no
Wayland, no window manager, no GPU driver, no toolkit and no browser
engine. The firmware sets up a framebuffer, the kernel hands it over, and
Faraday, one Rust program, lays out every screen, rasterises its own
fonts and writes the pixels into that framebuffer. Keys, clicks and
touches arrive as raw kernel input events, read per device.

The whole running system is the Linux kernel, BusyBox init with a short
boot script, and three Rust programs:

| Program | Runs as | Does |
|---|---|---|
| `faraday` | its own unprivileged user | The application. Holds every secret. |
| `faraday-disk` | a second unprivileged user | Reads and writes FAT on sticks and cards. Holds no key or passphrase: files pass through it to and from a stick, and are wiped once passed. Cannot read the application's memory or files. |
| `faraday-grant` | starts as root, then its own user with `CAP_CHOWN` only | Hands a stick's partitions to `faraday-disk` and authorises USB interfaces, deciding from `/sys`. Parses no file of a stick: to find a stick made for this build, its finder reads up to 64 MiB of the first partition, with every capability dropped, and searches it for the running build's release string. It hands no process a boot partition: Faraday writes none (F128); a stick is upgraded with Faraday Starter. |

No process can trace another, and each user's processes are invisible
to the others in `/proc`.

## When root is used

- **At boot.** The kernel starts BusyBox init as root. The boot script
  mounts `/proc`, `/sys` and `/dev` with nothing on them executable,
  mounts a RAM filesystem of its own on `/run` (no programs, devices or
  set-uid files), sets the kernel's ptrace restriction, hides kernel
  addresses, sets the USB authorisation policy, creates the directories
  and pipes the programs use in `/run`, starts the other two programs
  and, last, remounts the root filesystem read-only. It mounts no
  storage.
- **On the Pi, the screen script** (`/etc/init.d/screen`,
  `docs/IMAGES.md` §3.4) runs as root from the boot script before
  anything else is started: it mounts configfs, loads the overlay of the
  screen it finds from the initramfs's own files (never from the card or a
  stick), unbinds and binds vc4's driver, writes the shell's arguments to
  `/run/faraday-screen/args` and unmounts configfs. configfs is root's
  alone and gone before the application runs, so no overlay can be loaded
  later.
- **`faraday-grant`** starts as root and, before it reads anything,
  drops to its own user keeping only `CAP_CHOWN`, empties its capability
  bounding set and sets no-new-privileges.
- **`faraday-grant --find-boot`**, the finder of the stick a PC started
  from (`docs/STICK-IDENTITY.md` §5.2), starts as root and, before it
  reads anything but the medium's record, drops to its own user and
  group (`offind`) with no supplementary group and no capability,
  empties its bounding set and sets no-new-privileges. What it can then
  read is what any user can (`/sys`, the kernel's release string) and
  one kind of device node: the first partition of a USB disk laid out as
  a Faraday stick, which the grant helper makes `root:offind 0640` while
  it is not handed out. It cannot open the keyboard's or mouse's input
  nodes, the disk process's pipes in `/run/faraday-disk`, any other
  partition, nor a candidate's once it is handed to the disk process. It
  writes the record in `/run/faraday-find`, its own directory, which
  `rcS` links `/etc/faraday/exchange` to. It goes on looking while no
  stick of this build is found, as that user; on the Pi it reads the
  card's sequence number from `/sys`, waiting a few seconds for a card
  that comes up late, and ends.
- **After boot**, the root processes are init and two shell loops: one
  restarts the application under its user each time it locks, the other
  restarts `faraday-disk` under its user if it exits. When the
  application ends, init powers the machine off. None of these reads
  anything from a stick, a camera, a keyboard or a file.
- **Nobody can become root.** There is no login prompt, no getty, no
  `su`, `sudo` or `passwd`, and root's password is locked. Every process
  that handles input runs as an unprivileged user under
  no-new-privileges.

The development image (`just dev=1 faraday-stick-image`, a separate
file ending in `-dev.img`) adds a root login on the serial port for
debugging. It is not a release image.

## What the kernel can reach

The kernel is built with a fixed list of drivers and no loadable
modules. Each board has a `kernel.forbidden` and a `kernel.required`
list, and the build fails if a forbidden option is on or a required one
is off. The required list includes the kernel's own defences: it
randomises and checks its heap, and stops on detected corruption or an
internal error rather than carrying on.

- **No networking.** The network stack is not compiled in: no Ethernet,
  Wi-Fi, Bluetooth or USB network adapter has a driver, and there is no
  socket layer for one to use.
- **No internal storage.** On a PC the SATA, NVMe and eMMC drivers are
  not built, so the computer's own disk is invisible: it cannot be read,
  written or mounted. The firmware variable filesystem is not built
  either.
- **Removable storage, input and display, by platform.** Each
  platform has one build (`docs/IMAGES.md` §1). The Pi carries a display
  through the kernel (DRM), USB input and USB storage; the PC's command
  line has `efi=disable_early_pci_dma`.

  | | PC | Raspberry Pi |
  |---|---|---|
  | USB stick | Yes | Yes, as on the PC |
  | SD card | Only in a USB card reader that presents itself as USB mass storage. A built-in SD slot is not read: its driver is the one many laptops use for their internal eMMC disk. | Yes, its own slot, and in a USB card reader |
  | Keyboard and pointer | Built-in keyboard, touchpad and touchscreen, and USB | The panel's own touch, and USB keyboards, mice and touchscreens through the generic HID drivers only |
  | Display | The framebuffer the firmware set up | vc4 through the kernel's DRM: HDMI, reading the screen's EDID. vc4 binds the 3D engine and creates a render node; both DRM nodes are root's alone (0600), and no process after boot opens them. HDMI-CEC is not built and HDMI audio is off. The app writes `/dev/fb0`. |
  | Camera | A USB webcam, plugged in or built in, that offers uncompressed frames. Not a built-in camera on a MIPI lane, as in many recent thin laptops: its driver needs firmware and an image processor Faraday does not have. | Pi camera or USB webcam |

  The Pi's kernel builds the sound core, because the vc4
  driver will not build without it, and no sound driver: HDMI audio is
  turned off in the device tree, so no sound card exists. Its `/dev/snd`
  nodes, if any, are root's, as every node `mdev.conf` names no owner for.
  It is the board's kernel source with only the patches
  `docs/KERNEL-PATCHES.md` lists (three of Faraday's own, F205 and F221; no
  network code), none of which touches `KCMP`, so it also
  has `kcmp()`, which the kernel's DRM selects (F153):
  it says only whether two processes share a kernel object, for
  processes that pass ptrace's read check against the caller, and each
  process on the device runs as a user of its own. The PC
  leaves `kcmp()` out.

- **Why the stick comes out.** Nothing reaches a stick except through
  a stick visit, which writes only what waits For the stick, and only while
  nothing secret is open. Pulling the stick does not add that rule; it
  takes away the means to break it. With no stick attached, no fault in
  Faraday can write a secret to one, and a hostile stick has nothing to
  attack while a key or passphrase is in memory. A secret reaches a
  stick only sealed inside a vault, or unencrypted if the person asks
  for that. Faraday warns that anyone with the stick will be able to
  read it, and asks again before writing it.
- **What counts as secret text** (owner, 2026-12-10). Before a file goes For the stick unsealed, its
  bytes are read for a secret in every common text form, not only lower-case UTF-8: a byte-order mark is
  dropped, UTF-16 (either order) and Latin-1 are decoded, and letter case is ignored before the words of
  every seed list are looked for. Any bytes may look like UTF-16 (a mark, a zero byte), so it is one
  reading more: they are read byte for byte as well, and a stretch of plain text among them is looked
  through for a seed, a key or a share.
  Bytes that still do not read as text are never let out as public text:
  they need the person's hold, as any secret does. A harmless file in an odd encoding asks for a hold; a
  seed file saved by another tool never leaves unmarked. Built in the session's read of a file
  (`reads_as_secret` in `faraday-session`, over `faraday_codec::readings`; Transfer asks the same of a
  file it receives or sends): an arrival in the Inbox,
  a put into the Outbox and an Outbox file a lock carried are each read so. A file the reader names
  by a whole parse (a PSBT, a sealed file, a signed EFI image, an enrolment file, a picture of
  public codes) needs no hold for being binary. What a picture's file holds beside its drawing (a
  remark, bytes after its end; a compressed remark is not looked into) is read for a secret as text
  is, whatever its codes are.
- **Removable storage behind a boundary.**
  - The kernel parses no filesystem from a stick or card; it has no FAT
    driver. `faraday-disk` reads and writes FAT in Rust, as an
    unprivileged user.
  - Partitions are handed out one at a time. A whole-disk device is never
    handed out, and neither is the boot partition, so the running system
    cannot modify its own kernel.
  - Whether storage is attached is read from the kernel (`/sys/class/block`
    and the USB interface classes) at every scan, not from the disk
    process: a disk process that is slow, never answers or leaves a disk
    out of its list (no partitions, a boot-named partition) does not let a
    passphrase be typed or a key be loaded with a stick in. The disk the
    machine started from is left out only while its kernel sequence number
    is the one the boot record holds, on the Pi's own card as on a stick,
    so a different card put into the Pi's slot counts as attached, as does
    one whose number cannot be read; a record with no number leaves nothing
    out. Files and the
    Pull sheet say a stick is attached and cannot be read.
  - No removable storage is accessible while any secret is in memory.
    The boot stick comes out before a vault is unlocked. To write a vault
    back, Faraday seals it and restarts the application, and the stick
    goes in only after that.
- **A stick plugged in while a vault is open.** Two separate parts
  refuse it, so a fault in one does not open the stick:
  - `faraday-grant` hands a partition to `faraday-disk` only while the
    application has published that it holds no secret. With a vault
    open, the partition device stays root's and mode `0600`, and no
    Faraday process can open it. If the application stops being clean,
    every partition already handed out is taken back. Taking back
    changes who may open the partition and closes no handle: a
    `faraday-disk` that a hostile stick's filesystem has taken over, and
    that already holds a partition open, keeps reading and writing it
    after the application stops being clean. The other part still
    holds for what the process has not opened.
  - The application shows **A stick is attached · nothing has been read
    from it** with two choices: **Not now**, which leaves the stick
    untouched, and **Lock and use stick**, which locks (below) before
    the stick is read. While a stick is attached, passphrase fields take
    no typing and no key is loaded; every field of a vault entry or note
    counts as a passphrase field, and an entry or note is not opened for
    editing, since that puts its secrets in the form. A key's making
    takes no entry (dice, flips, coins, cards, hex digits, the device's
    generator) and makes no words, and nothing of it is drawn: not the
    entry just made, the strip, Words so far, the word list, the words
    made or the quiz. No reveal opens: everything on show is hidden as
    the stick arrives, and the device check answers no reveal ask until
    it is out. Typed seed words and shares take no key either. Typing,
    entry, reveals and key loads are held where every feature passes: the
    input route (every typed field declares whether it takes a secret or
    names the public thing it takes, with no default, and the runtime
    drops a key, an editing key or an on-screen keyboard's tap meant for
    a secret one; a page declares the same for the keys the root sends
    it, and the device and vault roots send a secret page none), the
    passphrase field (which takes no typing with a stick in, whatever its
    owner offers), the secret text field and the word grid, the
    key-making part (whose working and words are lent to a screen only
    for the proof `Facts::no_stick` mints), the reveal part (which
    forgets the ask it has out when a stick arrives), the vault area's
    gate (a vault page's press that opens a vault or a form of secrets,
    loads a key or makes one waits until the stick is out), the device
    check
    (which drops an ask it holds when a stick arrives and lets none
    through while one is in), the runtime's hide at a stick's arrival
    and the session's key boundary.
    What a feature still checks itself (a refusal it words, a job's
    answer it drops, what it lets go at a stick's arrival) is counted by
    a lint whose counts only fall.
    This holds for a stick the disk process lists and for storage only
    the kernel shows (a card reader, or a stick not yet listed): either
    closes the Krux passphrase sheet and empties the seed read's
    passphrase pair, which takes no typing until it is out, and a
    process that is not clean is asked to lock first.

  What the kernel does read from such a stick is its USB descriptors and
  its partition table. Its storage interface is the only one authorised,
  so a stick that also claims to be a keyboard types nothing.
- **USB devices.** On a PC and on the Pi the kernel
  has drivers for mass storage, keyboards and pointers, webcams and hubs.
  Nothing else has a
  driver. Interfaces are authorised one at a
  time: a device with a storage interface gets only that interface, so a
  stick that also claims to be a keyboard is never authorised as one. A
  keyboard other than the computer's built-in one, and not plugged in
  when Faraday started, is ignored until it types a random code shown on the screen, and until it is unplugged if
  it types three codes' worth of letters without it; after three such
  keyboards, new ones are ignored until Faraday starts again. A held device asks only once it is used, and one that never acts is
  never believed; a held keyboard's notice, which says to type any key on it, stays until its × or a key typed on a waiting keyboard, and a pointer's is a timed toast. The code's boxes mark the longest ending of what was typed that is a start of the code. Every keyboard and pointer is read exclusively by Faraday while it runs, a held one too, so
  the kernel's own terminal is given none of what is typed. What is plugged in while Faraday starts is trusted, as
  the person chose it, and one notice lists the external USB devices for
  10 s (never the stick Faraday started from: the notice waits until that
  stick is known, up to 30 s), which only its × or Escape from a trusted keyboard dismisses, never a held device (F202). A held device used while the lock notice
  after an idle lock shows takes the screen with its sheet, the notice
  waits under it and returns once the device is let in or kept out; the
  device's input does not put the lock or the power-off off, which may come while its sheet is up. A new
  pointer is ignored until a person approves it with a trusted pointer, or,
  while nothing trusted can point (a trusted keyboard does not), until it
  presses targets as a touchscreen does, or Enter on a trusted keyboard lets
  it in; only the pointer whose target shows moves the arrow, and nothing
  else it does reaches the app (F202). A new USB touchscreen is ignored
  until it taps targets the app draws in a row, each at a place drawn from
  the system's randomness, and until it is unplugged if it taps beside
  them three times;
  it counts toward the three devices kept out as a keyboard does (F153).
  It needs no other input, so an HDMI panel whose only input is its USB
  touch approves itself. Nine presses beside any target in a session, or
  three devices kept out, or 54 wrong letters from keyboards kept out or
  unplugged, end the targets until Faraday starts again; unplugging,
  Ignore and a lock do not clear the counts. There are as many targets
  as make a blind device's chance in a session no better than a
  keyboard's code allows, about 1 in 620,000 (F202). No USB
  device is trusted for the name it gives. A touchscreen on a bus that
  is part of the machine (a Pi panel's touch controller on I²C, a
  laptop's built-in touchscreen) is trusted input.
  A device that can capture the screen, arriving after a vault opened,
  hides what its item page shows at once: the eye's words, paperkey and
  other masked fields, a seed's code, and a TOTP secret's or a
  paperkey's code on the QR sheet. They show again with no press once the device is gone and
  checked again, or let through; a Lock in between drops them. Every other
  secret on show goes off the screen too, the words, SeedQR and passphrase
  of New key and Back up among them, and stays off until its Show is
  pressed again; the Seed XOR parts, which cannot be shown again, stay. A
  key's making is the exception: what is drawn from entries on the screen
  (the typed rolls, the word being made, Words so far and the words made
  from rolls, flips, coins, cards or hex) has no eye, goes off the screen
  at a device that can capture it or at the idle warning, and shows again
  with no press once the device is let through or the person returns; the
  words of this device's generator keep their Show.
  On a Pi with an HDMI screen the screen is judged by its EDID as on a
  PC, and again whenever the connector's status or EDID changes: a TV or
  a KVM swapped in mid-session is held and takes the secrets on show off
  the screen as a device does. On a PC the firmware's framebuffer gives no
  such event: Faraday reads the EDID the firmware passed at start, and a
  swap behind the firmware's framebuffer is not seen. The PC's image has
  no DRM driver, so there is no connector to look at again and nothing
  about the screen is said to be unreadable: a laptop on its own panel
  starts with no question about it.
- **Also absent:** swap, suspend, hibernation, core dumps, `/dev/mem`,
  `/proc/kcore`, kexec, debugfs, BPF, kernel probes and tracing,
  io_uring, asynchronous I/O, System V IPC, the kernel keyring, one
  process reading another's memory, comparing another process's kernel
  objects (`kcmp()`, except on the Pi), and
  Thunderbolt PCIe tunnelling. On
  a PC also the 32-bit system calls, raw HID access, virtio, the CD-ROM
  driver and the vendor-specific keyboard and mouse drivers, and on the
  Pi raw HID access, the CD-ROM driver, raw SCSI
  access and the vendor-specific keyboard and mouse drivers. On every Pi,
  `/dev/vcio`, the firmware mailbox from userspace. Kernel
  lockdown is forced to its strictest level from early boot, which
  closes whatever interface remains for a process to read or write
  kernel memory or raw hardware. The IOMMU is on from boot in strict
  mode.

## Stateless

- The root filesystem is linked into the kernel image. The firmware loads
  that one file into RAM, and nothing is mounted from the boot medium
  afterwards. Once boot setup is done it is read-only: a program, a
  library or the inittab init reads again at every lock cannot be
  replaced, by a helper or by the app. What is written after that is in
  RAM under `/run`, `/dev`, `/proc` or `/sys`. The initramfs's own root is
  remounted read-only in place, which keeps the boot one plain script
  with no second root to switch to; only init and its root shell loops
  could make it writable again, and they read nothing from outside. A
  remount that does not take does not stop boot: the self-test fails
  when `/` is not `ro` in `/proc/mounts` on the image, which blocks the
  app at start.
- Nothing is written to the computer. There is no driver for its disk
  and no access to its firmware variables.
- **The nonce history in a vault.** An opened vault's entries name each
  checked input on chain by its `r`, transactions of wallets not held
  here included, and a file vault's length grows about 200 bytes a
  signature (F227). Settings' Nonce history can turn it off.
- **What locking wipes, and how.** Locking seals every open vault into
  For the stick and then clears memory in two steps:
  1. The application drops every key, seed, passphrase and decrypted
     record it holds. What it holds is one rule over every area of its
     state (`docs/AT-LOCK.md`): each area says what it holds and what
     Lock wipes of it, and a new area does not build until it does. The
     same answer decides whether the process is clean (a stick handed to
     the disk process) and whether the idle lock comes: a key, an open
     vault, or a secret typed, scanned or shown in a tool. Each is kept in a type that overwrites its memory
     with zeros when it is dropped (the `zeroize` crate's volatile
     writes, which the compiler cannot optimise away). Typed words and
     passphrases are kept in a buffer that also wipes the old copy
     whenever it has to grow, and files from a stick are wiped on their
     way through the disk process, which outlives each lock.
  2. The application process then exits and a fresh one starts. The
     kernel overwrites every page a process frees with zeros before the
     page can be used again, and zeroes it again when it is handed out
     (built into the kernel as its default, and set on the command line
     as well). This also covers copies step 1 cannot reach, such as
     temporary values a library left on the stack.
     The panel is blanked as the process exits, so the last screen
     is not left showing until the next process draws.

  When the Inbox and Outbox cannot be saved and keys wait for their
  backup, the process does not exit, since the files and the backup's
  state would be lost. The old application is dropped and a fresh one is
  built in the same process over the Inbox, Outbox and kept settings it
  carries (moved, not copied); a toast says so. Step 2 does not happen
  then, so the process stays marked as not clean for the life of that
  application: no stick is handed to the disk process and every
  partition is taken back, until the next lock whose save works, or a
  power-off. Devices held back as new are asked about again.

  Seed-word files and other secret files copied in from a stick are
  removed from RAM at the same time. Files and From the stick, which
  hold only public or encrypted files, are kept for the fresh process,
  with the receipt of the last stick visit's write, and so is For the
  stick: every file there came in as what its put said, a public file
  of a named kind that a parse of the whole file reads as that kind
  (never a header alone: a picture's codes are decoded, an EFI image's
  signature checked over all its bytes, Secure Boot's lists and
  certificates read whole, and a wallet's sheet made into its PDF by
  the session from text it found clean), or a plain secret the person
  held the button to save (F129). A file Faraday cannot tell is
  refused there without the hold, and only the session is handed the
  files a lock carries.
  Nothing can be paged out first: there is no swap, no hibernation and
  no core dumps. How a copy that step 1 leaves behind is found by test
  is `docs/SECRET-LEAKS.md`.
- **Panic key.** Holding Super and S together for two seconds powers
  the machine off at once, from any screen: the panel goes black, the
  application wipes what it holds as it ends, and nothing is asked or
  saved. Settings shows it beside Power off.
- Powering off loses everything in RAM. What persists is only what is
  written to a stick: sealed vaults, signed transactions, public keys and
  certificates, and `faraday-settings.txt`, the display and idle
  settings, read from the boot stick at the next boot. Nothing read from
  that file can turn off the idle lock or change the network.
- While Make a new wallet holds the idle lock, the seed words, SeedQR and
  passphrase on show are put away at the time the warning would come; the
  flow and its keys stay.

## Why not a stripped-down amnesiac Linux

An amnesiac live system makes a general-purpose desktop forget. Its
amnesia is a policy laid over a system that can still reach a network
and a disk. Faraday does not have those capabilities to begin with.
Every component that parses input is attack surface, and Faraday's
complete list of untrusted input fits in one paragraph.

| | Amnesiac live Linux | Faraday |
|---|---|---|
| What runs | A display server, a desktop, a browser and hundreds of packages | The kernel, init and three Rust programs |
| Network | Stack and drivers present; disabled, firewalled or routed | Not compiled in |
| The computer's own disk | Driver present; the system can mount it | No driver |
| Kernel drivers | Loadable modules for most hardware | A fixed list; no module loading |
| Filesystems on sticks | Parsed by the kernel, often mounted automatically | Parsed by an unprivileged Rust process |
| Administrator access | An optional administrator password, `sudo` | No login, no `su`, no `sudo` |
| USB devices | Any class a driver exists for | Storage, input, camera and hub only, authorised interface by interface; a new keyboard proves a person is at the screen |

**A live system with networking compiled out.** Removing networking
from the kernel removes one subsystem. The rest of the kernel is decided
by the software above it. systemd requires control groups; a graphical
desktop draws through the kernel's GPU driver stack; browser sandboxes
use namespaces and seccomp; mounting a stick needs filesystem drivers in
the kernel. These are where many Linux privilege-escalation bugs have
been found, and they cannot be compiled out without breaking the
programs that need them. Above the kernel, a desktop and a browser bring
in font engines, image decoders, a JavaScript engine, D-Bus, udev and
polkit, all of which parse untrusted data and run as the same user as
the wallet. Faraday's kernel carries only what one program needs, and
the build fails if a forbidden option is turned on. The secrets are in a
process no other program shares a user with.

Faraday still runs the Linux kernel, with its USB, input and camera
drivers, and its own Rust dependencies. A bug in a driver Faraday keeps
is still a risk. What Faraday removes is everything else.

## Where keys live in the program

Inside the app, one crate holds key material: `faraday-keys`
(`docs/KEYS.md`, F70). The session's keys and an open vault's decrypted
records are private fields there; the rest of the app holds a key's
place and its public facts, and asks the crate to sign, derive or show.
A secret leaves the crate only for one of sixteen named reasons (shown on
screen, copied by hand, a SeedQR, a paper form, a file to the Outbox and
the like), as a value that is never printed, never copied by `Clone`,
and wiped when dropped. `just` fails if code outside the crate names a
master key, a seed or a private key, makes seed words into a key, or
calls a primitive that takes a secret (clippy's key boundary entries in each layer's `clippy.toml`, `app/clippy.toml` and the others),
or if a shipped binary carries the test helpers that can reach one
(`tools/lint-keys-tests.sh`). This narrows what a bug in a screen or a
flow can leak; it does not change what the process as a whole holds, and
everything below about the process still applies.

## Vault cryptography

- A file vault is one KDBX 4 file, the format KeePass writes. Its header
  (format version, Argon2id cost and a random 32-byte salt) is not
  secret. Everything after it is ciphertext, in blocks that each carry an
  HMAC.
- **Key.** The passphrase is put in Unicode NFC first, so "é" typed as one
  character or as "e" and an accent is one passphrase; nothing else is
  changed in it. KDBX's composite key (SHA-256 of SHA-256 of the
  passphrase) goes through Argon2id version 1.3 under the salt, and
  SHA-256 and SHA-512 over the result and a random master seed give the
  encryption key and the HMAC keys. Faraday creates vaults with 64 MiB to
  1 GiB of memory, 3 passes and 4 lanes, chosen for the weakest machine
  that will open the vault.
- **Cipher.** ChaCha20 with a random 12-byte IV, fresh every time the
  vault is sealed, and HMAC-SHA-256 over the header and over every 1 MiB
  block with a key of its own. A changed salt or cost makes the header's
  HMAC fail rather than changing what a guess costs; every block's HMAC is
  checked before any byte of it is decrypted.
- **Key commitment.** The HMACs are keyed from the same key as the
  cipher, so a file that verifies under two passphrases cannot be made
  without breaking HMAC-SHA-256 or SHA-512.
- **Seal count.** The file holds a count of the times it has been sealed
  and the time of the last seal, inside the encrypted body, so whoever
  opens it can tell an older copy from a newer one.
- **Padded to a step.** A file vault starts at 32 KiB of contents and
  each seal pads them with line feeds after the document to the smallest
  multiple of 32 KiB that holds them, up to 128 MiB. No size is chosen:
  the length shows how much the vault holds to within 32 KiB, and that it
  grew or shrank between two copies. Memory is checked before a file is
  read, an unlock and a seal.
- **Limits before work.** A reader checks the stated cost against fixed
  limits before allocating memory, and checks every HMAC before parsing
  anything inside.
- **Writing back.** A sealed vault is written as a new file, read back
  and compared byte for byte, then renamed over the previous copy.
- **The passphrase is what protects it.** Doubling the Argon2id cost adds
  one bit; one more word from the EFF long list adds 12.9. The built-in
  dice generator makes word passphrases, and a six-word one is 77.5 bits.
- **Readable without Faraday.** The format is KDBX 4, and Faraday's use
  of it is published in `docs/VAULT.md`, with test vectors in
  `tools/vectors/vault/`. `tools/vault/open.py` prints a vault with
  pykeepass, with no Faraday code. No KeePass app has yet been tried on
  what Faraday writes.

## Why this construction holds up

The pieces above are chosen so that the usual ways a passphrase-sealed
file goes wrong are absent by construction, not patched after the fact.

- **Standard primitives, used in the standard way.** Argon2id is the
  current recommendation for passphrase stretching, and KDBX 4 with
  ChaCha20 and HMAC-SHA-256 is the format KeePass apps have used for
  years; the primitives come from vetted crates rather than anything
  invented here (`docs/AUDIT.md`). The work is in how they are combined;
  none of it is new cryptography.
- **Memory-hard stretching.** Argon2id makes each guess cost memory as
  well as time, which is what denies an attacker the advantage of
  massively parallel hardware. It raises the floor under a passphrase; it
  does not replace a strong one.
- **A fresh key at every seal.** Each seal draws a new salt, master seed
  and IV, so no key and IV pair is ever used twice and correct use needs
  no counter and no saved state.
- **Nothing is compressed before encryption.** Compressing secrets before
  sealing them can leak their content through ciphertext length; Faraday
  writes no compression, and the fixed size means a file's length reveals
  only its size bucket, never how much is stored or what kind of thing it
  is.
- **Open, not obscure.** The format is KDBX 4, which KeePass publishes;
  Faraday's use of it is written down, has test vectors, and is opened
  by pykeepass, a reader Faraday's authors did not write
  (`tools/vault/open.py`). Faraday's own reader and writer are not yet
  checked in both directions against KeePassXC and keepass-rs, nor
  reviewed outside Faraday (F160, F177). Its security rests on the
  passphrase and the primitives alone — not on the format
  staying secret, and a vault outlives the program that wrote it.

## What this does not defend against

- A malicious Faraday binary. The defence is reproducible builds, checked
  by people other than the author (below).
- Compromised firmware, hardware implants, and cold-boot attacks on RAM.
  A session ended by a hard reset, a halted panic or a power cut skips
  the wipe at lock and power-off, so RAM can keep what it held for a
  while. Faraday does not set the firmware's memory-overwrite request,
  which asks the firmware to clear RAM at the next boot: it needs the
  firmware-variable filesystem in the kernel, and Faraday keeps no
  access to firmware variables (Stateless, above).
- The management processors under the operating system: Intel's
  Management Engine (CSME) with its remote management, AMT, and AMD's
  Platform Security Processor (PSP). They run below Faraday's kernel, so
  its missing network stack and drivers do not bind them. AMT's remote
  screen and keyboard (KVM redirection), where AMT is set up, works
  whatever operating system runs, Faraday included, and Faraday has no
  Management Engine (MEI) driver with which to detect it. The Learn page
  `docs/guide/start/what-else-runs.md` says which computers have
  AMT and what to do.
- A boot stick changed on an online computer. The stick's boot partition
  holds the kernel and the application, and the release's boot file is
  unsigned, so Secure Boot is off while Faraday runs. When the stick is
  plugged into an online computer, malware there can rewrite the boot
  partition: on Linux, as the person, with no prompt; on Windows it is
  an EFI system partition with no drive letter, which needs
  administrator rights (suspected, not shown); on a Pi card it is plain
  FAT, and `cmdline.txt` and `config.txt` are editable files. Faraday
  looks only for the release string and runs what it finds. Faraday
  Starter will check a stick's boot partition against the release each
  time it sees the stick (`docs/STARTER.md` §10.4, not built yet), which
  catches a stick changed elsewhere and not malware on the computer
  doing the check. A person who wants more keeps the boot stick offline
  after it is made, with a second plain stick or QR codes for files, or
  signs the boot file with their own Secure Boot key (`docs/guide/start/replace-faraday.md`).
- A weak passphrase.
- A malicious device that shows only as a keyboard or mouse and is plugged
  in when Faraday starts: it is trusted, and a notice lists it so a person
  can see it, but it can type or click blind. The owner accepts this (F202).
  A device with a storage interface gets no keyboard interface authorised,
  so that kind of stick still types nothing.
- Timing and memory side channels on the device. An attack of this kind
  needs someone measuring the offline computer while it runs, or reading
  its memory after use, which the device's use (in a secure place,
  powered off afterwards) and cold boot's place above put outside this
  model. What Faraday does is bounded: its own secret types wipe what
  they hold, a secret leaves the application's state at a lock (a screen
  left only takes it off the screen, F347), the application restarts at every lock and the
  kernel zeroes freed memory, signing goes through a constant-time
  library, and a comparison that decides access is constant-time. Beyond
  that, a copy of a secret left in freed memory, on the stack or in a
  library's own buffer, and code whose time depends on a secret, are not
  looked for and not fixed (`docs/KEYS.md`, "What wiping does not
  reach").
- Secrets in Faraday Demo and the Starter. They run on an online computer
  and are for trying Faraday with test data, not for keys that hold money.
