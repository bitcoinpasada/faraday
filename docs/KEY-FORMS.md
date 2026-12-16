# Key forms: one registry of the forms a key comes in

**Kind:** Spec
**Open:** the ways-in component on the other openers of §4.2, which wait on screens next does not have yet (Spend's multisig sign card; each opener's matching source and Restore's Its xpub, a way the table does not list; Restore's slot's Scan, which waits on a scan that fills a slot, and its Not here, a button the flow places beside the component, not one of its ways; and the word lists, holders and Files as ways); and the ways it does not yet draw where it is (the scan on Add a key; codex32 typed and Other forms on My seed makes my wallet's Seed card, whose Scan reads a codex32 secret already). Of Electrum seed words (§8), Add a key takes them typed and from its own Scan's answer, a vault keeps them (§8.4) with the extension by the secret sheet's **Save with its passphrase**, a key's details offer **Load its Electrum wallet** (`docs/INTEROP.md` §5), and Home's Scan and the scanners that name a secret name them (§8.1); the backup plan keeps an Electrum key's words on paper as `ew` (§8.4, never a SeedQR or a file of them), and Back up's copy item shows them behind the device check and checks them typed back (the words grid at 12 or 13, a word that differs named), its passphrase line the extension (the pass field's Electrum kind); the plan's board, under Customize backup, offers its chip that one form on paper and none on a stick (the board's `forms_in`, which reads a seed's forms by its kind), the backup flow's kept plan carries that a seed is Electrum's across a lock (`faraday-backup-flow`'s `SeedKept`), and the Templates item names no blank template for its words, since the Starter has no Electrum form; not built is a save of a session key into a vault a person can press on next (nothing offers a key to the secret sheet yet, and the Vaults pane's Save does not offer the extension). Faraday Demo loads only its samples, so typing them there is tested as far as the words are read, and no key is made. On next also: main's text, not yet checked against next's features: the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.

A key comes into Faraday in one of a few forms: BIP-39 words, SLIP-39
shares, codex32 strings, Seed XOR parts, a Krux code, by F300 an
extended private key (xprv) and a master seed in hex, and Electrum seed
words (§8). Each form has the
same few facts wherever it appears: its name, how it is typed, which codes
scanned are it, whether a passphrase goes with it, what it makes (words, a
seed, a master key), what it is written as on paper and in files, and how
a copy of it is checked. This document is where those facts are described
once, the registry, and how every screen that lists forms reads them
there. The decision is F299; reading an xprv and a hex seed back is F300.

## 1. The rule

1. **One description.** A form's facts are stated in one table, the
   registry, and nowhere else. A screen, a flow or a plan that lists forms
   lists them by reading the table: as it is, filtered, or mapped into a
   type of its own.
2. **Exhaustive mappings.** Every map from a form to something else, and
   from something else to a form, is a `match` that names every form, with
   no `_` arm. A form added to the table fails to compile in every place
   that has not said what it does with it. The drift §2 lists came from
   two such arms: `Start::form` ends in `_ => None`, and `Start::typing`
   sends `Form::Krux` to the words by hand.
3. **Append only.** The table's order is its codes. `Action::EntryForm`,
   New key's `STARTS`, the guide's keys of Add a key's forms
   (`app/features/faraday-guide-sheet`) and the plan's saved spellings
   carry a form by its place or its code; a new form goes at the end, and
   none is removed or moved. What a screen shows first is the screen's own
   list (§4), never the table's order.
4. **Three things kept apart.** A *form* is what the key is written in. A
   *way in* is how it reaches the screen: Scan, the word grid at 12 or 24,
   15, 18 or 21 words, another word list, a vault or a loaded key that
   holds it, From Files. An *opener* is the screen that asks for a key.
   The table describes forms; the component (§4) draws ways in; each
   opener says which forms it takes and which ways show first.

## 2. The lists today

Surveyed on the code as it stands; each is a list of forms, or of forms
crossed with how they are kept, written by hand.

| List | Where | What it lists | What it becomes |
|---|---|---|---|
| Add a key's forms | `forms::Form`, `app/features/faraday-add-key` | Words, SLIP-39, codex32, Seed XOR, Krux | the registry's identifier, moved down a crate (§3.1); the parts typed (`Parts`) are the ways-in part's (`app/parts/faraday-ways-in`), their words `faraday-present`'s |
| New key's Start | `keygen::Start` and `STARTS`, `app/features/faraday-keygen` | make words, make codex32, make SLIP-39, type each form, scan | `Make(Form)`, `Type(Form)` and `Scan`, the forms read from the table (§3.4) |
| Check's backup menu | `check::Backup` and `check::FORMS`, `app/composites/faraday-checks-area` | SLIP-39, Seed XOR, SeedQR, codex32, Krux | a filter of the table's copies that Check reads back (§5) |
| Kinds a seed scanner loads | `Kind::seed`, `app/parts/faraday-scan-part` | words, SeedQR, CompactSeedQR, codex32 secret | built: `Kind::form`, one map from every kind to its form, whole or a part (§3.3), and `Kind::route`, an exhaustive map from form and piece to what a scanner does |
| The Inbox's seeds | `inbox::SeedSource` and `inbox::Secret`, `app/owners/faraday-session` | words (with a passphrase file), SLIP-39, codex32, xprv, hex seed, loaded | stay their own types, since they carry Inbox places and the read secret; each maps from a form, exhaustively |
| Samples | `samples::SampleForm`, `app/features/faraday-strip` | words, SLIP-39, codex32, Seed XOR, master seed, aezeed | a form of the table, or the aezeed, which is no key form; its passphrase fact read from the table |
| Create's Backup card | `create::BackupForm`, `app/features/faraday-create` | words, codex32 | a filter of the table: the forms Create makes a new key in |
| The backup plan's copies | `What::Written`, `CopyOf`, `CopyForms`, `core/faraday-plan/src/copies.rs` | words, SeedQR, passphrase; a SeedQR file; codex32 strings and Codex32QRs on paper and in files; a Krux code drawn and as a file; Seed XOR parts; SLIP-39 shares | copies worked out from the table's outputs (§5), the saved spellings kept |
| Convert's targets | `convert::Target`, `app/features/faraday-convert` | master seed hex, xprv, words, SeedQR, CompactSeedQR, entropy hex, word numbers, starts, Seed XOR, SLIP-39, codex32 | stays its own type (most targets are writings of the words, not forms); which targets a key offers is read from what its form makes, and each target that is a form names it |
| What makes a master key | `faraday_keys::Material`, `core/faraday-keys/src/identity.rs` | words, SLIP-39 shares, a seed | stays its own type (it holds the secret); one variant for each thing the table says a form makes, and a new one for an xprv |

Drift found on this survey: Krux was added to each list by hand;
`Start::typing` maps `Form::Krux` to the words ("not a choice here");
`Kind::seed` left out a Krux code and the SLIP-39 and codex32 shares, which
each scanner handled in a branch of its own (now read from `Kind::route`);
`samples::SampleForm`
had a master seed of its own, which Add a key did not take (now the hex seed
form).

## 3. The registry

### 3.1 Where it lives

The table is read by `faraday-core`, and by two crates below it that do
not depend on it: `faraday-plan` (copies, §5) and `faraday-keys` (what a
form makes, for `Material`). It therefore lives in a small crate of its
own, `core/faraday-forms`, that depends only on
`faraday-strings` (the names) and `faraday-text`. It holds the identifier
and plain facts only: no secret, no parser, no reference to a type of
`faraday-core`. The parts typed (`Parts`) are the ways-in part's
(`app/parts/faraday-ways-in/src/parts.rs`).

What names a type of `faraday-core` stays in `faraday-core`, beside that
type, as an exhaustive map: the scan kinds (`scan_read::Kind::form`), the
camera's purpose for a check (`ScanPurpose`), the actions, and each
opener's list. Keeping the table free of them is what lets the plan and
the key boundary read it.

### 3.2 What a form says

`Form` is an enum with `ALL` in the table's order, and one method per
fact. Each method is a `match` over every form.

- **`name`**: the form's name on screen, from `faraday-strings`.
- **`code`**: its stable code (§1 point 3), carried by actions, the guide's
  keys and the plan's spellings.
- **`typing`**: how it is typed, which picks the entry Add a key draws:
  the word grid of a BIP-39 list (words); shares typed one at a time, each
  a list of words (SLIP-39); strings on the codex32 keyboard, one secret or
  shares (codex32); parts, each BIP-39 words, every one needed (Seed XOR);
  one line of text (xprv, hex seed); not typed, read from a code or a file
  only (Krux); Electrum's words on the word grid of the English list, 12 or
  13 of them, checked by Electrum's seed version where BIP-39 words are
  checked by their checksum (Electrum, a typing of its own, so the seed
  version and BIP-39's checksum never stand in for each other).
- **`collects`**: one piece (words, Krux, xprv, hex seed, Electrum), or a
  set put together (SLIP-39 shares, codex32 shares, Seed XOR parts).
- **`passphrase`**: what goes with it once read: a BIP-39 passphrase
  (words, Seed XOR, a Krux code, whose sealed contents are words), SLIP-39's
  own (SLIP-39), Electrum's extension (Electrum), or none (codex32, xprv,
  hex seed). A Krux code also has the passphrase that opens it, which is
  its own sheet, not this one. Electrum's extension is a pass-field kind of
  its own (`docs/KEYS.md` §2), never BIP-39's: Electrum puts it through
  its own normalisation, so an extension typed in capitals makes the same
  key, where a BIP-39 passphrase is taken as typed (§8.2).
- **`makes`**: what it gives the key boundary: words, SLIP-39 shares, a
  master seed (codex32, hex seed, Electrum: the 64 bytes its words and
  extension make, §8.3), or a master key with no seed (xprv).
  `faraday_keys::Material` has one variant for each, matched exhaustively.
- **`outputs`**: what a key of this form is written as for a backup, each
  output with its medium (paper by hand, a file on a stick) and its check
  (§5). Words: the words and a SeedQR on paper, a `.txt` and a SeedQR
  picture in files. codex32: each string and its Codex32QR on paper, each
  as `.txt` and `.png`. Seed XOR: each part's words on paper. SLIP-39: each
  share's words on paper. Krux: the code drawn by hand, and as a picture
  and a `.kef` file. xprv and hex seed: none (§6.4). Electrum: its words on
  paper by hand only: never a SeedQR, a CompactSeedQR or Seed XOR parts
  (each defined on BIP-39 words), SLIP-39 shares (defined on a secret of
  16 or 32 bytes, not on Electrum's words) or a words file (a stick's
  words are read back as BIP-39 words).
- **`made_here`**: whether Faraday makes a new key in it from randomness
  (words, codex32, SLIP-39), which New key's Start and Create's Backup card
  read. Faraday never makes Electrum seed words.

### 3.3 Scanned kinds

`scan_read::Kind::form` maps every kind to the form it is, whole or a
part, or to none: words, a SeedQR and a CompactSeedQR are whole words; a
codex32 secret is a whole codex32 key and a codex32 share a part; a SLIP-39
share is a part; a Krux code is a whole Krux code; an xprv is a whole xprv
(F300). `Kind::route` reads it with the piece: a whole words or codex32 key
a seed scanner loads at once, a part it hands to its form's collection in
Add a key, a Krux code it opens on its passphrase sheet; `Kind::seed` is
the first. Every scanner's seed branch reads `Kind::route` (built, with no
change to what any scanner takes in that step). A key slot (Restore's, a new wallet's) takes a scanned codex32 or SLIP-39 share, opening that share's form with it in, and a Krux code read at a form's own Scan (codex32, SLIP-39, Seed XOR) opens its sheet: both built. A hex seed has no kind (§6.2), and nor have Electrum seed words (§8.1).

