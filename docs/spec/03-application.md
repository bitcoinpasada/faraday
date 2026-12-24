# The application layer: reducers and effects, step flows, worker answers

**Kind:** Spec
**Open:** what this section's own **Open:** lines name, chiefly the start effects some children's `start` tell and a composite drops (A21), the features other than Restore that take in a wallet without `Follow` (§7.4), and the parts of features not yet ported. The kernel, the owners and the step-flow runner are built.

This section gives the application kernel's full shapes (section 01, §4.1): `Feature`, the
messages and `Public`, `Effects` with its orders, asks, changes and jobs, `Ctx` and `View`,
`AtLock` and the handles. It says how a composite routes its children's messages and outs, how
the session (keys, wallets, what waits) is a feature that others read through `View` and change
only by message, how a step flow is a typed state machine driven by one runner in the kernel, how
a worker's answer comes back as a message carrying its own context, how Practice refuses, how a
refusal is typed and reaches the wording, and how a file holding a secret is written. It answers
the questions sections 01, 02 and 08 left for it. It is written for whoever writes the kernel
crate, a feature, a composite or a root's model, and for the writers of sections 04 (present),
05 (the runtime) and 09 (the manifest). Rules continue section 01's application numbering: A9
onward.

## 1. The kernel crate

The kernel is one crate (`layer = "app"`, `role = "kernel"`). It depends on the port, the domain
crates whose types it names (`faraday-text`, `faraday-crypto`, `faraday-bip`, `faraday-psbt`,
`faraday-keys`, `faraday-vault`, `faraday-strings`) and its derive crate. It holds no feature's
types (A1).

| Module | Holds |
|---|---|
| `feature` | `Feature`, `Notice`, `route` (§2); `Top`, `Lock`, `End`, what the top states tell the runtime (section 05, §1.1) |
| `message` | `Message`, `Public`, `Never`, the derives (§3) |
| `effects` | `Effects`, `Fx`, `AskFor`, `ChangeFor`, `Job`, `Route`, `Note`, `ViewOrder` (§4) |
| `cx` | `Ctx`, `View`, `Facts`, `Mode`, `Clock`, `Running`, `Started` (§5); `Show`, `Memo`, `Slot`, `Edits`, `Derived` (section 04, §3, §6, §13) |
| `shared` | `Change`, `Done`, `ChangeId`, `Owner`, `Empty` (the empty readers, A19), `HeldFiles` (the files held for a backup, §2.3), and the read traits and change types of the session, the vaults and the settings (§7) |
| `flow` | `StepFlow`, `Flow`, `FlowMsg`, `Steps`, `CancelOffer`, `Ending` (§9) |
| `carry` | `CarryField`, the codec of a carried record's fields (section 05, R28) |
| `lock` | `AtLock`, `Holds`, `Loss` (§2.3); `Carried`, `CarryName`, `CarryValue` (section 05, §7.3) |
| `nav` | `Nav<P>`, the one navigation every frame uses (section 06, §4.3) |
| `handle` | `KeyId`, `WalletId`, `FileId`, `Ticket`, `Waiting`, `WaitingSet` (§3.3, §8); `ScanFor`, `Gate`, `SampleAsk` and `Tool`, the asks two composites name (section 06, section 09 §4.1) |
| `secret` | `SecretOut`, `Keep`, `SecretFile`, `Ack`, `Then`, `Plain`: a secret on its way out, for a feature's `Out` to carry (section 09, `faraday-secrets`) |
| `words` | `Worded`, `Refused`, `Line`, the wording of `port::Failure` (§10) |
| `wired` | whether a feature, tool or way in can be opened: a press whose feature is not wired is not drawn (section 04, §12.6.4) |

The derive crate (`role = "kernel"`, a proc-macro crate) derives `Message`, `Public`, `AtLock` and
`CarryValue`.

The kernel names no root and no root's trait: `Root` is the runtime's (section 05), and the
kernel holds no type for what a root lends or returns.

## 2. Features

### 2.1 The trait

```rust
pub trait Feature {
    /// Never Clone (L1). Its fields are private to the feature's crate (A7).
    type State: AtLock;
    type Msg: Message;
    /// What the feature tells its parent (A6).
    type Out: Message;
    /// Why a message is refused before `update` sees it (§2.2, §10).
    type Refusal: Refused;

    /// The state at a build of the lock scope, from what the last build
    /// carried for this feature (`Carried`, section 05 §7.3).
    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (Self::State, Effects<Self::Msg, Self::Out>);

    /// One message: the state changes, effects come back.
    fn update(state: &mut Self::State, msg: Self::Msg, cx: &Ctx<'_>) -> Effects<Self::Msg, Self::Out>;

    /// What every feature is told (§2.4). The default does nothing with any
    /// notice (A47): at `Left` nothing is dropped, and the runtime's
    /// `AtLock::hide` after `Hide` takes what was shown off the screen and
    /// keeps it until a lock (A13). A feature overrides it only where it acts.
    fn notice(state: &mut Self::State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Self::Msg, Self::Out> { .. }

    /// Which of the kernel's own refusals `msg` takes: not in Practice, not
    /// while busy, or neither (A26, A32). The default takes every message;
    /// `lint-layers`' ALLOW counts the features that do not say it.
    fn allow(msg: &Self::Msg) -> Allow { Allow::ALWAYS }

    /// Whether the feature waits now on what it began (A26); read only for a
    /// message `allow` marks not while busy. A step flow is busy while `running`.
    fn busy(state: &Self::State) -> bool { false }

    /// Whether `msg` is refused now for the feature's own reasons. Called by
    /// `route` before `update`, and by `present` to draw the control that
    /// would send it, each after the kernel's own refusals (§2.2).
    fn refuses(state: &Self::State, msg: &Self::Msg, view: &View<'_>) -> Option<Self::Refusal>;

    /// At a lock, after the seal and before `at_lock`: put what the next
    /// build's `start` needs into the carry (section 05, §7.2). Most features
    /// carry nothing.
    fn carry(state: &mut Self::State, into: &mut Carried) {}
}
```

The top states (the three owners of §7, the app composite and the root's `Outside`, which in
the Starter is its own composite) have `Out = Top` (section 05, §1.1): a lock, an end or a
broadcast is an out routed up, which the runtime handles.

A feature is named by a type: an empty enum whose `State` is the feature's state, or, for a
step flow, the flow's own state type, which gets `Feature` from the kernel (§9).

### 2.2 One gate for update and drawing

```rust
/// How a composite or root passes a message to a child.
pub fn route<F: Feature>(state: &mut F::State, msg: F::Msg, cx: &Ctx<'_>) -> Effects<F::Msg, F::Out>;
```

`route` asks the kernel's own refusal first (`withheld`: `Withheld::Practice` where `allow` marks
the message not in Practice and the mode is Practice, `Withheld::Busy` where it marks it not while
busy and `busy` says so, each worded by one line of the kernel's), then `F::refuses`; a refused
message gives one `Fx::Refused` (the refusal, whose words
stand at the foot of the card, page or sheet pressed until the next press, section 04 §12.6.2) and
nothing else; otherwise it calls `F::update`.

- **Rule A9.** A message reaches a feature's `update` only through `route`, so `update` is never
  given a message `refuses` refuses and does not check again. Held by `lint-layers`' module rule:
  outside the kernel, only the feature's own crate names its `update` (its tests included).
- **Rule A10.** `present` asks `refuses` for each control it offers and draws a refused one dimmed
  (or, where the refusal says `Drawn::AsUsual`, as usual: an eye or a Show button whose press
  gives the refusal, its reason at the foot, section 04 §12.6.2). A control drawn enabled is never refused, and one refused is never drawn
  enabled, since both read one function. Held by the signature (`refuses` takes `&View`, which
  `present` has) and by an update test of each refusal (section 07).
