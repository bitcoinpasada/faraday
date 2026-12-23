# The Faraday vault

**Kind:** Reference

A vault is one file encrypted under one passphrase with Argon2id, a
KDBX 4 database (F190), the format of KeePass, holding the person's
keys, wallets, entries and notes as KeePass entries. pykeepass,
`keepassxc-cli` and keepass-rs open what Faraday writes; KeePass,
KeePassDX and Strongbox read the format and have not been tried on it.

A vault therefore opens without Faraday. Faraday writes only the part
of the format it uses (F178, F190 point 11), in `core/faraday-vault`,
over Faraday's Argon2id, HKDF and HMAC and vetted ciphers. KeePass's
pages (pinned in `tools/reference/kdbx4/`) are what a second
implementation is written against; this file is Faraday's use of them and the names
inside, and the vectors under `tools/vectors/vault/` settle a
disagreement.

The first format (four equal slots under Argon2id and
XChaCha20-Poly1305, `.fvlt`) and the age format before it are
read by nothing (F190 point 9). No vault exists anywhere, so nothing is
migrated.

## 1. The file

### 1.1 A file vault: KDBX 4

A file vault is a KDBX 4 database, read and written as KeePass's
specification says. Faraday writes version 4.0, every integer
little-endian:

```text
signature 1 0x9AA2D903, signature 2 0xB54BFB67, version 0x00040000
header fields:  cipher ChaCha20 (RFC 8439), compression none,
                master seed (32 bytes), encryption IV (12),
                KDF parameters: Argon2id ($UUID 9E298B19-56DB-4773-B23D-FC3EC6F0A1E6),
                  S salt (32), M memory in bytes, I passes 3, P lanes 4, V 0x13
                end of header
SHA-256 of the header, HMAC-SHA-256 of the header
HMAC block stream: blocks of 1 MiB, each HMAC-SHA-256, length, ciphertext;
                   then an empty block
plaintext:      inner header (inner random stream ChaCha20, its 64-byte key, end),
                then the XML document (§7), then line feeds to the vault's size (§2)
```

```text
composite key   = SHA-256(SHA-256(passphrase))      -- the passphrase alone
                  or with other components, §3.2
T               = Argon2id(composite key, S, M, I, P), 32 bytes
encryption key  = SHA-256(master seed || T)
HMAC base       = SHA-512(master seed || T || 0x01)
header HMAC key = SHA-512(0xFFFFFFFFFFFFFFFF || HMAC base)
block i's key   = SHA-512(i as 8 bytes || HMAC base)
```

The header is 249 bytes; with its SHA-256 and HMAC, 313. Each block adds
36 bytes (its HMAC and length), and the empty block that ends the stream
36 more. Every field marked secret in §7 is `Protected="True"`,
encrypted with the inner random stream as KeePass does: process-memory
protection in a KeePass app, not part of the file's security, which is
the passphrase, Argon2id, ChaCha20 and the HMACs.

**Recognised by its contents.** A file the person selects is a vault
when it begins with KDBX's two signatures and a major version of 4,
whatever its name or extension. A KDBX 3.1 file (major version 3) is
named "A KeePass file of an older version" and not opened; any other
file that begins with KDBX's signatures and is not a vault (KDBX 5, KDBX 4
of a length no vault has, or cut short) is named "A KeePass file". `.kdbx` is the
name Faraday writes and the one its lists group its own files by. The
wipe asks for its hold on any file named `.kdbx` or `.keyx`,
whatever it holds.

What Faraday reads beyond what it writes, from a file a KeePass app
saved, is §7.1.

### 1.2 Removed (F294).

## 2. Sizes

A file vault has no size to choose
(F206): it starts at 32 KiB of plaintext and grows by itself, each seal
padding it to the smallest multiple of 32 KiB that holds its contents, up
to 128 MiB. The plaintext is the inner header, the XML document (history and a recycle bin are in it, so they count), the
bytes of the attachments something refers to (§7.1) and the line feeds after the document. It shrinks in
the same way when what it holds does: a seal remembers nothing of the
size before.

| Vault | Plaintext | File | Holds |
|---|---|---|---|
| New, or small | 32,768 B | 33,153 B | keys, wallets, a few entries |
| Larger | a multiple of 32,768 B | the length below | whatever it holds |
| The largest | 134,217,728 B (128 MiB) | 134,222,685 B | a KDBX file with its attachments |

A file vault's length is the 313 bytes of §1.1's header, its hash and
its HMAC, the plaintext, and 36 bytes for each 1 MiB block and the empty
block after them. The plaintext is the inner header, the XML document
and the line feeds after it (history and a recycle bin are in the document,
so they count). A reader opens a file whose plaintext is up to 128 MiB of
any length, as a KeePass app's save is (§7.1), and refuses a longer one
from the file's length, before any work, and a compressed one that states
more than 128 MiB once it is decrypted. The next seal pads whatever it
opened to the smallest step that holds it. A file made when a vault had
one of four sizes (64 KiB to 4 MiB) is already on a step, and takes the
same rule at its next seal, so one that holds little gets smaller.

**Memory comes before size** (F206 point 4). A file within the ceiling
may not fit the computer, and an allocation that fails ends the app and
every open vault's unsealed changes. So what the system has free (§3.1) is
checked, against one function, before the work and with no memory taken:

- **Before a file comes in from a stick:** twice the file, the app's copy
  and the one that carries it across a lock. The length is in the listing.
  A vault over 64 MiB is listed unticked; one that does not fit cannot be
  ticked and says "Too large for this computer's memory".
- **Before an unlock:** Argon2id's memory, twice the file and 100 MiB
  (`APP_MIB`). Unlock says "Needs 1.6 GiB. This computer has 1 GiB free."
  before the passphrase is typed.
- **Once it is decrypted:** the XML document's length and the attachments'
  are known before the document is parsed, and 16 times the document,
  twice the attachments and 100 MiB are checked then. Measured, an open
  peaks at 15.7 times the document of real entries and at twice one
  attachment. A file that does not fit stays locked, with the same message.
- **Before a seal:** the larger of Argon2id's memory (freed before the seal
  builds) and 16 times the document plus 3 times the attachments, and
  100 MiB, what is free being read with the vault still open. Measured, a
  seal peaks at 28.7 times the document of real entries and 3.2 times one
  attachment, and the opened vault already holds 13.7 and 1.0 times of
  those, which the free figure leaves out. The document is counted as it
  opened with what was added since it bounded; the exact count copies the
  document as it is grown, so it is made only where what is free also holds
  that copy (every count that copies, a check of room past the ceiling
  included). Where it is not, memory is short: nothing is sealed, trimmed or
  lost, the vault stays open with its changes (an idle lock too) and says
  what memory it needs. Past the ceiling is decided only on an exact count;
  the bound only says "certainly fits" when it is under the ceiling. The reader of a file is held to what the parse check counted as
  well as to what is free. What is free is read at each check (before a
  file is read, an unlock, the parse check and each seal, each vault of a
  lock included), not taken from an earlier reading. A count of room for a
  change, and a lock's first look at which vaults are past the ceiling, go by
  the reading made as the vault opened or last changed: where less is free
  since, the count is still made. A count in the very step that opens a vault
  comes before that vault's first reading, and goes by the one before it, if any. One refused for memory has it read again, so
  the next try goes by what is free by then. A seal that does not
  fit stops a lock as §5 says.
- **A compressed file** states its plaintext only inside the encryption:
  once decrypted, that stated length, at most 128 MiB, takes the file's place
  in the same function before its one buffer is allocated. It cannot
  inflate past that buffer.

A machine that does not say what it has free opens a file of at most
4 MiB, and only at 64 MiB of Argon2id (§3.1). A 32-bit build counts at most
2 GiB free, whatever the machine has.

The padding is line feeds after the document's closing tag, which XML
allows ("Misc" after the root element) and every KeePass app reads:
KeePassXC 2.7.12 and pykeepass 4.2.0 open a padded file, and KeePassXC
keeps Faraday's custom data when it saves one. A KeePass app's save
drops the padding (KeePassXC writes a random-length value of its own,
`KPXC_RANDOM_SLUG`, in its place), so the length of a file saved there
says more until Faraday seals it again.

### 2.1 Removed (F294).

## 3. Keys

