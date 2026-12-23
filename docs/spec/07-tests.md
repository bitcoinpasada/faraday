# The test architecture and the test-header lint

**Kind:** Spec
**Open:** the tests written before the testing standard (F360) are not yet judged by it (§1.5); most parsers have no hostile-input sweep (`tools/fuzz-sweeps.missing`); many crates' tests are not yet one binary (`tools/test-binaries.unmoved`), and three files still skip by hand (`tools/test-skips.unmoved`); §8.1's conformance tests, driver and builders; the product tests of §8's table, the tours not yet written (§5.1), the leak flows of the reveals `lint-leak-reveals` lists as having none (§6.2, TS19), and those of the features that hold a secret and have none (§6.2, TS18). The test support, the kinds, the lints, and the sweep and skip helpers are built.

This section makes `docs/plan/ARCHITECTURE-PLAN.md` §3 exact. It names the kinds of test `next`
has, the layer that owns each kind of rule, and where each kind of test lives and what it may
drive. It gives the header every test opens with (Invariant, Regression, Owner) and
`lint-test-headers`, the lint that holds it. It turns `main`'s rule on what a test never states
into checkable rules, and says where the cross-checks, the fuzz targets, the leak tests, the
tours' own checks and the cost checks sit. It says when a test stays and when it goes, the testing
standard of F360 (§1.1 to §1.6). It answers the questions sections 02, 03 and 08 left
for it. It is written for whoever writes a test, the test-support crates, the leak crate, the tour
root's checks or the lint, and for the writers of sections 05 (the runtime), 06 (the roots) and
09 (the manifest). Rules are numbered TS1 onward. Sources: the plan's §3; `main`'s `CLAUDE.md`
("Everywhere", "Security scope"), `docs/SECRET-LEAKS.md`, `docs/M3-CHECKS.md` §2 and §3,
`docs/SPEED.md` §7, `docs/CROSSCHECK.md` §10, decisions F250 and F281, at `d89dde5de`, and F336; the
inventory's `features/test-kit.md`, `tour-runner.md`, `tours.md`, `tooling.md`, `secrets.md`,
`lock.md`, `check-page.md`, `tools.md`, `drawing-compute.md` and `fixtures.md`.

## 1. The principle

- **Rule TS1. One invariant, one test.** A test holds one invariant: one thing that must stay
  true. It may assert several facts (the state and the effects of one message) when they are
  the same invariant seen twice. Two invariants are two tests. Held by the header (§3), which
  names one invariant, and by review.
- **Rule TS2. The layer that owns a rule tests it, and no other layer does.** A rule held by a
  feature's `update` is tested by an update test of that feature, never again through a journey
  or a tour. Held by `lint-test-headers` (§4): a test's Owner is the layer of the crate it is in.
- **Rule TS3. A test stays only if it passes the keep rule** (§1.1), and a new one is written only
  if it does: a plausible change breaks its invariant and no other test or the compiler already
  holds it. Held by the header's Regression line (§3), by the duplicate check of §4 and by
  review.
