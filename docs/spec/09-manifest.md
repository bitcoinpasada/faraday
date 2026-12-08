# The skeleton manifest: crates, modules, types, traits and signatures

**Kind:** Spec
**Open:** the crates whose features are not yet ported, each named in its own **Open:** paragraph, and the tours of 07 §5.1 not yet written. The tree matches the tables.

This section lays out the workspace of `next` from sections 01 to 08: the tree, every crate with
its directory, its `[package.metadata.faraday]` values and its edges to other workspace crates,
the modules of each kernel, kit, application, runtime, adapter, root and tool crate, and the
public items each exports, as Rust sketches without bodies. For the domain crates copied from
`main` it gives the list and the edges cut, not their API. It places every file of the inventory
(`docs/migration/inventory/features/`) in exactly one crate. It is written for whoever builds the
skeleton (the plan's §4, step 3: this manifest compiled, every body `todo!()`) and for whoever
adds a crate later. A shape already given in an earlier section is cited, not repeated. It answers
the questions sections 01, 03, 04, 05, 06, 07 and 08 left for it.

## 1. The tree

### 1.1 The top level

This is `README.md`'s "Repository layout" and the `TOP` list of `tools/lint-tree.sh` on `next`.

| Path | What it holds |
|---|---|
| `core/` | the domain and the port: every crate of `layer = "domain"` and `layer = "port"` (§2) |
| `kit/` | the UI kit, tokens to templates (§3) |
| `app/` | the application: the kernels, parts, features, composites, owners and product crates (§4) |
| `runtime/` | the runtime (§5) |
| `adapters/` | the adapters and the two adapter processes (§6) |
| `roots/` | the root binaries and the tour root (§7) |
| `tools/` | the tool and test-support crates, the lints, the cross-check, references, vectors and the scripts `just` runs (§8) |
| `build/` | the image build and the build list: `main`'s `faraday/image/` (as `build/image/`), `faraday/build/` (as `build/device/`, `build/linux/`, `build/windows/`), `faraday/builds.toml`, `faraday/release-key.asc` and `faraday/faraday.just` (as `build/build.just`, imported by the justfile) |
| `fuzz/` | the fuzz targets: `main`'s `fuzz/` as it is, and `main`'s `faraday/fuzz/` as `fuzz/faraday/`, each its own workspace with its lockfile |
| `third_party/` | vendored crates, each with its patches (`rqrr`) |
| `supply-chain/` | cargo vet's audits and exemptions |
| `docs/` | what is true now or still to be built |
| `.github/`, `.config/`, `.claude/` | as on `main` |
| files | `.gitignore`, `CLAUDE.md`, `CONTRIBUTING.md`, `Cargo.lock`, `Cargo.toml`, `LICENSE`, `README.md`, `SECURITY.md`, `deny.toml`, `justfile`, `rust-toolchain.toml` |

`main`'s `faraday/` is gone: its crates are placed by layer, and its `faraday/tools/*.py` and
`stage-release.sh` move to `tools/`. **Decision: the domain keeps `main`'s directory name,
`core/`.** Reason: `main`'s rule "`core/` is Faraday's own code" carries (08 §3.7), and sections
05 and 08 already name `core/` paths. Turned down: `domain/`, which would rename every path the
carried documents cite.

### 1.2 Naming

- A crate's directory is its layer's directory, then for `app/` its role's folder, then the
  crate's name: `app/features/faraday-decode/`. Copied crates keep their names; `main`'s
  `faraday-shell-api` is renamed `faraday-port`, and `faraday-ui` and `faraday-draw` are
  rearranged (§3).
- The sketches of sections 03 to 06 name an application crate by its short name (`device::Page`,
  `create::MakeWallet`). The short name is the crate's name without `faraday-` and without
  `-area`, imported as `use faraday_wallets_area as wallets;`. No dependency is renamed in a
  `Cargo.toml`, so `lint-layers`' module rule and V7 read exact paths.
- A crate's enum of its screens is `Page` (06 §4.2); the presentation kernel's trait of the same
  name is always named by its path, `faraday_present::Page`.
- The composites of the device composite carry `-area` (`faraday-keys-area`) so that none takes a
  domain crate's name (`faraday-keys`, `faraday-files`).

### 1.3 The workspace manifest and the metadata

The root `Cargo.toml` lists every crate of §2 to §8 as a member (resolver 2), sets
`[workspace.lints.rust] unsafe_code = "forbid"` (U1) and `missing_docs`, and
`[workspace.lints.clippy] allow_attributes_without_reason` denied (08 §3.1), and holds the
workspace's outside dependencies; the U2 crates, which do not inherit the workspace's lints, repeat
`missing_docs` and the clippy lint in their own `[lints]`. **Open:** only `unsafe_code` is set. Each crate carries `[lints] workspace = true`, but for the U2 list (§1.5), and its
`[package.metadata.faraday]` as section 01 §1 gives it, extended with the keys the earlier sections
name: `no_std` (D2), `boundary` (§2.3 there), `wording` (§2.2 there), `owner` (A24), `online` and
`offline` (S8), `ships` (S5), `checks` (07 TS13), `process` (S2), `values` (P4) and `reexports`
(K7). The tables below give each crate's values; a key not given is absent.

It also holds `main`'s profiles as they are: `[profile.release]` with `panic = "abort"`, and
`overflow-checks = true` for `faraday-fat`, `faraday-bip`, `faraday-codec` and `faraday-psbt`,
whose arithmetic on lengths read from untrusted input must stop the app on a wrap rather than read
on at a wrong bound; the per-package speed settings come with the packages they name.

### 1.4 The clippy configuration of each directory

Clippy reads the nearest `clippy.toml` and nothing above it, so each file below holds every set it
needs. `tools/clippy.py` (as on `main`) checks that the copies of each set are identical, that no file holds a set the
table below does not give it, and that it names no path that resolves to nothing. It knows a set's
entries by rules over their paths, kept in the script. The domain's directories carry no io set: D1 is read
over library code only (`src/` outside `#[cfg(test)]` modules) by `lint-layers`' io rule, since
the domain's tests and examples name these paths to read fixtures and to time, and clippy's
`disallowed_methods` cannot be allowed for them without allowing the mint and keys sets.

| Set | What it refuses |
|---|---|
| **io** | D1's names, in the kit and the application: `std::fs`, `std::net`, `std::process`, `std::env`, `std::thread::spawn`, `SystemTime::now`, `Instant::now` |
| **io-rt** | R3: `std::fs`, `std::net`, `std::process`, `std::env` |
| **mint** | R2, R10: `Compute::new` and `Compute::unchecked` (allowed only under `#[expect(..., reason)]`) |
| **keys** | the key boundary and costly-work paths of `main`'s `faraday/clippy.toml` (70 paths: seeds in hand, signing, vault open and seal, master keys) |
| **app** | A16: `AskFor::into_parts`, `ChangeFor::into_parts`, `Effects::into_list`, `Job::into_parts`; R1 and 05 §6: `Memo::new`, `Memo::end_frame`, `Memo::clear`; 04: `Show::new`; R4: `Runtime::record_ink`; the vault owner's gate constructor `Gate::of_vaults` |
| **owner** | A35: `Job::heavy`, `Job::seal`, and the key store's job builders and views (`Keys::job_view`, `Keys::compare_view`, `Keys::compare_view_taken`, `Keys::search_view`, `Keys::passphrase_job`, `Keys::aezeed_job`, `Keys::aezeed_seed_job`, `Keys::sign_job`, `Keys::sign_message`, `Keys::kef_entropy`, the Krux jobs `OpenJob::new` and `SealJob::new` and the seed's `seed_plaintext`, and `StretchJob`'s `open`, `open_within` and `make`) (a feature reads the session's keys for a job through the shared owners, never a copy of its own); A37: the nonce history's changers `Nonces::read_vault`, `Nonces::note`, `Nonces::keep_open` and `Nonces::set_on` (03 §7.5); R21a: `Consent::held`, a consent for a file the person held to save as it is (05 §7.3) |
| **flow** | V12: `FlowModel::new` and its `with_*` methods, allowed in the presentation kernel under `#[allow]` |
| **busy** | V27: `BusyModel::new`, `help::busy` and `help::foot`, allowed in the presentation kernel and the product frames under `#[allow]` |

| Directory | `clippy.toml` holds | Notes |
|---|---|---|
| `core/` | mint, keys | the port included (P6); io is `lint-layers`' (D1). A domain crate with a file of its own refuses `Compute::new` alone: its tests mint with `Compute::unchecked` throughout (or with `Compute::new` under `#[expect]`, as kef's do), which clippy cannot allow for tests alone, and the `unchecked` feature, enabled only by dev-dependencies, keeps it out of shipped code |
| `core/faraday-{bip,crypto,entropy,keys,vault,pgp,sb,kef}/` | `Compute::new`, and `main`'s own file of that crate | `main`'s per-crate copies |
| `core/faraday-{psbt,codec,selftest}/` | `Compute::new` | below `faraday-keys`, so the keys set names nothing they can call |
| `kit/` | io, mint, keys, flow | |
| `app/` | io, mint, keys, app, owner, flow, busy | every application crate but the owners |
| `app/owners/` | io, mint, keys, app, flow, busy | A35's calls allowed |
| `runtime/` | io-rt, mint, keys, app (but the runtime's own calls: the `into_parts` and `into_list` entries and `Memo`) | `Compute::new` under `#[expect]` at the two sites of §5.2 |
| `adapters/` | mint, keys, app | |
| `roots/` | mint, keys, app | |
| `roots/faraday-snapshot/` | mint, keys | the tour root may call `record_ink` |
| `tools/` | mint, keys | `Compute::unchecked` under `#[expect]`; `record_ink` allowed |

### 1.5 unsafe code

The U2 list, by crate name: `faraday-crypto`, `faraday-storage`, `faraday-grant`, `faraday-v4l2`,
`faraday-mediafoundation`, `faraday-window`, `faraday-os-adapter`, `faraday-alloc-count`,
and `faraday-leak-scan`. The stick adapter is not on it: it holds no `unsafe`, as `main`'s stick
shell holds none, and inherits the workspace's `forbid`. The two ioctls it calls (the vblank wait
and the input grab) are `faraday-v4l2`'s `wait_vblank` and `grab_input`, as in `main`'s
`shells/v4l2`. No root keeps `unsafe`.

## 2. The domain and the port

### 2.1 The domain crates

Every crate here is `layer = "domain"`, in `core/`, copied from `main` at `d89dde5de` with its
own tests (D3). Edges are to workspace crates; `main`'s edges are kept but for those struck in the
last column.

| Crate | From `main` | Metadata | Normal edges on `next` | Dev edges | Cut or changed |
|---|---|---|---|---|---|
| `faraday-text` | `core/` | `no_std` | none | none | gains `secret::{SecretText, ROOM}` |
| `faraday-crypto` | `core/` | `no_std` | text | itself, with `unchecked` (its own tests mint with `Compute::unchecked`) | `work::{Hooks, Compute::new(Hooks)}` (05 §5.2) |
| `faraday-bip` | `core/` | `no_std` | crypto, text | crypto | |
| `faraday-psbt` | `core/` | `no_std` | bip, crypto, text | crypto | |
| `faraday-codec` | `core/` | `no_std` (without `decode`) | bip, crypto, text | crypto | gains `otpauth::is_otpauth`, and `pieces`: the one model of a description arriving in pieces (`docs/WALLETS.md` §2), over every form of §3.2 (a share, key lines, a BSMS signer record, a Coldcard key export, a whole description read by `faraday-intake`; a UR arrives as the text `faraday-qr` decodes it to) |
| `faraday-entropy` | `core/` | `no_std` | bip, crypto | none | |
| `faraday-selftest` | `core/` | `no_std` | bip, crypto, psbt, text | crypto | the mount-list read moves to the stick adapter |
| `faraday-handwriting` | `faraday/` | | bip, text | none | no application crate depends on it (F325: compiled out of the app) |
| `faraday-boot` | `faraday/` | | crypto, fat | none | gains `table` (the stick's partition tables and a Pi card's IDs, `docs/STICK-IDENTITY.md` §4.2) |
| `faraday-payload` | `faraday/` | | none | none | |
| `faraday-keys` | `faraday/` | `boundary` | bip, codec, crypto, entropy, kef, pgp, psbt, sb, strings, text, vault | none | ~~forms~~, ~~intake~~; gains `Refusal`, `Makes` |
| `faraday-vault` | `faraday/` | `no_std`, `boundary` | bip, codec, crypto, entropy, text | alloc-count | ~~intake~~ |
| `faraday-pgp` | `faraday/` | `no_std` | crypto, text | none | |
| `faraday-sb` | `faraday/` | `no_std` | crypto, pgp, text | none | |
| `faraday-kef` | `faraday/` | `no_std` | codec, crypto | none | |
| `faraday-ots` | `faraday/` | `no_std` | crypto | none | |
| `faraday-plan` | `faraday/` | | bip, crypto, entropy, forms, strings, text, vault | none | |
| `faraday-fat` | `faraday/` | `no_std` | text | none | |
| `faraday-sqlite` | `faraday/` | | text | none | |
| `faraday-core-wallet` | `faraday/` | | bip, crypto, keys, sqlite, strings, text | none | ~~intake~~ (`network_name` to strings) |
| `faraday-qr` | `faraday/` | | bip, codec, crypto, text | alloc-count, codec, files | |
| `faraday-files` | `faraday/` | | codec, crypto, fat, strings, text | none | its folder `Place` to the desktop adapter |
| `faraday-intake` | `faraday/` | | bip, codec, crypto, qr, strings, text | none | loses `SecretText`, `ROOM`, `is_otpauth`, `network_name` (to strings) and `Refusal`'s session variants (to `faraday-keys`); keeps its own answer, `NotAWallet` |
| `faraday-forms` | `faraday/` | | keys, strings | none | gains the edge to keys (`Makes`) |
| `faraday-paper` | `faraday/` | | codec, crypto, strings, tokens | crypto (`unchecked`) | ~~draw~~ (to `faraday-tokens`); gains `blank::{sheet_blank, codex32_printed}` |
| `faraday-strings` | `faraday/` | `wording` | bip, crypto, text | none | gains `network_name` |
| `faraday-guide` | `faraday/` | `wording` | strings | none | |
| `faraday-samples` | `faraday/` | `online` | bip, forms, text | bip, codec, crypto, intake, keys, ots, psbt, strings, testkit, text, vault | ~~core~~ (normal and dev), ~~host~~, ~~shell-api~~ (dev) |

- **The samples' types** (`SampleKey`, `SampleForm`, `SampleSize`, `SampleKind`, `SampleScript`,
  `SampleWallet`, `SampleInputs`, `SampleHsm`, `Samples`, from `faraday-core`'s `samples` module)
  move into `faraday-samples`' `types` module, over `faraday_forms::Form`. Its copied tests lose
  their `faraday-core` and `faraday-host` edges; a test that needed either is not copied, and is
  named in section 10's mapping. The test wallets they read come from `faraday-testkit` (section
  10 §7.2). This is the one copied crate whose tests change beyond D3's cuts.
- **The moved types' paths:** `faraday_text::secret::{SecretText, ROOM}`;
  `faraday_keys::{Refusal, Makes}`; `faraday_codec::otpauth::is_otpauth`;
  `faraday_strings::network_name`; `faraday_paper::blank`.
- **Who may name `faraday-samples`:** only `online` crates (S8). A press in the device composite
  that loads a sample (Tools' Use a sample, Spend from a backup's sample PSBT, the codex32 walk
  through) sends an `Out` that the online composite routes to the strip, which loads it (§4.7).

### 2.2 Two domain crates that keep a little I/O

`faraday-files` keeps its rules over `Place`; its FAT `Place` is over `faraday-fat` and does no
`std::fs`. `faraday-selftest` keeps its vectors. On `main` the one file of `faraday-vault` that
names an I/O path (`git grep` of the io set's names) is a `#[cfg(test)]` module reading
toml-test's vendored cases; it is test code, outside D1's library code, and is copied as it is
(section 10 §7.1).

### 2.3 The port

`faraday-port`, `core/faraday-port/`, `layer = "port"`, `no_std`, `values = "values"`. Normal
edges: `faraday-text`, `faraday-crypto` (P5). Dev edges: none. Its modules and items are 02 §1's
table, and their shapes 02 §2 to §6. Exports at the crate root: `Event`, `Effect`, `Ask`,
`Answer`, `AskId`, `Request`, `Order`, `Exit`, `Frame`, `Adapters`, `Waker`, `Failure`, and the
modules `event`, `ask`, `order`, `frame`, `values`, `bytes`, `storage`, `host`, `camera`,
`devices`, `system`.

## 3. The kit

### 3.1 Crates

All in `kit/`, `layer = "kit"`.

| Crate | Level | Metadata | Normal edges | Dev edges | From `main` |
|---|---|---|---|---|---|
| `faraday-tokens` | tokens | `no_std` | none | none | `core/faraday-draw/src/tokens.rs`; `faraday-ui`'s `pal`, `theme` |
| `faraday-draw` | atoms | `no_std` | tokens, port (`values`), text, crypto, codec | none | the rest of `core/faraday-draw` |
| `faraday-atoms-derive` | atoms | proc-macro | none | none | new: `#[derive(Pressed)]` and `#[hides]` (04 §2, §11.1) |
| `faraday-atoms` | atoms | | draw, atoms-derive, tokens, port (`values`), text, codec | none | `faraday-ui`'s `lib.rs`, `controls`, `press`, `region`, `hold`, `mark` |
| `faraday-molecules` | molecules | | atoms, draw, tokens, strings, codec, text | none | `faraday-ui`'s `lists`, `parts`, `roles`, `tabs`, `nav::chip`, `stick`, `appearance`, `flow`; `faraday-core`'s `screens/parts.rs` |
| `faraday-organisms` | organisms | `reexports` (§3.3) | molecules, atoms, tokens, strings, guide, codec, text | none | `faraday-ui`'s `sheet`, `menu`, `snackbar`, `tooltip`, `keyboard`, `nav`, `how`, `demo`; `faraday-core`'s `screens/session_pane/`, `ways_in`, `scan_frame.rs`, worksheet, chart and board drawing |
| `faraday-organisms-online` | organisms | `online`, `reexports` | molecules, atoms, tokens, strings | none | `faraday-ui`'s host strip drawing (`faraday-host`'s) |
| `faraday-templates` | templates | `reexports` (§3.3) | organisms, molecules, atoms, tokens, strings | none | `faraday-core`'s `screens/hub_layout/`, `flow.rs`, `flow/`, `screens/menu_page.rs`, the frame of `screens/mod.rs` |

**Decision: the atoms level is three crates: the drawing base, the derive and the controls.**
Reason: `faraday-draw` is `no_std` on `main` and stays so (D2), while `faraday-ui`'s frame and
controls use `std` (`Rc`, collections); one crate would force a rewrite of one or the other.
Turned down: one atoms crate made `no_std`, which rewrites `faraday-ui`'s copied code. **Decision:
the host strip's organism is a crate of its own, `online = true`**, so that no drawing of the strip
reaches the device's graph (S8). The "Demo only" card is drawn by device-composite pages in
Practice and stays in `faraday-organisms`. Both need same-level edges (asked of section 01, K1).

### 3.2 Modules and what each crate exports

- **`faraday-tokens`**: `dims` (every named dimension), `palette` (`Role`, the scheme table,
  fixed colours, stick tones), `type_roles`, `motion` (durations, easing, `STEP_MS` = 300 ms), `elevation`;
  `Theme`, `TextSize`, `Contrast`, `Mode` (light, dark). Constants and their helpers only (K2).
- **`faraday-draw`**: `canvas` (`Canvas`, the call list `Calls`, the ink record `Ink` of
  `Inked` entries, 04 §9), `surface`, `blend`, `geom` (`Rect`, `Size`; `Point` from the port),
  `text` (`Font`, shaping and measure), `fonts` (the baked fonts), `shapes`, `icons` (`Icon`),
  `ease`, `qr` and `picture`:

```rust
/// `qr`: `code` written into `at` on a white square, whole pixels per module, the quiet zone
/// included, centred; each row of modules written straight into the canvas and nothing kept,
/// so no secret's code outlives its frame (`main`'s `faraday-ui` `parts::qr_code`).
pub fn modules(canvas: &mut Canvas, code: &faraday_codec::qr::QrMatrix, at: Rect);

/// `picture`: costs what `faraday_codec::png` costs. `code` with `title` and then each of
/// `lines` under it, drawn in the baked fonts and written as a PNG file; the pixels drawn are
/// wiped before it returns (`main`'s `faraday-core` `picture::labelled_png`).
pub fn labelled_png(c: &Compute, code: &QrMatrix, title: &str, lines: &[&str]) -> Secret<Vec<u8>>;
```

  `labelled_png` takes the compute token because writing the PNG is costly work, and returns a
  wiping buffer because the code may be a secret's (a SeedQR, a codex32 share). Its words are
  its caller's (section 10 §6).
- **`faraday-atoms`**:

```rust
pub use faraday_atoms_derive::Pressed;
pub trait Pressed: Clone + PartialEq + Send + 'static { fn hides(&self) -> bool; }   // 04 §2
pub struct Ui<'f, A: Pressed> { /* 04 §7.1 */ }
pub struct FrameOut<R: Pressed> { /* 04 §7.1 */ }
pub struct Hit<R> { pub rect: Rect, pub target: Rect, pub press: R, pub layer: u8 }   // 04 §7.1
pub struct Scrolled { pub id: Anchor, pub view: Rect, pub extent: Size }             // 04 §7.1
pub struct Pointer<R> { pub at: Option<Point>, pub down: bool, pub focused: Option<R> }  // 04 §7.1
pub enum Laid { Placed(Placement), Room(bool), Fits(bool), Rows(u16) }
pub enum Placement { Stacked, Beside, OneColumn }
pub struct MotionStore { /* 04 §8.1 */ }
pub enum Motion { /* 04 §8.1 */ }
pub enum Turn { Page, Step }                                // 04 §8.1
pub struct ComponentId(/* page Anchor, component Anchor */);
pub struct Shown<'s>(/* private */);          // 04 §11
pub struct PlainRef<'s>(/* &'s Text | &'static str */);
pub enum Offered<R> { Yes(R), Refused(R, Drawn), No }    // 04 V11: a control's press, or why not
pub enum Drawn { Dimmed, AsUsual }                        // the kernel's Refused::drawn answer (03 §10)
pub enum Style { Filled, Tonal, Outlined, Text, Elevated, Error }
pub use faraday_tokens::{Theme, TextSize};
impl<'f, A: Pressed> Ui<'f, A> {
    pub fn new(canvas: &'f mut Canvas, theme: Theme, scale: f32, motion: &'f mut MotionStore,
               pointer: &'f Pointer<A>, ink: bool) -> Self;  // the runtime's only
    pub fn finish(self) -> FrameOut<A>;                     // the runtime's only
    pub fn within<B: Pressed>(&mut self, lift: fn(B) -> A, f: impl FnOnce(&mut Ui<'_, B>));
    pub fn anchor(&mut self, id: Anchor);
    pub fn laid(&mut self, id: Anchor, fact: Laid, to: fn(Laid) -> A);
}
```

  Its modules: `ui`, `frame_out`, `hits`, `focus`, `region`, `motion`, `shown`, `offered`, and one
  per control (`button`, `fab`, `chip`, `pill`, `tag`, `badge`, `check`, `switch`, `segmented`,
  `icon_button`, `stepper`, `progress`, `hold`, `field`, `line`, `rule`, `mark`, `shadow`,
  `frost`), each a `pub fn` over `&mut Ui<A>` and a model struct (§3.4). `focus` holds
  `step`, the Tab order's move (04 §7.1). `Drawn` is the kit's, and the
  kernel's `Refused::drawn` returns it through the presentation kernel (asked of section 03 below:
  the kernel may not name the kit, so `Drawn` is a kernel enum the presentation kernel maps).
- **`faraday-molecules`**: one module per molecule of 04 §12.1's row (`row`, `kind_rows`,
  `options`, `multi`, `chips`, `buttons`, `code_box`, `address`, `pass`, `words`, `pads`,
  `time_zone`, `appearance`, `tabs`, `destination`, `stick_pill`, `status`, `flow_text`,
  `guide_block`, `caution`, `qr`), each a model struct (§3.4) and a `pub fn draw<A: Pressed>(&Model,
  &mut Ui<A>)`.
- **`faraday-organisms`** and **`faraday-templates`**: §3.3.

### 3.3 Organisms and templates: which crate and module holds each

This answers section 04's question.

| Organism or template (04 §12.1, §12.3, §12.4) | Crate | Module | Model |
|---|---|---|---|
| the content organism | `faraday-organisms` | `content` | `Content<'s, A>`, `Block<'s, A>`, `EmptyModel` (04 §12.3) |
| the session pane (rows, the Waiting band, pick rows, vault marks, details, the scan in the pane) | `faraday-organisms` | `session_pane` | `SessionPaneModel<'s, A>` |
| sheets, dialogs, the side sheet | `faraday-organisms` | `sheet` | `SheetModel<'s, A>`, `DialogModel<'s, A>` |
| menus | `faraday-organisms` | `menu` | `MenuModel<'s, A>` |
| the snackbar | `faraday-organisms` | `snackbar` | `SnackbarModel<'s>` |
| tooltips | `faraday-organisms` | `tooltip` | `TipModel<'s>` |
| ways-in | `faraday-organisms` | `ways_in` | `WaysInModel<'s, A>` |
| the navigation rail, the navigation bar, the top app bar | `faraday-organisms` | `nav` | `NavModel<'s, A>` (drawn as the rail by `draw`, as the bar by `draw_bar`), `TopBarModel<'s, A>` (`draw_top`) |
| the viewfinder | `faraday-organisms` | `viewfinder` | `ViewfinderModel<'s, A>` |
| a held device's target (F202) | `faraday-organisms` | `target` | `TargetModel<A>` |
| the on-screen keyboard's panel | `faraday-organisms` | `keyboard` | `KeyboardModel<A>` |
| the guide's pages | `faraday-organisms` | `guide` | `GuidePageModel<'s, A>` |
| the codex32 worksheet | `faraday-organisms` | `worksheet` | `WorksheetModel<'s, A>` |
| the structure chart and the wallet cards | `faraday-organisms` | `chart` | `ChartModel<'s, A>`, `WalletCardModel<'s, A>` |
| the backup board | `faraday-organisms` | `board` | `BoardModel<'s, A>` |
| QR codes and the QR copy grid | `faraday-organisms` | `qr_grid` | `QrGridModel<'s, A>` |
| the "Demo only" card | `faraday-organisms` | `demo_only` | `DemoOnlyModel<'s, A>` |
| Faraday Demo's host strip | `faraday-organisms-online` | `strip` | `StripModel<'s, A>` |
| the screen template | `faraday-templates` | `screen` | `FrameModel<'s, R>`; `draw` (04 §4) |
| the pane container | `faraday-templates` | `panes` | `Panes<'s, A>` |
| the step-flow template | `faraday-templates` | `flow` | `FlowModel<'s, A>` (04 §5) |
| the menu-page template | `faraday-templates` | `menu_page` | `MenuPageModel<'s, A>` |

Each module exports its model and `pub fn draw<A: Pressed>(m: &Model<'_, A>, ui: &mut Ui<'_, A>)`.
The sketches' `kit::screen`, `kit::flow` and `kit::snackbar` are `faraday_templates::screen`,
`faraday_templates::flow` and `faraday_organisms::snackbar`.

```rust
/// `content`: the content organism's `Block::Part` (04 §12.3).
pub enum Organism<'s, A> {
    Worksheet(WorksheetModel<'s, A>),
    Chart(ChartModel<'s, A>),
    WalletCard(WalletCardModel<'s, A>),
    Board(BoardModel<'s, A>),
    WaysIn(WaysInModel<'s, A>),
    QrGrid(QrGridModel<'s, A>),       // Krux's codes and their copy grid (inventory `krux-codes.md`)
    DemoOnly(DemoOnlyModel<'s, A>),   // Spend from backup's sample PSBT (`spend-backup.md`)
}

/// `screen`: the screen template's model. The navigation is one model at every size; the
/// template draws it as the rail, the bar or the sidebar by the room (04 V10).
pub struct FrameModel<'s, R> {
    pub nav: NavModel<'s, R>,          // destinations, Scan, power, the app's name, the lock tag
    pub top: TopBarModel<'s, R>,       // the title, the way back, the pills
    pub busy: Option<BusyModel<'s>>,   // the busy line
}
```

- A step's card is the content organism alone (04 §5's `card`), so every organism a
  step flow's card draws is a variant of `Organism`. A flow whose card needs another organism
  adds its variant here. Held by `ShowFlow::card`'s return type.
- **Decision: one navigation model, drawn as the rail or the bar by the screen template.**
  Reason: V10 keeps the model the same at every window size, and which form fits is the
  template's (04 §12.4). Turned down: a rail model and a bar model, which would make `present`
  choose by the size.

`reexports` (K7): `faraday-organisms` names `faraday_atoms::{Ui, Pressed, Shown, PlainRef,
Offered, Drawn, Style, Laid, Placement}`, `faraday_draw::icons::Icon` and each molecule model a
`Block` variant holds; `faraday-organisms-online` names the same atoms; `faraday-templates` names
the organisms' models its own models hold and the same atoms.

### 3.4 The kit's models

Every control, molecule and organism has one model struct, in its module, with the name and
generics below (atoms and molecules; §3.3 gives the organisms and templates).