A scanned xprv, a master key or one below it, is `Route::Line`: a key scan
and Home's Scan take it to Add a key's xprv form with the key in, which
shows what it says of itself (§6.1) and loads it or refuses it by name; it
never goes to the seed sheet (§6.3). One inside a descriptor or after an
origin is named, and its card has no way to load it (`bare_xprv`). A
scanned code of hex digits of a hex seed's length is text on every scanner,
never a key (32 digits on a key scan or Home's Scan read as a CompactSeedQR,
which is words). Anything
else that is no form keeps its row of `docs/SCANNING.md` §4.2.

### 3.4 Every list as a read of the table

- **New key's Start.** `Start` becomes `Make(Form)`, `Type(Form)` and
  `Scan`. Its choices are `Make` of each form `made_here`, `Scan`, and
  `Type` of each form, so a Krux code is `Type(Krux)` and opens Add a key's
  Krux page, and an xprv and a hex seed are typed choices like the others.
  Which choices show first and which under Other forms is New key's own
  list (§4.2). Electrum seed words are `Type(Electrum)` only, since they
  are not `made_here`.
- **Create's Backup card.** The forms `made_here` that Create offers
  (words, and codex32 where making codex32 shares is offered), each carried
  by its code.
- **Check's backup menu.** The copies (§5) Check reads back, each by
  form and output. An Electrum key's words are not among them: they are
  typed back on Back up's copy item (§8.4).
