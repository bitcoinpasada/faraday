# Hardware: boards, platforms and screens

**Kind:** Reference

Where Faraday runs, on which screen, with what layout and motion, how it
reads codes and files, how it is kept off the network, and which
laptops to choose for the stick. Each row points to the document that
holds the detail; this one collects them. The website's hardware page
follows this document and is never ahead of it.

## 1. Platforms

| Platform | Image or file | Runs on | State |
|---|---|---|---|
| The stick | `faraday-stick-X.Y.Z-x86_64-uefi.img.xz` (`docs/IMAGES.md` §1) | a 64-bit PC with UEFI firmware (one build, with `efi=disable_early_pci_dma` on its command line); an Intel Mac runs it as a PC (`docs/guide/start/mac-intel.md`) | released; booted in QEMU with OVMF (`docs/IMAGES.md` §10.2) and on a laptop (the kernel with `efi=disable_early_pci_dma`, 2026-10-31) |
| The Pi, the 2.8-inch screen | `faraday-pi-X.Y.Z.img.xz` (main's `faraday-pi-image` recipe), one image for every Pi screen | a Raspberry Pi 3B, 3B+ or Zero 2 W with the Waveshare 2.8-inch DPI panel, with USB keyboards, mice and sticks (`docs/IMAGES.md` §2, §3) | built, not tried on the one image: looking for testers (the earlier 2.8-inch image was tried on the panel) |
| The Pi, HDMI screen | the same file | a Raspberry Pi 3B, 3B+ or Zero 2 W with an HDMI monitor and a USB keyboard and mouse, or Waveshare's 10.1-inch HDMI LCD (B) with its USB touch (IMAGES §3) | built, not tried: looking for testers |
| The Pi Zero 2 W | the Pi image, `build/image/boards/pi3` | a Raspberry Pi Zero 2 W with the same screens | built, not tried: the Pi image carries its device tree (F186); nobody has booted it on a Zero 2 W; with 512 MB of memory it opens vaults of 64, 128 and 256 MiB, and Create and a vault's Memory dialog offer it no more (`docs/VAULT.md`) |
| Faraday Demo | inside the Linux and Windows Starters (`docs/DEMO.md` §1) | Linux and Windows, x86_64 | released, for trying Faraday: not air-gapped |
| The Starter | `Faraday-Starter-X.Y.Z-Linux.tar.gz`, `-Windows.exe` (`docs/STARTER.md` §1.1) | Linux and Windows, x86_64 | released on Linux and Windows |

The Starter writes sticks and Pi cards and holds no keys. Faraday Demo
runs on a computer that is on a network. It is a simulator with
Practice's samples (`docs/DEMO.md`), not a signing device.

## 2. Screens and layout

A screen's size class comes from its width in dp at its density
(`docs/LAYOUT.md` §2), divided by the text size factor; a larger text
steps the layout down. Navigation by class is LAYOUT §3.

| Screen | Pixels | Density | dp | Class, navigation |
|---|---|---|---|---|
| Waveshare 2.8-inch DPI panel (the Pi) | 480 × 640, portrait natively | 286 dpi (`build/image/panels/any/screens/waveshare-28dpi/panel.conf`) | 359 × 479 (F342) | compact and short: Home is the menu, every other page has its bar with a back chevron; no Rotation (`docs/ORIENTATION.md` §5) |
| A 7-inch panel, landscape (a small tablet, a panel PC or a portable monitor on the stick) | 1024 × 600 | 170 dpi, from its EDID | 964 × 565 | expanded and low: the navigation rail |
| A 7-inch panel, portrait | 600 × 1024 | 170 dpi | 565 × 964 | compact: the navigation bar at the foot |
| A 10-inch panel, portrait | 800 × 1280 | 150 dpi | 853 × 1365 | expanded: the rail |
| A 10-inch panel, landscape | 1280 × 800 | 150 dpi | 1365 × 853 | large: the expanded rail |
| A PC monitor or laptop screen on the stick | its firmware mode | `faraday.dpi=160`, doubled at 2800 pixels wide or more (F101) | its pixels, or half | expanded to extra-large: the rail or the expanded rail |
| An HDMI screen on the Pi (`build/image/panels/any/screens/hdmi`) | the mode the kernel chose from its EDID | its EDID's on a screen of 11 inches or less, `faraday.dpi=160` otherwise | by its mode | by its width, as on the stick |
| Faraday Demo's window | 1280 × 800 at first, any size | the system's scale | its size | any class, laid out again at every size; the Size menu shows the panels above (`docs/DESKTOP-HOST.md` §10) |

A 7-inch or 10-inch panel starts in landscape, and Settings › Display ›
Rotation turns it and its touch (`docs/ORIENTATION.md`). A screen of
11 inches or less takes its density from its EDID (ORIENTATION §2.1).
The app lays out every one of these sizes. The Pi image is built for
the 2.8-inch panel and for an HDMI screen, one image that finds its
screen at boot: `build/image/panels/any` holds the two screens'
values and overlays, and `build/image/panels/` the PC's firmware
framebuffer. A 7-inch screen is the stick's, on a small PC or tablet, or
an HDMI one on the Pi.

## 3. Motion

Every platform starts with full motion. Reduce motion (Settings ›
Appearance) is off on a first start (`docs/MOTION.md` §3.5). Fades
follow Reduce motion alone: where frames are slow a fade shows in steps,
and the timings lines say how far apart they come (`docs/MOTION.md`).

## 4. Input, camera and storage

The stick's and the Pi's kernels carry only the drivers
`docs/SECURITY-MODEL.md` lists ("What the kernel can reach").

| | The stick (PC) | The Pi |
|---|---|---|
| Touch, keyboard, pointer | built-in keyboard, touchpad and touchscreen; USB ones once approved | the panel's touch, or the HDMI panel's USB touch once approved by a tap on the target; other USB keyboards, mice and touchscreens once approved, as on the stick |
| Camera, for QR codes | a USB webcam, plugged in or built in, that offers uncompressed frames; not a MIPI camera (`docs/IMAGES.md` §10.14) | a USB webcam that offers uncompressed frames; a Camera Module v1 or v2, tried with the earlier 2.8-inch image, and on the one image beside the 2.8-inch panel and an HDMI screen to be tried (`docs/IMAGES.md` §3.3); not Camera Module 3 (`build/image/boards/pi3/linux.fragment`, "camera, legacy stack") |
| Files | USB sticks; an SD card only in a USB reader | its own SD slot and USB sticks |

On the stick and the Pi, FAT is read by `faraday-disk` in Rust, not by
the kernel. Faraday Demo reads files through the computer's own system
and opens its camera through V4L2 or Media Foundation.

## 5. How each is kept off the network

- **The stick and the Pi.** The network stack is not compiled in: no
  Ethernet, Wi-Fi, Bluetooth or USB network driver, and no socket layer
  (`docs/SECURITY-MODEL.md`, "No networking"). A Pi 3's Wi-Fi and
  Bluetooth chip is never given its firmware, so it never runs. A PC's
  own disks are invisible.
- **Faraday Demo and the Starter** run on a computer that may be on a
  network. Neither is a place for real keys.

## 6. Considered, not supported

### 6.1 Waveshare ESP32-P4-WIFI6-Touch-LCD-7B

A 7-inch 1024 × 600 IPS board with GT911 capacitive touch, MIPI-DSI and
MIPI-CSI. It has an ESP32-P4 (two RISC-V cores, up to 400 MHz, 768 KB
SRAM, 32 MB PSRAM, 32 MB flash) and an ESP32-C6 module for Wi-Fi 6 and
Bluetooth 5. It costs about US $50. Studied without a board on
2026-10-28. Not supported, and not being ported.

On its panel Faraday would be expanded and low in landscape (964 × 565
dp, the rail) and compact in portrait. It would run under Reduce motion,
because a full frame on the P4 is estimated at 50 to 100 ms.

What carries over:

- The core crates are `no_std` already, except that `faraday-selftest`
  links std for two reads of the Linux image (`/run/faraday-stateless`
  and `/proc/mounts`, which check the read-only root); a port would
  replace those two reads.
- `faraday-core` takes its time from the shell's ticks and does no I/O of its own; the self-test it runs makes the two reads above.
- libsecp256k1 builds for RISC-V.
- Rust's std on ESP-IDF (`riscv32imafc-esp-espidf`, ESP-IDF 5.2 or
  later) has threads, files and time. The app would need a new shell:
  the DSI panel, GT911 touch, the CSI camera, SD and USB through
  `faraday-fat`, the chip's TRNG, and a wipe and reset at Lock.