- A kit model's name, module and generics are this section's; its fields are those
  of the `main` component its module ports (04 §12.1's places), written when it is ported. A
  field obeys V9 (no coordinate, size or rectangle), K12 (every text a `Shown<'s>`) and V11 (a
  press only as an `Offered<A>`, or as the press itself for a key, a pad's face or a word). So a
  model with `'s` holds text, one with `A` holds presses, and one with neither is a unit struct,
  drawn from the theme alone. Held by the compiler (the organisms and templates name these
  types) and by `lint-layers` (V9).

| Crate | Text and presses, `<'s, A>` | Text only, `<'s>` | Presses only, `<A>`, or neither |
|---|---|---|---|
| `faraday-atoms` | `button::ButtonModel` (04 §12.3), `check::CheckModel`, `chip::ChipModel`, `fab::FabModel`, `field::FieldModel`, `hold::HoldModel`, `icon_button::IconButtonModel`, `line::LineModel`, `segmented::SegmentedModel`, `stepper::StepperModel`, `switch::SwitchModel` | `badge::BadgeModel`, `progress::ProgressModel`, `tag::TagModel` | `frost::FrostModel`, `mark::MarkModel`, `rule::RuleModel`, `shadow::ShadowModel` |
| `faraday-molecules` | `appearance::AppearanceModel`, `buttons::ButtonsModel`, `chips::ChipsModel`, `destination::DestinationModel`, `guide_block::GuideBlockModel`, `kind_rows::KindRowsModel`, `multi::MultiModel`, `options::ChoiceModel`, `pass::PassModel`, `row::RowModel`, `tabs::TabsModel`, `time_zone::TimeZoneModel`, `words::WordGridModel` | `address::AddressModel`, `caution::CautionModel`, `code_box::CodeBoxModel`, `flow_text::FlowText`, `qr::QrModel`, `status::StatusModel`, `status::BusyModel`, `status::ProgressLineModel`, `stick_pill::StickPillModel` | `pads::PadModel<A>` |

## 4. The application

All in `app/`, `layer = "app"`. **The feature base** is the set every feature and composite crate
depends on: `faraday-kernel`, `faraday-present`, `faraday-port`, `faraday-strings`,
`faraday-organisms`, `faraday-templates`; and as a dev edge, `faraday-app-test` (§8). The tables
give only what a crate holds beyond it.

### 4.1 The kernel and its derive

| Crate | Directory | Metadata | Normal edges | Dev edges |
|---|---|---|---|---|
| `faraday-kernel` | `app/kernel/faraday-kernel/` | `role = "kernel"` | port, text, crypto, bip, psbt, keys, vault, plan, forms, strings, kernel-derive | none |
| `faraday-kernel-derive` | `app/kernel/faraday-kernel-derive/` | `role = "kernel"`, proc-macro | none | none |

Its modules and items are 03 §1's table, with shapes in 03 §2 to §9, 04 §3, §6, §8.2, §13 and 05
§1.1, §7.3. The derive writes `faraday_kernel::__private::Sealed` (03 §3.2), so the kernel's
crate name is `faraday-kernel`. The manifest adds these items, which sections 03 and 06 name
without a shape:

```rust
// handle
/// What a scan asks for; the scan answers along the path the composites record from the
/// `Out::Scan` that opened it, as the camera's holder (06 §6.2).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum ScanFor { Psbt, Key, Wallet, Address, Message, Text, Krux, File, Any, Sweep, Cosigner, Xpub(u8) }
/// A feature's ask to show a secret; the device composite routes it to devices, and back (06 §7).
#[derive(Public, Copy, PartialEq, Eq)] pub struct Gate(pub u32);
/// The tools a menu page opens (06 §3.3): one variant per tool-opening `catalog::Go` value of
/// `main` (inventory `features/tools.md`, `check-page.md`), named the same, each added with the
/// feature it opens.
#[derive(Public, Copy, PartialEq, Eq)] pub enum Tool { /* main's catalog::Go */ }
/// A published sample a device feature asks for (`Out::Sample`, §4.4): the online composite routes
/// it to the strip, which loads it and answers the feature that asked; the device app drops it.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum SampleAsk { Codex32, Spend, ToolText(Tool) }   // BIP 93's second vector; the sample wallet's spend; the open tool's text

// nav
pub struct Nav<P: Copy + Eq> {
    shown: P,
    back: Vec<P>,       // Back's pages, the latest last
    forward: Vec<P>,    // what Back left, for Forward
    begun: Vec<(P, P)>, // each flow begun and the page it was begun from (06 §4.3)
}
impl<P: Copy + Eq> Nav<P> {
    pub fn new(home: P) -> Self;
    pub fn open(&mut self, p: P) -> Option<P>;        // the page left, for Notice::Left
    pub fn back(&mut self) -> Option<P>;
    pub fn forward(&mut self) -> Option<P>;
    pub fn shown(&self) -> P;
    pub fn begun_from(&mut self, flow: P, from: P);
    pub fn drop_where(&mut self, f: fn(&P) -> bool);  // the Starter's Page::Demo entries
}
/// The frame sheets by kind (06 §4.4); the stack's order is `Ord`.
#[derive(Public, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrameSheet { Lock, LockAsk, IdleWarn, NewInput, Devices, Power, Guide,
                      Restart, Uninstall, LetThrough, How }
/// Which child holds the camera, recorded by each composite from its children's outs.
#[derive(Public, Copy, PartialEq, Eq)] pub struct Holder(pub u8);
pub struct Frame<P: Copy + Eq> { nav: Nav<P>, sheets: Vec<FrameSheet>, camera: Option<Holder> }

// lock
impl CarryName {
    /// A feature's crate declares each of its names as a `const` (its `CARRY`, §4.4).
    pub const fn new(name: &'static str, first: bool, any_mode: bool) -> Self;
}
/// Where a held file lives: 05 §7.3's `put_file` and `take_files` take it.
pub enum FileBox { Inbox, Outbox }
```

### 4.2 The presentation kernel

`faraday-present`, `app/kernel/faraday-present/`, `role = "present"`. Normal edges: kernel, port,
strings, organisms, templates, text (the step-flow fill's `Text`), pass-field (asked of section 01 below: the read view of the
passphrase part is mapped to `PassModel` here, 04 §12.3), vault and keys (`vault_words`: the one
wording of a vault's refusal and of an unlock that stopped, which every vault page and the boot
import say). Dev edges: app-test. No edge to the
atoms (01 K6): the atoms' items it names (`Pressed`, `Ui`, `Shown`, `Offered`, `Laid`, 04 §2) are
the organisms' re-exports (K7).

| Module | Exports |
|---|---|
| crate root | `Pressed`, the organisms' re-export of the kit's press bound and its derive, which a feature's `msg` names in place of a kit path (01 §5) |
| `stages` | `Present`, `Page` (04 §2) |
| `screen` | `ScreenModel`, `Drawn`, `draw` (04 §4) |
| `flow` | `ShowFlow`, `FlowPress`, the blanket `Present` and `Page` for every `ShowFlow`, `fill` (04 §5) |
| `help` | `offer`, `line`, `busy`, `foot`, `pass_model`, `refused` (04 §2; `Refused::drawn` to the kit's `Drawn`); `busy` is the fill's and `foot` the product frame's alone, refused elsewhere by `disallowed-methods` (04 V27) |
| `lock_read` | `Wiped`, `keys_and_wallets`, `seal_waits`: what a lock keeps and wipes, worded once for the Lock card and the Power sheet from the vaults' read (03 §7, `KeptIn`) |

```rust
pub fn offer<P: Pressed, F: Feature>(state: &F::State, msg: &F::Msg, press: P, view: &View<'_>) -> Offered<P>;
pub fn line<'s>(l: &'s Line) -> Shown<'s>;
/// Called only by the step-flow fill and the product frame (04 V27).
pub fn busy<'s>(running: &[Running], kind: JobKind, show: &Show<'s>) -> Option<BusyModel<'s>>;
/// The product frame's line: the first running job no step flow starts (04 §12.6.3, V27).
pub fn foot<'s>(running: &[Running], show: &Show<'s>) -> Option<BusyModel<'s>>;
pub fn pass_model<'s, A: Pressed>(v: faraday_pass_field::Read<'s>, to: fn(PassPress) -> A) -> PassModel<'s, A>;
pub fn pass_model_keyed<'s, A: Pressed>(v: faraday_pass_field::Read<'s>, to: fn(PassPress) -> A, keys: KeyFn<A>) -> PassModel<'s, A>; // `pass_model` with `KeyFn::root()`: the route a typed key takes (04 §12.6.7)
pub fn pass_field_model<'s, A: Pressed>(v: faraday_pass_field::Read<'s>, label: Shown<'s>, focused: bool, offered: Offered<A>, keys: KeyFn<A>) -> FieldModel<'s, A>; // a form's secret field: its dots or its text shown, its caret where the part keeps it

// flow
/// One line of Your choices, worded by `ShowFlow::choice` (04 §5).
pub struct ChoiceLine(pub Line);
/// The blanket `Present` of every step flow: fills the step-flow template's model from
/// `StepFlow` and `ShowFlow`, field by field as 04 §5's table says.
pub fn fill<'s, F: ShowFlow>(flow: &'s Flow<F>, view: &View<'s>, show: &Show<'s>) -> FlowModel<'s, PressOf<F>>;
```

### 4.3 Parts

In `app/parts/`, `role = "part"`. Each exports `State` (fields private), `Msg`, `Press`,
`fn update(&mut State, Msg, &Ctx<'_>) -> Effects<Msg, Never>` (`Never` is the kernel's, 03 §3.1),
a `Read<'s>` view for its owner's `present`, and `AtLock` for `State`. Normal edges: kernel, port,
and what the row adds.

| Crate | Holds | Adds | Inventory |
|---|---|---|---|
| `faraday-pass-field` | the passphrase field and its eye, the one holder of a typed passphrase (A3) | bip, keys, text, text-field | `secrets.md` (the field) |
| `faraday-text-field` | a text field, its caret and selection, invisible characters | text, forms | `typing.md` |
| `faraday-word-grid` | the on-screen word grid and the wordlist pick | text, bip | `add-key.md` (the grid) |
| `faraday-ways-in` | the ways in to a key (Scan, From Files, Type) and the key-form pick | bip, text, forms, intake, text-field, word-grid | `add-key.md` (the ways in) |
| `faraday-dice` | the computer's dice: the one-die and the five-dice roller (logic and timing; the drawing is the host feature's) | entropy | `randomness.md` (the rollers) |
| `faraday-nonce-check` | the nonce check's findings and rules (a nonce used twice, or used before over another message, read from the kernel's nonce history, 03 §7.5) and Compare's choice and judging of the review's other transactions: logic over explicit inputs, no drawing, no strings | bip, crypto, psbt, text | `decode.md`, `spend-signing.md` (the nonce check; Compare) |
| `faraday-key-making` | making a key: its entries, the words made, the quiz (03 §9.3) | bip, entropy, keys, word-grid, pass-field, crypto, text | `keygen-flow.md` (the making) |
| `faraday-scan-part` | the scanner sheet's state: the decoder's parts, the read card, classification (the one classifier: a code's secret kind and a file's kind, `read_key`) | codec, intake, qr, bip, keys (the key boundary: a WIF, a paperkey and a checksum go through it), forms, crypto, text, psbt, pgp | `scanner-qr.md` (the state) |
| `faraday-secrets` | the Secret out sheet, the text checks (`TextCheck`); takes the classifier from the scan part | scan-part (`classify`, `read_key` and the secret kinds, part to part), bip, codec, crypto, intake, keys, pgp, psbt, qr, text, vault | `secrets.md` |

The text check of `faraday-secrets` (Transfer's Send text, My seed's Compare, a wallet's name;
inventory `features/secrets.md`) answers with `main`'s `text_check::TextCheck`:

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextCheck { Fine, TooLong, Secret(SecretKind), Inside(SecretKind), Partial, SeedHex }
/// The secret a text is or holds: the kinds of `main`'s `scan_read::Kind` that `Kind::secret`
/// names, and `Wallet` for a wallet file holding a secret.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SecretKind { SeedWords, SeedQr, CompactSeedQr, Codex32Secret, Codex32Share, Slip39Share,
                      BadChecksum, Aezeed, Wif, Xprv, UrSeed, Nostr, SpendKey, Paperkey, Totp,
                      Entries, Wallet }
```

**Built:** `faraday-pass-field`: the kinds, the stick rule, the pair, the eye and its wait for a hardware passphrase, its caret and selection (a press, a double press and a drag place them; Left, Right, Home, End, Delete and select all; an edit spliced through `SecretText`), the wipes, and its `Read` (which the presentation kernel's `pass_model` maps to the kit's `PassModel`, whose box and eye are offered or not).

**Built:** `faraday-secrets`: who may read a file (`exposure`; `classify` and `read_key` are the scan part's, re-exported), the text check (`check`, `TextCheck`, `SecretKind`, which refuses what the scan part's classifier calls a secret) and the Secret out sheet's state and messages; the sheet's write to the Outbox is the session's `PutOutbox` change, which the session owner serves; the unprotected file goes to the Outbox with `PutOutbox { secret: true }`, as `main`'s `outbox_secret`, and `main`'s `made` (a convert set's public facts) has no place until the convert feature is built.

**Built:** `faraday-scan-part`: the kinds a code read is (`Kind`: what it is, whether it is a secret, the form it routes to, and `asked`, which kinds a scan for each `ScanFor` takes, and `loads_a_key`, which of them a stick in the way refuses), the one classifier every scanner goes through (`secret_kind`, the message scanner's `message_secret_kind`, `public_kind` for what Files would file it as), a scan's parts put together (a multi-part UR that restarts on a part of another message and refuses a stray text, BBQr and Specter's numbered parts through `faraday-qr`'s assembler, a whole transfer taken in by `faraday-intake`), every refusal of the scanner as a value (`Why`: a secret named and never taken, BBQr malformed, another transfer, conflict, too large, too long, an envelope's, a UR registry type's) and the line worth saying (`Note`: progress with the parts missing, a new UR, too fine after three passes of the whole frame), and the read card (`Card`: its facts, its ways over by kind, the eye on unrecognised text, Scan again, and a way that loads a key left alone while a stick is in), Paste (`State::paste`: the clipboard's text read as a code of the scan, an empty one said, a seed's words, a SeedQR, a private key and a share named and refused where the scan loads no seed, only a private key where it does), a lock dropping the whole scan, and its `Read` view. The part holds no wording. **Open:** `faraday-scan-part`: a pasted WIF is refused on every scan but Sweep's; the ways over that need a loaded wallet (an address found, looked further for, made a wallet of, signed from); the facts the card gets from keys or the session (a seed's key fingerprint, a PSBT's inputs and wallet, a wallet's shape, a setup code's names, a Krux code's header; the owner gives what the ways depend on in `Around`); the hint to hold the code square-on (it needs the frames' time); the dispatch by purpose that `main`'s `scanned_here` ran before the classifier (message, tools, codex32, GPG restore, sweep, signer check, seed compare, OTS, multisig, Check my copy and Convert) belongs to the features that ask.

**Built:** Back over the open sheet is its Cancel and any page left for another (a page of the device, or a vault page whose GPG key offered its revocation) closes it and wipes its state, on the device and in Faraday Demo (the product, or `faraday-online` for Demo, tells the composite by `Msg::SecretsLeft`, as it does for the keys and wallets pages). `faraday-device` hosts the Secret out sheet: `Msg::Secrets` carries the part's messages (a secret offered, an ask for the hold, the answers to its saves) and `Press::Secrets` its presses; the composite's state holds the part's `State` marked typed, so a lock wipes it and `holds` counts a secret waiting; a press while no sheet is open does nothing, and an offer or an ask for the hold opens it; Unprotected is followed by the part's `UnprotectedOn` with the medium's noun; the sheet is drawn over the page that sent it as `Over::Secrets` (`main`'s two sheets: where the secret goes with its forms and Unprotected, and the hold of Save without encryption?), its saves go to the session as the part sends them (`PutOutbox { secret: true }`, the vault's `Put`), and what a press finished wipes the sheet's state, so nothing of the secret stays in the composite once it is done. **Open:** `faraday-secrets` and `faraday-device`: only Convert offers a secret so far, through its Save (its `Out::Secret`, boxed, lifted by the keys area and opened as `Msg::Secrets(Offer(..))`; a set's public facts ride on the `SecretOut` and are recorded by `RecordSet` once the sheet says the files are written; the sheet's `Finished` is read for that alone) (`SecretOut`, `Keep`, `SecretFile`, `Ack`, `Then` and `Plain` are now the kernel's, in its `secret` module, and `faraday-secrets` re-exports them; the one `Out` variant that carries a `SecretOut` is not added: `Top` is matched without a wildcard in the runtime, and a feature's own `Out` is that feature's, so each is a change of its own); the sheet draws no word for a refused Outbox write (`Answer::OutboxRefused`: the strings have none), no Save into the vault's name (the sheet draws none, though the vaults read has `name_of`), no "the vault holds it already" line, no make-or-unlock-a-vault way when none is open and no ticks for the key record's codex32 set and BIP-85 origin (`Press::Field`); no confirmation after a save (`main`'s "X is in <vault>" and "X waits for the stick, unprotected"; the part's `Finished` is dropped, so the two copies left by an Outbox file that could not be removed are not said either), nothing that takes `Finished::ToVisit`, `Held` or a Cancel that hands back, and no lock icon in the warning colour on the sheets' titles, "sealed" in the ok colour or "unprotected" in the error colour.

**Built:** `faraday-text-field`: one field's text (`SecretText`, wiped at a lock), its caret and selection, the window of it in view (`WINDOW` characters each side of the caret, worked out when the text or the caret changes and only read while drawing, as are the caret and selection in it), Shift, a press, a double press and a drag, Up and Down on a field of several lines, the caret's blink (main's `caret_on`, which no frame reads: the frame's caret blinks from the runtime, `docs/MOTION.md` §3.8), and the marks drawn for invisible characters (`visible`, `first_line`). A control character is no key, a Latin word field takes ASCII letters and space only, a number field the digits 0 to 9 only (`Rules::digits`), a field may start filled (`State::filled`, counted as typed and wiped at a lock as any field), and a capped field that would take less than was typed keeps the original text; the Krux form is never typed (`typed`).

**Open:** `faraday-text-field`: which field typing goes to on each screen (`main`'s `typing_target`, `can_show`) is each owner's, with the owners' features; the field's lines drawn by the last frame reach it through the owner's `Msg::Drawn`, and the wrap cache of a signed message (`Shown`) and a flow's choice row are the kit's.

**Built:** `faraday-key-making` and `faraday-keygen`: the making of a BIP-39 key from dice (each procedure and flip mode), coin flips, playing cards, hex digits or this device's generator (asked by a press, never otherwise); the words it makes (checked against the published vectors); the quiz with its skip that takes two presses; Lock in's gate (the words made, the self-test passed, the passphrase pair equal where the key asks one, the eye having shown a hardware-typed passphrase once; Practice refused, a stick named on the card as `main` words it), which sends `AddKey` and then `Hold`; New key's steps Start, Length, Source, Enter, Key, Words and Quiz with Back stopping at Key once locked in; a key typed on the page (`Own::Key`, from the keys area's `Page::KeyGen` arm: Enter is the flow's Forward, which does nothing on Length; on the Entries step the keys `main`'s typing box took for each source are the press the pad sends: a digit a roll, or a die's flip where the dice are read as flips (any other digit is refused by the roll's own check), H, T, 1 and 0 a flip, a hex digit, a card's rank then its suit letter, and Backspace is Undo); each step's forward control through the flow container (a press on a count or a way moves on, Make the words, I wrote them down and Done are Next); and a lock that wipes every entry, the words, the passphrase pair and the quiz.

**Open:** `faraday-key-making` and `faraday-keygen`: the Device source's "Waiting for randomness" button (F102), disabled while the generator's answer is awaited, where the Entries card draws the generator's own button, Quiz's typed 1 to 4 (`main` answered with them; they are dropped) and Delete as Undo on the Entries step (`main` read Delete as Backspace; it is dropped), the Mix source and the camera, the dice strip and Words so far, the Check card (SLIP-39 only), making SLIP-39 shares (not offered), the codex32 hand-off's cards (`codex-shares`), typed words and a scanned SeedQR (Add a key's, `Out::AddKey` and `Out::Scan` hand them over), the Pull sheet at the flow's opening, the result card of a key made from Tools, Practice's swap of the key made for the next sample, the Pull sheet's gate of 06 §7 (a stick in the way refuses the press at Lock in and the session refuses `AddKey` too; the sheet opens when the Pull sheet is ported), the passphrase typed with the on-screen keyboard's own fields, and the dice and coin pads as the kit's pads (an app crate cannot name `Face`, `Look` or `Listed`: the organisms re-export them).

**Built:** `faraday-convert`: the model, rules and refusals of Convert a seed for a loaded key: the rows and which keys each applies to (SeedQR and Compact SeedQR for English words, 12 or 24 of them; Starts and Seed XOR for English words; SLIP-39 for 16 or 32 seed bytes; codex32 for any seed; the 64-byte SLIP-39 and a key with no words not offered), the settings' bounds (Seed XOR 2 to 4 parts, codex32's BIP-93 shapes with a refusal that says why, SLIP-39 groups, a shape the draw cannot pay for not taken), every conversion made with `Reveal::PaperForm` and a SeedQR shown only when it reads back as the same seed through the scanner's decoder, the randomness ask answered by ticket (a stale or late answer dropped, the key found again by its fingerprint), the eye, the parts, Check my copy and Compare (printable ASCII, constant-time, the stick's refusals), the lock's wipe and the idle warning's closing of the eye.

**Built:** `faraday-convert`'s screens and the keys area's wiring: the From card (a row for each loaded key with how it was loaded, and under them its ways in, drawn by the ways-in organism: Add a key, whose press the keys area opens as its own Add a key), the To card (a row for each target the key allows, a row that only says why a form is not offered, a target that draws randomness refused in Practice), the Settings card (Seed XOR's parts, codex32's shares needed (0, the secret alone, or 2 to 9) and made (from needed to 31; one string while needed is 0), each step past them drawn and refused with why, and SLIP-39's groups, shares needed and made, a plus the draw cannot pay for not offered, and Make), and the Result card (the value hidden until Show is pressed and the device check has answered it, the code or the text, the parts, the Standard, Restores in, Fingerprint, Word list, Paths and Passphrase facts, the line saying it did not read back or cannot be written, Check my copy and Compare, Another and Done); each card's presses are offered by the one gate. Show asks the device check (`Out::Reveal` under the gate its reveal part mints, answered by `Own::Reveal`; `main` showed it on the press), which refuses more than `main`. The keys area builds the flow (`built::CONVERT`), gives it the device check's answer, and opens it on a key chosen (`Msg::OpenConvert`; no page sends it yet).

**Built:** `faraday-convert`'s LND aezeed source: the typed words and passphrase (`Own::ReadAezeed`, moved on to the session, `ReadAezeed`) are read by the session owner as a stoppable job and held as the source of a conversion, never as a key; its answer by ticket (a stale one dropped) makes the aezeed the source (`Keys::AEZEED_SOURCE`) and opens To, a refusal is a note (the words' count, a word off the list, the keys' own words), the rows apply to its facts (no words rows), every conversion reads it from its own place as `main` did (a SLIP-39 set is sized for its 16 bytes), the Result card shows its birthday, the plain fingerprint, LND's paths and the on-chain-only channels line, the From card lists it as a row that opens To, and the flow owes the session a forget from the moment it asks a read or chooses the aezeed until it sends one: a reset (a change of the keys) keeps the debt, so the next `Notice::Left` sends it, and a cancel sends it at once through the runner (`StepFlow::owes`), where no page behind Convert sends a `Notice::Left` (a lock drops the aezeed with the keys). The session owner refuses a read before the self-test has passed or with a stick attached, before any work.

**Built:** `faraday-convert`'s SLIP-39 set source: a typed share (`Own::HoldShare`, moved on to the session, `HoldShare`) is held by the session owner with the shares before it, never as a key, and its answer by ticket (a stale one dropped) makes the set the source with From done once an action is offered; a refusal is a note in `main`'s words (a short or foreign share, a bad checksum, a member typed twice, a stick, Practice, a published sample set). The flow sees only the set's facts (identifier, groups, thresholds, the members typed, whether it recovers). To offers `main`'s three actions and no conversion row: Add and Replace once a group has its quorum (Settings: the group and member number; the share made is `Keys::slip39_set_share`, read back by the keys), Rotate once the set recovers (Settings: shares lost per group, every share pressed destroyed, the new set's shape; it draws randomness by ticket and again, up to eight times, where the old identifier came up; `Keys::slip39_set_rotated`), refused while the set may be in other hands. The Result card shows the share or set, its Standard, the set's passphrase fact and, for Rotate, the old set. The flow owes the session a forget (`ForgetSet`) as it does for an aezeed, kept across a reset, sent at Start again, another key, Another, Done, a cancel and the page's leave; a lock wipes the set with the keys.

**Built:** the session owner's record of a set made: `RecordSet` (`faraday-session` `records.rs`) sets a held key's Seed XOR or SLIP-39 set, or replaces the one a Rotate rotated, from the facts `faraday_convert::facts_of` works out (public values only); refused as `main` left it unrecorded (no such key, a set of the kind kept, facts the layout cannot hold, a rotated set that kept its identifier). Tests: the owner's `set_records`, Convert's `set_facts`.
**Built:** `faraday-convert`'s codex32 split is passed the identifiers other sets on the device carry (`taken.rs`: the set of each held key and the codex32 share and key records of the open vaults, read through the view), so a set made here never draws one of them; test `taken_ids`.
**Built:** `faraday-convert`'s vault key source: the key records of the open vaults whose key the session does not hold are listed under From beside the loaded keys (the fingerprint and the record's label, else "Seed", "In vault {name}", the vault's name as the vault owner shows it), read from the vault owner's `vault_keys` (the fingerprint each record loads as, a passphrase kept alone applied, worked out in a light job of the vault owner, one vault at a time, for each vault opened or changed, so that the rows lag an edit by the job and are listed again on the vault owner's `Changed::Keys`), so that Convert stretches nothing; a key held is listed again once it leaves the session; a press asks the session owner to load that record (`Own::VaultKey` by ticket, a stale answer dropped, `LoadVaultKey`) with the passphrase the record stores, as the vault's own Load does and where keys may load (a stick refuses the press itself, the self-test and the keys' refusals are notes); the key loaded is the source and To opens with the note "{key} loaded from {vault}". The vault stays open and unchanged, a load whose vault closed or was edited while it waited is answered gone, and the flow holds no words.

**Built:** `faraday-convert`'s Save: a result is offered to the Secret out sheet as `Out::Secret(Box<SecretOut>)` under main's file names (the fingerprint, the form, one file for each share of a set, a SeedQR as an unlabelled picture), refused where nothing is made (and so in Practice, which makes nothing); the value stays in the flow until its card is done. The keys area lifts it as its own `Out::Secret`; the device composite opens the sheet with it, keeps the set's facts apart from the sheet in `Recording` (wiped at a lock) and sends `RecordSet` when the sheet finishes with `SavedToVault` or `Unprotected`, dropping them for any other ending. Convert's picture of a SeedQR carries no label (main's carried the fingerprint and word count).
**Open:** `faraday-convert`: Save's SeedQR picture carries no label (main's carried the fingerprint and word count; a labelled one needs `faraday-draw`); the typed aezeed's entry card (words and `pass_field` passphrase, which send `Own::ReadAezeed`) and the SLIP-39 set's entry card (the share's field, which sends `Own::HoldShare`, with Tab completion); Check my copy on a SeedQR by the camera (`Out::Scan` is sent by nothing); the codex32 split's list of identifiers taken (`taken::ids`: the sets of the loaded keys and the open vaults' codex32 share and key records) lacks the Add a key form's strings and the plan's answers, which no part lends a feature yet; the From card's aezeed way and Other forms (its ways-in draws Add a key only), which have nothing to open until the aezeed's entry card is; the stick's arrival closing a typed share (no entry card draws one yet).

**Built:** `faraday-vault-list` and the vault composite: Make a new vault as a step flow on the flow container (`NewVault`, FLOW-CONTAINER §8: Size, Opens on, Unlock cost, then Name and passphrase through `faraday-pass-field`, the size row standing for the two after it until Customise; Enter on the last box is Create vault's press; Create vault is the container's Continue on the last card, Cancel and the busy line are the container's, the summary of what will be made stands under Your choices, and an item that waits for the vault gives the card its "Then:" chip, which goes back to the item's page), the order of Create's refusals, the cost and its estimates, the strength line, the file name a vault gets, the draw, the stretch job and the Outbox puts of a made vault and its drawn key file (the key file with `PutOutbox { secret: true }`, as `main`'s `outbox_secret`; it stays in the Outbox if the vault's own put is refused, as `main` kept it), the Opens on and Unlock cost cards Customise opens, the warnings about the cost in its summary, a failed make worded by the vault crate's refusal, a note for a New vault press while an abandoned make runs, the named way past the sheet in the session (`AddKept`), a lock wiping the form and its dice rolls, a key file chosen from Files for Create (a file of Files that is not a vault: an Outbox file named in a press is refused; read at the press where `main` reads it, after the passphrases and before the memory, and refused as Unlock refuses it, in the words `faraday-keys` gives both; the vault is written under its key, unlocked once with it, and the file leaves Files with the vault), the list of vault files in Files, and the composite's answers to `Put` (`NoVault`, while no vault can be open) and `Close`; each vault file's card in the wide tile, with View contents while it is open and Unlock while it is locked, and its row in one column (the phone-size window and the Pi), which opens the same way; while exactly one vault is open, its marks on the pane's key and wallet rows ("In a vault", "Words in a vault", "Not saved", read in the composite's update) and Save under a key not saved, which puts the session key's record into the vault with every check of a put, only for a key a vault can hold (one with words or seed bytes; a key of a master xprv alone keeps its "Not saved" with no Save), and none on a read-only vault. **Open:** Faraday Demo's "Use a sample" on the empty list (it shows once `Mode::samples` is given and something answers the press, none does yet: the online composite drops every sample ask); `made`'s early returns are tested when the page is wired (the key file before the vault and its `secret: true` mark are tested); the card's Lock (no top state reaches the app's Lock with its Lock sheet: the device product's root has no hook for it, and a `Top::Lock` would skip the sheet), the open card's count of unsaved changes, the locked card's "Locked · not written yet" for a vault made and still in the Outbox (the card reads "Locked"), Save's "none on a read-only vault" untested (no read-only vault fixture in the product tests), Save under a wallet's row of the pane (nothing builds a vault wallet record from a session wallet), a Save refused for room or a share asked first (the list has no refusal line, so the press does nothing), the dice entry itself (the randomness feature's; Create takes its `Used`), the key file dialog on the form (the presses that make, choose or drop one exist; no row draws them yet), the memory dialog, the currency lines, a stick's vaults.

**Built:** `faraday-vault-unlock` and the composite's keeping of what it opens: the page, drawn by the composite while a vault is picked (the vault picked, the passphrase through `faraday-pass-field`, a key file chosen from the files of Files that are not vaults, an Outbox file or a vault named in a press refused, Unlock and Back), the refusals in `main`'s order (a stick in the way or the self-test not passed, an empty passphrase, a key file gone or refused as empty, a vault or damaged, then the memory this computer has free read at the press), the passphrase taken at the press and the form frozen until the job ends, the heavy stretch job with the open's own memory limits worked out from what is free read again once the vault and the key file are held, a stick arriving emptying the passphrase, the answer's wording (a wrong passphrase reads differently when a key file was tried), a stick put in meanwhile refusing the answer and giving a made vault's key back, a stale answer dropped, the made vault unlocked once with its key file's key moved from the list (F301) and its summary written, the list's Open, the same vault from another copy refused naming the open one, the key file taken out of Files once a vault has opened with it, and a lock closing every open vault and wiping the key a made vault held, a press while a press is under way refused with one note (A26). **Open:** the key file dialog as a sheet (the rows are on the page), the older-copy dialog and seal counts (the seal's), the kept summaries' encoding (the seal's), the Load sheet (inside a vault), flows that wait on a vault. `faraday-vaults` takes `Msg::UnlockAsked` (`Top::UnlockAsked`): a vault the boot import brought, by the Inbox file, its name and the passphrase typed on the import's page as a wiping text, which `faraday-vault-unlock` starts by its own job as a press of Unlock for that file (`Msg::Import`); one ask is kept with its ticket, ended by an answer, a second ask or a lock. A try that ends with the vault locked (a wrong passphrase, memory, a stick in the way, the vault open already, an unlock already under way, the page left, a lock that stops, or a vault just made picked over it) gives `faraday_vault_unlock::Out::NotOpened` with the answer, and an opened vault is kept, shown and offered its Load as any other; either goes up as `Top::UnlockAnswered` with the ticket.

**Built:** `faraday-vault-contents` and the composite's showing of it: the page of an open vault (its tabs when more than one is open, the read-only line, the items the vault could not read, the kinds a vault holds with their counts, the records of the kind chosen with their headings (a passphrase record by its key, a recovery sheet by its name, a wallet share as `main` worded it), a key's fingerprint and word count worked out once for each version of the vault, a record's page with its public facts), search over the public titles of Wallets, Entries and GPG keys, the eye of a key's words and passphrase, a passphrase record, a note's text and an entry's password, notes and TOTP secret, each a flag whose text is lent from the open vault each frame it is drawn (`OpenVaults::lend`, `Reveal::VaultLent`) and never kept, except a key's words, which cost a parse and are worked out once and held while shown, on the selected record's own page and never while something is put over it, wiped when hidden, when another record or kind is chosen, when the page is left, at Hide and at a lock; the page opening at the end of Unlock and from the list's Open on a vault already open; a lock leaving no page and no current vault; every sheet that comes over the page, Devices and New input included, takes the secrets and the notes' first lines off, and they stay off after it is put away; a press that waits for the device check stays. A note's list row shows its first line, up to 40 characters, and "{n} characters" under it, lent from the vault and drawn as a secret, as `main` drew it (Notes has no search bar; the owner decided this, 2026-11-30), but only once the device check has answered for Notes (`Out::Reveal`, asked when Notes is chosen and again after a hide): until then, and while a capture or remote device is held, the row reads "Note" with the count. The eye asks the device check first (`Out::Reveal`, answered by `Cleared`); the vault composite asks with gates of its own (in the vault owner's own space of gates) and answers the child that asked, so an eye, Show as QR and a note's first line show once the check answers, at once or after the Devices sheet. The Load sheet an unlock offers (a card for each wallet with the seeds the vault keeps for it, the Keys card, everything that loads at unlock ticked, Load ticked, Not now, a choice among several kept passphrases), a key page's Load, Load with a passphrase (the passphrase taken at the press and held nowhere, a key the wallet that asked does not lack refused), the keys worked out in a job over the open vault and added to the session as `AddLoaded`, then the wallets as `AddKept`, every refusal before the sheet standing and the answer dropped where the vault, the page or the scope is no longer as it was, Load refused (and drawn so) until the self-test has passed and with a stick in the way, a key page's "In this session" line, Open the key, Back it up and Convert once the key is loaded. The item forms: an entry's and a note's, each filled from the record when edited, a title, a username and a URL held as text and a password, notes, TOTP secret and a note's text each held by `pass_field` alone (wiped when the form is given up, saved, the page is left or a lock comes, and on a stick's arrival), no secret on show while a form is up, Add and Add kind (the empty vault's buttons included), Edit, Rename of the vault, Delete by hold, Load at unlock (not for a key a wallet of the vault names, F62) and Trim, each refused as `main` refused it (a read-only vault, a stick for an entry's or a note's form, each refusal of `vault_form_save`). The page never writes: it hands an `Edit` up and the vault composite makes it on its store and counts the vault as changed only where it was made, then answers the page; the composite's children read the open vaults from its own state while it updates, where the runtime lends the vault owner's own update the empty readers. Copy to and Move to on an item (a read-only vault offers Copy only): the sheet of the other open vaults, each dimmed with its reason where it cannot take the item (read only, holds it already, no room, memory short, a ring of pending moves), the locked vaults whose file is in Files, a new vault, the keep choices of a seed's codex32 set and BIP-85 origin, the dialog a move always puts up and a copy that leaves data behind, the dialog before a second share of a set is saved (the record held, never cloned or shown in `Debug`, wiped with the dialog), a copy or a move handed up as one edit that the composite makes with the record put into the target before the item leaves the original, so a move whose second half fails leaves the item in both vaults, each vault counted only where the store took it, and the original sealed after the target and let go unsealed with it (a lock that lets the target go lets the original go too, and the Lock sheet names the original with its target, so a move never leaves the item in neither file); an item waiting for a vault to unlock or make ends its wait when that Unlock or Create ends with no vault, when the page is left or at the next press on it; a vault unlocked for the item judges it as an open vault, and a changed original, a sheet of the page standing or a refusal (memory short says the MiB it needs) is toasted with its reason while an original or a target no longer open ends with no word. Save to a stick (a key page's and a wallet page's popup: a key's `seed-{fingerprint}.txt` and, for English words, `seedqr-{fingerprint}.png`, both ticked, made only when Save is held from the record and never held before, and written to the Outbox as secrets let out only past the hold that saves without encryption; a wallet's descriptor, Bitcoin Core and, for a multisig script, BIP 129 files, public, made when the popup opens and written at once), and the ⋮ menu's Key file (Make a key file drawn from the session's randomness, the store making the key and its KeePass document and the `.keyx` put in the Outbox as a secret under the vault's name with a free number, a refused put taking the key back; Choose a file read at the press and a refused one named; Remove key file): the key file is a change the next seal writes and the store counts for the lock; the composite keeps the `.keyx` of a made key and the file chosen with the vault's identifier, and by the seal's outcome a sealed vault keeps its `.keyx` and sheds the chosen file from Files while a vault let go unsealed (still open when the lock's Close is answered, the seal closing a vault only as it seals it) has its `.keyx` removed from the Outbox before the answer and keeps the chosen file, and a made key whose `.keyx` was taken out of the Outbox is taken back before the seal. Export for KeePass on an entry's page, from any vault, a read-only one too: the passphrase typed twice through `faraday-pass-field` (at least eight characters, and Seal and export offered only while the two agree), the session's bytes in one draw for the file and its entries, the new file sealed in a job at the first memory step, three passes and four lanes, put in the Outbox sealed beside a file of its name and never over one, then the check that opens it once more under the passphrase typed again (Check or Skip), a wrong one saying so and leaving the check up; a BIP-85 password goes out titled "Password" and without the line that names its path; the file written is held only until the check ends and is wiped, with what was typed, at Skip, at Cancel, when the page is left and at a lock; the prompt takes the place of the entry's actions while it is up, and a stick arriving empties what was typed. **Open:** the device product routes typed characters, Backspace and Enter to the vault pages, not Tab (the focus ring) and Escape (Back goes first), so a form's Escape cancel is by its button; the gate on opening the page, View contents on a copy of an open vault under another name (it goes to Unlock and is refused there), the GPG key's revocation form and the flows that make a GPG key or Secure Boot keys (Add of either does nothing here), the panel Add of a key or a wallet puts up (it names what is to be saved and holds nothing yet: Save a key and Save a wallet come with the keep choices), scan and import of entries, the copy sheet and its dialogs (`faraday_vaults::sheets` offers the Load sheet and the sheet of seeds kept with no passphrase, which the device product draws as `Over::Vaults`), the boot import's, a signer check's and a flow's own Load (the sheet is offered to an unlock from the Vaults tab only), a wallet card's key ticks (`AddKept` carries none), the list rows' own Load, the Open the key, Back it up, Convert and Open in Wallets targets (each is an `Out` the vault composite drops: the device composite's pages for those areas are not built, so the frame has none to show), the sheet of seeds with no passphrase's opening by the wallets area (`Msg::PassSeeds`), Save to a stick's wallet files other than the descriptor, Bitcoin Core and BIP 129 (the QR picture, Sparrow's, the hardware signers' multisig config: `main` made them in `public_files`, which is not ported) and a key's SeedQR picture without its fingerprint title and label (`main`'s labelled picture is not ported), the Outbox's own removal of a pending `.keyx` while its vault seals and the writing of a `.keyx` to a stick (a written file leaves the Outbox, so the take-back of a made key whose `.keyx` is gone would take back the key of a `.keyx` the person wrote to a stick: the change that sends `MarkWritten` must port `main`'s `written`, striking the pending entry off before the file leaves the Outbox; `outbox_may_remove` and `written` belong to Files), the GPG and Secure Boot item rows and the rows of a wallet's actions, the unreadable items' faults, the seal count and the Lock button of the head, and the Codes screen's entry points. Of copying and moving: a vault made for the item (a new vault's form, which the contents page covers while it is up), the sheets that keep choices are asked on when a session seed is saved (Save a key, a backup's Save and a wallet flow's copy, and the secret sheet's Save into), a wallet or backup flow's own record of what a moved item held, the Lock of one vault refusing while an item moved out of it waits for its target, the sheet that stands over the page being any sheet of the frame (the view carries no sheet of the frame, so only this page's own are read), a locked vault's file matched by its name where `main` matched it by the file's hash, and the memory this computer has free said beside the memory a copy needs, and the KeePass export's check opening the file without the memory this computer has free (`main`'s `open_job` read it and opened within it; the file is Faraday's own, so the open takes the 64 MiB the seal took, and a failure is worded by the vault crate's refusal).

**Built:** `faraday-totp`: the codes screen over the TOTP secrets in the open vaults: one row for each entry the open vaults read a TOTP secret from (title, account, the vault's name where more than one is open), the search over the title, the top row's local time and zone with Set the time. A code is worked out only with the clock known and set or kept this power-on (`View::clock`'s `set`, the floor and the offset as the settings owner reads them); otherwise the row says "Set the time first" and nothing is worked out, and showing the screen sends `Out::SetTime`. A counter-based entry and one whose secret is not read (a Steam URI, a repeated parameter) show a badge and never a code. Codes are made once for each period of each entry (`OpenVaults::totp` with `Reveal::VaultEntry(Part::Totp)`), the seconds left follow the clock each wall second, and the held codes (wiping text, never `Clone` or `Debug`) are dropped when the screen is left, at a lock, and at Hide (the screen then draws "Show the codes", whose press asks the device check again; the codes come back on its `Cleared`). Tested against the RFC 6238 vectors for SHA-1, SHA-256 and SHA-512.

**Built:** one-time codes on the vault pages: the entry's code row on its item page (`faraday-vault-contents`: the code, live with the seconds left, worked out once for each period, one HMAC counted as `Work::TotpCode`; HOTP's and Unreadable's badge; Set the time, which sends `Out::SetTime`, where no clock is checked; nothing held and nothing drawn while a sheet or the idle warning is over the page, the next press bringing it back) and Show as QR under the TOTP secret (the stored `otpauth://` URI as one code at medium correction up to version 25, waiting for the device check as an eye does, held only while shown); Add an entry on the codes screen, which leaves it for the contents page's entry form of the vault last shown; the composite routes the codes screen over its own `Reader`, forwards every notice to it, sends it the vaults open at `Msg::Codes` (what the frame sends when `vaults::Page::Codes` opens, and what the "TOTP codes" button of a vault's Entries list and of an entry's page sends through `Out::OpenCodes`) and `Msg::Closed` when a vault is closed; the contents page stays under the codes screen as it was (its entry, its half-typed form), holds no secret and makes no code while covered, and is shown as it was when Back leaves the codes screen; showing the codes asks the device check (`Out::Reveal`) and no code is made before `Cleared`, and a Hide takes the answer away, and only the drawn "Show the codes" asks again, each press with a fresh gate (Search, a row, Add an entry and Set the time do not ask); after Add an entry's Save, Cancel or Escape the codes screen is shown again, the flag for that lasting only as long as the form; opens a row's entry in its vault on its own page (`Out::OpenEntry`), and draws it as `Model::Codes`.

**Open:** `faraday-totp`: Scan a setup code (the scan has no kind for a setup code and the vault composite has no way out to it: `Top` names no scan), so no Scan button is drawn; the seconds left read the generic seconds string and a row has no progress bar (`RowModel` has no slot for one); Show as QR draws the code in the page where `main` opened the QR sheet (the sheet's Secret mark is not drawn); the desktop app's rule that its clock counts as checked whenever it is known is not built.

**Built:** `faraday-gpg`: whether a key signs (`usable`: refused with no clock known, a revoked key, a key at or past the end of its term, and a primary key or subkey made after now), a small text's rule (`small_text`), the key shown with its fingerprints, dates and revocation, its paperkey behind the eye (made only after the device check answers the gate the eye asked, and gone at Hide, Left, another key shown, an edit or close of its vault and a lock), Sign a file's refusals (refused for an unusable key or with no clock, and a usable key opens the signing page), and a key restored from its paperkey: a public key begun with `Msg::Begin` (refused in Practice and for a file Faraday does not read, with why), each line typed with hex digits, spaces and one colon, a line ending by itself at its last digit and a CRC that does not match running on, a scanned paperkey code taking every line, Restore the key refused with a stick in the way or an open vault holding the key, the key made asked of the vault owner to be kept (`Change::Put` into the vault shown, else the first open one; refused with no vault open), the lines held until it answers and the button not drawn meanwhile, then wiped with the restore ended and "Restored into {vault}" said, with the count of signatures by other keys set aside, once the key is kept (a second press makes nothing), or kept with why under the button when it is not (a vault that holds the key, one too full, memory short, one that cannot be written), an answer after the restore ended or was begun again dropped, and a lock wiping every line. **Restore from a paperkey** (`faraday-vault-contents`' `Press::RestoreGpg`, drawn where the vault may be changed: under its GPG keys, and among an empty vault's buttons; dimmed in Practice with "Practice restores no keys") opens the sheet **Restore a GPG key** over the contents, declared by `faraday-gpg` (`sheet`) to the sheet organism as a dialog and carried by the vault composite's `sheets` (`SheetModel::Gpg`, drawn with the area's presses): each file Files reads as a GPG file is read once, a row for each that reads as a certificate (its first user ID, its fingerprint in groups of four), "Copy its public key in on a stick visit first." where none does, and Cancel (Outlined) at its foot, which Back and Escape press; a row pressed (refused in Practice) reads the file again and begins the restore from it. The page is up while a restore, why a public key was not taken or the key kept is shown (never for the sheet), and Back there ends the restore, forgets every line typed and shows the contents again. The packets and the paperkey's lines are `faraday-pgp`'s and `faraday-keys`' own; the published vectors they are tested against are theirs. The key's page also renews the key (a term chosen for the key shown, forgotten when another key is shown, the page is left or its vault closes, counted from now; refused with no term, a revoked key or a clock before the last signature; the new certificate asked of the vault owner through `Change::GpgEdit`, and the key's public file offered to the Outbox unless a file of that name waits), marks it revoked (held, with a known clock) and keeps the revocation certificate an older record lacks (a checked clock); the vault owner refuses such an edit for a vault not open, a record that is not a key and a revoked key's renewal, and writes a mark once; dates read in the person's zone; Scan on the restore card asks the camera (`Out::Scan`), and a code is taken only while that ask is out, an ask that ends with its restore (Left, a new restore, a lock). The vault composite sends that ask up as `Top::ScanAsked` with a ticket of its own; the runtime gives it to `Root::scan_asked`, which the device product answers with the device composite's scan (the vault owner recorded there as an area with the ticket); what the scan reads returns as `Top::ScanRead` (a wiping `SecretText`) through `Root::scan_read` to the vault owner, which takes it only for the ask it has out (a late read, or one for an earlier ask, is dropped) and gives it to the restore as `Msg::Code`; leaving the vault pages, the key's page or a lock ends the ask. Sign a file's page lists the Inbox's files but signatures (each read through the session's `ReadFile` by its handle, hashed once with the compute, its small text kept), ticks them by name and hash (the only file ticked at first, Tick all, Show the text), and opens **Sign with {key}** only for the key the page was opened for with a file ticked; the hold, with the clock known, reads each ticked file again and signs it only while its bytes hash as ticked (else "changed after it was ticked") and no file of the signature's name, in any letter case, waits in the Outbox (else "File exists"), putting one detached armoured `{file}.asc` in the Outbox each and telling how many wait; every read answer carries the ticket that asked and a late or foreign one is dropped; the files read are held as secret and go at a lock, at Left and with the page. A public key of Files chosen to restore from (`Msg::Choose`, refused in Practice) is read by its handle and the restore begins from it; its answer too is dropped unless it is the live ask. The vault composite routes `Msg::Gpg`: the eye's device check is asked with the composite's gate and answered once, Set the time goes up, Back on the key's page shows the item again, the contents' **Restore from a paperkey** opens the GPG page's sheet with each open vault's name, the GPG page is shown in place of the contents while it is up and its sheet over them; and a key's item opened in the contents (`Press::Item` of a GPG record) shows the GPG page in place of the item's, and another kind, tab or Back puts it away. The key's page also makes a revocation (Make a revocation opens GnuPG's four reasons and an optional description of up to 200 characters, typed on the keyboard; Make the revocation, or Enter, signs a new certificate at the checked clock's time (with the clock not checked this power-on it opens Set the time and makes nothing), refused with no clock, and the form is put away by it, by Cancel, by Back and when another key is shown or the page is left) and exports the kept one (Export the kept revocation, drawn for every key: a key that keeps none has one made at the checked clock and kept first, then exported, F32; Set the time opens with the clock not checked): each is offered as `Out::Secret` to the Secret out sheet as `{name}-{FPR}.rev` in GnuPG's layout, never to the Outbox, kept as it is in the vault (`Keep::None`), and the kept certificate is not replaced; the vault owner passes it up as `Top::SecretOffered`, which the runtime gives the app by `Root::secret_offered`.

**Open:** `faraday-gpg`: the paperkey's Scan opens no camera yet (the device app drops the camera hold and the scan feature decodes no frames), Make a key (the backup flow's), the signatures' codes (nothing on `next` makes a code of a signature), on the restore sheet, its "Copy its public key in on a stick visit first." as the kit's empty state, not built (it stands as a fact with no value), a busy line while the Inbox's files are read (the sheet organism offers none, so the sheet shows its head and Cancel alone meanwhile), its **Scan the public key** and its ways in from Files' ⋮ and from Tools' GPG tile (a vault that holds records but no GPG key shows no GPG keys to press it under), Set the time on **Sign with {key}** and the time's clock reading (the sheet shows the date only); the restored key is kept in one vault, not in every vault of a plan through the backup flow's steps (`docs/GPG-PAPERKEY.md` §4.2: Where it will be kept, Bring in the sticks, Vaults, Lock, Write the sticks), which waits for the backup flow's save (Make a key); a key waiting for its backup is not told apart from one made (nothing on `next` makes one in a vault yet): once Make a key lands, Sign a file, Renew and the paperkey must be refused for a key waiting for its backup, as `main` refused them; the restore's flow card is not drawn (the restore is drawn on the GPG page); the contents page has no Out for a GPG record, so the composite shows the key's page by watching the contents' item presses.