- **Samples.** A sample is of a form, or an aezeed. A master seed sample
  is of the hex seed form, named by the form's name and read by its
  reader, as Add a key reads one typed.
- **The Inbox.** `SeedSource` and `Secret` keep the Inbox places and the
  read secret; each variant names its form, and a form found in files that
  has no variant fails to compile there.
- **Convert.** `Target` keeps every writing Convert offers. The targets a
  loaded key offers follow from what its form makes: words give every
  target; a master seed the seed targets (master seed hex, xprv, codex32,
  SLIP-39); a master key the xprv only. Of those, a key is offered the ones
  its standard is defined on: SeedQR for 12 or 24 English words, Seed XOR
  and the first letters for English words, SLIP-39 for a seed of 16 or 32
  bytes, and codex32 and SLIP-39 only where a seed is kept beside the key.
  An Electrum key is offered what `docs/SEED-CONVERSION.md` §4.5 lists for
  it, its master seed hex and its xprv, and no other target, though its
  seed is kept beside it. `Target::form` names the form of each target that is one (words, Seed
  XOR, SLIP-39, codex32, hex seed, xprv), so its result is read back by
  that form's reader.
- **`Material`.** Its variants follow `makes`, and an xprv is passed as
  its text and decoded inside `faraday-keys`.