- The TRNG draws on ADC and ring-oscillator noise and needs no radio
  running.

What stands in the way:

1. **Vault memory.** Faraday makes vaults of at least 64 MiB of Argon2
   memory (`docs/VAULT.md` §3.1), and the board has 32 MB in all. A vault
   it could open would be made at 16 MiB or less, below Light. That is
   the owner's decision, not taken.
2. **The radio.** The C6 boots its own flash at power-on, whatever the
   P4 runs. Without a radio means the C6 module desoldered, or its flash
   erased and the erase checked. No ESP32-P4 board without a C6 was
   found. ESP32-S3 boards carry the radio in the chip and are not
   candidates.
3. **The security model.** `docs/SECURITY-MODEL.md` rests on Linux:
   - separate users and processes;
   - the disk process alone touching sticks;
   - a fresh process at Lock in pages the kernel zeroes;
   - lockdown and no modules.

   One ESP-IDF image in one address space would need a model of its
   own.
4. **Secure boot.** Espressif's advisory AR2026-006 says the P4's ROM
   ECDSA check may accept invalid signatures, so RSA-3072 secure boot
   would be used. ESP-IDF is a large body of C that Faraday has not
   reviewed (F71).

Help is welcome. The work that would decide it is a measurement on the
board before any port:

- a full frame and a scroll step drawn by `faraday-draw`;
- Argon2id at 16 MiB;
- a 640 × 480 QR frame read by rqrr;
- a PSBT signed;
- a check, with a scanner, that an erased C6 stays silent.