- `refuses` decides from state, the message and `View` only. A message that is an answer (an
  ask's, a change's, a job's) or a laid fact (section 04, §7.3) is never refused: `refuses`
  matches presses alone.

### 2.3 What a lock wipes

```rust
pub trait AtLock {
    /// What this state holds now; read by the runtime for the clean
    /// marker (`Order::Clean`), handing a stick out, the idle lock and the
    /// Lock sheet.
    fn holds(&self) -> Holds;
    /// Take every secret on show off the screen, keeping what was typed:
    /// at Lock pressed (even while a seal waits), at the idle warning, and
    /// at every step change of a flow (§9).
    fn hide(&mut self);
    /// A stick arrived: every passphrase field this state holds empties
    /// (`docs/KEYS.md` §2). The runtime calls it on every top state before
    /// the notice; required, so a hand-written impl that holds a field
    /// forwards it and one that holds none says so.
    fn stick_arrived(&mut self);
    /// Wipe what a lock wipes. Called after the seal and the carry, before
    /// the scope's states are dropped (section 05, §7.2).
    fn at_lock(&mut self);
    /// Add the names of the files this state holds for something under way
    /// (a file in a backup). Reads names and keeps none past the call, apart
    /// from the clearing of a lock; holds none by default. The runtime
    /// collects it into `Facts::held_files` after each event, and the
    /// stick visit reads that.
    fn held_files(&self, _into: &mut HeldFiles) {}
    /// Say what this state knows of the backups under way: a seed whose copy
    /// is checked, a wallet left part way. Public values only; says nothing by
    /// default. Collected into `Facts::backups` as `held_files` is, for the
    /// screens that cannot read the backups (a key's details, the Lock sheet,
    /// Remove every key).
    fn backups(&self, _into: &mut Backups) {}
    /// What a change of mode the person chose would lose that a plain lock
    /// carries (a backup under way); none by default. The derive, `Option`,
    /// `Vec`, arrays, tuples and `Flow` (through `StepFlow::lost_by_move_in`)
    /// forward it; the runtime collects it into `Facts::lost_by_move` with
    /// `holds`, and that change's Lock sheet names it (§7.4).
    fn lost_by_move(&self) -> Losses { Losses::NONE }
}

pub struct Holds {
    pub kept: bool,     // a key store or an open vault holds material
    pub typed: bool,    // a secret on its way: typed, rolled, scanned, shown
    pub session: bool,  // something a lock loses that is not secret
    /// A lock would lose these; the Lock sheet names each and asks first.
    pub asks_first: Losses,
    /// The idle timer's lock would lose this for good: the idle lock holds off while set.
    pub holds_idle_off: bool,
}

/// What a lock or a Cancel would lose: a name ("<feature>.<what>") and the words for it, which the
/// feature gives where it declares the loss (`Loss::new(name, |s| s.<string>)`). The Cancel dialog
/// and the Lock sheet draw those words; no sheet matches a loss by its name.
#[derive(Clone, Copy, Eq)] pub struct Loss { /* name, words */ }

/// Every loss a state or a scope holds, each once (merging two keeps both).
#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub struct Losses { /* up to eight */ }
```

**Decision: `AtLock` has `holds`, `hide` and `at_lock`.** Reason: `main`'s clean state, idle lock,
stick hold and Lock sheet all read `holds`, and its one list of secrets on show (called at Lock
and at the idle warning) is `hide`; a lock that drops the scope still needs both, before the
seal. Turned down: `at_lock` alone, as section 01 sketches, which leaves the runtime no way to
know a typed secret is held.

- **Rule A11.** `AtLock` is derived on a struct. Every field carries one mark, each taking the
  field type's own `AtLock` (a child's state, or a leaf the kernel provides): `holds` reads
  it, `hide` and `at_lock` reach it. The marks say what the field is, and the derive treats the
  first four alike:
  `#[lock(kept)]` (a key store or an open vault holds material), `#[lock(typed)]` (a secret on its
  way: typed, rolled, scanned, shown), `#[lock(session)]` (something a lock loses that is not
  secret) and `#[lock(shown)]` (a secret on show that `hide` takes off the screen). Which
  `Holds` flag a field sets is its type's `holds`, not the mark, so the mark is for the reader and
  for review. `#[lock(public)]` is the only mark the derive reads: the field is left alone (kept
  until the scope drops) and its type must be `Public`; any secret the person typed, and any
  key material (read from a vault or a stick or not), is never `public`; non-secret facts read from
  a vault or a stick, such as names and identifiers, may be. A field with no mark, a mark that is none of these, or a `public` mark
  on a type that is not `Public` fails to compile, with the field named. A state that is an enum
  (a step flow's step, §9) writes its impl by hand and its update test covers `holds`; a struct
  whose rule cannot be one mark per field is named, with why, in `lint-layers`'s
  `HAND_WRITTEN_AT_LOCK`; `#[derive(AtLock)]` on an enum is a compile error. Held by the derive, the compiler and that lint. This carries `main`'s
  listing rule (a new field does not compile until its lock is said) into every state.
- **Rule A12.** After `at_lock`, `holds()` is all false. The runtime asserts it in debug builds;
  an update test of each feature holding a secret covers it.

### 2.4 Notices

```rust
pub enum Notice<'a> {
    /// None of this feature's pages is shown any more: a press elsewhere,
    /// Back, Home, a sheet's Cancel. Take what was shown off the screen; keep what was typed or
    /// made until a lock (A13).
    Left,
    /// Take secrets off the screen now (`AtLock::hide` is called after).
    Hide,
    /// A key, wallet, file or vault came, went or changed (§7.2).
    Shared(&'a shared::Changed),
    /// A fact in `View::facts` changed: sticks, display, cameras, time, downloads, the Starter's system facts.
    Facts(FactsChanged),
    /// A lock stopped at the seal and the scope runs on (05 §7.2 step 3).
    LockStopped,
}
pub enum FactsChanged { Sticks, Display, Cameras, Time, Downloads, System }
```

- **Rule A13.** A screen left takes its secrets off the screen and keeps them in the session until
  a lock (F347), however it was left: the root's navigation sends `Notice::Left` to the area whose
  page was left, which tells each of its features (the device composite's `Msg::page_left` is the
  one rule for every area's page; only the menu pages that hold nothing, Home, the Tools catalog
  and the Check menu, send nothing; the keys area is told which page, and tells Add a key only when
  its own page, Entry, was left, since Entry opened from another keys page was begun for it). The
  area then sends `Notice::Hide`, the one place what the page showed comes off the screen (a
  flow's runner also hides at `Left`); at `Left` a feature only drops what is no secret and waits
  on the page: an ask out (a reveal's, so a late answer opens nothing), a read, a search with no
  end. A flow left keeps
  everything it was given, its passphrase fields included, and Resume finds the flow as it was, a flow on the runner's own moves at the first step not done (§9.2, F359). A secret
  goes before a lock only when the person discards it: Cancel or Discard on a flow, Back from its
  first step, Clear, Make again, Remove a key. Held by the runner (at `Notice::Left` it only hides;
  it calls `StepFlow::discard`, which has no default, at a cancel and a Back that leaves), by the
  device-product journeys that leave a page and come back (`new_vault.rs`, `add_key_entry.rs`,
  `kept_until_lock.rs`, `sweep_left.rs`: nothing drawn while away, kept on return) and by the leak flows (nothing live after a lock).

## 3. Messages and handles

### 3.1 Message and Public

```rust
/// Every message type. Derived.
pub trait Message: Send + 'static {
    /// The variant's path, such as "create.Forward"; always logged.
    fn kind(&self) -> &'static str;
    /// The message whole, when its variant is Public; `None` when withheld.
    fn public(&self) -> Option<&dyn core::fmt::Debug>;
}

/// Holds no secret: may be logged, replayed, cloned and kept in a reply's
/// context. Sealed (§3.2).
pub trait Public: Clone + core::fmt::Debug + Send + 'static + __private::Sealed {}
```

`#[derive(Message)]` on an enum makes every variant public unless it is marked `#[withheld]`; a
variant not so marked whose fields are not all `Public` fails to compile. A withheld variant logs
its kind alone. `#[derive(Public)]` on a type requires every field to be `Public`. The attribute is
the only mark of a withheld variant: the kernel has no `Withheld` type.

```rust
/// The out of a part (section 09 §4.3), which tells its owner nothing: `Effects<Msg, Never>`.
pub enum Never {}
impl Message for Never { /* no variant to log */ }
```

- **Rule A14.** Only the derive implements `Public` and `__private::Sealed`. `lint-secrets` refuses a
  hand-written `impl Public` or `impl Sealed` outside the kernel, which writes the impls for
  `bool`, the integers, `char`, `Text`, `Fingerprint`, `Network`, `Txid`, `Sha256`, the handles,
  the port's kinds, ids and values (`AskId`, `StickId`, `EventKind`, `Anchor`, `Orientation`), the kernel's
  `Edits` and `Slot`, `Option`, `Box`, `Vec`, `VecDeque`, arrays, `&'static` references, `&'static str`
  and `&'static` slices of `Public`, and tuples of up to six. It also writes them for `()`, for
  `VaultId` (a number that tells open vaults apart), `StickMake`, the vault file's `Error` and the key
  file's `KeyFileError` (their `Debug` shows no bytes of a decrypted vault), `Argon2FileCost`, the
  keys' `Refusal`, the policy `Error` and `WalletPolicy` (public keys), the plan's `What`, `At` and
  `Tag`, and the forms' `Form`. The kernel's own types (`()`, `bool`, the integers, `char`) are its
  `public!` list; every type from a domain crate is its `public_domain!` list, the one explicit list
  a message, a refusal or a reply may carry without a mirror. Adding to it is a security-relevant
  edit: a type that wipes itself as it drops (`ZeroizeOnDrop`) does not compile there, and
  `lint-layers`' PUB refuses one that holds a type of `tools/secret-names.txt` (directly or through
  a type of its crate), derives or implements a wipe, or that it cannot find. `#[derive(Public)]` requires every field's type to be `Public`, and
  names the field that is not. No wiping secret type (`SecretText`, `Secret`, `Bytes`, `EntropyBytes`), no
  `faraday-keys` store and no part holding a typed passphrase is `Public`. Held by the compiler and
  `lint-secrets`. This makes M2 exact.
  **Open:** any crate may derive `Public`, and `Text` is `Public`, so a secret written into a
  `Text` field of a carried value still compiles; what carries across a lock is not yet held to a
  list of its own.

### 3.2 Why sealed by a lint

A Rust trait implemented by a derive in another crate cannot be sealed by visibility alone. The
derive names `faraday_kernel::__private::Sealed`, and `lint-secrets` refuses that path anywhere
but in derive output (it reads the source, which holds only `#[derive(Public)]`). Turned down:
an `unsafe trait Public`, which would put `unsafe` on every derive and grow U2's list.

### 3.3 Handles

```rust
#[derive(Public, Copy, PartialEq, Eq, Hash)] pub struct KeyId(u32);
#[derive(Public, Copy, PartialEq, Eq, Hash)] pub struct WalletId(u32);
#[derive(Public, Copy, PartialEq, Eq, Hash)] pub struct FileId(u32);
// VaultId is faraday-keys'; StickId is the port's.
```

**Decision: a handle is an id minted by the session and never reused within a build of the lock
scope, not an index.** A read through a handle whose thing is gone answers `None`, never another
thing. Reason: on `main` a wallet's leaving moved or ended every flow that held it by place
(`wallet_left`, inventory `features/wallets.md`); with ids, a feature holding a gone id learns of
it from `Notice::Shared` and ends or moves itself. Turned down: indices into the session's lists.
Held by the session's id counters (private) and an update test of the session.

## 4. Effects

### 4.1 One ordered list

```rust
#[must_use]
pub struct Effects<M, O>(Vec<Fx<M, O>>);

pub enum Fx<M, O> {
    /// To an adapter, no answer (section 02 §4.9).
    Order(port::Order),
    /// To an adapter, answered once (section 02 §2). A write is whole
    /// bytes in one ask, written whole or not at all (A34, §12).
    Ask(AskFor<M>),
    /// To a shared owner: the session, the vaults, the settings (§7).
    Change(ChangeFor<M>),
    /// Only an owner: the answer to a change it was given (§7.3).
    Done(ChangeId, shared::Done),
    /// To the worker pool (§8).
    Job(Job<M>),
    /// Ask the runtime to stop this feature's running job of this kind (§8.3).
    Stop(JobKind),
    /// A message to this same feature, handled before the next event.
    Then(M),
    /// To the parent (A6).
    Out(O),
    /// A short line the frame shows (a snackbar), typed (§10).
    Note(Note),
    /// What `route` gives for a refused press, and the step-flow runner for a refusal of
    /// `forward`: its words stand at the foot of the layer pressed until the next press
    /// (section 04, §12.6.2). Not built: a refused press gives a `Note` until it is.
    Refused(Note),
    /// To the runtime's motion store: where the view goes (section 04, §8.2).
    View(ViewOrder),
    /// The notes that name this key go, the one on show and the ones waiting; others stay.
    DropNotes(Fingerprint),
    /// What this state shows changed at a wall second and nothing else says so: the frame
    /// is drawn (section 05, §2.5).
    Shown,
}

impl<M: Message, O: Message> Effects<M, O> {
    pub fn none() -> Self;
    pub fn order(self, o: port::Order) -> Self;
    pub fn ask<R: port::Request + 'static, C: Public>(self, r: R, context: C, reply: fn(C, R::Answer) -> M) -> Self
        where R::Answer: 'static;
    pub fn change<R: shared::Change + 'static, C: Public>(self, r: R, context: C, reply: fn(C, R::Done) -> M) -> Self
        where R::Done: 'static;
    /// Only an owner: the answer to a change it was given (§7.3, A24).
    pub fn done(self, id: shared::ChangeId, done: shared::Done) -> Self;
    pub fn job(self, j: Job<M>) -> Self;
    /// Ask the runtime to stop this feature's running job of this kind (§8.3).
    pub fn stop(self, kind: JobKind) -> Self;
    pub fn then(self, m: M) -> Self;
    pub fn out(self, o: O) -> Self;
    pub fn note<W: Worded + Public>(self, n: W) -> Self;
    /// Withdraws the notes that name this key (`Worded::names_key`), the one on show and those
    /// waiting; every other note keeps its turn.
    pub fn drop_notes(self, key: Fingerprint) -> Self;
    pub fn view(self, v: ViewOrder) -> Self;
    pub fn shown(self) -> Self;
    /// A composite takes a child's effects into its own (§6).
    pub fn lift<N: Message, P: Message>(self, msg: fn(M) -> N, out: fn(O) -> Route<N, P>) -> Effects<N, P>;
    /// The runtime's only: the list, in the order it was made (section 05, §3).
    pub fn into_list(self) -> Vec<Fx<M, O>>;
}
```

**Decision: effects are one ordered list, not a vector per kind.** Reason: P18 carries the
effects of one update in the order it returned them, and a write followed by the order that
depends on it (the camera off after a scan's ask) keeps its order only in one list. Turned down:
section 01's sketch of four vectors, whose order across kinds is lost.

- **Rule A15.** An event and every message it causes (`Then`, a routed `Out`, the answer of a
  change served at once) are handled before the runtime takes the next event, in the order they
  were returned; a frame is drawn only after. Held by the runtime (section 05) and an update test
  of the runtime.
- No feature, composite or root names `Order::Exit`, `Order::Clean`, `Ask::Keep` or
  `Ask::Forget`: only the runtime emits them (section 05, R6). A lock or an end is a `Top` out.

### 4.2 Asks: `AskFor<M>` exactly

This answers section 02's question.

```rust
pub struct AskFor<M> {
    request: port::Ask,
    /// Built only by `new` and `map`; holds a Public context and fn pointers.
    reply: Box<dyn FnOnce(port::Answer) -> (M, Fault) + Send>,
}

impl<M: Message> AskFor<M> {
    pub fn new<R: port::Request + 'static, C: Public>(request: R, context: C, reply: fn(C, R::Answer) -> M) -> Self
        where R::Answer: 'static;
    pub fn map<N: Message>(self, f: fn(M) -> N) -> AskFor<N>;
    /// The runtime's only: the request to carry and the reply to keep.
    pub fn into_parts(self) -> (port::Ask, Reply<M>);
}
pub enum Fault { None, WrongKind }  // P9: the runtime notes WrongKind
```

`new` builds the box from `context` and `reply`: it calls `R::take` on the answer and, on the
wrong kind, `R::fault()`. `map` wraps it with one more `fn`. Two `fn` pointers cannot be one
`fn`, so the chain is erased into the box; what it captures is the `Public` context and `fn`
pointers alone, which is what P8 asks. The box is `'static`, so `new` asks `R: 'static` and
`R::Answer: 'static`; `ChangeFor::new` (§7.3) asks the same of the change and its `R::Done`.

- **Rule A16.** No feature, composite or root builds an `AskFor` or a `ChangeFor` but through
  `new` and `map`, and only the runtime opens an effect: `AskFor::into_parts`,
  `ChangeFor::into_parts`, `Job::into_parts` and `Effects::into_list`. Held by the private fields
  and by the application, adapter and root directories' `clippy.toml` (`disallowed-methods` on the
  four, the app set of 09 §1.4). P8 then holds:
  nothing a request waits on keeps a secret.

### 4.3 Jobs: `Job<M>`

```rust
pub struct Job<M> {
    kind: JobKind,
    quiet: bool,   // runs without a busy line (main's VaultMeasure, KefTime)
    heavy: bool,   // the heavy lane (section 05, §5.1)
    seal: bool,    // runs to its end at a lock (section 05, §7.2)
    run: Box<dyn FnOnce(&Compute) -> M + Send>,
}
/// A job as the runtime opens it for the pool.
pub struct JobParts<M> { pub kind: JobKind, pub quiet: bool, pub heavy: bool, pub seal: bool,
                         pub run: Box<dyn FnOnce(&Compute) -> M + Send> }

impl<M: Message> Job<M> {
    /// The input is moved in, a secret included; `work` is a function.
    pub fn new<I: Send + 'static>(kind: JobKind, input: I, work: fn(I, &Compute) -> M) -> Self;
    pub fn quiet(self) -> Self;
    /// The heavy lane, for work that asks Argon2id for memory (section 05, §5.1).
    /// Only the shared owners' crates call it.
    pub fn heavy(self) -> Self;
    /// A seal: it runs to its end at a lock. Only the vault owner's crate calls it.
    pub fn seal(self) -> Self;
    pub fn map<N: Message>(self, f: fn(M) -> N) -> Job<N>;
    /// The runtime's only (A16).
    pub fn into_parts(self) -> JobParts<M>;
}

/// "<feature>.<job>", a constant of the feature's crate.
#[derive(Public, Copy, PartialEq, Eq)] pub struct JobKind(pub &'static str);
```

A job's input may hold a secret (a vault's passphrase, a PSBT, a MuSig2 round's secret nonces);
it is moved in and either dropped on the worker or moved back in the answer (K-3, §8.2 of
section 01). `faraday-keys`' job types (`SignJob`, `StretchJob`, `SealJob`) are such inputs: the
key material stays in its types, masters behind the `Arc` the key store already shares.
`heavy` and `seal` are in the application directories' `clippy.toml` (`disallowed-methods`),
allowed in the owners' crates, as A35's builders are.

### 4.4 Notes

```rust
pub struct Note(Box<dyn Worded>);
impl Note { pub fn new<W: Worded + Public>(w: W) -> Self; }
```

A note is a typed value the frame's snackbar words when it is drawn (§10). It is how a written
file or a removed key tells the person; a refused press's note goes in `Fx::Refused` instead and
stands at the foot of the layer pressed (section 04, §12.6.2). It is the only text-like effect: an update
forms no text (A30). `lift` keeps every note, and the runtime takes each at the top into its note
queue, which puts one up at a time (section 04, §10).

## 5. Ctx and View

This answers section 01's question, field by field.

```rust
/// What `refuses`, `update` and `present` read. Shared borrows only; no
/// Compute and no wording (`present` gets the wording in `Show`, section 04 §3).
pub struct View<'a> {
    pub session: &'a dyn session::Read,     // kernel trait (§7.2), the session owner's state
    pub vaults: &'a dyn vaults::Read,       // kernel trait (§7.2), the vault composite's state
    pub settings: &'a Settings,             // kernel type (§7.2), the settings owner's state
    pub facts: &'a Facts,                   // kernel type, kept by the runtime from port facts
    pub mode: Mode,                         // kernel type, fixed for one build of the scope (§11)
    pub clock: Clock,                       // kernel type: the adapter's time and the person's offset
    pub running: &'a [Running],             // kernel type: jobs on the pool now, for busy lines
    pub started: Started,                   // how this build of the scope began (section 05, §7.5)
}

pub enum Started { Power, Lock, Rebuilt, Moved }   // Rebuilt: in process after a failed keep (section 05, §7.6);
                                                   // Moved: after an empty session's move (§7.4)

/// What `update` reads: the view, the token for costly work, and a completed hold's press.
pub struct Ctx<'a> {
    pub view: View<'a>,
    pub compute: &'a Compute,               // faraday-crypto's; minted by the runtime (R2)
    pub hold: HoldLent<'a>,                 // `Ctx::hold()`: the `HoldDone` of the press a hold
                                            // held to its end sent, once; none for any other (05 R21a)
}

pub struct Facts {
    pub display: port::Display,
    pub medium: port::Medium,
    pub abilities: port::Abilities,
    pub machine: port::Machine,
    pub root_read_only: Option<bool>,
    pub sticks: Sticks,                     // attached, listed (port::StickInfo), boot medium, problems
    pub cameras: Vec<port::CameraInfo>,
    pub downloads: Option<Downloads>,       // port::HostFact::Downloads, latest
    pub entropy_source: Option<port::EntropySource>,
    pub selftest: SelfTest,                 // Passed | Failed(check) | NotRun
    pub clean: bool,                        // the runtime's clean marker (section 05, R14)
    pub holds: Holds,                       // every top state's holds(), merged after each event (§2.3)
    pub held_files: HeldFiles,              // the files held for something under way (§2.3)
    pub backups: Backups,                   // what the backups under way say of their seeds and wallets (§2.3)
    pub flow_shown: bool,                   // the last frame drew a step flow (section 05, §1.1)
    pub hiding: bool,                       // a hide of real risk stands: a capture device held, the idle warning's mask, or a lock under way (section 05, `Top::Hiding`)
    pub system: SystemFacts,                // the Starter's system facts, latest of each (port::SystemFact but WriteProgress)
}

pub struct Clock { pub now_ms: u64, pub unix_secs: u64, pub offset_secs: i64, pub set: bool, pub last_input_ms: u64, pub prev_key_ms: u64 }
pub struct Running { pub kind: JobKind, pub began_ms: u64, pub done: u32, pub of: u32 }
pub struct Sticks { pub attached: bool, pub listed: Vec<port::StickInfo>, pub boot_medium: Option<port::BootMedium>,
                    pub problems: Vec<(port::StickId, bool)> }   // a stick the backup flow cannot use; read-only
pub struct Downloads { pub dir: Text, pub files: Vec<(Text, u64)> }   // name and size
pub struct SystemFacts {                      // one field per fact, the latest of each
    pub computer: Option<port::Computer>, pub disks: Vec<port::Disk>, pub no_writer: bool,
    pub installed: Option<port::Installed>, pub dev_image: Option<port::DevImage>,
    pub images_wanted: Vec<Text>, pub concerns: Vec<port::Concern>,
    pub other_encryption: Option<Text>, pub boot_entry: Option<bool>,
}
```

`Facts` holds the latest value of each fact that is a state of the world, the Starter's system
facts included; the runtime replaces a field as its port fact arrives and sends `Notice::Facts`.
Facts that are a stream (input devices and the device check's `DevicesFact`, camera frames and
codes, a write's progress) are not in `Facts`: the root maps each to a message for the feature
that handles it (section 06). `Clock::last_input_ms` is the adapter's time of the person's last
input, kept by the runtime; `Clock::prev_key_ms` is the time of the key before the one being
handled, every key the runtime received counted whoever took it (06 §7's quiet Enter).

- **Rule A17.** `Abilities` reach a feature as `view.facts.abilities`. A feature offers a control
  only where its effect is carried (a Paste only with `clipboard`), through `refuses` (A10), and
  handles the `Unsupported` answer as any failure (P22). This answers section 02's question.
- **Rule A18.** `View` has no `Compute` and no `&mut`, and `Ctx` adds only `Compute`. A read the
  shared traits give is cheap; a costly derivation (an address list, a merged share pool) is
  worked out in `update` or a job and kept in state (`Derived`, section 04 §13). Held by the
  compiler and `costs-lint` (V2).
- **Rule A19.** The part of the model outside the lock scope (the Starter's settings owner and its
  own composite) is lent the empty session and empty vaults (`shared::Empty`, the kernel's one
  value that implements `session::Read` and `vaults::Read` and holds no key, wallet or vault)
  whether or not the scope is built (section 05, R26), so every feature has the same
  `View` and none of the Starter's own reads Faraday Demo's keys. Held by the types and the
  runtime's dispatch.

**Decision: `Ctx` is `View` plus `Compute`.** Reason: `refuses` and `present` read the same
facts `update` does, and one struct makes that a type. Turned down: a separate `Ctx` of its own
fields, which lets the gate and the drawing read different things.

**Decision: randomness is drawn by a change to the session, not through `Ctx`.** A draw consumes
the session's pool and may have to wait for the seed (F102 on `main`): `session::Draw { what, n }`
is answered with the bytes or `NoRandomness` after the wait. New key's This device asks
`session::DrawDevice` instead, answered as a draw is: one pooled answer as it is, or hashed with
the person's own as `docs/OWN-RANDOMNESS.md` §2.3's "faraday device own", never as a `Draw`'s
"faraday fresh". Reason: a shared borrow cannot wait or consume, and an update test gives the
bytes as the answer. Turned down: a randomness handle in `Ctx` with interior mutability, which
would be the one write through `&Ctx` and could not wait.

## 6. Composites and routing

A composite is a feature whose state holds its children's states (A6). Its `Msg` has one variant
per child carrying the child's `Msg`; its `update` routes each to the child with `route` and lifts
the child's effects.

```rust
pub enum Route<M, O> {
    /// A message to this composite: usually another child's, wrapped.
    To(M),
    /// Up to this composite's parent.
    Up(O),
    /// Nothing; the out is answered by doing nothing here.
    Drop,
}
```

`lift(msg, out)` maps every `Ask`, `Change` and `Job` with `msg` (the child's variant
constructor, a `fn`), keeps every `Order`, `Note`, `View` and `Stop`, turns each `Then(m)` into
`Then(msg(m))`, and each `Out(o)` into `Then(n)` for `Route::To(n)` or `Out(p)` for
`Route::Up(p)`, in place. So a child's out reaches its sibling as a queued message to the
composite, handled before the next event (A15).

- **Rule A20.** A composite never calls a sibling's `update` inside a child's dispatch: it routes
  by `Route::To`. Each `update` is then one step, its effects one list, and an update test of one
  feature sees every out it makes. Held by A9 (only `route` reaches `update`) and the module rule.
- **Rule A21.** A composite forwards every `Notice` to each child in the order it holds them,
  its `start` lifts every child's start effects in that same order (a child's `Out::Open`,
  `Follow` and change at start, §7.4, reach the runtime as section 05 §7.5 step 4 says), and its
  `AtLock` is the derive over its children's states (each `#[lock(...)]` field a child).
  Held by A11 and an update test of each composite's start.
  **Open:** the device composite lifts the start effects of Home, Power, Devices, the wallets area
  and the signing area; it keeps only the state of the keys, checks, tools and files areas, the scan
  feature and the guide sheet and drops what their `start` tells. The wallets area lifts those of
  the backup flow, Make a new wallet and Restore and drops the other children's (wallets, seeds,
  public files, core import, addresses, check, silent, back up, backups list, spend from a
  backup); the signing area lifts Spend's and drops Decode's and Messages'. So a carried item
  that one of these dropped children took in again at start would lose its `Follow` and `Out::Open`;
  Make a new wallet's, Restore's and Spend's do not.

A product builds its own `frame_model`: a destination's press names the app's page, owner pages
included, which one composite shared by two apps cannot serve; the composite gives only its frame
sheets (`frame::sheets`). What the bar shows of a
child (Home's typed words) reaches the product as that child's out, which the product keeps in its
own state (S13); the product reads no child's state.

### 6.1 Worked example: Make a new wallet, then Back up

Inventory `features/create-wallet.md` and `features/wallet-backup.md`: Continue on Check marks the
wallet checked and starts Back up of it (unless money is being moved); Move the money opens Spend
from a backup. Both live under the wallets composite.

```rust
// The wallets composite (role = "composite").
pub enum Msg { Create(create::Msg), Backup(backup::Msg), SpendBackup(spend_backup::Msg) }
pub enum Out { Open(Page), Leave(Ending), Scan(ScanFor) }

fn update(s: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match msg {
        Msg::Create(m) => route::<create::MakeWallet>(&mut s.create, m, cx).lift(Msg::Create, from_create),
        Msg::Backup(m) => route::<backup::BackUp>(&mut s.backup, m, cx).lift(Msg::Backup, from_backup),
        Msg::SpendBackup(m) => route::<spend_backup::SpendBackup>(&mut s.spend_backup, m, cx)
            .lift(Msg::SpendBackup, from_spend_backup),
    }
}

fn from_create(o: create::Out) -> Route<Msg, Out> {
    match o {
        create::Out::Checked { wallet } => Route::To(Msg::Backup(FlowMsg::Own(
            backup::Own::Begin { wallet, from: backup::From::Create }))),
        create::Out::MoveMoney { from } => Route::To(Msg::SpendBackup(FlowMsg::Own(
            spend_backup::Own::Begin { from }))),
        create::Out::Scan(purpose) => Route::Up(Out::Scan(purpose)),
        create::Out::Leave(e) => Route::Up(Out::Leave(e)),
    }
}
// create::Out::MoveMoney { from: WalletId } and spend_backup::Own::Begin { from: WalletId }:
// the wallet the money is moved from. backup::From names where Back up was begun: Create (the
// wallet just made), Wallet (a wallet's page or the Backups list) and Vault (a vault's contents);
// a variant is added with the entry that begins Back up from elsewhere (inventory
// features/wallet-backup.md).
```

`backup::Own::Begin` answers with `Out::Open(Page::Backup)` among its effects, which the
composite sends up and the root's navigation shows. Create never names Back up's types (A5); the
composite is the one place the hand-over is written, and its test is one routing test.

- Built: Back up's checklist (`faraday-backup`): `Own::Begin` reads the wallet's shape from the
  session (its seeds by the fingerprints of its keys, which a key with words or a known set
  places, the quorum, whether its description splits) and starts from the plan's defaults and the
  keys' sets; Make the checklist is refused for a seed kept nowhere or a vault with no seed; each
  item opens only once every item before it is done (the one after an undone item names it and
  takes no press); the templates and the envelopes are done by their own press, any other item
  is left only when done, and an item is addressed by what it is, so a press from before a key
  went marks no other item; a key that goes closes the open item; a checklist of no backup is
  refused and never finishes; a key that has a Seed XOR set takes new parts while the plan Back up read
  at its start can keep the set as one more old set (four a seed, and only a set whose parts the
  plan places is kept), and is refused at the press that starts the split past that; a set made
  that arrives anyway past it is dropped with the toast, and the first set of a key joins the plan; the shape carries the stated quorum and ways to spend, the shares of a key
  loaded without words, and the text-file reading of a held silent payments wallet; once the
  checklist is made each item is a step of its own (`Step::Item`) and Your choices lists them
  as rows with their state (Done, After the item it waits on, To do), a waiting one refused
  before it is pressed (`row_refusal`), and Change the plan stands under the checklist's rows;
  a backup under way is held until the lock (`holds().session`), and a lock or the wallet going ends it.
- Built: the codex32 item (`faraday-backup`, `codex32/`): a key with a codex32 set places its
  strings on paper at the start; the item lists the strings placed (checked, skipped or not
  checked) and opens one to type back; a string is checked only at its full length (box for box
  against a string made here, else its checksum and its threshold, identifier and index), a
  scanned copy counts only when it equals a string made here, strings typed back count once they
  rebuild the key (`faraday-keys`) and a share is never proved by the secret (`prove`), Skip asks
  once and skips on the second press, and the item is done when every string placed is checked or
  skipped; the strings made and typed back are `SecretText`, held as typed (`holds().typed`) and
  wiped at a lock; the stick names of a string and its Codex32QR (`stick_names`) and the rules of
  rotating a set and of the next free index are exported.
- Built: the codex32 item's set actions: **Add a share** and **Replace** take the next index the
  set has not used nor marked destroyed (`next_index`) or the one replaced, **Rotate the set**
  marks each old string held, lost or exposed and counts those out of reach (`rotation`: from the
  threshold of strings on, rotating is not enough), and the held strings are marked destroyed;
  the string made shows through the reveal part (one `Reveal` for the item's strings, keyed by
  seed and string, drawn by `faraday_present::reveal::block`, its Codex32QR by `qr_block`) only
  after the ask `Out::Reveal(gate)` its **Show** minted is answered (`Own::Revealed`), and only
  while that string is the one at hand (another string or the list opened, or the strings made
  again, closes it), and **Scan my copy** asks for `ScanFor::Text` on a string made
  here of 48 characters alone (the Codex32QR's); a string shown is put away when another item is
  opened. The set's actions are drawn for a split set alone (a threshold of 2 or more); with no
  vault open they and their Make are drawn refused (`Refusal::SetNeedsVault`, Rule A10), as the
  plan a vault keeps is the one record of the new strings' index and identifier, and beneath the
  gate none starts or makes anything; the Make press is refused in Practice (`Refusal::Practice`),
  where beneath the gate it makes no share and asks no draw. The strings and the new identifier
  are typed into the item's own field, its keys by the field's route (`Press::StringKey`,
  04 §12.6.7), offered and private; a string at an index the key's set facts mark destroyed is
  neither taken nor counted (`Differs::Destroyed`).
- Built: the codex32 item's Make press: **Make share E** takes the strings typed in (a held
  string typed whole, its checksum and header holding), refuses before the threshold of them
  (`Note::TypeMore`) and strings that do not rebuild the key (`Note::NotThisSeed`), derives the
  share at the index asked through `faraday-keys` (`codex32_derive`) and joins it to the plan's
  form; **Make the new set** takes the threshold and strings chosen (2 to 9, up to 31) and a
  new identifier of four characters (the old set's and any rotated away refused), asks for the
  draw (`codex32_random_len`) as the session's `Draw` change under a ticket the item keeps (a lock,
  the page left or the item closed drops it, and Make pressed again asks anew) and splits the seed
  with the answer to the ticket last asked, `Own::SetDrawn` (an earlier ticket's answer, no
  randomness or a draw too short makes nothing and leaves the old set whole), the new set becoming
  the plan's set for the seed and replacing the item's strings; a share or a set made is saved to
  the vault with the plan, after the checklist's first save where that has not come back yet;
  the string shown has the **Codex32QR** chip at 48 characters, drawn after
  the device check cleared the string, as the QR copy grid with its Blocks and Rows and the
  squares the sheet prints grey.
- Built: the backup board (the part `faraday-board`, over a host whose plan it is, `act::Host`; its model
  `faraday_present::board`, drawn by the kit's board organism): Back up's plan stage
  shows the places with their paper and sticks, the vaults on a stick, the watch-only software and the
  list of what can be placed, read-only until Customize backup, the ready plans first; drawn as
  DESIGN §4.17 has it: three nested boxes in the roles of their kinds (the place with its header
  band, stripe and outlined tags, the stick box, the vault box under its solid band), the places
  in as many columns as a wide window holds with a place's boxes side by side, **+ stick** and
  **+ place** dashed, a chip's glyph (fingerprint, passphrase, lock) and its warning, link
  (a vault kept at more than one place) and lock (a chip placed in a vault) marks, the plan's three checks and warnings under the board, on a wide window the list at the right of the places in the pane the step-flow template gives a full-width step (`pane_beside_work`, `Ui::set_pane_beside`), and in the narrow
  column the list behind **Add**. Its rules and
  refusals are `main`'s: the zones' `takes`, the last form of a chip staying on, the places' limit of
  one a key, the empty sticks, the vault (its x, its Take off, its keeps-a-copy-of-the-plan checkbox)
  and the place that ask first, the questions after a drop
  (nearer a spend, sees the balance) and after partial descriptions, the menus (Add, Move, Copy, Take
  off) and the Krux row for a 12- or 24-word English seed held here before the lock, a codex32 set's
  warnings (a threshold of 1 stays refused); the board's state is held until the lock and a lock
  leaves nothing of it. A press on a drawn chip, its x, its dots and its forms, and on a box, are the
  board's presses (`Press::Board`). A place's name is typed while a vault is open (before the lock):
  a press on the name opens the text field under the place's header (`Press::Rename`, the field
  `faraday-text-field`'s, its keys the page's own route `Press::NameKey`), Enter keeps the name into
  the card and the plan's names (saved with the plan), Escape drops it, any other board press keeps
  it; with no vault open the name is no control and reads "Place n".
- **Open:** the codex32 item's: `Own::StringsMade` has no sender; the refusal past a flow's lock of
  Add a share, Replace, Rotate the set and Make (`main`'s `c32_lock_refusal` reads the rule live and key-wide: the
  backup's locked flow, or any made, not done flow of any wallet holding the seed; the board's
  `PastLock` flag is this backup's alone, and the code reads it but it is no claim of that rule);
  the "how many strings are there" stepper of a set
  with unknown strings (`main`'s `c32_exist`, with its past-lock refusal and the note of more
  unknown strings); the session's record of a set or a share made (its facts and the strings
  kept: until it is built the set's actions need a vault open), the dating of strings in the Backups record, and the composite's carrying
  of the reveal's answer to the item (the composite has no message for it yet; a scan's text
  reaches the item as the wallets area's `Own::StringScanned`).
- **Built:** a seed's Krux code item (`faraday-backup` `kef`, `docs/KEF.md` §15.1 on `main`): its row reads
  Not made, then Not checked; its card asks the passphrase twice (the pass-field part, `KefMake`), and the
  container's Continue, which Enter presses, reads Make the code: a draw for the IV and the count's change,
  then `SealKef` from the seed's key (`SealFrom::Key`, `KefId::WordsFingerprint`, Krux's default version
  and rounds), so the words never leave the key store; the picture and `.kef` file go to the Outbox through
  `PutOutboxPairBeside` with no hold, as the Krux tool's do (`faraday_present::kef_code`: the picture,
  the pair, the toast, the Code card's lines, the copy grid); **Check my code** asks the passphrase once
  more, Continue reads Check and sends `CheckKef` (yes or no from the key store; another seed's code says
  so); on Paper the drawn copy is scanned (**Scan my copy**, `ScanFor::CheckCopy`, its text back as the wallets
  area hands every scan to the backup, `Own::StringScanned`, taken by the open Krux code item: a copy that
  reads as the code's very bytes marks it, anything else reads Not this code; nothing scanned is loaded) or the code comes off Paper (**Not on
  Paper**, `faraday_plan::kef_not_on_paper`, refused past the lock); the item is done once its code is
  checked and, on Paper, its copy scanned; **Make another** forgets the code made here (its files stay
  in the Outbox). Make the code with a stick in, or with the passphrases not typed alike, and Check with
  its field empty or a stick in, are refused by the Continue with the reason at the container's foot
  (`Refusal::Kef…`); what a job answered (no random bytes, the seal held or refused, a copy that is not
  this code) is a caution line on the card, and a check that fails or opens another seed a refused line
  under its field. The passphrases are wiped once sealed or checked, and by Skip, Back, the item closed,
  a stick, leaving the page (a seal or open under way is stopped) and a lock; a late answer is dropped.
- **Built:** with no camera listed (`facts.cameras` empty) the drawn copy reads **Drawn copy: Not
  scanned**, no **Scan my copy** is offered and the item is done once its code is checked (`kef_mark`);
  on the quick paper backup (`docs/BACKUP-FLOW.md` §19) the item is its third card and **Not on Paper**
  is not offered there (**Make a backup plan** changes the plan).
- **Built:** the item's **Options** sheet, before the code is made: the version, the rounds and the id
  (`faraday_present::kef_options`, whose rules the Krux tool shares); and in Practice the scanner offers
  the code made as its sample (`ScanFor::CheckKef`).
- **Open:** the Krux code item's: the Backups record of the code (its two file names and status) and
  reading it back after the lock, so a code made here is kept only until the lock.
- **Built:** the copy items' bodies (`faraday-backup`, `copy.rs`; `docs/WALLETS.md` §13): Copy seed
  by hand and a passphrase on paper show the words with their numbers (or the passphrase) through
  the reveal part (`faraday_kernel::reveal::Reveal`, drawn by `faraday_present::reveal::block`,
  the kit's mask while shut) behind **Show the seed**, only once the ask `Out::Reveal(gate)` its
  press minted is answered (`Own::Revealed(reveal::Answer)`, which the wallets area makes from the
  device check's answer; the codex32 item's part takes the same answer and opens only on its
  own ask), copied once out of
  `faraday-keys` through its named reveal (`Reveal::CopyByHand`, `Reveal::Passphrase`) into a
  wiping text and dropped at Hide, at Check my copy, at a scan, when the item closes (left, another
  opened, or closed by a rebuild a key's arrival made), at the idle warning's hide and at a lock;
  the item's Continue reads **Check my copy** until it is done and opens the typed check of the
  copy-check part (`faraday-copy-check`): the words on the word grid, compared by
  `Keys::words_match` once the last is taken (a space or Enter), a copy that differs naming the
  first word that differs and keeping the words before it, a passphrase in the pass field compared
  whole at **Compare** or Enter (`Keys::passphrase_matches`) and wiped either way; only a match marks
  the item done, and Clear wipes what is typed. Where the plan copies the seed as a SeedQR in
  English words, the item draws its SeedQR block (`seedqr_blocks`): **Standard SeedQR** or
  **Compact SeedQR**, and, behind its own **Show the SeedQR** through the reveal part's QR grid
  (`faraday_present::reveal::qr_block`), made at that ask's answer through `Keys::seedqr_matrix`
  (`Reveal::SeedQr`) and kept in its guard, the ruled grid to copy by hand, its fixed squares in
  grey, gone as the words go; another word list reads that SeedQR is for English words only. The
  checks are `CopyForms::checks`: with a camera listed, a SeedQR copy is checked by **Scan my
  copy** (a scan for a copy, `ScanFor::CheckCopy`, which gives the code up as read: a Standard
  SeedQR's digits as text, a Compact SeedQR's entropy as its bytes, the wallets area's
  `ScannedCode` for Back up; every kind read goes to the comparison, and nothing is loaded, filed
  or offered: no read card and no way over, what is no SeedQR named "Not a SeedQR" on the item
  with Scan my copy still offered; read by the copy-check part's `copy_indices` and
  compared in the key store by `Keys::words_match`, naming the first word that differs and
  counting the scans without a match), else by its typed words; the item is done once every check
  the current plan's forms ask has matched, worked out again at every rebuild, so a SeedQR a
  changed plan adds is still to check. **Keep the words only**, on a SeedQR copy's
  item, turns the seed's SeedQR copies into words (`faraday_plan::keep_words`), the plan saved
  again (by the item's own change of the answers, as any change after the checklist): it stands on
  the card until three scans (`faraday_copy_check::MISSES`) have not matched, then at the step's
  foot in Continue's row (`ShowFlow::onward_beside`, a text button before Continue), and the map's
  chip reads the grid "SeedQR drawn in part" (`Answers::part`). A match where the plan keeps that
  form at one place dates that copy at once, and one at more than one place asks **Which copy was
  this?**, a button a place, the answer dating the place named: both are `NoteEdit::Check` of the
  plan the open vaults keep, dated by the person's day (`Settings::zone_min`) and left undated
  while the clock is not checked. **Show the descriptor**'s body is the descriptor row
  (`faraday_present::descriptor_row`, shared with Create and Restore) and Shown or Not shown; its
  press marks the item shown and opens the wallet's code sheet (`Out::Code`, `CodeOf::Descriptor`,
  `faraday-scan`'s code sheet) over the card. The copy check's word grid is the field a hardware
  key types into (`Press::CopyField`). The Templates item reads a
  fact "Print {n} from Faraday Starter: Blank templates" a kind (the words by word count and copy,
  codex32 by length and copy, the Krux code at 33 × 33); One envelope per place lists what each
  place holds, as the map names it.
- **Built:** the vault item's **Save into {vault}** (`faraday-backup` `vault.rs`, the vault owner's
  `BackupSave`, `faraday-vaults` `backup_save.rs`): each seed the plan puts in the vault, its
  passphrase with it or alone, each codex32 string, the wallet's description or its shares, and a
  copy of the plan, written in one press into the current open vault, a seed with a codex32 set or a BIP-85 origin asked
  about first, once in the backup (`faraday-present`'s `keep`, declared as `ShowFlow::keep_line`) (no plan vault is set up outside a wallet's flow, so none
  is chosen per item); a refusal is a toast that names the vault, and the item is done while the vault
  holds what the plan now asks (`vaults::vault_needs`), read again whenever a vault changes. The passphrase line of a single key with no passphrase and its
  **Add a passphrase**, which opens Create on the Keys card with the key in its slot and the
  passphrase's two fields open (`faraday-create` `slot_pass.rs`).
- **Built:** Write to sticks' foot, **Lock and write** (`faraday-backup` `lock.rs`), refused while
  any other item is to do, or a vault of the plan is not open or lacks something the plan puts there
  (`BackupLock`, asked of the vault owner first), or the plan keeps a codex32 string's or
  a Krux code's file on the stick of files (`Refusal::FileNotWritten`, at Make the checklist too), or a codex32
  string's file at a place whose string this session does not hold (`Refusal::StringNotHere`) (a place's
  files are made by `stick_files.rs` after the vaults' answer: the description, a share, the software's own
  file, a Krux code's pair and, each under its own hold (`plain_files.rs`, `ShowFlow::plain_line`), a seed's
  words, SeedQR and passphrase and a codex32 string), or a sheet or public file it asks for now
  is not in the Outbox as it was made (`files_out`; `session::Changed::Renamed` has Back up look again): the
  checklist (the shape, the answers, the marks, the names of the files for the sticks, the keys the session
  holds of the wallet's seeds) goes to the wallet's backup flow (`faraday-backup-flow` `handed.rs`,
  through `faraday-wallets-area`), which draws its plan from the answers, stands on its Lock step
  and asks the lock at once with no Lock sheet; the carry brings it back on its Write card. A
  backup of the wallet past its lock and not done keeps its plan, and the press says so.
- **Built:** Write to sticks' body (`faraday-backup` `sticks_item.rs`): a row for each stick of
  the plan's map, "Vault 1 (Place 1)" or "Stick 4 · 2 files", each Not written before the lock;
  Lock and write refused while the open vaults keep copies of the plan that differ
  (`Refusal::PlansDiffer`, `plan.rs`; the lines each vault's copy keeps of its own, the other
  vaults' seals and the keys that wait, are not compared) or a vault keeps it for the other key order; `Release`, sent by the backup flow for each key its wallet
  part holds once every stick is written, none before (`faraday-backup-flow` `write.rs`), and by the wallets area for each key held for the backup whose seed the plan keeps on no stick (only on paper), as Back up says once every item but Write to sticks is done, none before (`faraday-backup` `release.rs`); neither releases a key another wallet's backup keeps until its own last stick is written (`BackupFlow::keeps`).
- **Open:** Write to sticks' rows' files under each row and their ticks once written, Back up opened again on the wallet after the unlock reading the carried marks
  (its `Own::PastLock` is not sent), and the round after the lock (BACKUP-FLOW §15.8); a sheet written
  out on a stick visit, which leaves the Outbox and is asked for again (`main` counts it); the Backups record's
  RAM-held date for a wallet whose plan no vault keeps (`main`'s `dated_add_to`), which Back up
  does not sync.
- **Built:** the plan kept in an open vault, read and written (`faraday-plan` `kept`, `faraday-vault-seal`
  `plan`, `faraday-vaults` `plan_change`, `faraday-backup` `plan`): a plan record's wallet and answers are
  read as untrusted text (a record that does not read is not the wallet's plan), the seed numbers of a
  plan kept for the same keys in another order are renumbered (`seed_map`, `answers_in_order`,
  `reads_for`, `note_in_order`), and the owner builds the record from the answers and the map, writes
  it over the wallet's old record only where the new one fits, forgets a wallet's records, edits the
  notes of a record in place (`edit_notes`), and leaves a record kept for the other key order alone
  (`plan_refused`). The kernel's `vaults::Plan` change (save, notes) is answered by the vault
  composite: a save goes into every open vault that keeps the wallet's plan, else the current one,
  and into the flow's other open vaults, and a vault the answers leave out loses its plan only where
  the change names it (`left_out`; outside a flow nothing is left out, so nothing is deleted); every
  vault is checked (open, writable, room, not keeping the other key order's plan) before any is
  written, so one refusal writes nothing anywhere; a vault is counted changed where it wrote. A save
  keeps the places' names and the `held` lines the record held, and follows the board's edits in the
  notes; it moves the notes on a set Make new parts replaced to that set's kept old parts
  (`PlanSave.replaced`). A chart note for a wallet no open vault keeps saves the plan its Backups record holds into
  the current vault with the note, and edits only the record kept for the wallet's own key order. A
  refused save is said (the vault is full, cannot be written, or keeps the other key order's plan).
  Back up reads the open vaults at Begin and again when they change: the last saved plan that reads
  for the wallet is its starting answers (without the Krux code of a seed here that cannot have one),
  and Make the checklist and Make a share are refused while a vault keeps the plan for the other key
  order. Make the checklist asks the owner to save the plan, and what changes the plan after that
  (a set or parts made) is saved again. The chart's `Out::Notes` goes from `faraday-wallets-area` to
  the owner as a notes change.
- **Open:** the Backups record's seals line is not written; a parse of each plan record is paid at
  Begin; a chart note on a plan kept for the other key order is refused, not renumbered; the
  flow's own open vaults (`flow`, `left_out`) are named by no flow yet, so Back up sends none; the
  quick paper backup, Keep the words only and the note fixes after a destroyed old part, new SLIP-39
  shares or a destroyed share are not saved with the plan; a key's `held` line is never taken out once written (it stays after the key's
  backup is done, so the record says a key still waits: the safe side), until the held keys are
  sent; a place's name is typed (below), but its select-all on the first press is not built; no refusal is tested with a vault
  holding the most a vault can (it needs 128 MiB).
- **Open:** the lock's limits on the board (paper and files stay as made, only the last place and a
  stick of a vault alone go) are in the board's model but in force nowhere: nothing sends
  `Own::PastLock`, because the wallet flow's **Lock and bring in the sticks** card is not built, and
  that flow must send `PastLock(true)`; what the board last added (`added()`) is read by nothing;
  the board's drag (a chip carried across the boxes by the pointer, `board_down`, `board_move`,
  `board_up` and `board_key`), taking a picked-up chip off the plan by pressing the list (a placed
  chip comes off with its × or the menu's Take off), the list as the right-hand column of a wide
  window (the board draws it under its places: a side pane is the flow template's to place, not
  the board's), the Add sheet, the chip's ⋮ sheet and the question sheets over the board (the
  narrow column draws the list in place of the boxes and the menu and questions as cards in the
  board: the flow template has no step-sheet slot, and the wallets area, which carries a page's
  sheets, is not changed here), the vault's name typed in its box (the plan record keeps no vault name),
  the Tab walk limited to the chips' dots (Tab walks every control; the ring on the dots is the atoms' own), the sheet-waiting
  save without encryption, a tour that reaches the board, and of the structure chart an open vault's
  own chart, a place's Older copy, and in a node's sheet a place's Rename, the ways to its
  checklist item (Change in the plan, the envelope, Write it again, Type and Scan my copy),
  and the sheet beside the chart on a wide window;
  the plan's questions; the
  item cards (the shown seed and SeedQR, the typed-back check of the words, the
  passphrase and the Seed XOR parts, the scan, the vault, seed files, sheets, public
  files, the descriptor, Sticks) and their done marks, which an item reads as not done until each
  is built (Copy, Passphrase and Seed XOR parts take theirs from the matches the cards send);
  saving the plan into the open vaults and the
  Backups record; a Taproot multisig's split and the flow-kept
  shape of a backup past its lock.

## 7. The shared owners: the session, the vaults, the settings

### 7.1 Where they sit

**Decision: three features are shared owners, top states held by the runtime beside the app
composite: the session, the vault composite and the settings.** Every other feature reads them
through `View` and changes them only by a change (§7.3). Reason: the runtime can then lend `&` of
the three to `Ctx` while it updates the app composite with `&mut`, two disjoint fields of the
model; and when it serves a change it updates the owner with `&mut` while no `Ctx` borrows it.
Turned down: the session as a child of the device composite, whose state the composite may not
read (A7) and could not lend while it updates a sibling.

The session holds: the key store (`faraday_keys::Keys`), the wallets, what waits (PSBTs waiting
to be signed, keys held until their backup is written), the Inbox and Outbox (files held), the
session's randomness (seed, pool, the person's own) and the wallet-confirm queue. **Decision: the
Inbox and Outbox are the session's.** Reason: most features put a file in the Outbox and the
session pane draws the files held; one owner keeps one list (K8). Turned down: a files feature
others message, which would be a fourth owner for one list.

**Built:** the key store, the keys held for their backup, which a lock carries as the session's `session.held-keys` entry (05 §7.4) so that a key made here and not yet written stays held after the restart (the keys the session holds; the backup flows' subjects stay in the flow's own entry), the session's randomness, the wallets with the wallets waiting for their sheet, the Inbox and the Outbox, `Sign` and `SignMessage` (each on a job over the masters behind their `Arc`, nothing kept) and the session pane's model (`faraday-session`); `PutInbox`, an arrival in the Inbox (`Files::put_inbox`: the same file read again is not listed twice, a different file under a name the Inbox has goes under `stem-2.ext` and the answer says `Renamed`, a vault by length and tag whose header does not read is `Other`, a file that reads as a secret, in any of the text forms SECURITY-MODEL's "What counts as secret text" names, or that reads as no text and no kind the reader names, is held as one); what the Inbox's files give together, read through `Read::found` by file handle (`found.rs`: the wallets the wallet files describe, once each by descriptor with the session's own and whether each is loaded, the seeds the words files make by fingerprint with the loaded keys, and the account keys no wallet here uses; each file is read once, when it comes in or, for a public file a lock carried, when the session starts, and the sets are put together in `update` whenever files, wallets or keys change and once at the start, never while drawing, and gone with the files at a lock), and `Read::file_len`, the length of a held file; a PSBT waiting to be signed and the vaults' marks on the pane are not. What the Inbox's files give only together (a words file with the passphrase file named `passphrase-` and the fingerprint they make, at most 64 pairs worked out, and SLIP-39 shares and codex32 strings by their set) is worked out from the bytes when the list of Inbox files or a name in it changes: `Found` lists the seed once with all its files, a set short of its threshold as a waiting line, and a file of one extended private key or hex master seed as the seed it makes.
**Open:** a wallet's backup flow releases its keys once every stick is written (`Release`, and `ReleaseAway` for those not in the session then), and `Release` is sent too by the wallets area for a key Back up keeps only on paper once its other items are done and when the SLIP-39 shares of a key made here are typed back in Add a key, in each case only where no other wallet's backup keeps that key, so another carried hold of a session key ends only at power-off or at a change of mode the person chose (a GPG key's or Secure Boot keys' flow holds no key of the session, as on `main`, so it has none to release: such a key waits only in its flow, and no longer once its last stick is written); what the Inbox gives does not yet read a words file paired with a passphrase file, a key line or a master seed in hex, SLIP-39 or codex32 shares, or a wallet rebuilt from split sheets.

The vault composite holds the open vaults (`faraday_keys::vault::OpenVaults`) and the vault
features' states (section 01, §4.3). The settings owner holds the person's choices.

### 7.2 Reading

```rust
pub mod session {
    pub trait Read {
        fn keys(&self) -> &faraday_keys::Keys;             // reveals are faraday-keys' (K-1)
        fn key(&self, id: KeyId) -> Option<KeyView<'_>>;  // fingerprint, name, held, sample, made online
        fn key_ids(&self) -> Vec<KeyId> { Vec::new() }   // handles of the keys held, in order; the owner overrides it
        fn wallets(&self) -> &[WalletView];               // public data only
        fn wallet(&self, id: WalletId) -> Option<&WalletView>;
        fn waiting(&self) -> &[WaitingItem];              // PSBTs to sign, keys held for backup
        fn inbox(&self) -> &[FileView];
        fn outbox(&self) -> &[FileView];
        /// Whether a file of the Inbox was read from a stick, which then holds it too; `false`
        /// for a scanned file, and for a reader that holds no files.
        fn read_from_stick(&self, id: FileId) -> bool;
        /// The length of the bytes of a held file, which the view does not show (what Show as QR
        /// is offered by); `None` for a file not held, and for a reader that holds no files.
        fn file_len(&self, id: FileId) -> Option<usize>;
        /// What the PSBT in a file says, read once when the file came in: the signatures it
        /// carries (of several PSBTs the fewest is signed first) and what its first input
        /// spends; `None` for any other file.
        fn psbt_seen(&self, id: FileId) -> Option<&PsbtSeen>;
        /// What a file of the Inbox is to Check a timestamp, told once when it came in, never
        /// while drawing: whether it starts as a proof and how the rest reads, whether it is a
        /// block header, and whether it is a binary file held as a secret that may be compared with
        /// a digest (of kind `Other`, reads as no text, gave no code); nothing for any other file, and nothing for
        /// a file held as a secret that has a kind or reads as text.
        fn timestamp_file(&self, id: FileId) -> TimestampFile;
        /// What the Inbox's files give together, worked out by the session owner when files,
        /// wallets or keys change, never while drawing: public facts only, by file handle.
        fn found(&self) -> &Found;
        /// The vault files of the Inbox and the Outbox as the way to a vault reads them (none, the
        /// one by its name, several: `VaultFiles`), worked out with `found` and never while
        /// drawing; none for a reader that holds no files.
        fn vault_files(&self) -> &VaultFiles;
        /// `name`, or the first of `stem-2.ext`, `stem-3.ext`, ... no file waiting in the Outbox
        /// is called in letters of either case (`main`'s `outbox_free_name`): the name a file
        /// takes to go beside one waiting rather than over it.
        fn outbox_free_name(&self, name: &str) -> Text;
        /// The key the Published words caution waits on (`Keys::published_pending`), by handle:
        /// a published key, on Mainnet with no demo, not kept; `None` for a reader with no keys.
        fn published_pending(&self) -> Option<KeyId>;
        fn seeded(&self) -> bool;
        /// The system gives no randomness: the seed was still missing a minute after the
        /// session began, as the last tick found it (F102); never once seeded.
        fn gives_none(&self) -> bool;
        /// The random answers waiting unused, each 32 bytes: what the seals of a lock draw from.
        /// The pool holds at most `session::ANSWER_POOL` (26); a seal that needs more waits for
        /// no more than that, as the pool refills while the seals draw.
        fn answers(&self) -> usize;
        /// What the person added of their own, counted by source as each batch was taken, with
        /// the last batch (not secret): the session owner keeps it and a lock wipes it.
        fn own_counts(&self) -> OwnCounts;
        /// Counts every change to what the session holds; a memo's key (section 04, V13).
        fn edits(&self) -> Edits;
    }
    pub struct KeyView<'a> { pub fingerprint: Fingerprint, pub name: &'a Text, pub held: bool,
                             pub sample: bool, pub made_online: bool }
    pub struct WalletView { pub id: WalletId, pub name: Text, pub policy: WalletPolicy,
                            pub source: WalletSource, pub checked: bool, pub network: Network,
                            pub ticks: Vec<bool> }   // the person's key ticks, set by `TickKeys`
    /// Where a wallet came from, as `present` words it: `main`'s `source` text and `Origin` in one.
    #[derive(Public, Clone, PartialEq, Eq)]
    pub enum WalletSource {
        Made,           // Make a new wallet: "Made here", worded on its own
        TypedWords,     // Spend from a backup's own Typed words step
        TypedSeeds,     // Seeds' own Typed seeds step
        Vault(Text),    // a vault's own wallet: the vault's name
        Named(Text),    // anything else, as read: a file's name, a search
    }
    /// `secret` is the person's hold (F129) for an Outbox file, set by a `PutOutbox` that says
    /// `Admit::Held`, and for an Inbox file whether it reads as a secret, set by `PutInbox`.
    pub struct FileView { pub id: FileId, pub name: Text, pub kind: FileKind, pub secret: bool }
    /// What the Inbox's files give together (`main`'s `Found`), each file by its handle and no
    /// byte of any: fingerprints, labels, descriptors, key text, shapes and counts.
    pub struct Found { pub wallets: Vec<FoundWallet>,  // once each by descriptor, with the session's own
                       pub seeds: Vec<FoundSeed>,      // once each by fingerprint, the files' then the loaded keys
                       pub xpubs: Vec<FoundXpub>,      // account keys no wallet here uses and no seed here gives
                       pub waiting: Vec<Text> }        // backups short of their parts, one line each
    pub struct FoundWallet { pub name: Text, pub descriptor: Text, pub files: Vec<FileId>,
                             pub keys: Vec<Fingerprint>, pub shape: Text, pub needed: usize,
                             pub seeds_here: usize, pub loaded: Option<WalletId> }
    pub struct FoundSeed { pub fingerprint: Fingerprint, pub label: Text,
                           pub sets: Vec<Vec<FileId>>,     // the ways to it, each whole by itself: one loads
                           pub beside: Vec<FileId>,        // their copies and spare shares, which nothing loads
                           pub loaded: bool }
    pub struct FoundXpub { pub key: Text, pub fingerprint: Fingerprint, pub path: Text,
                           pub files: Vec<FileId> }
    /// What a held file is, as the file classification (section 09 §4.3, `faraday-secrets`) reads it:
    /// `main`'s `wallet::FileKind`, variant for variant.
    #[derive(Public, Copy, PartialEq, Eq)]
    pub enum FileKind { Psbt, Wallet, SecretWallet, KeyWithSecret, Transaction, Sheet, Message, Key,
                        Words, Share, Vault, Entries, EfiImage, Kdbx, KdbxOther, Pdf, SeedPart,
                        KeyLine, Text, Gpg, CoreWallet, KruxCode, Other }
    /// What waits in the session: `handle::Waiting` is the ticket holder of §8.1, so this is
    /// `WaitingItem`, and `waiting()` returns `&[WaitingItem]`.
    pub enum WaitingItem { Psbt(WalletId), Held(KeyId) }   // a PSBT to sign; a key held for its backup
    pub enum Changed { KeyCame(KeyId), KeyGone(KeyId), WalletCame(WalletId), WalletGone(WalletId),
                       FileCame(FileId), FileGone(FileId), Renamed, Held(KeyId), HeldReleased(KeyId),
                       HeldByFlow(KeyId), Network(Network) }
}
pub mod vaults {
    pub trait Read {
        fn open(&self) -> &faraday_keys::vault::OpenVaults;  // each vault, its records and their marks
        fn current(&self) -> Option<VaultId>;                 // the vault a save goes to (main's `current`)
        fn edits(&self) -> Edits;
        /// Each open vault the Lock sheet names, read once a vault changed and again after a
        /// stopped lock (never worked out while drawing).
        fn lock_blocks(&self) -> &[LockBlock];
        /// The session's random answers the seals of the changed vaults take.
        fn seal_answers(&self) -> usize;
        /// Which open vault holds a record of each session wallet (its descriptor) and key (its
        /// words or master seed), read when a vault or the session changed, never while
        /// drawing: the Lock card and the Power sheet say "in {vault}" from it
        /// (`faraday_present::lock_read`, `main`'s `wallets_wiped` and `key_vault`).
        fn kept_in(&self) -> &[KeptIn];
        /// Each open vault's shown name (its label, else its file) and its key records with the
        /// fingerprint each loads as, a passphrase kept alone in an open vault applied, read when a
        /// vault is opened or changed (never in a feature's update or while drawing): Convert's
        /// vault key rows are this read. Worked out in the vault owner's light job
        /// `vaults.keys_read`, one vault at a time, only for a vault whose version moved since its
        /// last answer (every vault again where the passphrase records the open vaults keep alone
        /// changed, and a vault again where a wallet came to the session that names a key of it,
        /// since the read says which records are a session wallet's keys), and published as each job answers, so a read may lag the vault by a version.
        /// The job holds the words of the vault's key records and answers public values only. A lock
        /// clears the read and drops a late answer. Empty outside the vault owner.
        fn vault_keys(&self) -> &[VaultKeys];
        /// Each open vault holding changes a seal would write, by the name it shows, read at the
        /// end of every update and notice of the vault owner: a power off, which does not seal,
        /// loses them, so the Power sheet names each and asks for a hold; a lock sheet names one
        /// only where the seals wait for randomness or a sealing lock would lose it.
        fn unsealed(&self) -> &[Text];
        /// Whether `file` is the `.keyx` of a key made for an open vault whose seal is under way
        /// and cannot take the key back: the file stays listed until the seal settles (`main`'s
        /// `outbox_may_remove`, negated). False outside the vault owner.
        fn key_file_pending(&self, file: FileId) -> bool;
        /// The nonce history (§7.5): an owned copy whose maps are shared (`Arc`), so a job
        /// takes it; cheap. `Nonces::default()` (`Off`) outside the scope and with no vault open.
        fn nonces(&self) -> Nonces;
        /// The signed amounts (§7.7): an owned copy whose maps are shared, as `nonces` is.
        fn amounts(&self) -> Amounts;
        /// Whether the vault file with this SHA-256 is one this session unlocked, made or sealed
        /// (its hash was seen as a copy of a vault open now): a copy from Files goes over the
        /// same vault on a stick only then. False outside the vault owner.
        fn made_or_unlocked(&self, sha: &[u8; 32]) -> bool;
        /// What a write of the vault file with this SHA-256 names to the disk process: the files
        /// it descends from by seals this device made, and itself, sorted.
        fn vault_copies(&self, sha: &[u8; 32]) -> Vec<[u8; 32]>;
        /// Where each open vault stands, in the order of `open_names`: read-only, changed, and
        /// the label of the stick the bytes it was opened from are on (`OnStick`), read at the
        /// end of every update and notice of the vault owner: the Lock and Power sheets' Kept
        /// lines (`docs/VAULT.md` §6). Empty outside the vault owner.
        fn standings(&self) -> &[Standing];
        /// Each vault file of Files no open vault came from (the Outbox's first), by the name
        /// its vault is remembered by (§11 of `docs/VAULT.md`) else the file's, whether it is in
        /// the Outbox, and the stick its bytes are on: the owner reads each vault file once as
        /// it comes (`ReadFile`) for its SHA-256. The Power and Lock sheets' line for a locked
        /// vault ("On {label} · current", "Never written", "Unchanged"). Empty outside the vault
        /// owner.
        fn files_kept(&self) -> &[FileKept];
    }
    /// One signature that verified: the x of its key, the x of its nonce point (ECDSA's `r`,
    /// BIP-340's `R.x`; a MuSig2 partial's first public nonce) and the message it verified
    /// against (its sighash; for a MuSig2 partial, SHA-256 of the sighash and the aggregate
    /// nonce). Not secret.
    #[derive(Public, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub struct NonceEntry { pub key: [u8; 32], pub r: [u8; 32], pub msg: [u8; 32] }
    /// What a nonce check compares against: what each open vault held when it was read, and
    /// what was noted here since. Fields private; the vault owner alone changes it (A37).
    #[derive(Clone, Default)]
    pub struct Nonces { /* on, held: Vec<(Option<VaultId>, Arc<Index>)>, pending, pending_index,
                           unread, remembered, generation */ }  // `None`: a test's vault, with no handle
    impl Nonces {
        /// How a check reads against it: `Off` with the setting off or no vault open.
        pub fn history(&self) -> History;
        /// Costs a map lookup per open vault. Where `e`'s key used `e`'s nonce over another
        /// message; one of `own` (the entries of the file `e` is from) does not count.
        pub fn used_before(&self, e: &NonceEntry, own: &[NonceEntry]) -> Option<Before>;
        /// The signatures remembered, each once however many vaults hold it; counted when
        /// the history changes, so drawing only reads it. With the setting off it counts what
        /// was read and what waits, as `main` did.
        pub fn remembered(&self) -> usize;
        /// Goes up whenever the history changes; a memo's key.
        pub fn generation(&self) -> u64;

        // The changers: the vault owner's alone (A37, the owners' `clippy.toml` list).
        /// What open vault `id` holds, in place of what it was read to hold before, and how
        /// many of its nonce records do not read (`main`'s `take_held`).
        pub fn read_vault(&mut self, id: VaultId, entries: &[NonceEntry], unreadable: usize);
        /// Adds the entries of `tx` not yet noted, with the setting on and a vault open;
        /// whether any was added, which decides `Changed::Nonces` (`main`'s `note`).
        pub fn note(&mut self, tx: [u8; 32], entries: &[NonceEntry]) -> bool;
        /// Lets go of what was read from a vault not in `open`, and with `open` empty of what
        /// waits (`main`'s `sync_open`).
        /// Whether anything went (the code's `bool`, which the history's own step does not use).
        pub fn keep_open(&mut self, open: &[VaultId]) -> bool;
        /// The setting: off keeps what was read and what waits, unused; nothing is noted,
        /// compared or written until it is on again (§7.5). Whether the setting changed, which
        /// tells the owner to read the open vaults again.
        pub fn set_on(&mut self, on: bool) -> bool;
        /// The transactions noted here and not yet in a vault, for the seal.
        pub fn pending(&self) -> &[([u8; 32], Vec<NonceEntry>)];
        /// One open vault holding `entries`, for a feature's tests (`main`'s `of_entries`).
        #[cfg(any(test, feature = "testkit"))]
        pub fn of_entries(entries: &[NonceEntry]) -> Nonces;
    }
    #[derive(Public, Copy, PartialEq, Eq)]
    pub enum Before { Vault(VaultId), Here }   // in an open vault's records; noted here, not yet sealed
    #[derive(Public, Copy, PartialEq, Eq, Default)]
    pub enum History { #[default] Off, Clean { vaults: usize }, Unread { vaults: usize, records: usize } }
    /// A vault a sealing Lock cannot seal: `over` bytes past the ceiling (`None`: it cannot be
    /// written as it is, and the Lock would lose its changes), or `short` MiB of memory it
    /// needed when its last seal ran out (Lock tries again, and Lock without saving is offered
    /// beside it; kept until the vault changes).
    pub struct LockBlock { pub name: Text, pub over: Option<usize>, pub short: Option<u32> }
    /// What an open vault holds a copy of: a session wallet or key, by its handle. `KeptIn` names
    /// the vault by the name it shows.
    pub enum KeptOf { Wallet(WalletId), Key(faraday_keys::KeyId) }
    pub struct KeptIn { pub of: KeptOf, pub vault: Text }
    /// An open vault's shown name (its label, else its file) and its key records as the vault owner
    /// read them at the store's `version` of the vault; Convert checks the version and treats a read
    /// that lags as no read.
    pub struct VaultKeys { pub vault: VaultId, pub version: u64, pub name: Text, pub keys: Vec<VaultKey>,
        /// The records that are a session wallet's key: what the record gives at the wallet's own
        /// path is the wallet's public key and chain code, not its fingerprint alone.
        pub wallet_keys: Vec<(usize, WalletId)> }
    /// A key record (its place in the vault) and the fingerprint it loads as, a passphrase kept
    /// alone in an open vault applied. A record that makes no key is not listed.
    pub struct VaultKey { pub record: usize, pub fingerprint: Fingerprint, pub no_passphrase: bool }
    /// `Opened` and `Closed` are sent by the vault owner: `Opened` where it keeps a vault Unlock
    /// or Create opened (`kept`), `Closed` where a seal lets one go and at a lock that goes on.
    /// `Nonces`: the nonce history's generation moved (§7.5). `Keys`: the read of a vault's key
    /// records (`Read::vault_keys`) landed; sent by the vault owner when its job answers, so that
    /// Convert lists the rows again; no other owner acts on it. `WalletSaved`: Vaults' Save put
    /// that session wallet's record in the vault (with `Edited`); the wallets feature answers
    /// with `KeepTicks` for the person's ticks of its keys (`main`'s `vault_save_wallet`).
    pub enum Changed { Opened(VaultId), Closed(VaultId), Edited(VaultId), Nonces, Keys(VaultId), WalletSaved(VaultId, WalletId) }
}
pub mod settings {
    /// The person's choices: the settings owner's state, lent to `View` (§5).
    pub struct Settings {
        pub idle_lock_min: u16,           // 0: never
        pub idle_off_min: u16,            // 0: never; offline only
        pub qr_frame_ms: u32,             // each frame of an animated code
        pub zone_min: Option<i16>,        // minutes east of UTC; None until chosen
        pub offset_secs: i64,             // Set the time's offset against the adapter's clock
        pub checked: bool,                // the clock was set or kept by the person
        pub appearance: Appearance,
        pub scale_pct: u16,
        pub rotation: port::Orientation,  // where the display offers it (port::Display)
        pub seal_amounts: bool,           // Remembered: amounts kept with a seal
        pub nonce_history: bool,          // Remembered: the nonce check's history
        pub version: &'static str,        // not a choice: the running Faraday's version, set by the owner from its source
        pub differs_from_stick: bool,     // not a choice: a choice differs from the boot stick's settings file (or the first start's values with none); worked out by the owner after each change
    }
    /// The kernel's own appearance values; the runtime maps them to the kit's `Theme` and
    /// `TextSize` when it builds the `Ui` (section 04 §12.2), since the kernel names no kit type.
    #[derive(Public, Copy, PartialEq, Eq)]
    pub struct Appearance { pub theme: ThemeId, pub dark: bool, pub contrast: Contrast,
                            pub text: TextSize, pub motion: Motion }
    #[derive(Public, Copy, PartialEq, Eq)] pub struct ThemeId(pub u8);   // its place in the kit's scheme table
    #[derive(Public, Copy, PartialEq, Eq)] pub enum Contrast { Standard, Medium, High }
    #[derive(Public, Copy, PartialEq, Eq)] pub enum TextSize { Standard, Large, Larger }
    /// The one Motion setting (F352): On from a first start on every machine and screen; Off is
    /// Reduce motion. Every reader of motion and Settings' row read `Appearance::motion`.
    #[derive(Public, Copy, PartialEq, Eq)] pub enum Motion { On, Off }
    /// What the settings owner says changed: the clock set or kept, or any other choice.
    pub enum Changed { Clock, Choices }
}
```

`WalletView`, `KeyView` and `FileView` are kernel types of public data (A1); `main`'s `Wallet`
holds no secret (inventory `features/wallets.md`) and becomes `WalletView`, its caches kept by
the session. **Decision: a wallet's source is one typed value, `WalletSource`.** Reason: `main`'s
source is text that the adding code sometimes words ("Made here"), and an update forms no text
(A30); `present` words each variant, and Spend from a backup and Seeds match the typed ones.
Turned down: `main`'s pair of a source text and an `Origin`, whose statement case would be wording
formed in `update`. A `PutOutbox` says what lets its file in (`admit`, 05 R21a): the person's
hold (`Admit::Held`, a `Consent` made from the `HoldDone` that `Ctx::hold` lends only to a
completed hold's press) or what the public file is (`Admit::Public(PublicFile)`); a public file
whose bytes are not what it says, or read as a secret, is refused (`Refusal::SecretNotHeld`), so a
secret of a format no reader names goes out only with the hold. A held one is kept with
`FileView::secret` set, and its mark is carried across a lock beside the Outbox. A `FileView` is public data only: its name, kind and whether it holds a
secret, never its bytes or any text read from them; the bytes are taken by a change. Text read
lossily from a file's bytes (to show it) is kept only for a file of a kind that holds no secret,
in the state of the feature that shows it, and never in `FileView`. `View::clock`'s `offset_secs`
and `set` are the runtime's copy of the settings' `offset_secs` and `checked`.

**A put that never replaces.** `PutOutbox` replaces the file of its name (in letters of either
case), which is a file's own earlier pass over itself. `PutOutboxBeside` is for a file that must
sit beside a different file of its name: the owner finds the first free name of `name`,
`stem-2.ext`, `stem-3.ext` (taken in letters of either case, named in the letters asked, as
`main`'s `free_name`) and puts the file under it in the same change, so no other put lands
between the finding and the put. A file waiting under exactly that name with the same bytes and
the same hold is left as it is and answered with its handle and name, as `main`'s `beside_plan`.
The answer is `Placed` (the handle and the name it has); the secret rule is `PutOutbox`'s.
`PutOutboxPairBeside` is the same for a pair that shares a stem (a code's picture and its `.kef`
file, as `main`'s `put_outbox_pair_beside_files`): the first suffix (none, `-2`, `-3`, ...) at
which each name is free in the Outbox and in the Inbox, or held by a file of the same bytes,
is used for both; the picture is a public code's (`PublicFile::Picture`) and the file is let in
as its `admit` says; a refused one refuses both, and the answer is `PlacedPair`.
`PutOutboxParts` puts the pictures of one public text's parts (a wallet's description too long for
one code), each over its namesake as `PutOutbox`: one part says nothing of the text, so the owner
joins the parts' codes and lets them in only where the whole is a public code's and no picture's own
file reads as a secret, all or none.
`PutOutboxOver` is for a file that replaces its own earlier copy and nothing else (a vault's seal
over the file it was opened from, `main`'s ca8d2fddb): the file of its name is replaced only when
its whole SHA-256 is one of the `copies` named, in the same change that puts the new one, and is
said gone; any other file keeps its name and the put takes the first of `name`, `stem-2.ext`, ...
free in the Outbox and the Inbox, or held there by one of `copies`. A refused put takes nothing out.
The answer is `Placed`.
**Built:** `PutOutboxBeside`, `PutOutboxOver` and `PutOutboxPairBeside` in `faraday-session`
(`Files::put_outbox_over` too; the vault seal sends `PutOutboxOver` with the SHA-256 of the copy opened)
(`Files::put_outbox_beside`, `Files::put_outbox_pair_beside`); Spend's part files and signed copies
send the first, and the Krux code tool's and a seed's backup Krux code item's picture and `.kef` file the
second, both built by `faraday_present::kef_code::pair` with no hold (a code reads as sealed, not as a
secret file). **Open:** none.

**The register sheet's key ticks.** A wallet's key checks, and the person's ticks in them, are the
wallets feature's state (`faraday-wallets`), not the session owner's: the ticks no vault holds
are lost at a lock (a vault remembers them, F286 point 6), and they are no secret. What the
feature merged it sets on the session's wallet (`TickKeys`, after each message and when a wallet
comes) wherever it differs from `WalletView::ticks`, so another feature's screen reads the ticks
there and never the feature's state: Spend's Review marks a key nothing loaded vouches for
Checked by you where the wallet's tick says so (`main` kept the ticks on the session's `Wallet`). The feature takes `Msg::Ticked { wallet, from, ticks }`, sent by the composite
when Spend says a wallet was registered (`Said::Registered`): `from` is the policy the sheet
asked about and `ticks` one flag per key of it. Each ticked key is matched by itself
(fingerprint, path and extended key all equal), never by its place, since the same wallet can
list its keys in another order; a tick only marks a key the wallet has as checked by the person,
and never adds or changes a key. A tick the wallet already has stays. The message is refused
(`Refusal::NotInWallet`, nothing merged) when a ticked key is no key of the wallet, when `ticks`
and `from`'s keys differ in number, and (`Refusal::Gone`) when the wallet is not held. `main`
(`wallet.rs` `merge_key_ticks`, `keycheck.rs` `merge_ticks`) ignored a tick for a key not in the
wallet and merged the rest. **Built:** `Msg::Ticked` and its merge in `faraday-wallets`. After the merge the feature sends `KeepTicks` (the wallet, the sheet's policy and its ticks), and each open vault's wallet record of the same wallet (`same_text`, so another key order is the same wallet) takes the ticked keys as the places of its own keys (`faraday-vaults` `ticks`): none is cleared, a place past the record's most is left out, a record that would not change is not written, and a vault written is `Changed::Edited`. A sheet with nothing ticked, or whose ticks do not match its keys in number, writes nothing. A vault that is read-only or being sealed is not written and named in `NotAll`; `main` skipped any vault its store called locked (read-only or sealing) without a word; `next` names it. No word is shown for any refusal, as on `main`. When a wallet comes from a vault (`WalletCame`, source a vault), the feature reads the ticks of every open vault's record of the same wallet into its key checks, key by key and never by place, as `main`'s load did; a wallet already held, or one that did not come from a vault, takes none. The wallets area takes a sheet's ticks as `Msg::Registered { wallet, from, ticks }` and sends them on as `Msg::Ticked`: at once where the wallets feature holds the wallet, else (refused as `Gone`: the session adds a wallet before the feature hears its `WalletCame`) held in the area until the wallet's `WalletCame` has reached the feature, dropped as the wallet goes and at a lock. A key's tick toggled by hand on the wallet's card (`main`'s `vault_toggle_tick`) is sent as `SetTick`, the key and whether it is now ticked: each open vault's record of the same wallet sets the key, or clears it, matched by the key and never by its place, so a vault never keeps vouching for a key the person unticked; a press the card does not take (a key a loaded key gives, a wallet not held) sends nothing. **Open:** nothing sends `Msg::Registered` yet: Spend's `Said::Registered` names the wallet and its ticks but not its id or the policy the sheet asked about, and Spend is the signing area's child, so the way up through the device composite is the next step. Not held by a test: the read-only refusal (a read-only document cannot be made from a made vault).

- Built: the settings owner holds the choices and the mode asked for, reads the boot stick's settings file by `main`'s rules (`faraday-settings`'s `file`), answers `Set`, and carries `settings.kept` and `settings.mode` (a chosen change of mode carries the second alone, 05 §7.3); a mode press is refused when it is the mode in use, and `Press::ModeLock` asks the Lock sheet through `Top::ModeLock` (05 §1.1).

- Built: the settings owner's Settings page (cards on the menu page: Mode, Appearance, Lock and power, Time, Display, What is remembered, About, and the search's words), Set the time (`faraday-settings`'s `clock`: a real date from 2020 to 2099, a 24-hour time, Set offered only once a zone is chosen, Enter setting with none, Keep this time with a clock reading) and the version (`version_label`, `version_line`, `parse_version_output`); a lock settles the mode it carried in the owner's `carry`; the Demo and Starter products route a mode change to the Lock sheet. Remove every key, beside Lock while a key is loaded and in the error tone (F332 point 6), is the power feature's, as Lock is (the device and Demo products route it): while a key loaded is in no open vault, vault open or not, and has no copy by hand checked in the backup under way (`main`'s `keys_kept_nowhere`), its sheet names each such key as kept nowhere else, says every key loaded is removed from memory, and offers Cancel and Hold to remove every key (F136); otherwise it removes every key at one press. Either way it is the session's `RemoveAll`, and the wallets stay. Delete from the stick, in a stick file's ⋮ menu on the visit (F54), takes the error tone too (F332 point 6). Remove from session, the last row of the wallet card's What you can do, takes the error tone too (F332 point 6) and acts at once, as on `main`.

- Built: the mode change's Lock sheet: `Top::ModeLock` carries the mode asked (`Mode::index`), the power feature keeps it with the open sheet (public, gone when the sheet closes or a lock begins) and draws "Change to X?", the list of what the lock wipes (each key with its state, wallets, the files for the stick), and "Lock and use X" (05 §1.1). **Built:** "Lock without sealing" in place of the sealing Lock while a vault will not fit or `seal_waits`, with its lines; a Lock that stops after the sheet's Lock shows the sheet again with the mode still asked (the owner's call of 2026-11-30, matching `main`). **Built:** the sheet names all that the change drops and has no Kept list, as a mode change keeps nothing but the mode (05 §7.3): under Wiped, a backup under way (`Facts::lost_by_move`, "Lock loses {}" in the error tone), each open vault with changes ("{vault} · Changes not sealed", the error tone; a vault a line of the sheet already names as one the lock loses is not named again), a vault no stick has, whole ("{vault} · nowhere else", its changes not named beside it), the files for the stick, the files from the stick, the files no stick is known to have (the error tone), the settings no stick has and a time set by hand. A key or a wallet is said to be in a vault only where that vault's file on a stick holds it, and a wallet on the stick only where its own file came from one; else it is nowhere else (05 §1.1). Its Not now leaves everything as it was, the vault open and not sealed; the plain Lock sheet's Kept list is 05 §1.1's.

- Built: the device product draws the Settings page from the settings owner's own model (`faraday-settings`'s `anchor` by its page), and Back on Set the time goes to Settings (while no sheet is up), or, where GPG's **Sign with {key}** opened it, back to that vault page: every way out of Set the time (Back, Escape, Set, Enter, Keep this time) sends `Top::SetTimeDone`, and the app shows again the page it kept at `Top::SetTimeAndBack` (F63). Leaving Settings by the navigation gives the settings owner `Notice::Left` (`Top::SettingsLeft`), so Set the time is given up. Settings is reached on every window: the rail's and the sidebar's destination under a divider (the rail beside windows 600 dp and wider and short compact windows that are not the small panel), the top app bar's ⋮ menu where the navigation bar is drawn (a phone), and the small panel's Home.

### 7.3 Changing: `ChangeFor<M>`

This answers section 01's question on how a feature asks the key store for an operation that
changes it.

**Decision: a change to the key store, a wallet, what waits, a file held, a vault or a setting is
a change sent to its owner, answered once as the asker's own message. There is no `&mut` in
`Ctx`.** Reason: A8 stands (`&Ctx` gives no `&mut`), the owner's `update` is the one place its
rules are tested, and a change has the same shape as an ask, so a feature handles both alike.
Turned down: a narrow `&mut` handle in `Ctx` for one call, which would let any update change the
session during another's dispatch and make the session's rules testable only through every caller.

```rust
pub mod shared {
    /// Every change's own type implements this; the mirror of port::Request.
    pub trait Change: Into<AnyChange> {
        type Done;
        fn take(done: Done) -> Result<Self::Done, Done>;
        fn fault() -> Self::Done;
    }
    pub enum AnyChange { Session(session::Change), Vaults(vaults::Change), Settings(settings::Change) }
    pub enum Done { Session(session::Done), Vaults(vaults::Done), Settings(settings::Done) }
    /// What an owner says came, went or changed; sent to every feature as `Notice::Shared` (§2.4).
    pub enum Changed { Session(session::Changed), Vaults(vaults::Changed), Settings(settings::Changed) }
    /// Minted by the runtime, as AskId is.
    #[derive(Public, Copy, PartialEq, Eq)] pub struct ChangeId { pub generation: u32, pub n: u32 }

    /// A shared owner: its Msg can carry a change it is given.
    pub trait Owner: Feature {
        fn given(id: ChangeId, change: AnyChange) -> Self::Msg;
    }
}
pub struct ChangeFor<M> { change: shared::AnyChange, reply: Box<dyn FnOnce(shared::Done) -> (M, Fault) + Send> }
```

The runtime takes each `Fx::Change` out of the effects, keeps its reply under a new `ChangeId`,
and routes `Owner::given(id, change)` to the owner through `route`. The owner answers with
`Fx::Done(id, done)`, in the same dispatch or after a job of its own; the runtime calls the kept
reply and routes the message to the asker. A change may move a secret in (typed words, a
passphrase, a MuSig2 round): the change is moved, never kept by the runtime beyond its handing
over; the reply's context is `Public` (A16).

`vaults::Close { seal, idle }` (with `seal: false` the owner may let a vault go where its seal cannot be made: the vaults the Lock sheet named, or every changed vault while the seals wait for randomness; every vault is still drawn for and sealed first, and an unnamed one that cannot be sealed stops the lock) is the one change no feature gives: only the runtime gives it, at a lock
(section 05, §7.2), under a reply entry of its own whose `Done` the runtime reads and never
routes. Its `Done` is `Closed::All` (the lock goes on) or `Closed::Stopped` (a vault could not be
sealed and stays open with its changes; the lock stops: 05 §7.2 step 3). Held by `lint-layers`' module rule: no application crate but the vault owner's names
`vaults::Close`.

- **Rule A22.** Every change given to an owner is answered exactly once, also when refused. Held
  by the owner's `update` returning `Done` on every path (an update test per refusal).
- **Rule A23.** A change's answer is dropped if its generation is not the current build of the
  lock scope's, as P9 drops an ask's; the part outside the scope has generation 0, which is never
  stale. While the scope is locking or ending, what serves `Close` (the vault owner's asks,
  changes and seal jobs, their answers and `Done`s) and every answer of generation 0 is
  delivered; every other answer of the scope is dropped unread and wipes as it drops. Held by the
  runtime (section 05, R16).
- **Rule A35.** `faraday-keys`' job builders and store views (`job_view`, `compare_view`, `compare_view_taken`, `search_view`, `passphrase_job`, `aezeed_job`, `aezeed_seed_job`, the
  signing, stretch and seal jobs' constructors) and its message signing (`Keys::sign_message`)
  are called only in the shared owners' crates, so no feature signs, or builds a job, past the
  session's refusals (a key held for its backup). `Ctx` lends `compute` and `View` lends
  `session.keys()`, so without `Keys::sign_message` on the list a feature could sign a message
  in its own update. Held by
  the application directories' `clippy.toml` (`disallowed-methods`), allowed in the owners'.
- **Rule A24.** Only an owner's crate emits `Fx::Done`, by `Effects::done` or the variant; a
  feature that is not an owner never sees a `ChangeId`. Held by `lint-layers` (only crates with
  `owner = true` name `Fx::Done` or `Effects::done`).

The session's changes, from the inventory's uses (`features/wallets.md`, `add-key.md`,
`keygen-flow.md`, `spend-signing.md`, `files-inbox.md`, `randomness.md`, `lock.md`):

| Change | Moves in | Done |
|---|---|---|
| `AddKey` | the key as a `KeyInput` (below) and its passphrase (`SecretText`) | `Result<KeyId, faraday_keys::Refusal>` |
| `AddFound` | the handle of a loaded key, the suffix a passphrase search found (`SecretText`, from `SearchFound.suffix`) and a label | `Result<KeyId, Refusal>`: the key's words again under its own passphrase followed by the suffix, worked out inside `faraday-keys` (`main`'s `add_with_suffix`); refused as `AddKey` is (a stick attached, a key already held, not a sample in Practice, a moving session) and as `Words` for a key not loaded or with no words |
| `AddChild` | the fingerprint of a loaded key, a word count (12, 15, 18, 21 or 24), a BIP-85 index and whether the child is recorded as a child seed | `Result<KeyId, Refusal>`: the English words child of the key at the index, worked out inside `faraday-keys` (`Keys::add_bip85_child`; no words, seed or passphrase leaves it) and added as a key; the child carries its parent's mark (`note_child`: a published or online-made parent makes it so, and the Published words caution waits on it through `published_pending`), and is recorded as a child seed of it only when asked (`main`'s Load as a key); refused as `AddKey` is (a stick attached, a key already held, not a sample in Practice, a moving session) and as `Words` for a key not loaded or a count or index BIP-85 does not take |
| `KeepPublished` | the handle of a key | `()`: the key is kept (`Keys::keep_published`), so `published_pending` no longer names it and the key stays held; a handle that names no key changes nothing, and a sample stays pending whatever is sent |
| `RemoveKey`, `RemoveAll` | | `Result<(), Refusal>` |
| `AddWallet` | policy, name, source | `Result<WalletId, AddRefusal>`; `AddRefusal::Unconfirmed(Confirm)` for a wallet of several keys (F254) |
| `AddKept` | policy, name, source | `Result<WalletId, Refusal>`: the one named way a wallet comes in with no sheet (F254), for a vault's own wallets and the public samples; every refusal before the sheet stands. Only the session, the vault crates (`faraday-vault-list`, `-unlock`, `-contents`, `faraday-vaults`) and `faraday-strip` (Practice's samples) name it, held by `lint-layers` (A22) |
| `AddLoaded` | the keys a vault's load job worked out, whole (`faraday_keys::job::KeysLoaded`, which holds each key's codex32 set, parent, Seed XOR, SLIP-39 facts and made-online mark) | `Result<Loaded, Refusal>`: the handles of the keys that joined and why each other was left out (a stick attached, a key already held, not a sample in Practice, a load worked out on another network leaves every key out). The one way a vault's keys come in, since a key's words do not leave `faraday-keys` (F70). Only the session and the vault crates name it, held by `lint-layers` (A22) |
| `ConfirmWallet`, `RemoveWallet`, `RenameWallet`, `MarkChecked` | | `Result<_, Refusal>` |
| `TickKeys` | a wallet and the person's ticks of its keys, one per key in its order | `()`: `WalletView::ticks` takes them; ticks of another count, or a wallet not held, change nothing |
| `CheckPassphrase` | the key's fingerprint and the typed passphrase (`SecretText`) | after the session's job `session.pass_check`, `PassCheck`: `Matches` where the passphrase makes that fingerprint from the key's words, else `Differs`, which a key not loaded or without words answers with no job; `Stopped` where a lock dropped the job and then stopped. The passphrase is wiped when the job ends |
| `Compare` | the seed (`CompareSeed`: a loaded key's handle, or the key a check holds as its words and passphrase, or its master seed, moved in, since the check keeps its key in a store of its own, or the check itself taken whole (`CompareSeed::Check(TakenCheck)`), worked out inside `faraday-keys` by `Keys::compare_view_taken` and given back whole with the answer, `Comparison { result, check }`; a moving session, a stop, a newer compare or a lock drops it, wiped), the account's fingerprint, the fingerprint without the passphrase, path, xpub, script and whether it is a cosigner's, and the value (`Text`) | after the session's job `session.compare` (built by the owner, A35: `Keys::compare_view` for a loaded key; for a check taken whole `Keys::compare_view_taken` moves it into the job's store and takes it out after, no copy, and the check is not read again (with a passphrase, the line without it still costs a PBKDF2, as for a loaded key); for the words or seed moved in, a store of the job's own reads them again, a PBKDF2, twice with a passphrase), `Comparison { result: Result<Compared, Refusal>, check }`, `check` the taken check given back whole for the flow to hold again (on every answer but a moving session, a stop, a newer compare, a lock and a fault, which drop it, wiped), `result`: `Matches`, `Differs` (with whether the line warns), `Replaced`, `Refused` (a value the comparison does not take) or `Secret` (a seed, a private key or a value over 16 KiB, refused before any job, and the field is to be emptied). `main`'s order: a key, an address (the first 100 indices of both chains), then a wallet. A loaded key not held gives `Refusal::Words`, a session that is moving `Moving`. The answer carries the change's id; a compare a newer one replaces (asked, or refused) is answered `Replaced` at once and its job's result is dropped (A22), a lock drops the answer (A23), and a lock that stops answers it with `Moving`. The words, the passphrase and the seed moved in wipe as the job ends; a taken check does not, it comes back (a `Secret` refusal included). **Built.** |
| `WithPassphrase` | the fingerprint of a loaded key, the typed passphrase (`SecretText`, a `pass_field` value moved in, never a plain string) and `then`: `Fingerprint` or `Add` | after the session's job `session.with_passphrase` (built by the owner, A35: `Keys::passphrase_job` copies the key's words for the job's time and moves the passphrase in; a parse, a PBKDF2 and a master key), `Result<PassphrasedKey, Refusal>`: the fingerprint of the key the held words and the passphrase make, and with `Add` the key added beside the loaded one, as `AddKey` adds words with a passphrase, labelled "<the loaded key's label> · passphrase" (the loaded key stays: `main` kept the plain key when a seed became its key with a passphrase, and Spend from a backup's Replace repoints its own lists by the fingerprint). `Fingerprint` adds nothing: the wallet-key scanner and the sheet's key preview read the key before they decide. Refused as `main`'s `add_with_passphrase` and `add_words_with` were: `Words` (no key loaded under the fingerprint, or one with no words, with no job), a stick attached, a key the Practice does not take, a key worked out on another network, and a session that is moving. The answer says whether the key is new to the session, so Make a new wallet, where the passphrase is written nowhere else, sends `Hold` for one that is. A key already held answers success with its own handle (`Duplicate`: both of `main`'s callers took the key the refusal named). The passphrase and the words copied wipe when the job ends, and a lock that comes first drops the answer unread (A23); a lock that stops (an open vault it cannot seal) answers each job it dropped with the `Moving` refusal, so the sheet that asked is freed |
| `OpenKef`, `CheckKef`, `SealKef`, `StopKef`, `KefTime` | `OpenKef`: the envelope and the passphrase forms to try, typed form first (`Vec<Bytes>`, moved in). `CheckKef`: an `OpenKef`'s envelope and forms and the loaded key (`KeyId`) the code was made from; it runs as the open, under its job and its stops, and what opened is compared inside `faraday-keys` with the key's entropy (`kef::seed_matches`, `Reveal::KefCode`) and dropped. `SealKef`: the passphrase (`SecretText`), what is sealed (`SealFrom::Plaintext(Bytes)`, or `SealFrom::Key(KeyId)`, whose entropy `Keys::kef_entropy` gives inside the session), the version, the id (`KefId::Bytes`, or `WordsFingerprint` for a key) and count (with Krux's change already in it for a public id) and the IV the part drew with `Draw`. `StopKef`: `Open`, `Seal` or `Timing`. `KefTime`: none | after the session's jobs `session.kef_open`, `session.kef_seal` and `session.kef_time` (built by the owner, A35: `OpenJob::new`, `SealJob::new`), `Result<KefOpened, OpenFailure>` (the contents as `Bytes`, which wipes, and whether the check passed only with NULs put back; `Failed` once every form failed, `Stopped`, or `Refused(KefRefusal)`), `Result<bool, OpenFailure>` for `CheckKef` (whether the code holds that key's seed; `NoKey` for a key not loaded, at the ask or when the open ends), `Result<Vec<u8>, SealFailure>` (the code, public; `Sealing(SealError)` for what the kef refuses before its work, `Stopped`, `Refused`), `()` and `Option<u64>` (the milliseconds the session's clock saw from the change to the job's end, none for a run stopped or not started). `KefRefusal`: `Moving`, `SelfTest`, `Stick`, `NoKey`, `NotOffered` (a key with no 12 or 24 English words), as `main`'s `may_load_keys` and `kef_make_seed` refused. Each answer carries the change's id; a newer ask of a kind, a stop, a stick arriving and a lock answer the one out `Stopped` (the run, `None`) at once and its job's result is dropped (A22, A23); an open or a seal stops a timed run as it starts and none starts beside one. The session keeps ids and stop flags only; the forms, the plaintext and the entropy wipe as the job ends. **Built.** The feature's seam: `Read::open` returns `Go::Open(ticket)` and `Read::opened(ticket, Result<KefOpened, OpenFailure>, c)` takes the answer. **Open:** the timed run's time is the session's clock from the change to the job's message (a job has no clock of its own, D1), so it includes the wait for the worker and for the message's turn, and reads long under load; `main` timed on the worker. |
| `Search`, `StopSearch` | `Search`: the key's `KeyId`, the dial (`SearchDial::Account` or `Passphrase`), the kind (`faraday_bip::vanity::Kind`), the prefix as the feature checked it (fixed part included) and the first counter (0, or just past the last find). `StopSearch`: none | after the session's job `session.search`, `Searched`: `Found` (the counter, the account, the address as `Text` and the suffix as a `SecretText`, empty on the account dial), `Exhausted` (every counter tried, or a prefix no address can begin with, as `main`'s tick showed it), `NoKey` (not held, or no words on the passphrase dial), `Practice` (the passphrase dial in Practice, as `main` refused it), `Moving`, `Stopped`; `()` for the stop. Each job is one slice: a round of candidates (`main`'s shares: 32, 16 for a silent payment code, 1 on the passphrase dial, about 100 ms, as the other light-lane jobs, 05 §5.1) that answers a find, the end of the counters or the counter reached, and the owner starts the next slice from that answer until a find, the end of the counters or a stop, so no other light-lane job waits behind a search. Each slice reads the key as `Keys::job_view` (the master behind the same `Arc`) or, on the passphrase dial, `Keys::search_view` (a copy of its words and of its own passphrase, to which the suffix is appended as in `main`, wiped as the slice ends); nothing of the key is held between slices. Each slice reports the counter it starts at through `Compute::progress` (03 §8.2) before its grind, so `View::running` shows where the search is while a slice runs (the runtime's signal is new for each job, so the count is shown and a rate is the feature's to time from its own clock), out of 2^31 on the account dial and of what a `u32` holds on the passphrase dial. A stop, a newer search, a moving session, the searched key removed (or a move answered) and a lock answer the one out `Stopped` at once and the slice's result is dropped (A22, A23); the session keeps the id, the key's id, the cursor and the stop flag only, and the find moves to the asker. **Built.** `faraday-session` `search.rs`. |
| `ReadAezeed`, `StopAezeed`, `ForgetAezeed` | `ReadAezeed`: the 24 words as typed (`SecretText`, spaced as the person typed them) and the aezeed's passphrase (`SecretText`, a `pass_field` value moved in), both moved into the job and wiped as it ends. `StopAezeed`, `ForgetAezeed`: none | after the session's job `session.aezeed`, `Result<Fingerprint, AezeedRefusal>`: the fingerprint of the BIP-32 seed the aezeed holds (LND's 16 bytes of entropy), or `Count` (the words are not 24; their number), `NotInList` (the place, from 1, of a word off the list), `Moving`, `Stopped`, `Refused` (the keys' own words: a stick attached, the aezeed's refusal worded by kind (`faraday_strings::bip::aezeed_error`: a wrong passphrase or not an aezeed, a word wrong or two out of order, a version Faraday does not read), a published sample node, a node that is a wallet's, the self-test not yet passed); `()` for the stop and the forget. The owner reads the words into word numbers, builds the job through `Keys::aezeed_seed_job` (A35) and joins its read with `Keys::aezeed_hold` on arrival, so the aezeed is the source of a conversion (`Keys::AEZEED_SOURCE`), never a key: the key list does not change, and a read refused leaves an earlier source as it was. A stop, a newer read, a moving session and a lock answer the read out `Stopped` and its late result is dropped (A22, A23); a forget answers the read out `Stopped` and wipes the aezeed held; a lock wipes it with the keys. The owner keeps the id of the read out only. **Built.** `faraday-session` `aezeed.rs`. The owner refuses a read before any work while a stick is attached or the self-test has not passed, as `main` opened the entry only when keys may load. |
| `ReadNode` | `from`: `NodeFrom::Aezeed` (the 24 words as typed and the aezeed's passphrase, `SecretText` copies of the page's fields, moved into the job and wiped as it ends) or `NodeFrom::File` (a held file's handle and, once the file asked for one, its passphrase; the bytes are copied from the session's files into a wiping buffer the job owns, never through the feature) | after the session's job `session.node`, `Result<Node, NodeRefusal>`: the node key (`faraday_keys::lightning::Node`, which wipes as it drops; the page holds it in a `Wiped` and drops it at a lock), or `Count` and `NotInList` (as `ReadAezeed`'s, before any job), `Asks` (the file is sealed and no passphrase was given: answered before any stretch, and the page asks for the passphrase alone), `Gone` (the file is no longer held), `Moving`, `Stopped`, `Refused` (a stick attached or the self-test not yet passed, before any work), `Aezeed` (the keys' own words: the aezeed's refusal worded by kind (`faraday_strings::bip::aezeed_error`: a wrong passphrase or not an aezeed, a word wrong or two out of order, a version Faraday does not read), a published sample node, a node the demo does not take) or `File` (the file's own refusal through `Keys::hsm_node`, the demo's included). The owner builds the job through `Keys::aezeed_job` or `Keys::hsm_job` (A35) and joins its read with `Keys::aezeed_node` or `Keys::hsm_node` on arrival; nothing is held by the session. A newer read, a moving session and a lock answer the read out `Stopped` and its late result is dropped (A22, A23); the owner keeps the id of the read out only. **Built.** `faraday-session` `node.rs`; Lightning node key sends it. |
| `HoldShare`, `ForgetSet` | `HoldShare`: one typed share of a SLIP-39 set (`SecretText`, any case and spacing, moved in). `ForgetSet`: none | `Result<(), ShareRefusal>` and `()`: the share is trimmed and lowercased as `main` did and held with the shares before it as Convert's source (`Keys::slip39_set_hold`), never as a key: the key list does not change, an aezeed held as the source is dropped, and the facts of the set (identifier, groups and the members typed, thresholds, whether it recovers) are read from the keys' view, so the answer carries none. Refused as `ShareRefusal::Refused`, in `main`'s words: a stick attached, the self-test not yet passed, Practice, a published sample's set on Mainnet, and SLIP-39's own refusals (a share that does not parse or has a bad checksum, one of another set, a member typed already, a member beyond its group's threshold); what was held stays. `Moving` for a moving session. A forget wipes and drops the set held and a lock wipes it with the keys. No job is run (no stretch or decryption: the shares' EMS is not opened), so the answer is at once, and the owner keeps nothing. **Built.** `faraday-session` `slip39_set.rs`. |
| `LoadVaultKey` | key record `record` of open vault `vault`, the `fingerprint` it showed when chosen, and the session `wallet` it is loaded for, if one | after the session's job `session.vault_key`, `Result<Fingerprint, VaultKeyRefusal>`: the key's fingerprint, or `Moving`, `Stopped` (a lock came first), `Gone` (no such open vault or key record, the vault closed or edited while the job waited, or the record's key is another than the one chosen, or is not that wallet's at the wallet's own path, public key and chain code both, or the wallet is gone), `SelfTest` (the self-test has not passed), `Keys` (the keys' own refusal: a stick attached, Practice, another network, a key held, which answers the held key as loaded). The owner refuses a stick or an early self-test before any work, builds the job over the record (`OpenVaults::load_job`, A35: the words with the passphrase the record stores, else the first one kept alone in an open vault for the words, or the master seed) and joins the key as `AddLoaded` does, so `KeyCame` is told and the keys' refusals stand; the vault is only read and stays open and unchanged. The owner keeps the id, the vault and its version and the fingerprint of the loads out only; a lock answers them `Stopped` and the late result is dropped (A22, A23). **Built.** `faraday-session` `vault_key.rs`. |
| `RecordSet` | `key` (a fingerprint) and `made` (`SetMade`: `Xor(XorFacts)`, `Slip39(Slip39Facts)` or `Slip39Rotated { old: Box<SetFacts>, new }`), the public facts of a set Convert made and saved (`faraday_convert::facts_of` works them out of the parts) | at once, `Result<(), RecordRefusal>`: `Moving`, `NotHeld` (no held key has the fingerprint; for a rotated set none records the set rotated), `Kept` (the key has a set of that kind: the first stays), `Unsound` (facts the vault's layout cannot hold), `SameIdentifier` (a rotated set that kept its identifier). The owner sets the key's record (`Keys::set_xor`, `set_slip39`, `replace_slip39`), as `main` did; a rotated set replaces the record of the held key whose set is the one typed in (identifier, exponent, thresholds, group count), and the fingerprint is not used. Public values only, no part or share. **Built.** `faraday-session` `records.rs`. |
| `KeepStrings` | `key` (a fingerprint), `set` (`faraday_vault::codex32::SetFacts`, the plan's set, public) and `strings` (`Vec<SecretText>`, the strings of it typed back and proved or made, moved in) | at once, `StringsKept`: `Kept`, `Nothing`, or `Differs` where one is not the string the key keeps in its place, and then none is kept or replaced; each is proved again to be of the key, with the key's own strings (`Keys::keep_codex32`), `set` becomes the key's where it knew none or another once strings of it rebuild the key, and a moving session, no such key and strings of another seed keep nothing (`docs/CODEX32.md` §9.5). **Built.** `faraday-session` `records.rs`. |
| `TakeString` | `wanted` (`WantedString`: the key's fingerprint, the plan's set and the share index asked for, public) and `strings` (`Vec<SecretText>`, the string typed and then any typed after it to prove it, moved in): the one codex32 string a backup's round after its lock lacks | at once, `StringTaken`: `Kept`, `OtherSeed`, `Unproved` (too few strings of the set are here, or the key keeps another in its place) or `NoKey`; proved with the strings the key keeps and the open vaults' (`OpenVaults::codex32_of_seed`), and only then is the plan's set the key's where it knew none or another; one not kept changes nothing (`docs/CODEX32.md` §9.5). **Built.** `faraday-session` `records.rs`. |
| `Follow(Network, Losses)`: the network, and the asker's own losses, which it carries | | `Result<Followed, Refusal>`: `Same`, or `Moves(Network)` where the empty session moves (§7.4) |
| `Sign` | PSBT (`Bytes`), the spend's MuSig2 round (`Option<faraday_psbt::MusigSession>`), and `accepted`: the holdable dangers the person held past on Review (`Vec<faraday_psbt::WarningKind>`, F136) | after the session's sign job, `Result<Signed, NotSigned>`: the PSBT and the round, moved back, with what the signing did (`faraday_psbt::SignResult`); on a refusal the round, moved back, and why (`SignRefusal`). A lock that drops the job and then stops is answered `Stopped`, and the round does not come back: its nonces went with the job and are never used again |
| `SignMessage` | where it signs (`MessageAt`: a single-key wallet's receive address by its index, or a loaded key's address at its full path), the message (`Text`, a copy of the feature's) and the format (`faraday_psbt::message::Format`: BIP-137 or BIP-322 simple) | after the session's job `session.sign_message`, `Result<faraday_psbt::message::Signed, MessageRefusal>`: the address, the signature and the format (§7.4), or why not: `Stopped` where a lock dropped the job and then stopped |
| `Draw` | what for, how many bytes | `Result<Bytes, NoRandomness>`: `n` bytes, one pooled answer for every 32, at most 26 answers |
| `Seed`, `AddOwn` | the adapter's entropy; the person's own accumulator | `()` |
| `PutOutbox`, `TakeFile`, `RemoveFile`, `RenameFile`, `MarkWritten`, `ToFiles` (a file of the Outbox moved to Files as it is, over one of its name there) | the file's bytes (`Bytes`); `PutOutbox` also `admit: Admit`, the person's hold (`Held(Consent)`, F129, "Hold to save without encryption") or what the public file is (`Public(PublicFile)`, 05 R21a) | `Result<FileId, Refusal>`; `TakeFile` the bytes |
| `ReadFile` | the file's handle | `Result<Bytes, Refusal>`: a copy of the bytes, the file stays listed; the asker keeps only what it shows (size and SHA-256) and lets the bytes drop |
| `ReadTimestamp` | the file's handle | `Result<Bytes, Refusal>`: a copy of the bytes of a held file that `timestamp_file` says is a whole proof or a block header, though it is marked secret for being binary; refused, with no byte, for any other file. **Built.** |
| `HeldIsDigest` | the file's handle, the hash (`HeldHash`: SHA-256, SHA-1 or RIPEMD-160) and the digest (`Vec<u8>`, of that hash's length or the answer is `Neither`) | `HeldDigest`: `Whole` (the whole file's hash under that kind is it, checked first as `main` did), `Text` (SHA-256 only, as `main` read text: the file's text is it in 64 hex digits of either case with white space around), `Neither`, or `Gone` (not held); read in place, no byte comes out, so a file held as a secret (a key line, a binary file) is compared without being read by the asker. A file over 3 MiB is hashed as the session's job (`session.held_hash`, a copy of the bytes for the job's time only, answered when it ends, or as `Gone` by a lock that comes first), as `main` hashed it in the background. **Built.** |
| `PutOutboxBeside` | the file's name, bytes (`Bytes`) and `admit` as `PutOutbox` | `Result<Placed, Refusal>`: the file's handle and the name it has |
| `PutOutboxOver` | as `PutOutboxBeside`, and `copies`: the SHA-256 of each earlier copy it may replace | `Result<Placed, Refusal>`: the file's handle and the name it has |
| `PutInbox` | the file's name and bytes (`Bytes`) | `Result<Arrived, Refusal>`: the handle, the name it has and whether it was listed, listed already or kept under another name |
| `Hold`, `Release` | the key; `Release` says a copy of it is written, and releases the key of its words alone with it, never another passphrase of them. A key is held too while an open vault's record of its words says its backup is pending (whichever passphrase the record stores) or a plan there names it, unless its copy is written since power-on; a vault that closes leaves that hold. Every seal marks the records of the held keys' words, and `Changed::HeldReleased` takes the mark off the records the copy covers | `()` |
| `HoldToFlow` | the keys whose hold a wallet's backup flow keeps from its Lock and write to its last stick: they sign nothing, and no vault's record says it (`Changed::HeldByFlow` takes the marks off before the answer, and the vault owner tells each vault it took one off, `Changed::Edited`, so that the session holds no other key of those words by it at the seal). Sent again before the lock of a round that added a vault, for the old mark that vault may have; a key among them whose copy is written already is told so too, and is not held by it | `()` |
| `ReleaseAway` | the fingerprints of the keys a backup flow kept and that are not in the session, once every stick is written: the holds the flow kept of them end and their copies count as written, so that each signs when it is typed in again; a hold no flow keeps stays | `()` |

```rust
/// A key as it comes in: each variant a wiping type, moved in (K-3).
pub enum KeyInput {
    Words(SecretText),
    Seed(Bytes),
    Xprv(SecretText),
    Shares(Vec<SecretText>),
    Codex32(faraday_keys::CodexKey),
}
/// F254's sheet: the wallet of several keys the person is shown before it comes in. The
/// session checks it again at `ConfirmWallet`.
pub struct Confirm { pub policy: WalletPolicy, pub name: Option<Text>, pub source: WalletSource }
pub enum AddRefusal { Unconfirmed(Confirm), Refused(faraday_keys::Refusal) }
/// `Sign`'s answer. `MusigSession` is `faraday-psbt`'s: never `Clone`, its secret nonces wiped
/// when it drops, each taken out by value when it signs. `signing` is public: each signature
/// written with the input and the fingerprint that made it (`signed_inputs`, what Spend shows as
/// signed here), the public nonces written for this device's keys (`nonces_written`, what a
/// version 2 file's older nonce is replaced by), `nonces_shared` and `complete`.
pub struct Signed { pub psbt: Bytes, pub round: Option<faraday_psbt::MusigSession>,
                    pub signing: faraday_psbt::SignResult }
/// `Sign`'s refusal: why, and the round moved in, moved back whole (`main` put the round back
/// from every answer and took it only once no refusal was left).
pub struct NotSigned { pub why: SignRefusal, pub round: Option<faraday_psbt::MusigSession> }
/// Why `Sign` signed nothing: `main`'s refusals of the Sign press and of `Session::sign_job`,
/// typed. Public data only.
#[derive(Clone, PartialEq, Eq)]
pub enum SignRefusal {
    BackupFirst(Vec<Fingerprint>),  // the signing keys held for their backup (`sign_here_backup_first`)
    NoSigningKey,                   // no key the session holds signs this PSBT (`wallet_no_signing_key`)
    NoRandomness,                   // the PSBT has a MuSig2 input and the session is not seeded (`no_randomness`)
    OtherAmounts,                   // signed before with other amounts, or none for an input (§7.7, `amounts_refused`)
    Keys(faraday_keys::Refusal),    // `Network` (§7.4); `SigningUnavailable` is the `fault`
    Psbt(faraday_psbt::Error),      // the signing's own refusal (`main`'s `sign_error_text`)
}
/// `SignMessage`: where it signs, the message and the format.
pub struct SignMessage { pub at: MessageAt, pub text: Text, pub format: faraday_psbt::message::Format }
/// Where a message is signed: `main`'s two ways in.
#[derive(Clone, PartialEq, Eq)]
pub enum MessageAt {
    /// Receive address `index` of a single-key wallet (`main`'s `Session::sign_message`): Sign a
    /// message's own wallet and index, and a find on such a wallet's receive chain. The receive
    /// chain only, held by this type: a wallet's change address is signed as `Key`.
    Wallet { wallet: WalletId, index: u32 },
    /// A loaded key's address at its full path, found by Check an address (`main`'s
    /// `Session::sign_message_at`, `MessageAt`): a single-key wallet's change address, or an
    /// address of a key's standard account outside any wallet. `address` is the address found.
    Key { fingerprint: Fingerprint, path: faraday_bip::bitcoin::bip32::DerivationPath,
          script: faraday_bip::keys::ScriptType, address: Text },
}
/// Why `SignMessage` signed nothing: `main`'s refusals of its two signing calls and of the
/// press, typed; `faraday_keys::Refusal` has no case for most, as with `PutRefusal`. Public data
/// only.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MessageRefusal {
    Held(Fingerprint),          // the key is held for its backup (`message_waits_backup`)
    Gone,                       // no wallet under the handle (`wallet_no_such_wallet`); also `fault`
    NotSingle,                  // not a single-key wallet, or its policy names no key
    NoFingerprint,              // the wallet's key has no master fingerprint
    NoOrigin,                   // the wallet's key has no origin path
    NotLoaded(Fingerprint),     // no key of that fingerprint in the session
    Index,                      // an index of 2^31 or more (no normal child)
    NotYourKey(Fingerprint),    // `Wallet`: the key signs for another address than the wallet's
    CannotDerive(Fingerprint),  // `Key`: the key gives no public key at the path
    NotThisAddress(Fingerprint),// `Key`: the key gives another address at the path
    Format(faraday_psbt::message::Error),   // the signing's own refusal (a format the script cannot sign)
}
```

**Built:** Keep this key (Check a seed) is `KeepCheck`: the check the flow's store gave up (`Keys::check_take`, one opaque `TakenCheck` moved, never copied; the flow's store holds no check after) is moved in and loaded as `check_keep` did (`Keys::keep_taken`: `add_words_with` / `add_seed`, a codex32 set's facts and strings kept, and for a set finished with an open vault's strings `check_keep_codex32`'s refusal of a set whose seed is not the key checked). It is refused as Add a key refuses (a stick attached, not a sample in the demo, already held as `Duplicate`, a session that is moving) and the check comes back in `NotKept` for the flow to hold again, except for a session that is moving (or a change that faults), where the check is dropped and wiped, since the lock that follows wipes everything; `Done::KeepCheck` carries the handle, `KeyCame` goes out. `AddKey` with the words stays for a flow that holds them itself.

**Decision: the MuSig2 round a spend keeps is the domain's `faraday_psbt::MusigSession`,
moved into `Sign` and back in `Signed`.** Reason: it is the type that already holds the secret
nonces, wipes them and lets none sign twice (`main`'s `core/faraday-psbt/src/musig.rs`). Turned
down: a kernel wrapper type, a second place for the same rule.

The vault owner's changes, from the inventory's writes into an open vault from outside the vault
area (`features/child-keys.md`, `silent-payments.md`, `secrets.md`, `wallet-backup.md`,
`tools.md`'s Lightning), and the nonce checks' notes (`decode.md`, `spend-signing.md`):

| Change | Moves in | Done |
|---|---|---|
| `Put` | the vault (`None`: the current one), a record (`faraday_vault::Record`, which may hold a secret) and `also` (the person has said yes to saving a codex32 share beside one the vault holds) | `Result<(), PutRefusal>`: `NoVault` (none open, or not the one named), `NoRoom` (the vault is full), `Unwritable` (read-only, being sealed, or a record the seal refuses), `Holds` (the vault already holds the key), `AsksFirst` (a codex32 share where the vault holds a share of the same set at the same index (the same threshold, identifier, share index and key) under another string, sent without `also`: nothing is written, and the caller asks and sends it again with `also`), `Short` (memory is short: the MiB the copy, or the seal where that needs more, takes, by `faraday_kernel::vaults::short_need_mib`; the caller asks `faraday_port::ask::Memory` and words both figures through `faraday_present::memory_short`, and every page words the refusal through `faraday_present::vault_put::put_words`); the vault owner writes it as `main`'s `vault_push_in` did, asking first where it asked and counts the vault as changed only where it wrote; the vault owner's own enum in `faraday_kernel::vaults`, since `faraday_keys::Refusal` has no case for either |
| `Close` | `seal`; the runtime's alone (above) | `()` |
| `Plan` | a wallet's backup plan to save (`PlanSave`) or its notes to edit (`PlanNotes`), boxed in `PlanChange` | `Result<(), PlanRefusal>`: `NoVault`, `Unwritable` (locked or read-only), `OtherOrder` (a vault keeps the plan for the other key order), `NoRoom`, `Short { need, free }` (memory is short for the count; nothing is said full for it); one refusal writes nothing anywhere (§6) |
| `BackupSave` | Back up's **Save into** (`BackupSave`, boxed): the open vault, the wallet, everything the plan puts in the vault (`Need`) with where each is written from (`SaveFrom`), what this backup wrote there before, what the plan keeps out of the vault (`Bars`), whether the person said yes to replacing strings, what the person left out of a seed's record (its codex32 set, its BIP-85 origin), and the plan where the vault keeps a copy | `BackupSaved`: what the vault holds after it, read back (`KnownRecord`: each record's name, what is known of its secret and whether it is held elsewhere), what of that this backup wrote, and why it does not hold everything (`BackupRefused`: the vault's name and `BackupRefusal`: `Put(PutRefusal)`, `Plan(PlanRefusal)`, `Lacks(Gap)`, a part that is missing or not known to be the plan's, or `Holds`, what the plan keeps out of it); a plan kept for the other key order refuses before anything is written; each part the vault does not hold, the plan last, and a refused put stops there with what was written before it kept; what this backup wrote and the plan no longer puts there, and a codex32 string only another vault is to hold, are taken out where the secret is held elsewhere and no other wallet there may need it, and a string of a set rotated away once its key is loaded; the vault is counted changed where anything was written. **Built.** `faraday-vaults` `backup_save.rs`. |
| `BackupLock` | Back up's **Lock and write**, asked before the checklist is handed over (boxed): each vault of the plan by its number and identifier, what the plan puts in it and keeps out of it and what this backup wrote there, and the plan, saved first into each that keeps a copy | `Result<(), LockRefused>`: `NotOpen`, `Lacks` (the vault and the first thing missing or not known to be the plan's), `Holds` (the vault holds what the plan keeps out of it) or `Vault` (a vault that cannot be sealed, and why), and none is marked; else every one is counted changed, so that the lock writes its file. **Built.** `faraday-vaults` `backup_save.rs`. |
| `PutEvery` | a backup flow's **Make** (`docs/BACKUP-FLOW.md` §4.4) and its round's **Copy the key** (§15.8): the open vaults the key goes into and the key (`EveryKey`): one made (`Made`, a `faraday_keys::vault::MadeKey`), or a GPG or Secure Boot record an open vault holds (`From { vault, record }`); each vault takes a copy | `Result<(), PutEveryRefused>`: the name of the vault that refused and why (`PutRefusal`); every vault is checked first (open, not sealing, not read-only, not already holding the key: `Holds`, a GPG key by its primary fingerprint, Secure Boot keys by their owner GUID; a `From` whose vault is not open or whose record is neither is `NoVault`), then written in turn with every check of a `Put`, and a refusal takes back the copy each vault before it took, so the key is in every vault given or in none (`faraday-vaults` `put_every.rs`) |
| `WalletCopy` | a wallet's **Copy the key** in the round after the lock (`docs/BACKUP-FLOW.md` §15.8; boxed; the backup flow gives it): public facts only: the wallet by its id (its checksum where the flow kept none), every vault of the plan by its identifier and whether it was added, the plan's shape and answers, each seed's fingerprint without its passphrase, what each vault held before the flow, and the seeds asked about with the fields left out | `Result<WalletCopied, CopyStop>`: what each added vault held before the copy and the keys another wallet's record in it names, for the flow to keep; or the one reason nothing was written: an added vault locked, a plan for the other key order whose shares the copy would drop, a seed on paper only, no description, or none to write the plan with, a passphrase or a codex32 string that is not here or cannot be told from another, another string under the name of the plan's, what the plan took out of a vault and nothing else here holds or another wallet there may need, a key only another vault is to hold, seeds to ask about first (`CopyAsk`), or the vault that does not take its result (`PutRefusal`). The owner finds the records itself, checks every open vault of the plan with room for its plan's `seals` lines, then writes every added vault and the answers into each plan (`faraday-vaults` `wallet_copy.rs`) |
| `LetGo` | the vaults a backup flow's plan let go of after its key was made (`docs/BACKUP-FLOW.md` §4, "Removing a place"), each by its identifier and whether it was there before the plan, with the open vault still in the plan that holds the key and the record's place there | `()`: the key is taken out of each that is open; one made for the plan that holds nothing else but its name, amounts and nonce entries is closed unsealed and its files leave Files; nothing is done where the vault named as keeping the key does not hold it, to a locked vault, or to a key the person moved into the vault and not sealed there yet, and a vault an item was moved into or out of since is not closed (`docs/VAULT.md` §7.2; `faraday-vaults` `let_go.rs`) |
| `FlowUnlock` | a backup flow's **Unlock {vault}** (`docs/BACKUP-FLOW.md` §4.3): the vault file of the inbox or the outbox, its name and the passphrase typed | `Result<VaultId, UnlockAnswer>`: the vault opened, or why it stays locked (`Wrong`, `Refused` with the fact, `Ended` where a second ask replaced it, `Another` where the file opened as another vault than the identifier the ask gives, or as another vault of the plan: that vault, which this unlock has just opened, is closed again, it alone, unless it was itself edited since; signed amounts and nonce entries that wait for a seal are no edit of it and go on waiting); a vault already open from the file is named at once; the unlock is the Files area's import's (`faraday-vault-unlock`'s `Import`), answered once by the change's id and for its file, and it ends on the flow's card, with no contents shown or offered (`faraday-vaults` `flow_unlock.rs`) |
| `FlowCreate` | a backup flow's **Make {vault}** (`docs/BACKUP-FLOW.md` §4.3, §15.8): the plan's name for a vault not made yet | `Option<FlowCreated>`: the vault made, by its identifier and its file in the Outbox, told once it is made and before its one unlock (F301), or `None` where the form or the vault pages were left, a second ask replaced it, or a vault is being made already; the owner opens Make a new vault under that name and asks for its page (`Top::VaultsAndBack`), and the page that asked is shown again when the vault is open or its unlock is left. **Built.** |
| `NoteNonces` | a transaction's id (`tx: [u8; 32]`) and the entries its nonce check found valid (`Vec<NonceEntry>`) | `()`: answered also when nothing is kept (the setting off, no vault open, nothing new); §7.5 |
| `NoteAmounts` | a transaction's hash (`tx: [u8; 32]`) and the amounts its inputs stated (`Vec<u64>`) | `()`: answered also when nothing is kept (the transaction already noted); §7.7 |
| `OnStick` | a vault file's SHA-256 (`sha: [u8; 32]`) and the label of the stick the stick visit wrote it to or read it from (`label: Text`) | `()`: kept until power-off, the newest label for each SHA-256 (`vaults.on_stick`, 05 §7.4) |
| `RaiseLabels` | a silent payments wallet's policy (`WalletPolicy`) and the label count handed out (`u32`) | `Result<(), LabelsRefusal>`: `NoVault` (no open vault holds the wallet's record) or `NotAll` with each vault not raised and why; §7.6 |
| `KeepTicks` | a wallet's policy as the session holds it, the policy a register sheet asked about and one flag per key of it (boxed in `Change`) | `Result<(), TicksRefusal>`: `NoVault` (no open vault holds the wallet's record) or `NotAll` with each vault not written and why (`ReadOnly`, `Sealing`); the person is told nothing of it, as on `main`; §7 "The register sheet's key ticks" |
| `SetTick` | a wallet's policy as the session holds it, the place of one of its keys and whether the person ticked it on or off on the wallet's card (boxed in `Change`) | `Result<(), TicksRefusal>`, as `KeepTicks`'s; each open vault's record of the same wallet sets or clears that key, matched by the key itself, never by its place, its other ticks kept (`faraday-vaults` `hand_tick.rs`); the person is told nothing of it, as on `main`; §7 "The register sheet's key ticks" |

The settings owner's change is `Set(Choice)`, one choice of `Settings` (`IdleLock`, `IdleOff`,
`QrFrame`, `Zone`, `Appearance`, `Scale`, `Rotation`, `SealAmounts`, `NonceHistory`), answered
`()`; Faraday Demo's Settings page and Set the time are the owner's own pages and change it in its
`update`, and the Starter's Appearance sends `Set` (section 06 §4.1).

- Built: every change's `From`, `take` and `fault`, by the kernel's `change!` macro, which names the owner's variant. `take` reads the owner's `Done` variant of the change's own name and gives any other back; `fault` is the answer a change gets when its owner answered with another kind, or when the runtime could not give it to its owner (its owner has no state: noted and answered at once, so the flow that sent it never waits for ever; `ChangeFor::into_kept`, `Fault::Unanswered`): `()` for the changes whose `Done` is `()`, `Draw` gives `NoRandomness::System`, `Put` gives `PutRefusal::NoVault`, `Sign` gives `NotSigned { why: Keys(SigningUnavailable), round: None }`, `SignMessage` gives `MessageRefusal::Gone`, and every session change whose answer holds a `faraday_keys::Refusal` gives `Refusal::Unfinished` (`AddWallet` as `Refused(Unfinished)`, `KeepCheck` as `NotKept { why: Unfinished, check: None }`, `Compare` as its comparison of it), the refusal that says the change did not finish and nothing was done, never `NoSuchFile`, which is untrue for `AddKey`, `Follow` and the rest.

### 7.4 Four cases worked through

**Adding a wallet from Make a new wallet.** Continue on Keys sends
`change(session::AddWallet { policy, name: None, source }, Making { ticket }, Own::Added)` and
sets the step running. The session's update checks the policy against its keys and network (a
network of another kind is refused; only `Follow` moves the session, below) and answers.
`Own::Added(making, Ok(id))` moves the flow to Check; `Err(Unconfirmed(c))` keeps it on Keys with
the confirm sheet open, whose Confirm sends `ConfirmWallet(c)` (F254: a wallet of several keys
comes in only through the sheet that shows its keys); any other `Err` stays on Keys with the
refusal shown.

**Moving an empty session to another network** (`main`'s F81: a wallet or a transaction of
another network moves a session that holds no key and no wallet, is not in Practice, and whose
product offers that network's mode). A feature that takes in something on a network of its own (a
wallet; a cosigner's account key in a slot of Make a new wallet; a PSBT opened in Spend) sends
`change(session::Follow(network), ..)` before the change that takes it. The session answers once,
first, and in the same update:

```rust
/// `Follow`'s answer (the kernel's `shared::session`): `Done::Follow(Result<Followed, Refusal>)`.
pub enum Followed {
    /// The network is of the session's kind: go on and send the change that takes it.
    Same,
    /// The session moves: the scope restarts in this network's mode (section 05, §1.1).
    Moves(Network),
}
```

- `Ok(Same)`: the network is of the kind of `view.mode.network`.
- `Ok(Moves(network))` when all of these hold: the session holds nothing the restart would lose,
  so it loses nothing the Lock sheet would have listed: no key, no wallet, no file of a kind a lock
  drops (`features/files-inbox.md`), none of the session's own holds (the person's own
  randomness, a wallet waiting on its confirm sheet, a key's backup hold left after the key was
  removed), and no `Holds::asks_first` in `view.facts.holds` but the asker's own, which
  `Follow`'s losses name because it carries them across the move (an open vault with unsealed
  changes, or another flow's keys kept nowhere, refuses; Make a new wallet's own keys kept nowhere
  do not). A backup under way (`AtLock::lost_by_move`: a backup flow's key made and not all
  written, shown or beside, or a hold it carries for one) does not refuse: the move's lock carries
  its entries (05 §7.3), and only a change of mode the person chose drops them. A secret typed in
  another flow
  (`Holds::typed`) does not refuse. The owner's call, 2026-11-30: `main`'s empty test counted keys
  and wallets alone because `main` moved in place, and a move here is a sealing lock with no sheet; `view.mode.practice` is false; `view.mode.offered` has the
  network's mode (§11; a network's mode is never Practice); no move was answered in this build.
  The session then returns `Out::Top(Top::ModeMove(index))` after the `Done`, and the runtime
  restarts the scope in that mode (section 05, §1.1).