**Built:** `faraday-word-grid`: the words of a key typed on a list, as text for the six Latin lists (Tab completing a single match, a word typed whole taken at once, a word as its four-digit number) or on the list's own keyboard (kana, jamo, pinyin, 注音: the keys a word allows, the candidate strip, the last-word checksum filter, the caret keys and the word reopened for an edit), held in `SecretText` and inline fixed arrays and wiped at a lock; the keys that can be pressed are given as characters (`Read::live`, for every list: on a Latin list the next letter of each word the typed ones can become) and `faraday_present::word_grid` maps them to the field's route, the one builder of the grid; the caret of a Latin list's text (`Msg::Place`, Left, Right, Home, End, Delete, a letter and Backspace at it, no word taken while it is inside the text) and a press on a taken word's cell on a list's own keyboard, which opens the word again with the words after it kept. **Open:** the wordlist sheet (`main`'s `wordlist`: the search by word, number and code, its mark and scroll).

**Built:** `faraday-ways-in`: the openers (Add a key, My seed makes my wallet, Check a signer, Spend's sign card, Restore's slot, Check's backup menu, Convert's source), the ways each shows first and the forms under Other forms, the form pick with the word grid under it, and what Restore's slots take of a key (`Wants`, with its refusals). **Open:** the embedded text field (the state holds no `faraday-text-field` state until that part is built), and each host screen's rows (labels and presses) beyond Add a key's.

**Built:** `faraday-add-key`: the word grid drawn on the words form by `faraday_present::word_grid` (its keys, candidates and cell presses are `Press::Words`, `Candidate` and `WordsAt`); the words form (a word not on the list, then a mnemonic that does not check, refused before any key is sent; the passphrase typed twice, except where the slot check refuses the key a typo would make (then once); Add key by a button or by Enter refused while the two differ, while a hardware-typed passphrase's eye has not been opened, before the self-test and with a stick in the way; a begin for a wanted fingerprint refused outside Restore's slot and Check a signer's seed step; Check a signer's seed step (`Begin::for_signer_check`, headed "Seed of {fp}") checks the key against its fingerprint before anything is sent ("Fingerprint {x}: not {fp}") and a key loaded goes back to the Result, the passphrase asked once since a typo is refused; a Restore slot's key checked before anything is sent (it must fill a slot, by the whole key at the slot's path, and be the wanted fingerprint where one is named; refused with its words and passphrase kept), the passphrase asked once there only where the check refuses the key a typo makes (a wanted fingerprint, a described wallet's slots, a slot with no room) and twice where any seed is taken (no check, or a slot with room); Add share at the threshold makes the key; a key of any form but words that is loaded already refused with its text), the parts of SLIP-39 shares, codex32 strings (another seed's string refused, the same string "already in", another at an index in held for Keep or Replace) and Seed XOR parts, a set ready only at its threshold, the xprv and hex seed lines, Electrum seed words (the grid of the English list at 12 or 13 words, the extension in a pass field of kind `Electrum`, a pre-2.0, a 2FA and a non-Electrum seed refused with their lines before anything is sent, `KeyInput::Electrum` loaded by `Keys::add_electrum`), the key sent to the session as one `AddKey` change and its answer (a seed already loaded taken as given by Add a key, Restore, Spend from a backup and Wallets), every typed secret wiped at a lock and at `Notice::Left`. **Open:** a SLIP-39 key made here released by its shares typed back (refused as loaded already), the Krux form and Scan a SeedQR (neither is drawn), the codex32 correction, the worksheet and Check a string, Make the rest and Add a share, the Krux code form, Scan a SeedQR's answer, Use a sample and Paste words, the wallet key check (a key not of the wallet), the status line's fingerprint, and the word list sheet; of Electrum seed words, **Load its Electrum wallet**, Check's backup menu reading Electrum's words back, and Faraday Demo's test of typing them.

**Built:** `faraday-restore`: Restore's steps (Kind, Quorum for a multisig, Description, Seeds, Check, Done) as a step flow, Kind (a kind moves on; a multisig starts at 2 of 3 and a single key at 1), the quorum's counts with the majority following the keys, "I have the seed" and "I do not have it", Seeds' slots with the ways in over the open one (Type the words, codex32, Other forms), the open slot's ask of Add a key through `Out::Slot` with what the slots take (`faraday_ways_in::Wants`, the rule of `main`'s `restore_refusal`, which Add a key runs on the typed key before it loads), a seed taken for a slot or refused with the slots' words, a removed key opening its slot, a lock dropping what is in hand, and the pieces of a description put together on `faraday-codec`'s one model (`config`: `piece` reads a share, key lines, a BSMS signer record or a Coldcard export through `faraday_codec::pieces`, and a whole description through `read_wallet`; `merge`, `readable`, `rebuilds`; the model's rules are a derivation as `m` and 1 to 255 steps, at most 15 keys, overlapping pieces deduplicated by the key itself, and a piece of another wallet refused). The open slot's ask reaches Add a key: the wallets area sends `Out::Slot` up, the device composite begins Add a key for the slot (`faraday_add_key::Back::Restore` with what the slots take, on the form pressed, chosen by its press so the begin stays) through the keys area's `Msg::ForSlot`, and the key Add a key adds goes back as the keys area's `Out::Took` to Restore's `Own::Took` with Restore's page opened again; Add a key left forgets the slot's begin, so a key added later for itself fills no slot. The Account row (at the foot of Quorum, at the head of Keys for a single key; Change opens its stepper; none for `m/45'`), **Make the wallet** once every slot is filled (refused with the slots still empty), which adds the descriptor Make a new wallet writes over the seeds' keys at the kind's standard path and account (`Kind::descriptor`, `Kind::spec`) to the session and confirms it where the session waits for the person (F254); Check (the line "Made from the seed alone" with the kind, account and path, the descriptor's summary row opening its code, the first three receive addresses, **It matches my record**, which marks the wallet checked for this power-on, and **I have nothing to compare**); Done (the wallet's name, **Back up this wallet**, **Another wallet from these seeds**, which opens Make a new wallet from this one, and **Wallets** on the wallet's page). Once the wallet is made the steps that made it are closed: Back from Check leaves with the wallet in the session. A description by **Scan it** on Kind and Description (`ScanFor::Wallet`; the wallets area's `Asker::Restore` gives the text back as `Own::Scanned`), read by `config::read` (`piece` with `read_wallet`'s reason kept): pieces that do not yet say the whole wallet are kept, Description counting the keys in hand, and the whole wallet fills the kind (`Kind::of`), the quorum and the account and opens Seeds with a slot for each of its keys; a text that is no description, a key with no fingerprint and path, a wallet or a piece of another network than the session's (a piece as it arrives) or a wallet of a kind Restore does not make is refused in the frame's note with its words, and what was in hand stays. A described wallet's slots: each row "Key k of the wallet" with its fingerprint and Here, Empty or Not here; what they take is `Wants::Described`, each slot's whole key at its own path, which Add a key checks before anything loads; a seed of the description fills every slot of its fingerprint; **Not here** fills the first empty slot and counts as filled, and a slot Not here pressed is empty again; the quorum and the Account row are the description's and not stepped; Make the wallet adds the description's own policy with the name it carries, never one rebuilt from the seeds; Check has no "Made from the seed alone" line for it; and a kind chosen, or I do not have it, drops the description. A multisig with no description takes a cosigner's key in its open slot by **Its xpub** (`ScanFor::Xpub` with the slot's number; the scan's text on Seeds is the key): a key with its origin at the kind's path and account, in a SLIP-132 spelling of the kind's script, fills the slot and goes into the descriptor after the seeds' keys; a bare key, a key at another path, of another network, whose version names another script, or already in hand (by its fingerprint, or by its key whatever its origin, against the seeds' keys at the kind's path and the cosigners' keys) is refused in the frame's note, naming the slot that holds it ("Key 2 is already in hand"), and a seed from Add a key whose key a cosigner's key already holds is refused the same way, once Add a key has loaded it (the seed stays in the session); a kind chosen or the account stepped drops the cosigners' keys. **Open:** a description from Files, the stick, shares or a vault; a description's pool of shares and its warning line for a key used twice ("Key 2 is the same as key 1"); Its xpub from a key file in Files or typed; seeds from a vault, a seed file or a scan; Custom path on Keys; Spend from this wallet on Done, the wallet offered carry row, the return to Check an address and Decode, `sheets_rebuild`, `checked_config` and the vault share records. A kind never takes fewer keys than the seeds taken, and a single key is refused while more than one seed is held.

**Built:** `faraday-create`, Make a new wallet: the nine kinds (a kept flow's number reads back as the same kind), a multisig's 2 to 15 keys with m held from 1 to n and MuSig2's m always n, the account (Account row and its stepper, BIP-87 where a kind has it), the slots (a held key once, each slot reopened with Change or emptied with Clear, left for later and filled later, a cosigner's key with its origin offered to the slot and a bare xpub refused, or a key made on the card by this device's generator), the make through the session (refused or held for its Confirm sheet), Check marking the wallet checked and handing on to Back up, taking the wallet back while it is the session's last and Back up has not begun, a Lock asking while keys are kept nowhere until Back up has finished, Cancel ending the creation, a lock wiping the card's entries; its screens (Kind, Quorum, Backup form, Keys, Check) and `faraday-wallets-area` routing its check to Back up and Back up's finish back to it. Edits to the kind, the quorum and the slots are refused once the wallet is made (owner's call to confirm).

**Open:** `faraday-create`: the typed xpub (no feature takes keystrokes into a field yet: Type xpub and Use this key are drawn refused), the dice, coin, card and hex entry pads and their ways on the key made on the card (their rows are refused and only the generator's way finishes), Show words on that card (drawn refused until the device check's answer has a route), the card's passphrase pair (not drawn: a key made on the card is added without a passphrase), adding a passphrase to a loaded key (the session has no change for it), the existing-vault switch on Keys (not drawn; the flow's refusals for it stand) and a vault's keys and stick bring-in, a key's xpub out (code, PNG, file, BSMS), codex32 shares for a single key made by the shares cards (the card refuses it), the descriptor and first addresses on Check, the BIP-85 child notice, the wallet's name after the old wallet's with its account, a cosigner of another network after the session restarts there, the scan's and the file's answer reaching the flow (the root routes them), Move the money and New wallet from a held wallet (nothing sends them to the flow yet; Move the money also needs Spend from a backup built), and the composite's take-back guard for a wallet whose Back up has begun (the flow's `handed` stands for it).

**Built:** `faraday-randomness`, Add randomness: the sources (Camera only where a camera exists or is the source chosen, Pointer and keys only where the product offers it), each source's pad (dice typed or pressed, coins, cards with a suit dimmed until a rank and once drawn, the camera's shutter dimmed until a picture is held, the pointer-and-keys line), the batch line with its bits, Undo, Clear and Add (Add drawn only over a non-empty batch), the status line from `Read::own_counts`, and Done and Another after an Add; the whole page is a `Content` of blocks drawn with `content::draw`.