Sources: Waveshare's wiki and FAQ for the board, Espressif's ESP32-P4
product page, ESP-IDF's random number documentation, Espressif's
security advisories, and Rust's ESP-IDF platform-support page, read
2026-10-28.

## 7. Choosing a laptop for the stick

A laptop is the better machine for the stick. This section says what one needs, lists the laptops the
stick has been started on, and lists candidates to try.

### 7.1 What a laptop needs

- **Firmware.** 64-bit x86 with 64-bit UEFI, and Secure Boot that can be
  turned off. Not legacy BIOS only (most made before 2012), not 32-bit
  UEFI (Bay Trail and Cherry Trail Atom netbooks and tablets), not a
  Chromebook (its firmware starts no USB stick until it is reflashed).
- **Wi-Fi and Bluetooth on a removable card,** M.2 2230 or half-size mini
  PCIe, not soldered. Every card listed here is a Wi-Fi and Bluetooth
  combo, so taking it out removes both radios. A CNVi card (Intel 9560,
  AX201, AX101) is still a removable card when it sits in a slot; the
  chip's name does not say whether it is socketed, a service manual or a
  teardown photo does.
- **A webcam on USB** that offers uncompressed frames, not a MIPI camera.
  Mainstream lines are USB up to about 2022; Intel 12th-generation and
  later premium and thin business models moved to MIPI. A laptop with a
  MIPI camera runs Faraday without a viewfinder (`docs/IMAGES.md` §10.18,
  "What does not").
- **No vPro.** The Management Engine is in every Intel chip; AMT, its
  remote-management part, is active only on vPro chips. Celeron, Pentium,
  the N-series, every Core i3 and the consumer i5 and i7 are not vPro, and
  AMD has no AMT. Business models are sold both ways, so the CPU in the
  listing decides:

  | Generation | Not vPro | vPro (avoid) |
  |---|---|---|
  | 4th–5th (2014–15) | i5-4200U, i5-4210U, i5-5200U | i5-4300U, i5-5300U, i7-x600U |
  | 6th (2016) | i5-6200U, i7-6500U | i5-6300U, i7-6600U |
  | 7th (2017) | i5-7200U, i7-7500U | i5-7300U, i7-7600U |
  | 8th (2018–19) | i5-8250U, i5-8265U, i7-8550U, i7-8565U | i5-8350U, i5-8365U, i7-8650U, i7-8665U |
  | 10th (2019–20) | i5-10210U, i7-10510U, i5-1035G1 | i5-10310U, i7-10610U |
  | 11th (2020–21) | i5-1135G7, i7-1165G7 | i5-1145G7, i7-1185G7 |

