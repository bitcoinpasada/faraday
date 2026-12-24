# What holds a secret: one rule for clean, the idle lock and Lock

**Kind:** Spec
**Open:** the carry entries spec 05 §7.4 names as not ported (the plan's seal lines the vault summaries feed; the summaries carry each vault's highest seal count seen); the idle lock's guard that holds off the power-off while a flow screen is up; the Secure Boot reminder and the BIOS key row of the Power sheet.

Every feature's state says, field by field, what it holds and what a lock does with it. The
runtime reads that one statement for every answer that depends on a secret being held, and a
lock drops the whole scope and builds it again (`docs/spec/01-layers.md` §8.4, rule L2;
`docs/spec/03-application.md` §2.3; `docs/spec/05-runtime.md` §4.3 and §7). This replaces
`main`'s one trait over the fields of one struct (`docs/spec/08-conventions.md` §3.4).

## 1. The requirement

A new state, or a new field of one, does not compile until whoever adds it has said whether it
holds a secret and what a lock does with it (owner, 2026-11-19: a future tool must not pass
without being cleared at Lock). Every answer below is derived from that statement and from
nothing else:

- **clean**: this process has never held or typed a secret and the camera is off, so a stick may
  be handed out (`docs/SECURITY-MODEL.md`). The runtime reads `holds()` of every top state after
  each event, latches `tainted` once `kept` or `typed` is true, and sends `Order::Clean` when the
  value changes (rule R14, `runtime/faraday-runtime/src/facts.rs`). The latch is the process's, so a
  scope rebuilt in process is never clean.
- **lockable**: a lock would lose something, so the idle warning and the idle lock come and the
  idle power-off waits. The merge of every top state's `holds()` is `Facts::holds`; the power
  feature's idle tick reads it (`app/features/faraday-power/src/idle.rs`).
- **what the Lock sheet asks**: a lock the person asked for shows the sheet first when a state
  names a loss in `Holds::asks_first` (a vault with changes a seal would write, a new wallet's keys
  kept nowhere), or an open vault holds a key or wallet saved nowhere else
  (`app/features/faraday-power/src/update.rs`, `lock_asks`).
- **what a lock wipes**: `AtLock::at_lock` on every top state, after the seal and the carry
  (§4).

## 2. Why the wipe matters though the process ends

On the device a lock ends the process and the kernel zeroes its pages. The wipe still matters:

- Faraday Demo, the Starter's Faraday Demo and a lock whose keep failed build the next scope in the
  same process (`docs/spec/05-runtime.md` §7.6), so what a state did not wipe would still be live
  beside the new one.
- A lock can stop at the seal (a vault that cannot be sealed, 05 §7.2 step 3): the scope runs on,
  every part is told `Notice::LockStopped`, and nothing has been wiped.
- The leak flows run in the test harness, where nothing exits: their scan of live blocks after a
  lock (`docs/SECRET-LEAKS.md` §1) sees exactly what `at_lock` and the drop left.

## 3. The trait

`AtLock` is the kernel's (`app/kernel/faraday-kernel/src/lock.rs`), with `Holds`, `Loss` and
`Losses` (03 §2.3 gives the signatures):

| Method | What it says | Read by |
|---|---|---|
| `holds` | what the state holds now: `kept` (a key store or an open vault holds material), `typed` (a secret on its way: typed, rolled, scanned, shown), `session` (something a lock loses that is not secret), `asks_first` (losses the Lock sheet names), `holds_idle_off` (the idle lock would lose this for good) | the clean marker, the stick hold, the idle lock, the Lock sheet |
| `hide` | take every secret on show off the screen, keeping what was typed | Lock pressed, the idle warning, every step change of a flow |
| `at_lock` | wipe what a lock wipes | the lock's wipe (§4, step 6) |
| `held_files` | the names of files held for something under way (a file in a backup) | the stick visit, through `Facts::held_files` |
| `backups` | what the backups under way say of their seeds and wallets (a copy checked, a wallet left part way) | a key's details, the Lock sheet and Remove every key, through `Facts::backups` |
| `lost_by_move` | what a change of mode the person chose would lose that a plain lock carries | the Lock sheet of that change, which names it (03 §7.4) |

## 4. The derive and its marks

`#[derive(AtLock)]` (`app/kernel/faraday-kernel-derive`) is written on a struct, and every field
carries one mark (rule A11):

```rust
/// What a lock drops: the invoice's text and what it read.
#[derive(AtLock)]
pub struct State {
    #[lock(public)]
    pub(crate) page: Page,
    #[lock(session)]
    pub(crate) lightning: Flow<LightningFlow>,
    #[lock(session)]
    pub(crate) invoice: Flow<InvoiceFlow>,
}
```

- `#[lock(kept)]`, `#[lock(typed)]`, `#[lock(session)]` and `#[lock(shown)]` say what the field is,
  for the reader and the reviewer. The derive treats them alike: `holds` reads the field type's
  own `holds`, and `hide` and `at_lock` reach it. Which flag is set is the field type's answer, not
  the mark's.
