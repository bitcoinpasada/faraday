# Secret leaks: tests that fail on a secret left in live memory or on screen

**Kind:** Spec
**Open:** no domain crate has its `tests/leak.rs` yet, so no secret type is tested to wipe on drop (§1 point 3); nor has the stick adapter, for its frame copies at exit; the screens check runs only over the tours written, and only the settings tour is; `lint-secrets` and `costs-lint` (§6) run in `lint-carried` and do not pass on next yet.

Faraday keeps its secrets in types that wipe on drop (`Secret`, `SecretText`, `Zeroizing`,
`faraday-keys`' holders, `docs/KEYS.md`), and the lints keep heap text out of the files that hold
them (§6). Neither says whether a copy was kept anyway: a model a memo kept, a part's buffer, a
string made for the screen. The tests here find such a copy by looking for the secret itself, in
memory still live after a lock, and on the screen after a frame that should have forgotten it.

What wiping does and does not reach is in `docs/KEYS.md` ("What wiping does not reach") and
`docs/SECURITY-MODEL.md` ("What locking wipes, and how"). Everything here is test-only: no shipped
program installs the allocator or any other global allocator (§8, F181). The decisions are F250 as
amended by F336, and `docs/spec/07-tests.md` §5.3 and §6 hold the detail.

## 1. What is checked

A test secret is planted through the app's input and the flow is run. The test fails, and names
the form, when:

1. **A block still live after a lock holds a form of the secret** (§3). After a lock no secret is
   kept (`docs/KEYS.md`; F281 point 2 as F347 amends it), so what is found was kept by mistake. A
   screen left keeps its secrets until the lock, so a block live after leaving is no finding. This is one of the Security scope's four
   ordinary bugs (`CLAUDE.md`, "Security scope").
2. **A frame drawn after a lock, a hide or leaving a page or sheet shows one** in its text, or a
   frame kept for it holds one (§5).
3. **One of Faraday's own secret types does not wipe what it holds**: a test drops one value and
   finds a form in the blocks that one drop freed (`Leak::drop_checked`). This reads freed memory,
   but only the type's own blocks.

Freed memory in general is not looked at (F336 point 1): a copy left in freed memory is outside the
security model (F281 point 1), and on the device every lock restarts the app and the kernel zeroes
freed pages. No freed copy is listed and no test has a way through (§7).

The scan reads bytes and knows nothing of the type that owned a block, so it finds a copy a library
made as well as one Faraday's code made. It finds copies in Rust's heap only; a copy on the stack,
in a register or in a C library's own allocator is not seen (§8).

## 2. The allocator

`faraday-leak-scan` (`tools/faraday-leak-scan`) is a global allocator for test binaries. Every call
goes to the system allocator, and the extra work is done on the calling thread:

- **Armed per thread.** `Leak::watch` names the forms of the planted secret, `Leak::arm` arms the
  calling thread and `Leak::disarm` ends it. A thread that is not armed is not listed.
- **Live blocks** of the armed threads are listed by address and size only, never a copy of their
  contents, in a table fixed in the binary that allocates nothing. `Leak::live` searches them for
  each form while the other armed threads are idle or ended.
- **A listed block starts as zeros**, so what an earlier block left in the same place is not taken
  for something the app holds, in the part of the new block nothing was written to.
- **One drop.** `Leak::drop_checked(value)` drops the one value it is given and reports a form in a
  block that drop freed. It is the only place a freed block is read.
- **A scan is a byte search**, not a parse: each form is looked for at every offset.

A global allocator is one per test binary, so every leak test sits in a test binary of its own,
never beside update tests (07 §6.2). The flows run with `Workers::Inline` (`docs/WORKERS.md` §3), so
a job runs on the flow's own armed thread.

## 3. The test secrets and their forms

Each flow plants fixed test secrets, never random ones, so a failure reproduces. They are published
test vectors (the BIP-39, BIP-32 and codex32 ones the cross-checks use), never a key that stands for
anything. A secret is looked for in every form the code can hold it in:

| Secret | Forms |
|---|---|
| A seed's words | the phrase as text with single spaces; the indices as `u16` (both byte orders); the entropy with its checksum bits packed |
| Entropy | its bytes |
| The BIP-39 seed | the 64 bytes |
| The master key | the 32-byte key and the chain code; the 78-byte serialised form; its Base58Check text (`xprv`, `tprv`) |
| A child private key | the 32 bytes; its WIF; its text in a descriptor or a PSBT's key record |
| A codex32 secret | the string as text; its payload bytes |
| A SLIP-39 share or an aezeed | its words and its bytes |
| The passphrase, and a vault's | its UTF-8 bytes, in NFC and in NFKD |
| A vault item's secrets | each field's bytes; a TOTP secret as bytes and as Base32 |

A single word of a phrase is never searched alone: it is a word of a public list. The test secrets
are long and unusual, so no form matches by chance; a PIN is looked for only in its own tests.

## 4. Where the tests sit, and which flows run

| What | Where |
|---|---|
| A flow's secret is not live after a lock, nor drawn after its screen is left | the leak crate, `tools/faraday-leaks/tests/leaks/` (`flows.rs`; `made.rs`, what is made; `typed.rs`, what is typed) |
| Every reveal has a flow that ends clean | the leak crate's `tests/leaks/reveals.rs` |
| A Faraday secret type wipes on drop | the type's domain crate: `tests/leak.rs`, the allocator as a dev-dependency |
| The stick adapter's frame copies wipe at exit (rule P13) | the stick adapter's `tests/leak.rs` |
| Nothing planted shows after a lock, a hide or leaving | the tour root's screens check (§5) |

**The leak crate** (`tools/faraday-leaks`, a tool that checks the application) runs the device
product whole through the runtime and the tour root's fixture adapters (`tests/leaks/harness.rs`). A
flow presses drawn controls as a person would, plants its secret, and ends by leaving the screen,
closing an eye or locking; a lock is the runtime's own (hide, `at_lock`, the model dropped,
`docs/AT-LOCK.md` §5), and the scan then runs over the thread's live blocks. A flow of a Faraday Demo
or Starter lock, which rebuilds the model in process, scans after the rebuild as well. A flow's
header Invariant names the flow ("A seed typed in Add a key is not live after a lock"). A secret let
out to a file is in the Outbox a lock keeps, by design: there the flow finds it in that file and in
nothing else the lock kept, lets the fixtures go with what they were handed, and scans what is left
(`only_in_the_outbox`).