- **Rule TS4. Old tests are not a source.** `main`'s tests of `faraday-core` (and of the other
  ported crates, `faraday-starter` and `faraday-host`) are not ported and their assertions are
  not read for guidance (the plan's §1). Their fixtures and test data carry
  (`docs/migration/inventory/fixtures.md`). Invariants come from the documented rules (the
  security model, keys and lock, the standards, the decisions, every refusal the code makes), from
  the specification of each feature as it is ported, and from `main`'s bug fixes and the outside
  audits' findings. Held by review.
- **Rule TS5. A test is never deleted, weakened, ignored or skipped to make a check pass**
  (section 08, §3.6); the quarantine of §9.1 is the one exception. A test is removed when the rule
  it holds is gone, and the commit says so, or in a judgement commit (§1.5). Held by review.

**Decision: a test states its invariant in words, in a header the lint reads.** Reason: the plan
asks that every test say what it holds and why it could break, and a header read by a lint is
the one form a duplicate can be found in. Turned down: invariants listed in a document beside the
tests, which drifts from the tests it names.

### 1.1 The keep rule

A test stays only if all three of these can be written for it:

1. **Invariant:** what it guards, in one line.
2. **Breaking change:** a plausible change to the code that breaks that invariant. Plausible means
   a change someone could make while fixing, refactoring or extending this code: reordering steps,
   an off-by-one, a dropped case, a changed default, a replaced algorithm. Deleting the function or
   arbitrary sabotage does not count.
3. **Only this test:** no other test, and no shared-rule test (§8.1), would fail on that change.
   Find the other tests (grep for the function) and check.

The first two are the header's Invariant and Regression lines. The third is checked when a test is
written or judged and is not written in the header; a judgement commit says it in the test's verdict
line.

**The burden is on keeping a test, not on cutting it:** where one of the three cannot be written, or
whoever judges is unsure, the test goes. The exception is a regression test for **what Faraday
saves** (a vault, a backup, a stick or file it writes, anything a person keeps) or for **safety** (a
check that keeps keys or money safe, a secret wiped, a refusal): while unsure, it stays until
someone has checked the three lines.

The keep rule is necessary, not sufficient: a check in a cut category (§1.3) goes even when all
three can be written. Readable code has plausible breaking changes too, and a reviewer catches them
by reading.

Coverage points at gaps and is not a target to reach with tests written for their own sake. Every
branch is reached by a test of an invariant or is simple enough to check by reading; a branch no
test reaches is a missing invariant (often an error or edge path of a parser: write the test), code
simple enough to read (leave it), or dead (delete it).

### 1.2 How a test is judged

Judge from the test's body and the code it drives, never from its name or file alone.

1. **Split it into checks.** A check is an assertion, or a group of assertions about one thing.
2. **Judge each check:** does a cut category apply, and does it pass the keep rule?
3. **Give the test one verdict:**
   - every check is cut: `CUT`, with the categories;
   - some are cut and one stays at least: `TRIM`; delete the cut checks and rename the test if its
     name no longer fits;
   - none is cut and a rewrite category applies: `FIX`; rewrite it so that none applies, then judge
     it again;
   - otherwise `KEEP`, with the invariant and the breaking change.

Where no category fits and the keep rule still fails, the verdict is `CUT K:` and the line of the
three that could not be written.

A test behind a feature flag or a target is judged like any other. A test, or an assertion, that no
recipe or job runs checks nothing: that covers `#[ignore]` and an assertion behind `cfg!` for a
platform nothing runs. If it passes the keep rule, it is changed so that something runs it;
otherwise it is C8. A quarantined test (§9.1) is judged when the quarantine ends.

**Cite only a test that stays.** A test cited for C6, or for the third line of the keep rule, is
itself kept or trimmed with the covering check still in it. Two tests that cover each other cannot
both go: keep the one with more reach.

A verdict is one line per test. Each category is written with its short name after its code, for a
reader who has not learned the codes:

```
path:line  name  CUT C2 wiring
app/features/faraday-codex-shares/src/tests.rs:275  dice_digits_wait_and_a_change_mid_character_clears  TRIM C3 default -> keep the rolls, drop the default dice's face count
core/faraday-codec/tests/kef.rs:41  a_very_long_base43_text_is_at_once_not_a_code  FIX W2 timing -> assert the refusal at the length's bound, not the seconds it took
core/faraday-bip/tests/all/vectors.rs:112  trezor_english_seed_through_public_api  KEEP guards: a mnemonic's seed is BIP-39's; breaks if: the salt, the rounds or the normalisation change
```

### 1.3 Cut categories

- **Rule TS28.** A new test falls in no cut category, and a check in one is cut when its crate is
  judged. Held by review.

The letters and numbers C1 to C8 are these categories' own.

- **C1 Readable.** Can a reviewer confirm the code under test is right by reading it, because it is
  a few lines with at most one branch and no state carried between calls? "The code under test" is
  what the check exercises: a limit inside a long function is judged by the comparison and its
  effect. Also C1: a bug fix whose fixed code is that small; a limit held by one comparison or one
  `take(n)`. Not C1: a loop that carries state, branches that interact, arithmetic whose result is
  not obvious (geometry, rounding, sharing out room), a limit shared across several parts.
- **C2 Wiring.** Does the check only show that an input reaches a function: a key calls a model
  function, a press sends its message, a field is passed through? Also C2: a shared mechanism
  called from several places is tested once, where it is defined, and each caller's call is wiring.
  Not C2: routing that decides which receiver gets the input (focus, keys, priority); it has rules,
  and a rule can break.
- **C3 Default, constant or table entry.** Does the check assert a default, a constant, a getter or
  setter, or an entry of a table or `match`, with no logic between the value and the assert? It
  stays C3 when a bug fix added the entry and when the value comes from outside Faraday: a wrong
  entry is caught by checking the table against its source, not by a spot check. Not C3: a default
  computed from other inputs; a property of the whole table other code relies on (sorted, an entry
  for every variant, no duplicates). Spot checks of a file format's table stay until a check
  against its specification exists. A default limit is C3 unless the code computes it.
- **C4 Compiler-checked.** Would the code fail to compile if the property were false? Not C4: a
  property the types do not express.
- **C5 Library behaviour.** Is what decides pass or fail implemented in a dependency (std,
  `zeroize`, `serde`, any crate outside this repository), with Faraday's code only calling it? If
  the code around the call is itself C1, the check is C5. Not C5: Faraday's own adapter logic
  around a library that is not C1 (a custom `Deserialize`, a migration, error mapping with
  branches). A crate of this repository is not a library: its behaviour is tested in it, and a test
  of it elsewhere is C6 or belongs there.
- **C6 Duplicate.** Does another test, or a shared-rule test, go through the same code and fail on
  the same breaking change? Find it and confirm it first; a sweep or property test must catch it
  with the cases a push runs. Of two that overlap, keep the one that reaches more, and at equal
  reach the one at the level a person meets the behaviour. Not C6: a test that reaches a branch the
  other does not; trim what overlaps.
- **C7 Combination.** Is the check one of several that differ only in input values and go through
  the same branches? Keep one for each distinct branch. Not C7: values that land in different
  branches or edge cases (zero, negative, overflow, empty, a clamp's bound).
- **C8 No real check.** Does it run code and assert nothing a regression would change (it builds a
  screen and only checks that nothing panicked)? Not C8: "never panics on hostile input" of a
  parser, where not panicking is the invariant (§7.4).

### 1.4 Rewrite categories

- **Rule TS29.** A new test falls in no rewrite category, and a test in one is rewritten when its
  crate is judged (verdict `FIX`). Held by review; W4 by the sweep's budget.

The letter W is for rewrite; F followed by a number is a decision's.

- **W1 Exact value.** Does the check assert exact pixels, colours, strings, floats or bytes where
  the value is Faraday's own design choice? Assert the relation that matters (inside, changed, the
  same as before). Not W1: a value fixed outside Faraday's code, which is a specification: bytes a
  format requires, a published vector, the answer of an implementation Faraday did not write, a
  platform's convention, a golden file of a writer whose output other programs read. TS13 and TS14
  are Faraday's stricter cases: no geometry and no wording, whoever fixed them.
- **W2 Timing.** Does the result depend on wall-clock time, a `sleep` or the machine's speed? Drive
  the clock and the frames by hand and assert what happened, not how long it took; give a random
  run a fixed seed. Where a time bound stands for "A finished before B", assert the order. For how
  a cost grows, count steps and compare the counts at n and 8n. A test whose point is speed is not
  part of the check: on a loaded machine it fails with no regression.
- **W3 Platform-fragile.** Could it pass on one platform and fail on another though the code under
  test has nothing platform-specific (Linux at 64 and 32 bits, Windows)? Path literals, line
  endings of checked-in text, floats compared exactly, a fixture sized for one screen. Build paths
  with `Path::join`, compare floats by relation, set the screen in the test.
- **W4 Unbudgeted stress.** Does it loop over many generated cases or build an input of millions of
  items outside a shared budget? Use the sweep's (§7.4), or test a limit with a small limit instead
  of a huge input.
- **W5 Slow.** Does a unit test take over 0.1 s, or an integration test over 1 s, in the debug
  build, without a comment saying why? Take the time from the run (nextest prints it). Make it
  smaller, or put it under the budget; where the time is shared setup, fix the setup.
- **W6 Not a code test.** Does it check the repository (manifest text, a file listing) rather than
  run code? Move it into a lint of `tools/`.

### 1.5 Judging existing tests

- **Rule TS30.** Existing tests are judged and cut only when a task asks for it, in a judgement
  commit: **one crate to a commit**, with no change but the cuts, trims and fixes, the crate's tests
  moved into its one binary (§2.6) and its parsers' sweeps added (§7.4). Its message lists every
  test judged with its verdict and the categories' names, one line each, in §1.2's form, so that a reader can object to a
  line instead of the whole cut. Held by review.

Judge a file from the code, not from its tests: list what in the code could plausibly break
unnoticed, then map each test to one of those or to a category.

The verdict lines are part of the commit's body, after why. No lint or hook reads a body but for
its `Impact-skip:` trailers, which are read from the last paragraph, so a commit that has one puts
it after the verdicts; a verdict line starts with a path and is read as no trailer.

### 1.6 Examples of tests that stay

- `each_kind_of_damage_reaches_the_parser` (`faraday-test-support`). Guards: every kind of damage
  a sweep claims is tried. Breaks if: the case numbers of one kind run into the next, so a kind is
  never tried. No other test reads what the parser is handed; every sweep would pass without it.
- `a_panic_fails_the_sweep_at_its_case` (same crate). Guards: a parser's panic fails the sweep and
  names its input. Breaks if: the panic is caught and dropped on the way to the test. No other
  test makes a parser panic.
- `trezor_english_seed_through_public_api` (`faraday-bip`). Guards: the seed of each of BIP-39's
  published mnemonics. Breaks if: the salt, the number of rounds or the normalisation changes. A
  test of Faraday against itself would agree with the changed code.

## 2. The kinds of test, by owner

### 2.1 The table

Each kind belongs to one layer of section 01, and the Owner of its header is that layer's name.

| Owner | Kind | Where it lives | What it drives | What it never uses |
|---|---|---|---|---|
| `domain` | vector test | the domain crate's `tests/` or unit tests | the crate's functions, on published vectors, frozen outputs of an outside implementation, and the refusals of its parsers | any other layer |
| `kit` | kit test | the kit crate's unit tests | one component's `Ui<A>` call and the hit targets and actions it records (§2.3) | an app type; a size, colour or position compared with a design value |
| `app` | update test | the module it tests: `update`'s tests in a feature, part, composite, owner or product crate (`role = "product"`, section 01 §1); the runner's in the kernel | `route`, `start`, `notice` and `refuses`, with a test `Ctx` (§2.2); `present` for a rule it holds (§2.2) | drawing, the runtime, an adapter, a shell |
| `app` | product test | the product crate's tests (`role = "product"`) | `Runtime<R>` over the product's root and the fixture adapters: it presses only hits the last frame drew, chosen by `Pressed::kind()`, and reads the page, sheets and effects that come back | a message sent where a person would press; `StepFlow::forward`; a geometry assertion |
| `runtime` | runtime test | the runtime crate's tests | `Runtime<R>` over a test root of test features, events in, effects and frames out | an adapter; a product's features |
| `adapter` | adapter test | the adapter crate's tests | `Adapters::carry` and `poll` over a stand-in for its I/O (§2.4) | the application, the runtime |
| `root` | journey; the tours' run | the root crate's tests | the root's model over scripted adapters through the port (§2.5, §5) | a feature's internals; a geometry assertion |

The port holds types and no behaviour (section 02, P6), so nothing is owned by it: what its
types promise is held by the compiler. A tool holds no product rule; a tool crate that holds
tests (the leak crate, §6) declares the one layer it checks (§4, TS13).

**Decision: adapter tests are a kind of their own, owned by the adapter layer.** This answers
section 02's question. The rules 02 gives the adapters (a write whole or not at all, P11; the
order of a family, P19; the timeouts, P23; the frame copies wiped, P13; the capture buffers,
P28) are held in the adapters' code, and only a test that drives an adapter can reach them.
Reason: an update test cannot see an adapter, and a journey that waits for a 120 s timeout or
fails a write half-way is not a smoke test. Turned down: folding them into journeys, which would
make the journeys the many slow tests the plan keeps them from being.