The touchpad may be PS/2 or I2C-HID, the graphics any Intel or AMD (the
firmware's framebuffer is used), and the internal disk does not matter:
the stick never reads it.

Some firmware refuses a card it has not approved (a card whitelist:
Lenovo's error 1802, HP's 104). These errors are for an unapproved card
fitted; forum reports say taking the card out clears them.

### 7.2 Known to work

A laptop is listed here once someone has started the stick on it and
taken the card out.

| Maker and model | Years | What was tried | Where the card is | Starts with no card | Date and Faraday version |
|---|---|---|---|---|---|

What was tried means the screen, keyboard, touchpad, the camera reading
a QR code, and a USB stick visit.

### 7.3 Candidates, not yet tried

None of these has been started with Faraday. They were researched in
November 2026 from makers' service manuals and spec sheets, iFixit and
teardowns. Prices are approximate, in US dollars. Confidence is
**Confirmed** from the maker's manual or spec sheet, or an iFixit guide
for that model; **Sibling model** from a sibling model or a teardown; or
**Unconfirmed**, from general knowledge.

#### The picks

New:

- HP 14 (14-dq6xxx): N150 or N250, M.2 card behind the bottom cover, USB
  webcam, about $199.
- Lenovo IdeaPad 1 14IJL7 / 15IJL7: Celeron N4500 or N5100, Pentium
  N6000, M.2 card held by 1 screw, $195–$225.
- Lenovo IdeaPad 1 14AMN7 / 15AMN7: Athlon or Ryzen 3 (AMD), M.2 card,
  $180–$250.
- Lenovo IdeaPad Slim 3 14IAN8 / 15IAN8: N100, N200 or i3-N305, M.2 card
  held by 1 screw, $170–$250.

Used:

- Lenovo 100e 2nd Gen (Windows): Celeron N4000 or N4100, or AMD A4, card
  under the battery, $50–$90.
- HP 240 / 250 G8: not-vPro Intel, M.2 card, USB webcam, $70–$160.
- Dell Latitude 3390 / 3490 / 3590: not-vPro Intel, M.2 card under a
  bracket, $70–$140.
- Lenovo ThinkPad T480 / T480s: i5-8250U or i7-8550U, M.2 card, no card
  whitelist, $130–$200.
- Lenovo ThinkPad E485 / E495 (AMD): Ryzen, M.2 card, $90–$160.
- HP 245 / 255 G8 (AMD): Ryzen, M.2 card, $70–$160.

#### New, cheapest first

| Maker and family | CPUs without vPro (or AMD) | Card and how to reach it | Price | Confidence | Source |
|---|---|---|---|---|---|
| Lenovo IdeaPad 1 14IGL7 / 15IGL7 (2022 on) | Celeron N4020 / N4120 | M.2 card | $150–$200 | Confirmed | Lenovo PSREF |
| Asus E410MA / L410MA | Celeron N4020 / N4500 | M.2 card; 10 bottom screws, move a ribbon cable aside, 1 card screw | $150–$200 | Confirmed | iFixit L410MA guide |
| Chuwi GemiBook XPro (2023 on) | N100 | AX101; socketed or soldered not known, parts change by batch | $150–$250 | Unconfirmed | Manjaro forum |
| Lenovo IdeaPad Slim 3 14IAN8 / 15IAN8 (2023 on) | N100 / N200 / i3-N305 | M.2 card; 9 (14") or 10 (15") screws plus latches, 1 card screw | $170–$250 | Confirmed | Lenovo HMM; PSREF |
| Lenovo 100w Gen 4 / Gen 5, 14w Gen 2 (education) | N100 / N200, N150; AMD Athlon | M.2 card; 14w Gen 2: base cover, 1 screw | $180–$250 | Confirmed | Lenovo PSREF; 14w Gen 2 HMM |
| Lenovo IdeaPad 1 14AMN7 / 15AMN7 (2023 on) | Athlon 7120U / 7220U, Ryzen 3 7320U | M.2 card | $180–$250 | Confirmed | Lenovo PSREF |
| HP HP 14 “AI PC”, 14-hc0xxx (2025) | N150 / N250 / Celeron N4500 | M.2 card, 4 bottom screws. Webcam is USB 2.0 | $190–$230 | Confirmed | HP maintenance and service guide |
| Lenovo IdeaPad 1 14IJL7 / 15IJL7 (2022 on) | Celeron N4500 / N5100, Pentium N6000 | M.2 card, 1 screw (M2×3); screwed bottom cover | $195–$225 | Confirmed | Lenovo PSREF; Lenovo HMM |
| HP HP 14 / Stream 14, 14-dq6xxx (2025) | N150 / N250 | M.2 card; 2 feet, 9 screws, 1 card screw. Webcam is USB 2.0 | $199 | Confirmed | HP maintenance and service guide |
| Lenovo V14 / V15 G4 AMN (2023 on) | Athlon 7120U / 7220U, Ryzen 3 7320U | M.2 card | $200–$250 | Confirmed | Lenovo PSREF |
| Acer Aspire Go 15 AG15-31P (2024 on) | N100 / i3-N305 | M.2 card, 1 screw | $200–$250 | Confirmed | iFixit AG15-31P guide |
| Acer Extensa 15 EX215-33 | N-series | M.2 card, described as upgradable | $200–$250 | Sibling model | LaptopMedia snippet |

#### Used, cheapest first

Usually under $200.

| Maker and family | CPUs without vPro (or AMD) | Card and how to reach it | Price | Confidence | Source |
|---|---|---|---|---|---|
| Lenovo 100e 1st Gen (81CY, 2017–18) | Celeron N3350 | Removable card under base cover and battery | $40–$80 | Sibling model | Lenovo HMM |
| Lenovo 100e 2nd Gen, Windows (81M8 Intel, 82GJ AMD; 2019–21) | Celeron N4000 / N4100; AMD A4 | Combined module; 9 lower-case screws, battery (4 screws), 1 card screw | $50–$90 | Confirmed | Lenovo HMM |
| Lenovo ThinkPad 11e / Yoga 11e Gen 3–5 (2016–19) | Celeron N3160 / N4100, Pentium, Core m3 | M.2 2230, bottom cover. Avoid Gen 1–2 (N2930 / N2940): possible 32-bit UEFI | $50–$90 | Unconfirmed | — |
| Lenovo 14w 1st Gen (81MQ) | AMD A6-9200C | M.2 Wi-Fi/BT part listed | $50–$90 | Sibling model | Lenovo parts listing |
| Lenovo 300e 1st Gen (81FY) / 300e 2nd Gen, Windows | Celeron N3450 / N4120 | 1st Gen: the same M.2 part as the 100e 1st Gen | $50–$100 | Sibling model | Lenovo parts listing |
| Lenovo ThinkPad X240 / X250 (2014–15) | i3, i5-4200U, i5-5200U | M.2 2230, bottom cover, about 7 screws. Card whitelist (applies to a fitted card) | $60–$100 | Unconfirmed | — |
| Lenovo ThinkPad L440 / L450 / L460 / L470 (2014–17) | i3, Celeron, i5-x200U | M.2 2230, bottom cover. Card whitelist | $60–$110 | Unconfirmed | — |
| Dell Latitude E5450 / E5470 / E5570 (2015–16) | i3, i5-5200U, i5-6200U | M.2 2230 combo card, base cover | $60–$120 | Unconfirmed | — |
| Dell Latitude 3380 / 3480 / 3580 (2017) | Celeron, i3, i5-7200U | M.2 2230, base cover | $60–$120 | Unconfirmed | — |
| HP ProBook 430 / 440 / 450 / 470 G3–G4 (2016–17) | i3, i5-6200U, i5-7200U | M.2 2230, bottom cover. Whitelist reports mixed | $60–$120 | Unconfirmed | — |
| Lenovo ThinkPad 13 Gen 1 / 2 (2016–17) | Celeron, i3, i5-6200U / 7200U | M.2 2230, bottom cover | $70–$110 | Unconfirmed | — |
| Lenovo ThinkPad T440 / T440s / T450 / T450s (2014–15) | i3, i5-4200U / 4210U, i5-5200U | M.2 2230 combo card, bottom cover, about 8 captive screws. Card whitelist | $70–$120 | Sibling model | A blog post on removing the Wi-Fi whitelist |
| Lenovo IdeaPad 1 14IGL05 (2020) | Celeron N4020, Pentium Silver | M.2 card, 1 screw, bottom cover | $70–$120 | Confirmed | iFixit 14IGL05 guide |
| Dell Latitude E7450 / E7470 (2015–16) | i3, i5-5200U, i5-6200U (most sold are vPro) | M.2 2230, base cover | $70–$130 | Unconfirmed | — |
| Dell Latitude 3390 / 3490 / 3590 (2018) | Celeron, i3-7130U, i5-7200U, i5-8250U, i7-8550U | M.2 combo card; 10 captive screws, pry; bracket with 1 screw | $70–$140 | Confirmed | Dell owner's manual, Latitude 3490 |
| HP ProBook 640 / 650 G2–G5 (645 G4 is AMD) | i5-6200U / 7200U / 8250U (mostly vPro) | M.2; G2 and G3 have a service door | $70–$140 | Unconfirmed | — |
| Dell Inspiron 15 3000 (3567, 3576, 3580, 3583, 3593, 3501, 3511; AMD 3505, 3515) | all consumer chips; AMD versions | M.2 2230, clipped and screwed base. Avoid Celeron N4020 variants | $70–$160 | Unconfirmed | — |
| HP HP 240 / 250 G5–G8 | Celeron, Pentium, i3, i5-8250U, i5-1035G1 | M.2 combo card; feet, bottom cover, battery, 1 screw. Webcam is USB 2.0 | $70–$160 | Confirmed | HP service guide, 240 G8 |
| HP HP 245 / 255 G5–G8 (AMD) | A6 / A9, Ryzen 3000–5000 | M.2 combo card, bottom cover, 1 screw | $70–$160 | Sibling model | — |
| HP EliteBook 820 / 840 / 850 G3–G6 | i5-6200U / 7200U / 8250U (most sold are vPro) | M.2 2230, captive-screw cover | $70–$160 | Sibling model | A report on the 840 G5 |
| Lenovo ThinkPad X260 / X270 (2016–17) | i3, i5-6200U / 7200U | M.2 2230, bottom cover, 7 captive screws. Whitelist likely | $80–$140 | Unconfirmed | — |
| Dell Latitude 5480 / 5580, 5490 / 5590 (2017–18) | i5-7200U, i5-8250U (most sold are vPro) | M.2 2230, base cover | $80–$150 | Unconfirmed | — |
| HP ProBook 430 / 440 / 450 / 470 G5–G6 (2018–19) | i3, i5-8250U, i5-8265U | M.2 2230 | $80–$150 | Unconfirmed | — |
| Acer Aspire E5-5xx, E15 / E5-575 / 576 (2015–18) | i3, i5-6200U / 7200U / 8250U; AMD E5-523 / 553 | mini PCIe (early) or M.2 2230, bottom cover | $80–$150 | Unconfirmed | — |
| Lenovo ThinkPad E470 / E570, E480 / E580, E490 / E590 (Intel) | i3, i5-8250U / 8265U (E-series ships without vPro) | M.2 2230, bottom cover | $80–$160 | Sibling model | Lenovo HMM, E480 |
| Dell Vostro 3480 / 3490 / 3590, 3400 / 3500, 5401 / 5402 | i3, i5-8265U / 10210U / 1135G7 | M.2 2230 | $80–$180 | Unconfirmed | — |
| HP EliteBook 745 / 755 / 835 / 845 / 855 G3–G8 (AMD) | A10 / A12 PRO, Ryzen PRO | M.2 2230 | $80–$200 | Unconfirmed | — |
| Lenovo ThinkPad A475 / A485 (AMD, 2017–18) | AMD PRO A-series, Ryzen PRO 2500U / 2700U | M.2 2230, bottom cover | $90–$150 | Unconfirmed | — |
| Lenovo IdeaPad S145 / S340 (2019) | i3 / i5-8265U / 10210U, Ryzen 3200U / 3500U | M.2 2230, bottom cover | $90–$150 | Confirmed | iFixit S340 guide |
| Lenovo IdeaPad 1 15IJL7, used | Celeron N4500, Pentium N6000 | M.2 card, 1 screw | $90–$150 | Confirmed | Lenovo HMM |
| Lenovo ThinkPad T460 / T460s / T470 / T470s (2016–17) | i3-6100U / 7100U, i5-6200U, i5-7200U | M.2 2230 combo card, bottom cover. Lenient whitelist | $90–$160 | Unconfirmed | — |
| Lenovo ThinkPad E485 / E585, E495 / E595 (AMD, 2018–19) | Ryzen 2500U / 3500U / 3700U | M.2 2230, bottom cover | $90–$160 | Sibling model | Lenovo HMM, E485 |
| Dell Latitude 5495 / 5405 / 5505 (AMD, 2018–20) | Ryzen PRO 2000 / 3000 | M.2 2230 | $90–$170 | Unconfirmed | — |
| Dell Latitude 7480 / 7490 / 7400 (2017–19) | i5-7200U / 8250U / 8265U (rare: mostly vPro) | M.2 2230 | $90–$170 | Unconfirmed | — |
| Asus VivoBook 15 X540 / X541 / X542, X510 / F510 (2016–19) | i3 / i5-7200U / 8250U; AMD X540BA, X505ZA | M.2 2230 or mini PCIe, bottom cover. Celeron X540NA / X543MA may be soldered | $90–$170 | Sibling model | LaptopMedia, F512 (sibling) |
| Lenovo V14 / V15 G1–G2 (2019–21) | i3 / i5, Ryzen 3 / 5 | M.2 2230, bottom cover | $100–$170 | Unconfirmed | — |
| Acer Extensa 15 EX215-51 to -54 (2019–22) | i3, i5-8265U / 10210U / 1135G7 | M.2 2230 (Aspire 3 chassis) | $100–$170 | Unconfirmed | — |
| Dynabook Satellite Pro C40 / C50 (D, H, J, K; 2019–22) | Celeron, i3, i5-8250U / 10210U / 1135G7 | M.2 module; hard to reach on the C50-J | $100–$170 | Sibling model | Dynabook manual, C50-K |
| Dell Latitude 3400 / 3500, 3410 / 3510 (2019–20) | i3, i5-8265U, i5-10210U | M.2 2230, base cover | $100–$180 | Unconfirmed | — |
| Acer Aspire 3 A315 (-21 to -58, 2017–22) | Celeron, Pentium, i3, i5-8250U / 10210U / 1135G7; AMD -21, -41, -23 | M.2 2230 combo card; 11 screws, 1 card screw | $100–$180 | Confirmed | iFixit A315-58 and A315-24P guides |
| Toshiba Satellite Pro A50-C / E, R50-E, Tecra A40 / A50 (2016–20) | i3 / i5-6200U / 7200U / 8250U (Tecra often vPro) | M.2 2230, bottom cover | $100–$180 | Unconfirmed | — |
| Dell Inspiron 14 / 15 5000 (5570, 5584, 5593, 5502, 5505) | all consumer chips; AMD versions | M.2 2230, clipped base | $100–$200 | Unconfirmed | — |
| HP ProBook 445 / 455 G6–G8, 445R / 455R (AMD) | Ryzen 3000 / 4000 / 5000 | M.2 2230, bottom cover | $100–$200 | Unconfirmed | — |
| HP Pavilion 14 / 15 (2019–21), HP 15-dw / 15s / 14s | Ryzen 5000U; i3 / i5 | M.2 combo card; bottom cover, battery, 1 screw. Card whitelist likely | $100–$200 | Confirmed | HP service guide, Pavilion 14 AMD |
| Lenovo ThinkPad L480 / L580, L490 / L590, L14 / L15 Gen 1–2 | i3, i5-8250U / 10210U; Ryzen 4500U / 5650U | M.2 2230, bottom cover | $100–$200 | Sibling model | Lenovo HMM, L480 |
| Lenovo ThinkPad X280 (2018) | i5-8250U | M.2 2230, bottom cover | $110–$170 | Unconfirmed | — |
| Dell Latitude 5400 / 5500, 5410 / 5510 (2019–20) | i5-8265U, i5-10210U | M.2 2230, base cover | $110–$190 | Unconfirmed | — |
| Asus VivoBook 15 X512 / F512, X515, F515, M515 (2019–22) | i3 / i5-10210U / 1035G1 / 1135G7; AMD X512DA, M515DA / UA | M.2 2230, 1 screw; bottom cover, battery unplugged. X515MA (N4020) is the riskiest | $120–$200 | Confirmed | iFixit X515 guide |
| Lenovo IdeaPad 3-14 / 15 (ADA05, IIL05, ALC6, IAU7; 2020–22) | Ryzen 3 / 5, i3 / i5 | M.2 card, 1 screw; bottom cover clips, about 10 screws | $120–$200 | Confirmed | iFixit 15ADA05 guide |
| Fujitsu Lifebook A357 / A359 / A3510 (2017–21) | i3 / i5-7200U / 8250U / 10210U / 1035G1 | M.2 2230; maybe the whole bottom cover | $120–$200 | Sibling model | LaptopMedia, A3510 |
| Fujitsu Lifebook E548 / E558 / E5410 / E5510 (2018–21) | i3, i5-8250U / 10210U (many sold are vPro) | M.2 2230; battery, SSD, then the card, from underneath | $120–$200 | Confirmed | iFixit E558 guide |
| Fujitsu Lifebook U747 / U748 / U757 / U758 / U7410 (2017–21) | mostly vPro; some i5-7200U / 8250U | M.2 2230, bottom cover | $120–$200 | Unconfirmed | — |
| Acer Aspire 5 A515 (-51 to -56, 2017–21; AMD -41 to -45) | i3 / i5-7200U / 8250U / 10210U / 1035G1 / 1135G7 | M.2 2230 combo card; 11 screws plus clips, 1 card screw | $120–$220 | Sibling model | iFixit Nitro 5 (sibling) |
| Acer TravelMate P2 (P249 / P259, P2410 / P2510, P214 / P215; 2016–21) | i3, i5-7200U / 8250U / 10210U / 1135G7 | M.2 2230, bottom cover, 1 screw | $120–$220 | Confirmed | Acer service guide, P215-52 |
| Panasonic Toughbook CF-53 Mk2–Mk4 (2012–15) | almost all vPro; i3 versions exist | mini PCIe, 2 screws, bottom plate (some Torx T7) | $120–$250 | Confirmed | iFixit CF-53 guide |
| HP ProBook 430 / 440 / 450 G7 (2020) | i3-10110U, i5-10210U, i7-10510U, i3-1115G4, i5-1135G7 | M.2 combo card; 5 captive and 2 screws, battery, 1 card screw | $130–$200 | Confirmed | HP service guide, 440 G7 |
| Lenovo ThinkPad T480 / T480s (2018) | i5-8250U, i7-8550U | M.2 2230 combo card, 3 screws; bottom cover, 8 captive screws. No whitelist | $130–$200 | Confirmed | Lenovo HMM; iFixit T480 guide |
| Lenovo ThinkBook 14 / 15 G1–G2 (2019–21) | i5-10210U / 1135G7, Ryzen 4500U | M.2 2230, bottom cover | $140–$200 | Unconfirmed | — |
| Dell Latitude 3420 / 3520 (2021) | i3, i5-1135G7 | M.2 2230 | $150–$220 | Unconfirmed | — |
| Lenovo ThinkPad T490 / T495 (2019) | T490: i5-8265U; T495: Ryzen 3500U / 3700U | M.2 2230 (CNVi on the T490). Not the T490s, which is soldered | $150–$220 | Sibling model | — |
| Lenovo ThinkPad E14 / E15 Gen 1–3 (2020–21) | i5-10210U / 1135G7, Ryzen 4500U / 5500U | M.2 2230, bottom cover | $150–$220 | Unconfirmed | — |
| HP ProBook 430 / 440 / 450 G8 (2021) | i3-1115G4, i5-1135G7 | M.2 combo card; 5 captive screws, battery, 1 card screw | $150–$230 | Confirmed | HP service guide, 430 G8 |
| Dell Latitude 5420 / 5520 (2021) | i5-1135G7, i7-1165G7 | M.2 2230. Webcam is USB | $150–$230 | Sibling model | Ubuntu certification, 5420 |
| Asus ExpertBook P2 P2451 / P2540 (2019–21) | i5-10210U | M.2 2230, bottom cover | $150–$230 | Sibling model | LaptopMedia, P2451 |
| Lenovo ThinkPad T14 Gen 1 / 2 (2020–21), Intel and AMD | i5-10210U, i5-1135G7; Ryzen 4650U / 5650U | M.2 2230, captive screws | $160–$230 | Sibling model | LaptopMedia |

#### Over $200

New or used, usually over $200.


| Maker and family | CPUs without vPro (or AMD) | Card and how to reach it | Price | Confidence | Source |
|---|---|---|---|---|---|
| Panasonic Toughbook CF-54, CF-31 Mk4–6 | mostly vPro (i5-5300U / 6300U / 7300U) | M.2 2230 (CF-54), mini PCIe (CF-31) | $150–$300 used | Unconfirmed | — |
| Asus ExpertBook B1 B1400 / B1500 (11th gen) | i3, i5-1135G7. Not the 12th-gen B1502 / B1503 | M.2 2230 beside the SSD | $180–$260 used | Sibling model | LaptopMedia |
| MSI GF63 Thin, GF65, Modern 15 A10 / A11 (2018–21) | i5-8300H / 9300H / 10300H / 11400H; Modern 15: i5-10210U | M.2 2230; whole bottom cover, about 12 screws | $200–$300 used | Confirmed | iFixit GF63 guide |
| Lenovo IdeaPad 1 15ALC7 / 15ADA7 / 15IAU7, new | Ryzen 3 5300U / 3250U, Pentium Gold | M.2 card | $210–$280 | Confirmed | Lenovo PSREF |
| Lenovo ThinkPad T14 Gen 3 (2022) | AMD, Intel i5-1235U | M.2 removable: unconfirmed. Webcam is USB | $220–$300 used | Unconfirmed | Arch wiki |
| Dell Inspiron 15 3520, new | Celeron 7305 / i3 | M.2 card; base cover, antennas, bracket with 1 screw | $230–$300 new | Confirmed | Dell service manual |
| Acer Aspire 3 A315-24P, new (2023 on) | Ryzen 3 7320U | M.2 card; 11 screws, battery unplugged, 1 card screw | $250–$300 new | Confirmed | iFixit A315-24P guide |
| Dell Dell 15 DC15250, new | Core 3 100U | WLAN module | $289–$399 new | Confirmed | Dell 3D guide |

### 7.4 Avoid

- **Soldered Wi-Fi:** every Chromebook (which also needs reflashing); HP
  Stream 11 and 13 and the older Stream 14; Dell Inspiron 11 3000 (3162,
  3168, 3180, 3185, 3195); ThinkPad X390 and T490s; ThinkPad T14s, X13
  (Intel) and X1 Carbon Gen 7 and later (likely); Dell XPS 13 9300 and
  later; HP Spectre; Asus Zenbook and Vivobook S OLED; most Samsung;
  Microsoft Surface Laptop; Chuwi HeroBook 14, MiniBook and CoreBook Air
  Plus 16.
- **32-bit UEFI:** Bay Trail and Cherry Trail Atom (Asus T100, X205TA,
  E200HA; Acer Aspire Switch 10, One 10; HP Stream 7 and 8, Pavilion x2
  10; Dell Venue; Lenovo Miix, ThinkPad 10, IdeaPad 100S).
- **MIPI camera:** Intel 12th generation and later, premium and thin
  business: Dell XPS 13 9315 and 9320, Latitude 7320 2-in-1, 7x30 to
  7x50, 9420 to 9440, Precision 5480 and 5690; ThinkPad X1 Carbon Gen 10
  and later, X1 Yoga Gen 7 and later, X12, X9; HP EliteBook 840 G9 and
  later; Lenovo IdeaPad Duet 3 (an N100 tablet).
- **vPro:** any i5 or i7 in the right-hand column of §7.1's table.
- **Legacy BIOS and a strict card whitelist:** ThinkPad X220, T420 and
  older.
- **Apple:** its card is not an easy pull.
- **Not settled:** Asus Vivobook Go 14 and 15 (E1404, E1504), where
  sources conflict; Ninkear, Jumper, Teclast, Blackview, Alldocube, BMAX,
  Gateway and Onn, with no evidence either way.

### 7.5 Checking a laptop

On each laptop tried:

- the CPU is not vPro (§7.1);
- the stick starts with Secure Boot off;
- the screen, keyboard and touchpad work;
- the built-in camera reads a QR code;
- a USB stick visit works;
- the laptop starts with the card taken out. No source settles this for
  any model; some HP firmware may blink an error at shutdown with no
  card;
- where the card was: the slot, the panel and the screws.

A laptop that passes goes in §7.2.