**Every reveal.** Each reason a secret leaves the store (`faraday_keys::Reveal`, and the `Part` of
the three that carry one) has an arm in `tests/leaks/reveals.rs`, which matches with no wildcard
and names the flows that reach it (rule TS19). `tools/lint-leak-reveals.py` fails on a
variant with no arm, an arm with no flow, and a flow name that is no running test; a reveal the app
asks that has no flow yet is named in its `GAPS` with why, and the lint fails once it gets one, so
the entry is removed. The lint holds the names, not the reach: a flow renamed fails it, a flow that
stops calling its reveal does not. It also reads every file of faraday-keys with a function that
takes a `Reveal` (`operations.rs` and `session.rs` named: the lint fails if either holds none) and
fails on one that names it `_…` or never reads it (`docs/KEYS.md` §4).

It also reads the source of every application, kit, runtime, adapter and root crate, outside its
tests, one function at a time, and fails on a reveal's text (what a faraday-keys function that takes
a `Reveal` returns when it is given one, a `Revealed` or a `Held`, and a name made from it) turned
into a `Text` (`Text::of`, `Text::fill`, `text!`, `format!`, `Shown::made`, `Shown::plain`,
`.to_string()`), and on that text or a `SecretText` reaching `Memo::get`. Copying it into a
`SecretText` and drawing it with `Shown::secret` are allowed. The lint follows names inside a
function: a text carried through a field, a message or a closure's capture is not followed, nor a
value whose call was mapped or counted on the way, so a flow of this file's list still finds what
it does not. `--self-test` plants each case in a tree of its own and fails when a plant is let
through or the clean copy is refused.