## 4. Ways in: one component on every screen that takes a key

One component draws the ways a key reaches a screen. The table gives it
the forms; the opener gives it which forms it takes and which ways show
first; everything the opener takes that is not shown first is under
Other forms. The owner's rule (2026-11-20):

### 4.1 What the component draws

- **Up front**: **Scan** (it switches form itself, by §3.3), **BIP-39
  words**, one way whose lengths are the word grid's counts (12, 15, 18,
  21 and 24), **codex32** (typed and scanned), and one row for
  the one vault or loaded key that holds this key, by its fingerprint,
  where the screen knows which key it wants and one holds it.
- **Other forms**: one text button with a chevron, under the standard
  buttons and above the field. It opens its rows in place; on the small
  panel it opens a modal bottom sheet. Its rows: SLIP-39, Seed XOR, Krux
  code, xprv, hex seed, Electrum seed words, the other word lists, the
  other vaults and loaded keys, From Files. Where an opener has no other way built, there is no
  Other forms.
- A screen opened for one form starts on that form. The form used last is
  not promoted.

The component's ways are an enum of its own: Scan, a Form, a holder (a
vault or a loaded key) and Files, with the ways one opener has that the
table does not list (Check's SeedQR, Convert's aezeed and Add a key). A
Form way is any form of the table, the words included: their length is
chosen on the word grid, as `docs/DESIGN.md`'s Add a key draws it (the
owner's call, 2026-12-06), and a word list is the grid's Other languages.

### 4.2 Each opener