**Built:** `faraday-randomness`, the dice entry: `dice_entry_blocks(entry, focus, &Ask)` gives a host the blocks of Generate with dice (the three lists, the rolls box, the pad with Backspace, the words the rolls make, the strength line, the aim, Use dimmed until a whole word, Cancel, and the roller's buttons where `Ask::roller`; the strength line in the good tone from 77 bits); `Ask::wrap` takes the pad's press as a host's own, and `Out::Used` carries the words (joined with nothing between them), their bits and which rolls this computer made. A die, coin, card or pad face reaches the feature only as `Msg::Typed`, withheld.

**Built:** `faraday-dice` holds the rollers (`Roller`, `FiveRoller`, `Sim`, `Where`, `REACHES`, their timings) and `faraday-randomness` re-exports them and draws them (a part names no kit crate): `die_alone` draws the one die and `five_dice` the five from `Roller::shown/progress` and `FiveRoller::shown/tumbling/progress`, pips on a rounded square, lifted and swayed while it tumbles; the tick (`Notice::Facts(Time)`) lands a tumble.

**Open:** `faraday-randomness`: no host draws or routes the dice entry yet (Create a vault draws no Generate with dice and nothing routes `Out::Used` to `faraday-vault-list`'s `Own::Used`; the keys area drops it); the camera's frames are not routed to Add randomness (the keys area passes `Offers::no_camera`, so Camera is not drawn as a source and is refused, until a host routes `Msg::Camera` and `Msg::Frame` to it); pointer moves over the Pointer-and-keys area (`Input::Hover` reaches only the pointer state, 06 §6.1; keys are taken); `State::new(offers)` is set by the composite, and `start` uses `Offers::default()`; the Randomness rows on other screens and Settings' status row (the counts are readable through `Read::own_counts`); the die in the Demo's strip and the five-dice roller in the codex32 worksheet, which are the hosts' parts: a host calls `die_alone` and `five_dice` where its layout stands them, and the worksheet's coloured pairs (`DieColour`) stay the codex32 feature's; a five-dice die of more than six faces draws no number; the dice entry's pills opening a word in its list; the `roller` and `randomness` tours.

**Built:** `faraday-codex-shares`'s re-entry of a correction drawn as one button per group of four boxes, a press putting the caret on the group's first box typed again (`Press::Group`); its five-dice entry runs on `faraday-dice`'s `FiveRoller`, and its model, rules and refusals: the flow's cards (a card opens only when every earlier one is done; length and split change only before the work begins, not for a scheme fixed beforehand or a typed-in set; the threshold clamped from 2 to 9 with at least as many strings, up to 31; Make the rest asks at least one string more than the threshold), the identifier (exactly four characters, refused where the set of a key held carries it, a Suggest that draws through the session and drops an answer that comes late), the entry by dice (a tens digit waits on dice of ten faces and up, 0 is 10 on a ten-faced die, a change of dice mid-character clears its rolls, equal pairs struck) or typed, the set made by `faraday-keys`' work set and checked against BIP 93's vector 2, the strings typed back (a mismatch marked at its first differing box, Skip asks and then skips), Lock in refused before the set is whole, before the self-test passes and with a stick in the way, the masking and the drop of every secret at Hide, leaving and a lock; and the correction of a typed string (the tick off until pressed, a proposal offered only where the checksum proves it, every page seen before a way on, an exact retype taken as Corrected, Unreadable only for boxes marked `?` and taken as Repaired, the refusal of more unreadable boxes than the checksum fills, marks that never go down). The worksheet organism (`faraday-organisms` `worksheet.rs`) draws the boxes, the checksum cells and the front box; the Enter, Sheets, Strings and Made cards' bodies and the correction's screen (`correct_screen.rs`) are built; the pad's faces and the codex32 keys are secret presses that reach the flow as `Msg::Typed`. The keys area builds the worksheet (`built::CODEX_SHARES`): New key's Make codex32 shares begins it (`Msg::OpenCodex32`, told the sets of the keys held), it draws as a sheet over the page until done, left or locked, and Lock in is a change the session carries out (`KeyInput::Codex32` of `faraday-kernel`, made from the finished set by `WorkSet::key` and loaded by `Keys::add_codex32_key`, refused as every added key is: Practice, a stick, a duplicate, a passphrase). The dice sheet (`faraday-organisms` `dice_sheet.rs`: the head row, the tree with the path of the bits known and the five die tracks), the dice chooser (faces and colours) and the five dice as rows with the struck pairs, the string's boxes (`string_boxes.rs`, a box's press opens its working), the cells' working as a dialog over the flow (`cell_view.rs`), the worksheet fitted whole to its room and panned across to follow the front box, the Made card's correction mark and Check on another device's record, the made-here hold after Lock in of a set made here (`Hold` of the key loaded), the hand-over of shares made by hand to Add a key's codex32 form (`Out::ByHand`) and Done ending New key's flow (`Out::Done`, which the device product answers as Back does), a Cancel drawn at the foot of every card until the key is loaded that drops everything the worksheet held, Back going back one card at a time (`Msg::Back`, rolls and strings kept; the first card's Back leaves New key's page), the worksheet dropped when New key's page is left by Back or another page (`faraday-keys-area`'s `Msg::Left`) are built.

**Open:** `faraday-codex-shares`: the translation worksheets (the view strip and `Press::View`, the symbols' cells), the dice sheet in a supporting column at the right of a wide window and its scroll (`pane_screen.rs`), the small panel's context tiles (`Press::Panel`, `input_panel.rs`), the timed move of the view that follows the front (the view is placed at once, across only, not down: `pan.rs`), the tracks sized to a window's height, the cards as the flow container's card stack, the identifiers of the strings typed into Add a key's form, of the plan in hand and of the open vaults' records not given to the worksheet at its begin (`vaults::Read` lends an open vault's records by id but lists no open vault and names none, so the composite cannot read them), Practice's sample (the worksheet takes the sample the strip answers with and, in Practice with none, stays on Enter; nothing asks for it yet), the correction's key marks beside a key's fingerprint in the session pane and the correction held by Add a key's codex32 form and Check a string, and Add a key's Make the rest begun with the threshold the worksheet chose (the form opens on its codex32 entry only).

**Built:** `faraday-decode`, Decode: a transaction taken apart as facts (`tx.rs`: the txid and wtxid, version, locktime, size, each input's outpoint, sequence, amount, witness and scriptSig length, each output's amount, address, script kind and the loaded wallet it pays), refused when an output or the outputs' total, or an input's stated amount or their total, is over the most money (no overflow), the fee stated only when every input's amount is stated and covers the outputs, and the amounts going in taken only from a PSBT whose unsigned transaction is exactly this one (`same_unsigned`), none where two state different ones; Type it's field (`typed.rs`, the text-field part's: in its state a caret anywhere, a character mended mid-text and Enter as Next, a megabyte at most, typing past it refused with the text kept, an empty paste or one over it refused with the text kept, only a PSBT without a silent payment field (BIP-375) or a transaction in hex taken, the text wiped at a lock); a held file read through the session's `TakeFile`; a lock drops the text and the result, and leaving the pages does too. The page (`page.rs`, `present.rs`, `model.rs`): the landing (the held transactions as rows, Type it, Scan, and Type it's field with Next and Clear and the words of a refused text under it) and a transaction taken apart (the source, the id, witness id, version, locktime, size, fee and where the amounts came from as facts, the inputs and outputs as rows with the sequence in words, each output's kind and whose it is, Show the hex, Back). The result ends with Another (the field again, its text kept to be mended) and Back; the hex is worked out once, when the transaction is decoded, the field draws only a window of the text round the caret, kept by the text-field part and drawn with its caret and selection by the kit's field, and the lookup of what each output pays is made again when the session's wallets change; a finished transaction is shown at once and every PSBT of Files that holds no secret (From the stick, then For the stick) is read by `ReadFile` (`DecodeOwn::Read`, withheld, kept in `Shown` and dropped at a lock), after which its amounts going in are `tx::amounts_in` of those of the same unsigned transaction, named by the file (none where two state different ones; a PSBT of another transaction gives none) and the transaction is taken apart again; Check a signer's finished transactions take the same source (`Seen` keeps each PSBT; `run::finished` fills a finished side from Files' PSBTs, then from the other card's, and the Result is made again when Files changes); the landing's Open Files is drawn with the held transactions as well as with none (Back from Files returns to Decode, the page stack's); a transaction taken apart while no wallet is loaded draws **Load a wallet** (`Out::LoadWallet`, through the signing area, opening Restore on the device: Back, or a wallet loaded, returns to the transaction, whose outputs are looked up again by the wallets notice); Back from a transaction taken apart steps to the Transaction card, named by the step (FLOW-CONTAINER §2), and from that card leaves for the page that opened Decode, named by it; Back goes to the nonce check that sent the transaction or, from Decode's own landing, leaves Decode for the page that opened it (`Out::Leave`); an output's whose-line stands under its row in the warning or good tone (`Block::Caution`, `Block::Good`). `faraday-signing-area` routes the messages, notices, refusals and outs of Spend, Decode and the two message pages, presents and draws each page (a message page draws its own flow whichever page the area was last told of), and has no `built` list. It asks a child's scan up and brings the answer back to the child that asked once (`Msg::DecodeAsked`, `Msg::Asked`, `Msg::Scanned`, and `Msg::ScannedCode` for a code that is no UTF-8, which only Decode's scan takes: a binary PSBT, or a `ur:crypto-psbt` or BBQr `P` PSBT assembled to its bytes, read by the reader typed text takes, so anything else is refused as typed text is), and drops it when none was asked or the pages were left. A key typed on a page goes to that page's field (`Msg::Key`); Sign a message takes it only on its Text card. A page of the area is opened by `Msg::Show` beside the opening of its page: Sign a message begins afresh on it, Check a signed message stands as it was left. Check a signer with Compare folded in (`signer/`, `docs/SIGNER-CHECK.md` §3, §11): a second step flow of the feature (Sent, Returned, Result) on its own page; the tile, the Check page's row and Files' ⋮ **Check a signer** open it (a kept flow reopens as it was; Files' entry opens it afresh with that file as Returned and its Sent found as §3 says); Files' PSBTs and finished transactions are read by `ReadFile` when it opens and as files come and go, for the cards' rows ("{n} signatures · {txid}", "Finished · {txid}"), §3's default pair and the "changed or no longer in Files" mark; each card scans with `ScanFor::CheckSent` or `CheckReturned`, the answer going to that card alone; in Practice each scanner also offers the product's sample pairs (Load sample PSBT, and Load sample PSBT, signed elsewhere: `faraday_kernel::SignerSamples`, given by Faraday Demo), handed over as a scan's answer; the Result (`signer/run.rs`) is made once when the second card is filled, on Swap, and again when a key or a wallet comes or goes: `diff::list`, `bump::judge`, and where both are PSBTs `signer::check` with its nonce lines recomputed through the session's keys (`recompute_signatures_all`), kept in words (`signer/words.rs`, each match exhaustive) so that drawing reads them; under "Nonces recomputed" a row per key that signed and is not loaded ("Seed not loaded", Load the seed: the whole row is the control, the kit having no list row with a trailing text button) and a **Load {fp}** button per key only the fee bump names, each opening Add a key for that fingerprint (`Out::LoadKey`, through the signing, device and keys areas); no Cancel.

**Open:** `faraday-decode`: the nonce check and its history (its logic in the part shared with Spend, the history to a shared owner); Check a signer's **Show as QR**, Practice's proprietary second Returned (`docs/MODES.md` §5.3), Sign a transaction's **Compare** into it (`SignerPress::FromReview`), the scanner's own refusal line for a code that is no PSBT or transaction (the scan card shows it instead), and the full-width divider under the fee bump (no divider block in the kit); on a transaction taken apart, Show as QR (no code sheet is built to open); the typed field is the kit's one-line field, so a long text is not wrapped as `main`'s was; a press on the field places no caret yet, since nothing turns a press into the part's `Msg::Placed` or sends it the lines the last frame drew (`Msg::Drawn`). `faraday-signing-area`: Spend takes a PSBT only as a held file (`Msg::spend_file`, from Home's Sign press and the Files area's Sign offer) and the device drops Practice's sample.

**Built:** `faraday-nonce-check`: `NonceCheck` and `NonceRow` (`check.rs`: `main`'s `wallet/nonce.rs` without its strings: `rest`, `wrong`, `sound`, `refused`, `held_back`, `only_witness_wrong`, `disagree_first`, the entries, and `against`, which compares every verified signature and partial with the kernel's `Nonces` and keeps a key found, F227), `Headline` (which line the check's headline is and its counts; the feature turns it into its string), `entry_of_signature` and `entry_of_partial` (`entry.rs`, `main`'s `NonceEntry::of_signature` and `of_partial`), `make` (`make.rs`, `Session::nonce_check` over what the session worked out: the verified signatures, the recomputed ones, whether a key is proved here) and Compare (`compare.rs`: `counting` and `shares`, §4.1 of `main`'s `COMPARE.md`, and `judge_others`, `main`'s `check_others::make`, with the review's other transactions as `Held` and the original's facts as `Other { index, txid, outcome, bump }`). The part holds no secret: a nonce entry is public, a file's bytes are borrowed for one call and never kept.

**Decision: the composite passes Compare the files as `Held` (name, kind with bytes for a PSBT or a finished transaction only, a secret file never passed as more than `Other`, outpoints, unsigned txid), and does not ask `TakeFile` per file.** Reason: the results are made in one job over every file that counts, and a round of `TakeFile` per file would hold the job up on answers that arrive one by one; the outpoints and the unsigned txid are the facts the files area kept when each file came in (`main`'s `Item::outpoints`, `unsigned_txid`), so they are read from Files once. Turned down: `TakeFile` per file (`FileView` carries none of the facts either).

**Open:** `faraday-nonce-check`: the composite passes `make` `main`'s key proof (a signature's key derived at its stated place by a registered wallet's key or a loaded master, never `true` or the fingerprint alone), and its ticket carries a test that a file signed by keys of its own adds nothing to the history; the pages and cards that use it (Decode's NonceCheck, SignerCheck and Compare pages, Spend's review), the words of `Headline` and of a Compare result (`main`'s `diff_words`), and the files area's keeping of each file's outpoints and unsigned txid.

This answers section 03's question: **the making of a key is the part `faraday-key-making`**,
embedded by New key and by Make a new wallet. Parts embed parts (asked of section 01 below).

### 4.4 The shape of a feature crate

```rust
// app/features/faraday-decode/src/lib.rs
mod state; mod msg; mod update; mod model; mod present; mod page;  // 01 §5, 04 §2.2
pub use state::State;                      // fields private (A7)
pub use msg::{Msg, Out, Press};            // Msg: From<Press>
pub use model::Model;
pub use update::Refusal;
pub struct Decode;                         // the feature: Feature + Present + faraday_present::Page
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Page { Decode, NonceCheck, SignerCheck }   // its screens (06 §4.2); absent with one screen
pub const JOBS: &[JobKind] = &[/* "decode.read", ... */];
pub const CARRY: &[CarryName] = &[];       // 05 §7.4
pub const ANCHORS: &[Anchor] = &[/* each page and sheet */];
```

A step-flow feature exports its `StepFlow` type in place of the unit struct (`create::MakeWallet`)
and its `Step`. A feature is a step flow when its one page is a step flow on `main` (inventory
`flow-container.md`): keygen, create, restore, spend, backup, backup-flow, spend-backup, bip85,
convert, krux, ots-check, core-import, silent, vanity and make-stick. The variants of its `Step`
are the cards of that flow on `main`, in order (03 §9.3 gives create's), and its `Answer` is a
`Public` value whose fields are the flow's answers, which come with the port.

A feature crate with several pages holds a step flow where `main`'s page is one: decode, messages,
seed-checks, lightning and calculators each hold, for those of their pages that are step flows on
`main`, a `Step` and an `Answer` of the same form, run by the one flow runner of 03 §9.

A feature's `Model<'s>` is the value `present` works out for one frame and borrows from the
feature's state. The manifest fixes its name and its lifetime; its fields come with the port.
A page that has one variant when the crate is written holds the variant of its first screen; the
others come with the port (06 §4.2). A feature's `Out` holds the variants its parent routes; those the routing of
sections 03 and 06 names are fixed here and the rest are the porting's:

| `Out` variant | Meaning | Routed by |
|---|---|---|
| `Open(Page)` | show one of its pages (06 §4.3) | each composite lifts it; the frame's `Nav` |
| `Leave(Ending)` | a flow ended | the composite; `Nav` returns to where it began |
| `Scan(ScanFor)`, `Camera(bool)` | ask for a scan; the camera on or off | the composites record the holder (06 §6.2) |
| `Reveal(Gate)` | a press that would show a secret | the device composite, to devices (06 §7) |
| `Front(Option<FrameSheet>)` | a frame sheet (power, devices, guide only) | the frame (06 §4.4) |
| `Go(Tool)` | open a tool (checks, tools only) | the device composite (06 §3.3) |
| `Sample(SampleAsk)` | load a published sample (§2.1) | the online composite, to the strip; dropped in the device app |
| `Top(Top)` | a lock, an end, a broadcast (power, owners only) | lifted to the top state (05 §1.1) |

Composite crates export the same shape with `Msg`, `Out`, `Press`, `Page`, `Body<'s>` and
`Over<'s>` enums of their children's, as 03 §6 and 06 §4.2 sketch.

A composite's and a product's `impl Drawn<Press>` for `Body` and `Over` are in a module `page`,
which holds nothing else, and `present` works out the models and names no `Ui` (01 §5).

An owner's `SheetModel<'s>` follows the rule for a feature's `Model<'s>` above: the name and the
lifetime are fixed here, the fields come with the page that draws them (04 §2, §12).

### 4.5 The shared owners

In `app/owners/`, `owner = true`. Their crates may call `Job::heavy` and `Job::seal` (A35).

| Crate | Role | Holds | Adds (normal) | Inventory |
|---|---|---|---|---|
| `faraday-session` | feature | the key store, wallets, what waits, Inbox and Outbox, the session's randomness, keys held for backup (03 §7.1); `impl session::Read` | keys, bip, crypto, entropy, psbt, intake, paper, vault, text, secrets, ots | `wallets.md` (the session), `files-inbox.md` (Inbox, Outbox), `randomness.md` (the session's), `lock.md` (held for backup) |
| `faraday-settings` | feature | the person's choices, Set the time, the settings file (03 §7.2) | paper, text | `settings-time.md` |
| `faraday-vaults` | composite | the open vaults and the vault features; the nonce history (`NoteNonces`) the wallet records' label counts (`RaiseLabels`), a register sheet's key ticks (`KeepTicks`) and a GPG key's record edits (`GpgEdit`) (03 §7, §7.5, §7.6); `impl vaults::Read` | bip, keys, vault, crypto, plan, and its six children | the vault area |
| `faraday-vault-list` | feature | the list and Create a vault | keys, vault, bip, codec, pass-field, text, crypto | `vault-list-create.md` |
| `faraday-vault-unlock` | feature | Unlock (`Job::heavy`) | keys, vault, pass-field, text, crypto | `vault-unlock.md` |
| `faraday-vault-contents` | feature | inside a vault, KeePass export | keys, vault, bip, codec, crypto, psbt, pass-field, secrets, text, intake | `vault-contents.md` |
| `faraday-vault-seal` | feature | the seal at a lock (`Job::seal`); the nonce record's codec (03 §7.5) | bip, keys, vault, crypto, plan, text | `vault-seal.md` |
| `faraday-totp` | feature | one-time codes | keys, vault, text | `totp-codes.md` |
| `faraday-gpg` | feature | GPG keys, paperkey restore | keys, pgp, vault, crypto | `gpg-keys.md` |

**Decision: the vault composite's six children are owner crates (`owner = true`, in
`app/owners/`).** Reason: Unlock's stretch and the seal are their jobs, and A35 lets only owner
crates call `Job::heavy` and `Job::seal`. Turned down: building those jobs in the composite, which
would put each use case's work back in one module. `lint-layers` refuses an edge into an `owner`
crate from any crate but another owner, a product and a tool.

Each owner exports, beside the feature shape: `impl shared::Owner`, its `Change` and `Done`
variants (they are the kernel's `session::Change`, `vaults::Change`, `settings::Change`, 03 §7.3),
and its `Press`. The vault composite and the settings owner re-export their `Page`, which is the
kernel's (`shared::vaults::Page`, `shared::settings::Page`, 06 §4.2); the session and the vault
composite's children have no page of the app's and no `Page`.

```rust
// faraday-kernel, shared
pub enum vaults::Page { Vaults, CreateVault, Unlock, Contents, Codes }   // the vault area's screens
pub enum settings::Page { Settings, SetTime }
```

### 4.6 The device composite and its children

`faraday-device`, `app/composites/faraday-device/`, `role = "composite"`. Children's crates in
`app/composites/` (the areas) and `app/features/` (the rest), each `role = "feature"` unless
marked. Every row adds the feature base.

| Crate | Child of | Inventory (its file) | Pages | Adds (normal) |
|---|---|---|---|---|
| `faraday-home` | device | `menu-pages.md` | Home | guide |
| `faraday-power` | device | `lock.md` | the Lock, LockAsk, Locked, Power, IdleWarn and Remove every key sheets; `FailedModel` | text |
| `faraday-devices` | device | `devices-inputs.md` | the Devices, NewInput sheets | paper (the screen's EDID rules: a TV or a KVM is held by its screen), text (the wiping text that holds a device's code and what it typed) |
| `faraday-scan` | device; the Starter | `scanner-qr.md` | the Scan, Qr sheets | scan-part, codec, qr |
| `faraday-guide-sheet` | device | `guide.md` | the Guide sheet | guide |
| `faraday-keys-area` (composite) | device | none | none of its own | its nine children; seeds (the seed sheet's opening, which a Krux code's seed is handed up as) |
| `faraday-keygen` | keys | `keygen-flow.md` | KeyGen | key-making, pass-field, bip, crypto, entropy, keys, forms, text |
| `faraday-randomness` | keys | `randomness.md` | Randomness | bip, dice, entropy, text |
| `faraday-codex-shares` | keys | `codex-shares.md` | the worksheet in KeyGen and Entry | bip, codec, crypto, dice, entropy, keys, text |
| `faraday-add-key` | keys | `add-key.md` | Entry | ways-in, word-grid, pass-field, forms, text, bip, entropy, intake, keys, vault |
| `faraday-krux` | keys | `krux-codes.md` | KefTool | pass-field, text-field, secrets, codec, crypto, intake, keys, kef, text, paper |
| `faraday-bip85` | keys | `child-keys.md` | Bip85 | bip, crypto, keys, vault |
| `faraday-convert` | keys | `convert.md` | Convert | bip, codec, crypto, keys, text, vault |
| `faraday-vanity` | keys | `vanity.md` | Vanity | bip, keys, text, text-field |
| `faraday-secure-boot` | keys | `secure-boot.md` | its flow in KeyGen and Backup | crypto, keys, sb, vault, guide |
| `faraday-wallets-area` (composite) | device | none | none of its own | its twelve children, text |
| `faraday-wallets` | wallets | `wallets.md` | WalletsStart, Wallets | pass-field, bip, crypto, intake, keys, paper, plan, psbt, text, vault |
| `faraday-create` | wallets | `create-wallet.md` | Create | key-making, pass-field, secrets, text-field, bip, codec, crypto, intake, keys, qr, text, vault |
| `faraday-restore` | wallets | `restore-wallet.md` | Restore | ways-in, pass-field, forms, text, bip, codec, crypto, intake, keys, vault |
| `faraday-seeds` | wallets | `seeds.md` | the SeedRead and Sweep sheets | pass-field, bip, codec, crypto, intake, keys, psbt, text, vault; dev: testkit |
| `faraday-public-files` | wallets | `public-files.md` | the wallet's Public files sheet over its page (a button on the wallet's node in the chart) | bip, codec, crypto, intake, paper, qr |
| `faraday-core-import` | wallets | `core-wallet.md` | CoreWallet | pass-field, bip, crypto, intake, keys, sqlite, core-wallet, text |
| `faraday-addresses` | wallets | `address-check-explore.md` | Explore, CheckAddress | bip, codec, crypto, intake, keys, secrets, text, text-field |
| `faraday-silent` | wallets | `silent-payments.md` | Silent | bip, crypto, keys, psbt, text-field, vault |
| `faraday-backup` | wallets | `wallet-backup.md`, `codex-backup.md`, `backup-board.md` (one state: the checklist, its codex32 item and its board) | Backup | secrets, bip, codec, crypto, forms, intake, keys, paper, plan, text, vault |
| `faraday-backup-flow` | wallets | `backup-flow.md` | BackupFlow | secrets, pass-field, bip, boot, codec, crypto, forms, keys, pgp, plan, text, vault |
| `faraday-backups-list` | wallets | `backups-list.md` | Backups | crypto, plan, text, vault |
| `faraday-spend-backup` | wallets | `spend-backup.md` | SpendBackup | bip, crypto, keys, text |
| `faraday-signing-area` (composite) | device | none | none of its own | its three children, text |
| `faraday-spend` | signing | `spend-signing.md` | Spend | bip, keys, psbt, nonce-check |
| `faraday-decode` | signing | `decode.md` | Decode, NonceCheck, SignerCheck | bip, crypto, keys, psbt, text, text-field, nonce-check; dev: testkit |
| `faraday-messages` | signing | `messages.md` | Message, CheckMessage | text-field, crypto, keys, psbt, text |
| `faraday-checks-area` (composite) | device | `check-page.md` (the Check page is the composite's own) | Check | seed-checks, text |
| `faraday-seed-checks` | checks | `seed-checks.md` | SeedCheck, MultisigCheck | ways-in, pass-field, word-grid, bip, codec, crypto, intake, keys, text |
| `faraday-tools-area` (composite) | device | `tools.md` (the catalog is the composite's own) | Catalog | its three children, text |
| `faraday-calculators` | tools | the calculators of `tools.md` | Tools | ways-in, bip, codec, crypto, text, text-field, keys, secrets |
| `faraday-lightning` | tools | Lightning keys and invoices of `tools.md` | Lightning, Invoice | pass-field, text-field, bip, codec, crypto, keys, text; dev: testkit |
| `faraday-ots-check` | tools | the OTS check of `tools.md` | OtsCheck | ots, crypto, text, text-field |
| `faraday-files-area` (composite) | device | `files-inbox.md` (the Files page and the file menu) | Files | its three children, public-files, bip, boot, codec, crypto, fat, intake, qr, text |
| `faraday-boot-import` | files | `boot-import.md` | the list tile, the Import and TextSeed sheets | pass-field, secrets (`classify` and `exposure`), intake |
| `faraday-stick-visit` | files | `stick-visit.md` | the visit's two cards in Files; Taken, NameTaken, WriteOut, Pull and a stick file's menu sheets | codec, crypto, fat, files, intake, text; dev: keys |
| `faraday-zeroing` | files | `delete-and-zero.md` | the Delete, Zeroing sheets | fat, text |

The Files page's own presses are `FilesPress`'s (a file's menu, Close, Rename, the popup's Field and Rename, Details, Remove, each naming its file by its handle); every press on a child's page is the child's (`Press::BootImport`, `StickVisit`, `Zeroing`), each an enum without variants until its child is built.

**Built:** `faraday-files-area`, the Files page and the file menu: the page lists the Outbox ("For the stick") and the Inbox ("From the stick") with each file's kind and a Secret tag where the session holds it as one, and On the stick under them, the stick visit's card (F328), which says it waits for a stick; with a stick in or attached the page is one page still, not the visit alone: the Found panel, then the visit's In Faraday card in place of the two lists (each file's tick for the stick and its ⋮, which opens the file's menu here, so Decode and the rest stay reachable) and its On the stick card, both cards placed by the menu page template (`menu_page::Body::Child`, the visit's content in its own press lifted into Files'): In Faraday, with the Found panel, as the page's own pane (`menu_page::OwnPane`) at the pair's left and On the stick in the `Equal` tile, and on one column (the small panel, a room under the pair's least) under Material's primary tabs, In Faraday and On {stick}, Files keeping which is shown (On the stick when a stick arrives or the boot import's list goes up, In Faraday when the last stick goes), and the visit's sheets over the page at their own anchors; a press on a row opens that file's menu (Rename for a file waiting for the stick only, Details, Remove, Cancel) as a dialog; Rename opens the name before its extension and asks `RenameFile` once on Enter or its button, under a ticket, so an answer that comes after the popup was closed or another was asked is dropped, and the session's refusal is shown under the field in its words; the composite refuses the rename `main` refused (an empty stem, a leading dot, a control character, any of `/ \ : * ? " < > |`, more than 255 characters with the extension) and the names Windows keeps for devices (`CON`, `PRN`, `AUX`, `NUL`, `COM1` to `COM9`, `LPT1` to `LPT9`, whatever follows the first dot), and a name another Outbox file has in letters of either case, each as a line under the field; the session owner refuses a file it does not hold and a name another file of its list has; Details shows the name and the kind; Details reads the file by `ReadFile` (the session's read of a held file by its handle, which leaves it listed), under its own ticket, and shows its size and SHA-256 or why it was not read; a file's menu draws the offers its kind has (Decode, Check a signer, Load the wallet, Restore, Check a backup, Show as QR and the rest of the list in `offers.rs`) and a press sends `Out::Open` for the file; Remove asks `RemoveFile`, after a hold on a Delete sheet for an Outbox vault or secret, and Remove and the hold are refused for the file `vaults::Read::key_file_pending` names (`faraday-vaults` says it for the `.keyx` of a made key whose vault is open and sealing); `Msg::Arrive` asks the Inbox to hold a file that came in outside a stick visit, and tells the person, as a note, "{name} is in Files already: this one kept as {new name}" when the Inbox kept it under another name (`Refusal::KeptAs`); the page lists, above the files, what the session owner's `Found` says the Inbox gives together (the wallets not loaded, the seeds no wallet names, the account keys no wallet uses, and one line each for the SLIP-39 and codex32 sets short of their threshold and for words and passphrase file pairs not tried), each row a press that sends Load the wallet or Make a wallet for the first file that gives it, and a row not listed is refused; no offer is wider than `main`'s: Show as QR only where `main`'s size test passed (not a vault, not an empty file or one over 256 KiB unless it is what a wallet reads), Load the wallet and Add to vault only for a wallet not loaded (Check an address and Back up for a loaded one's file), Sign this message only while a single-key wallet's key is loaded and not held for its backup. Delete files is the stick visit's own press, refused unless the stick is usable (clean process, nothing kept or typed), and the composite sends zeroing's `Msg::Open` with nothing ticked for the stick the visit shows; the Delete and Zeroing sheets are drawn over the page, a file zeroing deleted leaves the boot import's list, and the files the import still reads are refused by zeroing (`Refusal::BeingImported`) wherever they are chosen. The session's Inbox takes arrivals through `PutInbox` (`faraday-session`): the same file read again is not listed twice, a different file under a name the Inbox has is kept under `stem-2.ext` and the answer says `Renamed`, a vault by length and tag whose header does not read is `Other`, and a file that reads as a secret is held as one and dropped at a lock. A file zeroing deleted goes to the boot import's list and to the stick visit (`Msg::Deleted`: it leaves the ticks of its stick), and zeroing's log lines to the visit's log (`Msg::Said`, a typed `Logged` line worded in the visit's present, a failure in the kernel's words), with no note, as on `main`. What the boot import brought (`Out::Brought`) is put in the Inbox by `PutInbox`, each file and vault under the name the session gave it (a clash is kept beside as `stem-2.ext`), a file whose kind is a words file or a wallet file read back by its handle and added through `AddKey` and `AddWallet` (a words file waits for the pull while a stick is in, a file of one xprv or one hex line is put and never loaded), the toast said once with the last answer ("Imported 1 wallet · 2 keys · 6 files", the files not read with the memory a vault file needed when it was one, the names kept as another); `Out::LoadAfterPull` names the files as Import read them, and the loader maps them through the names the session gave until the pull; nothing of a file but its names and counts is held, and a lock drops them.
**Open:** `faraday-files-area`: the Inbox loader of the import loads a words file and a wallet file only (`AddKey` with the file's words and `AddWallet` of `faraday_intake::wallet::read_wallet`, no passphrase file, no key line, no codex32 or SLIP-39 set, no wallet held for its confirmation sheet, which the session refuses and the toast does not count), counts a file as in when the session put it (a file already there too); the secrets the import left on the stick are noted on the visit (`Msg::Unprotected`, sent where `Brought` is taken); the boot import, the stick visit and zeroing are routed (their messages and notices, the visit's carry, the visit's Copy refused while the import's list is up, by the import's own `tile_up`, and the files the import reads told to zeroing after every message and notice of the import) and drop their outs (the import's `Scan`, `Reveal`, `Listed`, `Later` and `Ended`, while `Brought` and `LoadAfterPull` go to the Inbox loader, and the visit's `Scan`, which the visit never asks and Files has no scanned-text path back to; the composite passes the visit's `Show`, `LockFirst` and `Lock` up, and its `Pulled` once the Inbox loader has the visit say "Stick removed" (at once, or with the count of the seeds the pull let load); zeroing's `Emptied` and, for the backup flow, `Deleted`, which has no taker here: on `main` a deleted file reopened a Done backup that had written it, so a backup can read Done after its file was deleted; zeroing's `Emptied`, which has no taker here); the visit's Delete files and its file menu's Delete from the stick send zeroing's `Msg::Open` for the stick the visit shows (nothing ticked, or that file alone), but the boot import's list is not drawn, so its card has no Delete files and no file menu, and a stick file's menu has no Rename (nothing routes the disk process's rename of a stick file) and no Details read (its kind and size from the listing only); the Inbox's panel lists a wallet rebuilt from split sheets and its waiting line for them not at all (the merge of split sheets is the restore feature's, which the session owner does not use), offers no load for a words file with its passphrase file or for a SLIP-39 or codex32 seed made of several files (the offer is of one file, and the first alone does not make the seed; the load is the session's `AddKey` of the words with the passphrase, or of the shares, after a `ReadFile` of each file, to be routed), and has no choosing of which wallets load together; the offers that need other state are not drawn (Sign and Add signatures for a PSBT, Unlock, View contents and Load with keys of a vault, which need the vaults owner to say which vault a file is, Check a multisig, Make PDF, Restore from a GPG paperkey); `faraday-device` routes the Files area's messages, refusals, page and sheets and passes `Out::Unlock` up as `Top::UnlockAsked` (each root, the device product's, Faraday Demo's and the Starter's, gives it to the vault owner, whose unlock job opens the file and whose answer comes back as `Top::UnlockAnswered`, down to the Files area: the Demo's and the Starter's through their online composite's device composite, as `mode_lock_asked` goes) and a file's offer (`Msg::Offered`): Decode and Check a signer give the file to Decode, Check an address and Read a Core wallet open their page and choose the file on it, and the menu draws only these four (`Offer::routed`); the other offers (Load wallet, Spend from backup or words, Use key, Load key, Restore, Check a backup, Restore shares, Check or Sign a message, Open code, Add to vault, Show QR, Back up, Make wallet) are not drawn in a file's menu until the feature that takes the file is built (Spend and the messages are not built in the signing area, Spend a backup and the public files not in the wallets area, and the others have no entry that takes a file), the Inbox panel's rows still send theirs and the device drops them, Sign and Add signatures for a PSBT are not drawn and not routed (the signing area's Spend is not built), and no sender of `Msg::Arrive` is wired; the Delete sheet asks for every Outbox vault and secret, since no receipt of a stick write exists to say a stick holds it, and the session's `RemoveFile` does not itself refuse that file (`faraday_keys::Refusal` has no variant for it; the refusal is the Files area's, on the vault owner's `key_file_pending`); `Msg::Arrive` and the stick visit send `PutInbox`; the Outbox's beside-naming for one file is the session owner's (`PutOutboxBeside`, as `main`'s `put_outbox_beside`); a pair that shares a stem (`main`'s `put_outbox_pair_beside_files`) is `PutOutboxPairBeside`, sent by no feature yet; `TakeFile`'s copy-versus-take stays as the session owner has it; the name taken line says "for the stick" whichever medium the device started from.

**Decision: `seeds.md` and `public-files.md` are features of the wallets composite, as 06 places
them, reached by routed outs.** Bip85 asks for a seed by `Out` through the device composite to
the wallets composite and on to seeds; Files shows a wallet's public files by asking wallets the
same way. Reason: each holds one state (the seed read sheet's, the slow kinds' jobs) that two
embeddings would split. Turned down: making both parts, which would put a feature's sheets and
jobs in a crate that never routes.

**Built:** `faraday-calculators`, the six calculators of Tools (`state.rs`, `work.rs`, `units.rs`, `update.rs`): Hashes (SHA-256, SHA-256d and HASH160 of text or hex, the field read as automatic, text or hex), Encodings (Base58Check, Base58, bech32, bech32m or hex, with the prefix, version, checksum and bytes), Descriptor checksum (the checksum, a given one and whether it holds, the keys used twice, and Take to Wallets only for a descriptor that is a wallet this device loads, asked of the session once under the ticket of its ask), Convert an xpub (every spelling of an extended public key; an extended private key refused), Units (one amount in sat, BTC, mBTC and bits: digits and one point, no place past a satoshi, up to 2.1e15 satoshi, six amounts, the last never removed) and the Miniscript compiler (a policy to a descriptor under wsh or tr, naming the loaded keys by fingerprint); a field of a thousand characters typed and 8192 filled; Scan, From Files and a key file's rows for Descriptor checksum, Convert an xpub and Miniscript, a scanned secret named and not taken, a held file read only through a ticketed `TakeFile` answer, and an answer that is late or another's dropped; the Input and Result cards as a step flow (Your choices names where the Input's text came from, never the text; the Result's Done ends the calculator; Units one card with no step count); Escape clears and leaves; what is typed and what was worked out of it go at a lock and when the pages are left.

**Open:** `faraday-calculators`: Faraday Demo's "Use a sample" for Convert an xpub (the kernel's `Tool` has no variants), the device composite's routing of `Out::ShowWallets`, the confirmation sheet for Take of a wallet of several keys (a note says it is confirmed in Wallets), a clipboard paste into the field, and the card's scroll as `main` drew it.

**Built:** `faraday-public-files`: the fifteen kinds of public file and which are slow (a kind read from a message is one of the rows and no other, never guessed), the files of each kind from a wallet's owned public inputs (the descriptor, the BIP 129 record, Bitcoin Core's import before and after 29, Electrum, Caravan, Specter DIY, Wasabi, the sheets and shares through the `Backing` the backup supplies), the refusals (a multisig config or split sheets that rebuild another wallet are not written and the toast says so; a wallet with no public files writes none; a silent payments wallet whose key waits for its backup has no descriptor code and its sheet is made as waiting), the labelled pictures named with what each code holds (Specter DIY's as numbered parts, as many names as codes), the checklist's steps and the rule that drops a late worker answer.

The wallet's Public files sheet is built: a button on the wallet's node in its chart opens it over the page (`Press::PublicFiles` of Wallets, `Out::PublicFiles`, routed by the wallets composite to `Msg::Open`; Close, Back and Escape put it away, and leaving the page does), one row for each of the eight kinds made from the wallet's own public policy (the descriptor, BIP 129's record, Bitcoin Core's import before and after 29, Electrum, Caravan, Specter DIY's command and Wasabi), a press making that kind on the worker (`JOBS`) and putting each file in the Outbox under the wallet's name, the toast saying it waits for the stick or card, or that the wallet has no file of that kind, or the refusal the making gave; one kind is made at a time, and an answer for a sheet put away, or a wallet no longer loaded, is dropped.

**Open:** `faraday-public-files`: the kinds that need the backup's or the restore's text (the multisig config, the backup sheet, the split shares and the wallet's `.json`: `Backing` is implemented only by `Unbuilt`, which answers none, so those four are not offered) and the kinds that are labelled pictures (the descriptor's code, Specter DIY's codes and the `sp()` descriptor: the caller draws and writes them, and no drawing edge is built) are not on the sheet, a silent payments wallet is made as one that is not waiting for its backup, the checklist's Make the files and the sheet's own More options are not built, and the choice of which stick carries a key's public files (`main`'s `public_stick_at` and `public_clash`) is the backup flow's; Files does not ask for a wallet's public files yet.

**Built:** `faraday-zeroing`, Delete files and Zeroing on a stick: the Delete sheet (chosen files, the free space or the whole partition, one pass or two for the whole partition, the sizes and time on a typical stick, what zeroing does not reach), its hold (a vault by its contents or a `.kdbx` name, a `.keyx` name or a file in `vaults::Read::key_files_used`, the key files chosen since the last lock, the free space and the whole partition are deleted or zeroed by `Press::Held` alone, and `Press::Go` is refused with `Refusal::NeedsHold`), the refusal of any press or opening that touches what the boot import still reads (`Refusal::BeingImported`, files by name in any case, the whole partition by stick), the Zeroing sheet (percent, time left, passes, Stop then Stopping, no press beside closes it), the asks (`Space`, one `Wipe` per file, `MakeEmpty` then `ZeroFree` step by step from cluster 2, again for a second pass), each carrying the ticket of the sheet that asked so a late answer is dropped, the end of a sheet or a zeroing when its stick goes, and the outs `Deleted`, `Emptied` (a whole wipe that may have emptied the stick, told once, failing closed) and `Log`, a failed delete or zeroing step logged in the kernel's words for the failure (`Worded for Failure`); the Zeroing sheet's busy line is drawn from its own percent and time left (its steps are storage asks, not kernel jobs, so `faraday_present::busy` does not fit). It holds no secret, so every field of its state is public.

**Open:** `faraday-zeroing`: the visit's notice of secret files and the file menu's Delete of a stick's file send no `Msg::Open` (the visit keeps no list of the secret files it wrote, and the Files page has no menu for a stick's file); the outs `Emptied` and `Deleted` have no taker for the backup flow (on `main` a deleted file reopened a Done backup that had written it), and `Deleted` reaches the boot import's list and the visit's chosen files but not a notice of secret files (the visit keeps none); the sheet's files are rows with a selected state, not check boxes; the Delete sheet does not open while zeroing runs, and closes when its page is left.

**Built:** `faraday-boot-import`: the first look at the boot stick (in a clean process, once, with files other than the settings file: they are listed by name and size, none read, every one ticked; the settings file is never listed; a file of a kind Faraday does not read is listed and cannot be ticked), the ticks (a tick names its file by its number, never by its place), Import and its refusals (the stick in, the process clean, Import not pressed already, the listing still the stick's, some enabled file ticked), the reads (a picture through its codes, every other file whole, each answer carrying the pressing of Import and the file that asked, any other dropped; a ticked vault file the listing marks waits for the free memory, asked first, and a vault the computer has not the memory for is not read: it needs twice its size free, and over 4 MiB where the computer does not say; a vault the listing did not mark is read without that wait, as in `main`), the list's following of the stick (a file gone or at another size leaves, a new one never joins, the same listing back resumes, another ends), a stick pulled during the reads (the unanswered files fail and Import goes on with what was read), what Import read handed on whole (`Out::Brought`: the files and the vault files, the count not read, whether keys wait for the pull, and the files of the stick that held a secret; each file carries its kind and whether it is a secret, read from its contents by the scan part's classifier through `faraday-secrets`, so once read a vault is told by its contents, not by its name or the listing's mark, a misnamed seed is a seed, and the row of a file read says what it holds) and held in no state after, the files whose seeds load once keys may (every file Import read but a vault and a file of one xprv or one hex line, whatever its name; the self-test passed, no stick in: `Out::LoadAfterPull`, also at the pull of a stick when a vault came too), the vault step (each vault offered with its passphrase through `faraday-pass-field`, Unlock refused while a stick is in or before the self-test passed, the field handed on whole in `Out::Unlock`, Cancel and `Msg::Unlocked` going on to the next), a picture's code that reads as a SeedQR (its digits become the file's words; 16 or 32 bytes of text that read as a CompactSeedQR ask Load or Leave, in turn, and Leave loads nothing), codes waiting for Load or Leave given up when their sheet is left, a stick's arrival emptying the passphrase, Select all and Unselect all, the list's lines of `main` (the pull, the medium's noun), the list coming back only when every stick in is a boot stick, `Msg::Dropped` (a file Faraday deleted or wrote over leaves the list at once), `State::reads` (a file Import still waits for, which the file menu and zeroing do not delete, rename or zero; FAT names match whatever their case), and what a lock wipes (the list, the files read, the codes asked about, the passphrase typed).

**Open:** `faraday-boot-import`: names kept for the pull while the self-test has not passed go out at the next change of sticks after it has, the codes of a picture that are not a seed (a PSBT, a descriptor, an xpub, a signed message) are the scanner's (the scan part) and the row says only "Its codes are not a seed": the scanner must give, per picture, a scan state of its own, each code's item (its name and bytes), the refusal note of a secret (a seed in any form, a private key, a paperkey, never an item) or the assembler's part note, and the kind, so that kind Other gives the line "Not a PSBT, a descriptor, an xpub or a signed message" and the row lists the kinds read, the vault's own Load sheet (the Unlock is built: the import's page keeps its own field and hands the passphrase on as a wiping text; the Files composite maps the vault's name through the Inbox's names and asks with a ticket of its own, `Top::UnlockAsked`, and the vault owner's answer by that ticket, `Top::UnlockAnswered`, becomes the import's own `Msg::Unlocked` or its `Msg::NotUnlocked`, said under the field), the first look is told by this feature's own count and not by the settings file having been read, and the file menu's and the stick write's calls of `Msg::Dropped`, and the page's placing (the tile in place of the stick card, the sheets over Home, the new-device and idle sheets over the import) is the Files composite's.

**Built:** `faraday-messages`: Sign a message's four cards and Check a signed message's two as step flows of one feature. Sign refuses an unknown wallet, a wallet that is not a plain single key, a single-key wallet whose key is not loaded, one whose key waits for its backup, a key with no fingerprint or no path, a missing wallet or message and a format the script cannot carry (a nested or legacy wallet is moved off BIP-322 at the pick); the path signed at is the receive chain only. Check reads a signed message as `main` does (one base64 token, else not a signed message), requires an address of the loaded network, gives `faraday_psbt::message::verify`'s verdict and looks for the address among each wallet's receive and change addresses at 0 to 100. A lock empties the typed message and the check on show. `present` and the presses of both pages: `Model` is the step-flow template's model of the page on show (`State::page`, set by the flow a message reaches or `Msg::Show`), `Press` lifts each flow's presses (`SignPress`, `CheckPress`), and each flow's cards (the wallet rows dimmed with their reasons, the receive index, the message with Scan, BIP-322 and BIP-137, Sign the message and its refusal; the check's file, address, message, verdict, the wallet found, or "not an address of a loaded wallet", and Open the wallet) are drawn. Sign sends the session owner's `SignMessage` for the receive address chosen and shows the signature only once it verifies for that address and the message (each `MessageRefusal` is worded as `main` did); only the answer of the live ask, by ticket, is taken, and every press is refused while the owner signs (the flow's own by `refuses`, Back and Cancel by the runner); the signed text is drawn with its hidden and direction characters marked, in Check and on the Signature card and the Message choice line; the message is typed into a text-field part (a lock empties it); the Address card shows the receive address, worked out when the wallet or the index changes; opened from a key's details it lists that key's wallets alone.

**Open:** `faraday-messages`: the Outbox file and code of a signed message and the files held back for a key's backup; a scanned message as `SecretText`; change addresses signed from an address check's find (`MessageAt::Key`); the file, paste and sample ways into Check.

**Built:** `faraday-lightning`: Decode a Lightning invoice as a step flow (Input, Result): a typed, pasted or scanned text (white space is not taken; Enter decodes; `lightning:` and the `lno1`, `lnr1` and `lni1` prefixes tell an offer) is read by `faraday_codec::bolt11::decode` or `bolt12::decode` and drawn as rows, or as the standard's refusal in one line each; a description is shown on one line; a lock empties the field and what it read. Lightning node key as a step flow (Source, Words, Node): a loaded key gives its node as ldk-node reads its seed and as Core Lightning's `generatehsm` reads its words (a key with no words, or whose words are not English for Core Lightning, is refused), and Core Lightning's typed English words with a passphrase give one (a published sample's is refused as `faraday-keys` refuses it); the private key is on screen only after the device check clears Show's gate (`Out::Reveal`, minted by the reveal part and answered by `LightningOwn::Reveal`; the private key is drawn masked until then, through `Block::Reveal`; its hex is held as a `SecretText` made at that answer and dropped at the next hide, lock, reset or node change, a kept copy the owner allowed on 2026-12-07), Practice refuses Show, a stick in the way refuses typing into the words and the passphrase and a stick arriving clears them and the node, and a lock empties the node, the words and the passphrase and takes the private key off the screen. `present` and the presses of both pages are the step-flow template's. The Lightning page is a flow of three cards where `main` drew one screen.

**Open:** `faraday-lightning`: the aezeed and the `hsm_secret` file sources and Convert's aezeed entry (their stretch jobs are the shared owners' under rule A35), the node key into a vault and out as a file, the node id as a code and a PNG, Use a sample for the aezeed, the read card's way into Lightning, the file, paste and sample ways into Decode a Lightning invoice.

**Built:** `faraday-ots-check`: Check a timestamp as a step flow of four cards (Proof, File, Block header, Result). A proof, a file's SHA-256 (from a held file, which is hashed under the operation the proof names, as a job above 3 MiB, or from a typed text) and a block header (a held file, 80 bytes or their hex; typed text is always hex; a scan) make the Result: committed, not committed, a file the proof does not state, or the whole file needed. Counted paths come first, then at most 12 lines of the others and a count of the rest. Every refusal of `faraday-ots`'s reader maps to its own line (`Why`, matched without a wildcard). Each held file is asked for by ticket, and an answer after Another, Back or a newer ask is dropped. The state holds public data only and no file's bytes: a file is asked for again where the proof names another hash. The hash and header fields are text fields: a key reaches the one in focus through `Own::Field` and a change of its text drops the value it gave and the Result. A held file of 64 hex digits, which the session marks secret (a key line), is offered on the File card before a proof is in (a press keeps the file by its handle and the proof that comes asks the session) and under every hash a proof names (SHA-256, SHA-1, RIPEMD-160) once one is in; a press asks the session's `HeldIsDigest` with the proof's hash and digest, which says whether the file's text is the proof's digest (under SHA-256 only, as `main` read it; the Result "committed to a SHA-256 read from a text file"), its whole-file hash under the proof's hash is (committed), neither (the file differs), or it is no longer held (the card's file-gone line), with no byte read here; a file over 3 MiB is hashed as the session's job, and a press meanwhile is refused with the "Reading the file" line, and the flow's fill draws "Hashing the file" while either job runs. The answer is taken by its ticket and a late one is dropped.

**Open:** `faraday-ots-check`: scanning the file's SHA-256 (a scanned hash is refused whole until the secret check of a scanned code is ported here, which needs `secrets` in this crate's row, as the calculators' row has), the Practice sample (`PracticeSamples` has no timestamp fields), opening on the one proof waiting in Files (the file kinds have no proof kind, so the Proof card lists the files of kind Other, and the proof's magic is checked when it is read), and closing the scanner after a header scan.

**Built:** `faraday-bip85`: Child keys' four cards (Key, Application, Index, Value) as one step flow, over every loaded key. With no key chosen, the only loaded key is the key and the flow stands on Application: read at its start and again at every change the session reports, as the scope is built before any key is loaded; a key taken so is given up again if the keys change before the person presses anything (two keys loaded before the page opens stand it on the Key card), and a key chosen stays. The Key card ends on Add a key, which opens Add a key's page (`Out::AddKey`, the keys area's `Page::Entry`). The index is typed as ASCII digits only, at most ten, a lone zero replaced by the first digit, and at most the published maximum (Next refuses a larger one); the Index step is answered only while the index is a number BIP-85 takes (so Your choices do not open Value on another), and Enter on the Index card continues as Next; the steppers clamp; Words go in steps of 3 from 12 to 24 and the other lengths are `faraday-bip`'s ranges; an application with no length goes straight to Index. The value is derived only through `faraday-keys` (`Keys::bip85_child`, with the flow's `Compute`), only after the device check clears the eye's gate, and is held in a wiping type that goes when its card is left, on Left or Hide, at any edit and at a lock; an answer of the check that comes after an edit is dropped. Practice derives nothing and refuses the eye and Save. Save into the open vault puts a password as an entry, child words as a key record (the child mark only on Record, the made-online mark where `main` set it) and any other value as a note, answered by the ticket of the ask; no open vault is refused with `main`'s words; the button reads "Save into" and the name the vault shows (its label, else the file it was opened from: the vault read's `name_of`), and "Save" where the read has none. With no vault open, the way to one stands beside Save, worded as `main`'s `vault_way` from the session's read of its vault files (`vault_files`, worked out by the session owner, which Tools' vault need reads too): Make a new vault with no vault file in the Inbox or the Outbox, Unlock and its name for one, Unlock a vault for several. Save as a file… offers the value to the Secret out sheet (`Out::Secret`, boxed, lifted by the keys area as Convert's is) under `main`'s names: child words as `<their own fingerprint>-words.txt` holding the words alone (F166), a password as `password.txt` holding itself alone, numbered beside another waiting in the Outbox by the session's `outbox_free_name` (`password-2.txt`, as `main`'s `outbox_free_name`) so a second never replaces the first (F172), any other value as `bip85-<key>-<application>-<index>.txt` with its path; child words go as a seed's; the sheet offers no vault for it (`Keep::None`: the card's Save puts each value in as its own kind of record), and Practice refuses it. Load as a key (child words only; refused in Practice) asks "Record it as a child seed?" first, as a basic dialog over the card (the flow container's `ShowFlow::question`; its two answers alike; Back, Escape, a press beside it and leaving the page put it away unanswered), and then sends the session one `AddChild` change (the parent's fingerprint, the word count, the index and the answer, no words), answered by the ticket of the ask: the key is added with its parent's mark, a refusal is toasted, and once added the Value card says "Key … added" and offers Make a wallet with this key (Make a new wallet, begun on that key, as Wallets start's Make a wallet from this key) and Explore (Explore set on that key) in place of Load; the offers go when that key leaves the session, and a second Load of the same child is refused by the session as already loaded. The keys area routes it (`Cleared` to the asker) and a lock wipes it. A Save the vault refuses for want of memory toasts what the record needs and what this computer has free, in MiB (`faraday_present::memory_short`), once `faraday_port::ask::Memory` answers.

**Open:** `faraday-bip85`: Make a new vault and Unlock and a vault's name open the vault list, not Create a vault or that file's Unlock, with no way back to the flow (the device composite has one `Out::Vaults`); and the Key card lists the keys itself rather than through the template's pick (04 §12).

**Built:** the Published words caution in `faraday-device` (`published.rs`): while the session says a key waits on it (`session::Read::published_pending`: a key whose words are published, or written on an online computer, held on Mainnet with no demo and not kept), the composite draws a dialog over whatever page is open, in `main`'s words. A public sample has Remove alone, a key written on an online computer has Remove and a hold to keep it, any other published key has Keep for testing and Remove. Remove sends `RemoveKey` and Keep and the hold send `KeepPublished`, which the session owner answers with `Keys::keep_published`; a sample is never kept, whatever is sent, and what spend-backup's `withheld` reads changes in the same step. Test: through presses in `faraday-device-product` (a sample by Load from a vault and by typed words, a published key kept), and in `faraday-session` (Keep, Remove and no caution off Mainnet). Not tested through the product: the hold for a key written online and a mode other than Mainnet (the product's test run starts on Mainnet only and no test vault carries a key written online).


`faraday-device` exports `State`, `Msg`, `Out`, `Press`, `PublishedPress` (what a press on the Published words caution sends), `Page` (06 §4.2), `Body<'s>`, `Over<'s>`,
`Device` (its feature type), and in its `frame` module what the device app and the online app
share: `FrameSheetModel<'s>` (the power, devices and guide sheets' models), `sheets`, which
gives the frame sheets of the stack with their anchors (each product builds its own frame model
from them, 03 §6), and

```rust
/// Every child that may hold a secret, for the leak crate's exhaustive match (07 TS18).
/// One variant per feature crate above, named as the crate without `faraday-`, in Pascal case.
#[derive(Public, Copy, PartialEq, Eq)] pub enum Child { /* one per feature crate above */ }
```

A composite's `present` module holds, besides its `Worded` and `Refused` impls for its `Refusal`,
two functions, which the composite's parent and the product call:

```rust
/// The model of the page the frame's navigation shows.
pub fn body<'s>(state: &'s State, page: Page, view: &View<'s>, show: &Show<'s>) -> Body<'s>;
/// The sheets over the page, each with its anchor, the lowest first.
pub fn over<'s>(state: &'s State, view: &View<'s>, show: &Show<'s>) -> Vec<(Anchor, Over<'s>)>;
```

A composite with a page of its own (`faraday-checks-area`, `faraday-tools-area`,
`faraday-files-area`) exports its own `Model<'s>` for it, which `Body` holds in the variant of that
page; its fields come with the port. A composite with no sheet of its own has an `Over` that
cannot be made: `enum Over<'s> { #[doc(hidden)] None(Never, PhantomData<&'s ()>) }`
(`faraday-signing-area`, `faraday-tools-area`); `faraday-checks-area`'s one sheet is the backup menu.

**Built:** `faraday-keys-area` and `faraday-wallets-area`: each routes a message, a notice, a carry and a refusal to its child's `Feature` and lifts the child's outs (a page opened, an ending, a scan, a reveal, a sample, the camera), presents the page a child owns (`body`, `anchor`) and draws it (`Drawn`), and `faraday-device` routes both areas' messages, notices, carries and refusals, presents and draws their pages, and sends a child's `Out::Reveal` on to the device check. **Open:** each composite's `built` list (`state.rs`) names every child of its area but Secure Boot keys and Spend from a backup, which follow the kernel's wired switches (`faraday_kernel::wired`) and stay off until those are built; a message or notice for a child not on the list does nothing. A wallet's `Checked` or `MoveMoney` from Create a wallet has no message to reach its child by; the worksheet, Secure Boot keys and seed sheets are not shown, since their children name no way to tell they are up; the step-flow children's `update` is the runner of the step-flow ticket. Each area also carries the answer to a child's ask back to the child that asked: a child's `Out::Reveal` or `Out::Scan` reaches the area as `Msg::Asked(Ask)`, which records the asker (`Asker`) in the area's own state, never in the child's (A7), and sends the ask up; the area's `Msg::Cleared(gate)` goes to the asker of that gate alone, and `Msg::Scanned(text)` to the asker of the scan alone (New key, Convert, BIP-85, Vanity, Krux and Back up's codex32 item take the first, the four keys flows and Krux as their reveal part's answer, 04 §12.6.6; Add a key and Back up's codex32 item take the second, Add a key as the line of a one-line form), and an answer nobody waits for is dropped. A page left (the root sends the area `Msg::Left` for a keys or wallets page it leaves) and a lock wipe the record, so a late answer is dropped; the record is one slot, as `main`'s was: the newest ask replaces the open one, and the Devices sheet's Cancel, Back over it and the Lock sheet replacing it end the ask (the device composite sends the area `Msg::Dropped`). `faraday-device` records which area asked and gives the device check's answer to that area as `Msg::Cleared` (a gate of the vault owner's, or one no area waits for, still goes up to the root as `Top::Cleared`), sends an area's scan to `faraday-scan` (`Msg::Ask`) and gives what it read (`Msg::Read`) to the area that asked as `Msg::Scanned`, or, for the vault owner's paperkey Scan, by its ticket up as `Top::ScanRead`; a lock and a page left wipe that record too. Not yet: the scan feature reads nothing itself (the camera's frames are not decoded into `Msg::Read`), and the device app drops the camera hold (`Out::Camera`) until 06 §6.2's holder is wired, so an area's scan ask turns no camera on and waits for a page left or a lock; the children that take no answer (the Secure Boot flows, and in the wallets area every child but Back up) ask nothing today, and each gets an input where it first asks; New key's scan hands a scanned SeedQR to Add a key, which reads it only on a one-line form.

**Open:** `faraday-wallets-area`: Check an address, Explore (the path on its Path page, the search on its Find page, none on its address list, as `main` routed it), Core wallet, Back up's codex32 string, Create's xpub and the wallets list take a typed key.

**Built:** `faraday-tools-area`'s Tools page: the kernel's `Tool` has one variant per tile of `main`'s catalog (55), every tile is an arm of one exhaustive `match` over it (`catalog::tile`) with its group, name, line, everyday words and standards, the nine groups draw as section cards on the menu page, Find a tool narrows them to the tiles that hold every word typed (letters, digits and spaces folded; at most 40 characters, no control character) and tells the bar what is typed (`Out::Search`), a tile that needs something first shows that line in place of its own, and four presses are refused (Back up with no wallet, Sweep in Practice, Sign a message with no single-key wallet whose key is here or with every such wallet waiting for its key's backup, Check a signed message with no message file and no sample), while the vault tiles with no vault open stay pressable under the make or unlock line; a tile of the composite's own children opens their page (`Out::Open`) and every other tile sends its tool up (`Out::Go`); a calculator's tile also chooses that calculator and Lightning's two tiles show their page; a message, a notice, a scan's answer and the device check's answer for the node key reach the child that asked (one scan and one reveal in flight, dropped at a lock or a page left), and each child's `Out` goes up (`Out::Scan`, `Out::Reveal`, `Out::Leave`, `Out::ShowWallets`, `Out::Sample`).

**Open:** `faraday-tools-area`'s Tools page: Find a tool does not yet reach Settings' cards or the guide's glossary words (the composite has no edge to the guide, and the settings feature exposes no cards to search), `catalog::found` is what Home's search takes its tiles from once it names the composite; the GPG and Secure Boot tiles do not say Continue while a backup flow waits, as the view carries no fact for it; the Check a timestamp, Check a multisig setup and Read a Bitcoin Core wallet tiles do not open on the one waiting file; the page's stacked panes arm is not drawn; the device composite's routing of the area's messages and outs. A key typed on the Lightning page reaches the words' field on its words card and none on its other cards (the passphrase has no press that gives it the typing, so a typed key does not reach it); the catalog's Find a tool (a character or Backspace), the other calculators, OTS check and Invoice pages take it.

**Built:** `faraday-checks-area`'s Check page: the rows of `main`'s four groups (`rows.rs`) on the menu page with the Seed tag on the rows that work from the seed, only those whose tool is built (`Row::built`) drawn, a row's press sent up as its tool (`Out::Go`) or, for the seed checks, as the page to open (`Out::Open`); Check a signed message with no message file and no sample is refused with the line that says to copy one; Check a backup opens a dialog of SeedQR and codex32 first and SLIP-39, Seed XOR and Krux under Other forms (no word, xprv or hex-seed form), a form closing it and sending its tool, a press of a menu already shut dropped, the page left putting it away. The rows of the seed checks and Check an address are in the grid: a seed check's press begins its flow, which opens its page, and `faraday-device` routes the area (its `built` line is on): a message, a notice, a scan's answer, a carry, a refusal, the page and its sheet, with `Out::Go` to the page of the area that holds the tool; a tile that opens Explore sends the wallets area `Msg::Show(Page::Explore)`, whose page then opens; the wallets area's `Out::Go` is lifted the same way.

**Open:** `faraday-checks-area`'s Check page: the nonce check's row stays out of the grid until its tool is built in `faraday-decode` (its line in `kernel::wired`); the kernel's `Tool` carries no dice source and no form, so the dice row opens New key and the Krux form opens the Krux code tile, and Other forms is always in place and never a sheet of its own on a small panel; the stacked panes arm, the session pane's Check mode and the page's search are not drawn.

**Built:** `faraday-scan`: Practice's Load sample PSBT and Load sample PSBT, signed elsewhere under the picture of Check a signer's two scans (`Press::Sample`, from the product's `SignerSamples`; the scan ends with that side's sample as its text, or as a PSBT's code where it is binary; none where the product gives no samples), not reachable while the device composite draws no scan sheet; Type the words instead on the scan of a seed (`ScanFor::Key`: under the picture before Paste and on the read card's foot), which ends the scan as Cancel does and sends `Out::TypeWords` (`faraday-device` sends it on as `Msg::TypeWords`: the keys area opens Add a key on its words form, the checks area puts the seed checks on their words, the other areas end the scan only); the scan's state (what it was asked for, the camera stream it reads, and `faraday-scan-part`'s state), `Msg::Ask` (the camera on, the scan afresh with the stream of the one before forgotten), `Msg::Streaming` (the stream the camera's answer named), `Msg::Code` and `Msg::Pass` (taken only from that stream, so a code of another stream, one before the camera named its stream and one after the scan ended is dropped), a whole code the ask takes going to the parent as text, or as its bytes and kind (`Out::Code`) when it is no UTF-8 (a raw Krux code, a binary PSBT), with the camera off, one it does not take shown as the read card, a lock dropping the scan whole, and the words for the part's values (`note`, `why_text`, `label`, `way`, `fact`, `made`). The Scan sheet: its title for what was asked (`ScanFor`), the viewfinder with its line and parts bar, the read card (the kind, in the warning tone for a secret, the facts, the text behind its eye in a field that takes no typing, the not-kept and stick-in lines) and the foot (Scan again, Cancel or Done, the ways over with the last filled and one that loads a key refused with its line while a stick is in), the presses `Eye`, `Go`, `Again`, `Cancel` and `Paste` (the clipboard asked for with a ticket, only where the shell has one and the scan is not a copy check; a late answer dropped; an empty clipboard is said once as a note, not kept under the picture; Paste is not drawn on a copy check, `ScanFor::Text`), a way taken going up with its code (`Out::Way`) and the scan's state ended with it, Cancel or Done going up as `Out::Closed` (`faraday-device` tells the area that asked when its scan closes by Cancel, Done or a way taken, gives a binary code to the area that asked, the wallets area giving it to the Sweep sheet's scan, and opens the Sweep sheet on a carded private key by its Sweep way), a key a scan would load refused at the scanner with the line "Remove the stick first" and the camera left on while a stick is in, a file or address scan taking no secret (it is carded with its ways), a message scan taking plain text alone, naming every secret kind and handing up the code's own text and refusing a single code that is no UTF-8, Check a message's scan (`ScanFor::CheckMessage`) taking a signed message and plain text, handing up the code's text with its white space and naming every secret kind, a vault's setup-code scan (`ScanFor::Entries`) taking a TOTP code and vault entries and carding the rest, the GPG paperkey scan (`ScanFor::Paperkey`) handing up every code and reading none with a stick in, the Krux, setup-code and paperkey scans drawing no Paste, Sweep's scan taking a WIF and a PSBT and naming every other secret kind, a key slot's an account key or a wallet and a cosigner's an account key, the Krux scan taking a Krux code alone (anything else refused with "That is not a Krux code", a stick in refused, no Paste), and a hex code carded or handed up as plain text on every scan but the Krux scan. The Qr sheet: `Msg::Show` of a `QrShow` the opener made (a secret's view offers no format), the codes in turn at the pace from the clock, the format, part size and pace to choose (the pace kept in the settings), a view gone at a lock and a secret's at the idle warning, and **PNG** for a wallet's descriptor shown as one code: the code and its label lines drawn by `faraday-draw`'s `labelled_png` and put in the Outbox as public under `{name}-descriptor.png`, its answer told as the file waiting for the stick. **Open:** `faraday-scan`: no vault asks `ScanFor::Entries` yet (the vault's Scan a setup code); the camera's picture is not given to the viewfinder (the camera is the adapters'), nor the camera choice, the no-picture lines, the hold-square hint or `ScanCamera`; the Qr sheet's PDF and the PNG of any code but a wallet's descriptor, and the refusals of each code `main` showed (`code_view_inner`, `value_code`), which are the openers' to make as they hold the wallet, key or file; `faraday-device` drops a binary code for any scan but the Sweep sheet's and Decode's (a raw Krux code among them) and every way over but Sweep until the areas that take them are built, and the composites send `Msg::Streaming`, `Msg::Code` and `Msg::Pass` from the camera's facts when the camera's holder is wired (06 §6.2); `Around` is given as `none` until the owner's view of the vaults, the spend and the wallets is read; silent payments' codes and its DNS fields are not wired to the code sheet.

**Built:** `faraday-seeds` and its line in `faraday-wallets-area`'s `built` list: the seed passphrase sheet (the plain choice and the passphrase typed twice, the key the two make worked out when typing pauses (a loaded key's, in the session's `WithPassphrase`, which Use loaded and a wallet's key scanner then have add beside it), Seed XOR and Krux encrypted offers, a wallet's missing key, the Spend tab's ask), the seeds piece's state (the slots, the wallet's shape, what it lacks and in which order, Make the wallet) and the Sweep sheet (a private key typed, scanned on its own Scan (`ScanFor::Sweep`, as text or as a binary code, a binary PSBT; a code for it reaches the sheet only while that ask waits, and Cancel on the scan, sent to the sheet as `Back`, ends the wait; a late one is dropped) or read by a card (its Sweep way, sent as `Scanned::Home`) or by Home's Scan, Practice's refusal, Hold to sign, the key erased at Done, a lock and a leave: Back over the sheet is its Done, and a page left while it is up, whatever page a card's Sweep way opened it over, closes it (the products' `back` and page-left paths, `faraday_device::Msg::sweep_close`)); the composite routes its messages and notices, draws its sheet over the page (`over`) and lifts its scan and reveal. **Open:** the Sweep scan's differences from `main` (the area routes the scan's answer to the sheet and drops the sheet's camera-off, which no scanner of the area has to hear; unlike `main`, the scanner is already closed when a key or code is refused, and Scan asks again; a scanned key opens a fresh sheet, as in `main`, so what was typed before the scan is gone; no composite sends `Scanned::Other`: a WIF on another scanner is refused by `faraday-scan-part`'s `kind.rs`, not by the sheet; the device has no Home's Scan, so a key reaches the sheet as `Scanned::Home` only by a read card's Sweep way), the seeds piece's screen (drawn by Restore, Spend, Create and child seeds when they port; the composite drops the outs meant for them, a camera on or off included), the Use a file and From a vault ways in (the vault load job), Sample, the refusal Restore makes while it is restoring (to come back as a message on the sheet), the typing-paused message (`Msg::Paused`, which the root sends when typing pauses), Sweep's key in its own store until the session has a sweep change, the per-warning PSBT lines, a key removed dropping its slot (`Shape::drop_key` exists and nothing calls it), and the "Typed seeds 2" naming test.

