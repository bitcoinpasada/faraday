# Costly work off the drawing thread

**Kind:** Spec
**Open:** pictures and PDFs of secret words as a job (§6); `main`'s vault cost measurement, its one Argon2id pass whose time the unlock screens show, has no job on next; the timings of `main`'s list (§2.1) are not taken again on next's jobs.

Input and drawing run on the root's thread. Work that takes longer than a tenth of a second on a
Raspberry Pi 3B+ is a job: it runs on a thread of the runtime's worker pool, and its answer comes
back as a message. Shorter work runs in the event's handling (owner, 2026-10-31, 2026-11-02; F184,
amended by F273). The runtime owns the pool (`docs/spec/05-runtime.md` §5), so every root, the tour
root and the tests get one behaviour, and no feature, adapter or root starts a thread of its own
for a press.

## 1. What runs where

| Work | Where |
|---|---|
| Input, drawing, the frame | the root's thread: the runtime handles one event at a time and draws after it (05 §2) |
| A press's work under the line (§2.1) | in the event's handling, with the event's `Compute`; the frame after it shows its result |
| A press's work over the line, and every key stretch of a vault | a job on the pool (§3) |
| Camera frames, the QR decode, a stick's files, the disk process | the adapters' own threads and processes (§7); they reach the app as events and answers |

## 2. Rules

1. **The root's thread draws, takes input and does short work.** A job is the one way work leaves
   it; a feature asks for one with `Fx::Job` and names nothing of the pool.
2. **Drawing reads.** The busy line (§4) reads what the runtime keeps of each running job
   (`View::running`: its kind, when it began, a count where it has one); it works nothing out
   (`docs/SPEED.md` §1, `docs/COMPUTE.md` §4).
3. **A job changes nothing until its answer is handled.** A job is given what it needs by move when
   it starts (`Job::new(kind, input, work)`, where `work` is a function), runs with nothing of the
   model, and its answer is a message the runtime handles as the next event (rule A26).
4. **The same answer as before.** A job gives what the work gave when it ran in the event: the same
   vault, the same signed bytes, the same files.
5. **Nothing waits on an answer that will not come.** A feature holds a `Waiting` per kind of answer
   and takes an answer only for its ticket; Back, Cancel and a fact that moves the screen forget the
   ticket, and a stale answer is dropped and wiped as it drops (rule A25). A lock or an end drops
   every answer of the scope (§4).

### 2.1 The line, and the list

**The line** (owner, 2026-11-02; F184). Work is a job when it takes longer than a tenth of a second,
100 ms, on a Raspberry Pi 3B+ at its full clock (1400 MHz); shorter work runs in the event. A
vault's key stretch is a job whatever it measures. Work that grows with what it is given is judged at
a large ordinary case: a 2-of-3 spend of 50 inputs, a multisig of fifteen keys.

**In the event, not drawn first** (owner, 2026-11-16; F273). Work under the line runs in the event
itself, with no frame drawn first and no working line: the frame after the press shows its result.

**How the list is placed** (owner, 2026-11-17; F273). No Pi 3B+ is timed for it, so a release build
on a desktop PC places each press, at a tenth of the line (10 ms): under 10 ms it runs in the event,
over it it is a job, and work whose timings fall either side of 10 ms from run to run is a job. A
measurement that puts work on the other side of 10 ms moves it, except a vault's stretch; the move is
one commit that changes the feature and this list together and says what was measured on what.
`main`'s measurements are in its `docs/WORKERS.md` §2.1 at `d89dde5de`.

The jobs on next, by kind (`JobKind`, "<feature>.<job>", a constant of the crate that starts it):

