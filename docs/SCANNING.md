# Scanning: what each scanner takes, and the way over

**Kind:** Spec
**Open:** §1's table is next's own, and its last paragraphs name the scanners no feature asks yet (Files' and Tools' Scan a QR code, Restore's seeds card, Add a key's form scans, At a glance's Scan my copy), the two asked wider than this document gives them (What do you have?, the codex32 copy check), and Home's Scan, which takes on next only the kinds `Home`'s row lists (a seed, a wallet description, a PSBT, a GPG public key, filed as `{name}-{fp8}.asc`; an account key while a slot of a wallet being made waits for one) and names every other on its line with the camera on, where §4.2 and §5.4 give each a destination: a master xprv, a Krux code, a share and the kinds that are files, answers or steps do not yet end on Home (F356, §5.4), the seed sheet's It is a Seed XOR part closes the sheet and opens nothing (§6); a seed read at Restore's Scan the description or a key slot's Scan its xpub is carded, and its Add this key loads it at Add a key for the session, where §4.3 and §4.5 put it into the open slot; a read card's Add this key with a stick in is dimmed rather than opening the Pull sheet (F357, §5.2). The rest, the ways over (§5.3) and §6 aside (checked against next), is main's text, not yet checked against next's features: the three products carry only the features already ported (section 09 in `docs/spec/` lists them), and what it cites of main's `faraday-core` resolves at main's frozen commit.

Every scanner in Faraday reads every kind of code, and each scanner
takes only some kinds itself. This document says what each scanner
does with each kind: it takes what it is for, hands everything Faraday
takes elsewhere to the flow that takes it with what was read kept, and
names the rest (§4, §5). Home's
**Scan** is the scanner that takes every kind (`docs/QR.md` §2); every
other scanner sends a kind it does not take to where Home's Scan would
send it.

It extends `docs/QR.md` (§2 Routing, §8 the scanner itself), F75 (a seed
pasted on Faraday Demo, `docs/decisions/F75.md`), DESIGN §4.9 (Scanner),
§4.10 (Secrets) and §4.11 (Records and results), and `docs/FLOWS.md`
(Home, Add a key, the Spend tab).

## 1. The scanners

One scanner sheet (the `faraday-scan` feature, its state in `faraday-scan-part`), opened for a
purpose (`ScanFor` in `app/kernel/faraday-kernel/src/handle.rs`) by the feature that asks; what
each purpose takes is `faraday_scan_part::asked`, which secrets it names `secrets_of`, which
reads wait for the stick to be out `loads_a_key`, and the scan answers along the path its ask
came up, to that feature alone, which takes the answer in its own update. This table is the
binding list: every `ScanFor` and the feature that asks it.

| `ScanFor` | Asked by (feature: button) | Takes | Title | Ways in under the picture |
|---|---|---|---|---|
| `Any` | the Spend tab's **Scan it** and What do you have?'s **Scan the QR codes you have** (`faraday-spend-backup`) | every kind, to §4.2's destination | "Scan a QR code" | Paste (desktop only), Cancel |
| `Description` | What do you have?'s **Scan the descriptor**, where it asks for the wallet's description (`faraday-spend-backup`) | as `Any` | "Scan the descriptor" | Paste (desktop only), Cancel |
| `Home` | Home's **Scan**, the sidebar's and the rail's (`faraday-device`) | a seed's words, a SeedQR and a CompactSeedQR (its bytes kept as read, as at every scan that loads a seed: `Key`, `AddKey`, `Any`, `Home`), to the seed sheet (§6), whose choice the sheet adds itself behind Add a key's gates (the self-test passed, no stick in), and Home with the key's row marked; a wallet description, loaded as a wallet (its confirmation sheet first where the wallet has several keys; a wallet held already is not loaded twice), and Home with its row marked; a PSBT, filed, or added to the signatures where it is another device's copy of the spend under way, and Home with its Waiting row or the spend's wallet row marked (F356, §5.4); every other kind named on the line, "{kind} · not used here", the camera staying on | "Scan a QR code" | Paste (desktop), Cancel |
| `HomeForSlot` | Home's **Scan** while a slot of the wallet being made waits for a cosigner's key (`faraday-device`) | as `Home`, and an account key: it is filed and fills the slot left for later, else the first empty one, never one an open vault's key is loading for or a key is being made for (where no other waits the key stays in Files and the toast says so), and Make a new wallet opens with a toast naming the file and the key's number; one the slot cannot take stays in Files and the toast says why. A wallet description that holds the one key the slot can take goes there too; any other is loaded as a wallet, as `Home` | "Scan a QR code" | Paste (desktop), Cancel |
| `File` | nothing asks it | every kind that is no secret | "Scan what you have" | Paste (desktop), Cancel |
| `Psbt` | Decode a transaction's **Scan** (`faraday-decode`); Spend's **Scan a copy** (`faraday-spend`); the Spend tab's **Scan the PSBT** (`faraday-spend-backup`) | a PSBT | "Scan the PSBT" | Paste (desktop), Cancel |
| `CheckSent`, `CheckReturned` | Check a signer's **Scan** on the Sent and the Returned card (`faraday-decode`) | a PSBT or a finished transaction | "Scan the PSBT sent", "Scan the PSBT returned" | Paste (desktop), Cancel |
| `Key` | New key's Start, **Scan a SeedQR** (`faraday-keygen`); a wallet's **Scan a key** (`faraday-wallets`); My seed makes my wallet's and Check a multisig setup's Seed card **Scan** (`faraday-seed-checks`) | what a seed form routes (`Kind::route`) | "Scan a SeedQR" | Type the words instead, Paste (desktop), Cancel |
| `WalletKey` | Sign a transaction's **Scan a key** (`faraday-spend`), short of a key of a loaded wallet | as `Key`, but a Krux code, which is carded; its **Open** asks the passphrase, and what it holds goes to this wallet as if read here | "Scan a key for {wallet}", a line per key not here | Type the words instead, Paste (desktop), Cancel |
| `AddKey` | Add a key's **Scan a SeedQR** (`faraday-add-key`) | as `Key`, and Electrum's seed words | "Scan a SeedQR" | Type the words instead, Paste (desktop), Cancel |
| `Wallet` | Restore's **Scan it** (`faraday-restore`) | a wallet description, split sheets, an account key | "Scan the descriptor" | Paste (desktop), Cancel |
| `SlotKey(n)` | Make a new wallet's **Scan its xpub** on key slot `n`, whose answer goes to that slot alone (`faraday-create`) | an account key or a wallet description; a seed's words, a SeedQR and a CompactSeedQR, to the seed sheet, whose key fills the slot; a codex32 string or a SLIP-39 share, to Add a key's form with it in, whose key fills the slot; a Krux code, to its passphrase sheet, whose seed goes to the seed sheet for the slot. A slot filled meanwhile keeps its key and the card says so. A secret of any other kind is named and the camera stays on; with a stick in, a kind that loads a key says the stick's line | "Scan Key {n}'s xpub" | Paste (desktop), Cancel |
| `Xpub(n)` | Restore's **Scan** on key slot `n` (`faraday-restore`) | an account key or a wallet description | "Scan Key {n}'s xpub" | Paste (desktop), Cancel |
| `Cosigner` | nothing asks it | an account key | "Scan a cosigner's key" | Paste (desktop), Cancel |
| `Address` | Check an address's **Scan** (`faraday-addresses`) | every kind that is no secret | "Scan an address" | Paste (desktop), Cancel |
| `Message` | Sign a message's **Scan** (`faraday-messages`) | plain text, as the message | "Scan the message" | Paste (desktop), Cancel |
| `CheckMessage` | Check a message's **Scan** (`faraday-messages`) | a signed message or plain text | "Scan the message" | Paste (desktop), Cancel |
| `ToolText` | Convert an xpub's, Descriptor checksum's and Miniscript's **Scan** (`faraday-calculators`) | every kind that is no secret, judged by the tool as typed text | "Scan the text" | Paste (desktop), Cancel |
| `Invoice` | Decode a Lightning invoice's **Scan** (`faraday-lightning`) | a Lightning invoice or offer | "Scan a QR code" | Paste (desktop), Cancel |
| `Krux` | **Scan a Krux code** on the Krux tool (`faraday-krux`) and on the Krux code form of My seed makes my wallet's and Check a multisig setup's Seed card (`faraday-seed-checks`) | a Krux encrypted code | "Scan a Krux code" | Cancel |
| `Sweep` | the Sweep sheet's **Scan** (`faraday-seeds`) | a WIF private key, then the sweep's PSBT | "Sweep a private key" | Paste (desktop), Cancel |
| `Entries` | Codes' **Scan a setup code** (`faraday-vaults`) | a TOTP setup code, vault entries | "Scan a setup code" | Cancel |
| `Paperkey` | a GPG restore's **Scan the paperkey** (`faraday-backup-flow`) | every code, to the restore to check | "Scan the paperkey" | Cancel |
| `GpgPublic` | Restore a GPG key's **Scan the public key** (`faraday-gpg`) | a GPG file: a public key is filed as `{name}-{fp8}.asc` and its restore opened, or the sheet comes back saying why it is not restored; any other code is named on the line, the camera on | "Scan the public key" | Paste (desktop), Cancel |
| `CheckCopy` | Back up's copy item **Scan my copy** and its Krux code item's **Scan** (`faraday-backup`), and a key's details' **Scan my copy** (the device) | every kind, compared, never loaded; a code that is no text kept as its bytes | "Scan your copy" | Cancel |
| `CheckSeedQr { compact }` | Convert a seed's **Check my copy** on a SeedQR or CompactSeedQR result (`faraday-convert`) | the form of code the result is, compared, never loaded (a CompactSeedQR kept as its bytes); every other kind, the other SeedQR form among them, named on the line, "{kind} · not used here", the camera staying on | "Scan your copy" | Cancel |
| `Text` | a codex32 item's **Scan my copy** (`faraday-backup`) | every kind, compared as text, never loaded | "Scan your copy" | Cancel |
| `OtsHeader` | Check a timestamp's **Scan** on the block header (`faraday-ots-check`) | text or bytes no other kind takes: its 80 bytes, kept as read, or their hex | "Scan a block header" | Paste (desktop), Cancel |
| `OtsFileHash` | Check a timestamp's **Scan** on the file's hash (`faraday-ots-check`) | text no other kind takes: 64 hex characters | "Scan the file's SHA-256" | Paste (desktop), Cancel |
| `MultisigSetup` | Check a multisig setup's Setup card **Scan** (`faraday-seed-checks`) | a wallet description: a descriptor, a policy or a setup file | "Scan the wallet's setup" | Paste (desktop), Cancel |
| `SeedCompare` | My seed makes my wallet's **Compare with the wallet app's** (`faraday-seed-checks`) | every kind that is no secret: a key, an address or a wallet, judged by the compare | "Scan a QR code" | Paste (desktop), Cancel |

Scanners `main` had that no feature on next asks yet: Files' and Tools' **Scan a QR code**
(Tools' press is dropped); Restore's seeds card's **Scan** (`Cosigner`); Add a key's **Scan a QR code** on the
codex32, SLIP-39 and Seed XOR forms (`main`'s `KeyPart`); At a glance's **Scan my copy**;
and Transfer's **Scan with
the camera** on Faraday Demo (`main`'s `Transfer`). Asked wider than this document gives them:
What do you have?
asks `Any` where `main`'s `Intake` kept the camera on; the codex32 item's **Scan my copy** asks
`Text` where `CheckCopy` would serve.

A `CheckSent`, `CheckReturned`, `Message`, `CheckMessage`, `ToolText`, `Invoice`, `Sweep`,
`SeedCompare`, `OtsHeader`, `OtsFileHash` or `MultisigSetup` scan files nothing, and a scan for a
copy (`CheckCopy`, `CheckSeedQr`, `Text`) compares and never loads, but Back up's every **Scan my copy** (the codex32 strings', the
SeedQR's and the Krux code's) opens the Pull sheet with a stick in, as `main`'s did
(`faraday_backup::waits_for_the_stick`).

Ways in that are not the camera: Paste on Faraday Demo
(`Faraday::pasted`, routed as a scan after `pasted_secret`); a PNG on a
stick, read at a stick visit or Import (`Faraday::qr_read`: a SeedQR
copied in as `{stem}-words.txt` and loaded when the stick is removed,
except a CompactSeedQR whose 16 or 32 bytes are also valid UTF-8 text, which
asks first, one sheet for each such picture, **Load as a key** or **Leave as
a file** (the picture stays a file and nothing loads),
anything else routed as the `Files` scanner routes it, with no sheet). A
file dropped on Faraday Demo's window goes to Transfer's Send, never to a
scanner. The device has no clipboard and no file picker.

The scanners that load a key open only with no stick in, and a stick
plugged in while the camera is on is held back until it is off
(`docs/QR.md` §2), whether the disk process has listed it or the kernel
only shows storage attached: the scanner is never replaced, and pulling
the stick leaves the scan as it was. Once the scan ends, a
process that is not clean is asked to lock first.

## 2. The kinds

What a code can be, in the order the classifier (§4.6) tells them
apart, and whether it is a secret (DESIGN §4.10, Mask policy). Which key
form each seed kind is, whole or a part, is to be read from the registry
of key forms (`docs/KEY-FORMS.md` §3.3), not listed by each scanner.

| Kind | Read as | Secret |
|---|---|---|
| A seed's words | 12 to 24 English BIP-39 words, checksum holding (`faraday_intake::seed_in_code`) | yes |
| SeedQR | 48 or 96 digits | yes |
| CompactSeedQR | 16 or 32 bytes that no text kind takes, valid UTF-8 or not, as SeedSigner and Krux read them (`faraday_codec::classify::is_compact_seedqr`, the one rule the classifier and the seed readers share, asked through `faraday_intake::compact_seedqr`, which also says whether the bytes are text); 16 or 32 bytes of text that is an address, a descriptor, another kind above or an `otpauth://` or `title:` entry stay text | yes |
| Words that fail their checksum | 12 to 24 words of a BIP-39 list, checksum failing, that are no kind below: a mistyped seed | yes |
| Electrum seed words | 12 words of the English list whose BIP-39 checksum fails and that are a standard or segwit Electrum seed by its seed version (`faraday_bip::electrum::seed_type`) | yes |
| LND aezeed | 24 words of the English list whose BIP-39 checksum fails and whose own version byte and CRC-32C hold | yes |
| Krux encrypted code (§2) | not filed. On a scanner for anything (the `Files` purpose) the read card shows its header and offers **Open**, which asks its passphrase on its own sheet, and **Not encrypted**, which treats it as the unknown code it may be. The seed it holds goes where a SeedQR read by that scanner goes: Restore's slots and Create's key slot take it, a wallet's Scan a key matches it to a missing key, What do you have? takes it into the intake, and Home's Scan and Add a key's Scan a SeedQR take it to the seed sheet. The `Kef` scanner (**Scan a Krux code**) takes only a Krux code: the camera closes and the sheet asks the passphrase, and anything else is named on the scanner ("That is not a Krux code"), which stays on |
| Seed XOR part | a valid BIP-39 mnemonic; nothing tells it from a whole seed | yes |
| codex32 secret | a codex32 string with share index `s` | yes |
| codex32 share | a codex32 string with another index | yes |
| SLIP-39 share | a SLIP-39 mnemonic | yes |
| `ur:crypto-seed`, a private `crypto-hdkey` | the UR registry | yes |
| Extended private key | `xprv` and its SLIP-132 and testnet forms, with or without an origin | yes |
| WIF private key | `5…`, `K…`, `L…`, `c…`, `9…` with a checksum | yes |
| Nostr secret key | `nsec1…` | yes |
| Silent payments spend key | BIP-392's `spspend1q…` (`tspspend1q…`), alone or in `sp()` (`faraday_intake::secret_text`) | yes |
| GPG paperkey | paperkey's base16 lines with a first line numbered 1, or its raw form (`faraday_keys::gpg::is_paperkey`) | yes |
| TOTP setup code | `otpauth://` URI | yes (its `secret=`) |
| Vault entries | `field: value` lines, several `otpauth://` URIs | yes |
| PSBT | binary, base64, `ur:crypto-psbt`, `ur:psbt`, BBQr `P` | no |
| Finished transaction | raw hex, BBQr `T` | no |
| Wallet description | descriptor, BIP-388 policy, Coldcard and Electrum files, multisig config, BSMS (BIP-129), `ur:crypto-output` | no |
| Split sheets of a wallet | a multisig config with keys left off | no |
| Account key | `[fp/path]xpub`, SLIP-132, `ur:crypto-account`, `ur:crypto-hdkey` | no |
| Address | an address, a `bitcoin:` URI (BIP-21), a silent payment address | no |
| Signed message | address, signature and text | no |
| GPG public key | ASCII armour | no |
| Faraday file envelope | `faraday-file-v1`, any of the above as a file | as its contents |
| Labels | BIP-329 JSON lines | no |
| Lightning invoice or offer, web address | `ln…` (also with a `lightning:` prefix; an offer is `lno1…`, an invoice request `lnr1…`), `https://…` | no |
| Krux encrypted code | the last arm: text in Krux's forms or raw bytes that parse as a KEF envelope (`docs/KEF.md` §8); raw 16 or 32 bytes stay a CompactSeedQR | no (it is opened by a passphrase) |
| Text | anything else printable | may be (recovery codes) |
| Not readable | bytes that are none of these | — |

A UR, BBQr or numbered-parts transfer is read part by part ("UR: 5 of 9
· missing 2, 7") and the whole is then one of the kinds above.

## 4. What each scanner does with each kind

### 4.1 The rule

Every scanner reads every kind (one classifier, §4.6), and does one of
three things with what it read:

- **Takes** it: the kinds the scanner is for.
- **Hands it over**: a kind Faraday takes, but elsewhere. The scanner
  shows the read card (§5) with the way over to the flow that takes it,
  and that flow receives what was read: nothing is scanned twice.
- **Names** it: a kind Faraday takes nowhere, or one this scanner must
  never pass on. The read card names it, with **Scan again** and
  **Cancel** only.

Never, from any scanner: a secret filed in Files or the Inbox, shown, put in a note or a vault entry other than its own kind's; a
copy check loading what it compares.

### 4.2 Where each kind goes

The destination of each kind, the same from every scanner that hands
it over. Home's Scan takes every kind and ends on Home with what it
brought marked, after any step the code needs and any answer it gives
(F356, §5.4); the ways over below are the other scanners' read card.

| Kind | Destination, and the way over's label |
|---|---|
| Seed (words, SeedQR, CompactSeedQR, codex32 secret) | the seed sheet (§6); inside a flow with a slot waiting for a key (Restore's slots, Create's key slot, a wallet's missing key), that slot. **Add this key** |
| codex32 share | Add a key's codex32 form with the string in. **Add this share** |
| SLIP-39 share | Add a key's SLIP-39 form with the share in. **Add this share** |
| Seed XOR part | the seed sheet, which offers **It is a Seed XOR part** (§6) |
| Words that fail their checksum | an LND aezeed (its own checksum holds): Lightning, the aezeed typed. **Use in Lightning**. Anything else: named |
| Electrum seed words | Add a key's own Scan: Add a key's Electrum seed words form with the words in (`docs/KEY-FORMS.md` §8.1). Every other scanner: named ("Those are Electrum seed words. Add a key takes them, as Electrum seed words") |
| WIF private key | the Sweep sheet (`docs/INTEROP.md` §5, Sweeping a private key, F171). **Sweep a private key** |
| Extended private key (xprv, tprv) | Add a key's xprv form with the key in, which loads it when it is a master key (depth 0) and refuses any other by name as the typed form does (its depth, parent fingerprint and child number; no guessed origin). Home's Scan takes it there at once; with a stick in it says to remove the stick, as for a seed, and on the Seed check the card has no way to load it; the other scanners show the read card, whose way is **Add this key**. A scanned code of hex digits is kept as text on every scanner (Home's, Files', the read card's **Keep in Files**) and never read as a key, since it may as well be a txid or a file hash; a hex seed is taken only typed or from a file in Add a key |
| `ur:crypto-seed`, private `hdkey`, Nostr secret key, silent payments spend key | named |
| GPG paperkey | a GPG restore's Scan the paperkey only, which needs its public key first; every other scanner names it ("That is a paperkey. Restore a GPG key takes it at Type the paperkey, not Files") and files nothing (F167) |
| TOTP setup code | a new entry's form in the open vault, filled, as the TOTP scanner fills it. **Add to {vault}**; with a vault in Files but none open, **Unlock {vault}**, the code carried through the unlock and the form opened filled once it is; with no vault at all, **Make a vault**, and the code is not kept: the card says "Not kept · scan it again once the vault is open", and the code is wiped at the press (§4.5) |
| Vault entries | added to the open vault. **Add to {vault}**; the same **Unlock {vault}** and **Make a vault** cases as a TOTP setup code |
| PSBT | filed, then the spend (`StartSpend`) at once: its review opens, with no card between. One of the spend under way: **Add to the signatures** |
| Finished transaction | filed, then Decode. **Decode it** |
| Wallet description | filed, then loaded. **Load the wallet**; in Restore, its description |
| Split sheets | filed, then Restore's description. **Restore the wallet** |
| Account key | Create's or Restore's slot waiting for one; else filed. **Make a wallet with it** (Create a wallet opens); Files' row for the key offers the same |
| Address, BIP-21, silent payment address | **Is this address mine?**: on the address check's own scanner (Home's Scan, Tools' Check an address) the result card (`docs/DESIGN.md` §5, Check an address: the wallet or key account, the place, the path or each cosigner's, the whole address in groups of four, or on a miss the address and how far it looked); on any other scanner the address is named and its way over is **Check the address**; where the sidebar's Scan stands in the session pane (`docs/WORKSPACE.md` §4) the pane's card shows the address whole first, with **Check this address**, which opens that result, **Scan another** and **Close**; a find in a key's account ends with **Make a wallet**, then **Open the wallet**; with nothing loaded the line is "Load a key or a wallet first"; a `bitcoin:` link is read to BIP 21 first (`core/faraday-codec/src/bip21.rs`), and one with a `req-` parameter or one not well formed says so instead; on a miss the card's ways are **Look further** to each depth past what was looked at, and **Stop** while it looks (`docs/QR.md` §2) |
| Signed message | filed, then Check a message. **Check the signature** |
| GPG public key, Faraday file envelope | filed (an envelope under its own name, then as its contents). A GPG public key Faraday can restore from: **Restore from its paperkey** (Restore a GPG key opens on it); an envelope: **Keep in Files** |
| Text | the card shows it masked (§4.10), with **Save as a note** in the open vault, **Sign this message** while Sign a message offers a wallet (Sign a message opens with the text as the message) and **Keep in Files** |
| Lightning invoice or offer | not filed. **Decode it** opens Decode a Lightning invoice on the text, read at once |
| Labels, web address | named |
| Not readable | named |

### 4.3 Each scanner

| Scanner | Takes | Hands over | Names |
|---|---|---|---|
| Home's Scan | every kind, to §4.2's destination (an xprv to Add a key's xprv form) | — | as §4.2; a GPG public key is filed as `{name}-{fp8}.asc` (`scanned-N.asc` where it does not read as a certificate), a file in the envelope under its own name |
| Files, Tools' Scan a QR code | as Home's | — | as §4.2 |
| Tools' Check an address, Sign, Decode | as Home's, titled for what they ask (§7.1) | — | as §4.2 |
| Restore's Scan it and Scan descriptor | a wallet description, split sheets; a seed into the first slot with no seed (after the seed sheet); a codex32 secret or a codex32 or SLIP-39 share, to its form opened with it in, the rest added there and the key it makes into that slot; an account key into its slot | every other kind Faraday takes | as §4.2 |
| Create's Scan its xpub | an account key or a descriptor of one key, into the slot; a seed into the slot, as the slot's key (after the seed sheet); a codex32 secret or a codex32 or SLIP-39 share, to its form opened with it in, the rest added there and the key it makes into the slot | every other kind | as §4.2 |
| Restore's seeds card's Scan | an account key into the box | every other kind | as §4.2 |
| Spend's Scan a copy; the Spend tab's Scan it and Scan the PSBT | a PSBT of the spend | every other kind | as §4.2 |
| Add a key's Scan a SeedQR | a seed; a codex32 secret, loaded; a codex32 or SLIP-39 share, to its form; a master xprv shows the read card, whose **Add this key** loads it on the xprv form | every other kind | as §4.2 |
| The xprv form's Scan | a master xprv, loaded, the camera closing | every other kind; a key that is not a master key or is the other network's is named as the form names it, on the scanner, which stays on | as §4.2 |
| A form's Scan (codex32, SLIP-39, Seed XOR) | its own form's part; the other share form's, switching to that form with it in; a seed, to the seed sheet; a Krux encrypted code, the camera closing and the Krux sheet asking its passphrase | every other kind | as §4.2; a string that starts as its form's does keeps the parser's line ("Not a codex32 string: …") |
| A wallet's Scan a key | a seed or a codex32 secret, matched to the wallet's missing keys; a codex32 or SLIP-39 share, to its form opened for the wallet (`EntryWallet`), back to the wallet once the key is whole | every other kind | as §4.2 |
| What do you have? | a seed, shares, a description, split sheets, an account key, a PSBT | none: the camera stays on and the intake is not left | every other kind on its line, as in §5.5; a secret is not filed |
| TOTP | a TOTP setup code, vault entries | a seed, a share, a PSBT, a wallet description, a signed message | as §4.2 |
| Sign a message's Scan, on the Message step | plain text, as the message, never filed | none | every secret kind and every other kind of code on the line, "{kind} · not used here" (16 or 32 bytes of valid UTF-8 that no other kind takes are plain text and the message, unless they are a private key as text); nothing is kept; a code in parts is put together first and what it makes is judged the same way |
| Convert an xpub's, Descriptor checksum's and Miniscript's Scan | plain text, a wallet description or an account key, put in the field and read as typed text is; never filed | none | every secret kind and every other kind of code on the line, "{kind} · not used here"; nothing is put in the field; a code in parts is put together first and what it makes is judged the same way |
| Copy checks | the copy, compared, never loaded | none | every other kind on the line; a SeedQR of another seed: "This is another seed's SeedQR" |
| Convert a seed's Check my copy | the result's form of SeedQR, compared, never loaded: the camera closes and the result says "Your copy matches", the first word that differs ("Word {n} differs from the seed") or "This is another seed's SeedQR", Check my copy offered again | none | every other kind, the other SeedQR form among them, "{kind} · not used here", the camera staying on |
| Transfer's Receive | every kind, into Downloads (F129 for a secret) | none | — |
| Restore a GPG key's Scan the public key | a GPG public key, filed as `{name}-{fp8}.asc` and its restore opened (one not restored here filed, the sheet back saying why); a code in parts gathered first, as Home's | none | a seed, a private key, a paperkey or another secret, by the line Home's Scan names it with, nothing filed; every other kind: "Not a public key Faraday reads", nothing filed |
| A GPG restore's Scan the paperkey | a paperkey's base16 lines or raw form, into the restore's lines, all at once | none: a paperkey is a secret read only here | a paperkey with a line that does not hold: the line's refusal ("CRC on line {n} does not match"); every other kind: "Not a paperkey"; with a stick in, the line asking for it to be removed; nothing filed or kept |

Tools' Check an address will take the same three further ways in beside
Scan, none a scanner: an address typed on the address keyboard, pasted on
Faraday Demo, and read from a text file in Files, a `bitcoin:` link in
any of them read as a scanned one is. Typed, pasted and file text go
through the pasted-text classifier (§4.6), then to the same
address check, first-100 search and **Look further** as a scanned
address; a secret is refused as Paste refuses it, a kind that is not an
address is named, and a file of several addresses lists each with its
place. The screen, the refusals and the fuzz targets are DESIGN §5's
Check, "Check an address".

Every scanner's seed branch reads the kind's form (`Kind::form`, through
`Kind::route`; `docs/KEY-FORMS.md` §3.3): the read card, Restore's and
Create's slots, Add a key's Scan a SeedQR, Home's and Files' Scan, What do
you have? and a wallet's Scan a key. A whole words or codex32 key loads, a
codex32 or SLIP-39 share goes to its form, a Krux code to its sheet, and a
kind that is no form keeps its row in §4.2. Each scanner's own decoding of
the secret (a mnemonic's checksum, a codex32 parse, a SeedQR's digits) stays
its own; only the choice of which form a code is comes from the table.

A Krux encrypted code read by a scanner a flow opened for a seed (Restore's and Create's slots,
a wallet's Scan a key, What do you have?) is opened by its passphrase on its own sheet; the seed
it holds then goes where a SeedQR read by that scanner goes, with the code's id on the seed
sheet where there is one (`docs/KEF.md` §6). Read by Home's Scan or Add a key's Scan a SeedQR, it
goes to the seed sheet. Read by a form's own Scan (codex32, SLIP-39, Seed XOR), the
camera closes and the sheet asks the passphrase, as the Krux scanner's does. What it holds
that is no seed and no note goes where its kind goes for the page that asked (a share or a
codex32 string to its form, an extended private key to Add a key's form of its kind, a wallet
description and a PSBT as Home's Scan takes them, an address to Check an address). Any other
public kind (an account key, a GPG public key, a signed message, an invoice) is filed and said by
its name; Files opens, but over a spend and Spend from a backup, which stay on show. On a key slot's
Scan a cosigner's key goes to that slot. A public kind with a secret beside it (an account key over a
seed's words or an `nsec1` key, a link over an armoured private key) goes nowhere and is named as not
taken; a file sent in Faraday's envelope is filed as it was sent. An aezeed, and a code still sealed (past the
depth, or after **Not encrypted**, read as an unknown code), stand as the read card in the
sheet's place, with the ways over any scanner's card has; any other kind with no place there
is named as not taken, on the sheet ("A private key is not taken here.", `docs/KEF.md` §6), as is
an account key opened from What do you have?.

A PNG read from a stick routes as Home's Scan does, without the card:
what has a destination is filed or loaded as the visit's rules say, and
a secret it may not file is named in the visit's log.

### 4.5 A secret read at a scanner that asked for something else

The owner's question (2026-10-29): what a scanner that asked for one
thing, say "Scan the PSBT" in a spend, shows when a TOTP setup code or
a SeedQR is read there. The same holds at every typed scanner (§7.1)
and at Add a key's, a form's and the TOTP scanner for a kind they do
not take.

- **A TOTP setup code.** The camera goes off and the read card shows
  "Read · A TOTP setup code" with the warning glyph, and the fact
  "{issuer} · {account}" from the code's label; never its `secret=`, and
  nothing is filed. The way over: with a vault open, **Add to {vault}**
  (the new entry's form, filled); with a vault in Files but none open,
  **Unlock {vault}**, the code carried through the unlock, the form
  filled once it opens; with no vault, **Make a vault**, with the line
  "Not kept · scan it again once the vault is open", the code wiped at
  the press and Create a vault opened empty of it.
- **A SeedQR** (or a CompactSeedQR, a seed's words, a codex32 secret).
  The card shows "Read · A SeedQR" with the warning glyph and the fact
  "Key {fp}", the key's fingerprint without a passphrase; never a word.
  The way over is **Add this key**, which opens the seed sheet (§6);
  with a stick in its press opens the Pull sheet (F357 point 2), and the
  stick is held back while the card holds the code. Where the flow on
  screen has a slot for a key (Restore, Create, a wallet's missing key),
  the seed goes to that slot instead (§4.3).
- **A share** (codex32 or SLIP-39): "Read · A codex32 share", the fact
  "Share {index} of {id} · {k} needed", **Add this share**, to its form;
  the same stick gate.
- In every case **Scan again** wipes the code and turns the camera back
  on in the same scanner, with its title, so the person carries on with
  the PSBT; **Cancel** wipes it and closes the scanner onto the page it
  was opened from, the spend where it was. The way over leaves the
  spend in progress (F41): Home's lead tile, "Carry on the spend", takes
  the person back.

| Read at | A TOTP setup code | A SeedQR, words, CompactSeedQR, codex32 secret | A codex32 or SLIP-39 share |
|---|---|---|---|
| Home's Scan, Files, Tools' Scan a QR code | straight to the vault's form (no card) with a vault open; else the card: **Unlock {vault}** or **Make a vault** (not kept) | straight to the seed sheet | straight to its form |
| A typed `Files` scanner: Scan the PSBT, Scan a transaction, Scan an address | card: **Add to {vault}**, **Unlock {vault}** or **Make a vault** (not kept); Scan again, Cancel | card: **Add this key** to the seed sheet, behind the stick gate; Scan again, Cancel | card: **Add this share**; Scan again, Cancel |
| Restore's Scan the description, Create's Scan Key {n}'s xpub | card, as above | taken into the flow's slot, after the seed sheet | taken, to its form with it in, the rest added there and the key into the slot |
| Add a key's Scan a SeedQR | card, as above | taken | taken, to its form |
| A form's Scan a share | card, as above | to the seed sheet | taken; the other kind's switches form |
| A wallet's Scan a key | card, as above | taken, matched to the wallet's keys | taken, to its form for the wallet |
| What do you have? | line "A TOTP setup code · not used here"; not filed; the camera stays on | taken | taken |
| The TOTP scanner | taken | card: **Add this key** | card: **Add this share** |
| The copy checks | line "Not a SeedQR" / "Not a codex32 string" | compared, never loaded | codex32 check: compared |

### 4.6 One classifier

One classifier (`scan_read`: `secret_kind` for a secret on the one
code read, `public_kind` for anything else once a transfer in parts is
whole) reads a code once and says what it is, and every scanner, Paste
and a PNG's codes go through it, so the camera and Paste name and take
the same things. The read card's facts are worked out once, at the
read (§5.2). It costs what its parsers cost (a mnemonic's checksum, a
PSBT read, a wallet read) and says so in its first line.

A vault file, a list of entries, a KEF envelope and a UR are each
recognised in one place, `faraday-codec`'s classifier (`classify`,
`vault_file`, `ur`, `kef`), and every other crate calls that
definition. Four still have a reading of their own, since each gives
another verdict for some input: the raw transaction (`faraday-qr`'s
`transaction_hex` takes a transaction with no inputs, which
`wallet.rs`'s reader refuses, and refuses one under 120 hex digits),
the address and silent-address kinds in `scan_read::text_kind` (a
prefix test, so an address with a bad checksum is still an address),
`faraday-intake`'s `is_older_kdbx` (forwarding to the codec's) and its
`is_otpauth_migration` (trimming Unicode space where the codec trims
ASCII).

## 5. The read card

### 5.1 Where it shows

In the scanner sheet, in place of the camera's picture, when a code is
read that the scanner hands over or names, and on Home's Scan after
every read whose destination is a press away (§5.4). The camera turns
off while it shows; **Scan again** turns it back on. A stick plugged in
while a card holds a secret is held back, as it is while the camera is
on, until the card is gone. With a stick in, **Scan again** on a card
that holds a secret asks for Lock; pulling the stick while that ask is
up closes it and turns the camera on, as with no stick in (nothing is
handed out and the secret stays held until Lock).
A scan of something else pressed over that ask ends it: the card is wiped
at the press and the waiting Scan again dropped.

Checked against Material 3's Dialogs (a basic dialog: headline,
supporting text, actions; "purposefully interruptive, so they should be
used sparingly") and Snackbar ("shouldn't interrupt", gone after a
timeout or a press elsewhere), in Material's component docs for
Android, and against Common buttons for the emphasis of each action.
The card is the scanner sheet changed in place, not a dialog stacked
over it: the choice was made by scanning, and a second modal surface
would ask the person to answer twice. A snackbar's one action is gone
after `TOAST_SHOW_MS`, too short to read a way over, and would leave a
secret held for its life.

### 5.2 What it holds

Under the sheet's title (unchanged, so the person sees which scanner
they are in):

- **Read**: a fact (§4.11, `kv`), its value the kind in body large:
  "A transaction to sign", "A codex32 share", "A TOTP setup code".
- One or two facts that say which one it is, worked out when the code
  was read and kept with the card (drawing reads them): a seed's key
  "Key 73c5da0a" (the fingerprint without a passphrase, as the seed
  sheet shows it); a share's "Share C of NAME · 2 needed"; a TOTP code's
  "Example · account 1"; a PSBT's "2 inputs · Savings" (its
  wallet when one loaded spends it); a wallet description's shape "2 of
  3 · P2WSH"; an account key's "73c5da0a · m/48h/1h/0h/2h"; an address's
  result card (§5.4); text masked behind its eye (§4.10).
- Nothing of a secret's value. A secret kind carries the warning
  glyph in `WARN` beside its kind (DESIGN §4.11, Warning).

At its foot (DESIGN §4.13): the way over, filled, at the end; **Scan
again**, a text button, at the start; **Cancel** beside it. A named
kind has no way over. A way over that cannot be taken now is dimmed
with the line under it that says what would allow it (DESIGN §4.11,
Dimmed); a stick in is not such a case: **Add this key** and **Add this
share** stay live and open the Pull sheet (F357 point 2).

### 5.3 What it keeps

The code read, held in `Zeroizing` memory on the card's state, handed
to the destination at the press and wiped there, as the destination
wipes what it takes. **Scan again**, **Cancel**, a press beside
the sheet, the Back key, a lock and the idle lock wipe it. Nothing on
the card is filed until the way over is pressed; **Keep in Files**
files a public kind.

What the ways depend on is asked as the card is made: the vault open and the first vault file held
are the session's to say, and whether a PSBT is of the spend under way, the wallet it spends from and whether Sign a
message has a wallet to offer come from the device (`faraday_scan::Beside`). Each
way names the very vault or file it is for, and each has its route in the device
(`app/composites/faraday-device/src/ways.rs`), which the compiler holds complete. A public kind's
way files the code, then opens the flow on that file as Files' own offer does. **Sign this message**
signs the code's own bytes, white space at its ends kept; a code whose bytes are no text has no such
way.

The card goes only once what it holds was taken. The flow a way leads to is asked first: where it
cannot take the code as it stands (something is typed there, a key is being added, the vault is
open to read only or has no room for every entry, another vault's Unlock is in use), it says why,
nothing it holds changes, and the card stays up with the code for another try.

A way over from inside a flow leaves the flow in progress (F41): its
lead tile and Flows in progress carry it back.

The code goes on past the card only into the page the way over opens
and only for as long as that page is open: the seed sheet, a form, a
vault's new entry form, and **Unlock {vault}**'s page, after which the
form opens filled. A lock, the idle lock, Back or Cancel there wipe it.
**Make a vault** carries nothing: making a vault is a flow of several
steps (`docs/FLOWS.md`, Vaults), and a secret held through it would
outlive the card by minutes, so the code is wiped at the press and the
card says so first (§4.5).

### 5.4 After Home's Scan

Every scan from Home ends on Home with what it brought marked in the session pane (F356; the
mark is `docs/SESSION-PANE.md` §1's). What comes into the session (a key after the seed sheet, a
master xprv, a wallet description loaded as a wallet, a PSBT filed with Sign, any other kind filed
among the files Faraday holds) lands on Home with its row marked "Just scanned"; the row's press
opens its details, which offer what §4.2's way over offered. A code that needs one more thing
first (the seed sheet's choice and passphrase, a Krux code's passphrase, a share's form until the
key is whole) has that step, then the landing. An answer (an address, a signed message, a finished
transaction, a Lightning invoice) shows as §4.2 gives it, and its Done lands on Home, what was
filed on the way marked. A TOTP setup code and vault entries go into a vault and a private key
into Sweep, ending where those end. So Home's Scan shows no card with a way over: §4.2's PSBT row
("its review opens at once") and the card a press away hold for the other scanners only. A kind
Home's Scan does not take is named on its line, the camera on. A wallet description that does
not load (another network's, say), or that the session refuses at its confirmation sheet's hold,
is said on the scanner's line, "Not loaded: {why}", the scan open again with the camera on for
what it was asked, a waiting slot's key included, and nothing landed (F356 point 9).

Built for a seed (words, SeedQR, CompactSeedQR: the seed sheet adds the key and the scan lands on
it), a wallet description (`faraday-files-area`'s loader reads it with no file behind it, holds
it back for its confirmation sheet where the session asks for one, and lands on the wallet the
session answers, a wallet already held included) and a PSBT (the Inbox holds it as `scanned.psbt`
and the scan lands on its Waiting row; a copy of the spend under way is merged into it as Collect
merges one and the scan lands on the spend's wallet row, none being marked where the spend has no
loaded wallet). The landing is the device composite's (`faraday_device::State::landed`, named by a
fingerprint or a handle, never by what was read) and the frame hands it to the session owner's
`present`; it stands once Home is shown, and a press on a row, a change of page, the next Home's
Scan and a lock clear it. Where Home draws the compact box, a landing whose row the box does not
list (a wallet that needs nothing, a PSBT, a key a wallet uses) is marked in none, and the toast
that says what came is what the person sees.

### 5.5 The Spend tab's intake

The intake reads one code after another until **Done**, and its line
under the picture says what each was ("Wallet description read"). It
shows no card: a kind it does not take is named on its line, and a
secret is not filed ("A TOTP setup code · not used here", "A private key
· not used here").

## 6. A seed read

What the person sees when a seed is read, from any scanner that loads
one:

- The seed sheet's title names the form read: "SeedQR read",
  "CompactSeedQR read", "Words read"; a codex32 secret loads with no
  passphrase sheet (BIP 93 has none).
- Its lines: "Without a passphrase · 73c5da0a"; and where a loaded
  wallet has that key, "Key 2 of Savings", worked out when the seed was
  read (`wallet_key_found` over the loaded wallets).
- Its actions: **Use without a passphrase** (filled), **Add a
  passphrase**, **Cancel**; from a wallet's or the Spend tab's scanner,
  **Not this one**. For 12, 18 or 24 words, a text button **It is a Seed XOR
  part**, which opens Add a key's Seed XOR form with this part in.
- **Add a passphrase** shows the passphrase and its repeat; each takes the
  keys typed in it, on the hardware keys or the on-screen keyboard, by its
  own route, over whatever page the sheet stands on (none with a stick in),
  and Enter in them is **Use with this passphrase**. A passphrase carried in
  (a Krux note's **Use as a passphrase**) fills both and raises no keyboard
  until a field is pressed; a stick put in, or a scan that reads anything but a seed or a Krux
  code, forgets it first.
- After **Use without a passphrase** (or the passphrase, once given): from Home's Scan, Home
  with the key's row marked (F356, §5.4); from another scanner, the flow that asked. A gate that
  refuses the key there (the self-test not passed, a stick in, Practice's samples alone, a key
  that does not load) says so on the sheet, which stays open: the sheet never closes onto a
  session the key did not reach. From Home's Scan the sheet adds the key itself and closes on
  the session's answer, with the note Add a key gives ("Key … added"); a key held already
  counts as reached.

## 7. Strings

All in `core/faraday-strings/src/en/`. Labels, values and actions;
no explanation.

### 7.1 Scanner titles

In `en/`, prefix `scan_title_`.

The title stands at the head of the scanner sheet, and, on the wide layout, where Check an address' **Scan an address** opens the frame in a pane (`docs/WORKSPACE.md` §14), at the head of the card beside it. The scan is the same state either way: one camera, and the frame, what was seen and the read card are dropped together by every way out (Cancel, Escape, Back, Lock, a press that leaves the page, a code read).

### 7.2 The read card

In `en/`, prefix `read_`.

### 7.3 The ways over

In `en/`, prefix `read_go_`.

### 7.4 The seed sheet

In `en/`, prefix `seed_read_`.


## 8. Tests

What a person scanning would notice, through `Event::Scanned` and
Paste, on the purposes of §1:

- For each scanner, each kind it hands over shows the card with its way
  over, and the press lands in the destination with the code in it, no
  second scan (a PSBT read at Add a key is signable; a SLIP-39 share
  read at Add a key's scanner is on the SLIP-39 form; a TOTP code read
  at Home is in the open vault's new entry form).
- No scanner puts a secret kind of §2 in Files or the Inbox, by camera,
  by Paste or from a PNG; the camera and Paste name and take the same
  kinds.
- **Scan again**, **Cancel**, a lock and the idle lock leave nothing of
  the code; the destination takes it only at the press.
- A seed read at Restore's or Create's scanner fills the flow's slot and
  the flow stays on screen.
- A wallet's Scan a key takes a codex32 secret that is one of its keys,
  and sends a codex32 share to its form and back.
- The copy checks never load a key, and a SeedQR of another seed says
  so.
- A TOTP setup code and a SeedQR read at Scan the PSBT show the card
  naming them and no secret; Scan again leaves the camera on that
  scanner and Cancel on the spend; with no vault, **Make a vault**
  opens Create a vault and the code is gone (the vault's form is empty
  once the vault opens); with a vault locked, **Unlock {vault}** opens
  its form filled.
- With a stick in, a seed's card's **Add this key** opens the Pull sheet,
  goes on once the stick is out, and the stick is held back while the
  card holds it.
- A codex32 secret, a codex32 share and an aezeed read in each scanner
  against BIP 93's and LND's published vectors.
