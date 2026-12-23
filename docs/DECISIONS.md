# Decisions

**Kind:** Record
**Status:** Kept as written; indexed here

Faraday's own decisions, numbered F1 onward, newest last. Each is a file
of its own: `docs/decisions/F<n>.md`. A decision that was replaced,
superseded or withdrawn moves to `docs/history/decisions/` and keeps its
row here. A new decision, about `core/` as about anything else, is a new
file there; the table is made from the files' headers (title, date,
Status, Area) by `python3 -I -B tools/decisions-index.py write`, never
edited by hand. An amendment is a line
at the top of the decision it amends, naming the decision that amends it,
and that decision's row here says "Amended by".

Read this table, then only the decision you need.

| F# | Title | Date | Status | Area |
|---|---|---|---|---|
| [F1](decisions/F1.md) | The boot import, and one line of fact on its sheet | 2026-10-08 | Amended by F247 | stick |
| [F2](decisions/F2.md) | Faraday upgrades another Faraday stick, and never signs inside the upgrade | 2026-10-08 | Amended by F11, F128, F244, F247 | stick |
| [F3](decisions/F3.md) | A multi-choice list beside Choice, for the backup's plan | 2026-10-09 | Active | design |
| [F4](history/decisions/F4.md) | On the Pi, "SD card" where the app says "stick" | 2026-10-09 | Replaced by F216 | stick |
| [F5](decisions/F5.md) | Release, test release and dev builds, each named in the release string | 2026-10-10 | Amended by F128, F326 | release |
| [F6](decisions/F6.md) | The backup before the spend | 2026-10-10 | Active | backup |
| [F7](decisions/F7.md) | TOTP codes, and a clock the person can set | 2026-10-11 | Amended by F123 | keys |
| [F8](decisions/F8.md) | Scan to sign, and a Spend tab that asks for data | 2026-10-11 | Active | wallets |
| [F9](decisions/F9.md) | Writing over a file on a stick, and an Add glyph | 2026-10-11 | Active | stick |
| [F10](decisions/F10.md) | The name as a wordmark | 2026-10-11 | Amended by F137, F140 | design |
| [F11](decisions/F11.md) | The Starter: one download that makes sticks and cards | 2026-10-12 | Amended by F12, F13, F30, F33, F128, F133, F247 | Starter |
| [F12](history/decisions/F12.md) | The Starter, reviewed: what the owner changed in v0.2 | 2026-10-12 | Superseded by F268 | Starter |
| [F13](decisions/F13.md) | Faraday on Macs: the stick, the desktop app and the Starter | 2026-10-12 | Amended by F30, F257 | platforms |
| [F14](decisions/F14.md) | Maker pages are published several families at once | 2026-10-12 | Active | Starter |
| [F15](history/decisions/F15.md) | Faraday Companion: an Android app with no network access | 2026-10-12 | Superseded by F34 | platforms |
| [F16](decisions/F16.md) | The hub app is Faraday Starter; the desktop app is Faraday Demo | 2026-10-12 | Amended by F119, F126, F165 | Starter |
| [F17](history/decisions/F17.md) | The BitLocker step is the recovery key; suspending is the extra-safe choice | 2026-10-13 | Superseded by F33 | Starter |
| [F18](history/decisions/F18.md) | Firmware sketches in Faraday Starter and the Companion | 2026-10-13 | Superseded by F105 | Starter |
| [F19](decisions/F19.md) | Audits from experts and AIs, published with Faraday's response | 2026-10-13 | Active | repository |
| [F20](history/decisions/F20.md) | Faraday Desktop's mainnet is the demo; test networks take any seed | 2026-10-14 | Superseded by F81 | platforms |
| [F21](history/decisions/F21.md) | The BitLocker step is optional | 2026-10-14 | Superseded by F33 | Starter |
| [F22](decisions/F22.md) | An armored GPG public key or signature is public | 2026-10-14 | Amended by F32 | signing |
| [F23](decisions/F23.md) | The PC stick's kernel is 6.18 longterm, ahead of upstream's | 2026-10-14 | Active | stick |
| [F24](decisions/F24.md) | The stick's reminders come before the first secret, not at start | 2026-10-14 | Active | stick |
| [F25](history/decisions/F25.md) | The Companion's APK signing key is made, kept and used in Faraday | 2026-10-14 | Replaced by F99 | signing |
| [F26](history/decisions/F26.md) | Files of any size on a stick visit, imported whole or only for signing | 2026-10-14 | Withdrawn | stick |
| [F27](history/decisions/F27.md) | Nostr keys from the seed, by BIP-85 application 128002' | 2026-10-14 | Withdrawn | keys |
| [F28](decisions/F28.md) | QR codes for public values wherever another device reads them, and for the TOTP secret | 2026-10-14 | Amended by F33, F123, F215, F236 | QR |
| [F29](decisions/F29.md) | A copy by hand is checked by its form: typed words, or a scan of a SeedQR | 2026-10-14 | Active | backup |
| [F30](decisions/F30.md) | No released Faraday Desktop; the demo makes no secrets | 2026-10-14 | Amended by F61, F81, F83, F247 | release |
| [F31](decisions/F31.md) | Decide where a key will be kept, then make it: one backup flow for every secret Faraday makes | 2026-10-14 | Amended by F58, F99 | backup |
| [F32](decisions/F32.md) | GPG follows GnuPG's behaviour | 2026-10-14 | Amended by F63 | signing |
| [F33](decisions/F33.md) | Secure Boot back on is the step; no BitLocker recovery key in the Starter or the Companion | 2026-10-14 | Amended by F34, F48, F49 | Starter |
| [F34](decisions/F34.md) | Faraday Companion is dropped | 2026-10-15 | Amended by F99 | platforms |
| [F35](decisions/F35.md) | A wallet's backup plan is asked place by place | 2026-10-15 | Active | backup |
| [F36](history/decisions/F36.md) | Numbered stick pills on every device | 2026-10-15 | Superseded by F268 | stick |
| [F37](decisions/F37.md) | The backup plan is a board of places | 2026-10-15 | Active | backup |
| [F38](history/decisions/F38.md) | Access layers | 2026-10-16 | Withdrawn | backup |
| [F39](decisions/F39.md) | One page colour; steps are sections, not cards | 2026-10-16 | Amended by F324, F339, F353 | design |
| [F40](decisions/F40.md) | The plan is what the places keep | 2026-10-16 | Active | backup |
| [F41](decisions/F41.md) | A flow in progress is always one press away | 2026-10-16 | Amended by F334 | design |
| [F42](decisions/F42.md) | Restart beside Power off, with the BIOS key | 2026-10-16 | Active | stick |
| [F43](decisions/F43.md) | The cursor moves by the screen's scale | 2026-10-16 | Active | stick |
| [F44](decisions/F44.md) | Add a key is the New key flow | 2026-10-19 | Active | keys |
| [F45](decisions/F45.md) | Keys from a vault in Create; a new wallet from one you have | 2026-10-19 | Active | wallets |
| [F46](history/decisions/F46.md) | Access layers: layers first, a paper route for every layer | 2026-10-19 | Withdrawn | backup |
| [F47](decisions/F47.md) | Three things to write down before the restart, and a sheet to print | 2026-10-19 | Active | Starter |
| [F48](history/decisions/F48.md) | The recovery key, framed plainly; no Microsoft account row | 2026-10-19 | Superseded by F268 | Starter |
| [F49](decisions/F49.md) | The Starter offers to suspend BitLocker and to print its recovery key | 2026-10-19 | Active | Starter |
| [F50](decisions/F50.md) | OSKDATA keeps its drive letter; a computer's own files are ignored by name | 2026-10-19 | Active | stick |
| [F51](decisions/F51.md) | A flow is left by Cancel inside it | 2026-10-19 | Active | design |
| [F52](decisions/F52.md) | At most one place per key; partial descriptions by one button | 2026-10-19 | Active | backup |
| [F53](decisions/F53.md) | One way to start a backup; Customize for the rest | 2026-10-20 | Amended by F122 | backup |
| [F54](decisions/F54.md) | A ⋮ on every file; files renamed | 2026-10-20 | Active | stick |
| [F55](decisions/F55.md) | The derivation path on Check, its account on Kind | 2026-10-20 | Amended by F98 | wallets |
| [F56](decisions/F56.md) | Seeds alone spend; a place says how near it brings a spend | 2026-10-20 | Active | backup |
| [F57](history/decisions/F57.md) | A new vault's slots go by the vault's name | 2026-10-20 | Superseded by F190 | vault |
| [F58](decisions/F58.md) | No idle lock while a new wallet's keys are kept nowhere; 30 and 60 minutes | 2026-10-20 | Active | backup |
| [F59](history/decisions/F59.md) | APK signing is switched off in the app; its code stays | 2026-10-20 | Replaced by F99 | signing |
| [F60](decisions/F60.md) | The boot sheet is a picker; a file row offers a vault only while one is open | 2026-10-20 | Amended by F62, F130 | stick |
| [F61](history/decisions/F61.md) | Faraday Desktop is published again, testnet only for real seeds | 2026-10-20 | Superseded by F81 and F126 | release |
| [F62](decisions/F62.md) | Unlocking a vault asks what to load | 2026-10-20 | Amended by F280, F362 | vault |
| [F63](decisions/F63.md) | Sign a file signs from a sheet that shows the time | 2026-10-20 | Active | signing |
| [F64](decisions/F64.md) | Other wallets' formats, the less common under More options | 2026-10-20 | Active | wallets |
| [F65](history/decisions/F65.md) | Upstream's code taken in house: a soft fork | 2026-10-20 | Replaced by F72 | repository |
| [F66](decisions/F66.md) | Hardened steps are written `h` | 2026-10-20 | Active | wallets |
| [F67](decisions/F67.md) | The stick's partitions and files have Faraday's names | 2026-10-21 | Amended by F128, F174 | stick |
| [F68](decisions/F68.md) | One strings file; the upstream app removed | 2026-10-21 | Amended by F247 | repository |
| [F69](decisions/F69.md) | Costly work takes a token; drawing cannot mint one | 2026-10-21 | Active | speed |
| [F70](decisions/F70.md) | One crate holds every key: faraday-keys | 2026-10-21 | Amended by F125 | keys |
| [F71](decisions/F71.md) | Dependencies: what cargo-vet says is true | 2026-10-21 | Amended by F178, F180 | dependencies |
| [F72](decisions/F72.md) | Faraday's code is its own: a hard fork | 2026-10-21 | Amended by F73, F97 | repository |
| [F73](decisions/F73.md) | The upstream project is named only in LICENSE | 2026-10-21 | Amended by F97 | repository |
| [F74](decisions/F74.md) | The structure is held by `just` | 2026-10-21 | Amended by F196, F343, F345 | repository |
| [F75](decisions/F75.md) | A seed can be pasted on the desktop | 2026-10-22 | Active | keys |
| [F76](decisions/F76.md) | The key explorer lists an account's addresses and finds one | 2026-10-22 | Active | wallets |
| [F77](decisions/F77.md) | Back lands on the screen seen before, as it was seen | 2026-10-22 | Amended by F104, F128, F358 | design |
| [F78](history/decisions/F78.md) | A window's layout does not follow the compositor's scale above 1.5 | 2026-10-22 | Replaced by F101 | design |
| [F79](decisions/F79.md) | Faraday's crypto is cross-checked against Python references, offline, at build time | 2026-10-22 | Amended by F160, F192, F197 | crypto |
| [F80](decisions/F80.md) | A stick or Pi card has a 64 MiB boot and a 128 MiB FAT32 data partition | 2026-10-22 | Amended by F128, F174, F182 | stick |
| [F81](decisions/F81.md) | Modes: a pressable pill, Practice on testnet, samples at every step | 2026-10-22 | Amended by F119, F143, F247, F292, F333 | design |
| [F82](decisions/F82.md) | A first start opens Steps only; Guided is a choice | 2026-10-22 | Amended by F257 | design |
| [F83](history/decisions/F83.md) | Faraday Demo is inside the Starter, and not published on its own | 2026-10-23 | Superseded by F126 | release |
| [F84](decisions/F84.md) | Check a signer fails closed; unknown fields are findings there and Info in a review | 2026-10-23 | Active | crypto |
| [F85](decisions/F85.md) | Text size: Standard, Large, Larger, and the layout steps down for it | 2026-10-23 | Active | design |
| [F86](decisions/F86.md) | Your own randomness is mixed into the session's; the stick's kernel credits what it says it does | 2026-10-23 | Amended by F102, F124, F157 | security |
| [F87](decisions/F87.md) | A backup's copies carry the date they were last checked, and a recovery path's wait is stated | 2026-10-23 | Active | backup |
| [F88](decisions/F88.md) | Seed conversions are one tool, and only to forms that restore the same wallet | 2026-10-23 | Active | security |
| [F89](history/decisions/F89.md) | Silent payment signing counts a stated key only where the input's script commits to it | 2026-10-23 | Replaced by F257 | crypto |
| [F90](decisions/F90.md) | Where Faraday refuses input its standard allows | 2026-10-23 | Amended by F155 | crypto |
| [F91](decisions/F91.md) | The Starter is laid out to Material 3's layout and navigation rules | 2026-10-23 | Amended by F108, F113, F247, F278, F329 | design |
| [F92](decisions/F92.md) | Faraday is laid out to Material 3 at every window size, from the Pi to a full monitor | 2026-10-23 | Amended by F100 | design |
| [F93](decisions/F93.md) | Codex32 made by hand, any split | 2026-10-22 | Amended by F121, F247, F260 | keys |
| [F94](decisions/F94.md) | Codex32 error correction, opt-in | 2026-10-22 | Active | crypto |
| [F95](decisions/F95.md) | Codex32QR/v1-48: read, shown, tested | 2026-10-22 | Active | keys |
| [F96](decisions/F96.md) | Faraday Demo's dice rollers | 2026-10-22 | Active | keys |
| [F97](decisions/F97.md) | .oskb files are no longer read; the vault's record layouts are its own | 2026-10-23 | Amended by F190 | backup |
| [F98](decisions/F98.md) | A new wallet's account is asked after its quorum, not on Kind | 2026-10-23 | Active | wallets |
| [F99](decisions/F99.md) | APK signing is removed | 2026-10-23 | Active | keys |
| [F100](decisions/F100.md) | The 7-inch and 10-inch panels run in landscape, with portrait a setting | 2026-10-23 | Active | design |
| [F101](decisions/F101.md) | A window is laid out at its screen's own density; F78 is superseded | 2026-10-23 | Amended by F100 | design |
| [F102](decisions/F102.md) | A late seed is said only at a press that needs it; the Pi's generator is mixed, not credited | 2026-10-23 | Active | security |
| [F103](decisions/F103.md) | A choice that decides a step moves on by itself | 2026-10-23 | Active | design |
| [F104](decisions/F104.md) | Back and Forward move within a flow's steps | 2026-10-23 | Active | design |
| [F105](decisions/F105.md) | The boot guides give written directions, not mock-ups of firmware screens | 2026-10-23 | Active | Starter |
| [F106](decisions/F106.md) | Faraday reads PSBTs, mnemonics and vaults as their standards say, and writes back what it read | 2026-10-23 | Active | formats |
| [F107](history/decisions/F107.md) | Single key, backup in shares | 2026-10-22 | Superseded by F240 | wallets |
| [F108](decisions/F108.md) | Faraday's tokens, colour roles and components follow Material 3, shape included | 2026-10-23 | Amended by F113, F152, F188 | design |
| [F109](history/decisions/F109.md) | Out of the app until their standards mature: FROST, and MuSig2 signing across places | 2026-10-23 | Superseded by F234 | wallets |
| [F110](history/decisions/F110.md) | Faraday Desktop shows its screens at another screen's size | 2026-10-24 | Superseded by F118 | design |
| [F111](decisions/F111.md) | The Material 3 components and patterns Faraday leaves out | 2026-10-24 | Amended by F354 | design |
| [F112](decisions/F112.md) | One explanation on a working screen: the tooltip on "codex32" in Make a new wallet's Kind card | 2026-10-24 | Amended by F240, F247 | design |
| [F113](decisions/F113.md) | Colour follows Material 3's colour system: ten seeded themes, Light and Dark, three contrast levels | 2026-10-24 | Amended by F126, F138, F329 | design |
| [F114](decisions/F114.md) | Wide content takes the room beside the navigation; reading content keeps its column | 2026-10-24 | Amended by F350 | design |
| [F115](decisions/F115.md) | A key flow opened from Make a new wallet has Cancel, back to it; a Keys card with one way on is passed over | 2026-10-24 | Amended by F240, F282 | design |
| [F116](decisions/F116.md) | Faraday's scope: an offline signer and keeper of keys, Bitcoin first | 2026-10-25 | Active | scope |
| [F117](decisions/F117.md) | Faraday Demo matches the device; it differs only where the platform or an owner decision forces it | 2026-10-25 | Amended by F119 | design |
| [F118](decisions/F118.md) | Faraday Demo is a simulator: what is Faraday Demo's or Practice's stands in a host strip outside the app | 2026-10-25 | Amended by F119 | design |
| [F119](history/decisions/F119.md) | Faraday Desktop is Faraday Demo; its Demo mode is Practice | 2026-10-26 | Superseded by F268 | design |
| [F120](decisions/F120.md) | Settings' theme chips are filled in their own theme's colours; the chosen one is ringed | 2026-10-25 | Active | design |
| [F121](decisions/F121.md) | No codex32 strings for a key of words | 2026-10-26 | Active | backup |
| [F122](decisions/F122.md) | Make a new wallet: one press takes a stick, and Check opens the backup | 2026-10-26 | Active | backup |
| [F123](decisions/F123.md) | A secret shows at a press on its eye, never by a hold | 2026-10-26 | Amended by F349 | keys |
| [F124](decisions/F124.md) | Randomness is never collected passively; pointer and keys are a source one picks | 2026-10-26 | Active | security |
| [F125](decisions/F125.md) | Explore shows a key's secrets behind eyes | 2026-10-26 | Active | keys |
| [F126](decisions/F126.md) | Faraday Demo runs inside Faraday Starter; one theme in a session | 2026-10-26 | Active | Starter |
| [F127](decisions/F127.md) | FROST removed from the repository until its standards are published | 2026-10-26 | Active | wallets |
| [F128](decisions/F128.md) | Upgrading a stick is the Starter's; Faraday writes no boot partition | 2026-10-26 | Amended by F133 | stick |
| [F129](decisions/F129.md) | A secret saved as a plain file asks for a hold | 2026-10-26 | Active | keys |
| [F130](decisions/F130.md) | The boot import reads names and sizes until Import, then only the ticked files | 2026-10-27 | Active | stick |
| [F131](decisions/F131.md) | Zeroing a stick's free space or its partition takes a hold | 2026-10-27 | Active | stick |
| [F132](decisions/F132.md) | A tr() wallet states who can spend by the key path | 2026-10-26 | Active | wallets |
| [F133](decisions/F133.md) | The Starter writes a boot file the person signed, once it is checked to be the release's own | 2026-10-27 | Active | Starter |
| [F134](decisions/F134.md) | Faraday signs a boot program only when it is a release's own | 2026-10-27 | Active | security |
| [F135](decisions/F135.md) | A script of several keys is signed only for a registered wallet | 2026-10-27 | Amended by F141, F254 | wallets |
| [F136](decisions/F136.md) | No way past a check without a legitimate reason | 2026-10-27 | Amended by F141 | security |
| [F137](decisions/F137.md) | The keyhole sits lower in the shield | 2026-10-26 | Amended by F140 | design |
| [F138](decisions/F138.md) | The floating action takes Material's primary colour style | 2026-10-27 | Active | design |
| [F139](decisions/F139.md) | A compact top app bar's title steps down to Title M where Title L would be cut | 2026-10-27 | Active | design |
| [F140](decisions/F140.md) | The mark in golden proportions | 2026-10-27 | Active | design |
| [F141](decisions/F141.md) | A miniscript or a taproot tree of one key is signed only through its registered wallet | 2026-10-27 | Active | wallets |
| [F142](decisions/F142.md) | A stick's pill is filled in its tone while the stick is in, its tones set by mode and contrast | 2026-10-27 | Active | design |
| [F143](decisions/F143.md) | The user guide's key is a Practice sample, and New key keeps a sample's own words | 2026-10-27 | Active | design |
| [F144](decisions/F144.md) | With no one holding an earlier build's files, the formats drop the names before Faraday's, and another program's PSBT records are signed past | 2026-10-28 | Active | wallets |
| [F145](history/decisions/F145.md) | One signed image for each piece of hardware, Strict and Open, and a Starter that carries none | 2026-10-28 | Superseded by F185 and F186 | release |
| [F146](decisions/F146.md) | One stick numbering, "Back to" under a page's name, and the codex32 entry's step in the top app bar | 2026-10-28 | Active | design |
| [F147](history/decisions/F147.md) | One Pi image per screen for every Pi, the Pi 4 among them, one build per visit to the download page, and images published for testers | 2026-10-28 | Superseded by F185 and F186 | release |
| [F148](decisions/F148.md) | One manifest for every cryptographic action, its Learn block generated from it, and `just lint` failing on a function it does not cover or whose code changed since review | 2026-10-28 | Amended by F159, F197, F247, F259, F295 | security |
| [F149](decisions/F149.md) | One registry of what a change brings with it, checked at landing and before the website publishes | 2026-10-28 | Amended by F151, F258 | repository |
| [F150](history/decisions/F150.md) | The looser build is named Compatible, every HDMI screen shares one image, and the Pi 4 is built on the terms its reach asks | 2026-10-28 | Superseded by F185 and F186 | release |
| [F151](history/decisions/F151.md) | A review rule a change triggers is attested in the commit | 2026-10-28 | Replaced by F258 | repository |
| [F152](decisions/F152.md) | Touch targets are tested over the snapshot tours, and a press cannot be made without its state layer | 2026-10-28 | Amended by F188 | design |
| [F153](decisions/F153.md) | No kernel patch of Faraday's own on the Pi, and a new USB touchscreen approves itself by tapping a target: nothing is trusted by name | 2026-10-28 | Amended by F185, F202, F205, F221 | security |
| [F154](decisions/F154.md) | Random bytes are taken from the source, an answer for every 32, or expanded by HKDF-Expand | 2026-10-28 | Active | security |
| [F155](decisions/F155.md) | The other refusals of input a standard allows: keys, wallet files, PSBTs, transfers, shares, the vault and the paperkey | 2026-10-28 | Active | crypto |
| [F156](decisions/F156.md) | Schnorr signatures are made with zero aux_rand | 2026-10-28 | Active | security |
| [F157](decisions/F157.md) | Wherever the system's randomness is used, the person can add their own: Add randomness at every press that draws it | 2026-10-28 | Active | security |
| [F158](decisions/F158.md) | Faraday's own constructions in the app until an outside review: cards, the camera, a mix and the Secure Boot generator | 2026-10-28 | Amended by F160, F189, F268 | security |
| [F159](history/decisions/F159.md) | The vault is a `.fvlt` file beginning `FVLT`, its passphrase in NFC, each slot committed to its key and counting its seals, and its construction told in Learn | 2026-10-28 | Superseded by F190 | security |
| [F160](decisions/F160.md) | A check counts only against code Faraday did not write; Faraday's own constructions are labelled until an outside review; Bitcoin Core in the cross-check | 2026-10-29 | Amended by F177, F189, F190, F192, F294 | crypto |
| [F161](decisions/F161.md) | A finalized input carries the smallest valid witness by its real size, a tie broken as Bitcoin Core breaks it | 2026-10-29 | Active | crypto |
| [F162](history/decisions/F162.md) | Anti-exfil in both directions, Faraday as the host first, FractalEncrypt's exchange in dev builds only behind `experimental` | 2026-10-29 | Withdrawn | crypto |
| [F163](decisions/F163.md) | The toast's text is centred | 2026-10-29 | Active | design |
| [F164](history/decisions/F164.md) | The manifest's screens_not count is 24 | 2026-10-29 | Superseded by F268 | crypto |
| [F165](decisions/F165.md) | The stick and the Pi read Faraday Offline | 2026-10-26 | Active | design |
| [F166](decisions/F166.md) | A BIP-85 child seed's parent is kept only in a vault, when the person records it; nothing outside one says so; a wallet made over one says so once | 2026-10-29 | Amended by F247 | keys |
| [F167](decisions/F167.md) | Home's Scan takes everything a scanner takes | 2026-10-29 | Amended by F173 | keys |
| [F168](history/decisions/F168.md) | The Nonce check page carries the rail's two touch-target exceptions every rail page carries | 2026-10-29 | Superseded by F268 | design |
| [F169](decisions/F169.md) | A GPG key is restored from its paperkey and its public certificate | 2026-10-29 | Active | crypto |
| [F170](history/decisions/F170.md) | The vault area's code stays together for auditability, not split per screen | 2026-10-29 | Replaced by F344 | repository |
| [F171](decisions/F171.md) | A WIF private key is swept, never kept: a sheet of its addresses, its PSBT reviewed against the loaded wallets and signed with a hold | 2026-10-29 | Active | keys |
| [F172](decisions/F172.md) | A BIP-85 password out of Faraday names neither its parent nor its index; in a vault its entry keeps both | 2026-10-29 | Active | keys |
| [F173](decisions/F173.md) | A TOTP setup code read with no vault open shows the read card: Unlock {vault}, the code carried, or Make a vault, the code not kept | 2026-10-29 | Active | keys |
| [F174](decisions/F174.md) | A stick or card does not say it is Faraday's: plain names, its own IDs, known by its layout | 2026-10-30 | Amended by F182, F247 | stick |
| [F175](decisions/F175.md) | The vaults and the sticks are laid out together, and each stick is drawn as it comes in | 2026-10-30 | Active | backup |
| [F176](history/decisions/F176.md) | Anti-exfil names two levels, checked signature and protected key; Faraday as host keeps the second, with rho in memory only and aborts counted in the vault; the reveal never in a PSBT | 2026-10-30 | Withdrawn | crypto |
| [F177](decisions/F177.md) | Each Cryptography block says whose specification, whose implementation and whose check an action rests on, each own or outside | 2026-10-30 | Amended by F179 | crypto |
| [F178](decisions/F178.md) | Established implementations first: Faraday writes its own only where none exists or none fits its key rules, and says why | 2026-10-30 | Amended by F180, F191 | crypto |
| [F179](decisions/F179.md) | A Cryptography block's fields are Specification and Code; "implementation" names only a cross-check's second program | 2026-10-30 | Active | crypto |
| [F180](decisions/F180.md) | The review of 2026-10-31: getrandom trusted, two libraries used as not established, HKDF and the BIP-39 core kept, A1 through libsecp256k1, a FAT32 formatter of Faraday's own | 2026-10-31 | Active | crypto |
| [F181](decisions/F181.md) | Memory work follows the security model: no wiping allocator, no batch for copies the lock already bounds, none for Faraday Demo and the Starter | 2026-10-31 | Amended by F281 | crypto |
| [F182](decisions/F182.md) | A stick Windows leaves whole: the image's first usable sector and boot FAT, a stick the Starter makes for its size, the boot partition kept as released | 2026-10-31 | Active | stick |
| [F183](decisions/F183.md) | The check runs on GitHub Actions: `just` on every push to main and every pull request, read-only, building nothing for release | 2026-10-31 | Active | repository |
| [F184](decisions/F184.md) | Work over a tenth of a second on a Pi 3B+ runs on one worker in the core; shorter work is drawn first and done on the next tick | 2026-11-02 | Amended by F273 | speed |
| [F185](decisions/F185.md) | One build on every platform: the PC stick with `efi=disable_early_pci_dma`, the Pi with what Compatible carried | 2026-10-31 | Amended by F186 | release |
| [F186](decisions/F186.md) | One Pi image for every screen, found at boot | 2026-11-02 | Amended by F187, F198 | release |
| [F187](decisions/F187.md) | The Pi's screens for now: an HDMI screen and the 2.8-inch | 2026-11-02 | Active | release |
| [F188](decisions/F188.md) | Touch targets on the 2.8-inch are 44 dp, Apple's minimum | 2026-11-02 | Amended by F342 | design |
| [F189](history/decisions/F189.md) | The vault is an age file: one passphrase, scrypt, TOML inside, five sizes, the smallest a QR code | 2026-11-02 | Superseded by F190 | security |
| [F190](decisions/F190.md) | The vault is a KDBX 4 file under Argon2id, and the QR vault an RFC 9580 OpenPGP message under Argon2id | 2026-11-02 | Amended by F193, F194, F206, F207, F208, F211 and F294 | security |
| [F191](decisions/F191.md) | The switches C1 to C14 before the timing fixes, and a switch lands with its cross-check change | 2026-10-31 | Active | crypto |
| [F192](decisions/F192.md) | The cross-check's outside sources: another lineage, Faraday's second version kept only where none covers it, every judge required in `just crosscheck` | 2026-10-31 | Amended by F193 and F211 | crypto |
| [F193](decisions/F193.md) | The vault's judges: libraries over the app's primitives judge the file format only, no Node yet, and CPython's tomllib reads the vault's contents | 2026-11-03 | Amended by F211, F294 | crypto |
| [F194](decisions/F194.md) | A KDBX file is never refused for its contents: a damaged item is Unreadable, and every TOTP form is read for the codes page | 2026-11-03 | Amended by F231 | security |
| [F195](decisions/F195.md) | A secret the person chose to show is worked out once and held while shown, and wiped when hidden | 2026-11-03 | Active | speed |
| [F196](decisions/F196.md) | A Rust file may grow to 5,000 lines, and the function counts are no longer ratchets | 2026-11-03 | Amended by F248, F345 | repository |
| [F197](decisions/F197.md) | The full cross-check runs before a release, and the tip between releases is not kept cross-checked | 2026-11-03 | Amended by F239, F247, F259 | repository |
| [F198](history/decisions/F198.md) | The download page has one Pi tile | 2026-11-03 | Superseded by F268 | release |
| [F199](decisions/F199.md) | A field a signer adds is stated when its content can be checked in full against Sent, and is a finding otherwise | 2026-11-03 | Active | security |
| [F200](history/decisions/F200.md) | Convert a seed carries the step-card head's and the keyboard's touch-target exceptions | 2026-11-04 | Superseded by F268 | design |
| [F201](history/decisions/F201.md) | Convert a seed's limit of step titles under the touch floor on the stick is 4 | 2026-11-04 | Superseded by F268 | design |
| [F202](decisions/F202.md) | A USB pointer approves itself by pressing targets in a row while nothing trusted can point, and tries at a target are counted for the session, and a device present at start is trusted | 2026-11-04 | Amended by F218 | security |
| [F203](decisions/F203.md) | A vault's name taken by a file nothing proves is a question: overwrite or save beside | 2026-11-04 | Active | security |
| [F204](decisions/F204.md) | SLIP-39's set actions are in Convert a seed; codex32's stay with the backup | 2026-11-04 | Active | keys |
| [F205](decisions/F205.md) | One kernel patch of Faraday's own on the Pi: a failed read of a later EDID block keeps the blocks before it | 2026-11-04 | Active | security |
| [F206](decisions/F206.md) | A file vault grows by itself: no size to choose, 32 KiB steps, up to 128 MiB as long as it fits in memory | 2026-11-04 | Active | security |
| [F207](decisions/F207.md) | A KeePass file keeps its entry history and recycle bin, written back and never shown | 2026-11-04 | Active | security |
| [F208](decisions/F208.md) | A file vault takes a key file, and a KeePassXC file protected by a YubiKey opens from that key's typed secret | 2026-11-04 | Amended by F257 | security |
| [F209](history/decisions/F209.md) | Check a signer carries the step card's touch-target exception | 2026-11-04 | Superseded by F268 | design |
| [F210](decisions/F210.md) | The fuzz run before a release may run on GitHub Actions, started by hand, under F183's limits | 2026-11-04 | Amended by F360 | repository |
| [F211](history/decisions/F211.md) | The QR vault's judges: PyCA's primitives, sq reads only and shares Argon2, rPGP the only outside sealer | 2026-11-04 | Withdrawn | crypto |
| [F212](decisions/F212.md) | GitHub's cache may hold compiled dependencies, never Faraday's own crates, written only by a push to next | 2026-11-04 | Active | repository |
| [F213](decisions/F213.md) | quick-xml is a library the manifest names that is not established | 2026-11-05 | Active | security |
| [F214](decisions/F214.md) | A Spec holds the design and whether it is built, and carries no work list | 2026-11-05 | Active | repository |
| [F215](decisions/F215.md) | A GPG key's paperkey has a code, for moving the key to a vault on another machine | 2026-11-05 | Active | QR |
| [F216](decisions/F216.md) | On the Pi, "card or stick" where the app says "stick" | 2026-11-05 | Amended by F235 | stick |
| [F217](history/decisions/F217.md) | A QR vault is a third form of a seed in the backup, with Open to test before the lock | 2026-11-05 | Withdrawn | backup |
| [F218](decisions/F218.md) | The list of what was plugged in at start can be dismissed, by its × or Escape, never by a held device | 2026-11-05 | Active | security |
| [F219](decisions/F219.md) | KEF, Krux's encrypted code, enters Faraday, all twelve versions read and written, checked against Krux's code and not on a device | 2026-11-05 | Amended by F261 | crypto |
| [F220](decisions/F220.md) | What a cosigner's partial MuSig2 signature proves on the device | 2026-11-05 | Active | security |
| [F221](decisions/F221.md) | Two more kernel patches of Faraday's own on the Pi: a 32-bit framebuffer with red first, and vc4's output polling stopped on unbind | 2026-11-06 | Active | security |
| [F222](history/decisions/F222.md) | On a Pi's HDMI screen, fades start off | 2026-11-07 | Superseded by F352 | design |
| [F223](history/decisions/F223.md) | On the small panel off mainnet, the mode pill stands on the top bar's second line | 2026-11-08 | Replaced by F246 | design |
| [F224](decisions/F224.md) | A kernel patch of Faraday's own on the Pi: the bootloader's seed is not credited unless the command line says to | 2026-11-08 | Active | security |
| [F225](history/decisions/F225.md) | The open checklist card's header at 1024 × 600 is held at eight under the touch-target floor | 2026-11-08 | Withdrawn | design |
| [F226](history/decisions/F226.md) | A QR vault is made and opened in a tool in Tools, never kept open, and a file vault's item can be saved as one | 2026-11-08 | Withdrawn | security |
| [F227](decisions/F227.md) | The nonce check remembers the signatures it checked in an open vault, and refuses a nonce one key used before on another message | 2026-11-09 | Active, built | security |
| [F228](decisions/F228.md) | Core Lightning's hsm_secret enters Faraday as a source of Lightning node key, plain or encrypted, checked against Core Lightning's code and not on the device | 2026-11-09 | Active, built | keys |
| [F229](decisions/F229.md) | A Bitcoin Core descriptor wallet's wallet.dat is read, never written, and its records checked again, through a SQLite reader of Faraday's own | 2026-11-09 | Active, built: the SQLite reader, the wallet reader, the cross-check against Bitcoin Core and the Read a Bitcoin Core wallet tool | wallets |
| [F230](decisions/F230.md) | An OpenTimestamps proof is checked on the device against a block header the person gives, checked against python-opentimestamps | 2026-11-09 | Active, built: the reader, the cross-check against python-opentimestamps and the Check a timestamp tool | signing |
| [F231](decisions/F231.md) | A passphrase record belongs to exactly the key it names: saving another passphrase of one seed asks nothing, and only codex32 shares of one set are grouped | 2026-11-09 | Active | security |
| [F232](decisions/F232.md) | A BOLT 12 offer is read in Decode a Lightning invoice, read only, through a reader of Faraday's own, checked against Core Lightning's code | 2026-11-10 | Amended by F247 | formats |
| [F233](decisions/F233.md) | Compare two PSBTs lists their differences without judging them; a fee bump is said only on Faraday's own rule, failing closed | 2026-11-10 | Amended by F270 | signing |
| [F234](decisions/F234.md) | Work kept out of the app is held by reachability, not by a cargo feature | 2026-11-10 | Amended by F257, F325 | wallets |
| [F235](decisions/F235.md) | The stick is shown in Files, and the stick visit is no destination | 2026-11-10 | Amended by F255, F290 | stick |
| [F236](decisions/F236.md) | The online apps' Send text tool shows any text as a QR code except a secret, by a rule of Faraday's own that fails closed; bare hex is let through | 2026-11-10 | Active | QR |
| [F237](history/decisions/F237.md) | Transfer calls Read the words and does not offer it; the screens_not count is 23 | 2026-11-10 | Superseded by F268 | crypto |
| [F238](decisions/F238.md) | Named costly operations are held by an instruction count in the check: more than 25% over fails, a count is raised only in a commit that says why; a stated cost says how it was measured | 2026-11-10 | Active | speed |
| [F239](decisions/F239.md) | A release's cross-check may be made of runs at one fresh seed, the later ones running only the areas whose own inputs changed | 2026-11-10 | Amended by F259 | repository |
| [F240](decisions/F240.md) | Make a new wallet asks who signs, then a single key's backup: Words (BIP-39) or Shares (codex32) on a Backup card, New key making the key in that form | 2026-11-10 | Amended by F282 | wallets |
| [F241](decisions/F241.md) | A release's fuzz run may be made of two runs, the later one running only the targets whose corpus reaches what changed | 2026-11-11 | Active | repository |
| [F242](decisions/F242.md) | Change at an address index of 10,000 or more is shown as change with a Caution, not as verified change; signing stays possible | 2026-11-11 | Active | signing |
| [F243](decisions/F243.md) | One targeted check may run on GitHub Actions, started by hand: one crate's tests or one lint recipe, under F183's limits | 2026-11-11 | Active | repository |
| [F244](decisions/F244.md) | Keep data refuses the same build only when the stick's boot partition is already exactly the release's | 2026-11-11 | Active | starter |
| [F245](history/decisions/F245.md) | The Argon QR Vault is built as a test tool outside Faraday's apps: a library, a command line and a desktop app in `aqrv/`, test data only, into the app only after an outside review | 2026-11-11 | Replaced by F264 | standards |
| [F246](decisions/F246.md) | Off mainnet, the mode pill stands at the end of the top bar's first line, and a long name steps down, then wraps | 2026-11-11 | Active | design |
| [F247](decisions/F247.md) | The in-app guide replaces Learn | 2026-11-11 | Active | design |
| [F248](decisions/F248.md) | A Rust file has no line limit; code is split by function | 2026-11-12 | Amended by F253, F345 | repository |
| [F249](history/decisions/F249.md) | The Argon QR Vault's specification, test vectors and their generator live in their own repository; Faraday keeps the reference implementation in `aqrv/`, `diff.py` and a pinned copy of the vectors | 2026-11-12 | Replaced by F264 | standards |
| [F250](decisions/F250.md) | Tests fail on a secret left in memory (a test-only allocator over the flows) or on a screen (the tours), secret types derive no copy and compare, a known freed copy passes only through a named entry; stack temporaries and secret-indexed loads stay review-only; nothing is shipped | 2026-11-12 | Amended by F281 | keys |
| [F251](history/decisions/F251.md) | The check does not type-check the Starter's macOS code while macOS is paused; the `lint-macos` recipe stays, run by hand | 2026-11-12 | Superseded by F257 | repository |
| [F252](history/decisions/F252.md) | A shell can no longer fix a session's network; the website demo that used it is gone | 2026-11-12 | Superseded by F268 | platforms |
| [F253](decisions/F253.md) | A function has no line limit; a cognitive-complexity ceiling and a review keep it to one job | 2026-11-14 | Amended by F345 | repository |
| [F254](decisions/F254.md) | An output is change only of the wallet the inputs spend, and a wallet of several keys comes in only through one sheet that shows its keys | 2026-11-14 | Amended by F286 | wallets |
| [F255](decisions/F255.md) | Check takes Create a vault's place on Home and is a place of its own in the sidebar | 2026-11-14 | Amended by F275, F277 | design |
| [F257](decisions/F257.md) | What nobody can run or reach leaves the tree: the macOS code, silent-payment sending, the Liana-shape recovery builder, own-against-own cross-check areas, the typed YubiKey secret and Guided mode's walk-through | 2026-11-14 | Active | repository |
| [F258](decisions/F258.md) | The impact registry keeps only the pairs and what reads them; review rules are a checklist in the reviewer's file and the area documents | 2026-11-14 | Active | repository |
| [F259](decisions/F259.md) | Cryptographic actions carry no fingerprint; a release is held by the cross-check's stamp alone, and the crypto counts stay | 2026-11-14 | Active | repository |
| [F260](decisions/F260.md) | The codex32 booklet's step-through and tracker leave the app | 2026-11-14 | Active | keys |
| [F261](decisions/F261.md) | KEF writes versions 20 and 5 and reads all twelve | 2026-11-14 | Active | crypto |
| [F263](decisions/F263.md) | A multisig setup file with no Format line is P2SH, as Coldcard reads it | 2026-11-14 | Active | wallets |
| [F264](decisions/F264.md) | The Argon Compact Envelope and its test tool live in their own repository; Faraday keeps nothing for them but `faraday-window`'s default feature | 2026-11-14 | Active | standards |
| [F265](decisions/F265.md) | A push to main whose head commit already passed the check (run by hand on a branch) runs nothing again; the caches are still saved by main when a manifest changed | 2026-11-14 | Active | repository |
| [F266](decisions/F266.md) | The Linux Starter always draws its own close button | 2026-11-14 | Active | starter |
| [F268](decisions/F268.md) | Decisions that no longer bind move to history | 2026-11-14 | Active | repository |
| [F269](decisions/F269.md) | costs-lint no longer holds the Costs doc line or its table of mint sites; clippy holds the mints (narrows F69) | 2026-11-14 | Active | speed |
| [F270](decisions/F270.md) | Check a signer takes in Compare two PSBTs: one tile and one Result for two PSBTs or finished transactions | 2026-11-15 | Active, built | signing |
| [F272](history/decisions/F272.md) | An area's glue lives in that area's folder; lib.rs holds none | 2026-11-15 | Replaced by F345 | repository |
| [F273](decisions/F273.md) | A costly press runs in the press or as a job on the worker; nothing is drawn first | 2026-11-16 | Active | speed |
| [F275](decisions/F275.md) | Home's Check tile only where the navigation has no Check | 2026-11-16 | Active | design |
| [F276](decisions/F276.md) | A Seed XOR set and a SLIP-39 set made on the device are counted on a wallet's backup plan | 2026-11-16 | Active | backup |
| [F277](decisions/F277.md) | The Check screen shows its checks as tiles in the grid Tools uses | 2026-11-16 | Active | design |
| [F278](decisions/F278.md) | The sidebar no longer holds a session strip | 2026-11-16 | Active | design |
| [F279](decisions/F279.md) | Ready plans on the backup board: paper only, paper and a vault, two vaults | 2026-11-16 | Active | backup |
| [F280](decisions/F280.md) | Unlocking a vault from the Vaults list lands in the vault | 2026-11-17 | Active | vault |
| [F281](decisions/F281.md) | Timing and memory side channels on the offline device are outside the security model: not looked for, not recorded, not fixed | 2026-11-17 | Amended by F347 | crypto |
| [F282](decisions/F282.md) | A wallet's key is made on Make a new wallet's Keys card, from dice by default | 2026-11-17 | Active | wallets |
| [F283](decisions/F283.md) | Which of the plan's vaults keep a copy of the backup plan is the person's choice | 2026-11-17 | Active | backup |
| [F284](decisions/F284.md) | A hand-started run's tests may be split over several runners | 2026-11-17 | Active | repository |
| [F285](decisions/F285.md) | Make new parts replaces a key's Seed XOR set, and an old part still kept stays on the plan | 2026-11-17 | Active | backup |
| [F286](decisions/F286.md) | Each key of a wallet of several keys carries a check: yours, checked by you or not checked, and the descriptor checksum is not proof | 2026-11-17 | Active | wallets |
| [F287](decisions/F287.md) | A second explanation on a working screen: the info button and tooltip after BIP-48 on Make a new wallet's path row | 2026-11-18 | Active | design |
| [F288](decisions/F288.md) | While a wallet is being made, every way of making its key opens inside Make a new wallet | 2026-11-18 | Active | wallets |
| [F290](decisions/F290.md) | One Files page whether a stick is in or not | 2026-11-19 | Amended by F350 | stick |
| [F291](decisions/F291.md) | Home shows what is loaded, under its search bar and the first actions; the sidebar no longer lists keys and wallets | 2026-11-19 | Active | design |
| [F292](decisions/F292.md) | A control Practice refuses answers a press with one toast | 2026-11-19 | Amended by F339 | design |
| [F293](decisions/F293.md) | A plan whose SLIP-39 set is not its key's keeps that set's placed shares as kept old shares | 2026-11-19 | Active | backup |
| [F294](decisions/F294.md) | The QR vault is removed from Faraday; a code or file made as one is refused as an unknown code | 2026-11-19 | Active | security |
| [F295](decisions/F295.md) | No Cryptography button on the top app bar: the Guide's tab is the way in | 2026-11-19 | Active | screens |
| [F296](decisions/F296.md) | One flow container: one step at a time, at one place, with Your choices beside it | 2026-11-19 | Amended by F351 | design |
| [F297](decisions/F297.md) | The Windows programs link with lld and delay-load uxtheme and dwmapi from System32 | 2026-11-20 | Active | starter |
| [F298](decisions/F298.md) | One menu page container: Home, Tools, Check, Wallets start and Settings in one feed | 2026-11-20 | Amended by F350 | design |
| [F299](decisions/F299.md) | One registry of the forms a key comes in: every list of forms reads it | 2026-11-20 | Active | keys |
| [F300](decisions/F300.md) | Faraday reads back an extended private key and a master seed in hex | 2026-11-20 | Active | keys |
| [F301](decisions/F301.md) | A vault whose passphrase was just set ends locked and is unlocked once with it | 2026-11-20 | Active | vaults |
| [F302](decisions/F302.md) | Home states what is going on in one row, and lists only what needs something | 2026-11-21 | Active | design |
| [F303](decisions/F303.md) | The navigation shows state as badges in the warning colour, orange | 2026-11-21 | Active | design |
| [F304](decisions/F304.md) | Lock, Restart and Power off are one power button at the top right of the top app bar | 2026-11-21 | Active | design |
| [F305](history/decisions/F305.md) | Scan is the navigation rail's FAB, at the top of the rail and the bottom left of the sidebar | 2026-11-21 | Replaced by F312 | design |
| [F306](decisions/F306.md) | A file in both Faraday and on the stick is a green row with a check in both cards | 2026-11-21 | Active | design |
| [F307](decisions/F307.md) | The top app bar names the page on every desktop window, back only below a destination, and the guide is the ? | 2026-11-21 | Active | design |
| [F308](decisions/F308.md) | The guide shows where the reader is: its scrollbar is always shown, its page's title is pinned under the tabs and the "Guide" heading is gone | 2026-11-21 | Active | design |
| [F309](decisions/F309.md) | Create a vault starts on 64 MiB everywhere, has a 128 MiB preset, and names the Pi in its rows | 2026-11-21 | Active | vaults |
| [F310](decisions/F310.md) | A flow's card and Your choices stand as one unit, with Guide's pane beside it | 2026-11-21 | Amended by F350 | design |
| [F311](decisions/F311.md) | The navigation's badges are Bitcoin orange with a white count, in every theme | 2026-11-21 | Active | design |
| [F312](decisions/F312.md) | Scan is the navigation's FAB at the foot of the rail and of the sidebar | 2026-11-21 | Active | design |
| [F313](decisions/F313.md) | Home's page stays still and only its box scrolls; the rail's Home has no place tiles | 2026-11-21 | Active | design |
| [F314](decisions/F314.md) | Home's top row: the search bar and three tonal buttons on one 48 dp row, the box at its width | 2026-11-21 | Active | design |
| [F315](decisions/F315.md) | Home's "This session" card has two columns on wide windows and is raised at the Scan button's level | 2026-11-21 | Active | design |
| [F316](decisions/F316.md) | This session is Faraday's hub: one pane of what is loaded, in a few forms, its place set by the page | 2026-11-21 | Amended by F350, F351 | design |
| [F317](decisions/F317.md) | Menu pages: each section is one flat card holding a list, several to a row on wide windows | 2026-11-21 | Active | design |
| [F318](decisions/F318.md) | Motion: two settings, a style (Smooth motion, Crossfade, Off) and a speed (600 ms by default), that never change on their own; the session pane glides, the rest fades through | 2026-11-21 | Amended by F350, F352 | design |
| [F319](decisions/F319.md) | Your choices stands at the left in every flow; in a flow begun beside the session pane it is the pane's side | 2026-11-21 | Amended by F351 | design |
| [F320](decisions/F320.md) | Every flow that produces something ends with one take-away: QRs and ticked files, one Write to stick | 2026-11-21 | Amended by F351 | design |
| [F322](decisions/F322.md) | Every page is made of panes: what a page may draw | 2026-11-22 | Amended by F350 | design |
| [F323](decisions/F323.md) | Home's card shows everything in the session, in groups; its box scrolls when too short | 2026-11-22 | Active | design |
| [F324](decisions/F324.md) | A flow's pair is one card with an inset divider | 2026-11-22 | Amended by F350, F351 | design |
| [F325](decisions/F325.md) | Work kept out of the app may also be held by a build switch that only Faraday Demo's dev build turns on | 2026-11-23 | Active | standards |
| [F326](decisions/F326.md) | Faraday Demo has a dev build, and only it carries the handwriting reader and ACE | 2026-11-23 | Active | release |
| [F327](decisions/F327.md) | ACE's implementation and test app live in Faraday, its specification and vectors in their own repository; ACE is offered in Faraday only in Faraday Demo's dev build | 2026-11-23 | Active | standards |
| [F328](decisions/F328.md) | The boot import's list stands on Files where On the stick stands; its passphrase step stays a sheet | 2026-11-24 | Active | stick |
| [F329](decisions/F329.md) | The Starter's Appearance and About are rows of Home's Settings, not of the menu | 2026-11-24 | Active | Starter |
| [F331](decisions/F331.md) | Everything raised rests at one level; in a flow the flow's card alone is raised, and the search and the pills stay | 2026-11-24 | Amended by F353 | design |
| [F332](decisions/F332.md) | What can be pressed shows it: a chevron opens, a radio or a box chooses, an icon and a verb act, and a fact looks like none of them | 2026-11-24 | Active | design |
| [F333](decisions/F333.md) | Settings' Mode is a segmented button in its card, and a press on another asks first in one sheet | 2026-11-24 | Active | design |
| [F334](decisions/F334.md) | A flow in progress is a number on its sidebar tab, with no row under it | 2026-11-24 | Active | design |
| [F335](decisions/F335.md) | A silent payments wallet's record is kept in the vault file's `silent` field | 2026-11-25 | Active | vault |
| [F336](decisions/F336.md) | The leak tests look at live memory, the secret types' own wipe and the screen, never at freed memory in general: the freed scan and its named entries go | 2026-11-27 | Active | keys |
| [F337](decisions/F337.md) | A step's fade through from or to a card that shows a secret runs; away from one it reads one kept, wiped copy of the last frame, emptied when its fade out ends | 2026-11-27 | Amended by F350 | design |
| [F338](decisions/F338.md) | The flow container draws Continue from the step's state | 2026-12-02 | Active | design |
| [F339](decisions/F339.md) | Every behaviour many screens share has one owner that a page cannot bypass; a refused press's reason stands at the foot until the next press, Back closes the open sheet first, a press not wired is not drawn, and a flow's card is raised | 2026-12-02 | Active | design |
| [F340](history/decisions/F340.md) | A press whose feature is not wired is not drawn, and the kernel's `wired` module says which | 2026-12-02 | Withdrawn | design |
| [F341](history/decisions/F341.md) | How the panes stand is a setting of three looks, Centred by default; the two sides always end level, content starts at a pane's top, and Guide's pane is always the window's full height | 2026-12-05 | Replaced by F350 | design |
| [F342](decisions/F342.md) | A display narrower than 360 dp at its own density is laid out at 360 dp across its shorter side; the Pi's panel is 359 × 479 dp | 2026-12-05 | Active | design |
| [F343](decisions/F343.md) | Features exchange only messages; a composite reads nothing in a child's state | 2026-12-07 | Active | repository |
| [F344](decisions/F344.md) | The vault features are separate crates under one vault composite; every decrypted vault byte stays in faraday-keys | 2026-12-07 | Active | repository |
| [F345](decisions/F345.md) | The structure is held by the layers: no field count, no list of files with an impl Faraday, no code map | 2026-12-07 | Active | repository |
| [F346](decisions/F346.md) | The new-vault flow's container buttons are held under the touch floor until the flow container's own fix | 2026-12-08 | Active | design |
| [F347](decisions/F347.md) | A secret is kept until a lock: a screen left takes it off the screen and keeps it | 2026-12-09 | Amended by F359 | keys |
| [F349](decisions/F349.md) | A secret shown stays shown under the menu and the guide; a QR on the screen hides every other secret | 2026-12-09 | Active | keys |
| [F350](decisions/F350.md) | Two full-height panes, fixed in place, content centred and still: the three looks go, and between pages the screen only fades | 2026-12-09 | Active | design |
| [F351](decisions/F351.md) | A flow keeps one Your choices from its first step to its end and asks one thing at a time: a pick stands inside Your choices, and a flow inside a flow is more steps of the same flow | 2026-12-09 | Active | design |
| [F352](decisions/F352.md) | Motion is one setting, On or Off, On by default everywhere: On fades every page change and every step and moves what slides; Off is at once | 2026-12-10 | Active | design |
| [F353](decisions/F353.md) | The navigation sits flat: the rail and the sidebar rest at level 0, with no shadow | 2026-12-10 | Active | design |
| [F354](decisions/F354.md) | An address, a transaction id and a key are always shown whole, everywhere: never shortened with an ellipsis, never cut to fit | 2026-12-10 | Active | design |
| [F355](decisions/F355.md) | The kit takes a feature's typed press only at its edge: the drawing body is compiled once and carries a press as its place in the frame's list | 2026-12-10 | Active | design |
| [F356](decisions/F356.md) | A scan from Home lands on Home, with what it brought marked "Just scanned" in the session pane | 2026-12-10 | Active | design |
| [F357](decisions/F357.md) | One ending for each kind of event: what arrives is marked where the person lands, one Pull sheet, a refusal where it was pressed, a file arriving marked, one list of offers for each thing | 2026-12-10 | Amended by F358 | design |
| [F358](decisions/F358.md) | Finishing a flow lands on Home with what it made marked, backing out returns where it began, and a thing's options are Tools filtered to it | 2026-12-10 | Active | design |
| [F359](decisions/F359.md) | A flow on the step-flow runner resumes at its first step not done, with everything it was given kept | 2026-12-10 | Active | design |
| [F360](decisions/F360.md) | One testing standard: a test stays only if it can say what it guards, what would break it and that no other test would, and lints hold the form of the suite | 2026-12-17 | Active | repository |
| [F361](decisions/F361.md) | A string of a rotated codex32 set stays in a vault, named, while its key is not loaded, and goes once it is | 2026-12-22 | Active | backup |
| [F362](decisions/F362.md) | A wallet's chart offers Load with a passphrase for every key not here, short of keys or not | 2026-12-22 | Active | vault |