| Work | Kind | Lane |
|---|---|---|
| A vault's Argon2id: opened, made, sealed at a change or a lock | `vault-unlock.stretch`, `vault-make`, `vault-seal.seal` | heavy (the seal runs to its end at a lock) |
| A vault's entries loaded, a KeePass export written and checked | `vault-contents.load`, `vault-contents.export`, `vault-contents.export-check` | heavy |
| A slow kind of a wallet's files for a vault's Save to a stick (a multisig config, whose making rebuilds the wallet) | `vault-contents.stick-files` | light |
| A seed's words stretched from a vault record into a master key | `session.vault_key` | heavy |
| The keys an open vault's records written on an online computer stand for, where their words alone do not say | `session.made_online` | light |
| The fingerprints of an open vault's key records | `vaults.keys_read` | light, quiet |
| A key worked out from words and a passphrase | `seeds.work`, `files.with_passphrase`, `session.with_passphrase`, `session.pass_check` | light |
| An aezeed's passphrase stretched (scrypt) | `session.aezeed` | light |
| A Krux code sealed or opened, and the timed run that tells the read card how long its count takes | `session.kef_seal`, `session.kef_open`, `session.kef_time` | light; the timed run quiet |
| A PSBT signed, a message signed | `session.sign`, `session.sign_message` | light |
| A value compared with a seed's account (My seed makes my wallet) | `session.compare` | light |
| Explore's Find and Check an address's look, a chunk of indices at a time | `addresses.find`, `addresses.look` | light |
| The vanity search | `session.search` | light |
| A file's hash over a few MiB (Check a timestamp, a held file) | `ots_check.hash`, `session.held_hash` | light |
| A Bitcoin Core wallet read | `core_import.read` | light |
| A backup's file hashed before its stick write, and read back and compared after it | `backup_flow.write`, `backup_flow.read_back` | light |
| The Secure Boot keys made and the enrolment signed | `secure-boot.make` | light |
| A GPG key made on a backup flow's Make card | `backup_flow.make` | light |
| Practice's sample wallets read | `strip.load` | light |

## 3. The pool

The runtime's pool has two lanes, each one thread, each running its jobs one at a time in the order
given (05 §5.1, `runtime/faraday-runtime/src/pool.rs`):

- **The heavy lane** runs the jobs that ask Argon2id for memory: a vault's stretch, its seal, its
  contents loaded or exported. Two Argon2id memories are never asked for at once; on the Pi a vault
  at Strong strength is most of its memory. Only the shared owners' crates call `Job::heavy`.
- **The light lane** runs every other job, so a PSBT read or a signing does not wait behind a seal.
- The runtime holds each lane's queue on its own thread and hands a lane one job when it is free,
  so a job not started is always the runtime's to drop. Order is kept within a lane only: a feature
  that needs two jobs in order starts the second on the first's answer.