**Every feature that holds a secret** has a flow: the leak crate's match over the device
composite's features (`tests/leaks/areas.rs`) has no wildcard arm, so a new feature does not compile there until it has a
flow or a line saying it holds no secret (rule TS18). This carries `main`'s match over its areas.

The update tests of A12 (nothing held after `at_lock`) stay beside the flows: they hold the state's
marks, and a flow holds that no copy outside the marked fields stays live. A13 (a screen left hides
what it holds and keeps it until a lock) is held once by the device-product journeys that leave a
page and come back and by the flows here (`add_a_key_typed_and_left_is_gone_after_a_lock`,
`convert_paper_words`), not by a test in each feature.

## 5. The screens check

The tour root (`roots/faraday-snapshot/src/screens.rs`) reads every frame of every tour. At the
frame after **a lock**, **a hide** and **leaving a page or a sheet**, it reads:

- the text the frame drew, against every text form of the planted test secrets;
- every image the runtime keeps across frames (a sheet's frost, a fade's frame): a kept image holds
  pixels, not text, so a kept image whose frame showed a secret and that is still kept after the
  event is a hit, but the source of a fade still running (F350 point 13), which is emptied when the fade ends or is cut short by a lock or a hide.

The events are the runtime's marks (a lock, a hide, `Mark::Hides` for a hiding press) and a change
of the frame's page or sheets between two frames (rule TS17). A hiding press is one whose variant of
the page's press type carries `#[hides]`. A hit fails the tour run (rule TS16).

What stays rightly shown is not a hit. A sheet opened over a page does not leave the page: its
frosted copy and the fade into the sheet hold it rightly. Leaving a sheet may leave only what the
page under it shows; leaving the page, from under a sheet too, leaves nothing. A fade may start
from a frame drawn while a secret was typed or shown (F350 point 13, `docs/MOTION.md` §3.5): the kept copy is the fade's source, in a wiping buffer, and it is no hit while the fade runs. A step change
inside a flow on the container drops what the step showed (`docs/FLOW-CONTAINER.md`).

It runs on every frame of those kinds, so a screen added later is covered without its author listing
it.

## 6. The types and what refuses a copy

- **No derived `Clone`, `PartialEq`, `Debug` or `Display`** on a type that holds a secret, through
  any depth of nesting. A copy is written where it is needed, and a comparison goes through a
  function of the type that does not branch on the bytes. Held by `costs-lint`'s secret-types check
  (`tools/costs-lint/src/secret_types.rs`), which reads the secret type names from
  `tools/secret-names.txt` and takes a type that derives `Wipe` (`docs/KEYS.md` §4) as secret; a type that keeps a derive is named in its `KEPT` with why. No model and
  no secret type is `Clone` (rule L1, the compiler).
- **`clippy::disallowed_methods`** in the domain crates that make key material refuses `clone`,
  `to_string`, `to_owned` and `to_vec` on a secret, each crate's own `clippy.toml` listing them
  (`core/faraday-keys/clippy.toml` and its copies), turned on in the files that hold a secret. A
  legitimate use carries `#[expect(clippy::disallowed_methods, reason = "...")]` on the statement
  that needs it. Other copies into a plain `Vec` (`Vec::from`, `collect`, `extend_from_slice`) are
  held by review.