**Built:** `faraday-vanity`, Vanity address search as a step flow of five cards (the key, the dial, the kind of address, the characters, the search) and its line in `faraday-keys-area`'s `built` list: the prefix is typed into a text-field part's field (drawn offered, its press and keys reach `Own::Field`) and takes only characters an address of the kind can begin with, the fixed part stays, and Start needs one beyond it; Start is drawn refused with its reasons; a find whose key waits for its backup shows no address on the card or in Your choices; a key the suffix made is held for its backup for every answer of the session that names it, and its label is the loaded key's with "vanity passphrase"; Use says why when the wallet cannot be made; the passphrase dial is refused for a key with no words and in Practice; a search is the session's search job, asked with the key's handle (`Session::key_ids`), the dial, the kind, the characters and the first counter (the next search starts after the last find), answered by the flow's ticket, stopped by Stop, a new choice, Another, leaving the flow or a lock, a late answer dropped, and its running card and Your choices show this search's tries (the counter the running slice started at, from `View::running`, less the search's first counter), its rate (timed from the feature's own clock) and the time to expect, as `main` did, the count read again at each time notice; and Back, Open and Cancel are refused while it runs; a find keeps its address and, for the passphrase dial, a suffix in a wiping text that shows only after the device check clears its gate, hides with the screen and is gone at a lock; Use on the account dial asks the session for the wallet at the account found, and on the passphrase dial for the key the suffix makes (`AddFound`, also for a key with a passphrase of its own, whose passphrase the suffix follows; the find keeps its suffix when the session refuses and after the key is added, so a refused wallet leaves it to be written down and a second Use names the key again, and a key with no words is refused with nothing said) held for its backup and then its wallet, named after the loaded key as `main` named it, each answer carrying the ask's ticket and a late one dropped. `faraday-device-product` runs it on the real session: a passphrase-dial find is added as a key held for its backup, its wallet is named after the loaded key, and a find over a held key draws no address while one over a key not held draws it. **Open:** the Silent payments tool and the Wallets page are not opened after Use (the flow ends, the wallet is added), the find's code (QR) is not offered, Open on a key from Explore, and the route of a key from the keyboard to `Own::Field` (the keys area sends none yet).

**Built:** `faraday-wallets`, the wallet rules that need no screen: what vouches for each key of a wallet of several keys (Yours only where a loaded key gives that extended key and chain code at its path, Checked by the person's tick, Unchecked, Wrong under a loaded fingerprint; no checks for one key), the ticks kept apart from what the keys give, the count line, the 40-character new name, and the seeds a wallet needs (the script's own quorum, and every seed where it states none, never one key); every wallet named by its id, so a press for a wallet that left is refused. The one secret it holds is the passphrase typed into the chart's field, in `faraday-pass-field` alone (a typed key is a withheld message): Enter asks the session (`CheckPassphrase`, which works it out in its own job, BIP 39's PBKDF2 of 2048 rounds of HMAC-SHA512 and a multiplication, on a copy of the one key's store: the figure is `main`'s device timing log, an event whose costliest work was a key stretch, 240 ms on the Pi 3B+, not this check's own time); while it waits the field takes no key and every press is refused (rule A26) but Escape, which closes the field and drops the answer, and an answer after the field closed, the page was left or a lock came is dropped by its ticket; it is wiped at the comparison, by Escape, by any press but the field's own or a tick, when the page is left and at a lock; a lock clears all the rest. The chart's note changes handed up (a check never of a Seed XOR or SLIP-39 part or share, a date kept only with the clock checked and the person's own day, a holder's or a vault's name of 48 characters), the rename's commit (`RenameWallet` with its first line trimmed, an empty name sending nothing), and the Wallets pages on the menu page: the wallets held, the ones that can spend first, and the ways in, each offered only where its child is built (`Ways`; the wallets area passes its `built` list) and otherwise dimmed. The wallets area routes its messages, notices and refusals to this child and drops a way in whose child is not built. The organisms draw (`faraday-organisms` `chart`): the structure chart (three rows of nodes joined by lines that run across or down and never through a node, a node's lines and button each with its own press) and a wallet's card (name, the shape line, the keys-checked count, the signatures box with Can spend or Scan a key). The Wallets page shows the card and chart of the wallet chosen; a wallet row on Wallets start opens it; each key node is ticked by a press on it.