- `Err(Refusal::Network { offered, loaded })` otherwise, naming both networks, as now.

On `Ok(Moves(_))` the feature keeps what it took in for its carry (section 05, §7.4) and asks
nothing more. Spend opens a PSBT as it is offered and sends `Follow` beside the opening, as
`main` followed at the read: there is no change that takes a PSBT into the session, and a refusal
leaves the spend open to be refused at `Sign`, naming both networks; on `Moves` the open spend goes
with the scope and the PSBT is carried. Once it has answered `Moves`, the session refuses `AddKey`, `AddWallet`,
`ConfirmWallet` and `Follow` with `Refusal::Moving` until the scope ends, which is within the same
event (section 05, R7), so nothing comes into the session that the restart would drop. In the next
build `view.started` is `Started::Moved` (`Rebuilt` after a failed keep, section 05 §7.6); the
feature takes its entry at start and returns `Out::Open` of its page among its start's effects,
handled as one event after every start (section 05, §7.5 step 4), as Back up is opened by
`Out::Open(Page::Backup)` (§6.1); it then takes the item in again as if it had just been offered: it sends `Follow` (now `Same`) and then
its change. So a wallet of several keys is shown on F254's confirm sheet once, in the new mode, and
nothing comes into the session at start without the change. Restore, which has no change at start
(its `AddWallet` comes at Make the wallet), sends no `Follow`: it reads the carried entry again on
the session's network and refuses one still of another network. `AddWallet`, `ConfirmWallet` and
`Sign` never move the session: a network of another kind is refused with `Refusal::Network`
(`Sign`: `SignRefusal::Keys(Refusal::Network { .. })` in `NotSigned`),
whichever feature sent them.