- **`lint-secrets`** (`tools/lint-secrets.sh`) finds a secret file by the types it names and refuses
  heap text in it (rule 3), on every domain, application, kit and runtime crate and the adapters
  that hold secret state. The wiping text `Text` of `faraday_text` is no secret type: it carries
  every shown string, so a file that names only it is not selected; a file that holds a secret and
  names no secret type is listed in the script's NAMELESS, with why (the list only adds files to the
  check). A line is not a hit when it is a comment, when it lies in the test module that closes the
  file (`#[cfg(test)]` then `mod name {`, its closing brace the file's last non-blank line; a `mod
  name;` line or a module in the middle switches nothing off), when its only heap text is
  `Zeroizing<String>` or a capitalised variant's name such as `Item::String(` (not serde_json's
  `Value::String(`), or when it says `// public text: <what>`, the one marker, and what the text or
  the call makes is (a count, a name, a fingerprint, an address, a file path, bytes: never typed or
  derived from a secret); a marker with no reason is a hit.
- **No layer above the domain defines a type that holds a secret**: a feature holds one only in a
  `faraday-keys` type or a wiping type, and a message moves a secret type or carries a handle, never
  a copy (`docs/spec/01-layers.md` §8; `lint-secrets`; the compiler).
- **One passphrase field.** A typed passphrase is held and filtered only by the passphrase field
  part (`app/parts/faraday-pass-field`; `lint-layers`' module rule; `docs/KEYS.md` §2).

## 7. Allowed entries

None. `main` let a known freed copy through by a named entry in `tools/leak-entries.toml`; with no
freed scan (§1) there is nothing to let through, and the file is not carried (F336 point 1). A live
block after a lock, a secret on screen after a lock, a hide or leaving, and a secret type that does
not wipe always fail.

## 8. What stays review-only, and what is not done

- **Freed memory in general**: outside the security model (F281 point 1), and not scanned (§1).
- **Stack temporaries.** A secret that passed through a local or a register leaves bytes on the
  stack that no allocator sees. It is outside the Security scope, as timing is, and no review looks
  for it.
- **Timing, and loads indexed by a secret**: outside what Faraday defends against
  (`docs/SECURITY-MODEL.md`, "What this does not defend against"). No test here claims to find one.
- **Memory seen from outside the process** (cold boot, the kernel, the management engines) is out
  of scope.
- **Faraday Demo and the Starter** run on an online computer and hold test data: no leak work is
  done for them alone (F181 point 3). The flows run in the crates they share with the device.
- **Nothing is shipped.** The allocator is a dev-dependency; no shipped program installs it or any
  other global allocator (F181). Wiping every free in a shipped program is decided against
  (F281 point 5).

## 9. The owner's choices

- **Live memory, the types' own wipe and the screen** are what the tests look at; freed memory in
  general is not (owner, 2026-11-27, F336).
- **No entry lets a hit through** (F336 point 1).
- **Short secrets.** The test secrets are long and unusual, so a form matches only where the secret
  is; a PIN is looked for only in tests of its own (owner, 2026-11-12, F250).

## 10. What holds this

Held by `just` and the tests:

- a feature that holds a secret has a leak flow (rule TS18, the compiler);
- a reason a secret leaves the store (`Reveal`, `Part`) has an arm naming its leak flow, a running
  test (`tools/lint-leak-reveals.py`, with the compiler's match in `tests/leaks/reveals.rs`);
- a function of faraday-keys that takes a reason reads it (`tools/lint-leak-reveals.py`);
- a reveal's text is no `Text` and no input of `Memo::get`, by name inside a function
  (`tools/lint-leak-reveals.py`, with its `--self-test`);
- a secret type follows §6, through the compiler, clippy, `costs-lint` and `lint-secrets`;
- a manifest never lists `faraday-leak-scan` outside a `dev-dependencies` table (`lint-secrets`,
  rule 6; how the dev builds compile it, in the root manifest's dev profile, is no dependency);
- the screens check runs over every tour (rule TS16).

Read by whoever changes or reviews the area, from the checklist in `docs/KEYS.md`:

- a change to the forms of §3 names its reason;
- a change to how a secret is handled in a local, indexed by or compared is read for what the tests
  cannot see (§8).