Each opener is a constant: the forms it takes and its up-front ways. Its
Other forms are the forms it takes less those shown first, worked out, so
no screen lists them by hand, then its ways the table does not list. Where
Add a key is shown first (Convert's From), every form is taken through it
as a loaded key, and the opener's forms are only those it takes beyond a
key: Convert's a SLIP-39 set, typed one share at a time. Every opener that takes every form takes Electrum seed words,
under its Other forms, so none lists them by hand; New key's Start offers
them to type only, and Back up's copy item reads back their words on
paper (§8.4).

| Opener | Takes | Up front |
|---|---|---|
| Add a key | every form | Scan, BIP-39 words, codex32 |
| Check's backup menu | the copies Check reads back | SeedQR, codex32 |
| My seed makes my wallet | every form | Type, Scan, codex32, the matching source |
| Check a signer | every form | Type, Scan, codex32, the matching source |
| Spend's Signers card | the words | Scan, Type |
| Spend's sign card | every form | Type, Scan, codex32, the matching source |
| Restore's slot | every form | Type, Scan, codex32, the matching source, Not here |
| Convert's From | every form through Add a key; a SLIP-39 set and an aezeed under Other forms | the loaded keys, Add a key |
| Check a multisig setup's Setup card | no key form: a wallet's setup | Scan; From Files and the wallets loaded here are a step's pick (`docs/spec/04-presentation.md` §12.6.10) |
| New key's Start | every form `made_here` to make, every form to type | as New key lists it today |

A test for each opener checks what a person sees: that it offers every
form it takes, up front or under Other forms, and nothing it does not
take.

Spend from a backup is not an opener: what it reads is a backup copy, by
its own ways (scan it, type its words, open its file, copy it from a
stick), not a key that loads, so it draws its own ways and the ratchet
below keeps its count (the owner's call, 2026-12-06). The secret-out
sheet's form choice is a way out, not in.

### 4.3 The typed way

A form typed as text (a SLIP-39 share's words, a Seed XOR part, a codex32 string, an extended
private key, a hex seed) and Convert's aezeed are typed in the one text field the component
holds (`faraday-text-field`, `docs/TEXT-CURSOR.md`), never in a string a screen keeps and edits.
The component picks the field's rules by form: a share's, a part's or an aezeed's words as lower
case Latin letters and spaces, a codex32 string as letters and digits, a key or a seed as one
line, each capped; every one of them is secret, so with a stick in the field takes no key, press
or paste. The screen draws it through `faraday_present::text_field_model` and declares its key
route private (`KeyFn::new(Typing::Private, …)`), so the caret, the selection, a press that
places the caret, Escape leaving the field (04 §12.6.7) and the secret's wipe at a lock are the
part's, not each screen's. What a screen adds to the field is its own rule for a key: Add a key
completes a share's word (Tab, or the letters that leave one word) and Enter adds a part or the
key, Convert's Enter reads the aezeed or gives the share. A paste (`faraday_ways_in::paste`,
asked of the clipboard where the host has one and the mode takes it, Practice and the test
networks) puts the clipboard's text in as typing would give it, or takes none of it.

`tools/lint-layers.py` holds both, as K9 (`docs/spec/01-layers.md`): rule b
counts, in app crates outside `faraday-forms` and the ways-in part, a list of
two or more forms by hand (an exhaustive `match` is the registry's own map and
is not counted), and rule c counts a way in built outside the ways-in part and
`faraday-present`'s `ways_model`. Their counts only fall
(`tools/lint-layers-k9.json`).

## 5. Copies and their checks

A copy is a form's output (§3.2) for one key or one piece of its set, on
one medium at one place. The plan's `What::Written` keeps a copy as the
form, the seed, the piece, the output and the medium
(`core/faraday-plan/src/copies.rs`), accepted only for a pair the
form's registry outputs list, rather than one hand-built variant for each
pair. A form added to the registry adds a spelling and a label row there
and no variant: Electrum's words on paper are spelled `ew` and the seed
(`ew0`), labelled as a seed's words are, a prefix no other row starts
with. The spellings the plan writes into the vault's notes
(`w0`, `q0`, `file0`, `xp0.1`, `kefp0` and the others) are kept, each the
spelling of its form and output, so every note already written reads
back as the same copy; a test reads each of today's spellings back.

A check is the output's: typed back (words, Electrum's words, a codex32
string, a part, a share, the xprv or hex text) or a drawn code scanned back (a SeedQR, a
CompactSeedQR, a Codex32QR, a Krux code). One camera purpose checks a
drawn copy (`ScanFor::Text`), naming the copy it compares; it compares and
never loads.
`CopyOf` (an output, or the passphrase) names what a check compares, and
the passphrase line, which is no form of the key, stays a copy of its own.

A typed piece of a set is compared with something public, never a word:
a codex32 string holds when its checksum does and its header is the
set's, and k of them rebuild the key (`docs/BACKUP-FLOW.md` §17.23); a
Seed XOR part matches by its master fingerprint, and a SLIP-39 share by
its own fingerprint, a tagged SHA-256 of its words (`docs/BACKUP-FLOW.md`
§17.26). A part's or a share's fingerprint is kept with its set's facts,
on the key and on the plan's set line (`xor`, `slip39`), never in
`What::Written`: a copy's spelling names a copy and carries no
fingerprint, so a share's stays `slip0.1.2`, and the set's fingerprints
are a field appended to its `slip39` line, so every line and note already
written reads back as before.