- `#[lock(public)]` is the one mark the derive reads: the field is left alone until the scope drops,
  and its type must be `Public`. A secret the person typed, and any key material, is never public;
  a name or an identifier read from a vault or a stick may be.
- A field with no mark, a mark that is none of these, or `public` on a type that is not `Public`
  fails to compile with the field named. `#[derive(AtLock)]` on an enum is a compile error: a
  step flow's step writes its impl by hand and its update test covers `holds`.
- A struct whose rule cannot be one mark per field (a `holds` read off a condition across fields,
  a state rebuilt whole) writes its impl by hand and is named, with why, in `lint-layers`'
  `HAND_WRITTEN_AT_LOCK` (`tools/lint-layers.py`). Any other hand-written impl on a struct is
  refused.

Where one state's answer needs a fact another owns, the state that owns the fact answers it; no
`holds` reads a sibling's state, which the crate boundary forbids anyway.

**What a failing-closed answer means.** Where it is unsure, a state counts what it holds and its
lock wipes it. Counting is held back only where it would keep every session unclean: a file read
from a stick that may hold a secret counts toward the idle lock and is dropped at Lock, but does
not taint the process, since reading it does not, and copying a file between sticks needs the
stick open (`docs/FLOWS.md`, the visit's own exemption).

## 5. The order of a lock

A lock runs the same steps in the same order however it was asked: Lock, the Lock sheet, the idle
lock, a mode change, an empty session's move (rule R19, 05 §7.2):

1. **Hide.** `Notice::Hide` and `AtLock::hide` to every top state; the camera turned off; the next
   frame painted whole with no kept image.
2. **Stop.** Every job of the scope but a seal is dropped or asked to stop, and its answer is
   dropped (`docs/WORKERS.md` §4).
3. **Seal.** The vault owner seals every changed open vault. A failed seal in a lock the person
   asked for stops the lock where it stands: nothing is carried, wiped or kept.
4. **Wait** for the seals and every job of the scope to return.
5. **Carry.** `Feature::carry` puts what the next scope needs into `Carried`, by name (05 §7.3,
   §7.4): `Public` entries only. The Inbox's and Outbox's files are `CarriedFiles`, which the
   runtime hands to the session owner alone (`FilesOwner`, R21); the Outbox holds only files let
   in held or as a public file of a named kind (R21a). A change of mode the person chose then
   drops every file, and every entry but the mode and the input counts; an empty session's move
   drops nothing (05 §7.3).
6. **Wipe.** `AtLock::at_lock` on every top state; in a debug build the runtime asserts every
   `holds()` is now all false (rule A12, `runtime/faraday-runtime/src/lock.rs`).
7. **Drop.** The replies waiting, the memo, the log, the frame's output and the scope's states are
   dropped, and the frame buffer is zeroed and the canvas kept from frame to frame, with its
   glyph cache, dropped (R20).
8. **Keep, then exit.** Where a lock ends the process the carry is kept first; otherwise the next
   scope is built in process.

The model is never `Clone` (rule L1), so the drop at step 7 is the only copy there was.

Two flows resume by themselves after a lock (F351): Make a new wallet and Restore ask first about an existing vault, a stick's vault opens only with nothing loaded, and "Lock and start again" is the way to it, so step 5 carries the flow's kind alone under `create.vault_wait` (`docs/spec/05-runtime.md` §7.4); no key, no draft and no answer is carried, step 6 wipes the rest, and Faraday resumes the flow once the vault is unlocked. The backup flow keeps its plan across locks by its own carry (§7.4).

## 6. What holds the rule

- **The compiler and the derive** hold that every field of every state says what a lock does:
  the marks, the `Public` bound on a public field, the `State: AtLock` bound on `Feature`.
- **`lint-layers`** (rule A11) holds that a struct's impl is derived unless it is named in
  `HAND_WRITTEN_AT_LOCK`, and refuses a hand impl (on a struct or an enum) that holds nothing, which
  the kernel's `plain_at_lock!` or `reset_at_lock!` declares, a crate's own macro that writes an
  impl, and a `Holds { .. }` literal that sets nothing (`Holds::NONE`).
- **The runtime** asserts A12 in debug builds at every lock, so every test that locks checks each
  state's `at_lock` against its `holds`. Its own tests hold the order of the steps (R19), that a
  typed secret then `at_lock` stays not clean (R14), and that the buffer is cleared (R20).
- **The update tests** of each feature that holds a secret hold that nothing is held after
  `at_lock` (A12) and that a screen left takes its secrets off the screen and keeps them until a
  lock (A13).
- **The leak flows** (`docs/SECRET-LEAKS.md` §4) hold that no copy outside the marked fields stays
  live after a lock: a model a memo kept, a part's buffer.