**Decision: what sections 02 and 03 call "an update test of the runtime" is a runtime test.**
P9 (a stale or wrong answer), A15 (an event settles before the next), A23 (a stale change's
answer dropped) and A28 (no job input outlives its model) are runtime tests. No earlier section needs a change for this.

### 2.2 Update tests

An update test gives a state and a message and reads the state and the effects that come back.

- **Rule TS6.** An update test sends its message through `route`, never through `update`
  directly, so the gate (A9, A10) is part of what it tests. It builds its `Ctx` from the
  application's test support (below), answers an ask or a change by calling the reply the
  effect carries, and runs a job's work inline with the test `Compute`. Held by review and by
  A9's module rule (only the feature's own crate names its `update`).
- **Rule TS7.** An update test asserts on state through what the feature exposes (`holds`,
  `refuses`, `present`'s model, the effects), not on private fields it reaches by a test-only
  accessor. Reason: the test then fails only when behaviour a person or a parent would notice
  changes. Held by A7 (fields are private) and review.
- **Rule TS8.** A test of `present` asserts only a rule `present` holds: a refused control is
  marked refused in the model (A10), a hidden secret is not in the model after `Notice::Hide`,
  a value worked out in `update` is the one shown. It never compares a model's text with a
  string of the wording crate, nor a model's layout with the design. Held by review.

The application's test support is a crate of `layer = "tool"` (section 01, §7.3), a
dev-dependency of the application crates only. It holds:

```rust
/// A View for a test: an empty or loaded session, vaults and settings,
/// and Facts for a named product (device, Demo, Starter).
pub struct TestView { /* owned session::Read, vaults::Read, Settings, Facts, Mode, Clock */ }
impl TestView {
    pub fn device() -> Self;
    pub fn demo() -> Self;                         // Practice, Testnet, online
    pub fn with_key(self, words: TestSeed) -> Self; // through the session owner's AddKey
    pub fn with_wallet(self, kit: TestWallet) -> Self;
    pub fn ctx(&self) -> Ctx<'_>;                  // with the test Compute
}
/// Minted with Compute::unchecked under expect (R2); counts costly work by kind.
pub fn test_compute() -> &'static Compute;
/// A job's work run inline with a token whose stop was asked, as the runtime does at a lock.
pub fn work_stopped<M: Message>(job: Job<M>) -> (JobKind, M);
/// What an update returned, by kind, in order, no kind left out; `order`
/// gives each effect's kind in the order returned, across the kinds.
pub struct Seen<M, O> { /* orders, asks, changes, jobs, thens, outs, notes, refused (`Fx::Refused`), dones, stops, views, order: Vec<Kind> */ }
pub fn seen<M: Message, O: Message>(fx: Effects<M, O>) -> Seen<M, O>;
/// Answers an ask or a change as an adapter or an owner would.
pub fn answer<M: Message>(ask: AskFor<M>, a: port::Answer) -> M;
pub fn done<M: Message>(change: ChangeFor<M>, d: shared::Done) -> M;
```

The test support is outside the application directories, so it may call `into_parts` (A16),
which the application's `clippy.toml` refuses in the features. Its fixtures are the kept test
data (`fixtures.md`): the ten test wallets, the test seeds, the test sticks' files, the release
sums. `lint-keys-tests`, re-pointed (section 08, §8.1), holds that no test-support crate or test
feature is in the normal graph of anything a root ships.

### 2.3 Kit tests

A kit test is allowed only for a rule a person would notice and a tour cannot show: a press
inside a component's drawn target returns its action; a control with no press records no target; a
component's keyboard focus moves in drawing order; the passphrase field's drawing shows no
character of its text with the eye off. It reads the hit targets and actions `Ui<A>` records,
never a rectangle's size or place against a value.

**Decision: the kit is tested by the tours, and by kit tests only for input.** Reason: how a
component looks is reviewed on its rendered tour (the plan's §3); how it answers a press is
behaviour no picture shows. Turned down: snapshot comparisons of components, which assert
geometry and fail on every intended change of the look.

### 2.4 Adapter tests

An adapter test builds one adapter over a stand-in for what it talks to, carries effects into
it and reads its events.

- **Rule TS9.** Every adapter rule of section 02 has its adapter test, against a stand-in that
  fails as the real thing can:
  - P11: a `Place` (`faraday-files`' trait) that fails after a given number of bytes, and one
    whose removal fails; the test sees no file under the asked name, the temporary file zeroed
    and removed, or `Failure::LeftBehind` naming it.
  - P19: asks of one family carried in order and answered in order.
  - P20, P23: a disk process stand-in that never answers; every waiting ask is answered `Silent`
    at its timeout, and a late answer is dropped by its sequence number. The test runs on the
    adapter's clock, which the stand-in advances; it never sleeps.
  - P13: the stick adapter's converted and last-shown bands, painted with a planted pattern, are
    blank after `Order::Exit`. It runs under the leak allocator (§6), in a test binary of its own.
  - P28: the capture adapter's buffers are zeroed before a stream's end gives them back. The
    capture adapters take their buffers from a source behind a trait, so that a test supplies the
    memory and reads it after the stream ends; the V4L2 source maps the kernel's buffers.
  - P29: every `camera::On` is preceded by `CameraFact::Listed` and answered, also when no camera
    starts.
  Held by these tests.
- An adapter copied from `main` (the disk process and the grant helper, S2; the capture crates)
  keeps its own tests under §4.1.

**Decision: adapter tests run on the adapter's own clock.** Reason: a timeout test that sleeps
makes the suite as slow as its longest timeout. Turned down: shortening the timeouts in tests,
which tests a different number from the one shipped.

### 2.5 Journeys

A journey runs one root's model, its runtime and its features as the product composes them, over
scripted adapters (fixture sticks, fixed randomness, a scripted clock and input), through the
port's `Adapters`. It is a smoke test: it asserts that the run reaches its end and that the one
effect that ends it is carried (a signed PSBT written to the fixture stick, the carry kept at a
lock).

- **Rule TS10.** A journey asserts no rule a lower layer owns. Each product has a few: the device
  app (start, a test key typed, a PSBT signed from the fixture stick, a lock that keeps its
  carry and restarts); Faraday Demo (start in Practice on Testnet with the samples, a lock that
  rebuilds the model in process); the Starter (Faraday Demo opened as the lock scope of its
  model, and a lock that rebuilds only the scope, leaving the Starter's own composite and its
  settings owner as they were). The rules that are a root's own are held here: `Start`
  first and once (P17), a stick written only when asked (P27). Held by the header (Owner
  `root`) and review.

Section 06 is asked that each root build its model over any `Adapters` value, so that a journey
gives scripted adapters to the same construction the product runs.

### 2.6 Where a new test goes, and what comes with a change

- **Rule TS31. A crate's integration tests are one binary,** `tests/it/main.rs`, with the test
  files as its modules (`tests/it/<area>.rs`). Every other file directly in `tests/`, every other
  `tests/<dir>/main.rs` and every `[[test]]` target links the crate and its whole dependency tree
  again. A test that needs a feature goes behind `#[cfg(feature = …)]` inside that binary. Unit
  tests in `src/` stay where they are. The exception is a binary that installs its own global
  allocator (a leak or memory test, §6.2), of which a binary has one. Held by `lint-test-headers`
  (check 9), whose list of the crates not yet moved (`tools/test-binaries.unmoved`) only falls.
- **Rule TS32. What a change comes with.** A shared mechanism is tested once, where it is defined.
  Behaviour is tested through the part a person meets, not through the helper it calls. A test
  states one invariant and its name is a sentence about it. A bug fix comes with a test that fails
  without it, unless the fixed code is C1. A crash fix adds the input that crashed to its parser's
  sweep seeds, however small the fix; a parser with no sweep gets a test that panicked before it. A
  storage or format change gets a test that each value the old version wrote survives. A failing
  generated case becomes a named test, not a committed regression file. Held by review.

### 2.7 Fixtures

- **Rule TS33. A fixture is committed and is in the real format;** a mock only where no real
  sample exists. A crash's regression uses a file cut down to the bytes that trigger it. Where it
  came from is recorded as `docs/STANDARDS.md` says for a vector. A binary fixture is at most 100
  KiB, unless a line of this section names why. A reference implementation kept as a Python
  package (a `.whl` file under `tools/reference/`) is a program the cross-check runs, not a
  fixture. Held by `lint-test-headers` (check 11) with
  `tools/fixtures.large`, the larger ones there are, which only falls, and by review.

## 3. The header

### 3.1 Its form

Every test function opens with a doc comment whose first three lines are the header, in this
order:

```rust
/// Invariant: A vault whose passphrase was just set ends locked and is unlocked once with it.
/// Regression: Create hands the open vault to Inside a vault, skipping the unlock.
/// Owner: app
#[test]
fn a_new_vault_ends_locked() {
    // ...
}
```

- **Invariant:** one sentence, in the present tense, saying what must stay true, in words a
  person using Faraday or reading its rules would use. It names the rule, not the code: "A key
  held for its backup is refused for signing", not "`sign` returns `Err`".
- **Regression:** one sentence naming the plausible change that would break it. Where the
  invariant comes from a fix in `main`'s history, it may end with the fix's commit on `main`
  in brackets (`(main 0d9ef7dd7).`), or with the commits of the several fixes it guards
  (`(main 0d9ef7dd7, 1a2b3c4d5).`); it names no tracker item.
- **Owner:** one of `domain`, `kit`, `app`, `runtime`, `adapter`, `root`.
- Further lines of the doc comment are free.

The header applies to every `#[test]` function, to each case of a property test, and to a
test-support function that a test macro expands into tests (it carries the header of the tests
it makes, with the case named in the Invariant). A table-driven test over one vector file holds
one invariant ("Words, seed and master key agree with BIP-39's published vectors").

**Decision: the header is a doc comment, not an attribute.** Reason: it reads as prose where the
test is, needs no proc-macro crate in every test's dependencies, and `rustdoc` keeps it. Turned
down: a `#[invariant("...")]` attribute, which adds a macro to each test crate for a check a
script can do.

The Invariant and the Regression are the first two lines of the keep rule (§1.1). The third, that
no other test would fail on the change, is checked and not written here, so that no test carries a
line that goes stale when another test is added.

### 3.2 What a test never states

`main`'s rule ("A test never states a design rule, a token's value, a library's or the
language's own behaviour, or a comparison of a screen's geometry against the design document")
carries as four rules:

- **Rule TS11.** No test states a token's value or a design rule. A test does not name the
  kit's tokens crate. Held by `lint-test-headers` (§4, check 7). A design rule is held by the
  tokens, the kit's types and the reviewed tours.
- **Rule TS12.** No test states a library's or the language's own behaviour (that `zeroize`
  zeroes, that a `Vec` grows, that `serde` reads a field). A test of Faraday's use of a library
  states what Faraday does with it. Held by review: the Regression line must name a change to
  Faraday's code.
- **Rule TS13.** No test compares a screen's geometry with the design document: no assertion on a
  rectangle, a size, a colour or a position of a frame or a model. The tours are reviewed; the
  two counted checks over them (§5.2) are lints, not tests. Held by review, and by TS8 and §2.3.
- **Rule TS14.** No test states a string's wording. A test of a refusal asserts the refusal's
  variant (A30), never its words, so rewording a line breaks no test. Held by A30 (an update
  forms no text) and review.

**Decision: these are rules of the test, not of the review alone.** Reason: TS11 can be checked
by a script, and the others are what a reviewer reads a test against (section 08, §8.4). Turned
down: a lint that guesses geometry from numbers in assertions, which would refuse a count.

## 4. lint-test-headers

This answers section 08's question on the lint's name and form.

**Decision: the lint is `lint-test-headers`, a script of `tools/`, run by `just lint`.** It reads
every Rust file of the workspace's crates (`src/` and `tests/`) and the layer metadata from `cargo
metadata --format-version 1 --no-deps --locked`, and reports every failure in one run (`lint-all`).

It fails on:

1. A test function (`#[test]`, or a property-test case) whose doc
   comment does not start with the three lines of §3.1 in order.
2. An Owner that is not one of the six names.
3. An Owner that is not the layer of the crate the test is in (`layer` in its metadata), or, in a
   crate of `layer = "tool"`, not the layer its metadata names in `checks = "<layer>"`. A tool
   crate with tests and no `checks` fails.
4. An Invariant named twice in the workspace: two Invariant sentences equal after their case is
   folded, their whitespace collapsed and a final full stop dropped.
5. An empty Invariant or Regression, or a Regression equal to its Invariant by the same compare.
6. A test file on the list of copied tests (§4.1) that has a header in every test and is still on
   the list, or a listed file that does not exist.
7. A test function that names the tokens crate (TS11).
8. A test marked `#[ignore]` without `reason = "..."` naming the recipe that runs it (as the
   touch-target walks are on `main`), or, for a quarantine (§9.1), starting `flaky:`, saying what
   fails and the commit it failed on, and naming no tracker number. An ignored test is counted only
   by its recipe.
9. A test binary besides `tests/it/main.rs` that installs no global allocator (§2.6), in a crate
   not on `tools/test-binaries.unmoved`; a crate on that list that has none.
10. A string naming a `FARADAY_*_REQUIRED` variable, or a printed line that says a test is skipped
    in a file of tests, outside `faraday-test-support` (§9.2), in a file not on
    `tools/test-skips.unmoved`; a file on that list with neither.
11. A binary file of test data over 100 KiB (§2.7) not on `tools/fixtures.large`; a file on that
    list that is not one.

What it cannot see: whether another test fails on the same change, a test that returns early
without saying anything, two invariants that say the same thing in different words, a test that holds
two invariants under one sentence, a Regression that is not plausible. These are the reviewer's
(section 08, §8.4: "a test that names an invariant its layer does not own").

**Decision: the duplicate check compares normalised sentences, not meaning.** Reason: a script
can hold exact repeats, which is what grows when tests are copied from one another; a paraphrase
needs a reader. Turned down: a similarity score, which fails on near phrasings of different rules
("refused in Practice" for two different presses).

### 4.1 The copied tests

The domain crates, the kit's crates, the disk process, the grant helper and the capture adapters
are copied from `main` with their own tests (section 01, D3), and those tests have no header.

**Decision: the copied test files are listed in `test-headers.copied` in `tools/`, a list that
only falls.** A listed file is not checked by checks 1 to 5. A change that edits a listed file for
another reason gives each of its tests the header and takes the file off the list in the same
change. Held by `lint-test-headers` (check 6) and by a new impact pair, `tests.copied-header`:
a change to a listed file changes the list. Reason: D3 changes a copied crate only to cut its
edges, and a header written in the copy is a change no review of the copy can check against
`main`. Turned down: writing every header in the copying change, which mixes thousands of new
lines into the change whose review is "the same as `main`".

The list's paths are of `next`'s tree, one per line; a file is never added to it after the copy.
A judgement commit (§1.5) that moves a listed file into `tests/it/` heads every test it keeps and
takes the file off the list.

## 5. The tours

### 5.1 What a tour is

A tour is a script of `Input` and fact events run by the tour root (section 01, S4) over its
fixture adapters (section 02, §10), with a picture saved at each named step. A person reviews
the pictures; a screen change names the Material page it was checked against (section 08, §2).
A tour has no assertion on what a screen shows.

- **Rule TS15.** A tour reads only the runtime's frame output (R4): the frame's pixels, its
  drawn text with its boxes (`FrameOut::ink`, through the runtime's `Seen::ink`), its hit targets,
  and the kept images, which are the runtime's alone (`Seen::kept`: a sheet's frost, a fade's
  frame). No app or kit crate carries a hook for tours. Held by R4 and `lint-layers`.
- **Rule TS16.** Every tour runs to its end. A test of the tour root (Owner `root`) runs each
  tour at one small size with no pictures and fails on a tour that stops early; this is the
  check of the scripts themselves, and the screens check of §5.3 runs in the same pass. A tour
  that walks a way only one navigation has names its window (size and dpi) in the tour table,
  and that test and the touch-target walk of §5.2 run it at that window alone. Held by that
  test, in `just`.

A tour's exceptions and counted presses name a press by its message's kind (`Message::kind()`,
section 03 §3.1, such as `"create.Forward"`), never by a screen position.

- **Rule TS23.** The `settings` tour reaches Settings as a person does on the navigation bar's
  windows, through the top app bar's ⋮ menu (06 §4.5): Home, then the ⋮ pressed by its kind
  (`"faraday-device-product.More"`), a picture of the open menu, then its Settings row pressed
  by its kind (`"faraday-device-product.Open"`, alone in the frame's hits while the menu is the
  top layer), and a picture of Settings. It names a phone-size window of the bar's class
  (`main`'s `docs/LAYOUT.md` §2), since none of §5.2's four sizes has the bar: the two small
  panels reach Settings from the Pi's Home and the two wider ones from the rail or the sidebar.
  Held by TS16's test.

Built: the tour table names a window for a tour that needs one (`tours::WINDOWS`), the `settings` tour (Home, ⋮, More menu, Settings) at a 540 by 1200 window at 210 dpi (411 by 914 dp), and the ratchet runs it there alone.

Built: the tours of Home (`default`, `home-search`), Power, Settings, Tools (`open-tools`), Check (`check`, `check-address`), a step flow (`flow`, Make a new wallet), Restore, Add a key, Make a new key and the Vaults page (`vaultway`), each by the navigation the window has (`tours/nav.rs`: the rail or sidebar's seven destinations, the small panel's five with Check as Home's second place); `just tour SIZE [TOUR]` and `just tours` render them (09 §9) and `just lint-touch-targets`, in `lint`, walks every tour at the four sizes against the counts file. A tour whose feature is not ported answers "not built" (`runner::NOT_BUILT`) and the walk and the test name it and go on; any other stop is a failure.

**Open:** the other tours of the table, each written with the feature it walks and a body that answers "not built" until then; the table names no window for any tour but `settings`; the tours of Faraday Demo and the Starter cannot run, since neither product's model can be built over the fixtures yet (the runner says so).

### 5.2 The touch-target ratchet carries

This answers section 08's question.

**Decision: `lint-touch-targets` carries, as a lint over the tours, not a test.** The tour root
walks every tour at the four sizes of `docs/M3-CHECKS.md` §2.3 on `main` with no pictures, reads
each frame's hit targets from the runtime's output, and counts the press targets under the
Material 3 floor (48 dp, and 44 dp on the compact and short layout, at the density the display is laid out at, F342)
by the rules of M3-CHECKS §2.2: a target whose control a clip or a surface over it cut short (the hit's `cut`) is not counted, a side a
neighbour trimmed is; a control the tours draw only cut is not checked, and a cut control is skipped whole. The exceptions of M3-CHECKS §3 are named by message kind. The counts per
size, screen and message kind are held to `tools/touch-targets.counts`, which only falls; a raise
is a commit that says why, and the impact rule `structure.ratchet-raised` keeps these counts.
Reason: Material's minimum target is an accessibility rule a reviewer cannot measure on a
picture, and the hit targets are already the runtime's ordinary output, so the check needs no
hook. It is a lint because it compares with Material's floor, not a layer's rule, and TS13 keeps
geometry out of tests. Turned down: dropping it for review of the pictures, which cannot see a
target 4 dp short; and a test, which TS13 forbids. `next`'s counts file started empty; it holds, since the tours of the pages that exist were written, the targets of those pages found under the floor, each a count to fall as its page is fixed, and a tour written later names no new line without a commit that says why.

### 5.3 The screens check carries

The screens check of `docs/SECRET-LEAKS.md` §5 carries into the tour root, unchanged in
what it checks. At the frame after a lock, a hide, leaving a page and leaving a sheet, the frame's
text is read against every text form of the planted test secrets, and every kept image whose
frame showed one and that is still kept after the event is a hit. A hit fails the run (TS16).

- **Rule TS17.** The events the check knows are the runtime's marks (a lock, a hide, and
  `Mark::Hides` for a hiding press) and a change of `FrameOut::page` or `FrameOut::sheets`
  between two frames (leaving a page, a sheet closed). A hiding press (an eye, Show pressed
  again) is one whose variant of the page's press type carries `#[hides]`, read through
  `#[derive(Pressed)]`. `Notice::Left` is sent inside the app by its navigation and is not
  visible to the check; the change of page stands for it. `Pressed::kind()` gives a press's
  message kind (`"<crate>.<Variant>"`, from the derive), by which the tour root presses and
  `HitLook.message` names a hit. Reason: `main` found a hide by words in
  the action's name; a mark on the variant is the page's own statement. Held by the check and the
  derive.

**Decision: the screens check is a check of the tour root, not a test of each screen.** Reason:
it covers every screen a tour reaches, a screen added later included, without its author listing
it (`docs/SECRET-LEAKS.md` §5), and the frosted copies and fades it reads are kit and runtime
state no update test sees. Turned down: one test per secret screen, which a new screen forgets.

### 5.4 lint-check-tiles becomes a type

This answers section 08's question. On `main`, `lint-check-tiles` reads `faraday-core`'s source
for every Check row that opens a tool and fails when the tool has no Tools tile (inventory
`check-page.md`, `tools.md`). Not every Check row opens a tool: Dice opens New key at its dice
source and Backup opens a sheet.

**Decision: the rule is held by the compiler.** The tools a menu page can open are one enum,
the kernel's `Tool` (its `handle` module, section 06 §3.3; `Go` on `main`), which Check's and
Tools' features both name, and the Tools catalog's tile list is an exhaustive `match` over it
with `clippy::wildcard_enum_match_arm` denied. Check's row that opens a tool carries a `Tool`; a
`Tool` with no tile does not compile. Reason: with the rule a type, there is nothing left for a
script to find. Turned down: carrying the regex lint re-pointed at two feature crates, which
reads source text the compiler already types.

## 6. Leak tests

### 6.1 What is in scope

`main`'s leak tests (F250, `docs/SECRET-LEAKS.md`) look for a test secret in freed memory, in
memory live after a lock, and on screen, and let a known freed copy through by a named entry in
`tools/leak-entries.toml`. F281 (the decision that side channels on the offline device are
outside the security model) puts a copy left in freed memory outside the security model (its
point 1) and keeps as ordinary bugs a secret still reachable in the app's state after its screen
is done or after a lock, and a Faraday secret type that does not wipe (its point 2).

**Decision: `next`'s leak tests look at live memory and at the secret types' own wipe, never at
freed memory in general (F336).**
- No flow scans freed blocks, and no freed copy is listed: `tools/leak-entries.toml` is not
  carried, and no leak test has an entry or any other way through.
- After a screen that held a typed, scanned or shown secret is left, no frame drawn shows that
  secret; it may stay live until the lock, which a screen left does not end (F347).
- After a lock no live block of the process holds a form of a planted secret.
- Each of Faraday's own secret types wipes what it holds when it drops: its domain crate's test of
  that type finds no form in the blocks freed by that one drop. This reads freed memory, but only
  the type's own blocks, to test the type's wipe, not to look for a leftover copy.
- A planted secret on screen after a lock, a hide or leaving (§5.3) fails.
Reason: the owner's call (2026-11-27), "Drop the freed scan, as recommended". A freed copy is
outside the security model (F281 point 1), and on the device every lock restarts the app and the
kernel zeroes freed memory, so a freed copy does not outlive the lock; a list of freed copies with
a fix each is the record of such copies that F281 point 1 says is not kept. Turned down: keeping
`main`'s freed scan and its entries, which looks for what the security scope puts outside it and
fails on every new freed copy, often inside a library, until an entry is written.

**Decision: the leak allocator stays, smaller.** Listing a thread's live blocks (address and size
only, as on `main`, SECRET-LEAKS §2) needs a global allocator, and so does reading the blocks one
drop frees. So `faraday-leak-scan` keeps its allocator; it reads a freed block only inside
`Leak::drop_checked`, which drops one value and reports a form in a block that drop freed, and
otherwise scans live blocks on request (`Leak::live`). Held by `drop_checked`'s shape: it takes
the one value it drops, so it checks that value's blocks and no other. A secret type's test calls
`Leak::wiped`, which watches the planted form alone while it runs (so a second call in one test
checks its own form), builds the value on an armed thread, boxes it, fails unless a live block
holds that form, and drops it through `drop_checked`. Reason:
with the freed check reachable only around one drop, no flow can scan freed memory by mistake,
and the live scan, the in-scope rule, keeps `main`'s mechanism. Turned down: a live scan without an
allocator of its own, which has no list of a thread's blocks to read: the system allocator
gives none, and tests running side by side in one process would read each other's blocks.

### 6.2 Where they sit

The leak allocator is a global allocator, and a test binary has one. So every leak test is in a
test binary of its own, never in a binary of update tests (the exception of TS31), with one
exception: a secret type
private to its crate, which no test outside the crate can build, is tested in a `#[cfg(test)]`
`leak` module beside it, and the crate's unit-test binary then has the allocator. That costs the
crate's other unit tests nothing they can see: the allocator lists only the blocks of a thread a
test armed, and reads freed memory only inside `drop_checked`.

| What | Owner | Where |
|---|---|---|
| A Faraday secret type wipes on drop | the type's crate's layer | the type's crate: `tests/leak.rs`, one binary, the allocator as a dev-dependency; a private type, a `leak` module beside it |
| The stick adapter's frame copies wipe at `Exit` (P13) | `adapter` | the stick adapter's `tests/leak.rs` |
| A flow's secret is not live after its screen is left, nor after a lock | `app` | the leak crate (below) |
| A reveal of `faraday_keys::Reveal` has a flow that ends clean | `app` | the leak crate's `tests/leaks/reveals.rs` |
| Nothing planted shows after a lock, a hide or leaving | `root` | the tour root's screens check (§5.3) |

**Decision: the flows run in one leak crate, `layer = "tool"` with `checks = "app"`.** It depends
on the runtime, the device composite, the shared owners and the tour root's fixture adapters (a
library, section 06), which a tool may (section 01, T1). A flow plants a test secret through the
app's input, runs the screens that handle it, and ends with a lock the runtime carries out
(`hide`, `at_lock`, the model dropped); the scan then runs over the thread's live blocks. The flows run with `Workers::Inline`
(decided 2026-11-27): a runtime lane is a thread the scan cannot arm, so a job runs on the flow's
own thread, which the scan lists. A flow for a Demo or Starter lock, which rebuilds the model in process, scans after
the rebuild as well. Reason: only the runtime drops a model as a lock does, and a scan of live
blocks after that drop is the in-scope rule exactly. Turned down: leak flows inside each feature's
update tests, which would put the allocator in every feature's test binary and end without the
runtime's drop.

The allocator lists the blocks of a thread from its `Leak::arm()` until its `Leak::disarm()`; a
thread the flow spawns arms itself, and `Leak::live` is read while the other armed threads are
idle or ended.

- **Rule TS18.** Every feature whose state holds a typed, scanned or shown secret has a leak flow,
  and the leak crate's `flows` match over the device composite's features has no wildcard arm, so
  a new feature does not compile there until it has one or a line saying it holds no secret.
  Held by the compiler, over `faraday_device::frame::Child` in `tests/leaks/areas.rs`, which
  carries `main`'s. **Open:** the features that match names as holding a secret no flow walks yet.
- **Rule TS19.** The path the impact rule `keys.new-reveal` names is the leak crate's
  `tests/leaks/reveals.rs`; section 09 gives the crate's directory. The file matches
  `faraday_keys::Reveal` (and its `Part`) with no wildcard and names each arm's flows.
  `lint-leak-reveals`, re-pointed, fails on an arm with no flow or a flow that is no running test,
  as on `main`, save the reveals its own list names with why none is written yet (a reveal
  nothing on `next` asks, or one whose route or fixture the leak crate lacks); it prints that list
  on every run and fails once one of them has a flow. Held by the compiler and that lint.
- The test secrets are published vectors, long and unusual, as on `main` (SECRET-LEAKS §3); a
  PIN is looked for only in its own tests.
- A leak flow sees its secret live before it asks that none is left (`harness::held_now`): a form
  the app never holds, a line drawn that no block keeps whole, would pass with nothing looked for.
- A leak flow's header Invariant names the flow ("A seed typed in Add a key is not live after a
  lock"); the flows of one feature differ by the way in.

The update tests of A12 (nothing held after `at_lock`) are kept beside the flows; A13 (a screen
left hides what it held and keeps it until a lock) is held once, by the device-product journeys
that leave a page and come back and by the leak flows, not by a test in each feature. They hold the state's marks; a flow holds that no copy outside the
marked fields stays live (a model a memo kept, a part's buffer). Two invariants, two tests.

## 7. Cross-checks, fuzz targets and costs

### 7.1 The cross-checks

The cross-check (`docs/CROSSCHECK.md` §10) carries with the domain. It is owned by the
domain: a test-only command (a tool crate) answers requests with the domain's results, and a
script compares each with an outside implementation. It is not a Rust test and carries no header.
It runs before a release and on no schedule, a change to an area runs that area, and no stamp is
committed between releases (F197); `lint-release` checks the release's record.

- **Rule TS20.** A cross-check area compares a domain function's result. A rule of the
  application (which file a feature writes, which outputs it shows as change) is an update test,
  and the cross-check reaches it only through the domain function the feature calls. Held by the
  cross-check server's dependencies: domain crates only, and `faraday-draw` for the picture
  requests alone (section 10 §9.1).

On `main`, three areas (import, review, Core wallet) already call domain crates only. The
cross-check's users of `faraday-core` are the server's `hash`, `tx` and `seedqr` requests and
`core-check.py`, through `faraday-core`'s `interop` example (inventory `test-kit.md`,
`tooling.md`); section 10 §9 maps each to a domain function.

### 7.2 Fuzz targets

The fuzz targets carry with the domain parsers they feed (`lint-fuzz-parsers`). They are not
Rust tests and carry no header. A crash a fuzz run finds becomes a named test in the parser's
crate, with its header, or a seed of its sweep (§7.4), before it is fixed.

### 7.3 Costs

`main` enforces in `just` that a frame works out nothing, a pointer move works out nothing and a
shown secret is worked out once per press (`docs/SPEED.md` §7, the budget tests; inventory
`drawing-compute.md`, `test-kit.md`).

**Decision: each budget is held where its rule now sits.**
- A frame works out nothing: held by the compiler (V2: `present` has no `Compute`, `draw` has
  only its model). No test.
- A message works out no more than its rule allows (a press that shows a secret, the derivation
  once; Check's second card, the only costly press of a compare): an update test reads the test
  `Compute`'s count by kind after `route`. Owner `app`. Built: each feature with a reveal has one
  (`faraday-bip85`, the only one that derives at the answer: one `KeyDerive`; `faraday-keygen`,
  `faraday-create`, `faraday-convert`, `faraday-krux`, `faraday-vanity`, `faraday-lightning` and
  `faraday-backup`'s copy: nothing, the value being made before the press), `faraday-decode`'s
  Check a signer (nothing before the second card's answer; the result once, by it; a frame
  nothing), `faraday-spend`'s review (another file of Files inspected
  once, as it comes in) and the codes' one HMAC for each period (`faraday-totp`, `faraday-vault-contents`).
- A pointer move, a wheel turn and a drag are not messages on `next`: the runtime moves the
  motion store and asks a frame, and no feature's `update` runs, so no update test can hold them.
  The device product's `motion_cost` tests hold it over the runtime's log: after a pointer swept
  over the window, a wheel and a drag over each menu page (Home, Check, Wallets, Tools, Settings,
  on the small panel and on a desktop window), a step flow's heaviest step, a vault and the codes,
  no message was dispatched. Nothing draws at rest: `at_rest` holds 120 ticks over six wall
  seconds with no frame for a menu page, a step flow, a sheet over a page and a scrolled page at
  its end, and one a second where the page shows the time.
- A named costly operation's instruction count: `lint-op-cost` (F238), as on `main`.
- A frame's allocations and drawn text lines: measured when a change is timed (section 08,
  §3.3) with the counting allocator, not held by a test. Reason: on `next` a frame can call no
  costly work, and what is left of a frame's cost is time on the Pi, which a count of allocations
  stands for poorly and which the timing rule measures directly. Turned down: carrying the frame
  allocation budgets as a ratchet over the tours, a second counted check of screens for a cost
  the timing already reports.

### 7.4 Hostile input

- **Rule TS34. Every parser of what the device takes in has a mutation sweep** in its own crate,
  beside its fuzz target and not in place of it: the list of those parsers is the two fuzz READMEs'
  tables of targets. A parser returns an error for any input and never panics or hangs, and that is
  the invariant (C8 does not apply). The sweep is `faraday_test_support::sweep`, named by its
  target, over committed seeds, in a test whose name starts `hostile_`:

  ```rust
  /// Invariant: No damaged copy of a file makes the classifier panic or hang.
  /// Regression: A length read from the file indexes past its end.
  /// Owner: domain
  #[test]
  fn hostile_classify() {
      faraday_test_support::sweep("classify", &[SEED], |bytes| {
          let _ = faraday_codec::classify(bytes);
      });
  }
  ```

  It runs each seed as it is, cut at every length, with each bit flipped and with each size a field
  could hold written over each place; a case that panics, or has not returned in 10 s, fails and
  names itself. A push runs one case in 16; `FARADAY_HOSTILE_DIVISOR` sets another fraction, and
  `1` runs every case, as `just test-hostile` does in the run before a release, beside the fuzz run:
  `just fuzz-release` runs it first, and the GitHub workflow of F210, started by hand, runs it as
  a job. A new parser comes with its sweep. Held by `lint-fuzz-parsers` with
  `tools/fuzz-sweeps.missing`, the targets that have none yet, which only falls.

`faraday-test-support` is a tool crate of its own that depends on nothing: a domain crate takes it
as a dev-dependency for its own parser, so a dependency on a domain crate would make a cycle, and
the test data's crate (`faraday-testkit`), which depends on most of them, would have every such
crate's tests compile the others.

## 8. The tests the earlier sections name

This answers section 03's question, and places the tests sections 01, 02 and 08 name.

| Rule | Test | Owner | One invariant per |
|---|---|---|---|
| A9, A10 | a refused press gives one `Fx::Refused` and no other effect | `app` | refusal of each feature (with A32's, below) |
| A12 | after `at_lock`, `holds()` is all false | `app` | feature that holds a secret |
| A13 | after a page is left no secret is drawn and what was typed is there on return; after a lock none is | `app` | the device-product leave journeys and the leak flows |
| A22 | a change given to an owner is answered once, also when refused | `app` | refusal of each owner's change (`faraday_keys::Refusal` and the owner's own variants, one test each) |
| A25 | a stale answer changes nothing and its payload is dropped | `app` | feature that starts a job or waits on an ask |
| A26 | while waiting, only Back, Cancel and the eye are taken | `app` | feature that waits |
| A29 | Back, Cancel, the hide on a step change, the foot's refusal | `app` | runner rule, in the kernel, over a test flow |
| A32 | in Practice, the press is refused | `app` | press of A32's list; the same test is that press's A10 test |
| A33 | the key store refuses a sample on Mainnet and takes only samples in Practice | `domain` | way a key comes in, in `faraday-keys` |
| A15 | an event and the messages it causes settle before the next event | `runtime` | one |
| A23, P9 | a stale or wrong answer is dropped or reaches the feature as its fault | `runtime` | case |
| A28 | a lock waits for a running job's answer and drops it | `runtime` | one, with a job that blocks until stopped |
| V19 | a fade's kept source from a card or page that shows a secret is empty when the fade ends, at a lock, at a hide and when the page is left; a fade towards such a card keeps no copy of it | `runtime` | way the copy ends, and the fade towards |
| §3.3 of 03 | a handle whose thing is gone reads `None`, and an id is never reused in a model | `app` | the session owner |
| P11, A34 | a write that fails part-way leaves no file and zeroes what it wrote | `adapter` | way it fails (TS9) |
| P12 | a file over the limit is refused before the ask | `app` | feature that reads |
| P13, P19, P23, P28, P29 | §2.4 | `adapter` | rule |
| P17, P27 | `Start` once and first; a stick written only when asked | `root` | journey |
| F301 | a vault whose passphrase was just set ends locked and is unlocked once with it | `app` | the vault composite's create feature |
| V25, V28 | every flow walked to its end, and every page's controls pressed, by drawn presses alone, at 480x640 and 1366x768; nothing on screen does nothing | `app`, product test | flow, and page |
| V29 | a sheet goes at Back while the page stays | `app`, product test | sheet kind |
| V31 | a held press that no completed hold sent is dropped | `runtime` | one |
| K11 | Back lands where the person was | `app`, product test | way a page is left |
| K20 | typing on the Pi's panel by the drawn keys reaches the focused field | `app`, product test | field kind |

An update test holds a rule at one state. It never walks a flow to reach a step a person reaches
by pressing, and never calls `StepFlow::forward`: a walk by presses is a product test.
**Open:** the product tests of the V25, V28, V29, K11 and K20 rows are not all written; the device
product's tests press drawn hits, and the walk of every flow at both sizes is not built.

A refusal is one invariant; a press refused for two reasons is two tests. A32's test of a press is
also that press's A10 test: one test, not two.

### 8.1 One test per shared rule

**Decision (owner, 2026-12-09): a rule many features share is tested once, over every feature
that holds it, and a feature's own test exists only for what its own code adds.** Reason: the
table above names one test per feature for the lock's wipe (A12), a stale answer (A25), a gate's
refusal (A10, A32) and the lock's holds, and about three hundred tests said the same thing; a new
feature copied one more. Turned down: a test per feature for a rule the kernel or a derive already
holds for all of them.

- **Rule TS24.** A rule the kernel, a derive, a template or a shared owner holds for every feature
  (A11 and A12's wipe, A13's left, A25's stale answer, a gate's refusal, a press's `Offered`) has
  one conformance test, in the layer that holds the rule, run over every registered holder of the
  rule (a list the test reads from the registry, so a new feature joins it without an edit). A
  feature's update test of that rule is written only for hand-written code the rule does not reach
  (an enum's hand `AtLock`, a flow's own `left`), and its Regression line says which.
  **Open:** the conformance tests are not written; the per-feature tests of the table above
  still stand, and a new feature's author writes its own until they are.
- **Rule TS25.** A test drives the product through the one driver in `faraday-app-test`: it
  presses a drawn hit (`touch`), sends a key (`input`), runs to rest, types a string and reads the
  page a person sees, and it builds an open store, a sealed vault, a stick and a session from the
  test support's builders. It does not write its own `press`, `drive`, `settle`, type-a-string loop,
  `session::Read` or `vaults::Read` fake, or product `Run`. **Open:** the shared driver, the
  public store builder and the one product runner are not built (`Run` exists three times, in
  the device and Demo product tests and the leak crate); about forty test files write their own
  `fn press`.
- **Rule TS26.** A test never reads private state, never uses the code under test as its own
  oracle, and never states a geometry, a token, a wording, a library's behaviour or `main`'s
  (TS4, TS7, TS11 to TS14). Composite and product tests do not re-test a child's rule (TS2). Held
  by review and the header; no lint reads the body of a test. **Open:** about four hundred
  tests of the survey's count state one of these, and are to be removed or changed when the
  area is next worked.
- **Rule TS27.** A cross-check whose outside tool is missing fails and does not skip, under the
  one rule of §9.2 (`FARADAY_JUDGES_REQUIRED`), and every outside-reader test of a vault or a header is in
  the cross-check's run. A request and an answer of the oracle have a schema, not a string table
  and a copy of `fn err` per area. **Built:** every outside-reader test of a vault or a
  header (faraday-files' `head`; faraday-vault's `open_py`, `kdbx_xml`, `file`, `keyed` and
  `attachments`) fails under `FARADAY_JUDGES_REQUIRED` when its tool (python3, pykeepass,
  `keepassxc-cli`, `mkfs.fat`) is missing, and is in `just crosscheck`'s judged run; the GnuPG,
  paperkey, OpenSSL and sbverify tests fail without their tool in plain `just`. Every
  request and answer of the oracle is held to `tools/crosscheck/schema.json`, read by the Rust
  command (`schema.rs`) and by the Python side (`schema.py`); one that does not fit stops the
  run with a named error, and the areas share one `err`. Held by the harness's
  (`test_harness.py`) and the Rust command's own tests.

## 9. Running the suite

- **Rule TS21.** Every check runs to its end and reports every failure in one run (`cargo build
  --keep-going`, `cargo nextest run --no-fail-fast`, clippy over every crate it names, every
  lint), as section 08 §3.5 says.
- **Rule TS22.** The whole suite has a time budget, stated in `docs/DEVELOPING.md` for the
  check's run on GitHub Actions. A change that would go over it removes a test the keep rule cuts
  (§1.1), or makes a slow test fast (a stand-in clock, a smaller vector set that keeps
  every published case), before it lands. Held by review and the check's own time.
- One test module is run while working: `cargo nextest run -p <crate> -E 'test(/^update::/)'`
  for a feature (section 08, §3.5); `--filter` on a leak flow's name for the leak crate.

### 9.1 Flaky and hanging tests

- **Rule TS35. Nothing is retried.** A test that fails and then passes on the same commit is
  flaky: it is recorded with its failing output and fixed, not run again until it passes. A test
  that hangs is a failure: nextest stops it at ten minutes. A test that failed two unrelated changes
  may be quarantined with `#[ignore = "flaky: <what fails, the commit it failed on>"]`, in a commit
  of its own, until it is fixed; the reason names no tracker number. A test that fails every time
  is never quarantined: the code or the test is fixed. Held by `.config/nextest.toml`,
  `lint-test-headers` (check 8) and review.

### 9.2 A test that cannot run here

- **Rule TS36. A test that needs what the machine lacks** (a judge program, a device, a corpus) is
  skipped with a reason, through `faraday_test_support::skip`, never by a bare `return` or
  `eprintln!`: `skip("JUDGES", "mkfs.fat is not installed")`, and the test returns.
  `FARADAY_<thing>_REQUIRED` turns that skip into a failure: unset or empty skips, `1` fails, and
  any other value fails naming the variable and `1`. A runner hides a passing test's output, so the
  helper also adds a line to the file `FARADAY_SKIPS_FILE` names, and `tools/skips.py`, under which
  the justfile runs the tests, lists every skip at the end of the run. Held by
  `lint-test-headers` (check 10) for the variable and a printed skip, and by review for a silent
  `return`.

## 10. What holds each rule

| Rule | What it says, short | Held by |
|---|---|---|
| TS1 | one invariant per test | the header; review |
| TS2 | the owning layer tests a rule, no other | `lint-test-headers` (check 3) |
| TS3, TS4 | a test passes the keep rule; old tests not a source | the header; review |
| TS5 | no test deleted, weakened or skipped to pass | review |
| TS6 to TS8 | update tests go through `route`, read what a feature exposes, test `present` only for its rules | A9; A7; review |
| TS9 | each adapter rule has its adapter test | those tests |
| TS10 | journeys are smoke tests | the header; review |
| TS11 | no token in a test | `lint-test-headers` (check 7) |
| TS12 to TS14 | no library behaviour, no geometry, no wording | review; A30 |
| TS15, TS16 | tours read the frame only and run to their end; a tour may name its window | R4; the tour root's test |
| TS24 | one conformance test per shared rule, over every holder | the registry the test reads; review |
| TS25 | one driver, one builder, one product runner | review; no ratchet yet |
| TS26 | no private state, no self-oracle, no geometry, token, wording or library | review; the header |
| TS27 | a cross-check with a missing tool fails; the oracle has a schema | `FARADAY_JUDGES_REQUIRED`; `schema.json`, the harness's and the Rust command's tests |
| TS23 | the settings tour reaches Settings through the ⋮ menu on the bar's window | TS16's test |
| §5.2 | press targets at Material's floor | `lint-touch-targets`; `structure.ratchet-raised` |
| TS17 | the screens check's events | the tour root; the derive |
| §5.4 | every Check tool row has a Tools tile | the compiler |
| TS18, TS19 | a leak flow per feature with a secret and per reveal | the compiler; `lint-leak-reveals` |
| TS20 | cross-checks compare domain functions | the server's dependencies |
| TS21, TS22 | runs to the end; a time budget | the justfile; `lint-all`; review |
| TS28, TS29 | no test in a cut or a rewrite category | review; the sweep's budget |
| TS30 | tests are judged one crate to a commit, with verdicts | review |
| TS31 | one integration test binary a crate | `lint-test-headers` (check 9) |
| TS32 | what a change comes with | review |
| TS33 | committed fixtures; a binary one is small | `lint-test-headers` (check 11); review |
| TS34 | a sweep for every parser with a fuzz target | `lint-fuzz-parsers` |
| TS35 | no retry; a hang fails; a quarantine says why | `.config/nextest.toml`; `lint-test-headers` (check 8) |
| TS36 | a skip goes through the helper and is listed | `lint-test-headers` (check 10); review |
| §3, §4 | the header and the copied list | `lint-test-headers`; `tests.copied-header` |

## Changes asked of earlier sections

- Section 01, §1, the metadata: add `checks = "<layer>"` for a crate of `layer = "tool"` that
  holds tests (the leak crate), read by `lint-test-headers` (§4, check 3). Reason: a tool holds no
  product rule, so its tests need the layer they check.
- Section 08, §6.2: add the impact pair `tests.copied-header` (a change to a file listed in
  `test-headers.copied` in `tools/` changes the list), and keep `structure.ratchet-raised`'s
  touch-target counts (§5.2). Reason: §4.1 and §5.2 here.
- Section 08, §8.1 and §8.3: `lint-touch-targets` and `lint-leak-reveals` are carried, re-pointed
  (§5.2, TS19); `lint-check-tiles` is dropped for the compiler (§5.4); the new lint is
  `lint-test-headers`. Reason: §8 there lists the lints by fate.
- Section 01, §2.1 (D3): the copied crates' tests take their headers when they are next changed,
  and a header added then is not a change D3 forbids. Reason: §4.1 here.

## Questions for later sections

- Section 06: that each root builds its model over any `Adapters` value, for journeys (§2.5);
  that the tour root's fixture adapters are a library the leak crate can use (§6.2); and where the
  enum of the tools a menu page opens lives, below both Check and Tools (§5.4).
- Section 05: how the runtime exposes the kept images (a sheet's frosted copy, a fade's frame)
  and the frame's text to the tour root's screens check (§5.3), and whether `Notice::Left` and
  `Notice::Hide` are visible in its output for the check to know its events.
- Section 04: the `#[hides]` mark on a message variant (§5.3), and the kit's motion state that
  the screens check reads as a kept image.
- Section 09: each adapter as a crate of its own with `layer = "adapter"` (section 01 §9 puts the
  stick adapter in `shells/stick` and the desktop adapter in `shells/demo`, both roots), so that
  its tests carry Owner `adapter` under check 3 of §4; the leak crate's and the test-support
  crate's names and directories; the path of
  the copied-tests list (§4.1) and the first list it holds.
- Section 10: how the cross-check areas that drive `faraday-core` on `main` (import, review, the
  Core wallet, through the `interop` example and `core-check.py`) map to domain functions
  (TS20), and which of them, if any, need the application.