The passphrase is put in Unicode NFC (Unicode Standard Annex #15), and
the KDBX composite key is made from the NFC form's UTF-8 bytes (§1.1).
Two passphrases with one NFC form are one passphrase (F190
point 9). Nothing else is done to it: no character is mapped or refused,
and compatibility characters ("ﬁ", "Ａ"), case and spaces are kept as
typed. KeePass apps do not put a passphrase in NFC: a vault
whose passphrase has a character with two forms opens there only when
typed in NFC, which the vectors show (§10).

It is NFC and not NFKC, so compatibility characters stay distinct from
their plain forms; RFC 8265's OpaqueString for passwords uses NFC for
that reason, though NIST SP 800-63B names NFKC or NFKD for verifiers.
Nothing in the file records the normalisation, and an ASCII passphrase is
its own NFC form. Faraday does not do what OpaqueString adds: spaces other
than U+0020 are not mapped and control characters, default-ignorable
characters (the variation selector most emoji carry, the zero-width
space) and code points unassigned in the normaliser's Unicode version are
not refused. A passphrase holding a code point unassigned in that version
could therefore have another NFC form after the normaliser moves to a
later version, and its vault would not open until the earlier version is
used. An open file vault keeps the NFC bytes, in memory wiped as it drops, for
every seal, and wipes them when the vault closes; the normaliser's own
small buffer of combining marks is not wiped.

Argon2id is version 1.3 (0x13) with 3 passes and 4 lanes
(F190 point 6), no secret key and no associated data. Faraday
writes five memory steps:

| Memory | KDBX `M` (bytes) | Bits added |
|---|---|---|
| 64 MiB, the default | 67,108,864 | ≈17.6 |
| 128 MiB | 134,217,728 | ≈18.6 |
| 256 MiB | 268,435,456 | ≈19.6 |
| 512 MiB | 536,870,912 | ≈20.6 |
| 1 GiB | 1,073,741,824 | ≈21.6 |

**Cost limits.** A reader checks the stated cost before it allocates
anything, and refuses outside: memory 8 MiB to 1 GiB, passes 1 to 100,
lanes 1 to 64, Argon2 version 0x13, and for KDBX no secret key (`K`) or
associated data (`A`) in the KDF parameters. Faraday writes 3 passes;
the wider reader limits exist so that a database KeePassXC made, whose
passes it times to a second on the computer that made it, and its lanes
to that computer's threads, still opens. A KDBX file under Argon2d opens
as well (§7.1). The cost is in the clear header, so the
memory a vault needs, and its passes, are shown before its passphrase
is asked for, with the unlock time here worked out from them where
passes above 3 make it longer than the step's. Argon2id runs on the
worker (F184), so the screen is drawn while it works.

### 3.1 Choosing a cost

A vault opens only on a machine that can allocate its memory, so the
step is chosen for the weakest machine the vault will ever be opened on,
not for the machine it is made on. It can be changed on an open vault
(§8), and the next seal is written at the new step.

**Memory is a hard limit, time is not.** A machine without the memory
cannot open the vault at any speed. A slow machine opens it slowly.

What a machine has free is Linux's `MemAvailable`, Windows' available
physical memory.

**A machine that does not say what it has free** (where that cannot be
read) unlocks and makes only vaults of 64 MiB, which opens anywhere:
Unlock says so for a vault of more and does not start, and Create
suggests 64 MiB and refuses a larger step, naming it. Going ahead on a
guess could take more memory than the machine has. The form starts on 64 MiB on every machine (F309).

**The passphrase matters more than the cost.** Doubling the memory
doubles the work of every guess, which is worth one bit of passphrase
strength. The five steps span a factor of 16, four bits. One more word
from the EFF long list is 12.9 bits. A six-word dice passphrase (77.5
bits) is out of reach at any step here; a short or reused passphrase is
not protected by any step here. The Create form says this beside the
step.

**The bits shown.** The Create form states what each step costs as
"each guess costs about as much as 2^N plain hashes", N being log2(memory in KiB × passes), the number of Argon2id's 1 KiB block
steps in one guess: ≈17.6 at 64 MiB to ≈21.6 at 1 GiB. That is an estimate:
it counts work only, not how much harder memory is than time for an
attacker's hardware. A passphrase the dice made has its own bits exactly
(words × log2 of the list's length, shown rounded to a tenth). The form
shows the two added as the passphrase's strength while the field still
holds the dice's words. Every figure that includes the step's bits is
written with ≈, never =, and the dice's own bits without it. A typed
passphrase's own bits are not measured, and the form says so.

**Presets and sizes (F309).** The presets are Light (64 MiB), Pi Zero
(128 MiB), Standard (256 MiB), Medium (512 MiB) and Strong (1 GiB), each
at 3 passes. The form starts on Light on every computer, which opens on
every machine Faraday runs on (RFC 9106's choice where 2 GiB cannot be
spared, and KeePassXC's default). The size rows are PCs and every
Raspberry Pi (Light, ticking Other PCs and the Zero 2 W, the default),
PCs and a Pi Zero 2 W (Pi Zero), PCs and a Raspberry Pi 3 (Standard,
ticking Other PCs and the Pi 3) and PCs only (Medium). A size this
computer cannot take can be chosen; Create refuses it with "Choose a
cost this computer can allocate", and writes nothing.

**Memory on the Create form.** The form's **Memory** card lists the five
steps with 64 MiB chosen, each with the machines it opens on (below)
and its unlock time here, or what this computer has free where that
falls short. **Where will you open it?** ticks the machines; no step is
tagged as suggested, each row says whether it fits the weakest chosen. **This computer** is
ticked by default and can be unticked; it gives a vault the largest step
that fits in what it has free beside twice the vault file and 100 MiB
(below). Another machine gives half its memory (a 512 MB Pi Zero 2 W gives 256 MiB):

| Memory | Memory free to open | Opens on |
|---|---|---|
| 64 MiB | 165 MiB (172 MiB) | anything, a 512 MB Pi Zero 2 W included |
| 128 MiB | 229 MiB (236 MiB) | a Pi Zero 2 W and anything larger |
| 256 MiB | 357 MiB (364 MiB) | a 1 GB Raspberry Pi 3 and anything larger; a 512 MB Pi Zero 2 W, slowly |
| 512 MiB | 613 MiB (620 MiB) | a 1 GB Pi 3 with little else running; any PC |
| 1 GiB | 1,125 MiB (1,132 MiB), about 1.1 GiB | a Pi 4 or 5 with 2 GB or more; a PC with 2 GB or more |

The figures are for a new vault's 32 KiB file, and in parentheses for one
of 4 MiB; each further MiB of the file adds two (§2). A vault meant for a Pi Zero 2 W takes 64, 128 or
256 MiB (256 MiB slowly).

Create offers only a cost it writes as stated: the five steps, at most
1 GiB, always at 3 passes (Strong is 1024 MiB and 3); the file's header
is the cost the form showed. A memory that is not one of the steps is refused,
never written as another.

**Where the numbers come from.** RFC 9106 recommends Argon2id with 3
passes, 4 lanes and 64 MiB where 2 GiB cannot be spared, and 1 pass, 4
lanes and 2 GiB where it can;
KeePassXC makes Argon2 databases at 64 MiB. 64 MiB is the step a Pi Zero
2 W opens with room to spare and RFC 9106's second choice as it stands;
the steps above it keep its passes and lanes and raise its memory. 2
GiB is past what a Pi 3 or a 2 GB Pi 4 can give. Lanes do not change
the work of a guess: four lanes of a quarter of the memory each are the
same blocks. Faraday computes them one after another, so a multi-core
machine opens a vault no faster under Faraday; a KeePass app
that runs them on four threads opens it faster.

"Memory free to open" is Argon2id's memory, plus twice the vault file
(the file and a sealed copy beside it while it is written), plus 100 MiB
(`APP_MIB`) for the contents and the app. One function in
`faraday-core` gives it from the memory and the size, as
`vault_need_mib` does today; Unlock's check, and Create's choice for **This
computer** all use it. On Faraday the whole system is a few tens of megabytes in RAM; on
another operating system, or in a KeePass app on a desktop, the margin is
whatever that system leaves free.

Two cautions are not settled by the table and are measured before
release: the Pi 3 image is 32-bit, where one allocation of 512 MiB or 1
GiB may fail even with the memory free; and the time column below is
an estimate until measured.

**Time.** Faraday states the unlock time of each step on this computer.
Times on other machines come from the reference table, filled on
reference hardware and published with each release:

| Machine | 64 MiB | 128 MiB | 256 MiB | 512 MiB | 1 GiB |
|---|---|---|---|---|---|
| Raspberry Pi Zero 2 W | ~3.2 s | ~6.4 s | ~13 s | — | — |
| Raspberry Pi 3B+ | ~2.2 s | ~4.4 s | ~8.8 s | ~18 s | — |
| Raspberry Pi 4 (4 GB) | ~0.8 s | ~1.6 s | ~3.2 s | ~6.4 s | ~13 s |
| Raspberry Pi 5 (8 GB) | ~0.3 s | ~0.6 s | ~1.2 s | ~2.4 s | ~4.8 s |
| Recent x86-64 laptop | ~0.2 s | ~0.4 s | ~0.8 s | ~1.6 s | ~3.2 s |

The Pi 3B+ was timed once at 2.1 s for 64 MiB and 17.2 s for 512 MiB (one unlock each, on the worker at 1400 MHz, 3 passes); the table keeps 2.2 s, the figure the app uses. Every figure is an estimate from the timings so far, corrected when a board is timed. The app shows these estimates the same way, "~13 s", scaled by memory and passes from the 64 MiB figure (one table by machine in `faraday-core`, `MACHINE_SECONDS`), and this computer's own measured speed replaces the recent laptop's once it is known.

The Raspberry Pi rows come from the dev card's timings: a Pi booted from
a `dev=1` image writes each vault made and unlocked into
`faraday-timings.txt` as a `work` row naming its memory and how long it
took (`docs/DEVELOPING.md` §6.2), and a step the board could not
allocate as "failed: no memory". Faraday runs the lanes on one core
(above); the Pi's cores are much slower than a laptop's.

**What the form enforces.**

- Memory above what this machine can allocate is refused: making a vault
  runs its Argon2id, so a vault this machine could not open is never
  written.
- Memory above what the weakest machine chosen gives a vault (above) is
  a warning naming that machine.
- An unlock time above 10 seconds on the slowest chosen machine, by the
  reference table, is a warning naming that machine; the summary gives each
  ticked machine's estimated time, "~13 s on Pi Zero 2 W, ~8.8 s on Pi 3" at 256 MiB.
- The summary panel shows the unlock memory, the unlock time here and
  the unlock cost only once Customize is open; the default's figures
  are on its Size row. On the wide layout the summary stands in the Your choices
  pane under its rows, which scrolls within itself when it is taller than
  the window, and Create vault ends the last card. On a one-column layout
  there is no pane: the summary and Create vault are in the last card,
  and Your choices is the sheet from the top app bar
  (`docs/FLOW-CONTAINER.md` §4).

**When a vault does not fit.** Opening a vault whose memory this machine
cannot allocate (its memory free to open, above) says so before the
passphrase is typed: "Needs 1.1 GiB. This computer has 900 MiB free."
It does not start Argon2id. The free memory in that line is read twice a second
on the Unlock screen, and the line is drawn again when it changes. What an
open vault's seal read as short of memory is dropped whenever the figure
changes, up or down, and read again at the next seal.

### 3.2 A key file

A file vault may need a key file as well as its passphrase (F208). KDBX 4 records
nothing that says so, and Faraday writes nothing that does. The passphrase
is always one of the components: a file with none is refused (§7.1).

```text
composite key = SHA-256( SHA-256(passphrase)
                         || key file's key )        -- 32 bytes, when there is one
```

The key file's key is inside the composite key, so it is stretched by
Argon2id with the passphrase. It does not change between seals.

**A key file** is read in this order, as KeePass does:

1. **XML:** a file that is a well formed `KeyFile` document, read with
   the vault's XML reader's rules for names, attributes and references and
   its nesting limit, whose root is `KeyFile`. `Meta/Version` of exactly
   `1.0` or `1.00` gives `Key/Data` as Base64; exactly `2.0` gives it as
   hexadecimal, white space ignored, with the `Hash` attribute required and
   equal to the first four bytes of the key's SHA-256. A `KeyFile` document
   with another version (` 2.0 ` and `2.00` included, which KeePassXC
   opens with neither key), no key, a key that is not 32 bytes, a value that
   does not decode or a hash that fails is refused, naming the file: "This
   key file is damaged." So is one the readers read differently: an element
   inside the `KeyFile` other than `Meta`, `Version`, `Key` and `Data` in
   their one place each (`Meta` and `Key` in the root, `Key` after `Meta`,
   `Version` in `Meta`, `Data` in `Key`), a `KeyFile` root with a namespace
   prefix, a DOCTYPE,
   anything after the root's end tag but white space and a well formed
   comment or processing instruction (a comment with `--` in it, a
   declaration, an element, text, a reference, an end tag, markup not
   closed, a last character cut short and a character XML does not allow
   are refused there; other invalid UTF-8 is hashed), a declared version of `1.` and digits other
   than `1.0`, a declared encoding other than UTF-8 with a byte at or above
   0x80 in a `KeyFile` document (the encodings below are taken for ASCII
   content only; a file with another root is hashed, and so is one found
   not to be a key file before its root; once the `KeyFile` root is read the file is
   refused rather than hashed), a processing
   instruction target with such a byte in a document with that encoding
   (unless its ASCII characters already make both readers refuse it, which
   hashes the file before a `KeyFile` root), a
   processing instruction standing alone whose target one reader takes and
   the other refuses (a target that is not an XML name, has no ASCII
   punctuation but `_`, `-` and `.` and does not start with a digit, `-` or
   `.`: a control character or DEL, U+00B7, U+00D7, U+00F7, `a` then U+00F7,
   U+0300, U+2000; refused in every position), an element inside the `Version` or `Data`, nesting deeper
   than the vault's reader allows, and a file in UTF-16.
2. **32 bytes:** a file of exactly 32 bytes is the key.
3. **Hexadecimal:** a file of exactly 64 characters, each `0-9`, `a-f` or
   `A-F`, is the key they spell.
4. **Any other file:** its SHA-256 is the key. A document that is not well
   formed (an unquoted or repeated attribute on any element, a malformed
   XML declaration, `--` inside a comment or a comment ending in `-`, a
   declaration anywhere but first, a processing instruction whose target is
   not an XML name (refused after the root) or is `xml` in any case, a
   byte that is not valid UTF-8 wherever it is, a second byte order mark,
   or a character XML does not allow (a control character but tab, line
   feed and carriage return, U+FFFE, U+FFFF) before or inside the root, a
   reference that is not one of XML's five or a character) or has another
   root is such a file. So is one whose declaration gives a version that is
   neither `1.0` nor `1.` and digits (those are refused, above), a
   standalone other than `yes` or `no`, or an encoding other than UTF-8,
   `utf8`, US-ASCII, ASCII, ISO-8859-1, ISO-8859-15, Latin1, windows-1252 or
   Shift_JIS (the encodings both readers were seen to take, for ASCII
   content only; UTF-16, UTF-32 and a name neither knows are hashed by
   both). The rules were checked against
   `keepassxc-cli` 2.7.10 and pykeepass 4.1.1 by opening a vault keyed with
   a key file holding each defect.

An empty file and a file beginning with KDBX's signatures are refused as
key files. The file is read within the memory check of a file's read, and
its bytes are wiped once the key is made.

A KeePassXC file whose key includes a YubiKey's challenge-response is not
opened: Faraday takes no YubiKey secret, and the file reads as wrong
credentials with the passphrase alone. It is opened in KeePassXC.

## 4. Opening

**A file vault.**

1. Read the header as KDBX 4 says: the signatures, the version, the
   header fields. Check what §7.1 allows: the cipher, the compression,
   the KDF and its cost (§3). The file's length gives a plaintext of at
   most 128 MiB (§2). Any fault refuses the file, naming it, before any
   memory is taken.
2. Show the memory the vault needs, and stop if this machine has not
   got it (§3.1).
3. Take the passphrase, and a key file if the person chose **Add a key
   file** (§3.2). It is optional, since the file does not say what it
   needs. A key file is chosen from Files (it came in through the Inbox)
   and its copy there is wiped once the vault opens. A faulty key file
   stops here, before any memory is taken for Argon2id.
4. Put the passphrase in NFC, make the composite key (§3.2) and run
   Argon2id on the worker.
5. Check the header's HMAC. A HMAC that fails means the credentials are
   wrong (the header's SHA-256, checked first, tells a damaged header
   from wrong credentials), and the message says what was tried:
   "Wrong passphrase, or this file also needs a key file." with none;
   "Wrong passphrase or key file." with one. It cannot say which was
   wrong. The HMAC
   keys come from the stretched key, so whichever credentials open a
   file, one content verifies.
6. Check every block's HMAC, then decrypt the stream into memory held by
   `faraday-keys`, wiped as it drops; inflate it if it is compressed,
   stopping at 128 MiB. Any failure refuses the file, and nothing of the
   contents is read.
7. Read the inner header and the XML (§7, §7.1). Any fault refuses the
   file, naming it.
8. Compare the seal count with what the session has seen (§11).
9. Land: an unlock started from the Vaults list lands on that vault's
   Vault contents, with the Load sheet over it where F62 shows one, and
   what the sheet loads leaves the person there (F280). An unlock a flow
   asked for returns to the flow, and its Cancel returns too; the boot
   sheet's landing is F60's.

Neither the key file nor its name is remembered once the
vault is locked (§11). Built: an open vault keeps them in `faraday-keys`
(`OpenVaults::unlock_with`, `StretchJob::keyed`), and every seal writes the
file under them, unless `set_key_file` changed it for that seal; a failed
seal keeps what the file had.

**What a crafted file may ask the reader to hold.** Two format limits keep
a small file from asking for more memory than F206 point 4's check
covers; neither refuses a real vault, and both are named here as format
limits (§7, `keys.vault-contents-never-refuse`):

- `MAX_BINARIES`, 1,048,576 attachments: each takes 32 bytes once read
  and a field is only 6 bytes of a file, so the count is limited apart
  from the length.
- `MODEL_PER_BYTE`, 40 bytes of the document's structures (its groups,
  entries and fields, each element a box and a list of parts) for each
  byte of the XML, with 1 MiB besides: the reader keeps a running charge
  that stands for what it holds (a test counts the allocations and holds
  the charge to them) and refuses with a too-large document once it
  passes. A bare `<Entry/>` holds 92 bytes a byte and is charged 120, a
  bare `<Group/>` holds 66 and is charged 88; a real entry of a KeePass
  app is charged about 8 a byte, a flat list of KeePassXC's empty groups
  about 5. The items read, their index and the records the app builds
  count against the same budget after.

Several vaults may be open at once.

A backup plan puts one seed in each vault by default, each vault on its
own stick at its own place (2026-10-10, the NEW-WALLET history on `main` §5,
`docs/WALLETS.md` §5): a vault per seed, so no place and no passphrase
reaches more than one key unless the person ticks more seeds into one.

## 5. Sealing

Sealing writes the open vault back to memory as a file, and every seal
is a new file (F190 point 8), as KeePass expects: it draws a
new master seed and IV at every save.

- **New random bytes.** For a file vault, the master seed (32 bytes),
  the encryption IV (12), the Argon2 salt (32) and the inner stream key
  (64) are one `fresh_bytes("vault seal", 140)`, five answers of the
  system's randomness (F154); new entries' and groups' UUIDs (16 each) are
  one more answer of the seal, expanded by SHA-256 over a domain string, the
  answer and a counter; so whatever the person
  added through Add randomness is mixed in (`docs/OWN-RANDOMNESS.md`
  §2.3). A seal waits for the answers it needs and never stretches
  fewer. Nothing is sealed before they arrive: a lock with a changed
  vault open then seals nothing and says so, and the vault stays open
  with its changes.
- **Argon2id runs again**, at the vault's step, on the worker (F184): a
  new salt is a new key. The passphrase is kept while the vault is
  open, in `faraday-keys`, wiped as it drops: it is what a seal needs
  that the contents do not hold. So is a key file's key (§3.2), never
  shown back, so a seal asks for nothing and the file it writes needs what
  the copy opened needed. A lock that seals a vault waits for its
  Argon2id.
- **The file is read back before it is given.** The document the seal
  wrote is read again and written once more, and the bytes must be the
  same, so a document that does not parse, or that the reader takes
  otherwise than it was written (a protected value out of step with the
  inner stream), is caught; a value the writer got wrong in a way that
  still reads back the same is not. Then the file made is opened again with the keys it
  was made under, which checks its header, every block's HMAC, the
  decryption and the inner header, and the plaintext must be the one
  written. A file that fails is not given: nothing goes to the Outbox,
  a toast says the file did not read back (or, where the computer could
  not hold the file to read it, that it lacks the memory), and the vault
  stays open with its changes (an idle lock loses them, as for any seal
  that cannot be written). Before the file is built Argon2id runs a second
  time and the two keys must be the same: a seal costs two Argon2id runs, and
  a key that differs is refused as a file that did not read back. It does not compare the file with what
  another KeePass app reads.
- **A seal goes beside a file, never over one that is not its own.** The
  file a seal makes takes the vault's file name. A file of that name
  waiting in the Outbox is replaced only when it is the copy the vault
  was opened from, told by its SHA-256, and only once the seal's file has
  read back whole, in the same change that puts the new file; any other
  file of that name, such as a KeePass export or another copy of this
  vault, stays, and the seal is put beside it as `name-2.kdbx` (the first
  name free, or the copy opened from that holds it). A name beside also
  stays clear of the files in Files (the Inbox): a vault opened from a
  stick's copy is sealed beside it, and the write-back (§6) replaces it
  on the stick.
- **The seal count is one higher** (§7, `faraday.seals`), with the time
  by this computer's clock when it is known, written by the vault crate
  alone. The app keeps the highest count it has seen of each vault
  (§11); a vault sealed in the session is seen at the count its seal
  wrote, one higher than the copy opened, so the copy opened is older
  than it once the vault is sealed; a backup plan can carry the counts
  of other vaults across a power-off (§7, `plan`).
- **The contents are padded to the smallest step that holds them** (§2).
  A vault's changes stop a lock in two cases only: the contents are past
  the 128 MiB a vault holds, or this computer has not the memory to seal it
  (§2). A file travels between the stick and the app in pieces of 16 MiB,
  off the screen's thread. Entries read from the camera or from files, a form's edit and a
  copy from another vault are refused the same way past the ceiling, and
  none is added. The time an edit takes does not depend on the file's size:
  the document's bytes are measured once when it opens, and each change adds
  an upper bound of its own; only where that bound is not under the ceiling
  is the document written to count exactly (F206 point 8). The nonce records
  and the transactions' signed amounts (§7) lose their oldest only at the
  ceiling by an exact count, never for want of memory, nonce records first.
  In either case the lock does not
  go ahead, nothing is wiped, the vault stays open with its
  changes and the Lock sheet names the vault and says what stops it: by how
  many bytes it is over what a vault holds, or the memory the seal needs and
  what this computer has free. Past the ceiling the sheet offers Lock without
  sealing, which loses those changes. Where every vault named is short of
  memory (not one named only for an item moved to a short one) it offers
  Lock, which tries again, and Lock without saving, which closes the vaults it names and
  loses their changes: the person chooses (owner, 2026-11-09), memory never
  discards on its own and an idle lock never takes the choice. The sheet
  names every vault that press would lose, each with its line (past the
  ceiling, short of memory, cannot be written, or holding an item moved to a named vault), and
  the press lets go those and no others: a vault found short at the press
  that the sheet did not name stays open and the sheet shows again naming it,
  a seal that fails part way for memory included. A vault named short of
  memory stays named, whatever free memory reads after, until its records
  change, a Lock seals it, or it is let go or closed.
  A seal that runs out of memory half way is the same: it loses nothing by
  itself. The check is made again as each
  vault is sealed, since the `seals` lines a plan takes from the vaults
  sealed before it can grow it, and a seed or answers that run out do
  the same: the lock stops there, the vaults sealed before it are closed
  with their files in the Outbox, and that vault and the ones after it
  stay open with their changes. A flow's state and Make a new wallet end
  only once every seal is done, so a lock that stops leaves them as
  they were. "Lock without sealing" is
  the person's own choice to lose those changes. That rule is for a lock
  the person asks for: an idle lock has no one to ask, so past the ceiling
  or with a vault that cannot be written it goes ahead and wipes, those
  changes are lost, but short of memory it keeps the vault open and says
  what it needs. The Locked sheet that follows a lock which went ahead says
  changes were not saved, too big or not writable. Locking one vault alone
  (a backup's "Lock it and make a new vault") refuses the same way with
  a toast.

Sealing happens on every lock (`docs/SECURITY-MODEL.md` "Stateless"), and for one
vault alone when a backup's vault item locks it to make the next vault
("Lock it and make a new vault"); that vault closes and the rest stay
open. The sealed file goes For the stick
(Files' half that a stick visit writes). With more than one vault file
For the stick, a visit ticks one, the first the last write did not
write, so each vault goes to its own stick.

## 6. Writing back

A vault is named when it is made (owner, 2026-10-07): its file is that
name, letters, digits, hyphens and underscores, spaces made hyphens,
with `.kdbx`; left empty it is `vault.kdbx`. A name taken already becomes
`name-2.kdbx`, as backup files are named. A name can say what a vault
holds to anyone who sees the stick; leaving it empty keeps the old rule.

The name is not the vault's identity, and neither are its bytes' header:
every seal has a new salt, so a copy cannot be told from another vault
without opening it (F190 point 8). The session keeps, for each vault it
opened or sealed since power-on, the SHA-256 of every copy of it it
read or wrote: the copy opened, and each seal, with the SHA-256 of the
file each seal was made from. A file on a stick is a copy a sealed vault
goes over only when its SHA-256 is the vault's own or one it was sealed
from, by one lock or a chain of them; a copy of the same vault from
another line, a newer one included, is asked about like any other file
of that name. Writing back replaces that copy; no older copy is kept, except where a pull cut a write-back short (step 4). On a stick visit:

1. Find the file on the visited stick whose SHA-256 is one of the sealed
   vault's copies. None: write it as a new file. More than one: refuse
   and name both, except copies of which one is exactly the sealed
   bytes, and copies that are all exactly the sealed bytes (step 4). None, and a file has the name asked for, ignoring case:
   nothing is written until the person answers (F203): **Overwrite**, by a
   hold, naming the SHA-256 of the file shown, which the disk process
   refuses if the file has changed since; or **Save beside**, as
   `name-2.kdbx`. A file that cannot be read for its SHA-256 has no
   overwrite. The visit's Already on the stick sheet decides nothing for a
   vault. The visit holds no passphrase and opens nothing: a
   process that has unlocked a vault is never handed a stick
   (`docs/SECURITY-MODEL.md` "Stateless"). Counts are compared at unlock instead
   (§11).
2. Write the sealed vault as a new file beside it, read it back and
   compare byte for byte.
3. Delete the original and rename the new file to the name it is
   written under: the original's, unless the person renamed the file
   For the stick since a visit last wrote it (`docs/FLOWS.md` decision
   61), when it takes the new name, or `name-2.kdbx` where another file on
   the stick has that.
4. FAT has no atomic replace. If a visit finds a new file that reads back
   whole and no original, it completes step 3, under the original's name
   even where the app would not write that name (a device name such as
   `con.kdbx`), for a name the volume can hold. If it finds both, and the
   original reads as a whole vault with its chain of clusters ending
   where its size says, it keeps both where their bytes differ: the new file
   is renamed to the first free `name-2.kdbx` (`NAME.kdbx` first, where the
   name does not end `.kdbx`), as either may be the newer (the seal count at
   unlock says which). A new file with the original's bytes, or another file of exactly the
   new file's bytes after a torn rename, and a new file that is not whole, lose only
   their name. A new file that has no free name stays hidden, and the next
   write-back of that vault is refused, naming it, rather than go over
   it. Writing back again, with the original and a file of exactly the
   sealed bytes on the stick whose name is the original's with `-2`, `-3`
   and so on before the extension (for an original not named `.kdbx`, its
   name with `.kdbx` after it, and that name's `-2`, `-3` and so on),
   puts the seal over the original and removes that file. Any number of
   files of exactly the sealed bytes are one copy, reduced to one. A write
   under the same name keeps the one every other is a free form of; a
   renamed write keeps the one under the asked name, else its `-2`, `-3`
   form, else the one every other is a free form of, which then takes a
   free form of the asked name. The one kept must have its chain ending
   where its size says; otherwise the write is refused and nothing is
   removed. A part file left where the original is gone, beside a file of exactly its
   bytes under a name that is not a free form of the original's, loses
   only its name. With a file of exactly the sealed bytes under any
   other name, the write is done: nothing is written or removed, and the
   file only takes a new name the person asked for.
   If the original does not, the new file is the vault: the original's
   entries are erased, its clusters freed only where its chain reads whole,
   ends where its size says and no other file's chain, in the root or in any
   folder, and not the FAT32 root's own, touches it (each cluster is read
   once; a folder's chain longer than a root may be, a chain that cannot be
   followed, or more than 16 MiB of folders read leaves the clusters), and
   the new file takes the original's name. A delete frees a file's clusters
   only where its chain ends where its size says and no other file, in the
   root or in any folder, nor the FAT32 root, uses one of them (a chain is
   followed one cluster past what its size needs, no further), and otherwise
   removes only the name. Wiping a name whose chain is
   longer than its size needs, runs through another file's cluster (or the
   root's), shares one with another name, or goes where the walk of the
   folders passes its limit removes only the name and leaves the bytes: the
   stick's log says the name was removed and its bytes left, never that zeros
   were written. A rename writes the new name to the stick before it erases
   the old.

Once written and matched, the vault leaves For the stick and stays in
Files as the stick now holds it, and the visit's receipt keeps the
SHA-256 of the bytes written (owner, 2026-10-10;
the SIMPLIFY history on `main` §4.3) and the stick's label and FAT volume
serial. The backup flow (`docs/BACKUP-FLOW.md`, F31) does not tell
sticks apart by the serial, which sticks written from one image can
share; it refuses a second copy on the stick holding the first, by the
file's SHA-256. The receipt is kept across a lock
(`stick_visit.receipt`) and is gone at power-off. From it each vault file's currency
is computed, never stored: **Never written** (sealed For the stick, on
no receipt), **On {label} · current** (the receipt wrote the bytes it
has now), **Changed since written** (open with unsaved changes, or
sealed bytes that differ from the receipt's). A vault copied in,
unchanged and on no receipt, reads **On {label} · current** for the
stick it was read from, which the app remembers with the SHA-256 of the
bytes read (kept across a lock under the key `vault-from`, gone at
power-off), or **Unchanged** when that stick is not known.

The Lock, stick-attached, write-out and backup sheets' Kept section does
not show a vault's currency alone, which is the past: it says what the
press will do. An open vault with changes (or a new key) reads "{name} ·
Sealed with all its items before the lock", its file being the one the
"N files for the stick" line counts; one without reads "Already sealed,
no changes since, nothing more to seal" (Never written) or "Already
written, nothing to seal"; a read-only one "Read only, closed as it is,
nothing to seal"; one that cannot be sealed (no randomness yet, past the
ceiling) is under Wiped from memory as "Changes not sealed". Power-off
seals nothing: its vaults keep the currency line.

## 7. Contents

A file vault's contents are a KDBX 4 XML document (F190 point 3): one
root group named as the vault, the person's entries in it and in any
groups under it, and Faraday's items as entries in one group per kind.
Each item is in its published text form. Which names mean what is
Faraday's own rule, written here, and fails closed for Faraday's items:
an unknown kind, a field its kind does not name, a missing required
field or a malformed value makes that item Unreadable (F194): the file
still opens, and the item is named, never loaded or used and written
back unchanged.

**Custom data.** KDBX 4 gives the database and each entry a list of
custom data, key and value pairs, inside the encryption. Any KDBX
reader with the passphrase reads it; KeePassXC keeps it when it saves
and does not show it in its views. Faraday's keys begin `faraday.`;
other keys (KeePassXC's `KPXC_RANDOM_SLUG` and `_LAST_MODIFIED`, a
plugin's) are not read and are kept as written (§7.1).

The vault's own values are the database's:

| Where | What |
|---|---|
| `Meta/DatabaseName` | the vault's label (≤ 64 bytes), shown on Vaults while open. Starts as the vault's name, or "Vault" when none is typed. |
| `faraday.format` | `1`. Written by Faraday; missing or not 1, see **A file that is not Faraday's** below. |
| the root group's `UUID` | the vault identifier (owner, 2026-11-02): KDBX's own 16 bytes, drawn once when the vault is made (`fresh_bytes("vault id", 16)`) and kept for its life; KeePass apps keep a group's UUID when they save. Written as 32 lower-case hex digits wherever Faraday names it. By it a backup plan names another vault (`plan`, below); it is not a secret, and only whoever opens the vault reads it. |
| `faraday.seals` | how many times the vault has been sealed, a decimal integer, 1 or more. Written by `faraday-vault` alone: each seal writes one more than the vault was opened with (or than the last seal of the same opening). |
| `faraday.sealed` | the time of the last seal, an RFC 3339 date-time in UTC (`2026-10-28T14:02:00Z`) by the clock of the computer that sealed it; absent when that clock was not set. |
| `faraday.signed.{tx}` | one per transaction: `{tx}` the SHA-256 of an unsigned transaction in lower-case hex, the value the amount each input stated, in satoshis, comma-separated, in order. Written by `docs/WALLETS.md` §3.3 when that setting is on; the oldest are dropped first when the vault is full. |
| `faraday.nonces.{tx}` | One per transaction, `{tx}` as `faraday.signed.{tx}` names it: the signatures of that transaction the nonce check found valid, each `{key}:{r}:{msg}` in lower-case hex (the x coordinate of its key, its nonce point, the message it verified against; 32 bytes each), comma-separated, with no version field. Written into every open vault at a seal when Nonce history is on (`docs/FLOWS.md`, Nonce check); a transaction checked again with new entries is written again as the newest; past 10,000 entries in a vault the oldest transaction is dropped first. Record type 17: field 1 the tx (32 bytes, required), field 2 an entry (96 bytes, required, repeated). |
| `faraday.plan.{n}` | one per backup plan, `{n}` from 1: the plan as a TOML v1.0.0 document of the `plan` keys (`wallet`, `answers`, `places`, `holds`, `marks`), read by the TOML reader already written. `answers` carries `seals {id} {count} {digest}` for each other vault the plan places whose copy the session has seen: that vault's identifier, its seal count and the SHA-256 of the file at that count, never the plan's own vault. `answers` carries one `unkept` line, the vault numbers left out of keeping the plan, only when one is (F283). A `spot` line's `walletqr` (a stick) or `wallet` (the software's place or public files) is followed by `+txt` where a text file was written in the picture's place (`walletqr+txt`, `wallet+txt`), a plan with none the same bytes as before; an older Faraday does not read a plan with one, and its next save writes the default plan over it. Never a secret. Written when the backup's checklist is made with a vault open and when the plan is changed; the next backup of that wallet starts from it. |

**An entry** is a KeePass entry with no `faraday.kind`: the person's
password entries, whether Faraday made them or a KeePass app did.

| Field | What |
|---|---|
| `Title`, `UserName`, `Password` (protected), `URL`, `Notes` | as KeePass has them; an empty title reads "No title" on screen |
| `otp` (protected) | an `otpauth://` URI (the Key URI Format), as KeePassXC writes it (`docs/TOTP.md` §4.3); the only TOTP field Faraday writes. One it cannot read shows the Unreadable badge on the codes page and the entry; it never refuses the file |
| any other field | kept as written, with its protection, and shown on the entry's page; KeePass 2's `TimeOtp-*` fields and older KeePassXC's `TOTP Seed` and `TOTP Settings` are such fields, and are also read for the codes page (`docs/TOTP.md` §4.1), never rewritten |

An entry keeps its UUID, and the group it was in, by the path of group
names under the root; Faraday makes an entry in the root group.

**Faraday's items** are entries whose custom data names their kind,
`faraday.kind`. Faraday writes each in its kind's group under the root
and reads it in any group. Fields a kind does not name, and KeePass's
standard fields it leaves empty, must be absent or empty:

| Kind (`faraday.kind`), group | Record type | Fields, and the published form of each | Custom data |
|---|---|---|---|
| `seed`, Bitcoin keys | 2 | `Title`: its label, or "Key {fingerprint}". `Password` (protected): the BIP-39 words of its list, one space between; or `hex` (protected): a BIP-32 seed of 16 to 64 bytes in lower-case hex; exactly one of the two. `list`: a list other than English (`japanese`, `korean`, `spanish`, `chinese-simplified`, `chinese-traditional`, `french`, `italian`, `czech`, `portuguese`). `passphrase` (protected): its BIP-39 passphrase, present only when the person chose to keep it with the seed. `electrum` (protected): beside `hex` alone, the Electrum seed words it was stretched from, one space between (`docs/KEY-FORMS.md` §8.4); `extension` (protected): beside `electrum`, its Electrum extension as typed, present only when the person chose to keep it with the seed. The item reads only where the words are 12 or 13 of the English list, a standard or segwit seed by Electrum's seed version, and stretch with the extension (none when it is absent) to `hex`; a key whose extension is not kept is written as `hex` alone. | `faraday.load` `false` when it is not loaded at unlock (F62); `faraday.held` `true` while it was made in Faraday with its backup not done; `faraday.online` `true` when Faraday Demo wrote it on an online computer (never removed; Mainnet on the device keeps such a key only after a hold); `faraday.codex32`, `faraday.child`, `faraday.xor` and `faraday.slip39`, below |
| `wallet`, Wallets | 3 | `Title`: its name. `policy`: its BIP-388 wallet policy, `descriptor`: its descriptor (BIP 380) for a wallet with no policy form, or `silent`: a silent payments wallet's record as `SilentWallet::to_text` writes it, read only in that one spelling (F335); exactly one. A Faraday without `silent` finds neither `policy` nor `descriptor` and reads the entry as damaged (a field missing). A wallet whose key has no origin is refused, never kept. | `faraday.load` as a seed's; `faraday.checked`, below. |
| `note`, Notes | 4 | `Title`: "Note". `Notes`: the text. | |
| `sheet`, Recovery sheets | 5 | `Title`: its name. `descriptor`. `Notes`: the sheet's note. The three together at most 16 KiB. | |
| `gpg`, GPG keys | 7 | `Title`: the key's primary user ID. `key` (protected): the armored OpenPGP secret key as `gpg --export-secret-keys --armor` writes it, unprotected; required. `public`: the public certificate as last exported, armored. `revocation` (protected): the revocation certificate made with the key (F32), armored. `revoked`: when the key was marked revoked, an RFC 3339 date-time. | |
| `secure_boot`, Secure Boot | 8 | `Title`: "Secure Boot keys". `owner`: the owner GUID in its text form. `pk_key`, `kek_key`, `db_key` (protected): each a PEM `PRIVATE KEY` (PKCS#8, RFC 7468). `pk_cert`, `kek_cert`, `db_cert`: each a PEM `CERTIFICATE`. | |
| `wallet_share`, Wallet shares | 13 | `Title`: its name. `Password` (protected): the share as its `.txt` file holds it (`docs/BACKUP-FLOW.md` §15.6). `index`, from 1; `of`, how many; `wallet`, as a plan's. | |
| `passphrase`, Passphrases | 14 | `Title`: "Passphrase for {for}". `Password` (protected): the passphrase. `for`: the fingerprint (8 lower-case hex digits) of the key whose words it goes with. Both required. A passphrase belongs to exactly the key its `for` names (F231): saving another passphrase of one seed asks nothing, and where the Load sheet offers several for a seed each is labelled by the key it makes ("Passphrase for key {fingerprint}"). Two records that name one key are each kept and listed plainly. | |
| `share`, Codex32 shares | 15 | `Title`: "Codex32 share for {for}". `Password` (protected): a codex32 string (BIP 93) in lower case of a set whose threshold is 2 or more, never its secret. `for`: the fingerprint of the key its set makes. Both required. Several of one threshold, set identifier (the string's 4-character identifier field), share index and key are each kept and read: the app labels each ("Share 3 · also saved: another share 3 of this set") and warns when saving one that the vault already holds, with Continue and Cancel; the warning is built (F231). | `faraday.online` `true` when Faraday Demo wrote it on an online computer, as a seed's (a share record's flags field 3, bit 2); the key its shares make is held on the device in Mainnet as a seed marked so is |
| none: the database's custom data | 10, 11, 16, 1, 17 | signed amounts, backup plans, the seal count, the label, nonce records: above | |
| not carried | 9, 12 | the pending signing round is compiled out of the app (F234), and 12 is no build's | |

The group names are Faraday's strings, written in the language the app
is in, as are the titles above for an item with no name of its own; a kind is known by its custom data, never by its group's name, so
a group renamed or an entry moved in a KeePass app changes nothing.

A wallet's `faraday.checked` holds the places of the keys of its policy or
descriptor that the person ticked as checked (compared with the device that
holds them), in the order of the keys of the wallet's own text: their
numbers from 1, ascending, comma-separated, as `2,3`; at most 64 numbers.
It is written only when at least one key is ticked, so an entry without it,
one written before it existed and one written by other software, means no
key was ticked. A value that does not read (a number repeated or out of
order, zero, a number over 64, text that is not a number, an empty part)
means the same, and is never damage: the wallet opens and no key reads as
checked. A place beyond the wallet's keys names no key and is dropped by
the app. In the binary wallet record it is field 4, the same text. The
vault holds only these ticks: Faraday works out which keys are "Yours" from
the seeds itself and never reads it from the vault.

A seed's `faraday.codex32` is its set's plain facts (`docs/CODEX32.md`
§9.4), never a string of the set, as one TOML inline table: `k`, the
threshold (0, the secret alone, or 2 to 9); `id`, the identifier, four
bech32 characters in lower case; `lengths`, the length in characters of
the set's strings (an array of one entry; read when every entry is
equal); `unknown`, how many strings exist whose share index is not
known; `shares`, an array of inline tables, `index` (a bech32
character) and `state` (`made`, `placed`, `lost`, `exposed`,
`destroyed`). At most 31 strings, each index once.

A seed's `faraday.child` is its BIP-85 facts, present only when the
person chose **Record** at **Record it as a child seed?** (F166), as one
TOML inline table: `parent`, the parent key's fingerprint;
`application`, 39; `language`, BIP-85's language number; `words`, the
seed's own word count; `index`, at most 2³¹ − 1. Public: a fingerprint
and numbers. A seed held as `hex` takes none.

A seed's `faraday.xor` is the plain facts of the one Seed XOR set it was
split into, as one TOML inline table: `parts`, an array of each part's
master fingerprint, eight lower-case hex digits, in the order of the
parts, two to four of them (Seed XOR makes at most four). A seed's `faraday.slip39` is the plain facts of
the one SLIP-39 set it was split into, as one TOML inline table: `id`, the
set's identifier (0 to 32767); `exponent`, the iteration exponent (0 to
15, the four bits the share holds); `threshold`, how many groups recover the seed (1 only with one group, Faraday's own rule, since every set it makes is so); `groups`, an array of
one to 16 inline tables, `threshold` (1 to its `count`; a member threshold
of 1 needs `count` 1, as SLIP-39 itself requires), `count` (1 to 16)
and `made`, the member indices made (0 up to one below `count`, each once).
Neither holds a part or a share: only numbers and fingerprints, public.
A key has at most one set of each kind; a second is refused, except that
Back up's Make new parts replaces the Seed XOR set with a new one (F285): the
record keeps the new set only, in the same layout, and the old parts the
plan placed are the plan's (`faraday.plan.{n}`: `xorold` lines and `xork`
spot tokens, a plan with none the same bytes as before; an older Faraday
reads one with either as a plan it cannot read and keeps it as read). A plan
whose SLIP-39 set is not its key's keeps its placed shares the same way
(F293): a `slip39old` line (the `slip39` line's value) for the old set
and a `slipk{seed}.{identifier}.{group}.{member}` spot token for each kept
share, a plan with none the same bytes as before; the key's
`faraday.slip39` keeps the current set only. In the binary
key record they are fields 7 (`faraday.xor`) and 8 (`faraday.slip39`),
`faraday-vault/src/xor.rs` and `slip39.rs` giving their layouts. A record
without them reads as it always did. An older Faraday that does not know
them reads an entry with either as damaged, below: the item is listed
Unreadable and its key is not loaded there, and the next seal writes the
entry back as it was read, so the facts are not lost; the binary record
with either is refused by the older record check the same way.
A seed's `electrum` and `extension` are fields 9 and 10 of the binary key
record, the same way: an older Faraday reads a seed item with either as
damaged and never as its `hex` alone or its words as BIP-39's.

**Each is the person's to keep or drop** (owner, 2026-11-02). Wherever a
seed is saved into a vault (Save on Vaults, the secret sheet's Save into
{vault}, and a backup flow's Save into {vault}) or copied or moved into one (§7.2: Copy, Move, an
Unlock {vault} row, New vault with this item), a seed that has codex32 facts or a BIP-85 origin
shows **Keep its codex32 set** and **Keep its BIP-85 origin**, each
ticked; unticked, the vault's entry is written without it, and the seed's
words are saved alone. Save on Vaults puts the ticks on a sheet of their own
before the save, for a seed that has one; the secret sheet carries them
beside Save into {vault}. A backup flow opens the same sheet at the press
that would save seeds into a vault, with each such seed by its label (no
label when there is one seed), then **Cancel**, which saves nothing and
leaves the step, and **Save**, which goes on with the press. A seed is asked
once in a flow, its choice holds for every vault of the flow it goes into
(a copy from a vault that holds it leaves the same fields out) and ends
with that flow and is used by no other. A choice holds for the save it was
made for: one made on the secret sheet is kept with that secret, through the
unlock or New vault it waits for, and ends with it; one made on Vaults ends
with the sheet. Another save of the seed starts ticked and asks for itself. A seed the flow makes has the
fields it has, no more. A seed already in an open vault offers **Remove
codex32 set** and **Remove BIP-85 origin** among the buttons of its page
while it has them and the vault can be written (a read-only vault offers
neither): each drops that custom data from the entry, and nothing else, at
the next seal, after a dialog saying that copies of the vault sealed before
still hold it. A change to the vault while the dialog is up leaves the
entry as it was. What the app knows of the set or the origin elsewhere (a
backup plan, the session's own state) is not changed by either.

What Faraday writes of an entry it makes is its UUID, its fields and its
custom data, and its times when this computer's clock is set; icons,
tags and AutoType are optional in KeePass's format and left out. A new
entry's UUID is 16 bytes of the session's randomness. What a KeePass app
wrote into a vault and Faraday does not read is carried through (§7.1).

**What refuses the file** (owner, 2026-11-03; F194). A KDBX file is a
standard format Faraday supports, and nothing in its contents refuses
it. Only these do: the format limits of §7.1 (KDBX 3.1 and older,
AES-KDF, Twofish or another cipher, Salsa20 as the inner stream, an
empty passphrase); a wrong passphrase, a failed HMAC or a damaged file;
and an XML document that is not well formed, or has a DOCTYPE, or an
entity other than XML's five and character references. The XML reader's
other limits are format limits too (named in §7.1): nesting past 64
elements, more attachments than `MAX_BINARIES`, structures past
`MODEL_PER_BYTE` (§4), markup inside a text element the model reads, a
protected value that is not canonical Base64 (damage), and a `Meta` or
`Root` that is missing or repeated. A comment or a processing instruction, before the
root, after it or inside, is not refused: it is kept where it is and
skipped where Faraday reads text.

**Unreadable items.** A Faraday item that is damaged does not refuse
the file: it is listed on the vault's page as **Unreadable** with its
title, its UUID and what is wrong (the field or key), is never loaded
or used, and is written back as it was read at the next seal. An item
is damaged when it has a `faraday.kind` not named here; a field its kind
does not name, or a required one missing; words that are not a valid
BIP-39 phrase of their list; a policy or descriptor that does not
parse (one whose keys each read but a wallet rule refuses, such as a key
repeated or keys of two networks, is listed with the reason a wallet
added fresh gives); a `silent` record that `SilentWallet::parse` does not read or whose `to_text` differs from it, or a silent record in `policy` or `descriptor`; a PEM block other than the one its field names; a
`faraday.codex32`, `faraday.child`, `faraday.xor`, `faraday.slip39` or `faraday.plan.{n}` that is not the
TOML its key names; a GPG key not of Faraday's own shape (an Ed25519
primary key with one Ed25519 signing subkey, unprotected); an entry with
two fields of one name; two entries or two groups with one UUID; an entry,
or a group it is in, that cannot be told apart from what was read (two
UUIDs, a UUID that is not 16 bytes, a field with two values, text between
a field's key and value, and the like). The same holds
for the database's custom data: a `faraday.plan.{n}`,
`faraday.signed.{tx}` or `faraday.nonces.{tx}` that does not read is kept as it was and named,
and not used.

**A file that is not Faraday's.** With `faraday.format` missing it is a
KeePass file Faraday did not make: it opens with its entries, its seal
count reads 0, and an entry with a `faraday.kind` is read as Faraday's
item. With `faraday.format` other than 1 (not a number, 0, or above 1) it
is a newer format and opens read-only: its other entries are shown, every
Faraday item is Unreadable, and the next seal writes nothing. A `Meta` or
database custom data that cannot be told apart from what was read (two
`faraday.format` items, two `DatabaseName`) counts as a newer format. With `faraday.seals` missing or
malformed the seal count starts again at 1: the next seal writes
`faraday.seals` as 1 and the file then reads as Faraday's. Nothing is
written into the file until a seal.

An open vault's view shows each wallet with the plan this vault keeps
for it, as a chart drawn as Wallets' is: the wallet at the top, its keys
under it (a key whose seed is in this vault reads "In this vault"), the
places, vaults, files and software of the plan under them
(the NEW-WALLET history on `main` §7.2). A wallet with no plan here reads
"No backup plan in this vault". Each node opens its sheet; its actions
load the wallet, and its seeds this vault keeps, first. Opening one
writes nothing into the vault.

### 7.1 Saved by another program

A vault is a file a person may open and change in a KeePass app:
KeePassXC, KeePass, KeePassDX or Strongbox, or pykeepass. Faraday opens
what such a program saves (owner, 2026-11-02; F190 point 2) within these
limits, beyond what it writes itself:

| | Faraday writes | Faraday reads |
|---|---|---|
| version | 4.0 | 4.0 and 4.1 |
| cipher | ChaCha20 | ChaCha20, AES-256 (CBC) |
| key derivation | Argon2id | Argon2id, Argon2d, within §3's limits |
| compression | none | none, gzip |
| inner random stream | ChaCha20 | ChaCha20 |
| key | the passphrase, and a key file if the person adds one | the passphrase, with a key file (§3.2) |

The inner header's end field may hold bytes, as KeeWeb writes it (four); they are ignored, as KeePass and KeePassXC ignore them.

The head's "Saved in" line names the settings of a file that differs
from what Faraday writes, in the order version, cipher, key derivation,
compression; the version is named only when it is 4.1 ("Saved in KDBX 4.1
/ ChaCha20 / Argon2id / uncompressed").

Refused, naming what was found: KDBX 3.1 and older, AES-KDF, Twofish or
another cipher, Salsa20 as the inner stream, and a database whose
passphrase is empty. The XML document is refused for what the reader
cannot carry or place: a document not well formed, a DOCTYPE, an entity
other than XML's five and character references, an XML declaration that
is not at the start, anything after the root but XML whitespace, comments
and processing instructions, nesting past 64 elements, markup inside a
text element the model reads, a protected value that is not canonical
Base64 (damage), and a `Meta` or `Root` missing or repeated. These and
§7's list are all that refuses a file.

**A key file** (F208). KDBX 4 records nothing that shows a key file, so
Faraday cannot tell such a file from a wrong passphrase: both fail the
header's HMAC. The person adds the key file at unlock (§4), the message for
wrong credentials says so, and the vault's head names it while the vault is
open ("Needs a key file"). A file that needs a key file and no passphrase
is refused, as a file with an empty passphrase is. A file that also needs a
YubiKey's response reads as wrong credentials (F257).

**Carried through unchanged** (owner, 2026-11-02): everything a KeePass
app wrote that Faraday does not read is kept as it was and written back
where it was: attachments (the inner header's binaries, with their
protection flag, and the entries' references to them, except that an
attachment nothing refers to is dropped at the seal, below), custom icons and
icon numbers, times, tags, AutoType, colours, the groups and their
settings, deleted-object records, `PublicCustomData`, the database's
settings in `Meta`, and custom data whose key does not begin
`faraday.`, at the database, a group or an entry. Faraday keeps each
such element as the bytes it read, in its place, and an attachment's
bytes in memory held by `faraday-keys`, since an attachment can be a
secret; they count toward the vault's size (§2). An entry Faraday does
not change is written back as it was read; one it changes keeps
everything but its fields, its custom data and its last-modified time,
which it sets when the clock is set.

**Kept, and not read** (owner, 2026-11-03; F207): entry history, and the
recycle bin with the entries in it when `Meta`'s `RecycleBinEnabled` is
True or absent (KeePassXC counts an absent one as enabled); with it
False, the group the database names as its recycle bin is an ordinary
group. They are written back as they were, with `RecycleBinUUID` and
`RecycleBinEnabled`, and Faraday has no action that removes them. They
are old or deleted copies of secrets, so nothing in them is listed,
searched, counted or loaded: a key in the bin or in a history is not a
key of the vault, and no item from either is on a screen. Their
protected values are held as secrets in memory held by `faraday-keys`,
and their bytes count toward the vault's size (§2). A `Meta` with two
`RecycleBinUUID` elements keeps both groups out. An entry Faraday
changes gets no new history version, and an entry deleted in Faraday
goes with its own history; deleting moves nothing to the recycle bin.
A `RecycleBinUUID` that names the root group keeps the root listed: only
a group under the root is kept out. A group with any `UUID` naming the bin
is the bin, and a file with a bin that marks a group's `UUID` Protected is
refused, since the bin must be known without decrypting anything.

**An attachment nothing refers to** is dropped at the next seal, so an
entry deleted in Faraday takes its attachments out of the file. KDBX refers
to the inner header's binaries by position, so a dropped one is emptied in
place (its bytes gone, its protection flag and its position kept, no
reference rewritten) and the trailing ones are left off. A reference is
counted anywhere in the document as it will be written: an entry, an
entry's history, an entry in the recycle bin; an attachment two entries
share stays while one of them does. A reference that cannot be understood
(a `Ref` that is not a plain number, a `Binary` element that is not a
`Key` and a `Value` with a `Ref`) keeps every attachment for that seal; a
reference to a position that does not exist changes nothing. A file a
KeePass app saved with an attachment nothing refers to loses it at its
next seal too; a read-only vault is not sealed and is untouched. The
document is read once more for a vault that has attachments, at each
change and each seal; none is read for one without.

**The file's settings.** The next seal needs what the file needed (§5),
and writes the file as Faraday writes a vault: ChaCha20, Argon2id at the step of §3 nearest at or above the
file's memory, up to 1 GiB, with 3 passes or, when the file has more
(within the reader's 100), the file's own, so a seal never makes a
guess faster than the file allowed; no compression, its size padded. A file
saved in another cipher, KDF or compression says so on the vault's head
while it is open.

What was edited is taken as the person's: an entry added or changed,
an item's fields changed (and checked as §7 says; one that fails is
Unreadable, not refused), the seal count read as written, and the next
seal writes one more than it.

### 7.2 Copy or move an item

An item in an open vault offers **Copy to another vault…** and **Move to
another vault…** among its actions: a seed, a wallet, an entry, a note, a
recovery sheet, a GPG key, a Secure Boot set, a share or a passphrase. An
Unreadable item offers neither (it is never used), and a read-only vault
(F194) offers Copy alone.

Either opens a sheet listing where it can go:

- every other open vault, by name;
- each vault this session knows and is locked (§11), **Unlock {vault}**:
  the copy is made once it is open, and nothing is made if it stays locked.
  A locked vault whose file is not in Files is dimmed, with that as the
  reason;
- **New vault with this item**: Create a vault (§8). Create seals the empty
  vault as its first seal, as always; the vault is then left locked, its
  Unlock opens, and once the passphrase is typed there the item goes in, and it is in the file from
  the next seal (a Move's seal rule below covers it). Create offers only
  the sizes the item fits, worked out as the seal would write it with a
  name as long as the document takes (64 bytes) made of the character it
  writes longest (`&`, five bytes), so a size offered holds
  the item whatever name is typed; a size it does not fit is dimmed. The
  item waits only while that form is shown, which says "Then: {the
  item's page}" by its title and goes back to that page: leaving it,
  whichever way, ends the wait, and the form came back to through the
  in-progress row makes an ordinary vault. A backup flow's own Create vault takes no item.
  The Keep sheet's title names the vault the seed goes into as the press
  that asked chose it (a wallet flow's, which can cover several vaults,
  names them all).

A seed that has a codex32 set or a BIP-85 origin shows the ticks above
the list, each ticked; the rows are judged on what will be written, so a
tick changes which vaults and sizes fit. A Move says in its dialog when a
tick is off that the data is gone from the original too.

A copy or move whose original changed under the sheet makes nothing and
says "Nothing was copied to {vault}. The original changed." (moved, for a
move).

A vault that cannot take the item is listed, dimmed, with the reason:
it is read-only, it has no room at its size, or it already holds this
item. An item is the same when every field is the same, and a key also
when its fingerprint is. A share of a set the vault holds is not the
same item: it goes in after the dialog every save of one has ("A share
of this set is already in {vault}", **Continue** and **Cancel**), and is
never refused. A passphrase is saved with no question, whatever other
passphrases of the seed the vault holds.

A seed with codex32 facts or a BIP-85 origin shows §7's Keep ticks first.

**What goes.** The copy is a new entry with a new UUID, in the group of
its kind: its fields and Faraday's custom data. What a KeePass app wrote
that Faraday does not read (§7.1: attachments, tags, an icon and the like)
stays in the original vault. Where an entry has any, the dialog says so
before it is copied or moved. A wallet's backup plan is the vault's
(the database's custom data) and stays too: the copy reads "No backup
plan in this vault".

**Move** first says, in a dialog naming both vaults, that the item will be
gone from the original, and that copies of the original sealed before
still hold it. **Move** puts it in the target and removes it from the
original as **Hold to delete from vault** does; **Cancel** does nothing.

**The original is not sealed before the target** (the item would then be
in neither new file). Until the target has been sealed with the item, a
lock of the original alone stops and says to lock {vault} first, and a
lock of all seals the target first. A lock that lets the target go
unsealed lets the original go unsealed too, its changes lost and said so
on the Locked sheet, so the original's last sealed file still holds the
item.

A vault can wait for several: each item moved out of it names its own
target, and the original is sealed after every one of them (a chain, A to B
to C, seals C, then B, then A). A lock of all that finds an original whose
target is still open and unsealed stops and asks, as it does for a vault
that cannot be sealed, and lets the original go only when the person chose
Lock without sealing or Lock without saving, whose sheet names it, or an
idle lock had no one to ask (it let its target go past the ceiling or with
no seed). A vault waiting for
another's seal in this way, through any number of vaults between, is dimmed
on the Move sheet of that other vault, "Lock {vault} first", since each
would wait for the other and no order of sealing would keep the item. A
backup flow never closes a vault an item was moved into while that item
waits for the vault's seal, nor one an item was moved out of, whose last
sealed file still holds the item (a dropped place of such a vault stays out
of the plan and the vault stays open, sealed by the next lock like any
other). A wallet flow's copy round takes out of an added vault only what
the flow put there: a record that was moved there, of any kind (a seed, a
passphrase record, a wallet description, a wallet share), is kept with what
the vault held before the flow, which is saved with the flow, so it stays
across a seal and a lock. A flow that copies a GPG key or a Secure Boot set
does not write a second record into a vault that holds it, one moved there
included. A flow that drops a place does not take out of a vault the GPG key
or Secure Boot set that was moved there while that vault waits for its seal;
once the record is deleted or moved on, that no longer holds. It takes the
record out of the dropped place's vault, or closes that vault, only while
another vault of the plan that is open really holds the record; where the
only other holder is locked and cannot be read, the record stays. An item
moved into a vault after the checklist's first save of it is kept with what
the vault held before, as one moved after the lock is, so a later change of
the plan does not take it out. Copy the key counts a vault added after the
first that holds the record (one moved there) as a holder, and finishes
where no added vault lacks it. It does not
take out of a vault the flow's own key it moved there itself; the flow's
own key, saved there before, it takes out when the place is dropped, and
the moved item stays. A wallet backup's save takes out of a vault a codex32
share of the plan's set only where the plan keeps that string in another
vault and the string is held elsewhere (`docs/CODEX32.md` §9.5), or is of a set the plan records as rotated away; a codex32 share the plan keeps in no vault, one moved
there included, stays, across a seal and a lock. A wallet backup's save
replaces this wallet's share of the plan's number, told by the wallet and
never by its name, with the plan's.

## 8. Creating

Vaults pressed with no vault file in Files, and no samples on offer,
opens **Create a vault** directly, the page's only choice; its Back
goes to where Vaults was pressed. A locked vault file in Files, or
Practice's samples, keep the page.

**Create a vault** on Vaults takes a name, the memory step (§3.1) and a
passphrase typed twice; it refuses an empty passphrase. It is the step
flow Make a new vault (`docs/FLOW-CONTAINER.md` §8): its Create vault is
the container's Continue on the last card, its Cancel and busy line the
container's, and Cancel asks first once a passphrase is typed; leaving it
by any way gives the form up. It asks for no
size: a file vault starts at 32 KiB and grows by itself (§2). **Add randomness** is offered before the vault is made
(F190 points 8 and 9, `docs/OWN-RANDOMNESS.md` §2.2). Making it draws the
identifier and seals the empty database (its custom data alone) as the
first seal, count 1.

Every seal is a new file, so an open vault's passphrase and memory step
can each be changed. **Change passphrase** and **Memory**
are buttons on a writable vault's page, each opening a dialog; a
read-only vault offers neither. Change passphrase takes the new
passphrase typed twice, refusing an empty one and two that differ, and
does not ask for the old one: the vault is open. Save writes the vault
at once and closes it, and its Unlock opens, the new passphrase typed once
as the proof that it works (F301); where the vault cannot be written yet,
the next seal writes it. Memory lists the file's
five steps (§3.1) with the next seal's marked. It lists the
rows Create's Where will you open it? does (This computer, ticked, and
the five machines of §3.1), the dialog's own ticks: each opening starts
with This computer alone, as a vault file does not record its machines,
and they are neither Create's nor kept. The ticked machines set the
limit; a step above it is marked too large for the weakest, with the
warning, and stays choosable. It refuses at the action what this
computer cannot unlock with (Unlock's test), whatever is ticked. Earlier
copies keep their step, so a copy sealed at a step above another
machine's limit cannot be unlocked there. Either counts as an unsaved
change, so a lock seals it; the seal runs Argon2id under the new
passphrase and step. Copies
of the vault sealed before keep their old passphrase and step. Pressing
the step the vault already has, with none pending, changes nothing, and
pressing it with another pending takes that one back. Neither button is
offered, or taken,
while an entry or anything else is being written. Escape and the mouse
back close either dialog as Cancel does, dropping what was typed. An idle
lock that has too little memory for the new step seals at the file's own where
that fits what is free, a new step alone included, so its changes are kept,
and the Locked sheet says the vault was sealed at its earlier memory setting.
Where neither fits the lock stops, the vault open and the step still waiting.

**A key file is optional** (F208). Create a vault offers **Add a key file**,
and the vault's ⋮ offers **Key file**: add, replace or remove, taking
effect at the next seal; a passphrase changed with Change passphrase is
sealed at once and the vault closed, and the key file the vault was sealed
with is held for its Unlock until that unlock works. Either way it is **Make a
key file** or **Choose a file**. Making one writes KeePass's XML version 2
(`{vault}.keyx`) holding 32 bytes of `fresh_bytes("vault key file", 32)`,
to the Outbox through a named reveal (`docs/KEYS.md`); any file from a stick
can be chosen instead, and §3.2 says what is made of it. Both say: "If this
file is lost or changed, the vault cannot be opened. Keep it apart from the
vault's file." Copies sealed before keep the key file they had. A made
`.keyx` deleted from Files before the vault is sealed is not used: the
vault keeps the key file it had, if any. On Create
the key is drawn at **Create vault**, not at the choice, and the vault is
kept only once its `.keyx` is in the Outbox; a chosen file is read then,
and leaves Files with the vault. Nothing is remembered.

**The KeePass export is a vault** (F190 point 10). **Export for KeePass**
on a person's entry makes a new vault holding that one entry, a
person's entry in the root group (§7), at the smallest size it fits,
Argon2id at the first memory step (§3.1), 3 passes and 4 lanes, under a
passphrase typed for it (8 characters or more), as Create a vault makes
one: its identifier, its seal and its entry's identifiers are drawn as a
vault's are (`fresh_bytes`), and the seal is count 1. The file is named
`keepass-export.kdbx` whatever the entry's title, which a stick's listing
would otherwise show, goes beside
any file of that name waiting (`keepass-export-2.kdbx`), never over it (a seal's
file does the same, §5), and waits
in the Outbox sealed. The entry's title is its own, "Password" for a BIP-85 password,
and a notes line that is a BIP-85 path is left out. A KeePass app reads
it as a database of one entry; Faraday opens it as any vault. As
Create a vault does, the export reads its container back under the keys
it was made with, as a seal does, but not its document. Once the file is
written, one check is offered every time and can be skipped: the passphrase typed
once more, and **Check** opens the file written with it, on the worker as an
unlock does (the same stretch, `Plan::CheckExport`), and says whether it opened.
What was read and the typed text are wiped as the answer drops; a wrong
passphrase says so and may be tried again; **Skip** and a Lock drop the
typed text, and leaving the screen keeps it, hidden, until a lock (A13); the
file is never changed. Exporting a
key's words, a master seed, a note or a recovery sheet this way has no export: the entry is the one item with an export. The export has no writer
of its own: the one that wrote it before is
gone, and its one vector (`tools/vectors/backup/`) is opened and sealed
again byte for byte by the vault's tests. To read an export without
Faraday, `python3 tools/vault/open.py FILE` prints its entry.

## 9. What the vault promises

**Holds.** Without its passphrase a vault shows that it is a KDBX 4
database, its Argon2id cost and its length; nothing else of its
contents. A changed byte anywhere refuses the whole file: a KDBX file's
header HMAC and every block's HMAC are checked before anything is read
(§4). A KDBX file opens to one content whichever passphrase opens it,
since its HMACs are keyed from the passphrase's key.

**What a file vault's length says** (F206). A file vault's length says how
much it holds, to within 32 KiB. Anyone who sees the file, without its
passphrase, can tell a vault of a few keys from one of thousands of entries
or one carrying large attachments. An entry takes about a kilobyte, so 32
KiB is a few dozen entries either way; a large vault says it is large. All
vaults holding less than about 32 KiB, an empty one included, have one
length. A KDBX file a KeePass app saved has lost Faraday's padding (§7.1),
so its length says more until Faraday seals it.

**No slots, and decoys.** A vault has one passphrase. A decoy is made
inside a wallet's own standards: a BIP-39 passphrase gives another
wallet from the same words, and another derivation path another
account; a vault opened under pressure shows what it holds. That a vault
exists, that the feature exists (Faraday is public), and whether what a
person shows under pressure is believable are outside the promise.

**Two copies from different times.** Every seal is a new file under a
new salt and new keys, so two copies show that the vault was sealed
between them and, by their lengths, whether what it holds crossed a 32 KiB
step: that it grew or shrank, and by about how much. Removing a secret can
therefore show; which entry changed, and what it held, does not.

**Rollback.** An older copy of a vault still opens: whoever can write
the stick and holds an older copy can put it back. Its contents cannot
be altered, but they can be replaced by an earlier state of themselves
(a seed removed since put back, a backup marked done shown as not done,
a signed amount taken back). The seal count is inside the encryption
(§5), and the app names a copy older when it is opened and the session
has seen a newer one: one opened or sealed since power-on, or one an
open vault's backup plan records by the vault identifier (§7, `plan`).
A copy sitting unopened in Files is not compared: reading its count
would cost an Argon2id of its own. It cannot tell when no newer copy was
seen since power-on and no open vault's plan records one, when a vault
and its plan are put back together, or while the vault is locked. Such
an unlock stops at a warning (§11). VeraCrypt's and LUKS's containers
have no rollback protection.

**Tampering and loss.** A vault is checked when it is opened. A changed
byte in a vault nobody opened goes unnoticed until it is next opened,
and then the whole vault is refused: nothing in it can be changed, and
a damaged file loses it all. A copy at another place is the remedy.

**Offline guessing.** Anyone with the file has its salt and cost
and can try passphrases on their own computers, each guess costing one
Argon2id at the vault's step: a vault is as strong as its passphrase
(§3.1). A key file adds its own 256 bits for whoever lacks it, and a person who
loses it and has no copy loses the vault. Without its passphrase, nothing
shows that a vault needs one.

**Not done.** The first half of Argon2id's first pass reads memory
independently of the passphrase; the rest reads it at places the
passphrase decides, a cache-timing side channel on the computer that
unlocks. It is outside the Security scope, as copies in freed memory
are.

## 10. Reading one by hand

A file vault opens in any KeePass app: KeePassXC shows the person's
entries and Faraday's items in their groups, and `keepassxc-cli ls
vault.kdbx` and `keepassxc-cli show -s vault.kdbx "Bitcoin keys/Cold
key"` print them.

`tools/vault/open.py` reads a file vault with pykeepass and prints each
item as §7 names it; with `--field KIND.FIELD --out FILE` (`--index N`
choosing among several) it prints nothing of the vault and writes that
one value to a new file created with mode 0600, refusing a file that
exists; that is how a secret value (a GPG key's armored secret key,
`gpg.key`) reaches another tool without Faraday.

The vectors in `tools/vectors/vault/` are the file vaults and refused
files `tools/vectors/vault/README.md` lists, written by
`core/faraday-vault/examples/vectors.rs` byte for byte: a 256 KiB
vault holding one item of every kind, a 64 KiB vault, one of a codex32
set, one made with "café" in NFD (e and U+0301) that opens under its NFC
form, a vault sealed once more at 64 MiB, 3 passes and 4 lanes, a file
whose stream ends early, and one file refused for each rule of §1, §3,
§4, §7 and §7.1. Faraday's Rust (`tests/it/vectors.rs`) and `open.py` with
pykeepass read them. Files of other programs are under
`tools/vectors/kdbx/` (pykeepass's, with the ciphers and KDFs Faraday
refuses or reads, one of KeePassXC's KDBX 3.1, and one KeePassXC 2.7.12
saved after an edit: AES-256, Argon2d, gzip, history, an attachment, a tag, an
icon number and custom data, whose history, attachment, tag, icon number
and custom data the next seal writes back byte for byte).

The cross-check area `vault` (F79) takes Faraday's KDBX to pykeepass,
`keepassxc-cli` and keepass-rs (a test-only dependency, never in what
ships), both ways: each opens the files the other made (F190 point 11).
Faraday's files (every kind of §7, a TOTP
entry, a seal over each) are to open in pykeepass and `keepassxc-cli` with every field, group and
attachment; files they make are to open in Faraday with the same fields,
and Faraday's next seal to keep all that the file held, an entry's history
and the recycle bin among it; each reader is to refuse a
wrong passphrase, a changed byte and, where Faraday's NFC form differs
from the typed one, the NFD form; every file of `tools/vectors/vault/`
is read by both. KeePassXC ends a protected value at its first NUL, which
Faraday keeps, so such a Password reads shorter there (a known difference,
counted).

The reader has a fuzz target, seeded from the vectors: the KDBX header
and block stream, the inflate and the XML reader with §7's rules
(`kdbx_file`, `kdbx_body` for the padding, the inflate and the inner
header past the HMACs, and `kdbx_xml`).

## 11. What the app remembers of a locked vault

(owner, 2026-10-10; the SIMPLIFY history on `main` §3.4, decision 4.) While
a vault is open, the app keeps a summary of it: the file's name and the
vault identifier, the vault's name, its wallets (name, shape and
descriptor checksum and wallet id), its seeds (each key's fingerprint and its 32-byte
master id, the SHA-256 of the master public key and chain code with the
passphrase applied, `wallet::master_id`; owner, 2026-10-21), how many
entries it holds, its backup maps' lines (`plan.holds`), the checksums
and ids of the wallets it keeps a plan for, the time it was last open by this
computer's clock, and the highest seal count seen of it since power-on
(the count and the SHA-256 of the file at that count, so two seals of
one count are told apart; raised at every unlock and every seal).
The open vault's head says "Sealed 12 times · last 28 Oct
2026, 14:02", and, when the copy opened is lower than a count seen,
Unlock, and the head once it is opened, say "An older copy: sealed 9
times. A copy sealed 12 times was open since power-on.", and for the same
count with another file "Another copy was sealed 12 times too, with other
changes". Faraday cannot tell an older
copy from one put back by someone else, so such an unlock stops at a
dialog, **Open this copy?**, naming the vault and that line: **Keep
locked** closes the vault unread, and only **Open** opens it (owner,
2026-10-29). It is never refused. The
Backups screen lists a locked vault's wallets from it
(the SIMPLIFY history on `main` §5), and its vault line says a seed is kept
in a locked vault only when the seed's master id, the session key's or
the one the backup's record kept, is the summary's for that key: the
fingerprint finds the candidate, the id says it is that seed (refuse
what cannot be verified rather than assume: F65's rule, which
`CLAUDE.md` keeps since F72). What a summary says a vault holds is what
its file holds: read on unlock and as the vault is sealed, so a change
let go with the vault is not in it. It is kept with that file's SHA-256
and said of that file alone: another copy of the vault, older or newer,
may hold other things. A seed the plan seals in a vault that cannot be
told (its key is not loaded and no record keeps its id, the vault's seeds
are not worked out, its passphrase is kept elsewhere, or the vault is to
hold a passphrase or a share alone) makes the vault's line not known, and
so does a copy that is not the file read; the wallet's own record in the
vault never stands for a seed. An open vault's line is of the file it was
opened from, and with changes not sealed no copy of it reads as current.
`main` let the wallet's record, and what a newer copy held, stand here:
the difference is on purpose, since a seed said to be backed up when that
is not known can lose money. The summaries are
written into the kept state at lock under the key `vault-summaries`,
which the next process reads back. They are gone at power-off, with the
rest of `/run/faraday`.

The Vaults list's row of a locked vault with a summary goes by the
vault's name ("Savings"), keeps its file name, and reads the summary in
place of its size and memory: "Savings 2 of 3 · key 9a6a2580 · 12
entries · seen 14:02" (one or two wallets and keys by name, more by
count). Home's Unlock lead is "Unlock Savings" with the same line. A
locked vault with no summary keeps its row as before and reads "Unlock
to see what it holds".

**What the count does and does not show.** **Keep locked** (and Escape,
and a press beside the dialog) closes the vault with its key wiped and
puts back what was remembered of it. The counts read stay seen only for
a vault that had a summary before the unlock; a vault first seen since
power-on loses its new summary and the raised count. Until
**Open**, nothing of the vault is loaded or shown. An open vault's backup
plan records the counts of the plan's vaults, and names an older
copy of one, in the dialog and, for a vault already open, in its head.
The time shown is the sealing computer's clock, which can
be wrong or unset (a Raspberry Pi keeps no time when off); it is shown
and never compared. No one raises a count without the passphrase: it is
inside the encryption, under the file's HMACs.

The count does not show: a copy put back while the computer is off, when
no copy of a higher count was seen since power-on and no open vault's
plan records one; every copy rolled back at once, at every place; a
vault no open vault's plan names; a plan rolled back with its own vault,
which holds older lines for the others; anything while the vault is
locked, so at a stick visit, which never has the key; and whether an
older copy is an attack or a place not yet visited, which is why the
unlock asks and does not refuse.

**The plan's `seals` lines.** A line is written for each other
vault, locked ones included, that has a summary and a count seen
since power-on and whose summary's wallets or plan wallets hold this plan's wallet
id (the other vault keeps the wallet or a plan record for it, so a
vault left out of keeping the plan is still checked for an older copy,
F283), with the
highest count and digest seen, counting a seal at this lock. None names the
plan's own vault: it would roll back with it. A line for a copy not seen
this session is carried as it was, and is replaced only by a higher count
or the same count from this session. Lines are written whenever a plan is
written and at every lock before sealing; at a lock the vaults are sealed
in the order they were opened, a moved item's target before its
original (§7.2), each taking the new count and digest of
those sealed before it. At every unlock, whether the vault that opens holds a plan or another
holds one, each open vault's plans are read and each line is compared
with the open vault of that identifier:
a higher count is an older copy ("… {vault}'s backup plan records a copy
sealed 12 times"), the same count with another digest is "Another copy
was sealed 12 times too, with other changes.", otherwise nothing is said. Whoever opens the
plan's vault learns from the lines the other vaults' identifiers and how
many times each was sealed.

**The trade-off.** Wallet names, shapes, descriptor checksums and ids, key
fingerprints and master ids, the backup map's places and the vault's
name stay in RAM, and in `/run/faraday`, while the vault is locked,
until power-off. None of it spends: no seed, no words, no entry's
fields, no descriptor. Powering off ends it.

## 12. Searching an open vault

An open vault's contents carry Material's search bar (DESIGN §4.3) at
the top of the items column for **Wallets**, **Entries** and **GPG
keys**, the kinds whose items hold a public title: an entry's `title`, a
wallet's `name`, a wallet share's `name`, a GPG key's user IDs. Typing
keeps the items whose title holds what is typed, case not counted, as it
is typed; the × shows them all again; none found reads **No titles
match**. Usernames, URLs and notes are not searched: titles only.
Nothing secret is read to search: Notes has no bar, since a note's title
is its first line, a secret; Bitcoin keys have none, since a key is
named by its fingerprint, worked out rather than kept; Secure Boot holds
one set. The codes screen has a bar of its own (`docs/TOTP.md` §5.3).

What each bar finds is kept on the open vault beside what is read of its
items (`vault/search.rs`, `Found`), dropped by every change to the items
and to a bar's text, and found again before the next frame, so drawing
only looks it up. A lock empties both bars.

## 13. Removed (F294).