## 6. An xprv and a hex seed read back (F300)

### 6.1 An extended private key

- **Read** by the strict reader Faraday already has,
  `faraday_bip::xkey::decode_xpriv` (BIP-32's vector 5 rules: checksum, 78
  bytes, the version asked for, a zero parent and child number at depth
  0, a zero pad byte and a scalar in range), inside `faraday-keys`.
- **Shown** on its form as it is typed or scanned in, before it loads: its
  depth, parent fingerprint and child number, and the fingerprint it loads
  as (`faraday_keys::xprv::facts`, read as the load reads it).
- **A master key only.** At depth 0 it loads as a key with no words and
  no seed. At any other depth it is refused, its three facts shown, with
  the line that it is not a master key: Faraday does not guess where in a
  wallet it sits. An origin written before it is taken only where it
  names the key's own fingerprint and no path.
- **Version.** `xprv` on Bitcoin, `tprv` on a test network; the other is
  refused by name, and so are SLIP-132's private spellings (`yprv`,
  `zprv` and their kin).
- **No passphrase.**

### 6.2 A master seed in hex

- **Read** as BIP-32's seed, 16 to 64 bytes: an even count of 32 to 128
  hex digits, either case, spaces ignored. Anything else is refused with
  its length.
- **Typed only.** 64 hex digits are also a
  transaction id or a file's hash, and 32 or 64 may be BIP-39 entropy, so a
  hex seed has no scan kind and Scan never switches to it. It is read only
  where the person chose the hex seed form, and the form's name says it is
  the seed, not the words' entropy.
- **Loads** as a seed loads today (`Keys::add_seed`), so it has the seed's
  forms in Convert. No passphrase.

### 6.3 Where they are taken

Add a key, Convert's From, and every opener of §4.2 that takes every
form. An xprv never goes to the seed sheet: it loads on its form, which
has no passphrase step.

The Inbox finds them in files on a stick as it finds words, SLIP-39 and
codex32 files (`FileKind::KeyLine`): a text file whose whole text is one
xprv (or tprv), or one master seed in hex of a BIP-32 length, is listed as
that form. A scanner reads an xprv (`Route::Line`): Add a key's xprv form
takes it and loads it, and its own Scan is on that form; a scanned hex
code of a hex seed's length is kept as text and never read as a key, so a hex seed is taken only
typed or from a file in Add a key. A listed
file loads only when the person opens it, so a hex file that is a hash is
listed and never loaded by itself.

### 6.4 What a key from an xprv can do

A key loaded from an xprv holds a master key and nothing it was made
from: it signs, derives accounts and is checked like any key, and Convert
offers it its xprv only (`docs/SEED-CONVERSION.md` §1 item 6). In the backup plan it is a
key kept outside the plan, as a key of SLIP-39 shares or a master seed is
(`Seed::shares`), and the plan makes no copies of it (owner, 2026-11-20). A key from a hex seed is a seed key like a codex32 one.

## 7. Tests

What a person would notice, against published vectors where cryptography
is touched:

- each opener offers every form it takes, and nothing more (§4.2);
- a code scanned on Add a key moves to its form, for every form that has
  a scan kind;
- each plan spelling written today reads back as the same copy (§5);
- an xprv: BIP-32's vectors 1 to 3 load and give their published
  fingerprints; every key of vector 5 is refused; a non-master key is
  refused with its depth, parent fingerprint and child number; the wrong
  network's version and a SLIP-132 private spelling are refused;
- a hex seed: BIP-32's vector seeds load and give the published master
  keys; 15 and 65 bytes and an odd digit count are refused; the same key
  checked against an implementation Faraday did not write.
- Electrum seed words: Electrum's own English seed cases load and give
  their published seeds and keys (`docs/INTEROP.md` §5 names them); an
  extension typed in capitals or with accents makes the key its plain
  lower-case spelling makes; a BIP-39 phrase that is no Electrum seed is
  refused on this form; an Electrum key's backup offers its words by hand
  and nothing else, and Convert its master seed hex and xprv alone.

## 8. Electrum seed words

Electrum's own seed scheme, Electrum 2.0 and later. What the scheme
computes (the seed version, the stretch and the paths of its wallets) is
`docs/INTEROP.md` §5, Electrum seed words; this section is the form.

### 8.1 Read

- **Its row.** Named **Electrum seed words**; code 7, the table's eighth
  row, after the hex seed (§1 point 3).