**Open:** `faraday-wallets`: Rename, Scan a key (the scan does not name its wallet) and Name its holder are drawn dimmed, since no key reaches this feature yet, the composite drops the scan, and the chart's sheet for the holder, vault name and passphrase fields (`Press::Chart` opens the field in the child's state) is not drawn. Make a new wallet and Spend from a backup are dimmed until their children are built (Make a new wallet comes alive with its child). The chart draws the wallet and its keys only; the backup row (the places, their ages, what each holds, the check strip), the wallet's backup age and due rules (`age`), the rules that merge a sheet's ticks into a wallet by key (`merge_ticks`), the move's two wallets (the plan record's `moving`), the chart's note rules over a wallet's notes (replace on the same thing, destroy a kept part or share) and a plan's `destroy_in` are not built, as nothing in this crate reads them and a feature never depends on another; the chart's notes are changed (`NoteChange`) and handed up as `Out::Notes`, which the wallets area drops (the plan store is another child's). The confirmation and register sheets' rows (shape, repeated keys, checksum, key path line) and the wallet card's key path line, backup line, spend button and first receive address are not drawn. The wait for the wallet's seeds to load before a passphrase is compared, and Escape cancelling it, belong to whoever builds the chart's seed load; a key not loaded compares as different. The session answers a rename with Ok even for a wallet it does not hold, so no refusal of a rename is told. Add a key, Make a new key, the loose keys, the lead banner of a spend, Unlock for a locked vault, "another key can spend", "does not match its key", the silent payments card, the wide pair tile and the account choice are not built.
**Built:** `faraday-spend`'s model and rules, no screen: opening a PSBT as a spend (version 0 and 2; not a PSBT and silent payments refused), Review's stops (a Blocked warning stops, a Danger stops unless holdable or no key takes part, a holdable danger needs its hold) and Review owed again after any PSBT or warning change, Collect's refusals, Finish's refusals, the signing tally with MuSig2 states, signing through `session::Sign` with the round moved in and back, and the lock, or the last key leaving the session (Remove every key, as `main`'s `clear_spend`), dropping the spend with its round; `needed` reading the spend paths of a miniscript wallet; refusals as typed causes worded in `present`'s table; the ways a wallet with several is spent, read against the first input's sequence (`paths`); the Outbox files (the signed PSBT, the finished transaction and the part file) through `PutOutbox`, beside a different file of the name and taken back at a nonce hold; the register sheet's state, rows of keys with their marks and ticks, and hold through `AddWallet` and `ConfirmWallet` (the hold is the wallet's confirmation, as in `main`; what is said says how many keys are not checked); and the card, title and choices of every step, with every press the flow defines drawn (the register sheet is drawn as the card while it is open), the part file's answer used only while the file read still waits under its name; Review's warnings, each drawn in `main`'s words and its level (a Blocked one and a Danger as what is lost, a Caution as a caution, a notice plain; a fee a hold accepts (F136) as `main`'s `review_stop_block` drew it, the fee, its rate and its share of what is sent in the error tone, the cases such a fee is for, and Hold to pay this fee; the danger line of a key path that is another key's first, as a caution; each recipient's address whole in groups of four; the wallet a transfer pays named under Sends; a height lock that holds as a plain line; the wallet's keys with their states while any is not checked, one green line once none is) with the table of inputs and outputs worked out with the inspection (the wallet's own change marked verified, the fee); and signing through the session owner's `Sign` (never sent while a step before Sign is not done, a Blocked warning stands or a Danger is not held, as `main`; a Collect that added only signatures or nonces does not hold it; the held dangers go with it; a spend whose wallet is not loaded is asked as well, with a stand-in wallet handle the session ignores) with its answers: `Signed` marks the keys of `signed_inputs` as signed here, `NotSigned` is worded as `main` worded it (the session's refusal of a transaction signed before with other amounts is said in `main`'s words with no step opened, 03 §7.7) and gives the round back, which a refusal ends as its nonces are used; after a `Signed` answer that is not a pass of nonces alone, Spend sends `NoteAmounts` once with the transaction's hash and the stated amounts, none when an input states none (the rule is `SignedAmounts::stated`, the kernel's, which the session's `Sign` uses too). The PSBT's way in is a held file's handle, never a carry row (`CARRY` is empty: a carry row is a value the page is opened with, and the spend is begun by a message after the page opens, as Decode's is): `Own::File` asks the session's `TakeFile`, `Own::Taken` opens the spend on the bytes under the file's name, and a file that is no PSBT, a silent payment's, or gone is said as a note (`Said::NotOpened`, `Said::NoSuchFile`) with no spend opened.
**Open:** `faraday-spend`: the screens' remaining parts (the table's Show and Hide, Review's Replaceable and Not signalled row and the note that the transaction id changes when signed, a key's xpub on Review's key block and its tick, which reads only a key's own tick, so a key not held reads not checked, the first addresses of Check, the sheet of the ways of a wallet, the MuSig2 nonces and the signatures box, the register sheet as a dialog over the page and not the card, the wallet's shape in the wallet fact), Practice's sample PSBT (the device app drops it, so a PSBT reaches Spend only as a held file), and the register sheet's ticks reaching the wallets' key checks (`Said::Registered` carries them; no session call takes them); the nonce check, Compare's other transactions and the nonce history (their home is undecided); Follow of the PSBT's network; the wallet sheet's wording of paths (`wallet/paths.rs`, the wallets' own).

**Built:** `faraday-addresses`: the address read (`address_read`: a `bitcoin:` link, a checksum fault, another network's address), the pasted-secret check (`pasted_secret`, the shared text check of `faraday-secrets` named by what it found), Explore's path rules (`parse_path`, `implied_script`, `account_of`, the page step), and Check an address: its state (the field of the text-field part with white space refused, the refusal, the look, the list of a file's addresses, a ticket for each of the file, the clipboard and the look), the search of the loaded wallets' first hundred addresses, the look further to a thousand and ten thousand as chunked jobs answered under a ticket, the file read (empty, over 64 KiB or not UTF-8 is not text; a wallet's descriptor and a secret refused; one address checked, several listed), the end of a look when the loaded wallets change, the lock; the search of the standard accounts (BIP-84, 86, 49, 44, account 0) of each loaded key that no wallet is the same as, through the session's key text, a find named as the key's account; and Check an address as a step flow (`Check`, `docs/FLOW-CONTAINER.md`): the Address card (the field, Scan and Paste, the waiting text files) and the Result card (a file's list, or the answer with the longer looks and Stop, then Back to the list or Another), Your choices naming where the text came from and never the text, Back from the Result keeping the text, Escape leaving or going back to the list, built in the wallets area on a line of its own, which sends a scan's answer to it and takes its leave; and Explore: its state (the key, the path as typed or the first preset, the script for a path whose purpose names none, the page, the list's chain and first index, the search's text and depth), the path's presets and index step, the reading of the path (the extended public key, the public key and the address, worked out once for what it is of and kept), the Addresses page (ten addresses of the account from any index, on either chain), Find an address (a typed or pasted address or part of one searched through the first hundred, thousand or ten thousand indices of both chains as chunked jobs answered under a ticket, up to fifty matches kept, a whole address ending it), the eyes (the key's secret, the extended private keys, an address's private key, each wiped at a step change, at Hide, on leaving and at a lock), and Make a wallet at a standard account of a loaded key (its first address checked against the key's own before the session adds it), built in the wallets area on a line of its own. The ways over: a find in a loaded wallet or in the account of one draws Open the wallet and one in a key's account no wallet is made from draws Make a wallet (one AddWallet of that account, a refusal worded under the field, a late answer dropped); Explore draws Open the wallet beside its made wallet and where a wallet of the account is loaded; each is the feature's `Out::OpenWallet`, which the wallets area routes to the wallets feature's open; and the wallets area's `Msg::Show(Page::Explore)` starts Explore's reading as its first press does.
**Open:** `faraday-addresses`: the files menu sheet (the page draws the waiting files itself), keyboard keys on the pages (no composite routes them yet), Sign a message on a found address (the wallets area's `Out::Go` and the device's arm for it are built; this feature has no way over that sends it), the sheet of a made wallet (the area draws no sheet for this feature), the match marked inside a found address, a sample address in Find, the child seed's notice after a made wallet, and the made wallet's name (the session names it); the wording of a text that is another kind of file (main's per-kind line); a row's look resumed to the depth asked when the row is reopened (Back stops it, and Look further is pressed again).
**Built:** `faraday-silent` and its line in `faraday-wallets-area`'s `built` list: the four cards Key, Address, Scan key and Check a payment (the loaded keys chosen by fingerprint, the address with its labels stepped from the first one not handed out, the scan key into the open vault as a note), the record against the loaded keys (a record that differs gives no address, no labels, no scan key and no record file; one no loaded key checks gives its address with no label and a line saying it is not checked; a record under another fingerprint over a loaded key's points differs), a key waiting for its backup giving "Back up before you receive" and refusing labels and the record file, the record file `silent-<fingerprint>.txt` to the Outbox, Add as a wallet through the session, and Practice refusing the scan key into a vault, and the scan key's note under `main`'s title line (made by `faraday_keys::silent::Receiver::scan_key_note`; the toast carries that text as written). A wallet the session refuses is told with the refusal's own words, as `main` told them. Check a payment reads the chosen Inbox transaction or PSBT and, from every other transaction in the Inbox, the previous outputs it spends, and says whether it pays the page's key: paid outputs by label, pays nothing, spends nothing a silent payment is made from, not signed, key not loaded, or the transaction it needs; the paid outputs are held against BIP-352's published receiving vectors (`tools/vectors/bip352`), and a record's unchecked address against the address the vectors publish for its keys. The page's work is done in `update` and kept public (no receiver is kept; the files read for a check are wiping buffers a lock empties). A Save the vault refuses for want of memory toasts what the record needs and what this computer has free, in MiB (`faraday_present::memory_short`), once `faraday_port::ask::Memory` answers.

**Built:** `faraday-silent`'s DNS record, the scan key and the `sp()` descriptor out, and the Wallets tab's entry. The Address card ends in the DNS record (BIP-353): a Name and a Domain in two text-field boxes (a press on a box gives it the typing, and each box declares its own key route, so a key reaches the box drawn focused and the page takes none by its name), a line under a box that is not a valid DNS name, and once both are filled and valid the name as it reads and the record line; a record is made in `update` and kept in the page's `Derived`, which the typed name and domain key too, and while the key waits for its backup the address is held back and so is its record. The scan key card's Scan key out and sp() descriptor out each send a `SecretOut` up as `Out::Secret` (the file `spscan-<fingerprint>.txt`, and `<fingerprint>-sp-descriptor.txt` of BIP-392's `sp([fp/352h/coinh/accounth]spscan1q…)`, both read through `Reveal::OutboxFile(Part::ScanKey)`), which `faraday-wallets-area` lifts as its own `Out::Secret` and the device composite opens the Secret out sheet with; Practice refuses both, as it refuses Save into the vault; a key waiting for its backup and a record that differs refuse both with "No address for this key" (the descriptor makes the address, so it goes out no sooner than the record file); and a wallet whose key is not loaded has no scan key to write (the descriptor says "Load key {} to write its sp() descriptor"). A silent payments wallet's card on the Wallets tab carries a Silent payments entry that opens the page on the wallet (`Out::Silent` of `faraday-wallets`, `Own::Wallet` of this feature, which asks `Out::Open`). The descriptor is offered on the page, not under the backup checklist's more options as `main` had it (the checklist's public file rows are not built).

**Open:** `faraday-silent`: the QR codes (the code sheet exists; each silent value's row does not yet open it, and the DNS record's "as QR" with them), and the account sheet (a Coldcard export holding a single-sig and a silent payments account asks which loads: no way on `next` loads a wallet file as a wallet yet but the boot import's, so the sheet has nothing to be asked from; the intake reads one account of such an export). The label counts are raised into the open vaults' wallet records at each label handed out and read from them at each press (03 §7.6); each vault's refusal of a count is told as the toast "Label count not saved in {vault}: {why}" (a read-only or full vault once until its version moves, another until the count is raised again), and a count refused for memory or by a seal that could not write waits for its own record and is sent again at the next press and storage notice, not at every worker answer (03 §7.6 asks for that; not built). A vault with no slot label is named "Vault" in the toast, where `main` named it by its file name, which the shared view does not hold. The counts of the session's wallets and those handed out are raised again at `Changed::Opened`. Not built is the retry while a seal runs (a count refused while a vault is being sealed is not told and is not sent again), and the session wallet's own count, which this flow does not raise (`main` raised it by `AddWallet` sent again). The page's work is the kernel's `Derived`, keyed by what the work reads: the key, label, wallet, the wallet's record, the loaded keys' fingerprints, whether the key waits for its backup, and the network. It is not keyed by the session's edit count, which moves with changes the page is sent no notice of, nor by the vaults' counts, which do not move yet; the vaults are read again at each press. The checked address and its labels (`faraday-keys`'s receiver, derived from a seed) are not held against the BIP's vectors, whose keys no seed gives and which `faraday-keys` cannot build a receiver from; `faraday-bip`'s own test holds the derivation over them.

**Built:** `faraday-core-import` and its line in `faraday-wallets-area`'s `built` list: the two cards File and Result as a `StepFlow`, from `main`'s `core_wallet/` (the wallet files of Files as rows, the landing page folded into the File card, the passphrase typed in the passphrase field and read by the Read button or Enter, the file asked for from the session and read on a job in two hops each under its ticket so that a late answer is dropped, the passphrase leaving the field when the read starts, the reader's refusals shown on the File card, the verdict, facts, descriptors, kept `combo()` descriptors and failed records of the Result, each active receive and change pair as a Take row sent to the session as a wallet read from the file, named from the file's name, and its page opened); Read, the passphrase and Take refused while a stick is in the way, a read or an add runs, or the file is not whole; a lock wipes the passphrase and the chosen file. The Tools tile (Read a Core wallet) and the Files row's Read a wallet file open the flow, and a wallet of several keys, which the session holds back for the sheet that shows its keys (`AddRefusal::Unconfirmed`), is shown on the Result card as that sheet: each key's number, fingerprint and extended key, the line to compare each with its own device, a hold that sends `ConfirmWallet` and opens the wallet's page, and Cancel; Back, Another, choosing another file, a lock and another Take put it away unadded. A tap or a key never completes the hold (a product test shows the sheet and that a tap adds nothing; the hold's completion is tested in the feature).

**Open:** `faraday-core-import`: Practice's sample wallet files (they need a kernel `SampleAsk` variant and the core-wallet bytes in `PracticeSamples`).

**Built:** `faraday-secure-boot`: making Secure Boot keys (refused in Practice; the clock first, then one draw of 64 bytes to the session, the keys made as a job and answered to the ticket that asked), the sheet over an open vault's Secure Boot record (the Keys, Images and Sign pages; the owner GUID and the common names; the enrolment's nine files put in the Outbox under one ticket, with the own-keys-only choice; Check an image against the db certificate), the release check (the Inbox's image, `SHA256SUMS` and its signature taken by name in any case and judged by `faraday-sb`'s `release::check`; a file that is not an EFI image, no sums, another signer, a release older than the running Faraday, or sums that do not list the file each refused for its own cause; the running version is `View.settings.version`, which the settings owner sets from its `VERSION`, and while it is empty or `0.0.0` no boot program is signed and the page says so), Hold to sign judging the Inbox again before it draws the signing blinding, the signed image put under its own name, the backup flow's Make in a slot of its own that Close and leaving the page leave alone, the sheet taking Close, Back and Back to the keys while an ask waits (they forget the ask, so its late answer is dropped) and refusing the rest, a lock that stops answering the backup flow's Make in flight with an error and freeing its slot, and the rule that drops a late answer by its ticket; the sheet holds no secret.

**Open:** `faraday-secure-boot`: `faraday-keys-area` routes `Out::Made`, `Out::BackUp` and `Out::SetTime` nowhere yet (`built::SECURE_BOOT` is false); the power-off reminder and `SecureBootAtStart`, the own-randomness row, the backup row and the PK, KEK and db names as three labelled rows are not built; the signing and the enrolment's files are worked out in the update, not as pool jobs.

**Built:** `faraday-backups-list`: the records of every wallet's backup (places, marks, checks, ids, Krux codes, the plan's answers) and what a lock keeps of them (`CARRY`, the kept lines and what each refuses, the RAM-only older marks, held checks and place lines gone at a lock), the rules that word a place (an older copy a warning, a place with no dated check Checked only when checked this power-on, a due check a warning, an unprotected secret file outside the vault an error, public files On the stick, For the stick or Not made, the vault line told by all 32 bytes of the master id), the wallets listed once by id with a locked vault's summary naming one only with a checksum and an id, Home's two counts, the wallet card's backup line, and which vault takes a dated check and the notes it writes. The page (the wallets in a list pane with the one chosen beside it, or on a small panel the one chosen with Previous and Next dimmed at the ends; with no wallet, Make a new wallet and Restore, each offered only where its page is built and drawn dimmed otherwise, the composite dropping the out: Make is dimmed until Create is built) and the composite's `built` line, routing and carry; the ages of a place's dates are `faraday-plan`'s (a date after today counts as due, an older copy at a place is a warning), given to the rules through `ages`. **Open:** Open the wallet, Back up (or Continue) and Unlock are drawn dimmed with no press, and so is a place's row (the wallets card, Back up's checklist item for a place and the vault area's unlock are not reachable from this feature), the composite's reads (the open vaults' wallet and plan records, the locked vaults' summaries, the last visit's receipt, the Outbox's seed names, a wallet's shape and its check interval, which a wallet's margin shortens: until it is read every dated copy reads due), a secret place's tag in the warning colour (the row's one trailing colour is the state's), and Make a new wallet, dimmed until Create is built, the map of a plan's places (`backup_spots`) that Back up gives when its checklist is made, the messages from Back up that reach the records (`Area`'s methods exist; Back up's `Out` has none to send), the vault write of a dated check and the held checks' dating at an unlock or Set the time, and the page's scroll.

Its normal edges: the feature base, its eleven direct children's crates. Dev: app-test, testkit, bip, keys, text (its tests read the seeds sheet's wallet and fingerprints).

**Built:** `faraday-backup-flow` and its line in `faraday-wallets-area`'s `built` list: the plan, its edits and refusals, the sticks and their figures, the live state a lock wipes, the seven steps, the kept lines a lock carries (every flow in progress, a wallet's part line for line, the holds in their own entry, the notice of one dropped, which the composite lifts) and the receipt, and the cards: Where it will be kept (a press is drawn only where it changes the plan; a vault with no file chosen or known has the press **An existing vault** or **A new vault**, which makes it the other), Bring in the sticks (a waiting figure takes the next stick; Continue refused while one waits), Lock (the lists of what the lock keeps, each backup made and not yet written with its places written, and the files for the stick, and of what it wipes, each vault a sealing lock would lose, the seals waiting for randomness, each key and wallet by where else it is (in the open vault that still holds a record of it, read by the vault owner, the one read the Power sheet shares in `faraday-present`'s `lock_read`), what is nowhere else first and in the error colour, worked out in `lock_list` and not while drawing; its one press asks for "Lock and write"), the Vaults, Make and Write cards with Continue drawn refused as the flow refuses it, and Done. The composite drops `Out::LockAndWrite` and `Out::Dropped`: its `Out` has no way to ask for a lock (05 R6) nor to close a vault.

**Open:** `faraday-backup-flow`: the quiz at Make, the stick reads and writes (the stick visit) and the storage asks, the sheet of a checked stick, Check it later and its dialog, Use another, the save's refusals, which are `main`'s (`vault_refuses`) and wait for Make: a vault that cannot write (read-only, or one the store cannot write), one too full for the key, memory short (`Room::Short`), and that every vault takes the key or none does, a vault not open being skipped at the save and asked to be open at the Vaults step, the Lock card's lines for each vault with how current its file is (the receipts that say it are the backups list's and no feature reads them), a key's checked copy (the backup's check is not built), the line that Make a new wallet ends (nothing the session holds says which feature held a key, so neither the card nor the Power sheet draws it until a read of whether Make holds one exists), a consumer of the carried holds (a key page's Backup row, a wallet's held list) and of the wallet part's again and set-up state, the kind and form numbers `again` keeps are checked against a list in this crate, not against `faraday-create`'s, the receipt (it moves to a part for the stick visit), the card or stick wording of the Bring in and Write titles, and the lock and vault close the composite drops.