**Decision: the move is a restart of the scope with no sheet, and the item that asked for the
network crosses it.** Reason: since the network is fixed for a build of the scope (§11), a move is
a mode change, and a mode change is a lock; on an empty session that lock loses nothing, so, as
`main` moved in place with no lock (F81), the person sees no question and ends on the item they
offered, in the new mode. Turned down: the mode change's Lock sheet ("Change to X?", then a restart
and the item offered again), which asks a question with nothing to lose behind it and makes the
person scan or open the item twice.

- **Rule A36.** Only a feature that carries what it took in (a row of section 05 §7.4's table)
  sends `session::Follow`, and on `Ok(Moves(_))` it keeps that item in its state in the same
  update that reads the answer (a `Then` would queue behind the lock and be dropped) and puts it
  at its next `carry`. Held by an
  update test of each such feature (a `Moves` answer, then `carry`, puts its entry; a start with
  the entry sends `Follow` and its change again; Restore's, that a start with the entry reads it
  on the session's network, its slots open on Seeds) and an update test of the session's `Follow` per
  answer and of `Refusal::Moving`.

**Open:** built: `Followed`, `Mode::offered` (read by the settings owner's mode sheet), the
session's `Follow` and `Refusal::Moving`, `Top::ModeMove` with `Root::mode_moved` and the runtime's
queued lock (R27), `Started::Moved` (no Locked sheet), the products' `Root::mode`, which reads the
mode the settings owner carried (MODES §4), Make a new wallet's carry row (section 05 §7.4: a
cosigner's key on another network moves an empty session, and the flow opens again at its keys
with the key offered again), Spend's (a PSBT of another network moves an empty session, and Spend
opens again with the PSBT), Restore's wallet offered (section 05 §7.4: a whole description of
another network, scanned or from Files' Load the wallet, moves an empty session, and Restore opens
again on its slots), and a backup under way carried by the move. Not built: the
other features that take in a wallet send no `Follow` (the Core wallet import reads only a file of
the mode's network, and its file is one a lock drops; the descriptor calculator adds a typed
descriptor), so each stays refused (A36).
A build that began as `Moved` answers no `Moves` (the refusal naming both networks), so a move
never repeats.