- **Typed** on the word grid of the English list, which is Electrum's
  English list too, at 12 or 13 words; no other list and no other length.
  No BIP-39 checksum is asked: the words are an Electrum seed when their
  seed version is standard's or segwit's, and every other answer is
  refused with its own line (`docs/INTEROP.md` §5). Words that are BIP-39
  words and no Electrum seed are refused here; words that are both are read
  as Electrum's, since the person chose this form.
- **Only Add a key's own Scan takes them.** Electrum shows its words as text, never as
  a code, and a scanned run of words is BIP-39's (§3.3). A scanned run that
  fails its BIP-39 checksum and is an Electrum seed is named so
  (`docs/SCANNING.md` §4.2); Add a key's own Scan opens this form with the
  words in, to be added as typed ones are. The Inbox lists no file as
  this form: a file of words is BIP-39 words.

### 8.2 The extension

- **Its field.** The extension is typed in a passphrase field of kind
  `Electrum` (`docs/KEYS.md` §2), and may be left empty. Each key typed is
  taken unless it is a control character, and there is no most, since
  Electrum sets none.
- **Its normalisation** is Electrum's own (`normalize_text` in Electrum's
  `electrum/mnemonic.py`), the one its words go through too: Unicode NFKD,
  lower case, combining marks removed, each run of whitespace made one
  space and both ends trimmed, and whitespace between two CJK characters
  removed. It is applied once, to the whole text, where the extension
  leaves its field for the stretch inside the key boundary, never key by
  key: a space typed between two words is not yet told from one left at
  the end. The field shows what was typed. So an extension typed in
  capitals or with accents makes the key Electrum makes from it, where a
  BIP-39 passphrase is taken byte for byte as typed.

### 8.3 How it loads

- **Where.** The scheme (the normalisation, the seed version and the
  stretch) is written in `faraday-bip` beside BIP-39 and the aezeed; the
  load is in `faraday-keys`, as a codex32 key's is, so no seed worked out
  from the words leaves the key boundary.
- **The load.** The words and the extension go in; the words are
  stretched with the extension into Electrum's 64-byte seed (a PBKDF2,
  costly work that takes `c: &Compute`), and it loads as a master seed's
  key, with no passphrase after it. The key keeps beside its seed its
  words, its extension as typed and its seed type (standard or segwit, from
  the seed version). The words and the extension are secret, wiped as a
  passphrase is, and leave only as a paper form (`Reveal::PaperForm`), as a
  codex32 key's strings do, and in its vault record (§8.4); the seed type is a public fact of the key,
  which gives its Electrum wallet (`docs/INTEROP.md` §5).
- **Never BIP-39 words.** The key has no BIP-39 words, so nothing offers
  it a writing of them: no SeedQR, no Seed XOR, no word list's other
  spellings, and in Convert only its master seed hex and xprv (§3.4).

### 8.4 What is kept of it

- **In the backup plan** a copy is its words on paper (`ew`, §5; the
  plan's seed is marked Electrum's, `faraday_plan::Seed::electrum`, so no
  SeedQR or file of the words is planned and no passphrase is advised to
  be added), shown on Back up's copy item as a paper form and checked by
  typing them back against the words the key keeps
  (`Keys::electrum_words_match`, which names the first word that
  differs); an extension typed is the plan's passphrase line, as a BIP-39
  key's passphrase is, checked by typing it back against the extension
  the key keeps (`Keys::electrum_extension_matches`), both put through
  Electrum's normalisation first, so a copy in capitals matches.
- **In a vault** it is saved as its master seed (`docs/VAULT.md` §7, a
  `seed` record's `hex`), never as BIP-39 words (one Electrum seed in
  sixteen passes their checksum as another key), with its words beside it
  (`electrum`) and its extension as typed (`extension`) when the person
  keeps the passphrase with the seed, as a BIP-39 key's passphrase is
  kept. Read back, the key has its words, its extension and its seed
  type again. A key whose extension is not kept is saved as its master
  seed alone, since its words without the extension make another seed:
  read back it is a hex seed's key, its words copy and passphrase line
  cannot be checked, Convert offers it a hex seed's targets (codex32
  among them) rather than §8.3's two, and it no longer offers its
  Electrum wallet. A wallet of its saved as a wallet record keeps its
  paths and signs.