**Built:** `faraday-spend-backup`'s model and rules, from `main`'s `spend_backup/mod.rs`: the state (route, card open, pages closed, wallet chosen, what came in, the guess, every field `#[lock(public)]` since it holds no secret), the pages and which are done, the question What do you have? asks, the intake's decisions (a code taken as a SLIP-39 or codex32 part only if it parses and keys may load, a seed read told by the described wallet's slots, a wallet file taken only with no description open, the description's auto-open, a PSBT during a spend collected or refused), the guess's ways (`GuessWay`: one key walks native SegWit, the passphrase question, Taproot, nested SegWit, legacy; several keys their own shape first), a wallet's slots and the keys held toward its quorum, and the refusals (not a seed; the key store's, "This key was not taken"), a loaded seed's passphrase sent to the session (`Own::Typed`, answered by `Own::Made`) for Check the money's question and Again's replace, and Add its passphrase asking the sheet. **Open:** the composite carrying the seeds sheet's choice (`Out::Chosen`) to `Own::Typed` and the sheet's passphrase asks (`Ask::GuessPassphrase`, `Ask::ReplacePassphrase`, `Ask::Passphrase`) to the sheet (the wallets area drops them), the Stray seed's `Own::Made` after the scanner adds a key, and `main`'s repoint of the seeds piece's key list (`spend_backup_seed_with` pushed the made key into `seeds.keys` when it was empty, which a later Everything or remake reads; `made_with` repoints only what came in and the plain seed).

**Built:** `faraday-spend-backup`'s steps (Map, What do you have?, Check the money, Write the payment, Bring, Put everything away; the pages listed from a wallet's card are Check and Write) as a `StepFlow`, their answers, and the cards: the map, What do you have? (the ways in, Not sure, what came in, the question, the wallets open, Start over), Check the money (the ways tried, the guess's questions, receive and change addresses, No money shows, Show more addresses), Write, Bring and Put everything away, each with More about this; the presses as typed `Own`/`Out` (scan, type the words, files, stick, lock, power off, QR of the wallet, wallet checked, the wallet made again as the guess's next way), Type the words and Add its passphrase for a stray seed drawn refused while keys may not load; the question's Yes, Add its passphrase and Again's Type a passphrase ask the passphrase sheet only while a guess is asking, a stray of the described wallet is listed, or a seed is held, as `main` did. Check the money lists no address and offers no "Yes, my money shows" for a wallet one of whose keys waits on the published-words caution, and says "Back up before you receive" in place of the addresses, with its Yes kept, while one of its keys is held for its backup, as `main` did; the stick's two buttons are refused with no stick listed (storage attached but not listed counts as none), and with a secret held or a vault open (the Lock button beside), as `main`'s stick row; That's everything and the remake carry the one seed's fingerprint, and No money returns the address list to three on each chain.

**Open:** `faraday-spend-backup`: the Loaded overview (the tab's first screen with something loaded; it is no card), the vault section and unlock of What do you have?, the shape question of several seeds (the seeds piece's form), the spend's own steps between Bring and Away, the effects, the composite's wiring (`Own::Begin`, the notices of a key or wallet that comes or goes, the kept state across a restart), `spend_backup_seeds_kind` and the typed-words search, and the readiness of wallets with a miniscript or tree policy (`quorum`), Check the money's unchecked-keys caution line above the addresses, Rebuild drawn only when the sheets merge whole, the signer rows of Bring and Write, and a spend under way (no spend is read as open until `faraday-spend` publishes it, so Bring is never skipped).

**Built:** `faraday-stick-visit`'s model and rules: a stick arriving or leaving, told from the listing and the kernel's attached storage by what was seen last (a clean process takes it and Files shows the visit, any other is offered Lock; one arriving while the camera is on, which the page tells it by `Msg::Camera`, is held back and taken when it goes off; the last one out ends the Pull sheet and lets what waited carry on), the visit's gate (from Add a key it goes with a secret held, from any other page only with nothing held, with no stick in never), copy in (each ticked file asked once under the batch's ticket, a late or unasked answer dropped, a picture's SeedQR codes only on the person's own tick), write out (the Already on the stick sheet and Replace or Keep both only while it stands, the bytes taken from the session, hashed and written whole, the file marked written only as the session confirms its hash, a not clean process writing nothing and showing the Write out sheet), a vault name taken on the stick (Overwrite only with the hash of the file there, the bytes sent again checked against the first send), the kept "Lock and write" (`WRITE_WAITING`: names and hashes, read back whole or not at all, written only to the stick it named and only for a file whose name and hash both match), the files known the same on a stick (`SameFiles`, forgotten with the stick, marked by name, size and hash), the stick pills and their folders (a press plugs a folder in only where the sticks are folders).

**Built:** `faraday-stick-visit`'s screens: its two cards, declared in its own press and placed on the Files page by the menu page template (`Model::into_cards`; the visit has no page of its own and places nothing): In Faraday (the Outbox by exposure and the Inbox's files with ticks, each file's ⋮ opening Files' own menu for it, Select all, Write N files, the receipt of the last write) and On the stick (the stick's chips and files with Import N files and Unselect all, each file but the settings file with its ⋮; the Lock card; the line that an attached stick cannot be read, or that none is in; the log's last two lines at its foot); the Already on the stick, name-taken (Overwrite hold only with the file's hash), Write out and Pull sheets and a stick file's menu (F54: its kind and size, Cancel, and Delete from the stick in the error tone, F332 point 6, which opens Delete files with that file alone ticked, a vault there asking its hold), each through the sheet template over the page at its own anchor (`sheet`, `ANCHORS`), a press on it routed as any sheet's; a menu goes when its file leaves the stick it was opened on, at a pull and when the page is left; the default ticks of a visit, the unreadable-file gate (over the read limit, a vault over 4 MiB as with memory unknown) and the receipt.

**Built:** `faraday-stick-visit`'s write through a lock: the take-away's Write (`Msg::TakeWrite`, its offered names, of them the ticked) written whole when the process is clean, with its scope kept across the Already on the stick sheet; from a process not clean it hashes each ticked file and keeps the names, hashes and the stick for the lock, and its label for the sheet that asks (the Write out sheet's Lock asks it, Not now gives it up, a hash that comes after a cancel is dropped by its ticket, no stick shown keeps nothing), and the next process asks the same sheet for a taken name and writes only a file whose hash still matches; the idle lock gives the kept write up (`Carried::mark_idle`, set where the runtime carries for the lock, read by the visit's carry). The kept write is given up when the stick it named is pulled or the page is left (the Write out sheet closes with it). The last stick going closes Power's Lock sheet, takes the person back to the flow the visit began on (Create, Restore, Spend from a backup or Add a key: the device product keeps that page at the visit's `Show` and shows it again at `Pulled` while Files is still shown, and forgets it once Files is left; from any other page the person stays on Files) and says "Stick removed", or, where the boot import's seeds load at the pull, "Stick removed · N keys loaded" once they are in (the Files composite holds the note for their count).

**Built:** `faraday-stick-visit`'s copy into the Inbox and its routing in Files: a file read from a stick is put in the Inbox by the visit's own `PutInbox` ask and named and numbered as the session answers (`Msg::Put`); one the Inbox reads as a secret that the person did not tick is taken out again and said not copied, whichever batch the answer is for, and a file is known the same as the stick's only under the name it came with and only for the batch asked last; a vault from Files goes over the same vault on a stick only when the vault owner has seen its hash as a copy of an open vault (`vaults::Read::made_or_unlocked`, as `main`'s `vault_is_this_sessions`: the owner records the hash of a vault made, of the file a vault is unlocked from and of every seal, and carries them across a lock as `vaults.summaries`) or the visit's own last write put those bytes on a stick (a take-away's write does not count, `Receipt::by_flow`), at the write and at the name-taken resend; every vault is written with the owner's copies list (`vaults::Read::vault_copies`: its lineage by seals and itself, as `main`'s `vault_copies`), so the disk process takes a copy of the same vault on the stick for it and refuses one this session did not unlock or write; files in flight are told apart by name and handle; the name-taken resend sends the file by the handle and box it was first sent from; a stick leaving makes every hash be asked again, so a stick that stays in is never left unmarked by a dropped answer; `faraday-files-area` routes the visit's messages and notices, carries its kept write and refuses its Copy while the boot import's list is up (put up with the list, down at Later, at another stick arriving and when the import's reads end). The visit's outs are routed by the device's `files_out`, reached once the device's `built::FILES` is on (it is off, so no stick notice reaches the Files area there yet): `Show` opens the Files page through the product, which keeps the flow page it leaves (held back for the boot stick alone at its first look, as `main`'s `import_keeps_home` did), `LockFirst` shows Power's plain Lock sheet (which ends an ask the Devices sheet under it held) and `Lock` asks the lock with its sheet first, each passed up by the Files composite.
**Built:** `faraday-stick-visit` refuses a file in a backup (`main`'s `in_the_backup`): `AtLock::held_files` (provided, none by default; the derive, `Option`, `Vec`, arrays, tuples and `Flow` forward it) is filled by the backup flow from its made flow until it is done (sealed vaults, public files, each stick's files, the flows beside too), collected by the runtime into `Facts::held_files` after each event and not latched; the Out press, Select all and the default ticks skip those names, and their rows read "In the backup" (not Ready) with no press, and Select all's label leaves them out. A take-away's names are not filtered by it (`main`'s take-away names only left out a secret).

**Open:** `faraday-stick-visit`: the notice of secret files holds only what the import left on a stick (not what a write or a copy of this visit leaves); Import and load and Import and sign (drawn dimmed: Files has no owner change that loads or signs a file the Inbox just took); the settings file's row and its write (`faraday-settings` holds the file's text as a function of the person's choices, but no kernel read gives it to a feature, and the one fact this ticket added is the vaults'); a waiting message's file held back from the ticks and the write (`main`'s `message_file_waits_now`: not yet, messages writes no signed file and keeps no record of one); the boot import's own outs (`Brought`, `Unlock`, `Scan`, `Reveal`, `LoadAfterPull`) are dropped by the Files composite until the frame takes them; a file the Inbox reads as a secret and the person did not tick is in the Inbox until the session answers, and then taken out; what a picture's codes make in the Inbox beside the picture (`main`'s `qr_read`); the spend's own "Lock and write" (its plan and end card), the Outbox delete dialog, the stick pills and the badge of a stick not visited yet (the frame's), the flow's slot lines, name-taken's body for another vault and the receipt across a lock; the visit's `Scan` is dropped by the Files composite (the visit asks none and Files has no scanned-text path back to it), at a pull `main` also went to Unlock for a vault sealed for the visit (one not open, in the Outbox or written by the last write), which is not done here: no read tells the app which vault file is open, and the app has no route to the vault owner's Unlock of a file; no page sends the visit's `Origin` (Add a key draws no "Import a key file", and a stick arriving tells Add a key nothing of whether it is shown), so a visit from Add a key goes back to Add a key, not to the page it was opened from, its Import does not load the key files at the pull as `main`'s did (the count is the boot import's seeds alone), and a visit with a key held is never begun from it; `LockFirst` shows Power's plain Lock sheet, not `main`'s stick sheet (its title, Scan instead, Lock and use), and a mode change's sheet under it keeps its mode (Power's, outside this grant); the device does not drop `Show` and `LockFirst` while the backup flow's page is shown, as `main`'s `flow_stick_arrived` did (the device holds no shown page and the wallets area exposes no fact of it), so each backup stick plugged in over an unclean process raises the Lock sheet over the flow.

**Built:** `faraday-seed-checks`: My seed makes my wallet's flow (the Seed, Passphrase, Account and Result cards, the check's key held in the flow's own store, the five accounts and a typed path, the Result at its published vectors, the stick refusals, the step back that reads the key again, and a lock that leaves no words, passphrase or key), Check my copy's typed check (`copy_check.rs`: words, a passphrase on paper and a value typed back, the SeedQR's numbers, the copy grid's size and mark) and Check a multisig setup's seed (`multisig_check/`: a setup's text refused for a private key, a failed checksum or one key, and what the seed is to each cosigner). The cards (`present.rs`, `model.rs`), drawn on the step-flow container: the open card with the answered cards above it as Your choices that go back to them, the words typed and Continue, Type the words and Scan a SeedQR (asked once, its answer read once and dropped when none waits), No passphrase and Add a passphrase with the pair of fields and Use this passphrase, the five accounts and a typed path with its script, and the Result's facts with the xpub in either spelling, Another account, Another seed and Done; every press goes through the one gate, so a stick in the way draws the passphrase controls dimmed with their line, and Check a multisig setup's flow draws the Seed and Passphrase cards only and ends at Done, with its page title in the container's heading (`ShowFlow::page_title`). The Seed card's grid (`present.rs`, `typing_blocks`): the count chips, the words taken in their places (`Cells`, drawn secret), the word being typed and the words it can become as a line on the computer's keys, and on the word keyboard a pill for each candidate whose press puts the word in the next cell (`Press::Candidate`); the Result's code (`Press::Qr`): the xpub as spelled or the first receive address in one code at medium error correction up to version 25, dropped with the account and with the spelling. Keep this key (`Press::Keep`, `update.rs` `press` and `kept`): the check leaves the flow's store whole (`Keys::check_take`) and goes to the session as `KeepCheck`; its answer carries the ticket of the change, kept ends the flow as Done does with a note of the key's fingerprint, refused draws the refusal and holds the check again, and an answer after Back, Cancel or a lock is dropped with its check wiped; it is refused until the self-test has passed and while a stick is in the way. The Seed card's grid is the kit's numbered cells (`Layout::Typed` on the computer's keys, `Layout::Keyed` on a list's own keyboard) with the caret in the cell being typed in and a word the list does not hold in the wrong tone, and the keyed candidates are `Pills`; a press on a cell places the caret (`Press::WordsAt`), and the grid is the one `faraday_present::word_grid` builds, its field routed to the list's own keyboard with the keys that lead to no word dimmed. The flow is one `StepFlow` (`SeedChecks`, with its `Step`, `Answer` and `Own`: `Begin`, `OpenFile`, `Scanned`, typed keys and the presses), run by the step-flow runner and drawn on the step-flow container: Your choices, Back and Cancel are the container's (Back drops the later cards and leaves from the Seed card, Cancel ends at once and wipes), and each card is the flow's `card`. Leaving the page (`Notice::Left`) or a lock drops the words, the passphrase and the key. `faraday-checks-area` routes the seed checks' messages, notices, refusals and outs, presents and draws their two pages, asks their scan up and brings the answer back once (`Msg::SeedAsked`, `Msg::Scanned`), and a press on the Check page's tools goes up as `Out::Go`; its `built` list names the seed checks.

**Open:** `faraday-seed-checks`: the keys typed for the next word on a list's own keyboard are not drawn in its cell; Compare (the session has to compare a check moved in whole, which is not built); the other forms of the Seed card (codex32, SLIP-39, Seed XOR, Krux, a loaded key, Practice's sample); a SeedQR's digits are not read here (the scan owner delivers the words); the page of Check my copy (the backup's checklist draws it, from `WordCheck`); reading a multisig setup from the scanner, Files and the loaded wallets, and the confirmation sheet's rows. `faraday-checks-area`: the Check page itself (`Body::Check` and its model are still stubs).

**Built:** `faraday-krux`'s read rules (`read.rs`, `rules.rs`): Open asks nothing before it is pressed, a count above 550,000 needs a second Open, every passphrase form goes to the session owner in one change, the typed one first, and its answer is taken by the ticket of that ask (one that is stopped, older, or comes after a Back, a Left, a stick or a lock is dropped), what an open gives goes the seed, deeper-code, note, hex or scanner way (a seed as 16 or 32 bytes that are not text, or sealed as text as BIP-39 words or a SeedQR's digits, read as its words; a secret by the shared text check of `faraday-secrets`, a public kind by its file classification and the codec's, so a paperkey, a share, a Nostr key, a TOTP code or entries go to the scanner and never show as a note), and the options' problems, the size of a code and the sizes a sheet takes.

**Built:** `faraday-krux`'s flow (`update.rs`, `state.rs`, `present.rs`): the steps Read, Contents, Make and Code with their presses; every typed secret held by a passphrase field (the code's passphrase read, the text to put in a code, the passphrase to make one under typed twice) and the read, all wiped at a lock and emptied, the read closed and any ask forgotten when a stick arrives; From Files (listing held files that may be a Krux code, asked for under a ticket, an answer that is not the live ask's dropped, bytes that are not a code said so, nothing read while a stick is in the way or the self-test has not passed); Open (the Working card has Cancel, which stops the open; what it gave is a note or hex masked behind the kernel's reveal part (`Block::Reveal`'s Show and Hide button; eight bullets, opened only by the device check's answer to its own ask, closed at a step change, Hide, Left and a lock), with the NUL retry line, or a code inside a code offered again, then Open one level down or Not encrypted; a note offers **Use as a passphrase**, and one of exactly 16 or 32 bytes **Read as a seed** too; a seed, and a note read as one, ends the read and goes up (`Out::Seed`, through `faraday-keys-area` and the device composite to `faraday-wallets-area`'s seed sheet, `faraday_seeds::Msg::Open`), titled for the form it was sealed in and with the code's id beside the fingerprint (`kef_id_matches`, `kef_id_differs`, `kef_id_line`); a note used as a passphrase ends the read and goes up the same way to `faraday_seeds::Msg::Carry`, filling the next seed sheet's fields, and dropped again when the person leaves the Krux tool (`faraday_device::Msg::KruxLeft`); what the scanner reads ends the read and is dropped, the card saying so); Scan a Krux code (`ScanFor::Krux`, its text opening a read); Make the code (while an open or a seal runs Back and edits are refused, and Cancel and the Left press send its stop; its checks in `main`'s order, one draw for the IV, id and the count's number, the seal through the session owner under a ticket, the refusals worded as `main` worded them, and the Code step drawing the picture and the version and rounds, built in `update`); Open refused with a stick in the way; Next refused on Contents with nothing typed or more than a code holds, and on Make with no passphrase, two that differ or options the format does not take; the version, low correction, size and id choices.

**Built:** `faraday-krux`'s seal from the loaded key and its estimate: Contents picks the typed text or a loaded key (the keys listed by `Read::key_ids`, a key with no 12 or 24 English words refused as a pick and on Next), and with a key picked the id is the fingerprint of its words (`IdChoice::WordsFingerprint`, the default for a key; Random 8 and 16 stay), which the session owner writes as the 8 lower-case hex characters Krux writes (a code made from a key is byte for byte Krux's own for the same words); a key's button names its fingerprint and name with `main`'s line "This key's words"; the closed Contents line names the key as `main` did, and the Code card says the code holds the words only for a key with a passphrase (tested both ways). Make draws the IV and the count's number only and sends `SealKef` with `SealFrom::Key` and `KefId::WordsFingerprint`, so the entropy is read inside `faraday-keys` and nothing of the key is in the feature; the owner's `NoKey` and `NotOffered` refusals are said as `kef_not_offered`. The first read of a session asks `KefTime` once and the read card's count line gains the time ("10,000 rounds · about 4 s"); the Working and Making cards draw the bar of the session's open and seal jobs (`faraday-present`'s `busy`).

**Built:** `faraday-krux`'s Code step, Options and Contents as `main` had them: the code made goes to the Outbox as its picture (labelled with the version, the rounds and a typed id, never what it holds) and its `.kef` file under one stem through `PutOutboxPairBeside` (neither a secret; a code too large for one picture is the file alone), and the toast names the picture's placed name, or the file's (`Toast::Saved`); **Check my code** (a masked field, the passphrase's forms opened through `OpenKef`, Continue and so Enter pressing it; a code of typed text that opens to that text reads Checked; a code made from a key is opened and compared inside the key store through `CheckKef` (`faraday_keys::kef::seed_matches`, `Reveal::KefCode`), which answers only yes or no, so nothing of the seed reaches the feature, and a code that opens to another seed says so (`check_made_other_seed`); a Checked code's field is wiped; one that opens to something else or does not open says so and asks again; the check's field takes the keys as soon as Check my code is pressed; Skip, Back, a stick and a lock wipe the field and drop the open's answer); the Rounds field (digits only, the text-field part's `Rules::digits`, held by `Rounds`, whose hand-written lock rule `lint-layers`' `HAND_WRITTEN_AT_LOCK` names: a public count, so it holds nothing typed and a stick that arrives is offered its visit; it shows 100000 when the tool opens, again after it is left and after a lock, and it is the one count Make seals with (`Krux::options`), so Make seals what it shows; empty or outside 10,000 to 500,000 refused with the count's words) and the Label field under **A label** (the `faraday-text-field` part); **Size** as a list with the Starter's sheet under each side, **By hand: No** with **Largest** for contents no sheet takes, the Size and By hand lines on the Code card and **Copy by hand** with **Show the code**, the copy grid (`QrGrid`, blocks lettered, the sheet's printed squares grey).