- **Inline.** `Workers::Inline` (the tour root, the runtime's tests, the leak flows) runs each job on
  the root's thread after the event that started it, with the root's token, its answer handled as
  the next event, so a tour renders the same every time.
- **A job that panics ends the process**, in every build: a release build aborts, and a lane in a
  debug build catches the unwind and aborts, so a lock never waits for an answer that cannot come.

## 4. The screen while a job runs

A job that is not quiet shows a working line with Material's linear progress indicator: a step
flow's at its own foot, every other job's along the window's foot, under any sheet; indeterminate
where the work has no count, determinate where it reports one (`Compute::progress`), still under
reduce motion (`docs/DESIGN.md` §4, Progress; `app/kernel/faraday-present/src/help.rs`, `busy`).
Every action but Back, Cancel, Lock and what changes how the screen is drawn is drawn disabled and
takes no press. A quiet job (`Job::quiet`) shows nothing: the Krux code's timed run and the key
records' fingerprints.

| While a job runs | What happens |
|---|---|
| The same press again, or another action of the screen | refused: drawn disabled |
| Back, Cancel | the screen goes back; the feature forgets its ticket, so the answer is dropped when it comes; what the job was given by move (a typed passphrase) is gone with it. A job whose kind is stopped (`Fx::Stop`, rule A27) is dropped if it has not started, or sees `Compute::stop_asked()` between its counted pieces and returns at once: a Krux code's seal or open, whose count can be 100,000,000 rounds |
| Lock | the lock stops every job of the scope but a seal: a queued one is dropped and never runs, a running one is asked to stop and its answer is dropped whenever it comes (rule R16, 05 §7.2 step 2). A seal already running runs to its end, so its vault is sealed first. No job's input outlives the scope that made it (rule A28) |
| A lock that ends the scope in process (Faraday Demo, the Starter's Faraday Demo, a failed keep) | the next scope is built only once every running job has returned |

## 5. The token on a lane

Each lane thread mints its own `Compute` once, as it starts (rule R10, `docs/COMPUTE.md` §3). Its
hooks read the current job's signal, a stop flag and two progress counters, from a thread-local the
lane sets before it runs the job (05 §5.2). The token is still not `Clone`, `Copy`, `Send` or
`Sync`, and nothing moves one between threads. A job's work takes `c: &Compute` as any costly
function does, and checks `stop_asked` only where it already counts pieces (a PSBT's inputs, a
stick's zeroing, a seal's records); an Argon2id pass is one piece and runs to its end.

## 6. Key material in a job

F70 stands: key material lives in `faraday-keys` and leaves only through its named reveals
(`docs/KEYS.md` §2). A job's key material never leaves `faraday-keys`' types; the thread it runs on
changes, the crate holding it does not (`core/faraday-keys/src/job.rs`).

- **A stretch's secret input, by move.** A vault passphrase, the passphrase a KeePass export is
  sealed under, an aezeed passphrase: transient input (KEYS §2, "Transient input"), moved into a
  `faraday-keys` job type (`StretchJob`, `SealJob`; `SecretText` inside), so no copy is made. The
  answer comes back inside `faraday-keys`' types and joins the store when the owner handles it.
- **Signing, by shared reference to what the store holds.** The store keeps each master key's
  secret behind an `Arc` that never changes once made; a signing job holds a clone of the `Arc`, not
  a copy of the key, and the PSBT by value. A lock asks the job to stop and waits for it (§4), so the
  last `Arc` drops, and the key is wiped, before the next scope is built.
- **What never moves.** The store itself, the open vault's records, a reveal guard, anything drawing
  reads. A lane sees only what one job was given.
- **How it is wiped.** Every secret a job holds is a `faraday-keys` type or a `Zeroizing`, wiped as
  it drops: at the job's end on the lane, or where a stale or dropped answer is dropped. A copy that
  freed memory still holds is outside the Security scope (F281).

A picture or a PDF of secret words is made from a reveal, a guard that borrows the store and cannot
cross a thread. Each is one picture or one PDF, under the line, so it runs in the event. Should a Pi
move one over the line, its maker runs inside `faraday-keys` as a job that takes the revealed text
into a `Zeroizing` it owns, a copy that lives as long as the job (owner's answer on `main`).

## 7. The adapters

The adapters keep their own threads and processes for I/O: the camera's capture and the QR decoder,
a stick's files through the disk process, the window's event loop. They hand the app events and
answers through the port (`docs/spec/02-port.md`); none runs a press's work. A lane wakes the root
through the port's `Waker` when an answer comes, and at most ten times a second while a job's
progress changes (05 §5.3).

## 8. Tests

- **The runtime's tests** hold the pool: a job's answer handled as the next event, a stale
  generation dropped and wiped (R15), a job that blocks until stopped and a lock that waits for it,
  with its input wiped and no `start` of the next scope before it returns (R16).
- **The features' update tests** hold each job's start and answer, with `Workers::Inline`, and that a
  stale ticket's answer is dropped (A25).
- **The leak flows** (`docs/SECRET-LEAKS.md` §4) run jobs inline on the flow's armed thread, so a
  job's copy of a secret is scanned as any other.