**Signing with a MuSig2 round.** Sign here in Spend sends
`change(session::Sign { psbt, round: state.musig.take(), accepted: state.held.clone() }, Signing { spend, ticket }, Own::Signed)`.
`accepted` is what the person held past on Review (F136; `main`'s `SpendState::held`, from
`Inspection::holdable`), and empty where nothing was held. The session inspects the PSBT against
the keys and every wallet policy it holds, as `main`'s `Session::sign_job` did (a derivation per
key and the inspection, under `ctx.compute`; `main` reused Spend's inspection where it was current), and refuses at once
(`Done`), in this order, as `main`'s Sign press (`sign_here`) and `Session::sign_job` did:

| Refusal | When | `main` |
|---|---|---|
| `Keys(Network { .. })` | the PSBT is on a network of another kind (§7.4 above) | |
| `BackupFirst(fps)` | a key the inspection names (`participating_keys`) is held for its backup: every such key, in that order | `sign_here_backup_first` |
| `NoRandomness` | an input of the PSBT has a MuSig2 field (`main`'s `spend_opens_round`) and the session is not seeded (`Read::seeded`) | `no_randomness` |
| `OtherAmounts` | the same transaction was signed before and now states other amounts, or states no amount for some input (the unsigned transaction's hash is known to `view.vaults.amounts().knows(..)`), with no override; compared against §7.7's `Amounts` through `refused(..)`, whatever the setting says. A transaction never signed here and missing an amount is not refused for it. Built (§7.7) | `sign_here_this_transaction` (`amounts_refused`) |
| `NoSigningKey` | no key the inspection names is held by the session | `wallet_no_signing_key` |

The signing keys are the inspection's `participating_keys` that the session holds, as in `main`.
`wallet` names the spend's wallet; the signing does not read it, and a wallet no longer in the
session refuses nothing, as `main`, whose signing named no wallet. Otherwise the session builds
`faraday_keys::job::SignJob` from its masters (`Arc`, never a copy), with `accepted` as given and
the pass's seed: on every pass of a seeded session, 32 bytes drawn from the session's seed and a
count of the passes it kept (`main`'s `Fresh::sign_seed`, "faraday sign seed"), so a nonce shared
again is never the one shared before; none while the session is not seeded. The seed feeds only
the MuSig2 nonces (`faraday_psbt::sign`; a Schnorr signature's auxiliary randomness is its own). It returns a job whose answer becomes
`Fx::Done(id, Ok(Signed { psbt, round, signing }))`, or, where the signing itself refuses,
`Err(NotSigned { why: Psbt(e), round })`. The domain refuses a kind in `accepted` that no hold
accepts and every danger `accepted` does not name (`faraday_psbt::sign`), so the session passes it
on unread. Every refusal moves the round back in `NotSigned`, the ones at once included, as
`main` put the round back from every answer; on a refusal the PSBT is not answered, and Spend's
own stays as it was before the press (the job's copy is dropped, as `main`'s `sign_end` kept
nothing of it). `signing` is the job's `SignResult` whole, as `main`'s `signed` read it: Spend
takes the fingerprints that signed from `signed_inputs` (`main`'s `signers_of`) and replaces this
device's older nonces in a version 2 file by `nonces_written`. The round's secret nonces move
from Spend's state into the job and back into Spend's state in the answer; nothing of them is
kept by the session. Spend's `Own::Signed` compares the ticket (§8.1) and keeps the round until
every nonce has signed.

**Decision: `Sign` answers `Result<Signed, NotSigned>`, the refusal a type of the kernel's
(`SignRefusal`) that carries the round back.** Reason: `main`'s refusals of the press and of the
signing (a key held for its backup, no signing key, no randomness, the PSBT crate's own error) have
no case in `faraday_keys::Refusal`, and a round moved into the change must come back whatever the
answer. Turned down: new cases in `faraday_keys::Refusal`, the key store's own enum, which would
still drop the round on a refusal.

**Signing a message.** Sign in Sign a message (`faraday-messages`, inventory
`features/messages.md`) sends
`change(session::SignMessage { at, text, format }, Signing { ticket }, Own::Signed)`, `text` a
copy of the message in the feature's state. `at` is `MessageAt::Wallet { wallet, index }` for the
wallet and index chosen, and for a find on a single-key wallet's receive chain; it is
`MessageAt::Key { .. }` where Sign a message was opened from Check an address's find of any other
address of a loaded key (`main`'s `SignAt::Key`): a single-key wallet's change address, at the
wallet key's origin, then `1`, then the index, or an address of a loaded key's standard account,
at the account's path, then the chain, then the index. The session's update refuses at once, in
this order, as `main`'s press (`message_refused`), `Session::sign_message` and
`Session::sign_message_at` do:

| Refusal | `at` | When | `main` |
|---|---|---|---|
| `Gone` | `Wallet` | no wallet under `wallet` | `wallet_no_such_wallet` |
| `NotSingle` | `Wallet` | the wallet's policy is not a single key, or names no key | `wallet_messages_are`, `wallet_the_wallet_has` |
| `NoFingerprint` | `Wallet` | its key has no master fingerprint | `wallet_the_wallet_s_xpub` |
| `Held(fp)` | both | the key of that fingerprint is held for its backup (`KeyView::held`) | `message_waits_backup` |
| `NotLoaded(fp)` | both | the key store holds no key of that fingerprint | `wallet_the_wallet_s_key`, `message_key_not_loaded` |
| `NoOrigin` | `Wallet` | its key has no origin path | `wallet_the_wallet_s` |
| `Index` | `Wallet` | `index` is 2^31 or more | the child number's own error |

Otherwise it returns a job of kind `session.sign_message` (`Job::new`, neither quiet nor heavy:
the busy line shows it), whose input is moved in: `Keys::job_view()` (the masters behind their
`Arc`), the key's place, the path, the script type, the session's network, the text and the
format, and for `Wallet` the wallet's policy (public), for `Key` the address found. For `Wallet`
the path is the key's origin, then `0`, then `index` (the receive chain only); the job signs
(`Keys::sign_message`) and works out the wallet's receive address at the index
(`WalletPolicy::address_at(c, network, false, index)`), and answers `NotYourKey(fp)` where the
address signed for is not it. For `Key` the job first works out the address the key gives at the
path on the session's network (`Keys::xpub_at`, then the script's address): `CannotDerive(fp)`
where it gives none, `NotThisAddress(fp)` where it is not the address found; it then signs, and
answers `NotThisAddress(fp)` where the address signed for is not the one found. Either answers
`Format(e)` for the signing's own refusal (a format the script cannot sign, `UnsupportedFormat`
among them), and the `Signed` otherwise. When the answer comes the session reads the key's hold
again and answers `Held(fp)` in its place if the key is now held; then it returns
`Fx::Done(id, ..)`.

What is kept: nothing. The session keeps no message, signature, path or job input; the text and
the `Arc`s drop with the job's input, and `Text` wipes as it drops. The answer is public (the
address, the signature, the format), and the feature keeps it in its own state. The feature takes
a new ticket at every edit of the address, the text or the format, so an answer to an earlier
choice is dropped (§8.1), as `main` drops a signature at any change before it. The feature offers
the formats its address's script can sign (`main`'s nested and legacy wallets open on BIP-137);
the session does not check the pair, and the domain refuses one it cannot sign. A wallet and an
address found are on the session's network, so `SignMessage` sends no `Follow`.

**Decision: `SignMessage` is a change to the session that signs on a job, as `Sign` does.**
Reason: the hold for a key's backup is the session's rule, so the session refuses there, once,
for every caller; and a key derivation, a signature and an address derivation are elliptic-curve
work that, as a job, uses the masters behind the same `Arc` as `Sign` and keeps the owner's
update out of it. Turned down: `main`'s call in the press's own update with the compute token,
which A35 now refuses (`Keys::sign_message`), since a feature would sign past the session's
refusals.

**Open:** built: the refusal to sign the same transaction again with other amounts (`Sign` reads §7.7's `Amounts`). The note after the answer is Spend's, built.

### 7.5 The nonce history

The nonce check refuses a signature whose key used the same nonce over another message, in this
session or one before it (F227; inventory `features/decode.md`, `spend-signing.md`,
`settings-time.md`'s What is remembered). What it compares against is the nonce history: the
entries each open vault holds in its nonce records (`docs/VAULT.md` §7, record type 17,
`faraday.nonces.{tx}`), and the entries noted here since, waiting for a seal.

**Decision: the nonce history is the vault owner's, held in the vault composite's state
(`faraday-vaults`) beside the open vaults.** Reason: its whole life follows the open vaults: it is
read when a vault opens, written when a vault is sealed, and let go when the vault closes; and a
feature may not write a vault record itself. Turned down: the session, which holds no vault
record and would have to follow every open and seal; and a copy in the nonce check's own crate,
which needs an edge to `faraday-vault` it does not have and leaves the seal no way to write it.

**Decision: the history's types (`NonceEntry`, `Nonces`, `Before`, `History`) are the kernel's
(`shared::vaults`, §7.2).** Reason: the vault owner and the features that read it (Decode,
Spend) cannot depend on each other, and both reach the kernel. Turned down: the types in Decode
with an edge from the vault owner to a feature, which `lint-layers` refuses. `NonceEntry`'s
makers from a verified signature and a verified MuSig2 partial (`main`'s `of_signature`,
`of_partial`) stay with the nonce check's code; the record's codec (`main`'s `record_of`,
`from_bytes`, `title_of`, `is_record_title`) is the vault owner's, in `faraday-vault-seal` beside
the plan's, since only the owner reads and writes the record.

**What `View` lends.** `view.vaults.nonces()` answers what a check asks: was this nonce used
before, and where. `used_before` gives `Some(Before::Vault(id))` for an entry an open vault holds
under the same key and nonce over another message, `Some(Before::Here)` for one noted here and
not yet sealed, and `None` otherwise; the inputs that carry the key are the check's own, as on
`main`. `history()` gives the line under the check's headline: `Off` (the setting off or no
vault open: nothing compared), `Clean { vaults }`, or `Unread { vaults, records }` where nonce
records of an open vault do not read (amber, not a refusal). `remembered()` is the count the
Settings page's What is remembered card shows. A check that runs in a job takes the copy with it;
its answer carries the `generation` it was made at, and a check made at an older generation is
compared again.

**What fills it.**

- A vault opened, with the setting on: when its Unlock or Create child reports it open (the
  step where the owner sends `Changed::Opened`), the owner reads its nonce records into `held`, one map per vault, and counts its unreadable custom values whose
  title is a nonce record's (`is_record_title`). A vault whose custom data is read-only or
  ambiguous gives no entries. The read is a walk of the vault's records in `update`.
- `NoteNonces { tx, entries }`, with the setting on and a vault open: the entries of `tx` not
  already noted join `pending`, by transaction. `pending` holds at most 10,000 entries (`main`'s
  `CAP`): past it the oldest transaction goes first, the one just noted last, cut to the cap if it
  alone passes it. Anything else (the setting off, no vault open, no new entry) changes nothing.
  The change is answered `()` in every case (A22).
- Who sends `NoteNonces`: Decode's nonce check, after each check of the file it shows and again
  after it compares again; and Spend, after `Sign`'s answer and after a cosigner's signatures or
  MuSig2 partials come in (Collect), with the entries its review's nonce check found valid. Only
  signatures under a key proved here are entries; that is the check's rule, not the owner's.

**What changes it.** The owner sends `Changed::Nonces` whenever the history's generation moves:
a vault read, a vault closed, the setting turned, or a `NoteNonces` that added an entry. A feature
holding a nonce check compares it again on that notice and notes what it now says; a note that
adds nothing sends no notice, so this ends. A key found to have used a nonce before stays in the
feature's check until the spend is closed or the Nonce check page leaves that file, also after
the vault closes or the setting is turned off (F227): that is the feature's state, never the
history's.

**The setting.** The owner reads `view.settings.nonce_history` at each open and at
`Notice::Shared(Settings(Choices))`, against the value it last read.

- Off: nothing is read from a vault, noted, compared (`history()` is `Off`, `used_before` is
  `None`) or written at a seal. What was read and what waits in `pending` are kept as they are, unused, as `main`
  keeps them (`remembered()` still counts them); a vault closed and the last vault closed still let go of what they would with the setting
  on.
- Turned on: every open vault's nonce records are read again, in place of what was read before,
  and `Changed::Nonces` is sent. What waits in `pending` is compared again and is written at the
  next seal, if the setting is still on then.

**A vault closed, and a lock.** A vault closed lets go of what was read from it; with no vault
open, `pending` goes too: nothing is kept outside a vault. The history is a `#[lock(session)]`
field of the composite's state: not secret, carried by no entry, emptied by `at_lock` after the
seal (A12). A Lock without sealing loses `pending` with the vaults it lets go.

**What is written at a seal.** At every seal: in `Close` with the setting on, before the seal
targets are built, and in a lock of one vault (a rekey's or a flow's, `faraday_vaults::lock_one`; the vault card's Lock is the app's Lock), before
that vault's seal, as `main` wrote at each seal; for each vault so sealed that is neither read-only nor of read-only custom data:

- each transaction in `pending` whose entries the vault lacks becomes one nonce record, the union
  of the vault's own record of that transaction and the waiting entries, put in as the newest in
  place of the vault's own; only entries noted here are added, never one read from another
  vault;
- a transaction whose record in this vault does not read (an unreadable value under that title)
  is left as written, and the transaction is not written to this vault;
- past 10,000 entries in the vault, its oldest transaction's record leaves first, the records
  put in by this seal kept; past the vault's ceiling, nonce records leave before signed amounts
  (`docs/VAULT.md` §5).

A vault that gains a record is changed, and is sealed as any changed vault is. `seal_answers` and
`lock_blocks` count a vault that `pending` would change as changed, so the Lock sheet and the
seal's wait for randomness agree with what the seal writes.

- **Rule A37.** The nonce history is the vault owner's alone: only it reads and writes nonce
  records (the codec is in an owner crate, held by `lint-layers`' owner edge rule), and only it
  changes a `Nonces` (its changers `read_vault`, `note`, `keep_open` and `set_on` named in the
  application directories' `clippy.toml` `disallowed-methods`, allowed in the owners'; a
  feature's tests build one with `of_entries`, behind the `testkit` feature). With the setting off nothing is read, noted,
  compared or written; with no vault open nothing is kept; after `at_lock` it is empty. Held by
  an update test of the owner for each: a vault opened with the setting on and off, a note on,
  off and with no vault, the setting turned off and on (and the count Settings shows with it
  off), a vault closed, the last vault closed, a lock.
- **Rule A38.** A sealing `Close`, and a lock of one vault (`lock_one`), write `pending` into
  every writable vault sealed, as above, before it seals, and a vault that only the history
  changes is sealed. Held by update tests of the owner: the union with the vault's own record,
  the vault's cap, a vault with no other change sealed, and a vault locked alone. **Not held by a
  test:** an unreadable record left and a read-only vault left: both need a vault document with
  a hand-built unreadable custom value or read-only custom data, which the owner's tests cannot
  make from a made vault file and no testkit fixture makes; the vault crate's own tests hold what
  the document reads as.

**Built:** the history (`Nonces`, in `faraday-vaults`' state and the kernel's `shared::vaults`),
`NoteNonces`, `Changed::Nonces`, `vaults::Read::nonces`, the record's codec and the write at a
sealing `Close` (`faraday-vault-seal` `nonces`, `faraday-vaults` `history`). A vault is read where
the owner keeps what Unlock opened (the owner sends `Changed::Opened` there and `Changed::Closed` where a vault is let go), and the setting is
followed at that step and at `Settings(Choices)`. A `Nonces` a feature's test builds with
`of_entries` has one vault without a handle (`held`'s `None`), which `used_before` names `Before::Here`. A seal
counts as changed a vault that waiting entries would write into (`Open::changed`, marked when the
history moves and when a vault is read).

### 7.6 A silent payments wallet's label count

A silent payments wallet hands out labels in order; the count handed out is kept in the wallet's
policy (`faraday_bip`'s silent wallet, `labels`) so that no label is handed out twice, also after
a restart (inventory `features/silent-payments.md`). The session keeps the count of its own
wallet: `AddWallet` again with the count raised raises it and never lowers it. A wallet kept in
an open vault keeps the count in its wallet record, which only the vault owner writes.

```rust
pub struct RaiseLabels { pub policy: WalletPolicy, pub labels: u32 }
#[derive(Public, PartialEq, Eq)]   // `Public` writes `Clone` and `Debug`; a second `Clone` would not compile
pub enum LabelsRefusal {
    NoVault,                  // no open vault holds the wallet's record
    NotAll(Vec<NotRaised>),   // the vaults not raised; every other one holding it was
}
#[derive(Public, Copy, PartialEq, Eq)]
pub struct NotRaised { pub vault: VaultId, pub why: Unraised }
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Unraised {  // each case is `main`'s own refusal (`not_set_text`), worded as its own
    ReadOnly,   // the vault cannot be written
    NoRoom,     // the record would pass the vault's ceiling, or the count is past the record's most
    Short(u32), // memory is short for the copy of the document: this many MiB are needed
    Unwritable, // the record is one the seal cannot write
    Sealing,    // the vault is being sealed; sent again at its next `Changed::Edited`
}
```

The vault owner finds, in every open vault, each wallet record holding the same silent payments
wallet as `policy` (the same wallet as the session compares two, and the same policy id: `main`'s
`same_wallet` and `WalletPolicy::id`). A record whose count is below `labels` is written with
the count raised and the rest of its policy as it was; a record at or above it is left as it is.
With none found the answer is `Err(NoVault)`; with every one found raised or already at the
count, `Ok(())`; otherwise `Err(NotAll(..))`, naming each vault not raised. A record written
makes its vault changed (`Changed::Edited`). A vault holding two records of the wallet raises
each one it can: it is in `NotAll` for a record it could not raise, and `Changed::Edited` is also
sent for it where the other was written, so the feature words that vault as partly raised, not as
unchanged (as on `main`). The change's `fault` is `Err(LabelsRefusal::NoVault)`.

**Decision: the change carries the wallet's policy, not a `WalletId`.** Reason: a label can be
handed out on a key's page for a wallet the session does not hold, and the vault's record must
still follow it. Turned down: a `WalletId`, which names only the session's wallets.

Silent payments sends `RaiseLabels` each time it hands out a label, and again at
`Changed::Opened` while its count is above what the opened vault may hold. A `NoRoom` or
`ReadOnly` refusal is not tried again until the vault's version changes, as on `main`; a `Short`,
`Unwritable` or `Sealing` one is. While such a count waits, the feature tries again at every
press, every storage event (a `Changed::Edited` or `Closed` among them) and every worker answer it
gets, as `main`'s catch-up did (memory may have come, or a seal ended, with no change the vault
shows), and at `Notice::LockStopped` (a lock stopped at the seal, the vault open again), so a count
refused for memory is saved before a Lock seals; a count above what an opened vault may hold is
sent again at `Changed::Opened`, and a waiting count ends when the answer is `NoVault` (the vault
that refused it closed). It words a refusal with the vault's name read from `view.vaults.open()`,
once until what is refused changes (`main`'s `silent_label_count_not_saved`; a `Sealing` one as
"The vault is being sealed", which `main` did not tell); which refusals it has told is its own
state. The session's own wallet of the record is raised by `AddWallet` sent again at each label
handed out past its count; its answer is told to no one.

- **Rule A39.** `RaiseLabels` never lowers a count, writes only records of the same wallet, and
  is answered once with each vault it could not raise. Held by update tests of the vault owner:
  a raise, a record at a higher count left, a record of another wallet left, no vault holding
  it and a vault with no room (a count past the record's most; `NotSet::Full` itself is not held, see the Built line); a read-only vault is not held by
  a test (see the Built line).

**Built:** `RaiseLabels` and its refusals (`faraday-vaults` `labels`): a count raised in each open
vault's record of the wallet, `Changed::Edited` for each vault written. The change is boxed in
`Change`. Each `NotSet` case has its own `Unraised`: `Full` is `NoRoom`, `Short` is `Short` with
the MiB `faraday_kernel::vaults::short_need_mib` says, `Unwritable` is `Unwritable`; only
`NotSet::Full` and a count past the record's most are answered `NoRoom`. `Sealing` is a vault the store
holds locked, and no seal on `next` is known to run outside a lock. **The catch-up at `Changed::Opened`:** the vault owner sends `Changed::Opened` at `kept` and
`Changed::Closed` where a seal lets a vault go and where a lock that goes on lets the rest go; silent
payments sends `RaiseLabels` again at `Opened` for each record with labels counted, the session's wallets as well as what its pages handed out, at the higher count (never lowered; a raise already waiting at that count is not sent twice). `lock_one`
has no caller outside tests yet: its nonce write still comes before the refusal of a seal under
way, to be moved below `faraday_vault_seal::is_sealing` when a rekey or a flow calls it (the vault card's Lock is the app's Lock, which seals every open vault). **Not held by a
test:** `NotSet::Full` becoming `NoRoom` (a made vault cannot be brought to its ceiling), `Short` and `Unwritable` (a memory shortfall and an unwritable record cannot be made
from a made vault) and the read-only vault (a read-only document cannot be made without a hand-built
file); the retry rule above is the feature's.

### 7.7 The signed amounts

A transaction signed here is signed once with the amounts its inputs stated: a coordinator that
shows one amount for an input to get a signature and another for the same transaction after it is
the two-round attack (`docs/WALLETS.md` §3.3). What `Sign` compares against is the signed
amounts: the amounts each open vault holds in its signed-amount records (`docs/VAULT.md`
§7, record type 10, `faraday.signed.{tx}`), and the amounts noted here since, waiting for a seal.
`{tx}` is the SHA-256 of the unsigned transaction.

**Decision: the signed amounts are the vault owner's, held in the vault composite's state beside
the nonce history (§7.5), and their types are the kernel's (`shared::vaults`, `Amounts`,
`SignedAmounts`).** Reason: the same as §7.5's: their life follows the open vaults, only the owner
reads and writes a vault record, and Spend, which reads them, reaches the kernel and not the owner.
The record's codec (`title_of`, `record_of`, `read`, `lacks`, `write`) and the carried entry's (`Waiting`) are
`faraday-vault-seal`'s `amounts`, beside the nonce codec. Turned down: the session (it holds no vault
record) and a copy in Spend's crate (it has no edge to `faraday-vault`).

**What `View` lends.** `view.vaults.amounts()` answers: `signed(&tx)` gives `Some((amounts,
Before))` for a transaction signed here, an open vault's record named before one noted here, and
`None` otherwise; `refused(&tx, &amounts)` gives `Some(Before)` where the transaction was signed
with amounts other than `amounts`, in an open vault's record or here, and `None` otherwise,
whatever the setting says. `knows(&tx)` says whether the transaction was signed here, in an open vault's record or noted here: `Sign` refuses a known transaction that states no amount for some input, as it refuses other amounts (a coordinator that strips an input's amount on the second round gets no signature), and a transaction not known is not refused by this check for a missing amount (the PSBT's own missing-UTXO danger still stops it). `remembered()` counts the transactions held and waiting, each once. The copy
shares its maps (`Arc`), as `nonces()` does.

**What fills it.**

- A vault opened, whatever the setting says: the owner reads the vault's
  signed-amount records into `held`, one map per vault, in the step where it keeps what Unlock
  opened (§7.5). A vault whose custom data is read-only or ambiguous gives no entries.
- `NoteAmounts { tx, amounts }`, whatever the setting says: `tx` joins `pending` unless it is there
  already (the first amounts noted stay, as on `main`). `pending` holds at most 1,000 transactions
  (`main`'s `MAX`): past it the oldest goes first. Nothing else changes anything. The change is
  answered `()` in every case (A22). A vault need not be open: the comparison guards the session as
  `main`'s did, and what waits is written into the vaults open at the next seal.
- Who sends `NoteAmounts`: Spend, after `Sign`'s answer, with the transaction's hash and the amounts
  its inputs stated.
- Who refuses: the session, at `Sign`, reading `view.vaults.amounts().refused(..)` and `knows(..)`; it answers
  `SignRefusal::OtherAmounts` (§7.4's Sign refusals), after `BackupFirst` and `NoRandomness` and before
  `NoSigningKey`, as on `main`. Spend sends no refusal of its own and sends `Sign` as before.

There is no notice: a feature reads `amounts()` when it needs it.

**The setting.** The owner reads `view.settings.seal_amounts` at each open, at
`Notice::Shared(Settings(Choices))` and at `start`, against the value it last read; its default is
on, as `main`'s was. As on `main` it governs the seal alone:

- Off: nothing is written into a vault at a seal, and what waits does not make a vault changed
  (`lacks` is false). What is read from a vault, what is noted and what is compared (`refused`,
  `signed`) work as with it on, so a transaction signed with the setting off is still refused with
  other amounts.
- Turned on: what waits is written at the next seal, if the setting is still on then.

**A vault closed, and a lock.** A vault closed lets go of what was read from it; what waits stays
until a lock. What was noted this power-on, written into a vault or not (`pending` is never emptied by a seal), is carried across a lock as `main`'s memory was: the entry
`vault-seal.signed-amounts` (05 §7.4; a change of mode the person chose drops it), a `Public` list of each noted transaction's hash
and amounts, put by the owner's `carry` and taken in its `start`, which restores them oldest first
under the 1,000 cap. What an open vault held is not carried: the vault holds it. The amounts are a
`#[lock(session)]` field of the composite's state: not secret, and what waits alone holds nothing a
lock would lose (`holds` counts only what was read from an open vault, so it does not keep the idle
power-off from running). `at_lock` empties the field after `carry` (A12). A Lock without sealing
carries what waits and loses what the vaults it lets go held.

**What is written at a seal.** At every seal: in `Close` with the setting on, before the seal
targets are built, and in a lock of one vault (a rekey's or a flow's, `faraday_vaults::lock_one`; the vault card's Lock is the app's Lock), before
that vault's seal; for each vault so sealed that is neither read-only nor of read-only custom data:

- each transaction in `pending` that the vault has no record of becomes one signed-amount record,
  never replacing the vault's own;
- a transaction whose record in this vault does not read (an unreadable value under that title) is
  not written to this vault;
- while the vault is past its ceiling by an exact count, the oldest nonce record leaves, and when
  none is left the oldest signed-amount record (`docs/VAULT.md` §5; the same trim as
  §7.5's).

A vault that gains a record is changed, and is sealed as any changed vault is; `seal_answers` and
`lock_blocks` count it so (§7.5's marks cover both histories).

- **Rule A40.** The signed amounts are the vault owner's alone: only it reads and writes
  signed-amount records, and only it changes an `Amounts` (its changers `read_vault`, `note`,
  `keep_open` and `set_on` are named in the application directories' `clippy.toml`
  `disallowed-methods` and allowed in the owners'; a feature's tests build one with `of_entries`,
  behind the `testkit` feature). With the setting off only the write at a seal stops;
  after `at_lock` it is empty and what waited is in its carried entry. Held by update tests of the
  owner: a note read back after a seal when the sealed file is opened again, the setting off
  (compared and noted, not written) and on again, a session with no vault, a vault closed and what
  waits carried across a lock and read back at start.
- **Rule A41.** A sealing `Close`, and a lock of one vault (`lock_one`), write what waits into every
  writable vault sealed, as above, before it seals, and a vault that only this changes is sealed; a
  record the vault holds is never replaced. Held by update tests of the owner: a sealing lock, a
  vault locked alone and a transaction the vault holds left as it was. **Not held by a test:** an
  unreadable record and a read-only vault (§7.5's reason) and the ceiling's trim of signed amounts
  (a made vault cannot be brought to its ceiling).

- **Rule A42.** A step flow declares each step's Continue in `StepFlow::onward` (`Hidden` for a
  step of one choice, `Ready` or `Refused(reason)` for a step of several values or whose press is
  the act, F338); the flow container draws it and no feature names `FlowPress::Forward`. Held by
  `lint-layers` and by the update tests of each flow's `onward`.

**Open:** built: `Amounts`, `NoteAmounts`, `vaults::Read::amounts`, the record's codec and the write
at a sealing `Close` and at a vault's own Lock (`faraday-vault-seal` `amounts`, `faraday-vaults`
`signed`), read where the owner keeps what Unlock opened and followed at `Settings(Choices)`, with what waits carried across a lock, and the refusal itself: the session's `Sign` calls `view.vaults.amounts().refused(&tx_hash,
&stated)` after `BackupFirst` and `NoRandomness` and before `NoSigningKey`, and answers `SignRefusal::OtherAmounts` (string
`sign_here_this_transaction`) on `Some`; the hash is the SHA-256 of the unsigned transaction and
`stated` the amounts of the inputs, only when every input states one (`main`'s `memory::stated`; the kernel's `SignedAmounts::stated`,
which Spend's `NoteAmounts` after `Sign`'s answer uses too). The Settings page's count
reads `remembered()` when that page is built.

## 8. Worker answers

### 8.1 An answer carries its context

A job's answer, an ask's answer and a change's answer each come back as a message of the feature
that asked, carrying what the feature needs to place it: which spend, which slot, which step, and
a ticket.

```rust
#[derive(Public, Copy, PartialEq, Eq)] pub struct Ticket(u32);

/// One awaited answer of a feature; a part of its state.
pub struct Waiting { next: u32, live: Option<Ticket> }
impl Waiting {
    pub fn begin(&mut self) -> Ticket;           // a new ticket; any earlier one is stale
    pub fn take(&mut self, t: Ticket) -> bool;   // true once, for the live ticket
    pub fn forget(&mut self);                    // Back, Cancel, a stick that moves the screen
    pub fn live(&self) -> bool;                  // the step is running
    pub fn carry(&mut self) -> Waiting;          // for a state rebuilt whole: the count goes on, nothing is live
}

/// Several awaited answers of one feature, each under a key; a part of its state.
pub struct WaitingSet<K> { next: u32, live: Vec<(K, Ticket)> }
impl<K: PartialEq> WaitingSet<K> {
    pub fn begin(&mut self, key: K) -> Ticket;   // a new ticket for the key; its earlier one is stale
    pub fn take(&mut self, t: Ticket) -> Option<K>; // the key, once, for a live ticket
    pub fn forget(&mut self, key: &K);           // the key's ask is given up; the others stay
    pub fn forget_all(&mut self);
    pub fn live(&self, key: &K) -> bool;
    pub fn any(&self) -> bool;
    pub fn carry(&mut self) -> WaitingSet<K>;    // as `Waiting::carry`
}
```

- **Built:** `Waiting` as above (`Waiting::at_lock` ends the wait, but a `#[lock(public)]` field is left alone by the derive (A11): in the app the lock drops the scope's states and A23 and P9 drop the answers of before it, and a rebuilt `Spend` may give `Ticket(1)` again, which is safe for that rule alone); `faraday-spend` holds its signing in one and its Outbox waits, several at once, in a `WaitingSet` keyed by the file's piece (a later ask of a piece makes its earlier answer stale, the others stay live, a lock, a cancel and a new spend end them all); `WaitingSet` is the same for any number of asks, taking by ticket and giving the key back, and ends at a lock with its count kept. `Waiting::carry` and `WaitingSet::carry` are for a state rebuilt whole (`*self = Self::new()`): the new state holds the carried wait, so an answer asked before the rebuild is refused and the next ask never has an earlier one's number (Check a signed message's Another and Back to the pick use it for the file read and the paste). `lint-layers`' WAIT counts what is kept by hand in every crate under `app/` (`wrapping_add(1)` counters, `ticket` number fields, `Option<AskId>` fields; the ceilings in `tools/lint-layers-waits.json`, counts only fall).
  **Open:** the features, owners, parts and composites other than those named still count their own tickets, rounds and ask numbers (the ceilings in `tools/lint-layers-waits.json` are what is left); they move onto `Waiting`, `WaitingSet` and `carry` by crate group, and a feature that rebuilds its state whole carries its waits across it.
- **Rule A25.** A feature that waits on an answer holds a `Waiting` per kind of answer, puts the
  ticket in the context, and acts on an answer only when `take` is true; a stale answer is dropped
  and its payload wipes as it drops. Back, Cancel and a fact that moves the screen `forget`.
  Reason: the runtime's generation (P9, A23) drops answers of an older build of the scope, and only
  the feature knows that its own flow was cancelled and begun again. Held by an update test of each
  feature that starts a job: a stale answer changes nothing.
- **Rule A26.** While a feature waits (`live`), it refuses the presses that do not keep the
  screen live, and takes Back and Cancel to leave the wait and the eye; Back and Cancel are refused
  while a seal or the made-online check runs. A press says so with `Allow::NOT_WHILE_BUSY` in the
  feature's `allow` (a step flow's `StepFlow::allow`), and the feature says when it is busy in
  `busy` (a step flow is busy while `running`): `route`, `present`'s `offer` and a flow's
  `own_offer` then refuse it with the kernel's one line (`Withheld::Busy`, "Wait until this step is
  done") and draw it dimmed, and the feature does not check for itself. This is `main`'s
  `taken_while_busy`. Held by A10, the kernel's gate tests (`faraday-present` `gate_tests.rs`) and
  the feature's update tests. **Built:** the kernel's `Allow`, `Withheld`, `withheld`,
  `withheld_own` and `own_offer`; Read a Core wallet marks its presses. **Open:** the other
  features still refuse a busy press in their own `refuses`, with their own line (an OTS check, the
  vault unlock, the Starter's install, start and print templates, the strip); the flows other than
  Read a Core wallet and Vanity draw their own presses from `refuses` alone, not `own_offer`; and
  `lint-layers`' ALLOW counts the features with no `allow` (72 today, counts only fall).

### 8.2 Busy lines and progress

A job's progress is reported by the work through `Compute::progress(done, of)`, which the runtime
reads into `View::running`. No feature draws a busy line: a step flow's is the fill's, from the
`Running` of its own job kinds and `running()`, and every other job's is the product frame's,
along the window's foot (section 04 §12.6.3, V27); a `quiet` job shows none.

### 8.3 Stopping, and a lock that does not end the process

- **Rule A27.** `Fx::Stop(kind)` asks the runtime to stop the feature's job of that kind: a job
  not started is dropped (its input wipes), and a running one sees `Compute::stop_asked()` true,
  which costly work checks between its counted pieces and then returns its `Stopped` answer. A
  ticket made stale is enough for correctness; `Stop` frees the worker and ends the input sooner.
- **Rule A28.** No job's input outlives the lock scope that made it. When the scope ends (a lock,
  an end, the Starter's Close) the runtime drops every job of the scope not started and asks
  every running one to stop, but a seal, which runs to its end at a lock; it builds the next scope
  (in Faraday Demo, in the Starter's Faraday Demo, or after a failed keep with an only copy) only
  once every running job has returned. Of their answers, what serves `Close` is delivered (A23)
  and the rest is dropped and wiped. Jobs of generation 0, outside the scope, are not stopped. On
  the device the process ends anyway. Held by the runtime (section 05, R16) and a test of the
  runtime with a job that blocks until stopped.

## 9. Step flows

### 9.1 The trait

This answers section 08's question: the trait is **`StepFlow`**, and the impact rule
`design.flow-row` matches `impl StepFlow for`.

```rust
pub trait StepFlow: AtLock + Sized + 'static {
    /// The flow's steps: one enum, Copy, Public.
    type Step: Copy + Eq + Public;
    /// The flow's own messages (presses on a step's card, answers).
    type Own: Message;
    type Out: Message + From<Ending>;
    type Refusal: Refused;
    /// The value an answered step shows in Your choices. Public, so it can
    /// hold no secret.
    type Answer: Public;
    /// The job kinds this flow starts, whose busy line the flow's fill draws (04 §12.6.3, V27);
    /// `&[]` for a flow that starts none. Required, no default.
    const JOBS: &'static [JobKind];
    const REACH: Reach<Self::Step> = Reach::Column;  // Column | Wide(fn(Step) -> Width) (LAYOUT §14)
    fn reach(&self) -> Reach<Self::Step> { Self::REACH } // this one flow's, where a type makes several kinds (a wallet's backup)
    const NAVIGATION: Navigation<Self> = Navigation::Own; // Own | Runner(fn(&mut Self, Step)): who moves between steps (§9.2, A48)

    // What the runner and present read.
    fn steps(&self) -> Steps<Self::Step>;            // in order; whether the count is known
    fn at(&self) -> Self::Step;
    fn answer(&self, s: Self::Step) -> Option<Self::Answer>;
    fn back_stop(&self) -> Option<Self::Step>;      // the first step Back may not reach
    fn running(&self) -> bool;
    fn begun(&self) -> bool;                        // listed among flows in progress
    fn cancel(&self) -> CancelOffer;                // Now | Ask(Loss) | NotOffered

    // What the runner calls.
    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (Self, FlowFx<Self>);
    /// The open step's Continue, drawn by the container (F338): `Hidden` for a step of one choice,
    /// `Ready` or `Refused(what forward would refuse with)` for a step of several values or an act.
    fn onward(&self, view: &View<'_>) -> Onward<Self::Refusal>;
    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<Self>, Self::Refusal>;
    fn back(&mut self) -> Back;                     // Stepped | Leave; default Leave, written by a flow on Navigation::Own only
    fn open(&mut self, s: Self::Step) -> bool;      // a row of Your choices; false: not reachable; default false, written by a flow on Navigation::Own only
    fn row_refusal(&self, s: Self::Step) -> Option<Self::Refusal>; // default None: why a row cannot open, before it is pressed
    fn own(&mut self, m: Self::Own, cx: &Ctx<'_>) -> FlowFx<Self>;
    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<Self> { .. }  // default: nothing (A47)
    fn allow(m: &Self::Own) -> Allow { Allow::ALWAYS }  // the kernel's refusals of a press (A26, A32)
    fn refuses(&self, m: &Self::Own, view: &View<'_>) -> Option<Self::Refusal>;
    fn discard(&mut self);                          // required: the person ended it; empty every typed secret (A13)
    /// What the flow owes others at any ending, a cancel with no page behind it included: only
    /// changes of the `Forget` kind (A29).
    fn owes(&mut self) -> Owed<Self> { Owed::none() }
    /// The flow is cancelled. No effects of its own: what it owes is `owes`.
    fn cancelled(&mut self) -> Ending;
    /// At a lock: what the next build's `start` needs (§2.1). Most flows carry nothing.
    fn carry(&mut self, into: &mut Carried) {}
    /// The files this flow holds for something under way, beside its fields' (§2.3).
    fn held_in(&self, into: &mut HeldFiles) { AtLock::held_files(self, into) }
    /// What this flow says of the backups under way, beside its fields' (§2.3).
    fn backups_in(&self, into: &mut Backups) { AtLock::backups(self, into) }
}

pub enum FlowMsg<S, M> { Forward, Back, ForwardAgain, Open(S), Cancel, CancelSure, CancelNot, ClearSure, ClearNot, Own(M) }
pub type FlowFx<F> = Effects<FlowMsg<<F as StepFlow>::Step, <F as StepFlow>::Own>, <F as StepFlow>::Out>;

/// The state of a step flow: the kernel's part and the flow's own.
pub struct Flow<F: StepFlow> { inner: F, asking: Option<Loss>, refused: Option<F::Refusal>, again: Option<F::Step> }

impl<F: StepFlow> Feature for F {
    type State = Flow<F>;
    type Msg = FlowMsg<F::Step, F::Own>;
    type Out = F::Out;
    type Refusal = FlowRefusal<F::Refusal>;
    // update is the runner (§9.2); start, notice, refuses and carry call F's
    // (carry forwards to `state.inner`).
}

/// The steps in order, and whether their count is known ("Step N of M" or "Step N").
pub struct Steps<S> { pub list: Vec<S>, pub known: bool }
pub enum CancelOffer { Now, Ask(Loss), NotOffered }
pub enum Back { Stepped, Leave }
/// How a step's card is laid out (LAYOUT §14 on `main`).
pub enum Width { Column, Wide, Full }
/// Whether a flow holds wide content: `StepFlow::REACH`, default `Column` (LAYOUT §14).
pub enum Reach<S> { Column, Wide(fn(S) -> Width) }
/// How a flow ended: Back from its first step, a Cancel, or its last step done.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Ending { Left, Cancelled, Finished }
/// What the runner refuses itself (A29), or the flow's own refusal.
#[derive(Public)]
pub enum FlowRefusal<R: Refused> {
    Running,        // Back, Open and Cancel while the step runs
    BackStop,       // Back or Open to `back_stop()` or before
    NotOpen,        // Open of a step `open` answered false for
    NotOffered,     // Cancel where `cancel()` is `NotOffered`
    Own(R),
}
```

`Flow`'s fields are the kernel's: `inner` is the flow's own state, `asking` the loss Cancel asks
about, `refused` the refusal the foot shows, `again` the step `ForwardAgain` opens. Neither
`StepFlow` nor `Flow` has a press type: a flow's presses are the presentation kernel's
`FlowPress` (section 04, §2.1, §5), which becomes a `FlowMsg`.

**Decision: a step flow implements `StepFlow` and gets `Feature` from the kernel's one blanket
impl, whose `update` is the step-flow runner.** Reason: Back, Forward, Cancel, the hide on a step
change and the refusal at the foot are then written once and tested once, in the kernel, and no
flow can skip them. Turned down: a helper each flow calls from its own `update`, which a flow
could forget.

### 9.2 What the runner holds

- **Rule A29.** The runner:
  - refuses Back, Open and Cancel while `running()`, and Back or Open to `back_stop()` or before;
  - for a flow on `Navigation::Runner(go)` (A48): keeps which steps are done, moves the flow by
    `go`, Back to the step before and a row to its step, and refuses a row of a step further on
    than the first not done (`FlowRefusal::NotOpen`, so the row is drawn not live);
  - on Back from the first step, ends the flow with `Ending::Left`; the root returns to the page
    the flow was begun from (F77 as amended);
  - keeps the step Back left in `again`, which `ForwardAgain` (the mouse's forward button) opens;
  - on Cancel: `Now` ends at once with `cancelled()`; `Ask(loss)` keeps `asking` until
    `CancelSure` or `CancelNot`; `NotOffered` refuses. `cancelled()` has no effects, so a Cancel
    can never remove a key, a vault or a file held: those go only by a change the person asked for.
    What a flow owes at its ending is `owes()`, which returns `Owed`: a list of changes of the
    sealed `Forget` kind only (the session forgets the aezeed or the set of shares it holds on
    the flow's behalf), with no way to say a change of a key, a vault or a file; the runner sends
    it at a Cancel, a confirmed Cancel, a Back that leaves and `Notice::Left`, then calls `left()`, which empties every typed secret of the flow;
  - refuses Forward too while `running()`, so a second press cannot send a second change (fail
    closed);
  - remembers a step `open` answered false for, in `shut`, until the step changes, and refuses
    an Open of it (`FlowRefusal::NotOpen`), so its row of Your choices is drawn not live;
  - keeps a refusal from `forward` in `refused` until the next press, for the foot to show
    (section 04 §12.6.2);
  - compares `at()` before and after every call into the flow and calls `hide()` when the step
    changed, by any way (Back, Forward, Open, an answer, a choice that moves on by itself, F103);
  - calls `hide()` at `Notice::Left`, a Cancel that ends the flow, a Back that leaves, and
    `Notice::Hide`.
  Held by the blanket impl (a flow cannot write another `update`), by the `Owed` type (it has no
  constructor from effects and takes only a `Forget` change, a trait sealed to the kernel's two
  forget changes, so what a flow owes cannot be a key, a vault or a file) and the kernel's update
  tests of the runner over a test flow.
- **Built:** the runner, `FlowMsg`'s `Message`, `FlowRefusal`'s words, and the refusals above.
  The step's fade is the runtime's (04 V19).
- **One question a step (F351).** A step asks one thing, so `steps` lists a flow's questions one a step
  and `answer` gives each one's row; a flow run inside another is more steps of the same flow, a step
  one of several of a kind (a slot's), its answers rows under the slot, and the step count counts the
  main steps. A row's `open` and `back` ask first where the change would clear later work the person
  did, as `cancel` does with `CancelOffer::Ask(Loss)`; where nothing is lost they go at once.
  The asking is built: `StepFlow::loses(to)` names the `Loss` going to a step would cause and
  `drop_work` puts it away on a yes; the runner holds the Back or the row (`clearing`) and sends
  `ClearSure` or `ClearNot` (any other press of the runner's, and `Notice::Left`, ends it). Make a
  new wallet's Keys step names the key being made on its card. A key taken for a slot is a row under
  its step that sends the flow's own press (`KeyLine::press`).
  **Open:** a step is still a card of several questions in Make a new wallet, Restore and the other
  flows `docs/FLOW-CONTAINER.md` §8.1 names, a flow run inside another is not yet more steps of the
  same flow, and no flow but Make a new wallet declares what going back would clear.
- A step that exists only after something is made holds what it made in its own variant (below),
  so leaving the step drops it and a step before it cannot reach it.
- The flow container's layout facts are what `StepFlow` reads out: the steps and whether their
  count is known ("Step N of M" or "Step N"), the current step, each answer, which steps are
  wide or full width, where Back stops, Cancel's offer and the asking sheet. `present` words them
  and fills the step-flow template's model (section 04); the template alone places the card, the
  pane and the foot (K8). No geometry is in a flow's state.

### 9.3 Worked example: Make a new wallet

Inventory `features/create-wallet.md`. The cards a flow lists are Kind, Quorum (multisig) or
Backup form (single key), Keys and Check; `main`'s other card numbers are never reached and have
no step here.

```rust
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step { Kind, Quorum, BackupForm, Keys, Check }

pub struct MakeWallet {
    draft: Draft,       // kind, m and n, path, account, backup form, slots: public answers
    at: At,
    pass: PassField,    // the passphrase field part: the one holder of a typed passphrase (A3)
    adding: Waiting,    // the session's answer to AddWallet
    confirm: Option<session::Confirm>,        // F254's sheet, open
}

enum At {
    Kind,
    Quorum,
    BackupForm,
    Keys { making: Option<KeyOnCard>, xpub: Option<TextField> },
    /// The wallet is made. Kind and Quorum are not steps any more: the
    /// draft's shape cannot be edited, since no message reaches it here.
    Check { built: WalletId },
}

pub enum Refusal {
    NoKind, BackupFormUnanswered, SlotEmpty(u8), SlotLater(u8), VaultStickPending,
    Cosigner(CosignerRefusal),
    Session(session::AddRefusal),
    Practice,
}

pub enum CosignerRefusal { OriginMissing, OtherPath, OtherScript, NotOneKey, SameKeyTwice }
```

- `steps()` lists Kind, then Quorum for a multisig kind or Backup form for a single key, then Keys
  and Check; the count is known once the kind is chosen.
- `forward()` on Kind refuses `NoKind` while no row is ticked; on Backup form, `BackupFormUnanswered`;
  on Keys it checks every slot (an empty or Later slot refuses with its slot's own line), refuses
  while a vault's stick is pending, then sends `AddWallet` (§7.4) and the step is `running()`
  until the answer. On Check it sends `MarkChecked(built)` and outs `Checked { wallet }`, or
  `MoveMoney { from }` where money is being moved.
- `back_stop()` is `Some(Keys)` once `at` is `Check`: Back stops at Check, as on `main`. Take back
  (a path change) is a press on Check that sends `RemoveWallet(built)` and, on its answer, returns
  to Keys with the slots of keys removed since the make cleared.
- `cancel()` is `Ask(loss)` while a passphrase is typed or a key made on the card is kept nowhere,
  `Now` otherwise. A key made on the card was added to the session by `AddKey` and stays there.
- `AtLock`: `holds().typed` while the passphrase field holds text or a key is being made on the
  card; `asks_first` while the wallet's keys are kept nowhere (main's `lock_held_on`); `hide`
  closes the eye and the words shown on the card; `at_lock` drops the whole state.
- A key made on the card is the New key flow's making, so the state machine of making a key (its
  entries, the words made, the quiz) is a part both features embed (A2), not a feature Make a new
  wallet depends on (A5).

## 10. Refusals and the wording

```rust
/// A typed value the person is told about. Implemented in the feature's
/// `present` module, by an exhaustive match. Object-safe: a `Note` boxes one;
/// the `Public` bound is on `Note::new` and on `Refused`. Worded only where a
/// `Show` is (section 04, §3), so never in `update`.
pub trait Worded: Send + 'static {
    fn words(&self, show: &Show<'_>) -> Line;
    /// The key the note names, if it names one (a key added); `None` by default (04 §10).
    fn names_key(&self) -> Option<Fingerprint> { None }
}
pub enum Line { Fixed(&'static str), Filled(Text) }   // Filled: faraday_strings::fill of a template

/// A refusal: worded, and how a control it refuses is drawn.
pub trait Refused: Worded + Public {
    fn drawn(&self) -> Drawn { Drawn::Dimmed }
}
/// In the kernel; the presentation kernel maps it to the kit's own (section 09 §3.2),
/// since the kernel may not name the kit.
pub enum Drawn { Dimmed, AsUsual }
```

- **Rule A30.** Every refusal is a variant of a typed enum: the feature's `Refusal`, whose
  variants wrap the domain's (`faraday_keys::Refusal`, `faraday-intake`'s answer, `faraday-psbt`'s
  errors) and the port's `Failure`. An update forms no user-facing text: it returns typed
  refusals and notes, and the `state`, `msg` and `update` modules never name `faraday_strings`.
  Text that goes into a file is made by the domain function that makes the file (section 01,
  §2.2). Held by `lint-layers`' module rule and `lint-strings` (V4).
- **Rule A31.** `Worded` is implemented by an exhaustive `match` with no wildcard arm, so a new
  refusal fails to compile until it is worded. Held by clippy's `wildcard_enum_match_arm`, denied
  in `present` modules by `lint-layers`.
- The kernel words `port::Failure` once (`Worded for Failure`), so a failed read or write reads
  alike everywhere. A domain refusal the domain already words (section 01, §2.2) passes its text
  through as `Line::Filled`.
- A refusal is one value wherever it shows, and where it shows is fixed by its kind, not by the
  feature (section 04 §12.6.2): a refused press's reason at the foot of the card, page or sheet
  pressed, until the next press; a refused value under its field in the error role; a note in the
  snackbar.

## 11. Practice

`Mode` is fixed for one build of the lock scope:

```rust
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Mode { pub network: Network, pub practice: bool, pub online: bool,
                  pub samples: Option<&'static PracticeSamples>,   // None outside Practice
                  pub offered: Modes }                             // the product's list (06 S9)

/// The modes a product offers, by `Mode::index` (0 Practice, 1 Mainnet, 2 Testnet, 3 Signet,
/// 4 Regtest), given by the product crate with the mode.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Modes(u8);
impl Modes {
    pub fn has(self, index: u8) -> bool;
    /// The mode a network is, when offered: Mainnet, Testnet, Signet or Regtest, never Practice.
    pub fn of_network(self, network: Network) -> Option<u8>;
}

/// The published samples Practice takes, as data the product gives (Faraday Demo builds it from
/// `faraday-samples`; the device gives none).
#[derive(Public, Copy, PartialEq, Eq)]
pub struct PracticeSamples { pub handouts: &'static [Handout], pub public: &'static [[u8; 4]],
                             pub nodes: &'static [[u8; 33]], pub signer: Option<&'static SignerSamples>,
                             pub texts: &'static [SampleText] }   // each sample key as typed, for Use a sample
/// One sample key's typed text: its form's code (`SAMPLE_AEZEED` for a cipher seed), its parts and
/// its two fingerprints. `PracticeSamples::next_text` gives the next one not held.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct SampleText { pub form: u8, pub parts: &'static [&'static str],
                        pub plain: Option<[u8; 4]>, pub with_passphrase: Option<[u8; 4]> }
/// One sample New key hands out.
#[derive(Public, Copy, PartialEq, Eq)]
pub struct Handout { pub name: &'static str, pub words: u8, pub plain: [u8; 4],
                     pub with_passphrase: [u8; 4] }
```

The root picks the mode a build of the scope starts in (Faraday Demo, also in the Starter: Testnet,
Practice, online); a person's change of mode is kept in the carry and takes effect at the lock it
asks for, as on `main` (inventory `features/settings-time.md`, `features/practice-demo.md`).

`Mode::offered` is section 06 S9's list, written once, in the product crate that builds the mode.
The settings owner's mode sheet lists the modes from it, and the session's `Follow` (§7.4) moves
only to a mode it has. Reason: the two readers then cannot disagree about what the product offers.
Turned down: working the list out from `online` in each reader, which writes S9's list again in
every one of them.

- **Rule A32.** Practice makes no secret a person could take away. A feature whose press would
  make one marks it `Allow::NOT_IN_PRACTICE` in its `allow` (`NOT_IN_PRACTICE_AS_USUAL` for an eye
  or a Show button, drawn as usual); in Practice the kernel refuses it before the feature's own
  gate (`Withheld::Practice`, "Not available in Practice"): `route` gives one `Fx::Refused` and
  nothing else, and `present` draws the control dimmed or as usual. The feature does not check
  `view.mode.practice` for itself. A step flow's onward press (the container's
  Continue, `FlowMsg::Forward`) is no feature press, so `refuses` cannot see it: the flow refuses
  it in `onward` and `forward` with the same `Refusal::Practice`, before any state changes (the
  backup flow's Make). The presses `main` refuses carry over, each in its feature:
  Seed XOR parts; SLIP-39 in New key; the backup flow's Make for GPG and Secure Boot keys; the
  backup flow's Restore; every BIP-85 output; Vanity's passphrase; Lightning's show, vault and
  out; Silent payments' scan-key and descriptor outputs; Convert's source; a vault opened from
  those screens (`features/practice-demo.md`). Held by an update test per press and the kernel's
  gate tests. **Built:** the kernel's mark and refusal; Vanity's passphrase dial is marked.
  **Open:** the other presses above are still refused by their features' own `refuses` with their
  own `Refusal::Practice`, and a flow's onward press is refused in its `onward` and `forward` (no
  mark reaches `FlowMsg::Forward`).
- **Rule A33.** The key boundary fails closed behind the gate: in Practice the session's key store
  takes only the published samples the product gives as data (`Mode::samples`), and a Practice given none takes no key; on Mainnet it refuses a sample by every way a key comes
  in (`faraday_keys::Refusal`). A feature that forgot its gate still makes no secret. Held by
  `faraday-keys` and its tests, as on `main`.
- The passphrase field part offers the `faraday` chip only when `view.mode.practice`, and not on
  the KeePass export prompts, whose minimum it is under.
- Transfer is offered only when `view.mode.online`.

## 12. Writing a file that may hold a secret

A feature forms every write as one ask carrying the file's whole bytes: `StorageAsk::Write`,
`HostAsk::Save` and `Ask::Print` (the carry's `Ask::Keep` is the runtime's alone, §4.1). The port
has no append and no partial write, so a write in pieces cannot be formed. Every file's bytes may
hold a secret (P14).

- **Rule A34.** A file that may hold a secret is written whole or not at all: the adapter writes
  it under a temporary name in the same folder, reads it back (P11), then renames it to its name;
  a write that fails removes what it wrote at once, zeroing it first where the medium keeps what
  was removed (FAT), before it answers. The feature counts a file written (a take-away, a copy of
  a backup, `MarkWritten`) only on `Wrote` with the name and SHA-256 it asked for. Held by the
  port's types (one ask, whole bytes), the storage and host adapters, and an adapter test of a
  write that fails part-way (section 07). Section 02 is asked for the adapter's half below.

## 13. What holds each rule

| Rule | What it says, short | Held by |
|---|---|---|
| A9, A10 | one gate, `refuses`, for update and drawing | `route`; `lint-layers`' module rule; update tests |
| A11, A12 | every state field says what a lock does; nothing held after `at_lock` | the `AtLock` derive; the runtime's debug assertion; update tests |
| A13 | a screen left hides its secrets and keeps them until a lock; the person's discard empties them | the runner; the areas' hide after `Left`; `StepFlow::discard` with no default; the device-product leave journeys and the leak flows |
| A14 | only the derive makes a type `Public`; the domain's public types are one explicit list with no secret in it | the derive; the compiler; `lint-secrets`; `lint-layers` (PUB) |
| A15 | an event settles before the next; no feature names the runtime's orders | the runtime; a runtime test; `lint-layers` (section 05, R6) |
| A16 | replies hold a `Public` context and `fn`s | private fields; `clippy.toml` on `into_parts` |
| A17 to A19 | `Ctx` and `View`, abilities, no `Compute` in `View`, the empty readers outside the scope | the types; `costs-lint`; the runtime's dispatch |
| A20, A21 | composites route, never call a sibling | A9; the derive |
| A22 to A24 | a change is answered once, by its owner; answers of a dropped scope dropped, `Close`'s delivered | update tests of the owners; the runtime; `lint-layers` (`owner`, `vaults::Close`) |
| A25, A26 | stale answers dropped by ticket; presses while waiting | update tests; the kernel's `withheld` and its gate tests; `lint-layers` (ALLOW) |
| A27, A28 | stopping jobs; no job input outlives its scope, a seal runs to its end | the runtime; a runtime test |
| A29 | Back, Cancel, hide and refusals of every step flow | the blanket impl; the kernel's runner tests |
| A30, A31 | refusals typed; worded exhaustively in `present` | `lint-layers`; `lint-strings`; clippy |
| A32, A33 | Practice refuses at the gate and at the key boundary | the kernel's `withheld` and its gate tests; update tests; `faraday-keys`; `lint-layers` (ALLOW) |
| A34 | a secret file written whole or not at all | the port's types; the adapters; an adapter test |
| A35 | only the owners build `faraday-keys`' jobs and views, sign a message, and call `Job::heavy` and `Job::seal` | `clippy.toml` |
| A36 | only a feature that carries its item sends `Follow`, and carries it on `Moves` | update tests of each such feature and of the session |
| A37, A38 | the nonce history is the vault owner's, kept only while the setting is on and a vault is open, written at a sealing lock | `lint-layers` (owner edges); `clippy.toml`; update tests of the vault owner |
| A39 | a silent payments wallet's label count in a vault is raised, never lowered | update tests of the vault owner |
| A43 to A53 | the shared structures every feature takes from the kernel (§14) | review; the ratchet each rule's Open names where it has one |
| A42 | the flow container draws Continue from the step's `onward`; no feature names `FlowPress::Forward` | `lint-layers` |
| A40, A41 | the signed amounts are the vault owner's, compared and noted whatever the setting says, written (setting on only) at a sealing lock and at a vault's own Lock, never over a record the vault holds | `lint-layers` (owner edges); `clippy.toml`; update tests of the vault owner |

## 14. What every feature takes from the kernel

These rules say how new code is written until each shared structure has every caller. Each names
the one owner, what is not written beside it, and, in its **Open:** line, what is not built.

- **Rule A43. A wait is the kernel's.** A late answer is counted only through `Waiting` and
  `Ticket` (A25); a feature has no `wrapping_add(1)` ticket, no ask-id field, no "round" or
  "pending" flag of its own. A set of live asks of one kind (an Outbox file's, one per slot) is a
  keyed `Waiting`, and a wait a reset must keep (Another in BIP-85, a fresh Keygen) survives the
  rebuild by `#[lock(keep)]` or by `Waiting`'s own equal. **Open:** the keyed set and the wait that
  survives a reset are not in the kernel (`Waiting::at_lock` ends the wait today), and about
  175 hand tickets in features and 150 tests count the wait by hand; no ratchet counts them.
- **Rule A44. A lock's wipe is derived.** An `AtLock` is derived on a struct (A11); a state that
  holds nothing says so with `plain_at_lock!` (or `reset_at_lock!(T => value)` where a lock puts
  it back to one value), and a `Holds` with nothing set is `Holds::NONE`,
  never a literal or an empty hand-written body. A hand `AtLock` is written only for an enum or a
  struct `HAND_WRITTEN_AT_LOCK` names. A fresh state that must keep a count across a lock says so
  on the field. `lint-layers`' A11 refuses a hand impl (on a struct or an enum) that holds
  nothing, a crate's own `macro_rules!` that writes an `impl AtLock`, and a `Holds { .. }` literal
  that sets nothing. **Open:** 49 hand `impl AtLock` (on enums and on the listed structs) and 109
  `Holds {` literals that set a flag remain; `#[lock(keep)]` is not built.
- **Rule A45. A refusal is worded once, by the domain's table.** A refusal whose type is a domain's
  (`faraday_keys::Refusal`, a PSBT reason, a vault put, a time-stamp's) is worded by one words
  table for that domain beside `faraday_present::refused::refusal_words`, and a feature wraps the
  domain's type (A30), never a mirror enum of its own variants, a local `match` that words them,
  or the empty `enum Refusal {}` with a stub `Worded`. A feature with no refusal says so with
  `Never` (`type Refusal = Never`), which implements `Worded` and `Refused`. A domain type a
  feature would mirror is added to the kernel's `public_domain!` list instead (A14, held by PUB).
  **Built:** the tables are in `faraday-present`: `refusal_words` (keys' refusals),
  `vault_put::put_words` (a vault's put, with the vault's name where the page has it),
  `psbt_error_words`, `psbt_reason_words` and `psbt_unchecked_words` (a PSBT's refusal, an input's
  reason, a signature not checked), `system_reason_words` (the operating system's reason, the
  Starter's pages), `ots_error_words` (a time-stamp's refusal, `faraday_ots::Error`, on the kernel's
  list and carried whole by Time-stamp check) and `vault_error` and `vault_export_error` (a vault
  file's, and the same for one entry written out as KeePass). A stick's or a file's failure
  (`faraday_files::Failed`) is worded where it is made, by the adapter or `faraday-files`, and a page
  shows its `words()`; no table is needed, and a page that matched its `Kind` to word it would be
  counted. `lint-layers` rule DOMAIN counts a feature's arm that words a variant of one of those
  types (and of `faraday_files::Kind`) itself, per crate in `tools/lint-layers-domain.json`, and the
  counts only fall (none is left). **Open:** the mirrors (a feature's enum of a domain type's
  variants, many of them) remain in their features, each to be replaced by its domain type on the
  list.
- **Rule A46. English is the wording crate's.** No `update`, `state` or `msg` module forms text
  (A30), and no crate reads `faraday_strings::EN` outside a `present` module or a `Show`. Plurals,
  joins, units and limits are arguments to the one string, not pieces a feature joins; the word for
  the medium ("stick", "card or stick") is a table on `Show`, chosen once from the product, never
  a `card: bool` at a site. Text no screen shows (a log line, an adapter's error kept for the
  console) carries `// not shown: <why>`, the mark `lint-strings` reads. **Open:** about 22 crates
  read `EN` outside a `Show`. **Built:** the medium table (`Show::medium`, `faraday_kernel::medium::Words`);
  what is left of it is in 04 §12.6's row for the medium's noun.
- **Rule A47. Every notice is answered by name.** A feature's `notice` names each arm it handles
  and says what it does with the rest in one place, as the default does (owner, 2026-12-09):
  `Feature::notice` and `StepFlow::notice` do nothing with any notice, which keeps a page left's
  secrets until a lock and lets the runtime's hide take them off the screen (A13), so a feature
  with nothing to do writes no `notice`, and one that acts on some notices answers those and leaves
  the rest to one `_ => {}` (or an `if let`), never an arm per ignored notice. **Open:** `_ =>` arms
  remain in the session and settings owners, and features still list ignored notices arm by arm.
- **Rule A48. A flow's steps are the runner's** (owner, 2026-12-09). The runner keeps which steps
  are done: a step's done mark, the first step not done, Back and Open follow from them, and a flow
  gives only each step's answer, so `back` and `open` become defaults a flow overrides when a
  step is not reachable. A flow runs on the runner (§9) and has no hand-kept step order or done
  flags, and codex-shares' worksheet and Add a key are flows. **Built:** the record and the
  defaults, for a flow that names `Navigation::Runner(go)` (Vanity does). A step is done when the
  flow went on from it (its place in `steps()` moved later, by Forward, by a press that moves on
  by itself or by a flow that begins past it), and stops being done once the answer it had is
  gone; the first step not done is where Back from a later step, a row and a page come back
  to are measured. The record is kept across a page left (A13) and dropped with the flow's end
  and at a lock. **Open:** the other flows still write their own `back` and `open` (counted per crate by `lint-layers`, `tools/lint-layers-nav.json`, counts only fall) and keep
  their own done flags, on `Navigation::Own`, the default; they move to the runner's as their
  crates move, and `Navigation::Own` goes with the last. Codex-shares and Add a key do not use it.
- **Rule A49. A session read is one function.** A file by id, a key by fingerprint, a key's
  name, the inbox's filters, "waits for its backup" and a key's block are read through one
  accessor of the session's reader (`PickDecl`, `kind_line`, `key_block`), not worked out by each
  reader; there is one rule for a key's display name, `faraday_keys::own_name` (01 §2.4), which every
  place that names a key asks. **Open:** the lookups of a key by fingerprint and of a file by id are written in each feature.
- **Rule A50. Routing is derived and declared once.** A composite's fan-out over its children,
  an out mapped to its own out, "open this area with an argument", a press that mirrors another
  (`Press` and `Own`), who asked for an answer and a built flag beside `wired` are derived from the
  child list or a registry, not written per child or per pair; an out or an answer is never
  dropped without being named (`Route::Drop` names its reason). A feature's anchors, `JOBS` and
  `CARRY` are declared once beside its state, every anchor drawn is declared, and no two features
  share a scope (09). **Open:** no derive exists; about 330 sites are written by hand,
  272 `Anchor {` literals are not checked against what is drawn (five misses are known). The idle
  warning's key is one function both products ask (`faraday_device::frame::warning_keys`).
- **Rule A51. A feature uses the shared ask structures.** Reading a file as text, asking for N
  files with their counters, a camera stream's state, two or more flows hosted in one feature,
  progress and stepped work, keyed sets and caches, a search box and its tick list, and the
  settings' declaration are each one kernel or part structure (the nearest today: the Inbox
  asks, the camera's holder in 06 §6.2, `Compute::progress`), and a feature does not rebuild one
  as a flag, parallel options or a field list; a press is addressed by a typed id, never by its
  position in a list. There is one search matcher, `faraday_text::finds` (case, punctuation and a space between a letter
  and a digit do not count, so "bip85", "BIP-85" and "bip 85" find alike), used by Home's Find, Settings,
  the codes and a vault's lists. **Open:** none of the other structures is a shared part yet, and `Offered` has no methods for what features
  lift by hand.
- **Rule A52. The vault owners write through one gate.** A vault's write gate, its check, its
  caches and its after-write steps are the vault owner's, written once and used by the owners
  of the contents, the seal and the list; a feature calls it and does not repeat a refusal or a
  cache. **Open:** they repeat today.
- **Rule A53. A rule is held by a type or a lint, or it is not held.** A rule held by a comment, a
  name, a marker (`// not shown`), a call order or a name chosen to pass a lint is not held; the
  rule is a type, a derive or a ratchet that only falls, or it is written as "review only" in
  the table that lists it. **Open:** about 240 sites hold a rule by comment, name or marker.

## Changes asked of earlier sections

- Section 01, §4.1: the sketch of `AtLock` becomes `holds`, `hide` and `at_lock` (§2.3 here);
  `Effects` becomes one ordered list of `Fx` (§4.1), with `Change`, `Done`, `Stop`, `Then` and
  `Note` beside orders, asks, jobs and outs; `Ctx` is `View` plus `Compute` (§5); `Feature` gains
  `start`, `notice`, `refuses` and `Refusal` (§2.1). Reason: the runtime needs `holds` and `hide`
  before a seal, P18 needs one order across kinds, and the gate must be one function.
- Section 01, §4.3, A8: name the three shared owners (the session, the vault composite, the
  settings) held by the root beside its app composite, read through `View`'s kernel traits and
  changed only by a `ChangeFor` (§7). Reason: A7 and the borrow of `Ctx` while a sibling is
  updated rule out the session as a child of the device composite.
- Section 01, §5, the module table: `state`, `msg` and `update` never name `faraday_strings`
  (A30). Reason: an update forms no text; wording is `present`'s.
- Section 01, §1 metadata: add `owner = true` for the crates of the three shared owners (A24).
- Section 02, §4.1 and P11: the storage and host adapters write every file under a temporary name,
  read it back, then rename; a write that fails removes (zeroes, on FAT) what it wrote before it
  answers, and its `Failure` says when a temporary file could not be removed, so the app can name
  it (A34). Reason: a file that may hold a secret is written whole or not at all.
- Section 02, §2.2: `AskFor`'s shape is §4.2 here (the erased reply built only by `new` and
  `map`, and `into_parts` for the runtime).

## Questions for later sections

- Section 06: S9 (each product fixes its modes) is held also by `Mode::offered` (§11), which
  the product crate fills from the same list `Root::mode` keeps.
- Section 07: the tests table needs rows for A36 (who sends `Follow`, and carries on `Moves`).
- Section 04: the step-flow template's model filled from `StepFlow` (§9.2), the memo of a
  `present` (A18), and how a note's words reach the snackbar organism.
- Section 05: the runtime's serving of changes (§7.3) beside asks; the order of a lock (`hide`,
  `Stop` and the wait of A28, the seals, `at_lock`, `Ask::Keep`, `Exit`); `Carried` and how each
  feature's `start` reads it and what it keeps; the log of `Public` messages and their replay.
- Section 06: each root's model (the three owners and the app composite), its `Page` enum and
  navigation, and how each stream fact becomes a feature's message.
- Section 09: the feature crates, which features share one, the owners' crates, and the part that
  holds the making of a key (§9.3).