**Open:** `faraday-krux`: the address, payment request, invoice, web and labels kinds of `main`'s `public_kind` text arms (no shared owner holds them); a secret or a public code an open gave has no part to go to (no scanner takes bytes from a flow), so the read ends and drops them, and a note used as a passphrase does not go on to Add a key's scanner; a Krux code read by a scanner a flow opened for a seed (Restore's and Create's slots, a wallet's Scan a key, What do you have?) is not opened there, so its seed does not reach that slot (the device drops the scan's `Out::Way` and `Out::Code`); the seed sheet a Krux seed opens loads nothing yet, as no plain sheet does (`faraday-wallets-area` drops the sheet's `Typed` and `Chosen`); the Contents pick of a loaded wallet (a flow's `present` may not iterate the session's wallets, `lint-layers` K8 rule d, and no template lists a step's pick: a missing component), the dice passphrase (the dice entry is `faraday-randomness`'s and a feature crate never depends on another: it needs its state in a part and its blocks in the presentation kernel, which `lint-layers` does not yet allow), a Krux code made for a seed's backup item and its Paper presses (`faraday-backup`'s, which makes no code yet, so no `.kef` of a backup plan reaches the Outbox from it); a stick arriving or a lock while an open or a seal runs leaves the session's job to end by itself, its answer dropped.

### 4.7 The online composite, the Starter's composite and their features

| Crate | Directory | Role, metadata | Inventory | Adds (normal) |
|---|---|---|---|---|
| `faraday-online` | `app/composites/` | composite, `online` | none of its own | device, strip, transfer, organisms-online, text, home, power, devices, guide-sheet, wallets, wallets-area (the strip's `Out::Show` opens a wallet; the frame's Power, Devices and Guide sheets and the failed self-test page are drawn here) |
| `faraday-strip` | `app/features/` | feature, `online` | `practice-demo.md` | samples, organisms-online, intake, keys, bip (the wallet a job reads), forms (the form a sample key is read in) |
| `faraday-transfer` | `app/features/` | feature, `online` | `transfer.md` | text-field, codec, crypto, intake, qr, text |
| `faraday-starter` | `app/composites/` | composite, `online` | `starter-app.md` | its seven children, transfer, scan |
| `faraday-starter-home` | `app/features/` | feature, `online` | the Starter's Home of `starter-app.md` | guide |
| `faraday-install` | `app/features/` | feature, `online` | install of `starter-app.md` | none |
| `faraday-starter-appearance` | `app/features/` | feature, `online` | Appearance and About of `starter-app.md` | none |
| `faraday-print-templates` | `app/features/` | feature, `online` | templates of `starter-app.md` | paper |
| `faraday-starter-guide` | `app/features/` | feature, `online` | the Starter's guide of `starter-app.md` | guide |
| `faraday-make-stick` | `app/features/` | feature, `online` | `starter-make-stick.md` | boot, crypto, fat, files, payload, sb |
| `faraday-starter-start` | `app/features/` | feature, `online` | `starter-start.md` | codec, crypto, guide |

**Built:** `faraday-strip`: the stick pills' marks (the strip's component draws a pill marked `Mark::Asked` with an outline and a primary layer that pulses `HOST_PULSES` times and holds, and one marked `Mark::Flash` flashing every `HOST_FLASH_MS`, both steady under Reduce motion, asking a frame only while one runs; the strip marks the boot stick's pill to flash while `Facts::asks_stick_out`); the Samples sheet (the rows as the session stands, Select all, a tick that a loaded row does not take, Load ticked reading the ticked wallets in a job and sending each to the session as `AddKept` and each key as `AddKey`, one note counting what loaded, the first wallet shown by `Out::Show`), refused off Practice and on Mainnet, with a stick in, before the self-test, with nothing ticked and while a load runs; the Size menu's `PreviewSize` order, the stick pills (a folder not plugged in has its pill, pressing one sends `ToggleStick`), the strip's shedding when the window is narrow (the later sticks fold into "Sticks · N" after the boot stick, Size reads "Size" alone, the sticks stand as one pill, then the mode's name goes and the pill reads "Sticks"), and its sideways scroll by two arrows, the wheel and a finger where the row is still wider, in `faraday-organisms-online`; the menus (`HOST_MENU_W` wide, `HOST_MENU_ROW` rows, in over medium 1 and out over short 3, scrolling inside the room above the strip, closed by Escape and by a press outside; the strip keeps the last menu's rows to fade them out), the focus border round the app's frame in This window (over `HOST_FOCUS_FADE_MS`, from `Input::Focus` and the pointer's place) and the drop edge of a file dragged over the window (`HostFact::Hovered`); the strip's look as the host's (DESKTOP-HOST §2): `HOST_STRIP_H` along the window's foot in the app's inverse surface with the page drawn in the window less the strip (`Ui::above_foot`; the Demo frame), 48 dp controls, the scheme of the opposite mode for what stands on it, the arrows and the mode's name in inverse on-surface, an open menu's control filled, a dot on each stick pill (green in, outline out).

**Open:** `faraday-strip`: which stick the Pull sheet or the backup flow asks for (the strip's component draws the 2 dp outline and the three pulses of a `Mark::Asked` pill, DESKTOP-HOST §3, but no feature yet says which stick; the boot stick's flash is built: `Facts::asks_stick_out`) and the flash of the empty Vaults page's Use a sample button (the Demo section it belongs to is not built), the aids' section in the tertiary container, the demo aids the pages hand over (the dice roller, the lines about Practice) and with them More and Rolls in the shedding order, Samples joining More, Samples' sheet in the host's look, place and fade (it is the app's sheet), the focus border's keys and the pointer leaving the window (the runtime tells the host neither), the preview's frame and its host space, the drop edge beside the navigation and Transfer taking a drop, the codex32 sample and `SampleAsk` answers.

`faraday-online` exports `State`, `Msg`, `Out`, `Press`, `Page` (06 §4.2), `Body<'s>`, `Over<'s>`,
`FrameSheetModel` (the device composite's, re-exported), and the online app. An owner's page is
the product's to present (06 §4.2), so `Body` has no owner variant and the composite names no
owner and no `Tops`:

```rust
pub struct OnlineApp { online: State, frame: Frame<Page>, find, find_focused }   // 06 §4.1
pub struct Online;                                           // Feature<State = OnlineApp, Out = Top>
pub enum Page { Device(device::Page), Transfer, Vaults(vaults::Page), Settings(settings::Page),
                SelfTestFailed }                             // the owners' pages: the kernel's types
pub enum Body<'s> { Device(device::Body<'s>), Transfer(transfer::Model<'s>),
                    SelfTestFailed(device::FailedModel<'s>) }
pub enum Over<'s> { Device(device::Over<'s>), Strip(strip::Model<'s>), Frame(FrameSheetModel<'s>) }
                                                  // `over` always ends with Strip: the product draws it along the foot
#[derive(Pressed)]
pub enum Press { Device(device::Press), Strip(strip::Press), Transfer(transfer::Press), Open(Page),
                 Power, Lock, More, Back, Forward }   // no press opens Transfer in the first Demo build

pub fn shown(app: &OnlineApp) -> Page;
pub fn frame_model<'s, R: Pressed>(app: &'s OnlineApp, view: &View<'s>, show: &Show<'s>,
                                   lift: fn(Press) -> R) -> FrameModel<'s, R>;
pub fn body<'s>(app: &'s OnlineApp, view: &View<'s>, show: &Show<'s>) -> Option<Body<'s>>; // None: an owner's
pub fn over<'s>(app: &'s OnlineApp, view: &View<'s>, show: &Show<'s>) -> Vec<(Anchor, Over<'s>)>;
```

`faraday-starter` exports `State`, `Msg`, `Out`, `Press`, `Page` (06 §4.2), `Body<'s>`, `Over<'s>`.

### 4.8 The product crates

In `app/products/`, `role = "product"`. Dev edges: app-test, fixture-adapters (routing tests). A product
reaches the kit through `templates` and `organisms` only (01 §5); `TextSize` is `templates`'s
re-export. Its `present` module names no `Ui`: the `impl Drawn<Press>` of `Body` and `Over` (the
Starter's also of `DemoBody` and `DemoOver`) are in `page` (§4.4). Each product has a `MODES`
constant (S9) and an `l1` module with one `assert_not_clone!` per top state.

| Crate | Metadata | Normal edges |
|---|---|---|
| `faraday-device-product` | | runtime, device, session, settings, vaults, bip, the feature base |
| `faraday-demo-product` | `online` | runtime, online, session, settings, vaults, bip, samples, home, devices, keys-area, the feature base; dev: strip |
| `faraday-starter-product` | `online` | runtime, online, starter, session, settings, vaults, bip, text, the feature base |

```rust
// faraday-device-product
pub struct DeviceApp { device: faraday_device::State, frame: Frame<Page> }  // 06 §4.1
pub enum Page { Device(faraday_device::Page), Vaults(faraday_vaults::Page),
                Settings(faraday_settings::Page), SelfTestFailed }
pub enum Body<'s> { /* 06 §4.2 */ }  pub enum Over<'s> { /* 06 §4.2 */ }
#[derive(Pressed)] pub enum Press { /* 06 §4.2 */ }
pub struct App;                                // Feature<State = DeviceApp, Out = Top>
pub struct Device;                             // the product value: impl faraday_runtime::Root
impl Root for Device {
    type Settings = faraday_settings::Settings; type Session = faraday_session::Session;
    type Vaults = faraday_vaults::Vaults;     type App = App; type Outside = Nothing;
    type Press = Press;                        type Options = NoOptions;
    /* 05 §1's functions */
}
pub const MODES: &[Mode];                      // S9: Mainnet, Testnet, Signet, Regtest
assert_not_clone!(DeviceApp);                  // L1, for each top state: a macro (a function cannot refuse `Clone`
                                               // on stable), by ambiguity of two blanket impls
#[derive(Public)] pub struct NoOptions;        // the device app takes no options (06 §2); `()` is not `Public`

// faraday-demo-product
pub struct Demo { options: DemoOptions }       // impl Root; App = faraday_online::Online
impl Demo { pub fn new(options: DemoOptions) -> Demo }  // the root builds the product value with it
pub const MODES: &[Mode];                      // S9: Practice (Testnet, the default), Testnet, Signet, Regtest
#[derive(Public, Clone, Debug)] pub struct DemoOptions { pub text: Option<TextSize>, pub transfer: bool }

// faraday-starter-product
pub struct StarterApp { starter: faraday_starter::State, frame: Frame<faraday_starter::Page> }
pub struct Outside;                            // Feature<State = StarterApp, Out = Top>
pub struct Starter { options: StarterOptions } // impl Root; App = Online, Outside = Outside
pub const MODES: &[Mode];                      // as the Demo's
#[derive(Public, Clone, Debug)] pub struct StarterOptions { pub uninstall: bool, pub image: Option<Text> }
```

## 5. The runtime

### 5.1 The crate

`faraday-runtime`, `runtime/faraday-runtime/`, `layer = "runtime"`. Normal edges: kernel, port,
atoms, draw, crypto, selftest, strings. Dev edges: app-test, alloc-count, leak-scan.

| Module | Holds | Exports |
|---|---|---|
| `root` | the product's trait and what it is lent | `Root`, `Tops`, `Addr`, `Stream`, `Nothing`, `OwnerState<F>` (05 §1) |
| `runtime` | the top states and `Runtime::new` | `Runtime`, `Phase`, `Workers` (05 §1) |
| `queue` | one event at a time, the cascade (05 §2) | none |
| `dispatch` | orders, asks and replies, changes served (05 §3) | none |
| `facts` | `Facts` kept from port facts, `View` and `Show` built (05 §4) | none |
| `pool` | the two lanes (05 §5) | none |
| `memo` | the runtime's `Memo` and its frame marks (05 §6) | none |
| `lock` | the lock order, the carry in hand, the scope's build (05 §7) | none |
| `frame` | the wiping frame buffer, painting the call list, the last `FrameOut` (05 §2.5) | none |
| `log` | the ring of 512 lines (05 §8) | `LogLine` |
| `seen` | what a check reads (05 §9) | `Seen`, `Mark`, `KeptImage` |

```rust
impl<R: Root> Runtime<R> {
    // 05 §1: new, event, woken, frame, phase; 05 §9: seen, record_ink
    pub fn log(&mut self, on: bool);
    pub fn log_lines(&self) -> impl Iterator<Item = &LogLine> + '_;
}
pub type OwnerState<F> = <F as Feature>::State;
```

### 5.2 The two mint sites

This answers section 05's question. `costs-lint` lists exactly these, by path and function:

- `runtime/faraday-runtime/src/runtime.rs`, in `Runtime::new`: the root thread's token.
- `runtime/faraday-runtime/src/pool.rs`, in `fn lane(...)`, the lane thread's entry: one per lane.

## 6. The adapters

All in `adapters/`, `layer = "adapter"`, each a crate of its own, so its tests carry Owner
`adapter` (07 §4, check 3). This answers section 07's question. Each library adapter exports one
type that implements `port::Adapters` for its families, a builder from its options, and nothing
of the app's.

| Crate | Metadata | Holds | Normal edges | Dev edges | From `main` |
|---|---|---|---|---|---|
| `faraday-storage` | | `Ask::Storage`, `Keep`, `Forget`, `Memory`, `Host`, `Print`; the disk-process client (02 §8) | port, files, crypto, qr, strings, text | codec, vault, leak-scan | `faraday-storage`, ~~core~~ |
| `faraday-disk` | `process` | the disk process | boot, crypto, fat, files, strings, text | none | as it is, but its freed-memory test `tests/leak.rs`, not carried (07 §6.1, F336) |
| `faraday-grant` | `process` | the grant helper | boot | none | as it is |
| `faraday-stick-adapter` | | framebuffer, evdev and touch, held-back input, the arrow, turns, sticks attached, the clean marker, the read-only root, the dev reports, the capture thread (`ReadMode::Reduced`) | port, storage, camera, v4l2, scanner, crypto, boot, paper, text, tokens | leak-scan | `shells/stick/src/` but `main.rs`'s loop |
| `faraday-desktop-adapter` | `online` | sticks as folders (the folder `Place` from `faraday-files`), `ToggleStick`, Downloads, opening, the print folder, the camera list | port, storage, files, fat, crypto, strings, text | codec (the folder `Place`'s moved test builds a vault file's head) | `shells/demo`'s adapter part, `faraday-storage`'s `Dirs` |
| `faraday-window` | `online` | the window, mouse, touch, keys, clipboard, `MovesWindow`, OS randomness, the lens (`ReadMode::Full`) | port, text, camera, scanner, tokens, v4l2 (Linux), mediafoundation (Windows) | none | `shells/window`, ~~core~~, ~~host~~ |
| `faraday-os-adapter` | `online` | `SystemAsk`, `SystemFact`, `settings.txt`, the colour scheme, writing a stick (02 §4.10) | port, boot, crypto, fat, payload, sb, text; build: payload | sb | `shells/starter/src/` but `main.rs` |
| `faraday-camera` | | frames, NV12, scaling, the list | none | none | `shells/camera` |
| `faraday-v4l2` | | V4L2 capture | camera | none | `shells/v4l2` |
| `faraday-mediafoundation` | `online` | Media Foundation capture | camera | none | `shells/mediafoundation` |
| `faraday-scanner` | | reading codes from frames on its own thread | tokens | codec, crypto | `faraday-scanner`, ~~draw~~ |

```rust
// faraday-stick-adapter
pub struct StickOptions { pub fb: Text, pub size: Option<(u16, u16)>, pub depth: u8, pub dpi: u16,
    pub native: Option<Orientation>,          // None: detect
    pub mount: Text, pub pointer_speed: u8,
    pub touch_grid: Option<(u16, u16)>,       // None: the default grid
    pub touch_name: Option<Text>,
    pub calibration: Calibration,             // { swap, invert_x, invert_y }
    pub files: Text, pub verbose: bool, pub timings: bool, pub boot_report: bool,
    pub input: Vec<Text>,                     // files of recorded input: PATH or KIND:PATH
    pub frames: Option<u64>, pub camera: Option<Text>, pub no_camera: bool }
pub struct Stick { /* every device adapter but storage */ }
impl Stick { pub fn open(o: StickOptions, waker: Arc<dyn Waker>) -> Result<Self, Failure>;
             pub fn present(&mut self, f: &port::Frame<'_>);   // 02 §1, §5
             pub fn ended(&self) -> Option<u8>; }              // 06 §2.1: 0, 75, 76
impl Adapters for Stick { /* 02 §1 */ }
/// The device's adapters behind one value: the stick's and the storage adapter's.
pub struct DeviceAdapters { /* the stick, the storage adapter */ }
impl DeviceAdapters { pub fn new(stick: Stick, storage: faraday_storage::Storage, waker: Arc<dyn Waker>) -> Self;
                      pub fn stick(&mut self) -> &mut Stick; }   // 06 §5.1
impl Adapters for DeviceAdapters { /* each effect to the adapter of its family */ }

// faraday-storage
pub struct Storage { /* */ }
impl Storage {
    pub fn disk_process(fifo: Text, ram_dir: Text) -> Result<Self, Failure>;   // the device
    pub fn folders(sticks: Box<dyn Sticks>) -> Self;                           // the desktops
}
/// Where the sticks' files are: main's `Sticks`, one method for each storage ask over the port's
/// own ask types, and the stick listing.
pub trait Sticks: Send {
    fn list(&mut self) -> Vec<storage::StickInfo>;                       // every stick present now
    fn read(&mut self, ask: storage::Read) -> Result<Bytes, Failure>;
    fn read_codes(&mut self, ask: storage::ReadCodes) -> Result<Codes, Failure>;
    fn write(&mut self, ask: storage::Write) -> Result<Written, Failure>;
    fn wipe(&mut self, ask: storage::Wipe) -> Result<Wiped, Failure>;
    fn space(&mut self, ask: storage::Space) -> Result<Room, Failure>;
    fn zero_free(&mut self, ask: storage::ZeroFree) -> Result<Zeroing, Failure>;
    fn make_empty(&mut self, ask: storage::MakeEmpty) -> Result<(), Failure>;
    fn rename(&mut self, ask: storage::Rename) -> Result<(), Unrenamed>;
    fn name(&mut self, ask: storage::Name) -> Result<(), NameRefused>;
    fn hash(&mut self, ask: storage::Hash) -> Result<Sha256, Failure>;
    fn has(&self, stick: &StickId) -> bool;                              // the stick a folder stands for
}

// faraday-desktop-adapter
pub struct Desktop { /* folder sticks, host */ }
impl Desktop { pub fn new(sticks: Text, downloads: Option<Text>, waker: Arc<dyn Waker>) -> Self; }
pub struct FolderPlace { /* impl faraday_files::Place over std::fs */ }

// faraday-camera: no workspace edge, so a frame's planes are vectors and the frame wipes them on
// drop itself (`zeroize`'s ZeroizeOnDrop; 02 §6); not Clone
pub struct Frame { pub width: u16, pub height: u16, pub luma: Vec<u8>, pub chroma: Option<Vec<u8>> }

// faraday-window
/// The window's command line, as the adapter takes it (06 §5.2).
pub struct WindowOptions { pub size: Option<(u16, u16)>, pub panel: Option<Text>, pub aspect: Option<Text>,
    pub ppi: Option<u16>, pub timings: bool, pub no_camera: bool }
pub struct Window { /* */ }
impl Window { pub fn open(o: WindowOptions, waker: Arc<dyn Waker>) -> Result<Self, Failure>;
              pub fn paint(&mut self, f: &port::Frame<'_>); }
// faraday-os-adapter
pub struct System { /* */ }
impl System { pub fn new(waker: Arc<dyn Waker>) -> Self; }
```

Each adapter implements `port::Adapters` for what it carries and answers `Unsupported` for the
rest (02 §10); a root joins several behind one value as `DeviceAdapters` does (`DemoAdapters`,
`StarterAdapters` in the roots).

## 7. The roots

All in `roots/`, `layer = "root"`. Each is a binary with one `main.rs` and an `options.rs`
(the command line), and its journey tests in `tests/` (Owner `root`, 07 §2.5).

| Crate | Metadata | Normal edges | Dev edges | From `main` |
|---|---|---|---|---|
| `faraday-stick` | `offline` | device-product, runtime, port, stick-adapter, storage | fixture-adapters, testkit | `shells/stick`'s `main.rs` |
| `faraday-demo` | `online` | demo-product, runtime, port, window, desktop-adapter, storage | fixture-adapters, testkit | `shells/demo` |
| `faraday-starter-shell` | `online` | starter-product, runtime, port, window, desktop-adapter, storage, os-adapter | fixture-adapters, testkit | `shells/starter`'s `main.rs`; its elevated copy's verbs go to the os adapter before anything else is built (06 §5.3) |
| `faraday-snapshot` | `ships = false` | device-product, demo-product, starter-product, runtime, port, fixture-adapters, testkit | none | `shells/snapshot`, `faraday-starter`'s `snap` example |

The package names are `main`'s, so the image build, the release staging and the installer keep
their binaries' names. The tour root's modules: `main`, `tours` (one module per tour of
`tours.md`), `runner` (the driver and its command line), `screens` (the secret-leak check, 07
§5.3), `targets` (the touch-target walk, 07 §5.2), `png` (the picture written at each step, with
no metadata). It depends on a tool crate as a normal edge (asked of section 01 below).

Each root's `Options` holds its product's options and its adapters' options, and the paths that
are not flags (06 §5) as strings: the stick's `Options` has `stick: StickOptions` and the disk
process's `fifo` and `ram_dir`; the Demo's and the Starter's have `product`, `window:
WindowOptions`, `sticks` and `downloads: Option<String>`. The snapshot runner's `Product` is
`Device`, `Demo` or `Starter`, and its `Command` is the product, the width, the height, the dpi,
the tour (the default one when none) and where the pictures go; `parse() -> Command` reads it and
`run(&Command) -> ExitCode` drives it.

```rust
// each root's main.rs
fn main() -> ExitCode {
    let options = options::parse();                       // S6: no event made here
    let (adapters, waker) = /* the adapters of 06 §5 */;
    let mut rt = Runtime::new(/* the product value from options */, waker, Workers::Threads);
    run(&mut rt, adapters)                                // 02 §1's loop
}
/// The loop, shared in form by each root and by a journey (06 §8).
fn run<R: Root, A: Adapters>(rt: &mut Runtime<R>, adapters: A) -> ExitCode;
```

## 8. Tools and test support

All in `tools/`, `layer = "tool"`; nothing a root ships depends on one (T1, `lint-keys-tests`).

| Crate | Directory | Metadata | Normal edges | Purpose |
|---|---|---|---|---|
| `faraday-app-test` | `tools/faraday-app-test/` | `checks = "app"` | kernel, port, strings, session, settings, vaults, testkit, crypto, keys, bip, psbt | the application's test support (07 §2.2): `TestView`, `test_compute`, `Seen`, `seen`, `work_stopped`, `answer`, `done`, `with_show` |
| `faraday-fixture-adapters` | `tools/faraday-fixture-adapters/` | `checks = "root"` | port, testkit, crypto, text, files, fat | the tour root's, the journeys' and the leak crate's adapters: fixture sticks, fixed randomness, scripted clock and input, recorded print |
| `faraday-leaks` | `tools/faraday-leaks/` | `checks = "app"` | none | the leak flows (07 §6.2); dev: runtime, device-product, demo-product, starter-product, device, session, vaults, settings, fixture-adapters, leak-scan, keys |
| `faraday-testkit` | `tools/faraday-testkit/` | `checks = "domain"` | bip, crypto, psbt, codec, qr, files, fat, vault, and the other domain crates its test data names | the test data (section 10 §6): the test wallets, seeds and words, the spends, the MuSig2 rounds, the test vaults, the test EFI image, over domain types; its edge to `faraday-core` cut, what it took from it rewritten over the domain; no application edge |
| `faraday-testkit-sticks` | `tools/testkit-sticks/` | | testkit, backup, and the domain crates the sticks need | writes the test kit's sticks; the backup stick holds what `faraday-backup` writes (section 10 §6) |
| `faraday-alloc-count` | `tools/faraday-alloc-count/` | | none | the counting allocator |
| `faraday-leak-scan` | `tools/faraday-leak-scan/` | `checks = "app"` | none | the leak allocator |
| `faraday-fontbake` | `tools/fontbake/` | | bip, crypto, organisms (the keyboards' keycaps) | bakes the fonts of `tools/fonts/` into `faraday-draw`'s `assets/` and `src/fonts_generated.rs` (`just fonts`) |
| `costs-lint` | `tools/costs-lint/` | | none | who mints and takes `Compute` (§5.2) |
| `op-cost` | `tools/op-cost/` | | bip, codec, crypto, entropy, files, intake, psbt | named costly operations' counts (F238); ~~core~~ |
| `faraday-crosscheck` | `tools/crosscheck/` | | the domain crates of `main`'s list but `faraday-core` (TS20); draw, for the picture requests alone | the cross-check server; `file_menu::sha256`'s use is its `hash` area's, now `faraday_crypto::sha256_whole` (section 10 §6) |

The counting allocator `Counting` (`allocations() -> u64`, `reset()`) and the leak allocator `Leak`
(`watch(form: &[u8])`; `arm()` and `disarm()`, each on the calling thread, 07 §6.2;
`live() -> bool`, a form in a live block of the armed threads;
`drop_checked<T>(value: T) -> bool`, a form in a block that dropping `value` freed, 07 §6.1) are
global allocators, each an `unsafe impl GlobalAlloc` as U2 allows. `faraday-testkit` has `TestSeed { name, words }` (all `&'static str`) and
`test_seeds() -> [TestSeed; 3]`, the three pairs of a name and its words (a function, since a
constant of the real words is a body's); its spends and MuSig2 rounds are serialized PSBTs, as
`Vec<u8>`, until `faraday-psbt` has a `Psbt` type.

```rust
// faraday-fixture-adapters
pub struct Fixtures { /* sticks from out/testkit, randomness, clock, input script */ }
impl Fixtures {
    pub fn device(kit: &Path) -> Self; pub fn demo(kit: &Path) -> Self; pub fn starter(kit: &Path) -> Self;
    pub fn input(&mut self, script: &[Scripted]);
    pub fn advance(&mut self, ms: u64);
    pub fn written(&self) -> &[(StickId, Text, Sha256)];    // what a journey asserts
}
impl Adapters for Fixtures { /* 02 §10's tour-root column */ }
pub enum Scripted { Touch(Point), Key(Key), Text(Text), Stick(StickId, bool), Wait(u64) }
```

`faraday-leaks` has no library code; its tests are `tests/leaks/flows.rs` (the exhaustive match
over `faraday_device::Child`, TS18) and `tests/leaks/reveals.rs` (TS19: the path the impact rule
`keys.new-reveal` names, `tools/faraday-leaks/tests/leaks/reveals.rs`), each its own binary with
the leak allocator.

**The copied-tests list** (07 §4.1) is `tools/test-headers.copied`. Its first list is every Rust
file of the copied crates that holds a test, at its path on `next`, made by
`git grep -l -E '#\[(test|proptest)|proptest!' -- <dirs> ':(glob)**/*.rs'` over the directories
of the domain crates (§2.1), `faraday-tokens`, `faraday-draw`, `faraday-atoms`,
`faraday-molecules`, `faraday-organisms` (the tests copied from `faraday-draw` and `faraday-ui`),
`faraday-disk`, `faraday-grant`, `faraday-camera`, `faraday-v4l2` and `faraday-mediafoundation`,
in the change that copies them. Measured on `main` at `d89dde5de` with the same command: 259
files (`faraday-bip` 47, `faraday-psbt` 24, `faraday-codec` 21, `faraday-vault` 21,
`faraday-samples` 21, `faraday-keys` 14, `faraday-entropy` 12, `faraday-files` 11,
`faraday-draw` and `faraday-ui` 13, the other 24 crates 75). The storage adapter, the scanner and
every ported crate are not on it: their tests are written with headers.

## 9. The wording, the guide and the tours

This answers section 08's questions.

- **Strings:** `main`'s `faraday/faraday-strings/src/en/` is `core/faraday-strings/src/en/` on
  `next`. `lint-strings`, `lint-guide`, `tools/impact.toml` and `CLAUDE.md` name that path.
- **The guide:** `core/faraday-guide/src/guide.rs` reads each page as
  `include_str!("../../../docs/guide/<page>.md")`, the same relative path as on `main`.
- **The tours' recipes:** `just tour SIZE [TOUR]` renders one tour of the device app at one size
  into `out/tours/device/WxH/TOUR/` (`default/` for none); `just product=demo tour ...` and `just product=starter tour
  ...` take the other products, into `out/tours/demo/` and `out/tours/starter/`; `just tours`
  renders every tour of every product at each size, for a change to the kit's templates. The
  touch-target walk stays `just lint-touch-targets` and is a command of `lint`. Built: the recipes are
  in the root `justfile`; `product=demo` and `product=starter` name their products, whose models the tour root
  cannot yet build, so those two end with the runner's message. `CLAUDE.md`'s example is `just tour 480x640
  spend`, and its one-module test run is `cargo nextest run -p faraday-decode -E
  'test(/^update::/)'`.
- **The top level:** §1.1 is the list `README.md`'s "Repository layout" and `lint-tree`'s `TOP`
  carry.

## 10. Every inventory file in one crate

The crate that holds each of the 82 files of `docs/migration/inventory/features/`. Where a file's
rules reach other crates, the last column names them; the crate in the second column holds the
file's screens and its update tests.

| Slug | Crate | Also in |
|---|---|---|
| `add-key` | `faraday-add-key` | `faraday-ways-in`, `faraday-word-grid` |
| `address-check-explore` | `faraday-addresses` | |
| `app-shell` | `faraday-runtime` | the product crates (the gates, 06 §7) |
| `backup-board` | `faraday-backup` | `faraday-organisms` (`board`) |
| `backup-flow` | `faraday-backup-flow` | |
| `backups-list` | `faraday-backups-list` | |
| `boot-import` | `faraday-boot-import` | |
| `check-page` | `faraday-checks-area` | |
| `child-keys` | `faraday-bip85` | |
| `codex-backup` | `faraday-backup` | |
| `codex-shares` | `faraday-codex-shares` | `faraday-organisms` (`worksheet`) |
| `convert` | `faraday-convert` | |
| `core-wallet` | `faraday-core-import` | |
| `create-wallet` | `faraday-create` | |
| `decode` | `faraday-decode` | |
| `delete-and-zero` | `faraday-zeroing` | |
| `desktop-shells` | `faraday-window` | `faraday-desktop-adapter`, the capture adapters |
| `dev-diagnostics` | `faraday-stick-adapter` | `faraday-selftest`, the frame's `SelfTestFailed` page |
| `devices-inputs` | `faraday-devices` | `faraday-stick-adapter` (held-back input) |
| `draw-base` | `faraday-draw` | |
| `drawing-compute` | `faraday-runtime` | `costs-lint`, `faraday-present` |
| `files-inbox` | `faraday-files-area` | `faraday-session` (Inbox, Outbox) |
| `flow-container` | `faraday-templates` | `faraday-kernel` (`flow`), `faraday-present` (`flow`) |
| `gpg-keys` | `faraday-gpg` | |
| `guide` | `faraday-guide-sheet` | `faraday-guide`, `faraday-organisms` (`guide`) |
| `keyboard` | `faraday-organisms` | |
| `keygen-flow` | `faraday-keygen` | `faraday-key-making` |
| `krux-codes` | `faraday-krux` | |
| `layout-rules` | `faraday-templates` | the other kit crates |
| `lock` | `faraday-power` | `faraday-runtime` (`lock`), `faraday-session` (held for backup) |
| `menu-pages` | `faraday-home` | `faraday-templates` (`menu_page`) |
| `messages` | `faraday-messages` | |
| `motion` | `faraday-atoms` | `faraday-runtime` (the motion store's owner) |
| `pane-container` | `faraday-templates` | |
| `pointer-touch` | `faraday-stick-adapter` | `faraday-atoms` (focus), `faraday-organisms` (tooltips) |
| `practice-demo` | `faraday-strip` | each feature's `refuses`; `faraday-keys` (A33) |
| `public-files` | `faraday-public-files` | |
| `randomness` | `faraday-randomness` | `faraday-session` (the session's randomness) |
| `restore-wallet` | `faraday-restore` | |
| `scanner-qr` | `faraday-scan` | `faraday-scan-part`, `faraday-scanner`, `faraday-organisms` (`viewfinder`, `qr_grid`) |
| `screen-frame` | `faraday-templates` | the product crates' frames |
| `secrets` | `faraday-secrets` | `faraday-pass-field` |
| `secure-boot` | `faraday-secure-boot` | |
| `seed-checks` | `faraday-seed-checks` | |
| `seeds` | `faraday-seeds` | |
| `session-pane` | `faraday-organisms` | the frames, from `View::session` |
| `settings-time` | `faraday-settings` | |
| `sheets-parts` | `faraday-organisms` | |
| `silent-payments` | `faraday-silent` | |
| `small-panel` | `faraday-templates` | |
| `spend-backup` | `faraday-spend-backup` | |
| `spend-signing` | `faraday-spend` | |
| `starter-app` | `faraday-starter` | its features, `faraday-starter-product` |
| `starter-make-stick` | `faraday-make-stick` | `faraday-os-adapter` |
| `starter-start` | `faraday-starter-start` | |
| `stick-shell` | `faraday-stick` | `faraday-stick-adapter` |
| `stick-visit` | `faraday-stick-visit` | |
| `storage` | `faraday-storage` | `faraday-disk`, `faraday-grant` |
| `test-kit` | `faraday-testkit` | `faraday-app-test`, `faraday-leaks`, the allocators |
| `tokens` | `faraday-tokens` | |
| `tooling` | `costs-lint` | the scripts of `tools/`, `build/` |
| `tools` | `faraday-tools-area` | `faraday-calculators`, `faraday-lightning`, `faraday-ots-check` |
| `totp-codes` | `faraday-totp` | |
| `tour-runner` | `faraday-snapshot` | `faraday-fixture-adapters` |
| `tours` | `faraday-snapshot` | |
| `transfer` | `faraday-transfer` | |
| `typing` | `faraday-text-field` | |
| `ui-controls` | `faraday-atoms` | `faraday-molecules` (the appearance rows) |
| `ui-guide-text` | `faraday-molecules` | `faraday-organisms` (`guide`, `demo_only`) |
| `ui-navigation` | `faraday-organisms` | `faraday-molecules` (`tabs`) |
| `ui-press` | `faraday-atoms` | |
| `ui-regions` | `faraday-atoms` | |
| `ui-sheets` | `faraday-organisms` | |
| `ui-text` | `faraday-atoms` | `faraday-molecules` (list items) |
| `ui-theme` | `faraday-tokens` | |
| `vanity` | `faraday-vanity` | |
| `vault-contents` | `faraday-vault-contents` | |
| `vault-list-create` | `faraday-vault-list` | |
| `vault-seal` | `faraday-vault-seal` | |
| `vault-unlock` | `faraday-vault-unlock` | |
| `wallet-backup` | `faraday-backup` | |
| `wallets` | `faraday-wallets` | `faraday-session` (what the session holds) |

A script over the file list and this table's first column checks that each of the 82 files has
exactly one row, that no row names a file that does not exist, and that every crate in the second
column is a crate of this manifest; it passes on this text.

## 11. What holds the manifest

- The skeleton is this manifest compiled: every crate, module and export above, every body
  `todo!()` (the plan's §4, step 3). `lint-layers` reads each crate's metadata and checks its
  edges against section 01 and the tables here; a crate added later carries its row's metadata
  and the change adds its row to this section. Held by `lint-layers` and `lint-docs`.
- A path this section names (§1.1, §5.2, §8, §9) is read by the lint that names it
  (`lint-tree`, `costs-lint`, `lint-leak-reveals`, `lint-test-headers`, `lint-strings`). Held by
  those lints.

## Questions for later sections

- Section 10: the one file of `faraday-vault` that names a clock or I/O path (§2.2), and which of
  `faraday-samples`' copied tests are dropped with their `faraday-core` edge (§2.1).
- Section 10: where each of `faraday-testkit`'s uses of `faraday-core` (`wallet::Origin`,
  `picture::labelled_png`, `testkit::backup_files`, `file_menu::sha`) now comes from (§8).

What this section leaves to be written: each feature's own `Msg` variants beyond the routed `Out`s
of §4.4, each kit model's fields, and the `Tool` enum's variants, which are the porting's from the
inventory files named in §4.6 and §10.
