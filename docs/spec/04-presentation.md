# Presentation (present and draw) and the UI kit by atomic level

**Kind:** Spec
**Open:** what this section's own **Open:** lines name, and the rows of §12.6's table whose Built column says what is not. The tokens, atoms, organisms, templates and the presentation kernel are built.

This section gives presentation's two stages in full: `present`, which works out everything a
screen shows into a model, and `draw`, which reads the model and paints through the kit. It says
where the wording reaches `present` and nowhere else, what the runtime's memo of a `present` is,
how a frame's layout facts come back (to the next frame's drawing, or to `update` as messages),
where a component's motion lives between frames, how a frame's drawn text is cleared after it is
painted, and how a frame that shows a secret is never kept. It arranges the kit by atomic level
(tokens, atoms, molecules, organisms, templates), says what each level holds and may name, and
places `main`'s components in it, the flow container, the menu page container, the pane
container and the screen frame as templates, and names the one owner of each behaviour many
screens share (§12.6). It is written for whoever writes the kit, a
feature's `present` and `page` modules, the presentation kernel crate (§2), the product crates'
`Root::frame` (section 06) and the runtime (section 05). It answers the questions sections 01 and 03 left for it. Rules continue section
01's numbering: V5 onward for presentation, K9 onward for the kit.

## 1. One frame, in order

What happens between the last event of a settled dispatch (03, A15) and the frame the root
paints. Section 05 owns the runtime's loop; this is the part presentation depends on.

1. The runtime builds `View` (03 §5) and `Show` (§3) for the top states it owns.
2. It builds a `Ui` over the canvas with the pointer and the focus as the last frame left them
   (`Pointer`, §7.1), the motion store (§8)
   and the theme from `view.settings`, and calls `Root::frame` (section 05 §1) with the top
   states it lends (`Tops`), `View`, `Show` and the `Ui`.
3. The product crate's `frame` presents the app's frame and the page its navigation shows, from
   the top state that holds it (an owner's page from `Tops`), into a `ScreenModel` (§4) that is a
   local of `frame`, and then draws that model through the screen template. No state changes; the
   memo (§6) may fill.
4. `Ui::finish` gives the frame's output (§7): hits, anchors, the page and sheets drawn, scrolled
   regions, laid facts, whether a secret was drawn, and whether motion wants another frame.
5. The model is dropped when `frame` returns. Any reveal guard it borrowed ends here (01 §8.2).
6. The canvas holds the frame painted, its blends run in bands of rows (05 §2.5 step 4), and the
   drawn text is wiped (§9).
7. The runtime compares the frame's laid facts with the last ones sent; each one that changed
   becomes a message, routed before the next event, and one more frame is drawn (§7.3).

- **Rule V5.** `present` and `draw` run once per frame drawn, in that order, with no `update`
  between them, and the model never outlives its frame. Held by `Root::frame` (the model is a
  local of it, borrowing the top states the runtime lends) and the compiler (`'s`).
- At a lock or an end the runtime drops with the model everything it keeps of the frames: the
  last frame's output (its hits and laid facts), the last laid fact kept per `Anchor` (V17), the
  pointer and focus state, the note queue (§10), the memo (§6) and the motion store (§8).

## 2. Where the stages live

The kernel never depends on the kit (01 §1), and a page's types are the kit's. So the traits
that join a feature to the kit, and the generic fill of the step-flow template, live in one
application crate between them.

**Decision: a presentation kernel crate (`layer = "app"`, `role = "present"`) holds `Present`,
`Page`, `Drawn`, `ScreenModel`, `ShowFlow`, `FlowPress` and the step-flow fill (§4, §5), and
the helpers every `present` shares (`offer`, `line`), and `busy` and `foot`, which only the
fill and the product frame call (V27).** It depends on the kernel, the
port, the domain and the kit (its templates and organisms, and the atoms' `Pressed`, `Ui`,
`Shown`, `Offered` and `Laid`); it never depends on a feature, the runtime, an adapter or a root.
Every feature crate and every product crate depends on it. The runtime does not: it calls
`Root::frame` (section 05 §1), whose arguments are the kernel's `View` and `Show` and the kit
atoms' `Ui`, and each product crate writes its `frame` with the presentation kernel. Reason:
`Present` must be in the crate that writes its blanket impl for step flows (the orphan rule), and
that crate must name the kit's models, which the kernel may not. Turned down: the step-flow fill written in each flow's `present` module, which lets one flow
forget to dim Back while a step runs.

```rust
/// In the presentation kernel. The first stage. The model may name the kit's model types
/// (`Offered`, `Content`, a template's model), never a drawing function.
pub trait Present: Feature {
    type Model<'s>;
    fn present<'s>(state: &'s Self::State, view: &View<'s>, show: &Show<'s>) -> Self::Model<'s>;
}

/// In the presentation kernel. The second stage. `Press` is what a press on this page sends (§2.1).
/// A page draws nothing: its model is a template's model, which the screen template draws.
pub trait Page: Present {
    type Press: Pressed;
}
// with `for<'s> Self::Model<'s>: kit::Template<Self::Press>`, checked where `Page` is implemented

/// In the kit's templates, sealed: implemented by the templates' models alone (`MenuPageModel`,
/// `FlowModel`) and the sheet organism's model a sheet page gives (K13). The one call that draws
/// a page.
pub trait Template<A: Pressed> {
    fn draw(&self, ui: &mut Ui<'_, A>);
}

/// In the kit's atoms. A press: copied into the frame's hit list, compared for hover, focus and
/// the pressed layer. Not Public: a typed character is a press.
pub trait Pressed: Clone + PartialEq + Send + 'static {
    /// Given by `#[derive(Pressed)]` from the `#[hides]` marks (§11.1).
    fn hides(&self) -> bool;
    /// The variant's name with its crate ("faraday-power.Away"), given by the derive (07 TS17).
    fn kind(&self) -> &'static str;
    /// Given by the derive from the `#[held]` marks (V31). Not built.
    fn held(&self) -> bool;
}
// with `<Self as Feature>::Msg: From<Self::Press>`, checked where `Page` is implemented
```

**Decision: the kit takes a typed press only at its edge (F355).** A press a page or template gives
is put in the frame's press list, and the atoms, molecules, organisms and templates carry its place
in that list, so their drawing code is compiled once rather than once per feature's press type; a
press on the screen gives the feature back the typed press at that place. Reason: compiled per press
type, the kit stood about 51 times in the stick program (10.4 MB of its 22.3 MB of machine code) for
no speed. Turned down: keeping `Ui<'_, A>` generic, which costs the copies and buys nothing the
body uses.

**Open:** F355 is not built: every kit function takes `Ui<'_, A>` with `A: Pressed`.

**Decision: `Page::draw` is not written per screen; a page gives its model, and the screen
template makes one template call for every page.** A page's `present` returns a template's model
(a menu page's, a step flow's, a sheet's), and `Template::draw` draws it; no page has a drawing
function of its own (K22, §12.6). Reason: on `next` every page wrote its own `draw`, and each one
was a place to draw a part by hand instead of declaring it. Turned down: `Page::draw` kept per
screen with a lint over its body, which leaves the place to draw open and holds it by counting.

**Open:** `Page` still has `draw` (`app/kernel/faraday-present/src/stages.rs:20`), and every page
writes it: 36 feature and owner pages and the presentation kernel's impl for step flows
(`app/kernel/faraday-present/src/flow.rs:280`); `kit::Template` is not built. Until `draw` is
gone, a `lint-layers` ratchet counts the `Page` impls that define `draw`, its ceiling in
`tools/lint-layers-k8.json` (counts only fall); the ratchet is not built. The body and sheet
enums' `Drawn` impls do more than lift a model: six arms work out the window's size and call
`sheet::dialog` themselves (`app/composites/faraday-{checks-area,files-area,device}/src/page.rs`,
`app/products/faraday-{demo,device}-product/src/page.rs`); the same ratchet counts them.

### 2.1 Presses are their own type

A hit list holds a copy of each press for the frame, and the pointer's hover and the pressed
layer compare presses (`main`'s `is_hovered`, `is_pressed`, inventory `features/ui-press.md`).
That needs `Clone + PartialEq`. A feature's `Msg` cannot be `Clone`: its answers move secret
types (03 §7.4, the MuSig2 round; 01 K-3).

**Decision: a page draws on `Ui<Self::Press>`, a type of the feature's presses alone, and the
feature's `Msg` is `From<Press>`.** The runtime matches a press against the last frame's hits and
gives it to `Root::press`, which names the top state it is for (`Addr`) and converts it with
`From` into that state's message (a composite's `From` turns a child's press into the child's
message); it is then routed (03 A9). Reason: it keeps K-3 (no
secret-moving variant is ever cloned) and gives the kit what it compares. Turned down: `Ui<Msg>`
with a derived `again()` that clones only the pressable variants, which a page could break with a
hit on a variant that cannot be copied, found only at run time.

- **Rule V6.** A press type is not required to be `Public`. A press that carries typed input (an
  on-screen keyboard key, a dice face, a word chosen from the list) reaches `Msg` in a
  `#[withheld]` variant, so it is never logged or replayed (03 A14, 01 M2). Held by the
  `Message` derive (a withheld variant logs its kind alone) and by `lint-secrets`, which refuses a
  public variant of a `Msg` whose payload is a press type that names a key, a character or a word.
- A composite's `Press` has one variant per child's `Press`, and its body enum lifts a child's
  model into it: `ui.within(Press::Child, |ui| m.draw(ui))` (§7.1), `m` the child's template
  model and `draw` its `Template::draw` (§2). A step flow's press type
  is the presentation kernel's `FlowPress<S, P>` (§5), with `FlowMsg<S, M>: From<FlowPress<S, P>>`
  where `M: From<P>`.

### 2.2 The module rule, completed

Section 01 §5's table holds, with these additions, all in `lint-layers`' module rule:

| Module | Also never names |
|---|---|
| `state`, `msg`, `update` | `Show`, `Memo`, `faraday_strings` (any path, `EN` included), `Worded::words` |
| `present` | `Ui`, the kit's drawing functions |
| `page` | `View`, `Show`, `faraday_strings` |

- **Rule V7.** No crate re-exports `faraday_strings::Strings`, `faraday_strings::EN` or
  `faraday_strings::fill` under another path. Held by `lint-layers`, which refuses a `pub use` of
  the wording crate outside it, so the module rule on its paths cannot be dodged.

## 3. The wording reaches `present` alone

`update` receives `View` through `Ctx`. With the strings in `View`, an update could form text
through `cx.view.strings` without naming the wording crate, and A30 ("an update forms no text")
would not hold.

**Decision: `View` holds no strings. The wording reaches `present` only, in `Show`, which the
runtime builds and only `present` is given.** `Worded::words` takes `&Show` instead of
`&'static Strings`, so a value can be worded only where a `Show` is. Reason: it makes A30 a
rule of the types. Turned down: the strings in `View`, with A30 held by review, which no check
would catch an update breaking.

```rust
/// In the kernel (`cx`). What present has beside View. Built only by the runtime.
pub struct Show<'a> {
    strings: &'static faraday_strings::Strings,
    memo: &'a Memo,              // §6
    note: Option<NoteUp<'a>>,    // §10
}
impl<'a> Show<'a> {
    pub fn strings(&self) -> &'static faraday_strings::Strings;
    pub fn memo(&self) -> &'a Memo;
    pub fn note(&self) -> Option<NoteUp<'a>>;
    /// The runtime's and test support's only (clippy `disallowed-methods`).
    pub fn new(strings: &'static faraday_strings::Strings, memo: &'a Memo, note: Option<NoteUp<'a>>) -> Self;
}

pub trait Worded: Send + 'static {
    fn words(&self, show: &Show<'_>) -> Line;
    /// The key the note names, if it names one (a key added); `None` by default (04 §10).
    fn names_key(&self) -> Option<Fingerprint> { None }
}
```

- **Rule V8.** An update forms no user-facing text. Held by two things together: the type
  (`Ctx` and `View` hold no `Strings`, and `Worded::words` needs a `Show`, which `update` is never
  given and cannot build: `Show::new` is in `disallowed-methods` for every application directory
  but the runtime's and test support's), and the module rule of §2.2 (the update modules never
  name `faraday_strings`, so they cannot reach the `pub static EN`). A domain function that words
  its own output (01 §2.2: a printed sheet, a file's text) still words it in the domain; what an
  update keeps is the domain's typed answer, worded by `present`.
- The language of what `present` words is the runtime's choice (one static per language, `main`'s
  F68), given to `Show::new`. Text the domain words (01 §2.2) stays in the domain's language.

## 4. The screen model and the root's frame

The product crate's `Root::frame` presents a `ScreenModel` and draws it. Its body and the sheets
over it are the product crate's `Body` and `Over` enums, one variant per page model, and its
`Press` has one variant per top state's press (section 06 §4.2). Left generic here.

```rust
/// In the presentation kernel. The root's model for one frame.
pub struct ScreenModel<'s, B, O, R: Pressed> {
    /// Which page: the motion store's scope (§8) and the page turn's.
    pub page: Anchor,
    /// The screen template's model: navigation, top app bar, pills, busy line (§12.4). The top
    /// bar's `power` is the Power control a device app shows (a press and its label); a bar
    /// without one leaves it `None`.
    pub frame: kit::screen::FrameModel<'s, R>,
    /// The page under the sheets: one variant per page the root holds.
    pub body: B,
    /// Sheets and dialogs over it, each with its anchor, the lowest first; only the top one
    /// takes presses.
    pub over: Vec<(Anchor, O)>,
    /// The note on show (§10): its snackbar model, its id and its time left, worded by
    /// `faraday_present::note_on`.
    pub note: Option<NoteOn<'s>>,
}
/// `NoteOn { bar: SnackbarModel<'s>, id: u32, left_ms: u64 }`.

/// In the presentation kernel. A body or sheet enum makes the one template call for the variant
/// it holds (`Template::draw`, §2), each page's presses lifted into the root's `R` (`Ui::within`,
/// §7.1); it draws nothing else.
pub trait Drawn<R: Pressed> {
    fn draw(&self, ui: &mut Ui<'_, R>);
}

/// In the presentation kernel. What a root's `frame` calls once it has the model.
pub fn draw<B: Drawn<R>, O: Drawn<R>, R: Pressed>(m: &ScreenModel<'_, B, O, R>, ui: &mut Ui<'_, R>) {
    kit::screen::draw(m.page, &m.frame, ui, |ui| m.body.draw(ui), &m.over, |o, ui| o.draw(ui), m.note.as_ref());
}
```

The screen template records the page's anchor and the sheets' anchors, lowest first, in
`FrameOut::page` and `FrameOut::sheets` (§7.1), which the runtime's `Seen` reads (section 05).

- **Rule V9.** A model holds no coordinate, no size and no rectangle: widths are classes
  (the flow's `Reach::{Column, Wide}` and the open step's `Width::{Column, Wide, Full}`, 03 §9.1), rows are counts, and every place is the kit's. Held by
  the kit's model types (none has a field of `f32` units or a `Rect`) and by `lint-layers`, which
  refuses `faraday_draw::geom` and the tokens' dimensions in a `model` or `present` module.
- **Rule V10.** The model is the same at every window size but for what `present` chooses by the
  size class it reads from `view.facts.display` (which rows the session owner's `present` gives
  the session pane's compact mode on the Pi, for example; inventory `features/small-panel.md`). The compact layouts, the pin bar and the page per step are
  the templates' (§12). Held by V9 and by the templates' signatures.
- **Rule V11.** A refused control is drawn from the one gate (03 A10): `present` sets each
  control's `Offered` with `offer::<F>(state, &msg, press, view)`, which asks `F::refuses` and
  gives `Yes(press)` for `None` and `Refused(press, drawn)` for a refusal, `drawn` being the
  refusal's `Refused::drawn` mapped to the kit's `Drawn`. A refused control is drawn dimmed, or as
  usual for `AsUsual` (an eye, a Show button); its press is still taken, and `route` answers it
  with the refusal, whose reason stands at the foot until the next press (§12.6.2; F292 as F339
  amends it). A control the model offers no press for is `No`: drawn
  dimmed, it takes none. Held by the kit (`Offered` is the only way a control model is enabled or
  not) and the update tests of each refusal.

```rust
/// In the kit's atoms: what a control offers.
pub enum Offered<R> { Yes(R), Refused(R, Drawn), No }
pub enum Drawn { Dimmed, AsUsual }       // `faraday_atoms::Drawn`: the kernel's (03 §10), mapped by
                                         // `offer`; not the presentation kernel's trait `Drawn<R>`
```

A control whose work is running is not a fourth case: the gate refuses its press while the job
runs (03 A29), and the busy line says what runs (§5's `busy`).

## 5. The step-flow template filled from `StepFlow`

Section 03 §9.2 lists what `StepFlow` reads out. `StepFlow` has no press type; the presentation
kernel adds one in `ShowFlow` and fills the step-flow template's model from both, once, for every
flow.

```rust
/// In the presentation kernel. What only the flow can say: written in its present module.
pub trait ShowFlow: StepFlow
where
    <Self as StepFlow>::Own: From<<Self as ShowFlow>::Press>,
{
    /// What a press on the flow's own controls sends.
    type Press: Pressed;
    fn title(&self, s: Self::Step, show: &Show<'_>) -> Line;
    /// One line of Your choices: never a secret (03: `Answer: Public`). It says whether the
    /// answer is data (the mono face) or an address (whole, in the narrow form).
    fn choice(&self, a: &Self::Answer, show: &Show<'_>) -> ChoiceLine;
    /// The step whose row stands for `step`: its own by default; one row for several steps.
    fn row_of(&self, step: Self::Step) -> Self::Step { step }
    /// Whether `step` counts in "Step N of M": a nested flow's question does not (F351 point 7).
    fn counted(&self, step: Self::Step) -> bool { true }
    fn before(&self, at: Self::Step, steps: &[Self::Step]) -> Option<Self::Step>; // default: the step before `at`; the bar's way back is named after it
    /// Rows under a step's own (keys under Signers: fingerprint, name, mark), each opening that step.
    fn rows_under(&self, step: Self::Step, view: &View<'_>, show: &Show<'_>) -> Vec<KeyLine> { Vec::new() }
    /// Addresses under a step's own, before its keys (a verified change output, its path over its
    /// address), each opening that step.
    fn addresses_under(&self, step: Self::Step, view: &View<'_>, show: &Show<'_>) -> Vec<AddressLine> { Vec::new() }
    /// What stands pinned at the foot of Your choices' pane, under a hairline.
    fn foot<'s>(&'s self, view: &View<'s>, show: &Show<'s>)
        -> Option<Content<'s, CardPress<Self::Step, <Self as ShowFlow>::Press>>> { None }
    /// The current step's card: the content organism's blocks.
    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>)
        -> Content<'s, CardPress<Self::Step, <Self as ShowFlow>::Press>>;   // no Forward, Back or Cancel (V25)
    /// The word on the container's Continue: Continue, or the step's own word where the
    /// specification names one (F338).
    fn onward_label(&self, at: Self::Step, view: &View<'_>, show: &Show<'_>) -> &'static str;
    /// Whether the step's onward act is a hold (DESIGN §2 principle 7); the default is false.
    fn onward_held(&self, at: Self::Step, view: &View<'_>, show: &Show<'_>) -> bool { false }
    /// The Continue's words where they carry a value (Vanity's "Search for {prefix}"); the
    /// step's `onward_label` stands where this says none, the default.
    fn onward_text(&self, at: Self::Step, view: &View<'_>, show: &Show<'_>) -> Option<Text> { None }
    /// What stands under Your choices' rows (FLOW-CONTAINER §1).
    fn under<'s>(&'s self, view: &View<'s>, show: &Show<'s>)
        -> Option<Content<'s, CardPress<Self::Step, <Self as ShowFlow>::Press>>> { None }
    /// What the open step takes of what the session holds (§12.6.10): `None`, the default, where
    /// the step takes nothing loaded. The flow declares; the fill builds the rows.
    fn pick<'s>(&'s self, at: Self::Step, view: &View<'s>, show: &Show<'s>)
        -> Option<PickDecl<'s, <Self as ShowFlow>::Press>> { None }
    /// A notice over the card with its one action (Create's BIP-85 child seed notice, F166):
    /// its head, text, action word and the flow's own press the action and closing it send. The
    /// fill places it as the flow's dialog where Cancel's question does not stand.
    fn notice_line(&self, view: &View<'_>, show: &Show<'_>)
        -> Option<NoticeLine<<Self as ShowFlow>::Press>> { None }
    /// A secret file the flow saves unencrypted once the person holds for it (F129). The fill places
    /// Save without encryption? as the flow's dialog; the flow draws none of it.
    fn plain_line(&self, view: &View<'_>, show: &Show<'_>)
        -> Option<PlainLine<<Self as ShowFlow>::Press>> { None }
    /// The wallet the session held back for the wallet confirmation sheet (F254, F132), with
    /// the flow's presses for its hold and its Cancel. The sheet's rows are worked out once when
    /// the wallet is held (`confirm::WalletConfirm::of`); the fill places the sheet (the keys,
    /// the checksum, the compare line, Hold to add this wallet, error-toned where a key not of
    /// its own spends it alone, and Cancel) as the flow's dialog where Cancel's question does
    /// not stand. The flow refuses every other press while it stands.
    fn confirm_line(&self, view: &View<'_>, show: &Show<'_>)
        -> Option<ConfirmLine<'_, <Self as ShowFlow>::Press>> { None }
    /// The register sheet the flow has open (Spend's Register this wallet, `main`'s
    /// `register::sheet`): the wallet's shape, its two readings where the spend cannot tell
    /// them apart, the name (the text-field part's read), the refusal of the last hold, and the
    /// keys with the press that ticks each and the checksum, each worded by the flow, with its
    /// presses for each. The fill draws it as the wallet confirmation sheet
    /// (`confirm::register_dialog`: the field, the key block's entries, the compare line, Hold to
    /// register, Cancel as its action and close) and places it as the flow's dialog where
    /// Cancel's question and a confirmation sheet do not stand.
    fn register_line(&self, view: &View<'_>, show: &Show<'_>)
        -> Option<RegisterLine<'_, <Self as ShowFlow>::Press>> { None }
}

/// In the presentation kernel (`vault_keys`). The open vaults' key rows: each key record of an
/// open vault that the session does not hold, under its vault's name, the record's label (or
/// "Seed") over its fingerprint. `rows` is the lookup a flow checks a press against; `blocks`
/// draws them, each row as the flow's gate offers its own press for the fingerprint (its
/// refusal, 03 A10): a row refused dimmed dims its vault's list. A flow short of a known wallet's
/// key reads its record by `row_for`: the first in any open vault that is the wallet's own key, as
/// the vault owner's read says (`VaultKeys::wallet_keys`), never another key of its fingerprint.
/// No screen lists an open vault's
/// keys itself, nor builds the wallet confirmation sheet itself (`lint-layers` K9 rules i and j, 01 §6.4).
pub fn rows(view: &View<'_>) -> Vec<VaultKeyRow>;
pub fn row_for(view: &View<'_>, wallet: WalletId, fingerprint: Fingerprint) -> Option<VaultKeyRow>;
pub fn blocks<'s, A>(view: &View<'_>, s: &'static Strings,
    offer: impl Fn(Fingerprint) -> Offered<A>) -> Vec<Block<'s, A>>;

/// In the presentation kernel (`flow`). A step's pick as the flow declares it: the question,
/// which kinds it takes and, for each item the fill hands it, what it takes; and its ways in.
/// Private fields: only the fill reads it. It has no order field and names no row type.
pub struct PickDecl<'s, P> { /* private */ }
impl<'s, P> PickDecl<'s, P> {
    /// A pick under its question, taking nothing yet.
    pub fn new(question: &'static str) -> Self;
    /// Takes keys: the fill asks once for each key the session holds. No take: the key is not
    /// listed; two or more: a row each (Lightning's two nodes of one key).
    pub fn keys<T: IntoIterator<Item = PickTake<P>>>(self,
        take: impl Fn(KeyId, &KeyView<'_>) -> T + 's) -> Self;   // the handle beside the view
    /// Takes wallets, asked once for each loaded wallet.
    pub fn wallets<T: IntoIterator<Item = PickTake<P>>>(self,
        take: impl Fn(&WalletView) -> T + 's) -> Self;
    /// Takes held files, asked once for each file of the Inbox.
    pub fn files<T: IntoIterator<Item = PickTake<P>>>(self,
        take: impl Fn(&FileView) -> T + 's) -> Self;
    /// A key of a kind the session holds outside its keys (the aezeed Convert reads), when it
    /// holds one: its row stands last among the keys, its head and line the pane's, from what the
    /// session holds of it.
    pub fn apart(self, kind: HeldApart, take: PickTake<P>) -> Self;
    /// The step's ways in: an opener of the ways-in part, the part's read view, and the flow's
    /// press that carries the part's.
    pub fn ways(self, opening: faraday_ways_in::Opening, part: faraday_ways_in::Read<'s>,
                lift: fn(faraday_ways_in::Press) -> P) -> Self;
}

/// In the presentation kernel (`flow`). What the step takes of one item. Private fields.
pub struct PickTake<P> { /* private */ }
impl<P> PickTake<P> {
    /// The item, chosen (ticked, where `several`) or not, and what a press on it sends.
    pub fn of(chosen: bool, press: P) -> Self;
    /// Refused for its reason: the row stays, dimmed, the reason as its line, no press.
    pub fn refused(self, reason: Text) -> Self;
    /// The flow's own second line, in place of the pane's.
    pub fn line(self, line: Text) -> Self;
    /// One of several rows of one key: the row's own head, naming the row and the key
    /// (Lightning's "LDK node · {key}"); its line stays the pane's key line.
    pub fn head(self, head: Text) -> Self;
    /// The step takes several: a checkbox, `chosen` meaning ticked (Restore's share files).
    pub fn several(self) -> Self;
    /// A press opens the item and chooses nothing: the chevron (Spend from a backup's wallets).
    pub fn opens(self) -> Self;
}

/// In the kernel (`shared::session`). A kind of key the session holds outside its keys.
pub enum HeldApart { Aezeed }

/// In the presentation kernel: a step flow's presses.
#[derive(Pressed)]
pub enum FlowPress<S, P> { Forward, Back, ForwardAgain, Open(S), Cancel, CancelSure, CancelNot, ClearSure, ClearNot, Own(P) }
impl<S, M: From<P>, P> From<FlowPress<S, P>> for FlowMsg<S, M> { /* each to its FlowMsg; Own(p) to Own(p.into()) */ }

type PressOf<F> = FlowPress<<F as StepFlow>::Step, <F as ShowFlow>::Press>;

impl<F: ShowFlow> Present for F {
    type Model<'s> = kit::flow::FlowModel<'s, PressOf<F>>;
    fn present<'s>(s: &'s Flow<F>, view: &View<'s>, show: &Show<'s>) -> Self::Model<'s>;
}
impl<F: ShowFlow> Page for F {
    type Press = PressOf<F>;   // `FlowModel` is the step-flow template's, drawn by `Template::draw`
}
```

The fill, field by field. `refuses` below is `<F as Feature>::refuses(s, &msg, view)`, the one
gate (03 A10), so a control the runner would refuse (Back at or before `back_stop()`, Back or
Cancel while a step runs, 03 A29) is never drawn live:

| `FlowModel` field | Filled from |
|---|---|
| `heading` | `steps()`, only the steps `counted` (a nested question reads as the main step before it): "Step N of M" when the count is known, else "Step N" (the wording's templates), with the flow's page title before it where `ShowFlow::page_title` gives one |
| `title` | `title(at())` |
| `card` | `card()` |
| `choices` | a `ChoiceRow` for each step of `steps()` whose `row_of` is itself: its title, `answer(step)` worded by `choice` (with its mono or address mark) or "Not chosen yet", its `Offered` from `FlowMsg::Open(step)`, and the `SubRow`s of `addresses_under(step)` (with `address`) then `rows_under(step)`, each with the `Offered` of that `Open` and none while the step is the open one |
| `under` | `under()` |
| `foot` | `foot()`: pinned in the pane under a hairline outside the scroll, in the scroll after `under` where under three rows would fit above it, after the card's content where no pane stands; the reason of a refused press and the busy line stand in it while it is pinned |
| `sheet` | `Flow::choices_open()` and the presses `FlowMsg::ChoicesOpen` and `ChoicesClose`: the bar's Your choices button and its sheet on every one-column window and a full-width step |
| `back` | the `Offered` of `FlowMsg::Back` |
| `cancel` | `cancel()`: `NotOffered` gives `None`, no button; `Now` and `Ask` give the button, with the `Offered` of `FlowMsg::Cancel` |
| `asking` | `Flow::asking()`: the cancel sheet's model: the flow's own question (`ShowFlow::cancel_question`) as its title and one line with the loss worded; Keep going is outlined by the sheet organism; else `ShowFlow::question()`, a question the flow waits on, as a basic dialog: its head (filled with what it is about where it names it), its lines, its answers alike as text buttons, and its close beside it |
| `refused` | `Flow::refused()`: the refusal's line at the foot |
| `busy` | the `Running` of the flow's job kinds in `view.running` and `running()` (03 §8.2) |
| `reach` | `StepFlow::reach` (`StepFlow::REACH` unless the flow says otherwise for itself) with the open step's width (`Reach::Wide(f)` gives `f(at())`), the kernel's `Reach` and `Width` mapped to the template's |
| `step` | `at()` and its place in `steps()`: the anchor of the fade through (§8) |
| `words` | the wording's "Your choices", Back and Cancel |
| `pick`, `take` | F351: a pick and a take-away stand inside Your choices, under the rows, and do not replace them (built); where no pane stands the pick is the card's first block and the take-away follows the card. `pick(at())` and `View::session`: the fill asks the declaration about each key, wallet and held file the session holds and builds the groups in the pane's order (§12.6.10); each row's icon, head and line from the item, its `Offered` from `FlowMsg::Own` of the take's press (V11), or `No` for a take refused; the ways in from the ways-in part's model. Set through `with_pick` while the open step declares one, and `with_take` for the take-away |
| `forward` | the step's Continue, drawn by the container (F338): `StepFlow::onward` says `Hidden` (a step of one choice moves on by itself, F103), `Ready` or `Refused` (a step of several values, or a press that is itself the act), worded by `ShowFlow::onward_label` (Continue unless the step has its own word) or, where the words carry a value, `ShowFlow::onward_text`; its `Offered` is that of `FlowMsg::Forward`. A feature's card draws none and names no `FlowPress::Forward` (A42) |

The template's model, in `faraday-templates`' `flow` module:

```rust
pub struct FlowModel<'s, A> {
    pub heading: Shown<'s>,
    pub title: Shown<'s>,
    pub card: Content<'s, A>,
    pub choices: Vec<ChoiceRow<'s, A>>,
    pub under: Option<Content<'s, A>>,
    pub back: Offered<A>,
    pub cancel: Option<Offered<A>>,      // None: no Cancel button
    pub asking: Option<DialogModel<'s, A>>,
    pub refused: Option<Shown<'s>>,
    pub busy: Option<BusyModel<'s>>,
    pub reach: Reach,                    // Column | Wide(Width): the open step's width inside Wide
    pub step: Anchor,                    // the anchor of the fade through
    pub words: FlowWords<'s>,            // Your choices, Back, Cancel: the template names no strings crate
    pub lead: Option<ChoiceRow<'s, A>>,  // the wallet or key the flow is on: Your choices' first row
    pub chip: Option<Chip<'s, A>>,       // at the head of the card: where the flow goes next
    pub note: Option<Shown<'s>>,         // under the chip, a primary bar at its left
    pub forward: Option<ButtonsModel<'s, A>>, // at the card's end; on the small panel the pin bar's
    pub pick: Option<Pick<'s, A>>,       // the open step's pick: inside Your choices, under the rows (F351); in the card's first block on one column
    pub take: Option<(Shown<'s>, Content<'s, A>)>, // the take-away: inside Your choices, under the rows; after the card on one column
    pub foot: Option<Content<'s, A>>,    // pinned at the pane's foot
    pub sheet: Option<ChoicesSheet<A>>,  // Your choices as the bar's button and a sheet
}
pub struct ChoiceRow<'s, A> { pub title: Shown<'s>, pub answer: Shown<'s>, pub offered: Offered<A>,
                              pub current: bool, pub mono: bool, pub address: bool,
                              pub subs: Vec<SubRow<'s, A>> }
pub struct SubRow<'s, A> { pub fingerprint: Shown<'s>, pub name: Shown<'s>,
                           pub mark: Option<Shown<'s>>, pub address: Option<Shown<'s>>,
                           pub offered: Offered<A> }
pub struct FlowWords<'s> { pub your_choices: Shown<'s>, pub cancel: Shown<'s>, pub close: Shown<'s> }
pub enum Width { Column, Wide, Full }
/// A step's pick, filled by the fill alone: the question, the session pane organism's groups of
/// pick rows, and the ways in, drawn by the ways-in organism under "Other ways in" or "Ways in".
pub struct Pick<'s, A> {   // private fields
    question: Shown<'s>,
    groups: Vec<PickGroup<'s, A>>,                     // the session pane organism's
    ways: Option<(Shown<'s>, WaysInModel<'s, A>)>,     // the heading and the ways-in organism's model
}
impl<'s, A> Pick<'s, A> {
    pub fn new(question: Shown<'s>, groups: Vec<PickGroup<'s, A>>,
               ways: Option<(Shown<'s>, WaysInModel<'s, A>)>) -> Self;
    // in `disallowed-methods` outside the fill (V12, V32)
}
```

The `forward`, `refused` and `busy` rows are settled by §12.6.1 to §12.6.3: the way on from
`StepFlow::onward`, the refusal of the last press from `show.refused()` or `Flow::refused()`, the
busy line from the flow's own jobs.

**Built:** `FlowPress` into `FlowMsg`, `present`, `draw` and the fill of heading, title, card,
Your choices (a row the flow cannot open drawn refused), forward (Continue from the required `onward`, a refused one's reason at the foot), under, Back named after the step before (or the one `ShowFlow::before` names: Back up's items name the checklist) and Cancel (recorded for the top app bar, `Ui::flow_way`), the asking dialog
(its loss worded through the strings), the refusal, width, the step anchor and words; the fill of `chip`, `note`, `lead` and the steps before step 1 (`ShowFlow::chip`,
`note`, `lead`, `heads`, each defaulting to none), the flow's page title in the heading
(`ShowFlow::page_title`) and the pane's scroll, one for the forward steps of a flow and a fresh one
(at the top) after a Back that steps back, an ending or a fresh begin, and kept across a page left
and resumed (`FlowModel::with_pane`, the runner's count).
The fill of the answer's face (`ChoiceLine::mono`, `address`), of one row for several steps
(`ShowFlow::row_of`), of the rows under a step's own (`rows_under`), of `under` (Sign a
transaction's six facts; Back up's map under the checklist and its items) and of the pinned `foot`
(Sign a transaction's signatures box while no key here is to sign) is built, as is the bar's Your choices button
and its sheet on every one-column window and a full-width step (`FlowMsg::ChoicesOpen`, `ChoicesClose`; shut by a row, Back,
Escape, Cancel and the close).
The take-away is built as data the flow declares and the template places and draws: `ShowFlow::take` returns a `Take` (a head, a row for each file with its state, a row for each code, the one Write button in its states `Ready`, `Off`, `Writing` and `Written`, and the next steps, `TakeNext`: a label, an icon and a press each, drawn as a tonal button under Write), which the template draws in the pane in place of Your choices (F351 stands it under Your choices' rows; not built) and, where no pane stands (the small panel), under the card. Sign a message fills it: its signed file put beside the Outbox's files, its row, its code through the public code sheet (`CodeOf::Message`) and Write, routed by the device composite to the visit's `TakeWrite`. Sign a transaction's Finish declares one through `faraday-present`'s `take_away::files`, which builds the take from a flow's files and where each one's write stands (`FileWrite`: waiting, writing, written): the medium's noun, the stick check, each row's tag and the Write's label in its four states; the spend's results, the finished transaction first, Write writing the next waiting one per press, Writing while it is written and Written rows once they left the Outbox. The Krux code tool and Silent payments fill it through the same `take_away::files`, from the names the Outbox gave their files (`take_away::placed`: the picture and the `.kef` file; the record's file), with the address's code row for Silent, and each declares its one next step, **Make another code** and **Make another record**; a file the Outbox no longer holds, or holds as a secret, has no row, and Write goes through the keys or wallets area and the device composite to the visit's `TakeWrite`, which ticks the files it is offered. Sign a message declares no next step.
The pick is built as §12.6.10 sets it: `ShowFlow::pick` gives a `PickDecl` (`keys`, `wallets`, `files`, `ways`, a `PickTake` per item with `refused`, `line`, `head`, `several` and `opens`), and the fill (`faraday-present`'s `pick`) builds the template's `Pick` from it and `View::session` in the pane's order, each row's head and line the pane's (the key line is the session pane's own, `pick::key_line`), a take refused `Offered::No` and any other the gate's `Offered`; the template draws it with `session_pane::draw_pick` and the ways-in organism inside Your choices, under the choices made, where the pair stands (F351, built), and in the step's card, before its blocks, on a one-column window and the small panel. Lightning's source step declares it (two rows for each loaded key, both refused for a key with no BIP-39 words and Core Lightning's for words not in English) and so does its Core Lightning words step (each file of the Inbox an `hsm_secret` may be, as Use and its name, "No hsm_secret in Files" with none), and so does Check a signed message's Pick step (each signed message's file of the Inbox, a press reading it), and so do Child keys', Convert's, Vanity's, Silent payments' and Make a new wallet's key steps (Make a new wallet's refuses a key standing in another slot, naming it), Silent payments' Check step (the held transactions), Krux codes' Read step (the files that may be a code, each press naming its file by id, refused with the stick's reason while a stick is in, "No file in Files" with none) and Contents step (the keys, refused with "Not 12 or 24 English words"), Sign a message's wallets (refused with the sign refusal's words), Decode's transaction step (the held transactions, "No transaction waits in Files" with none) and Check a multisig setup's Setup step (the wallets of several keys loaded here and the files read as a wallet, a file of one key refused with its line, "No multisig setup to check" with neither); Convert hands the aezeed and the set it reads through `PickDecl::apart`, which stand at the end of Keys, and `pick_of` (`faraday-present`, test support) gives a feature's crate tests the step's pick as the fill builds it.
**Open:** the one Your choices of F351 beyond what the template and the fill hold (the pick and the take-away stand inside Your choices; a key's row under its slot with its own press, `KeyLine::press`; the asking before a Back or a row that clears work, `StepFlow::loses`, built for Make a new wallet's Keys step): the scan standing inside it; one question a step (a step's card still holds several questions); a nested flow's rows under their slot; defaults as rows; the take's refusals: a refused write's reason is in the visit's receipt, which the take reads only as the file leaving the Outbox (a Write whose lock sheet is put away stands at Writing, with no second press); the backup's take-away is not declared, and Sign a message's take-away still builds its own fill rather than `take_away::files`; Seed sweep, GPG and Secure Boot declare none (they are sheets and pages on next, not step flows, and no page-level take-away template exists); the take's rows are not ticks the person can take off (Write sends every file of its rows that waits); the pick's
order of a flow begun from Check (the fill learns nothing of where a flow was begun, Questions),
the flows that still list the session's items as their own card's rows (Spend from a backup's
files, codex-shares, Explore and the tools `lint-layers` K8 rule d still counts, §12.6.10), the
ways in a flow keeps as card buttons rather than in `PickDecl::ways` (the wallets and files
openers), and the open vaults' keys Convert lists beside the pick, which are the flow's own and
not the session's; a test
that draws a flow (the model's fields are private, so a test reads the busy line through
`busy_line`, its rows through `choice_rows` and its foot and sheet through `has_foot` and `sheet`;
the atoms' frame helper takes the test press only). The fill of `busy` is built
(from `StepFlow::JOBS`, V27), and so is the product frame's line (§12.6.3).

**Decision: the template has its own `Width`, the same three classes as the kernel's (03 §9.1),
and the presentation kernel maps one to the other.** Reason: the kit may not name the kernel and
the kernel may not name the kit (01 §1), as with `Drawn`. Turned down: one `Width` in the tokens crate, which
would make the kernel depend on the kit.

**Decision: `FlowModel` has private fields and is built by `FlowModel::new` and the `with_*`
methods, which `disallowed-methods` refuses outside the presentation kernel's fill.** Reason: a
struct that takes every field is no better than public fields, so `new` takes the fields every flow
has and the optional parts (choices, under, cancel, asking, refused, busy) are named by consuming
`with_*` methods; with that, V12 is held by the code and a feature cannot fill a flow's model by
hand. Turned down: public fields (nothing stops a feature building the model); a `new` taking all
twelve fields (the same as public ones).

**Decision: the words the template draws are a `FlowWords` that `FlowModel::new` takes, and the
forward action is a field (`with_forward`), not the card's last block.** Reason: the kit names no
strings crate, so the fill gives the words; the pin bar must know which buttons to hold at the
small panel's foot without reading the card's blocks, and a flow whose forward action stands in
its card would be pinned by accident. Turned down: the template reading the words from the
strings crate; pinning a card's last `Block::Buttons`.

- **Rule V12.** Every step flow's model is filled by the one blanket impl; a flow writes only
  `ShowFlow`. Held by `lint-layers`, which refuses an `impl Present for` a type that implements
  `StepFlow` (so no `Page` either, `Present` being its supertrait), by `FlowModel`'s
  private fields (built only by `FlowModel::new`, which takes the fields every flow has: heading,
  title, card, back, width, the step anchor and the words, and the consuming `with_choices`,
  `with_under`, `with_cancel`, `with_asking`, `with_refused`, `with_busy`, `with_forward`,
  `with_lead`, `with_chip`, `with_note`, `with_pick`, `with_take`, `with_foot` and `with_choices_sheet` for the optional parts, and
  `Pick::new`, from the flow's `pick` declaration alone), by those
  methods in `disallowed-methods` (in `kit/clippy.toml` and `app/clippy.toml`, the two files whose
  crates can name the template) with the fill carrying one `#[allow(clippy::disallowed_methods)]`,
  and by K8 (the step-flow template takes only `FlowModel`).
- `Flow<F>`'s fields are private to the kernel. The fill reads them through `Flow::inner()`,
  `asking()`, `refused()` and `again()`, read accessors the kernel gives (03 §9.1).

## 6. The memo of a `present`

Section 03 A18 keeps a costly derivation in state or a job. The memo is for a derivation that is
cheap but repeated each frame (rows put together and ranked, a wallet's quorum counts, the Home
jobs' order). Its type is in the kernel's `cx`, reached through `Show`; the runtime owns its one
instance (01 R1).

```rust
/// In the kernel (`cx`). Entries keyed by (slot, the value's type, key); interior mutability,
/// the runtime its only owner.
pub struct Memo { /* entries, each marked when a frame uses it */ }

#[derive(Public, Copy, PartialEq, Eq, Hash)]
pub struct Slot(pub &'static str);          // "<feature>.<what>", a constant of the feature's crate

impl Memo {
    /// The value kept for (`slot`, `V`, `key`), or `fill(input)` kept and returned.
    /// `fill` is a function, not a closure: it sees only what `input` gives it.
    #[cfg(not(debug_assertions))]
    pub fn get<K, I, V>(&self, slot: Slot, key: K, input: I, fill: fn(I) -> V) -> Rc<V>
    where K: Public + Eq + Hash, I: Public, V: Public + 'static;
    /// In debug builds `get` fills again on every call and asserts the value equals the kept one.
    #[cfg(debug_assertions)]
    pub fn get<K, I, V>(&self, slot: Slot, key: K, input: I, fill: fn(I) -> V) -> Rc<V>
    where K: Public + Eq + Hash, I: Public, V: Public + PartialEq + 'static;
}

/// In the kernel (`cx`): how many times an owner or a feature has changed what it holds.
#[derive(Public, Copy, PartialEq, Eq, Hash)]
pub struct Edits(u64);
```

- **Rule V13.** A memo's key holds every input its value is worked out from, as values or as
  `Edits` counts: the session's and the vaults' (`session::Read::edits()` and the other, 03
  §7.2) and the feature's own (a `#[lock(public)] Edits` field its `update` bumps). The settings
  keep no count, so a setting the value reads is in the key as its value. In
  debug builds `Memo::get` fills the entry again on every call and asserts the new value equals
  the kept one, so an input left out of a key fails every test that presents: the update tests
  that call `present` and the tours. Held by that check inside `get` and its `V: PartialEq`
  bound in debug builds.
- **Rule V14.** A memo entry is `Public` and owned (01 R5): no borrow, no secret, no reveal, and
  so is what `fill` is given (`I: Public`, which rules out a borrow, a reveal guard and a wiping
  type). A `fill` takes no `Compute`, so the memo holds nothing costly. Held by the bounds, V2,
  and `lint-leak-reveals`, which refuses a reveal's or a `SecretText`'s text, or a name made from
  it in the same function, reaching `Memo::get` (a check listed in 08 §8.1).
- An entry is kept while the last frame used it: at each frame's end the runtime drops every entry
  that frame did not use, so the memo is as large as what one frame shows. The value's type is
  part of the key, so two uses of one slot with different values never meet. The store is emptied
  at every lock and every end.

**Decision: the memo is keyed by inputs and kept across frames, not emptied after each frame
as `main`'s drawing memo was** (`docs/SPEED.md` §3.3 on `main`). Reason: a key of inputs is never
stale, and a frame drawn again works out nothing, which is what `main`'s kept values gave.
Turned down: a memo emptied each frame, which repeats the work at every frame of a scroll.

## 7. What a frame gives back

### 7.1 The `Ui` and its frame

```rust
/// In the kit's atoms. One frame's drawing context, generic over the press type.
pub struct Ui<'f, A: Pressed> { /* canvas, scale, theme, pointer state, motion store, lift */ }

impl<'f, A: Pressed> Ui<'f, A> {
    /// The runtime's only.
    pub fn new(canvas: &'f mut Canvas, theme: Theme, scale: f32, motion: &'f mut MotionStore,
               pointer: &'f Pointer<A>, ink: bool) -> Self;
    pub fn finish(self) -> FrameOut<A>;       // the runtime's only
    /// A child page draws here; its presses are lifted to this one's.
    pub fn within<B: Pressed, R>(&mut self, lift: fn(B) -> A, f: impl FnOnce(&mut Ui<'_, B>) -> R) -> R;
    /// A place a later Reveal or glide names (§8). Stable across frames.
    pub fn anchor(&mut self, id: Anchor);
    /// A layout fact an update reads (§7.3).
    pub fn laid(&mut self, id: Anchor, fact: Laid, to: fn(Laid) -> A);
    // controls, regions and presses are recorded through the kit's components, not by pages
}

/// What the runtime keeps of the last frame. Generic over the root's press type.
pub struct FrameOut<R: Pressed> {
    pub hits: Vec<Hit<R>>,            // rect, touch target, press, sheet layer; last drawn wins
    pub reach: Vec<usize>,            // the Tab order: indices into hits, in drawing order
    pub page: Anchor,                 // the page drawn, set by the screen template (§4)
    pub sheets: Vec<Anchor>,          // the sheets drawn over it, lowest first, set by the same
    pub step: Option<Anchor>,         // the step drawn, set by the step-flow template (§8.3, V19)
    pub back: Option<(R, usize)>,     // the screen's back link and its index in `hits`
    pub anchors: Vec<(Anchor, Rect)>,
    pub regions: Vec<Scrolled>,       // id, view, extent: what a wheel or a finger moves
    pub laid: Vec<(Anchor, Laid, R)>,
    pub typed: Vec<R>,                // the typed lines drawn (§12.6.7)
    pub keyed: Vec<Keyed<R>>,         // of those, the top layer's with a route of their own
    pub drawn_focus: Option<R>,       // the routed field of the top layer drawn focused
    pub keyboard: Option<(R, Range<usize>)>, // the field the on-screen keyboard types into, its keys
    pub tips: Vec<TipAnchor<R>>,      // the tooltips the screen template did not take
    pub holds: Vec<R>,                // the holds drawn (§12.6.8)
    pub held: Vec<R>,                 // the holds full this frame
    pub frosts: Vec<MadeFrost>,       // the frost under each sheet, for the runtime to keep (K16)
    pub rows: Vec<MadeRows>,          // the rows of each region that moves (K16)
    pub moved: usize,                 // how many regions were drawn as moved frames
    pub slid: Vec<(Rect, i32)>,       // where each of them moved (05 §9)
    pub caret: bool,                  // a caret was drawn
    pub secret: bool,                 // §11
    pub pace: Pace,                   // the port's value (02 §1): Rest | Moving, motion wants another frame
    pub ink: Option<Ink>,             // only when the record is on (§9, V21)
}

/// A press recorded where it was drawn.
pub struct Hit<R> {
    pub rect: Rect,       // the control as drawn
    pub target: Rect,     // where a press is taken: the control grown to the touch floor
    pub press: R,         // lifted to the root's press
    pub layer: u8,        // 0 the page, 1 the lowest sheet over it, and up
}

/// A region a wheel or a finger moves.
pub struct Scrolled { pub id: Anchor, pub view: Rect, pub extent: Size }

/// The pointer and the focus as the last frame left them, kept by the runtime.
pub struct Pointer<R> {
    pub at: Option<Point>,       // while the pointer is over the window
    pub down: bool,
    pub focused: Option<R>,      // the press the keyboard is on: ringed; Enter or Space presses it
}

/// In the atoms' `focus` module: where Tab (`back` false) or Shift+Tab moves the focus among
/// the presses of `reach` in drawing order; the next or the one before, round at the ends, the
/// first or the last from none.
pub fn step<R: Clone + PartialEq>(order: &[R], at: Option<&R>, back: bool) -> Option<R>;
```

A press is taken by the top layer drawn alone, the last drawn hit first, at its `target`. The top layer is the highest layer of any control or scroll region the frame drew (`FrameOut::top_layer`), so a sheet none of whose controls is on screen is still the top layer, and the page under it takes no press, wheel or finger. Every
control that records a hit draws the focus ring round itself when its press is
`Pointer::focused`, so the focus is a press, as on `main` (`Ui::focused`), and stays on its
control when rows are added above it. The pointer and focus state is the runtime's, dropped at a
lock (§1).

`Ui` lifts each press to the root's type as it is recorded, so the frame's hit list is one type.
How the lift is stored is the kit's. A press is matched against the last frame drawn; the runtime
draws a frame after a press is handled before it matches the next press, so a press always meets
what the person saw (section 05 gives the loop).

A key goes to `reach` first: a key that presses the focused target, if the last frame still
offers it, is taken there (a covered control's focus is dropped and the key goes on). §12.6.7
gives the whole order: the top layer's close, the focused control, the focused field's `keys`,
the Tab order, then `Root::input` (section 05) for every key none of these takes. Scrolling is the runtime's motion and sends no message
(§8.1).

### 7.2 Two kinds of layout fact

The inventory classes every write `main`'s drawing makes as a memo of the last frame's layout,
the guide's section jump and the word list's follow flag as real state, and some frames' work
(inventory `features/drawing-compute.md`, "What drawing writes, classed"). `next` sorts them by
who reads them.

- **Rule V15.** A layout fact read only by the next frame's drawing is kept in the motion store
  (§8), keyed by its component's `Anchor`, written and read only by kit components; no feature
  sees it. A layout fact an update decides on comes back as a message (§7.3). Neither is ever
  written into a feature's state by drawing. Held by the signatures (`draw` has no state; `Ui`
  gives a page no write but `laid`) and `lint-layers`' module rule.

**Decision: a measure read only by the next frame's drawing is the motion store's, and a measure
an update decides on comes back as a message.** Reason: a scroll extent or a keyboard lift
changes at every frame of a pan or a resize and is no fact of any feature, so a message for it
would route a dispatch per frame and put geometry in state (03 §9.2 keeps it out). Turned down:
every measure drawing finds comes back as a message, which 01 V2 first said.

| Fact on `main` | Inventory | In `next` |
|---|---|---|
| Scroll extents and clamped offsets of step columns, the guide, the word list | `drawing-compute.md`, `motion.md`, `guide.md`, `add-key.md` | motion store: the region's extent and offset |
| Keyboard lift, the Enter line, the caret's foot | `drawing-compute.md`, `typing.md` | motion store, read by the screen template |
| `pin_h` (the pin bar's height), drawn again in the same frame | `screen-frame.md`, `small-panel.md` | the screen template measures the pin bar before the page in the same frame; no memo |
| codex32's `dice_body_h`, `pane_all`, `sheet_room`, `sheet_short` | `codex-shares.md` | motion store, the worksheet organism's |
| Menu card split (`card_split_keep`) | `menu-pages.md` | motion store, the menu-page template's |
| `BackupState.drawn_check` | `backup-flow.md`, `wallet-backup.md` | neither: `present` works out the check once and gives it to the card and to Your choices in one model |
| Another frame wanted | `drawing-compute.md` | `FrameOut::pace` |
| Whether the page stood apart (`stood_apart`, the trail's `drawn_apart`) | `pane-container.md` | `Laid::Placed`, a message to the frame's `Nav` (`Addr::App`) |
| `Camera.pane_seen` (whether the viewfinder has a place beside this page) | `session-pane.md`, `scanner-qr.md` | `Laid::Room`, a message to the scan feature |
| The guide's section jump | `guide.md` | an update's `Fx::View(Reveal(anchor))` (§8.2) |
| The word list's follow flag | `add-key.md` | an update's `Fx::View(Reveal(anchor))` when the sheet opens at a mark |

### 7.3 Laid facts as messages

```rust
/// In the kit's atoms. A layout answer, never a coordinate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Laid { Placed(Placement), Room(bool), Fits(bool), Rows(u16) }
pub enum Placement { Stacked, Beside, OneColumn }
```

- **Rule V16.** A laid fact carries no coordinate: a placement, a yes or no, or a count. Held by
  the type (a new kind is a kit change, reviewed with this section).
- **Rule V17.** The runtime keeps the last fact sent for each `Anchor` the last frame drew; a fact
  that differs (or is the first, or is of an anchor drawn again after a frame that did not draw
  it) is routed as its message before the next event, and the frame is drawn once more.
  Facts that change again in that second frame are sent only after the next event; in debug builds
  that is an assertion ("layout settles in one frame"). The frame a completed hold's press leads
  to is a first frame (05 §2.5). Held by the runtime and a runtime test.
- An `Anchor` is declared once and belongs to one crate: each feature, composite and product lists in
  its `ANCHORS` every anchor it draws (its pages, sheets, scrolls and holds); a number worked out (a
  scroll per round, a key per device) is declared by one entry of its scope; no anchor is listed twice
  and no scope is used by two crates, so one crate's kept scroll, fade or laid fact is never another's.
  Held by `lint-layers` (rule ANCH), which reads the source: an anchor drawn and not listed, listed
  twice or sharing a scope is refused.
- A laid fact is routed as a laid fact: `refuses` never sees it, so a waiting feature still gets
  it (03 §2.2: an answer or a laid fact is never refused).
- A template reports its own facts from what its model asks: the pane container's model has
  `on_placed: Option<fn(Laid) -> A>`; a page that needs no answer leaves it `None`.

## 8. Motion between frames

### 8.1 The motion store

Section 01 K5 lets the kit keep across frames only what a component's motion needs, held by the
runtime. This is where and how.

```rust
/// In the port's values module (02 §1): a name the app gives a place it draws.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Anchor { pub scope: &'static str, pub n: u32 }

/// In the kit's atoms; owned by the runtime, lent to each frame's Ui.
pub struct MotionStore { /* entries keyed by (page Anchor, component Anchor) */ }
pub enum Motion {
    Region { offset: f32, velocity: f32, stretch: f32, extent: f32, bar_shown_ms: u64 },
    Glide { from: Rect, to: Rect, began_ms: u64 },   // the session pane, the guide's pane
    Shown { at: f32, began_ms: u64 },                 // a sheet, a menu, the dice sheet, the snackbar
    Hold { began_ms: u64 },                           // hold-to-confirm's fill
    Slide { from: u16, to: u16, began_ms: u64 },      // a segmented control's fill
    Fade { kind: Turn, began_ms: u64 },               // a page turn, a step's fade through
    Laid { measure: f32 },                            // a last-frame measure of §7.2's table
}
pub enum Turn { Page, Step }
```

Built: the session pane's place is not kept under a page's anchor: the pane container and the step-flow template report it each frame under `motion::PANE_MENU` or `PANE_FLOW` (`Ui::session_pane_at`, an entry of `FrameOut::anchors`), the same on every page (F350: the pane never moves between pages, so no glide reads it; `motion::pane_glide` is built and goes); a pane's glide within a page stays a `Motion::Glide` under the page. The store also keeps, per component anchor, a list of part heights under a key of the width,
the text size, the scale and the parts (`Ui::keep_heights`, `Ui::kept_heights`); the How blocks
write each part's measured height there while drawing and the next frame under the same key
passes over a part out of view without measuring it (V15's channel, not feature state). A wheel or a finger over a region writes its offset and `bar_shown_ms` from the frame's
clock (`MotionStore::scroll_region`), and a hold held to its end sends its press once.

- **Rule K9.** The motion store holds numbers, rectangles and times only: no text, no press, no
  model value. Held by the `Motion` enum (its fields are the kit's geometry and `u64` times). So
  it holds no secret and needs no wipe; a lock drops it with the model.
- **Rule K10.** A component's entry is keyed by an `Anchor` the page or template gives it, never
  by call order, so an entry survives a row added above it. Held by the kit's component
  signatures (a scrolled region, a sheet and a hold button take an `Anchor`). A hold's fill is kept
  under its anchor with a bit set (`hold_key`), so a hold and a region on one anchor, a sheet's scroll
  and the hold it holds, do not take each other's entry.
- **Rule K11.** An entry no frame drew is dropped at that frame's end, except a page's own region
  offset, kept per page anchor for the last 32 pages (`main`'s trail holds 32 spots, inventory
  `features/flow-container.md`), so Back lands where the person was. A sheet therefore opens at
  its top each time. Held by the runtime's store and a runtime test that Back lands where the
  person was.
- **Built.** `Ui` holds the frame's time (`set_now_ms`, set by the runtime where it builds the
  `Ui`); `Ui::hold_fraction`, `Ui::shown_fraction` and the overlay scrollbar's fade read the
  store with it, and `Pointer` carries the press under the pointer and the press pressed
  (`Ui::is_hovered`, `Ui::is_pressed`). `Ui::slid_in` gives how far the guide's pane or a bottom
  sheet has slid in (§8.3); `FrameOut::slides` names what slid in, and the runtime drops the entry
  of each slide not named (`MotionStore::keep_slides`, K11). `FrameOut` carries the tooltip anchors the template left.
  `Ui::fade_later` notes the box of a refused row, link, chip or card and `Ui::fade_disabled` draws
  those boxes at the disabled content opacity once the page or sheet is drawn (`main`'s `keep_live`
  dimming, now decided by `Offered`).
  A moved frame is handed to `Ui` as the frame's time is: `Ui::set_rows`, called by the runtime
  where it builds the `Ui`, lends the rows (`KeptRows`) the runtime kept of the regions the frame
  before drew, and only when nothing but a region's motion asked for this frame; a region that
  opts in (`Region::moves`) and was drawn in the same view puts them back moved, paints the strip
  the move uncovered, sees its whole view for hits, and gives the rows it took (`MadeRows`, in
  `FrameOut::rows`) to be kept again (K16); a region whose content fits its view takes none, since
  no step can move them (`docs/DRAW-COST.md` §3).
  The frame says what it moved to the shell: `FrameOut::slid` gives each moved region's view and
  rows, the runtime hands the biggest as `port::Frame::moved` (composed over frames the shell did
  not take, none after a whole one), and a frame only motion asked for draws nothing hovered, so a
  pointer at rest over a control, or a coast after a touch, still moves; the menu page opts in.
- Scrolling is motion, not state: a wheel notch, a pan, a flick and the stretch are handled by the
  runtime against the last frame's `regions`, change the store and send no message (inventory
  `features/motion.md`: slop, coast, notch, Reduce motion). Reason: a pan is up to 60 events a
  second of the person's view, not a fact of any feature, and 03 §9.2 keeps geometry out of
  state. Turned down: an offset in each feature's state, set by a message per pan event.
- Built: a pan (a trackpad or a finger past the slop) follows the fingers and stretches like rubber past an end; a lift coasts on at the speed the last moves saw, or springs a stretch back, advanced from the frame clock (`MotionStore::{pan_region, release_region, advance}`); no key sets off a hold (V31): Tab passes over one, and Enter or Space on one sends nothing.
- Built: a region whose content is wider than its view (`Extent::across`, the codex32 worksheet) also pans across: `Input::Scroll` and `Wheel` carry `dx` beside `dy` (a trackpad's sideways part, Shift with the wheel, a finger's drag, and Left and Right where no typed line takes them), the runtime moves the region's across entry at once and within its content (`MotionStore::pan_across`), and the region draws a bar along its foot, which fades as the vertical one does. A region that fits across ignores `dx`. A view that keeps one thing in sight brings it in only when it changes (`Ui::follow_across`), so a person can pan away from it.
- Built: a region whose content becomes shorter than it is scrolled comes back to its end in the same frame, on a page and on a sheet (`Runtime::back_to_their_ends`).
- Built: a wheel, a finger or a key goes to the region of the top layer under it that can still move that way, the innermost first (`MotionStore::can_move`, a glide under way counted): a region at its end passes the move to the region outside it, so a sheet with a scroll area of its own does not hold the page, and only where none can does the innermost with room keep it (it stretches under a finger).
- Built: Reduce motion (`Settings::appearance.motion` Off) makes a sheet or menu fully in on its first frame, the overlay bar go without fading, and a pan stop at an end with no coast or stretch; a wheel notch and the arrow keys, Page Up/Down, Home and End glide a region to the offset a jump would reach (`MotionStore::glide_region`), or jump under Reduce motion.

### 8.2 What an update may ask of the view

Some updates decide where the view goes: the guide jumps to a section, the word list opens at a
mark, a step opened starts at its top, the codex32 worksheet keeps the work in view after entry
(inventory `features/guide.md`, `add-key.md`, `flow-container.md`, `codex-shares.md`).

```rust
/// In the kernel's effects (03 §4.1): to the runtime's motion store. Not answered.
pub enum ViewOrder {
    Reveal(Anchor),   // bring the anchor's place into view, gliding unless Reduce motion
    Top(Anchor),      // the region named starts at its top
    Down(Anchor),     // the region named scrolls one view down, gliding unless Reduce motion
    Focus(Anchor),    // the focus ring moves to the anchor's field or control (§12.6.7)
}
```

`Reveal`, `Top` and `Down` are carried out by the runtime after the frame that draws their anchor (05 §2.5, step 5): `Top` puts the region named at its top at once; `Reveal` glides the region the anchor's place is in until the place is at the view's top (at once under Reduce motion); `Down` glides the region a view on, less a strip that stays in view. The guide's sheet sends both on opening, so it opens at its section whatever part of it the last opening was read to.

`Focus` is carried out as the other orders are: kept until a frame draws its anchor (V18), then
the runtime moves the focus there: to the first Tab-reachable control drawn inside the anchor's
place (the field itself where the anchor is a field's), the ring set and a frame asked for; an
order whose anchor the frame did not draw waits.

- **Rule V18.** A one-shot or a timed change is decided in `update` or by the runtime's clock,
  never consumed by drawing: a jump or follow is an `Fx::View`, carried out by the runtime at the
  next frame that draws the anchor; a hold that completes is a message the runtime sends, with the frame after the one that drew
  it full, when the pointer has been down for the hold's time; a note's end and a fade's end are the runtime's
  clock. Held by the signatures (drawing holds no state to consume) and V15.

### 8.3 Fades and kept frames

A change of page and a change of the sheets over a page blend a kept copy of the whole frame
before; a step's fade through blends a kept copy of the card's place (`main`'s `Fade`, inventory
`features/motion.md`). The runtime keeps them, beside the last frame, in wiping buffers (02
P13).

- **Rule V19.** The runtime keeps one copy of a frame whose `FrameOut::secret` is set, and only
  one: the source of a fade through, a step's (`Turn::Step`) or a change of page's, away from a card or page that shows a secret
  (F337, replaced by F350 point 13: a frame kept to fade over a secret is no concern, a secret being
  wiped at the lock). That copy is read while the fade runs (the whole of its time: `STEP_MS`,
  300 ms for a step, 600 ms for a page), and is emptied when the fade ends, when it is cut
  short (another change, a lock, a hide, the page left), whichever comes first. A fade
  towards a card that shows a secret runs too: its incoming card is drawn
  live, and no copy of it is kept. Every other kept copy of such a frame is refused: no frost under a sheet,
  no moved-frame reuse. Held by the
  runtime, which reads the flag before keeping a copy, by §11, which sets it, and by the runtime
  test of 07 §8 (V19). On `main` the fade from such a card was drawn live from state (F318 point 7
  and F296 point 2); on `next` the step's state is dropped at the press (03 A29's `hide`), so the
  fade reads the kept copy instead and the card's secret leaves state at once.
- So the incoming card of the fade is drawn live each frame, and a card that shows a secret is
  never drawn live from state after the step has changed.
- Built: a step change (`FrameOut::step`, set by the step-flow template through `Ui::set_step`, differing
  between two frames of one page) fades through in `STEP_FADE_MS` (300 ms) on Material's emphasized
  curve, at the card's place in both frames (the step's anchor, which the template records at the
  card; the page's area on the small panel): for `STEP_FADE_OUT_MS` (48 ms, `STEP_FADE_OUT_MS` of
  the tokens' timings, about 35% of the eased progress) the card shown is the one kept picture of
  that place in the frame before, faded to the card's surface, and then the live card fades in; a
  second change within the fade out from a secret card keeps no new copy; the picture is emptied
  when the fade out ends, at another change, a lock, an end, a `Top::Hide` on its own (which ends
  the fade at once), the page left, and Reduce motion shows the change at once. While the picture
  is read the frame counts as one that shows a secret where its source did, so no frost or moved
  rows are kept of it.
  A change of page (`FrameOut::page`) turns from a copy of the frame before, as the Motion
  setting says (`faraday_atoms::motion::page_turn`, F352): On goes through the surface (the
  old page out over the first 35% of the eased progress, the new one in over the rest) on
  Material's emphasized curve over 600 ms (`PAGE_TURN_MS`), and Off shows it at once. The turn covers the page's area where both
  frames have the same one and no sheet, else the whole frame, and leaves every pixel the two
  frames share as it is, so what both pages draw (the side, the bars) never goes through the
  surface. A change of the sheets over one page blends over `SHEET_FADE_MS` (200 ms), linear.
  A change of page from a frame that showed a secret turns from its copy like any other (F350
  point 13), the frames of the turn counting as showing a secret (`Turning::secret`), so nothing
  else keeps them; a sheet's blend is never copied from such a frame and is shown at once. The
  copy is wiped at the turn's end, at another change, a lock, a hide, and under Off. The tour
  root runs a fade or a turn to its end before it takes a picture.
  The guide's pane beside the panes and a bottom sheet slide in over `SLIDE_MS` (600 ms) on the
  same emphasized curve under On (F352 point 3): `Ui::slid_in` gives the eased share of the
  slide from the frame's time and the motion store's `Motion::Shown`, kept under a key no change
  of page begins again, and the runtime drops the entry of a slide the frame did not draw (K11,
  `MotionStore::keep_slides`), so it begins again when it next opens; Off, and a `Ui` the runtime
  gave no time, draw them where they end. The pane comes from the page area's right edge while
  the menu pane's edge glides left over the same time; a sheet on the small panel comes up from
  the foot of its frame. Both go as they did when they close: the pane at once with the menu
  pane's edge gliding back, the sheet in its 200 ms blend.
  A change of theme, mode or contrast (`Painted::theme_fade`) cross-fades the whole frame from a
  copy of the one before over `MOTION_MEDIUM3` (350 ms) on the standard curve, and a second change
  mid-fade starts from the frame on screen; it is shown at once under Off, from a frame that showed
  a secret, and where a change of page begins in the same frame (the turn's kept frame carries it).
  The copy is wiped at the fade's end, at a lock and a hide.
  **Open:** the frame outside the card during a step's fade is drawn live, not cross-faded with
  the card's.

## 9. Drawn text after the frame is painted

- **Rule V20.** Every buffer that holds a frame's drawn text is a wiping type and is emptied once
  the frame is painted: the call list's text room is wiped at the end of each replay, as on `main`
  (`core/faraday-draw/src/canvas/list.rs`, `List::clear`); any per-band room that copies a
  call's text is wiped with it; the strings-cut-off list and the ink list are kept only when the
  frame is asked to record them. Held by the canvas's types (`Text` and the wiping buffers).
- **Rule V21.** In a shipped root no frame keeps its drawn text after it is painted. The tour
  root asks the runtime for `FrameOut::ink` (each string with its box, what `main`'s
  `drawn_texts` read, a secret's text among them marked secret), a wiping list replaced at the
  next frame and dropped at a lock. The tour runner's leak check reads it (01 R4, 07 TS15), and
  the runtime's `Seen` text reads it too, empty unless the root turns the record on (section 05).
  Held by the runtime (the record is off unless the root turns it on) and by `Runtime::record_ink`
  being in `disallowed-methods` outside the tour root, the leak crate and test support.
```rust
/// In the drawing base (`canvas`): what one frame drew, in drawing order, kept only while the
/// record is on. Its texts are `Text`, wiped when the record is dropped or replaced.
pub struct Ink(pub Vec<Inked>);
pub struct Inked {
    pub kind: InkKind,    // main's: a line of text (its face, colour, cut past its clip), an icon,
                          // a progress indicator, a badge's dot, the wordmark
    pub rect: Rect,       // the box its visible ink covers inside its clip
    pub secret: bool,     // drawn from a `Shown::secret` (K12)
}
```

`Inked` is `main`'s `canvas::Ink` with the secret mark; the record as a whole takes the name
`Ink`, since `FrameOut::ink` and the runtime's `Seen` hold one record a frame.

- The glyph and shape caches hold rasterised outlines keyed by font, size and glyph id, not
  strings. A glyph cache holds no secret beyond which glyphs were drawn, which is a side channel
  out of scope.

## 10. A note's words reach the snackbar

A note is a typed `Worded + Public` value an update returns (03 §4.4). `lift` keeps it, so every
note reaches the runtime from the top state it came out of.

- The runtime takes each `Fx::Note` at the top, keeps them in arrival order, and puts one up at
  a time for the snackbar's time (`TOAST_SHOW_MS`), a later one waiting its turn. The one up is
  `Show::note()`: `NoteUp { note: &Note, id: u32, left_ms: u64 }`, `left_ms` the time it has left,
  which only the runtime fills. At the end of its time the note goes when none waits, and a frame
  is drawn at its end and at each Time event of its last `MOTION_SHORT4` ms, so the fade is drawn.
- The product crate's `frame` fills `ScreenModel::note` with `faraday_present::note_on(show)`,
  the one place a note is worded (`note.words(show)`), and `draw` (§4) hands it to the screen
  template, which draws the snackbar timed (`snackbar::draw_timed`) centred in the page area, in
  F163's shape: its text centred, Material's widths. No floating action button is drawn on next
  yet, so the note stands above the foot alone. Its rise and fade are the store's
  `Motion::Shown` under `id` and the fade over `left_ms`.
- A lock drops the queue with the model. A note holds no secret (`Public`).
- A note may name a key (`Worded::names_key`: a key added by Add key, Keep in the seed checks or Load as a key in Child keys, a key loaded from a vault). When a key
  is removed the feature sends `Fx::DropNotes(fingerprint)`: the notes that name it, the one up
  and those waiting, are withdrawn, and if the one up goes the next waiting comes up at once.
  Every other note keeps its turn: a key that is gone is no longer news. A refused press's
  reason is not a note and is never in this queue (§12.6.2). An owner's answer refusing work
  the gate let through is a note: the press was not refused, and what refuses it is known only
  once the owner does or checks the work (a vault with no room for a Save's record, memory
  short, the vault sealing in a race with a lock), or is a check the gate does not make (a
  silent payments record a loaded key contradicts, which costs key derivations).

**Decision: notes are words at the root, from a queue the runtime keeps.** Reason: a note's
timing is the runtime's clock (V18), and wording it in `present` keeps V8. Turned down: the
feature that made the note drawing its own snackbar, which would draw one per feature and lose a
note when the person moved away.

## 11. Secrets on the screen

A kit model's text says whether it is a secret, so that a frame that shows one is known and no
copy of it is kept but a fade's source (V19). 01 §6.5 names the type.

```rust
/// In the kit's atoms: every text a kit model holds. Its variants are private.
#[derive(Clone)]
pub struct Shown<'s>(Kind<'s>);
enum Kind<'s> { Plain(&'s str), Made(Text), Secret(&'s str) }

impl<'s> Shown<'s> {
    /// Text that is no secret: a `Text` the app holds, or a fixed string.
    pub fn plain(text: impl Into<PlainRef<'s>>) -> Self;   // `From` only for `&'s Text` and `&'static str`
    /// A secret on show: a `SecretText`, a reveal's text or the passphrase part's view.
    pub fn secret(text: &'s str) -> Self;
    /// Plain text `present` made (the step heading "Step N of M", a `ShowFlow::choice` line, a
    /// filled refusal or label), held by the model for the frame. Never a secret.
    pub fn made(text: Text) -> Shown<'static>;
}
```

A kit model holds borrowed text or plain text it made, for one frame; a secret is only ever
borrowed (`Shown::secret` takes a `&'s str` and nothing owned). `Shown` is `Clone` and not `Copy`:
a model borrows it, or clones it where it must.

**Decision: `Shown` has one owned, plain-only form, `Shown::made`.** Reason: a text filled in
`present` is owned by nothing that lives for `'s`, so a model could not borrow it; the model
already lives for one frame, so the owned form keeps "for one frame", and no secret constructor
takes owned text, so a secret cannot be made plain or owned. Turned down: a frame's text room in
`Show` (`Show::keep(Text) -> &'s Text`), which needs new `unsafe` or an arena dependency.

- **Rule K12.** A kit model's text field is a `Shown`, and a secret on show (a reveal guard's
  words, typed seed words, a typed passphrase with its eye open, a vault record's password) is
  made by `Shown::secret`. Drawing one sets the frame's `secret` flag (V19); the ink record keeps
  its text marked secret, wiped like the rest, and the screens check reads both (§11.1). Held by
  the private variants (`plain` takes only a `Text` or a `&'static str`, so a borrowed secret
  cannot be made plain) and by `lint-leak-reveals`, which refuses a reveal's text, or a name made
  from it in the same function, turned into a `Text` (`Text::of`, `text!`, `format!`,
  `Shown::made`, `.to_string()`; a check listed in 08 §8.1). A secret that is no one text (the characters of the codex32
  share boxes and worksheet, the modules of a QR copied by hand) is drawn inside `Ui::marking`,
  which sets the same flag and marks the same ink; the organism holds it (a test of each), so a
  frame that shows it is never kept.
- `hide` stays immediate (03 A29): a step changed or left hides at once, and the next frame is
  drawn without the secret.

### 11.1 What the tour root's screens check reads

Section 07 §5.3 checks, at the frame after a lock, a hide, a page left and a sheet closed, that
no text of a planted secret is drawn and no kept image of a frame that showed one is still kept.

- **Rule V24.** A press that hides a secret (an eye closed, Show pressed again) is marked
  `#[hides]` on its variant of the page's press type. `#[derive(Pressed)]` gives
  `Pressed::hides(&self) -> bool` from the marks, and the runtime records `Mark::Hides` in
  `Seen::marks` (section 05) for the frame after a hiding press; 07 TS17 reads the mark from the
  press type. Held by the derive; a hiding press left unmarked is a gap the review of the
  feature's page checks.
- **Rule K16.** The kept images are the runtime's alone: the frosted copy under a sheet, a page
  turn's and a step fade's source frames, and a moved frame's reused rows. The motion store holds
  no pixels (K9). The runtime gives them read-only beside the last frame, each with the `secret`
  flag of the frame it was copied from, in wiping buffers (02 P13), so the check reads them with
  no hook in the kit (01 R4, 07 TS15). By V19 only a fade's source may have the flag set,
  and none is left at the frame after its fade, a lock, a hide or a page left; the check holds
  V19. Built: the frost under a sheet is made once when it opens, again after a frame that reports a changed layout fact, and kept in the runtime
  (`Seen::kept`); a moved region's rows are replaced at each frame, kept only for a region that
  scrolls on a page with no sheet and no secret, and none outlives a lock, a hide or the page.

## 12. The UI kit by atomic level

### 12.1 What each level holds and may name

| Level | Holds | May name | Never |
|---|---|---|---|
| tokens | named dimensions, type roles, opacities, elevation levels, durations, easing curves; the palette: `Role` (45 roles), the scheme table (10 themes, light and dark, three contrasts), the fixed colours, the stick tones; `Theme`, `TextSize` | nothing | code beyond constants and their helpers (K2) |
| atoms | the canvas and its call list, surfaces, blending, geometry, text and fonts, shapes, icons, easing; `Ui`, `FrameOut`, hits and the Tab order, state layers and the focus ring, scrolled regions, `MotionStore`, `Shown`, `Offered`, `Laid`; every control: buttons in each `Style`, the floating action button, chips, pills, tags, badges, checkboxes, switches, segmented buttons, icon buttons, the stepper, progress, the hold button, a field's box and label, a typed line with caret and selection, rules, the wordmark and the mark, shadows and the frost | tokens, the port's display values and `Anchor`, `faraday-text`, `faraday-codec` (a QR code's modules) | the wording, the guide |
| molecules | rows and list items, kind rows and option lists, multi-select lists, chip sets, button rows, a code box, an address's lines, the passphrase field's drawing (its dots, eye and chips), word cells and the word pill, the dice and card pads, time zone rows, the appearance rows, tabs, a navigation destination with its badge, the stick pill, a status chip, a flow paragraph (bold runs), a guide block, a caution line, a QR code with its caption | atoms, tokens, the wording (a fixed label: Cancel, Show) | the guide's pages |
| organisms | the content organism (§12.3); the session pane (its rows, the Waiting band, pick rows, vault marks, row details, the scan in the pane, its compact mode); sheets, dialogs and the side sheet; menus; the snackbar; tooltips; ways-in; the navigation rail, the navigation bar and the top app bar; the viewfinder; the on-screen keyboard's panel; the guide's pages; the codex32 worksheet; the structure chart; the backup board; the QR copy grid; Faraday Demo's host strip | molecules and below, the wording, the guide | another organism's internals (one organism may hold another only through its model) |
| templates | the screen template (§12.4), the pane container, the step-flow template, the menu-page template | organisms and below, the wording | a page's own drawing |

On `main`: the tokens are `core/faraday-draw/src/tokens.rs` and `faraday-ui`'s `pal` and `theme`;
the atoms are the rest of `core/faraday-draw` and `faraday-ui`'s `lib.rs`, `controls`, `press`,
`region`, `hold`, `mark`; the molecules are `faraday-ui`'s `lists`, `parts`, `roles`' list items,
`tabs`, `nav::chip`, `stick`, `appearance`, `flow`, and `faraday-core`'s `screens/parts.rs`; the
organisms are `faraday-ui`'s `sheet`, `menu`, `snackbar`, `tooltip`, `keyboard`, `nav`, `how`,
`demo`, and `faraday-core`'s `screens/session_pane/`, `ways_in`, `scan_frame.rs`, the worksheet,
chart and board drawing; the templates are `faraday-core`'s `screens/hub_layout/`, the flow
container (`flow.rs`, `flow/`) and `screens/menu_page.rs`, and the frame of `screens/mod.rs`
(inventory `features/ui-controls.md`, `ui-text.md`, `ui-sheets.md`, `ui-navigation.md`,
`ui-regions.md`, `ui-theme.md`, `ui-guide-text.md`, `keyboard.md`, `draw-base.md`, `tokens.md`,
`layout-rules.md`, `sheets-parts.md`). `docs/DESIGN.md` §4 lists the components under these
levels once it is carried (08 §4.4).

- Built: the address, caution, code box, destination, guide block, kind rows, multi-select, pad, QR and word molecules (`kit/faraday-molecules/src/`), each a model and a `draw` over its box.
- Built: the organisms `nav` (the navigation bar, the rail, the top app bar with its close button, Home's head with the mode pill, and the sidebar), `tooltip` (the drawing; its state, `Tips` and `TipModel`, is `faraday_atoms::tips`, which the runtime moves by the pointer, the keyboard and a finger and lends to the frame), and the content organism's address and caution blocks (`kit/faraday-organisms/src/`).

- **Rule K13.** A sheet of `main`'s `screens/sheets.rs` (Lock, Power, Idle, Devices, Scan, QR, New
  input, Guide, secret out, wallet confirm) is a page of the feature that owns it, drawn on the
  sheet organism. The kit holds the sheet, not what a sheet says. Held by K3.
- The palette and the type roles are tokens so that the adapters and `faraday-paper` (01 §6.3)
  can name them with the dimensions; the kit above tokens reads a colour only through
  `Paint::Role` or a named fixed colour.

### 12.2 Material 3 with Faraday's look

- **Rule K14.** Every component follows Material 3 (`main`'s F91, F92), drawn in Faraday's look:
  colours are palette roles, a dimension is a name in the tokens crate, elevation is Material's
  levels 1 to 5 with no shadow at High contrast. A difference from Material needs a decision, and a
  screen's review names the Material page it was checked against. Held by `lint-tokens` (a number
  used as a dimension or a colour outside the tokens crate; its counts only fall) and by review.
- Cobalt is the default theme; the floating action button takes Material 3's primary style; a
  control held down may read at 4:1 (6.5:1 at High) and a selected one about 3.8:1 in Dark
  Standard while pressed, full thresholds otherwise (the owner's calls on `main`).
- The theme is the person's (`view.settings`); the runtime maps it to the kit's `Theme` when it
  builds the `Ui`. No `present` and no page chooses a colour by theme.

### 12.3 The content organism: how a page draws controls

A page uses only templates and organisms (01 K6), and a step's card, a sheet's body and a
pane's rows are made of controls. The content organism draws them from data.

```rust
/// In the kit's organisms. A column of blocks, drawn in order in the width given.
pub struct Content<'s, A>(pub Vec<Block<'s, A>>);
pub enum Block<'s, A> {
    Heading(Shown<'s>),
    Para(FlowText<'s>),                 // bold and plain runs
    Fact { label: Shown<'s>, value: Shown<'s>, mono: bool },
    Rows(Vec<RowModel<'s, A>>),         // a fixed set of items: icon, headline, line, tags, chevron, press
    List { rows: Vec<RowModel<'s, A>>, empty: EmptyModel<'s, A> }, // a list that can be empty: drawn as `empty` while `rows` is; `empty` required (K21)
    Empty(EmptyModel<'s, A>),           // the empty state of a list that is not a column of rows (tiles, a table, files in a group)
    Choose(ChoiceModel<'s, A>),         // one or several of a list, an optional label; one of two to five that fit the width drawn as a segmented button, the rest as option rows (§12.6)
    Appearance(AppearanceModel<'s, A>), // Settings' Theme chips, Mode and Contrast rows
    Zone(TimeZoneModel<'s, A>),         // the time zone as a row that opens the list, or as steppers
    Field(FieldModel<'s, A>),           // label, the typed line, its caret, an action in the field
    Pass(PassModel<'s, A>),             // the passphrase field part's drawing, from its read view
    Words(WordGridModel<'s, A>),
    Pad(PadModel<A>),                   // dice, cards, coin
    Code(QrModel<'s>),
    Address(Shown<'s>),
    Buttons(Vec<ButtonModel<'s, A>>),
    ButtonsBy(ButtonsModel<'s, A>), // a row laid by its rule words, so a button whose words change keeps its box
    Hold(HoldModel<'s, A>),
    Refused(Shown<'s>),                 // a field's refusal, in the error role (§12.6)
    Caution(Shown<'s>),
    Part(Organism<'s, A>),              // a bespoke organism (09 §3.3)
    Tabs(TabsModel<'s, A>),             // secondary tabs that part what one card shows (DESIGN §4.2)
    Panels(PanelsModel<'s, A>),         // context panels: all in the page, one at a time under a tile row on the small panel
    Beside(Box<Content<'s, A>>),        // content the menu-page template stands in a column at the right where the room holds one
}

/// In the kit's organisms. A list's empty state (DESIGN §4.14): its line and the ways that start
/// the list (K21).
pub struct EmptyModel<'s, A> { pub line: Shown<'s>, pub ways: Vec<ButtonModel<'s, A>> }

/// In the kit's atoms (`button`).
pub struct ButtonModel<'s, A> { pub label: Shown<'s>, pub style: Style, pub offered: Offered<A> }
pub enum Style { Filled, Tonal, Outlined, Text, Elevated, Error }
```

- `Block::Pass` is filled from the passphrase part's read view (01 A2, A3): the dot count, the
  eye, the chips, the caret and the selection, and the text only while the eye is open. Only the
  part's crate names its state; the presentation kernel maps the view to `PassModel`, the text
  through `Shown::secret`, and declares the press that places the caret (`KeyFn::placed`).
- `Block::Reveal` is filled from the kernel's reveal part (§12.6.6): `faraday_present::reveal::block`
  maps the part and the values a feature lends while it is open to `RevealModel`, the open text
  through `Shown::secret` and the shut one as eight bullets; `RevealModel` has no public fields and
  rule h of K9 refuses one built in a feature crate, and a `Shown::secret` a feature draws itself.
  `faraday_present::reveal::qr_block` is the same reveal holding the kit's QR grid (a SeedQR to
  copy square by square): open, the grid the feature lends and the reveal's Hide; shut, its mask.
- Built: the molecules `masked` (the masked secret, its `Masked` and `Button` forms), `pass` (the passphrase field: dots, or the revealed text through `Shown::secret`; its view is private so a plain text cannot be made revealed), `appearance` with `chips` (theme chips, Mode and Contrast, Text size), `stick_pill`, `tabs`, `options` (`ChoiceModel`) and `time_zone` each draw from their box, `draw(m, ui, (x, y, w))` returning the height.
- **Open:** the content organism does not draw a `Choose` as segmented: `Block::Segmented`
  (`SegmentedRowModel`, `kit/faraday-molecules/src/appearance.rs:37`) is still a block a page
  picks, in Create (`app/features/faraday-create/src/present.rs:311`), Scan
  (`app/features/faraday-scan/src/page.rs:144`) and Settings
  (`app/owners/faraday-settings/src/present.rs:66`); `ChoiceModel` has no label. The block goes
  once those three give a `Choose`.
- **Rule K15.** A page shows a control only as a model the content organism or another organism
  draws; it calls no atom or molecule. Each organism re-exports its model's field types (K7).
  Held by K6 and K7.
- What `main` draws by hand on a page becomes an organism with its own model: the codex32
  worksheet (`features/codex-shares.md`), the structure chart and the wallet cards
  (`wallets.md`), the backup board (`backup-board.md`), the dice and card pads (`randomness.md`),
  the keyboard (`keyboard.md`), the viewfinder (`scanner-qr.md`), QR codes and their copy grid
  (`scanner-qr.md`, `public-files.md`), guide pages (`guide.md`, `ui-guide-text.md`), Faraday
  Demo's host strip (`practice-demo.md`). A new one is a kit change and a
  row of DESIGN §4.
- Built: the keyboard (its layouts and keys), the ways in, the viewfinder, the QR copy grid and a row's details (`kit/faraday-organisms/src/{keyboard,ways_in,viewfinder,qr_grid,row_details}.rs`), each a model and a `draw` over its box.
- Built: the guide sheet (`kit/faraday-organisms/src/guide.rs`, `draw_sheet`: the tabs, the page's pinned title, the Find field, the page, the contents or the How tab in a scrolled region, Contents and Done at the foot, held or in its box; the target section's place registered with `Ui::anchor`). Open: the pane's own look, Find's matching (the feature's).
- Built: the How blocks (`kit/faraday-organisms/src/how.rs`, `how::draw`): blocks as list items, the cross-check, constructions with their tables, `PageLook`, all from a model of data; each part's height kept in the motion store, so a part out of view is not measured on the next frame at the same width and text size, and `how::draw_found` says where the target part begins.
- Built: the step-flow template (`kit/faraday-templates/src/flow.rs`, `flow/compact.rs`): the chip and note, the heading and title, the card, the forward action (at the card's end; on the small panel in the pin bar, `FLOW_PIN_H`), Your choices with the lead row, the current row's tint, the mono face, the narrow address form and the keys under a step's row (beside the card where the room holds the pair, else under it), a pick or the take-away in the pane's place (a pick in the step's card, before its blocks, where no pane stands: on a one-column window and the small panel), `under`, the foot pinned at the pane's foot (and the refusal and busy line, held still under Reduce motion, with it), the bar's Your choices button and its sheet on the small panel (`flow/compact.rs`); Back and Cancel recorded for the top app bar (`Ui::flow_way`), the asking dialog over the page room, the raised card (outlined at High contrast alone), and on the small panel the page per step. the dialog over the whole window is the screen frame's to take over.
- Built: the screen template (`kit/faraday-templates/src/screen.rs`, `screen/pills.rs`): the navigation bar, the rail or the sidebar beside the page, the top app bar, the keyboard (at the small panel's foot, over the wide page), the tooltip, the stick pills (strip or in the bar), the busy line, the sheets and the note; and the menu page (`menu_page.rs`): section cards, cards of different heights, the box of rows, a typed search's results, Home's lead, the search row pinned or scrolling by the room, the raised padded tile in a pair or stack; the way back in the top app bar (`TopBarModel::back`, "Back to" the page behind by name through `faraday_present::way_back`), which Back, Escape and the mouse's back press where no layer is up, filled by the device app on a page below its destination's top page and by the vault and Settings owners for their own pages; a flow's Back, named after the step before, and its Cancel on the bar (the ⋮'s first row on the compact layouts where a ⋮ is drawn; `screen::flow_bar`), Escape and the mouse's back pressing that Back and its forward the step Back left (`FrameOut::forward`). The way back is filled alike in the device app and Faraday Demo (the one fill, §12.6). Not built: the dialog over the whole window, the Pi menu's Scan button and head (the feature's model).

### 12.4 The templates

Each template takes its own model and places everything in it. A page's model says what; the
template says where (K8).

- **The screen template** (`main`'s `screens/mod.rs` frame, `features/screen-frame.md`): the
  navigation rail or bar and their destinations, the top app bar with its title and way back, the
  page area, the sheets over it with the scrim (only the top one takes presses: `main`'s
  `clear_hits`), the snackbar, tooltips, the on-screen keyboard's place and the caret kept above
  it, and on a small panel the pin bar (measured before the page, in the same frame) and the page
  per step (`features/small-panel.md`). **Decision: the screen frame is a template.** Reason: it
  places the root's page and every sheet, which is a template's work, and the root's `frame` then
  uses only templates and organisms like any other. Turned down: the frame as the root's own
  drawing, which would put atoms in a root.
- **The pane container** (`docs/HUB-LAYOUT.md` on `main`, `features/pane-container.md`): a model
  of `Panes { left, tile, narrow, tile_scroll }` (F350: no `stacks`), a declaration that holds no
  model, and what fills the panes, all of it data the template draws through components:
  - the session pane where the page declares `Left::Session(mode)`: the session owner presents it
    and the product frame fills it (06 §4.4); with it come the open row's details, which the
    session pane organism draws from the session's own state and the container places in the
    tile's place. The page gives nothing for either.
  - the session pane's content in Files' mode (`Left::Session(Mode::Files)`): sections the page's
    model holds as data (a menu page's `FilesPane`: tiles, a `Content` (§12.3) block, a child's
    content with its press map), which the pane container stands in the session pane with its
    heading and scroll and the template draws as it draws its tile's, and on one column under the
    tabs the template draws; a pane no plain block
    draws (Check an address' viewfinder, the backup board's list) is a `Block::Part` of its
    organism. Never a closure.
  - Guide's pane beside a page: the Guide feature's model, which the product frame gives to
    `ScreenModel::guide` while Guide stands as the pane or the strip; the screen template draws
    it and the page gives nothing.
  - the tile's content, `on_placed` and the tile's scroll, and the tile's foot (data the menu
    page takes from its `PairTile`).

  What a template hands the container is `Parts`, the templates' own type (`pub(crate)`), built
  by the templates alone from their models; no closure that draws reaches a
  template from a page.
  It owns where the two panes stand, the same on every page (F350), and the
  dividers; a change of page is the runtime's (§8.3). It reports
  `Laid::Placed` where the model asks (§7.3).
  Built (`screen.rs`, `panes.rs`, `faraday-guide-sheet`): Guide beside the page. `ScreenModel::guide` (`faraday-present`) holds the Guide feature's model through `GuideDrawn`; the screen template stands it as the pane at `panes::guide_place` where the menu pane keeps `FLOW_CARD_MIN` with it (`holds_guide`, 1776 dp of window beside the sidebar), else as the strip `GUIDE_STRIP_H` tall at the window's foot (`GuideKind`), and tells the page through `Ui::stand_guide`, which the pane container (`draw_with`) and the step-flow template read, so the pair stands left of the pane's room: the left pane stays and the card ends left of the pane where that leaves `FLOW_CARD_MIN`, else the pair moves left only as far as the pane needs (a card at the navigation's edge narrows). The ? on the bar (`guide_tool`) carries the window's room (`Opens`), and a page that keeps the supporting pane's place for its own (the backup flow's board) sends `place_free: false`, so Guide is the sheet there. The strip opens the sheet over the page (`Press::Expand`), Done returns to it, and its close puts Guide away. The small panel has the sheet.
  **Open:** the ? and the follows give a step's own section only where its feature gives `guide_part`; the features held by other work (spend, gpg, keygen, seed checks, the checks area, the session's present, the code sheet) open at their own page's lead section until they do.
  Built (`panes.rs`): the two fixed full-height panes at one place on every page (`fixed`, `SESSION_PANE`, `SESSION_PANE_XL`), the tile rules (`Tile::Card`, `Tile::Fill`, `Tile::Detail`; `column`, `wide`), the pane at the right of the card, Guide's pane's place and room, `pair_card` (drawn to the foot measured this frame, so no kept foot), the dividers and `Laid::Placed`; what fills the panes comes in `Parts`, not in `Panes`.
  **Open:** F350's pane shape is built for the menu pages (points 1 to 6); not built are the flow's pair at the session pane's place and width (points 7 and 11), Guide's edge glide and its side sheet (points 8 and 9) and Home's menu pane (point 10); `docs/HUB-LAYOUT.md` says the shape.
  **Open:** `Parts` (`kit/faraday-templates/src/panes.rs:91`) is public and takes Files' session-pane content and the tile's foot as closures (`FilesPart`, `FootPane`), and a menu page declares Files' content as data (`MenuPageModel::with_files`, `menu_page::FilesPane`: its sections), from which the template makes the closure; Files is the one page that declares it (`Left::Session(Mode::Files)`, `app/composites/faraday-files-area/src/present.rs`); `Left::Own`, a page's own pane as a `Content`, is built for no page. Guide's pane is not in `Parts`: the screen template draws it (below).
  **Open:** the open row's details reach the template through the page's model, not the session pane's: `Parts::details` (`panes.rs:96`) and `MenuPageModel::with_details` and `fill_details` (`menu_page.rs:249`, `:295`), which the product frame calls (`app/products/faraday-device-product/src/root.rs:328`) through a `fill_details` on the models of Home (wide; `app/features/faraday-home/src/model.rs:23`), Tools (`app/composites/faraday-tools-area/src/model.rs:46`), Check (`app/composites/faraday-checks-area/src/model.rs:41`), Wallets (`app/composites/faraday-wallets-area/src/model.rs:48`, `app/features/faraday-wallets/src/model.rs:23`) and Vaults' list (`app/owners/faraday-vault-list/src/model.rs`, `app/owners/faraday-vaults/src/model.rs`). The details go with the session pane's model the frame fills, and those calls go.
  Built (`session_pane.rs`): the groups, the Waiting band, rows with a vault's mark and Save, the pane in a page's mode, the scan in the pane and `draw_pick` (its rows taking an `Offered`, built only by the step flow's fill).
  Built (`session_pane.rs`, `lead.rs`, `menu_page.rs`): the session pane organism's compact mode, the small panel's and the phone's one tinted box of what is loaded (`SessionPaneModel::compact`, `draw_compact`): the session owner fills its rows (the files line, each wallet that needs something, Backups, the keys no wallet uses with Make a wallet, All keys) from the same state as the card, and the menu-page template places it, above the search row on the phone and under the head on the Pi, where the page's panes say `Left::Session(Mode::Home)`; the lead is Home's, one row (`Block::Lead`) the template places under the box, and the box holds no lead.
  **Open:** the compact box's flows in progress say "in progress", not `main`'s open step (`next` has no step names), and an Outbox file's share button.
  Built (`snackbar.rs`): the close action and `draw_timed`, which rises on the store's `Motion::Shown` and fades over the last `MOTION_SHORT4` of the note's time the runtime counts.
  Built (`screen.rs`, `screen/selftest.rs`, `menu_page.rs`): the notices that stay (`snackbar::draw_held`, the first at the window's foot and the rest above it, the note above them), each of a kind (`Stays`): `Closed`, a × and nothing else closes it (the keyboards held); `Escaped`, a × and Back or Escape close it before any sheet, dialog or menu, its close recorded after every layer so it is the top layer's (V29; while it shows, Up and Down do not move an open menu's focus and the mouse's Forward button does nothing) (the list of what was plugged in at start); `Warns`, no ×, in the warning-container pair ("Remove the stick to keep working"); they stand from the foot up as the start-up list, the keyboards held, the stick's warning. Also built: the wide window's keyboard button, the held frame (no side, top bar or navigation bar, the page the whole window, the holder's way back), the failed self-test frame, the pills' room in the bar taken by the frame itself (`draw_top_less`), the page's own left pane through the menu page (a closure today, the first Open line above) (a typed search's results stand in the tile beside the page's pane: every menu page declares its panes). Not built: `drop_edge` (Demo's drop target).
- **The step-flow template** (`docs/FLOW-CONTAINER.md` on `main`, `features/flow-container.md`):
  `FlowModel` (§5). It owns the card's place, a tall card's scroll, the step heading, the fade
  through (`STEP_FADE_MS` and `STEP_FADE_OUT_MS`, §8.3), Your choices as the pane on the wide layout and as the bar's button
  and sheet on one-column windows, and the foot with its refusal. Only the current step's card is drawn.
- **The menu-page template** (`docs/MENU-PAGE.md` on `main`, `features/menu-pages.md`): the page's
  name, its search bar and pills, its sections (tiles, cards, a block across), the column count by
  the room, the card split and the one-column and small-panel forms. A menu page's width and
  columns are the template's alone (08 §3.2).

### 12.5 The top app bar's ⋮ and its menu

Material 3's small top app bar puts the page's actions that do not fit, and what has no button
of its own, in an overflow menu behind a ⋮ at the bar's end (m3.material.io, Components, Top app
bar; the menu itself: Components, Menus). `main` has one such ⋮ (`docs/LAYOUT.md` §3 and §8,
DESIGN §4.1; `nav::screen::app_bar` and `menu_sheet`, `compact::tools`, `tools_from` and
`overflow_sheet`; inventory `features/small-panel.md`, `ui-navigation.md`, `ui-sheets.md`). Which
rows it holds is the product's (section 06 §4.5); this section gives the kit's part.

```rust
/// In the kit's organisms (`nav`). The top app bar's model, as built, with two more fields.
pub struct TopBarModel<'s, A> {
    // back, title, pill_w, item_name, in_sheet, under, right, power: as built
    /// The page's tools at the bar's right end, left of the power button, in the order their rows
    /// stand in the menu (`main`: Your choices, the ?, the keyboard button, the eye).
    pub tools: Vec<BarTool<'s, A>>,
    /// The ⋮ and its menu; `None` where the bar has no ⋮ at all (a step that must not be left).
    pub more: Option<More<'s, A>>,
}

/// One tool of the bar: drawn as an icon button while it fits, as a row of the menu once not.
pub struct BarTool<'s, A> {
    pub icon: Glyph,
    pub tip: Shown<'s>,        // its tooltip on the bar
    pub row: Shown<'s>,        // its row in the menu, saying what a press does now ("Hide keyboard")
    pub press: A,
    pub lit: bool,             // a toggled icon button's selected state (the keyboard up)
    pub goes: u8,              // the order it goes into the menu, first 0 (`main`: the ?, Your
                               // choices, the keyboard button, the eye)
}

/// The ⋮ at the bar's end and the menu it opens.
pub struct More<'s, A> {
    pub press: A,              // the ⋮'s own press: the frame opens the menu (06 §4.5)
    pub tip: Shown<'s>,        // "More"
    pub open: bool,            // the frame's sheet stack holds the menu
    pub first: Vec<MenuLine<'s, A>>,   // rows over the tools that went in (Cancel, Add randomness)
    pub last: Vec<MenuLine<'s, A>>,    // rows under them (Settings; Lock and Power off)
    pub close: A,              // Close at the sheet's foot, and the press beside it
}
```

- **Rule K17.** The ⋮ stands at the bar's end, the power button left of it, then the tools (the ?
  rightmost of them), then the mode pill at the end of the first line. It is drawn where `first`
  or `last` has a row or a tool went in, and not otherwise. A tool goes in, in the order of
  `goes`, while the bar's tools would reach the way back's target, the mode pill keeping its room;
  a tool marked `folds` is in the menu even where it fits;
  in the menu the tools that went in stand between `first` and `last`, in their order in `tools`.
  Its press and its rows are the model's; only which tools went in is the kit's. Held by the
  model's types and kit tests of the top app bar (a tool that does not fit is a row of the menu
  and takes its press there; one that fits is not in the menu).

**Decision: which tools went into the menu is a fact of the drawing, kept in the motion store under
the bar's anchor, and the screen template, which draws both the bar and the open menu, reads it
there.** Reason: `main` measures the bar while drawing it and carries the answer in the ⋮'s press
(`MenuPress::Open(Some(Overflow))`), which V9 and V15 do not allow; the count is read only by the
next drawing of the same template, which is the motion store's case (V15), and no update decides
anything on it. Turned down: a `Laid` fact sent to the frame for `present` to build the rows from,
which would put a measure into the frame's state for no decision.

- **Rule K18.** The open menu is drawn by the screen template as a sheet is (§12.4): over the
  scrim, the lowest of the sheets (under every entry of `ScreenModel::over`), the only layer that
  takes presses while nothing is over it, its anchor (a constant of the template's crate) first in
  `FrameOut::sheets`. It is the menu organism's sheet form on every layout that shows the ⋮, which
  are all one-column layouts on `main` (its `ui.compact` is `one_column()`): its head the ⋮ glyph
  and "More", its rows, and Close at its foot. `close` is also the press beside it. Held by the
  screen template's tests (the open menu takes the presses and the page under it none) and the
  screens check (07 §5.3), which sees the sheet come and go.
- Rows are `MenuLine::Item`, with no tick: no row of this menu is a choice that stays chosen. The
  keyboard reaches the rows as it reaches any sheet (Tab and Shift+Tab, Enter or Space to press;
  Escape is the app's Back, which puts the menu away, 06 §4.3).
- The menu organism draws a sheet where `Ui::compact` (the small panel and the phone) and a popup
  under what opened it elsewhere, taking the popup's place from `MenuModel::anchor`. The ⋮ menu is
  the sheet form whatever `Ui::compact` says. The power button's menu (F304) is the popup form
  under the button: the bar records the button's box under `nav::POWER_BUTTON` as it draws it, and
  the template asks `Ui::anchored` for it where it draws the open menu, so the popup's place is the
  anchor's, not a number the page gives.
- The power button's menu and the mode pill's sheet are drawn as the ⋮'s menu is:
  the lowest sheets, one at a time (`FrameSheet::Menu`, `PowerMenu`, `ModeMenu`; a press on
  another bar button puts the standing one away; `FrameSheet::is_menu`), their rows the model's
  (`TopBarModel::power`, `FrameModel::mode`), Lock only while something is held, Restart only where
  the computer offers it, the mode sheet's row for each mode the app offers with the one in use
  ticked and Not now at its foot. Held by product tests (`bar_menus`: the menu opens, its rows
  press, Back and Escape put it away).

Built (`nav.rs`, `menu.rs`, `screen.rs`): `TopBarModel::tools` and `more`, the ⋮ drawn by the bar, the count of tools that went in kept in the motion store under `nav::BAR_TOOLS` and read by the screen template, the menu organism's `draw_sheet`, and the open menu drawn as the lowest sheet (`screen::MENU`) with Close at its foot. `More` also carries `close_label`, what Close reads.

**Open:** the eye of Make codex32 shares' sheets is a tool its sheet's template draws (`menu_page::draw_content_tools`), at the sheet's head, since the sheet covers the window and has no top app bar; it is not yet among a flow's bar tools, which waits on the worksheet standing on the flow container.

### 12.6 Behaviours many screens share, and their one owner

A screen is a page, a flow or a sheet. The kit's words are atomic design's (§12.1):
**components** (atoms, molecules and organisms) say what a thing looks like; **templates** (the
screen, the pane container, the step-flow and the menu page, §12.4) say where things go and what
fills them. As much as can be is a reusable component, and no one screen draws anything of its
own: a drawing only one screen needs is still an organism with a model (§12.3).

- **Rule K22.** A screen declares; templates place and fill; components draw. A page or flow
  gives only its declaration: its model, its `Panes` (§12.4), the session pane's mode
  (`Left::Session(mode)`) and, in Files' mode, the sections of the pane's content. It has
  no drawing function (§2: the screen template makes one template call for every page), gives a
  template no closure, and never builds a session row, a row's details, a destination badge, a way on
  (Continue), a busy line, an empty line, a pane's place, a refusal line, a reveal, a passphrase
  field, or a list of key forms or ways in, and every part it shows is a model a
  template or a component draws. The fill is on the application's side and handed to the
  template, since the kit names no application type (01 K3): the presentation kernel's step-flow
  fill (§5) fills a flow's model, and the product frame (06 §4.4) calls each owner's `present`,
  the session owner's for the session pane (its rows, a row's details, its compact mode on the
  small panel), the Guide feature's for Guide's pane, and its own for the destination badges, the
  busy lines and the notices that stay (the pane's place is the pane container's own, §12.4). A part counts as owned only where a new screen
  could not get it wrong: an owner held by review alone, or by "there is nothing else to draw
  with", does not count. Held by the models' types (a model has no field for what its owner
  fills, and no field takes a closure), by `Page`, which has no `draw` (§2), by each holder in
  the table below, and by `lint-layers`' checks that carry `main`'s `lint-components` patterns
  (01 K8).

A behaviour many screens share is one that two or more pages, flows or sheets show the same way:
a step's way on, a refused press's reason, a busy line, Back over a sheet, the field typing goes
to, a list with nothing in it. Each has exactly one owner, which draws it or decides it for every
screen; a page or flow gives the owner a value, never the drawing. The owners are of four kinds:

- **the kit**: a template or organism draws it from a field of its model (§12.1);
- **the presentation kernel**: the step-flow fill (§5), `offer` (V11), the helpers every
  `present` shares (§2);
- **the kernel**: the step-flow runner (03 §9.2), `route` (03 A9), a part (01 A2);
- **the product frame**: `Root::frame` and its `present` (06 §4.4), with what the runtime keeps
  between frames (§1, §10).

**Decision: every behaviour many screens share has one owner, named in the table below, and
something that is not review stops a page building it by hand: a type, the compiler or a named
lint (F339).** Reason: on `next` each behaviour left to each feature was forgotten by some
(a flow with no way on, refusals drawn as headings, every session pane empty, presses that do
nothing), and their tests passed because they sent messages a person could not send. Turned down:
leaving each to its feature with a test that walks every screen, which finds a gap only after it
is built and finds none on a screen the walk does not reach.

- **Rule K19.** A behaviour in this table is drawn or decided only by its owner. A page or flow
  that builds one itself is refused by the holder in its row. A new shared behaviour is a row
  here before a second screen shows it. Held by each row's holder and by review of this table.

| Behaviour | Owner | What the page or flow gives | What stops a page doing it by hand | Built |
|---|---|---|---|---|
| A step's way on and its kind: one choice, several values, an act, the end card (§12.6.1) | the fill and the step-flow template | `StepFlow::onward`, required; `ShowFlow::onward_label` | `card` and `under` take `CardPress`, which has no Forward, Back or Cancel (compiler); `lint-layers` refuses a call of `StepFlow::forward` outside the kernel | no |
| Back and Cancel of a flow, and where they land | the runner, the fill; the screen template in the top bar | `back_stop`, `cancel`; the page a flow was begun from is `Nav`'s (06 §4.3) | `CardPress`; V12 | in the bar (`Ui::flow_way`, `screen::flow_bar`) |
| Your choices: its rows (a step not reached reads "Not chosen yet"; a lead row never stands alone), a button and sheet on one-column windows | the fill and the step-flow template | `answer`, `ShowFlow::choice` | V12; `lint-layers` K8 rule d (01 K8) counts a flow that iterates the session's keys, wallets or held files for rows | yes |
| A step's pick: the loaded items a step takes (§12.6.10), standing inside Your choices under the choices made (F351) | the fill and the session pane organism; the step-flow template places it | its declaration, `ShowFlow::pick` (`PickDecl`, a `PickTake` per item) | the template's `Pick` and the organism's pick rows are built by the fill alone (`disallowed-methods`); the declaration has no order field and names no row type; `lint-layers` K8 rule d | yes (Lightning, Child keys, Convert, Vanity, Silent payments, Krux codes, Sign a message, Make a new wallet, Decode, Check a multisig setup, Restore and Spend from a backup on it; codex-shares and Explore not yet, §5's Open; inside Your choices on all of them) |
| What a Cancel or a lock loses (`Loss`) | the kernel's `Loss`: a name and the words its feature gives it; the fill's asking dialog and the Lock sheet draw it | `cancel()`'s `Ask(loss)`; `Holds::asks_first` | `Loss` is a worded value, never a name matched in the fill (§12.6.6) | no |
| What ending a flow drops | the runner, at a cancel and a Back that leaves | `StepFlow::discard`, required | the compiler | no |
| A flow's busy line (§12.6.3) | the fill | `StepFlow::JOBS`, `running()` | no block of the content organism draws a job's line; `disallowed-methods` on `BusyModel::new` (V27) | yes |
| Every other job's busy line (§12.6.3) | the product frame, along the window's foot | nothing: the job's kind | the same | yes |
| A step's width and wide content (LAYOUT §14, F114) | the step-flow template | `StepFlow::REACH`: `Column`, or `Wide` with each step's `Width` | V9; the template alone places the card | yes |
| A step's raised card (F331; F39's flat steps give way, F339) | the step-flow template | nothing | `card` is a `Content` (§5), which has no surface block; `lint-layers` refuses a flow's own layout (01 K8) | yes |
| The scroll of a step's card and of Your choices | the step-flow template, keyed by the page's anchor and the step | nothing | K10 | keyed by the step alone |
| A refused press's reason (§12.6.2) | `route` and the runner give it; the runtime keeps it; the product frame words it; the template of the layer pressed draws it at its foot | the refusal from `refuses` or `forward` | `Offered` (V11); no block draws a refusal of a press | yes |
| A step's own failure (a make the session refused, a path that is not one): the refusal line at the step's foot (§12.6.2) | the step-flow template, through the fill, which takes the runner's refusal of a press first and the step's failure where the runner has none | `ShowFlow::failure` | `lint-layers` K9 rule o counts `Block::Refused` in an app crate (a field's own line is what stays counted), ceiling only falling | yes (Restore, Make a new wallet and the seed checks; the other flows' cards still draw theirs, counted) |
| A flow's end card: its ways on (Back up this wallet, Make another, Wallets) | the fill and the step-flow template, which draw them under the card's blocks, all secondary | `ShowFlow::ways_on`, and `ways_named` for a label that carries a value (**Unlock {vault}**) | the default is none, and a card that draws a Tonal row of its own is counted by K9 rule n | yes (Restore and Check a multisig setup's Result, a key's backup; Back up's end card is rows alone) |
| A secret saved into the open vault or put out unprotected: Save into {vault}, or in its place the way to make or unlock one (decision 10), and the ways out; the vault's name; the words of a put the vault refused | `faraday-present`'s `vault_put` (`save_out`, `vault_label`, `put_words`) | `SaveOut`: each press as the flow's one gate offers it, and the labels of its ways out | `lint-layers` K9 rule p refuses `PutRefusal::Holds` and `AsksFirst` named outside `faraday-present` (the device's Secret out sheet keeps its own, counted) | yes (Lightning, Child keys and Silent payments) |
| A field's refusal | the content organism: `FieldModel::error`, `Block::Refused`, each in the line a field in error draws under itself, a field that takes no press included | the refusal of the value | `Block::Heading` takes no role, so a refusal drawn as one is not in the error role; `Block::Lost` is for what is lost, not a refusal (review) | yes |
| Notes and the stick's toasts | the runtime's queue, the product frame (`note_on`), the screen template's snackbar | `Fx::Note`; "{name} waits for the stick" is a note through the queue; "Remove the stick to keep working" is a notice that stays in the frame (`Stays::Warns`), not an `Fx::Note` | §10; V8 | the queue; not the frame's part |
| A press not wired or a feature not built (§12.6.4) | the composite that routes the out; the catalog | nothing: the control is left out | `lint-layers` refuses `Route::Drop` of an out a press makes; `kernel::wired` gates `present`, `draw` and `go` | no |
| Back and Escape over a sheet (§12.6.5) | the sheet organism and the screen template; the runtime | each sheet's and view's `close` | a sheet model has no constructor without `close` | yes |
| A sheet's ending (Cancel, Close, Keep going) | the sheet organism: the foot button whose press is the sheet's own `close` is drawn outlined | the sheet's foot and `close` | no sheet names the ending's style (`a_sheets_ending_is_drawn_outlined_whatever_the_sheet_passes`) | no |
| The scroll of a page | the template that draws the page: flow, menu page, pane, screen | the page is a flow or a menu page (the plain pages become flows, FLOW-CONTAINER §8) | K8; `lint-layers` refuses `content::draw` in a page box a template did not give | no |
| The field typing goes to, and the keys (§12.6.7) | the runtime's focus, the field atom, the root | `FieldModel::keys` | `lint-layers` refuses a match on `Key` in an app crate but the root's frame keys and the field parts | the key route and its ratchet (`lint-layers-v30.json`); not `ViewOrder::Focus` |
| The on-screen keyboard (§12.6.7) | the screen template | the field's keyboard kind | the keyboard organism is drawn by the screen template alone (`lint-layers`) | the drawing; not when it rises |
| Holds (§12.6.8) | the hold atom and the runtime | a press marked `#[held]`, or a flow step's `ShowFlow::onward_held` (§12.6.1) | the runtime drops a held press that no completed hold sent | the hold; not the mark |
| Reveals: asked, cleared, shown, hidden | the kernel's reveal part (`faraday_kernel::reveal::Reveal`), drawn by `faraday_present::reveal::block` as the kit's `Block::Reveal` (and a secret that is a code by `faraday_present::reveal::code_block`: the kit's reveal holds the code, lent only while open, and draws it through the QR part) | one `Reveal` per secret shown; `Out::Reveal` with the gate its `press` mints; the answer handed to its `answer` | `lint-layers` K9 rules g (`Cleared` in a feature crate) and h (a bullet or a `RevealModel` in a feature crate), per-crate ratchets (01 §6.4) | the part, the block and its two forms, Krux codes, Lightning node key, New key's words, Convert's value and its SeedQR, BIP-85's child (the masked form, its eye in the field) and Vanity's suffix, Back up's copy items and codex32 strings (one part keyed by seed and string, open only while the string is at hand) and Make a new wallet's new key on them, GPG's paperkey (the masked form), the TOTP codes screen's Show (one ask for every code, drawn only while open) and a vault's records (one part for the item's eyes keyed by record and field, the masked form; one for the notes' first lines; one for the form's eye over text filled from a record); not yet Explore |
| The empty state of a list (DESIGN §4.14) | the content organism's list block | its `empty` line and ways, required | the type | no |
| An empty line a screen builds itself (Spend's Check with no wallet, "No wallet to show addresses from"; Settings' time with no reading; Devices' no target; the delete sheet's none line) | the kit's `Block::Empty` (an `EmptyModel`: a line and its ways) | its line and ways | `lint-layers` K9 rule l (`own-empty-line`: a `Block::Heading` whose string is named for nothing being there, ceilings only fall in `tools/lint-layers-k9.json`) | no |
| The segmented choice, tags and pills (F332, what can be pressed shows it) | the content organism for the segmented choice; the kit's atoms for tags and pills | a `Choose`: the content organism draws one of two to five options that fit the width as a segmented button itself, and no feature picks segmented | the type: no block of the content organism is a segmented row (§12.3); the outlined label with no press is gone from the atoms (a word a press takes, `Ui::word_pill`, stays): `lint-layers` K9 rules d and e (01 §6.4) hold, at ceiling zero, a call of it and accent text in a status, tag, chip or badge as ratchets, and a fact is a tag | the atoms; not the segmented choice (`Block::Segmented` is still a page's, §12.3) |
| Fingerprints and amounts (DESIGN §4.4, §4.5) | the kit's atoms: `fp_text`, `btc`, beside `grouped` and `short` | the value | `lint-layers` K9 rule f (01 §6.4) refuses a feature's own `fp_text`, `btc`, `.to_btc()` or eight-place format, ceiling zero | yes |
| A passphrase field, a list of key forms, a way in (KEYS §2, KEY-FORMS) | the pass-field part, the forms registry, the ways-in organism | the field's place; the forms asked for | `lint-layers` K9 (01 §6.4): a passphrase held or its field built outside the part, a hand list of two or more forms, a way-in row or model filled outside the part; ceilings per crate in `tools/lint-layers-k9.json` | the parts; not the rules |
| A working screen's text (DESIGN §2.1: labels, not prose) | the content organism's `Block::Fact`, `Block::Caution` and the guide (`docs/guide/`) | the strings | `lint-layers` K9 rule k (01 §6.4) counts a `Block::Para` in an app crate outside the guide's own, ceilings per crate in `tools/lint-layers-k9.json`, falling only | no |
| The wallet confirmation sheet (F254, F132) and the open vaults' key rows (WALLETS §14) | `faraday-present`'s `confirm` (placed by the step-flow fill as the flow's dialog) and `vault_keys` | `ShowFlow::confirm_line`, and Spend's register sheet `ShowFlow::register_line`; for the rows, each row's press as the flow's gate offers it | `lint-layers` K9 rules i (the sheet's hold named outside `faraday-present`) and j (`.vault_keys()` read outside it), ceilings per crate in `tools/lint-layers-k9.json` (01 §6.4) | Make a new wallet, Spend's register sheet; not Core import's sheet or Convert's key list |
| A wallet's key block (DESIGN §4, F286): each key's number, fingerprint and path, its state, its extended key whole, the count not checked | `faraday-present`'s `key_block` (Spend's Review and register sheet) | each key's facts and the press that ticks it | review only: no type or lint stops a page building key rows, and the confirmation sheet still builds its own | no |
| The panes a page has, one supporting pane at a time | the pane container | a declaration of which panes and how they stand, and Files' session-pane content as sections where it declares `Mode::Files` | the pane arithmetic is the template's own (`pub(crate)`), and `lint-layers` refuses it outside; `Parts` is the templates' own and takes no closure | the declaration on Home, Tools, Check, Files, Wallets and Settings; Files' sections (§12.4) |
| Guide's pane beside a page | the Guide feature presents it, the product frame gives it to `ScreenModel::guide`, the screen template places it (`panes::guide_place`) and the pane container and the flow template stand the page left of it | nothing | no `with_*` call of a template's model takes it, and `Parts` has no closure for it | no |
| The session pane, and on the small panel and the phone its compact mode, one tinted box of what is loaded | the session owner presents it; the product frame fills it; the session pane organism draws every mode | nothing but `Left::Session(mode)` | `Left::Session` takes no model from a page; `SessionPaneModel`'s fields are private (`compile_fail`); `lint-layers` K8 rule c refuses a `SessionPaneModel` literal, `empty`, `.holding(` with groups or a `SessionRow` built outside the session owner | on every page that declares its panes; the frame fills it; the compact mode is built (§12.4) |
| A session row's details | the session pane organism, from the session's own state; the open row kept by the frame; the pane container places them in the tile's place | nothing | no page's model has a field for them; `RowDetailsModel` built only by the session owner | the organism; not their path (they still come through the page's `MenuPageModel`, §12.4) |
| A page's drawing | the screen template: one template call for every page | its model, a template's | `Page` has no `draw` (§2); a `lint-layers` ratchet counts the pages that still define it | no |
| Destination badges, and the number of flows in progress on a tab of the expanded rail | the product frame: the device composite's `badges` (`NavBadges`) fills both products' navigation from the session, the open vaults, the sticks listed and the flows' `begun()` | nothing | `lint-layers` K8 rule g (01 K8): a `Badge::Count` or `Badge::Dot`, a `NavModel {` or `Dest {` literal outside the two product frames and the device composite's `badges`, ceiling zero | the Files badge (the Inbox's count, else the dot for a stick not visited), Wallets' (the wallets that need a PSBT signed, a key backed up or a spend of the wallet finished: `faraday_kernel::session::needs_something`, a spend counting while it lacks signatures and no longer once it has them all), Vaults' (the vaults open) and the flows' numbers under Wallets, Vaults (Create a vault while its form stands) and Tools; a stick seen before a lock wears no dot after it (`device.sticks-seen`, 05 §7.4) and the pane's wallet row reads "Signatures n of m" for a spend of it under way (the frame hands the spend to `faraday_session::present_with`) |
| The pane's place | the pane container and the step-flow template report the place, the same on every page (F350: nothing glides) | nothing | `Panes` has no glide field; the place is reported only by `Ui::session_pane_at` | no |
| A menu page's model | the menu-page template | `MenuPageModel::new` and `with_*` | private fields | yes |
| The stick pills, the notices that stay, the theme and the Motion setting | the product frame and the runtime; the device composite's `notices` lists the notices that stay, each with its kind | nothing | `FrameModel` is built by the frame alone; a notice's kind (`Stays`) says what closes it | scale and Reduce motion |
| The camera's holder, and a stick held back while the camera is on (SCANNING §1) | the composites' records and the product frame (06 §6.2) | `Out::Camera` | `lint-layers` rule CAM refuses a `Route::Drop` of a `Camera(` out, with no `quiet:` way out | yes |
| Device facts: a stick attached, capture devices, a new pointer | the runtime's `Facts`, from the adapters; the roots resolve a held press | nothing: `view.facts` | `Facts::stick_in()` is the one predicate (`lint-layers` rule STICK counts copies, a ratchet in `tools/lint-layers-stick.json`; rule GATE counts every `app/` crate's own `stick_in()`, `may_load_keys()` and `no_stick()` calls, the shared pieces' with a ceiling of their own and a feature's a copy of what they hold, a ratchet in `tools/lint-layers-gate.json`) | yes |
| A button, row, fact or caution model | its constructor in the kit: `ButtonModel::new` takes label, style and the `Offered` the page's one gate answered (with `.chosen` and `.icon` for the rest), and `faraday_present::button` makes the button and calls `offer` itself; `RowModel::info` (states a fact, takes no press), `pick` (takes a press) and `opens` (takes a press, with the chevron) take the same `Offered`, with `.trailing`, `.chosen` and `.whole` after them; `Block::fact` and `Block::fact_mono` state a fact; the caution has none yet | the label, the press and what gates it | `lint-layers` K9 rule n (01 §6.4): a count of the `ButtonModel {` and `RowModel {` literals per crate at today's ceilings in `tools/lint-layers-k9.json`, which only falls; the models stay plain structs, so no type stops a literal | no. **Open:** the features still write most of their buttons and rows as literals (the count above is what is left, crate by crate), each with its own `gate`, `button` or `row` wrapper, and the settings' own cancel button skips `offer`; `faraday-starter-home` is the first crate moved |
| A sheet or dialog: head, body, foot, close and its size | the sheet template, which sizes itself and draws a refusal line as the screen template does | the model and its `close` (V29) | a page calls `sheet::dialog(` or sizes a sheet itself: a ratchet counts it (about 15 sites), ceiling zero | no (six `Drawn` arms still do; Core import's confirm and the silent-payments choice are built by hand) |
| Text wrapped, fitted or shed in a model | the one wrap, `faraday_draw`'s `text::wrap`, with `Ui`'s methods calling it | the text | `Ui::wrap_lines` is gone; every `Ui` method that counts, measures or breaks lines (`wrap_lines_as`, `wrap_height_as`, `wrapped_as`, `wrap_slices`) calls `text::wrap`, and a row that grows to hold its text breaks it with `Ui::wrap_slices`, never a loop of its own | yes (a kind row and an option row break a word wider than the row as the drawn text does) |
| The medium's noun ("stick", "card", "card or stick") | `Show::medium`, a `faraday_kernel::medium::Words` table (`Words::of` where there is no `Show`), chosen from the medium: a card says "card or stick", a stick and the desktop's disk say "stick", in each form a sentence takes | nothing | a refusal or a toast carries the `Medium`, never a `card: bool`; no site matches `Medium::SdCard` for a noun | partly: the sites that word a stick's refusal with no medium to hand still say "stick" (the passphrase field's stick refusal in Add a key, Core import, Convert, Keygen, Codex32 shares and Lightning), and the backup checklist's `cards` and the strip's boot pill choose by the medium themselves |
| A search box and its tick list | one part with one matcher | the items and the query | no second matcher: the settings, the codes and the vault contents each have one today | no |
| A small control, surface, tone, raised box, scroll or progress ring inside an organism | the kit's atoms and molecules (`IconButtonModel`, `ui.card`, the status drawing, the High-contrast outline) | nothing | `lint-tokens` for numbers (not the draw crate or the runtime or tools); a number written in an organism is a token | partly |
| The typed keys of a field: Enter, Escape, focus and what a screen does with each | the field atom and the runtime's focus (§12.6.7), one policy for every field | `FieldModel::keys` | `lint-layers` refuses a `match` on `Key` in an app crate (V30); Escape's policy is one function in the runtime (`leave_field`); Enter and focus are not yet | the route and its ratchet; the runtime's Escape test and the device product's drawn tests (`escape_in_field`) |
| A held value shown and masked (a reveal's value, a hide flag, a local bullet, an eye row) | the reveal part and `Block::Reveal` (the Reveals row above); a value held for a reveal is the part's, not a feature field | one `Reveal` per secret | K9 g and h; Explore still holds its own | partly |
| Drawing that works a value out | `present`'s model, worked out in `update` or a job (§13) | nothing | the signatures; `costs-lint` | yes in the types; `costs-lint` is not run in the check |

#### 12.6.1 A step's way on

Each step says how it moves on, from F103 and DESIGN §2 principle 7, which the owner restated on
2026-12-02 ("fewest presses"; no Continue but where a step holds several values):

- **one choice**: no Continue. A press on an option moves on, the option already chosen too;
- **several values** (steppers, ticks, typing): Continue, drawn by the container;
- **an act**: the press is the act and reads its own word (Sign with, Make the key, Write, Make
  the wallet, It matches); where DESIGN §2 principle 7 names a hold, it is a hold;
- **the end card**: Done, and Another where the flow offers one (Another is the flow's own press).

```rust
/// In the kernel (`flow`). The open step's way on. Required: no default.
pub enum Onward<R> { Hidden, Ready, Refused(R) }
pub trait StepFlow { /* … */ fn onward(&self, view: &View<'_>) -> Onward<Self::Refusal>; }

/// In the presentation kernel. What the container's button reads: §5's `onward_label` and
/// `onward_text` (Continue by default, the step's own word where the specification names one).

/// In the presentation kernel: the presses a card may hold. No Forward, Back or Cancel.
#[derive(Pressed)]
pub enum CardPress<S, P> { Open(S), Own(P) }
```

- **Rule V25.** Every step flow says each step's way on in `StepFlow::onward`, which has no
  default, so a flow that forgets it does not compile. `Hidden` is a step of one choice; `Ready`
  and `Refused(r)` a step of several values, an act or the end card. The fill draws the button
  through `with_forward` (`with_forward_hold` where the step's `onward_held` says the act is a
  hold), worded by `onward_label`, its `Offered` from `FlowMsg::Forward`'s gate,
  which asks `onward`; a card and `under` hold `CardPress` only, so no card draws a Forward, a Back
  or a Cancel. Only the runner calls `StepFlow::forward`; an own press that would move on returns
  the step it moves to through `own`. Held by the compiler (the required method and `CardPress`),
  `lint-layers` (a call of `forward` outside the kernel) and the product tests that walk every
  flow to its end by drawn presses (07).
- `onward` and `forward` read one check: a refusal `forward` returns where `onward` said `Ready`
  is one the try alone finds (a session's answer), and it reaches the foot as §12.6.2 says.
- On the small panel the button stands in the pin bar; a step of one choice there moves on by its
  option, so no step's only way on is a row of Your choices.
- Built: where an act is a hold (DESIGN §2 principle 7), the step says so in
  `ShowFlow::onward_held` (default false; the words stay `onward_label`'s) and the fill gives the
  template `with_forward_hold`: the hold atom's control stands in the button's place, at the card's
  end and in the small panel's pin bar alike. Its press is a hold's, so the runtime sends it only
  when the hold completes, a tap or a key sends nothing and Tab passes over it (V31).
- **Open:** no step flow declares `onward_held` yet: the flows whose onward act is on principle 7's
  list are to adopt it. The hold is drawn in the primary tone alone, since `onward_held` carries no
  tone, so an act that wants the error or warning tone (§4.13's Hold row) is not yet given one.

#### 12.6.2 Where a refusal shows

This settles 03 §10. There are three kinds, each with one place:

- **A refused press** (a control drawn `Refused`, a press any gate refuses, a refusal `forward`
  returns): its reason stands at the foot of the step's card or of the page, and stays until the
  next press (owner, 2026-12-02: a snackbar on the Pi is gone in seconds), or until its layer
  shows another step, page or sheet, whatever moved it (a job's answer, a flow's end). On a sheet it stands at
  the sheet's foot. Practice's refusal is one of these (F292 as F339 amends it): its one string
  stands at the foot in place of a toast.
- **A refused value** (a word not on the list, a key with no origin, a slot left empty): one line
  under its field in the error role, `FieldModel::error`, or `Block::Refused` after the block it
  belongs to; it stays while the value does.
- **A note** (a key added, a file written, the stick's two toasts): the snackbar (§10).

```rust
/// In the kernel's effects. What `route` gives for a refused press, in place of a note (the
/// runner keeps its own refusal of `forward`, `Flow::refused()`). The runtime keeps the last one
/// with the layer of the hit that sent it and what that layer showed (the flow's step, else the
/// page; the sheet), until the next press or Back, drops it at a lock, and drops it after a frame
/// where that layer shows anything else.
Fx::Refused(Note)
impl<'a> Show<'a> {
    pub fn refused(&self) -> Option<(&'a Note, u8, Anchor)>;
    /// The runtime's: the strings, the memo, the note up and the refusal kept.
    pub fn new(strings: &'static Strings, memo: &'a Memo, note: Option<NoteUp<'a>>,
        refused: Option<(&'a Note, u8, Anchor)>) -> Self;
}
/// faraday-atoms, re-exported by the screen template's crate.
pub struct Refusal { pub layer: u8, pub on: Anchor, pub line: Shown<'static> }
pub struct ScreenModel<'s, B, O, R> { /* … */ pub refused: Option<Refusal> }
pub fn refused_line(show: &Show<'_>) -> Option<Refusal>; // faraday-present
impl<A: Pressed> Ui<'_, A> {
    pub fn set_refusal(&mut self, r: Option<Refusal>);
    /// Drops the refusal kept for `layer` when it was pressed on anything but `on`.
    pub fn refusal_shows(&mut self, layer: u8, on: Anchor);
    pub fn take_refusal(&mut self, layer: u8) -> Option<Shown<'static>>;
}
```

- **Rule V26.** A refused press's reason is drawn by the template of the layer the press was on: the
  step-flow template draws the runner's `Flow::refused()` (the fill's `with_refused`), else the
  refusal kept for its layer, at the card's foot; a sheet (and a dialog, which is one) draws it at
  its foot, above its buttons; on any other page the screen template draws it pinned at the page
  area's foot. Each product's frame fills `ScreenModel::refused` with `refused_line(show)`, the
  screen template hands it to the `Ui` (`set_refusal`) at the start of the frame, and the template
  of that layer takes it once (`take_refusal`), so no page draws it and none draws it twice; each
  template first drops one pressed on another step, page or sheet (`refusal_shows`). The page area's
  band takes the presses of the controls it covers (`cover_presses`). No block of the content
  organism draws a press's refusal, and `Block::Heading` takes no role. Held by the types
  (`Fx::Refused` is given only by `route`; the only error-role text a page can give is
  `FieldModel::error` and `Block::Refused`) and by update tests of each refusal through `route`.

#### 12.6.3 Busy

This settles 03 §8.2 against §5. A flow's busy line is the fill's: `with_busy` from the entries
of `view.running` whose kind is in the flow's `StepFlow::JOBS`, and `running()`. Every other job's
line is the product frame's, along the window's foot under any sheet (DESIGN §4.14): `help::foot`
gives `FrameModel::busy` the first running job of a kind no step flow starts (making a vault,
loading the samples), so no line is drawn twice. A `quiet` job shows none, and so does a kind
`help::busy` has no words for. Work that is not a job (a stick being wiped, which the disk
process counts) is drawn by its page as `Block::Progress`, a line and the share done, or where it has no count (a stick's files being written) as `Block::Working`, the line and the still indicator. While a job runs the gate refuses every press but Back,
Cancel, Lock and what changes how the screen is drawn (03 A29), so the controls are dimmed by V11.

- **Rule V27.** No feature draws a busy line or a progress bar of a job: no block of the content
  organism takes a `BusyModel`, and `BusyModel` is filled only by the fill and the frame. Held by
  the type (its fields are private) and `disallowed-methods` on `BusyModel::new`, `help::busy`
  and `help::foot` in the application, allowed under `#[allow]` only in the presentation kernel
  and the product frames (the device product's and Faraday Demo's `frame_model`).

#### 12.6.4 A press not wired is not drawn

The owner (2026-12-02): nothing on screen does nothing, so a button whose way on is not built is
not drawn at all, rather than drawn dimmed. A child cannot see how its parent routes its outs
(A7), so the channel is the kernel's `wired` module (`Tool::wired` and the constants it holds),
which the composite routes by and every feature draws by.

- **Rule V28.** No out a press makes is dropped: `lint-layers` refuses `Route::Drop` in a
  composite's out routing but for the outs it lists as quiet, with a reason, none of which a press
  makes. A press whose way on is not built is left out of its model by the feature, from the
  kernel's `wired` module, which the composite's routing reads too, so the two cannot disagree; a
  way or a menu form not wired is left out of the model the feature fills, never drawn and then
  dropped. A page of a child not built is not opened: `wired` gates `present`, `draw` and `go`, and the catalog lists no tile for it. Held by that
  lint, the compiler and the product walk (a drawn control whose press changes nothing a person
  sees fails, 07).
- `Offered::No` stays what it is: a control drawn dimmed for a state of the page (nothing chosen
  yet), never for work not built.

  **Built:** Tools' tiles and Find a tool, Check's rows, Home's Spend from a backup way and its
  pill, the Check a backup menu's forms and Wallets start's Spend from a backup read
  `kernel::wired` (a tool not wired is not drawn, found or routed; the composite's `go` drops it,
  and a stale press of it does nothing). Home's Spend from a backup opens the Wallets page of that
  name, not Spend. Nonce check and Check a signer each open their own page. `lint-layers` refuses a `Route::Drop` in an app crate's out routing unless its arm carries a
  `// quiet: <reason>` comment (a stale press of a control not drawn, or an out no press makes); the
  presses of ways not built that remain are held by a ceiling per crate in
  `tools/lint-layers-v28.json`, counts only fall. **Open:** those remaining drops (Spend from a
  backup's scan, ask, file, rebuild, PSBT, remake, checked and show-wallet outs; the backup flow's
  Lock and write card, the flow container's Continue; the boot import's scan and reveal; Demo's row
  details; the camera's holder in the frames; the vault contents' open key, back up, convert and
  open wallet) are drawn controls that do nothing until each is wired or left out of its model.

#### 12.6.5 Back over a sheet

The owner (2026-12-02): Back or Escape on a page with an open sheet closes the sheet first,
everywhere, a flow's Cancel dialog included.

- **Rule V29.** Every sheet, dialog and menu model has a `close` press, given to its constructor,
  and so does a view that Back ends before the page (Material's search view, an open Settings
  section on a compact window). The template that draws the top layer records its close in
  `FrameOut::close`; the runtime sends Back, Escape and the mouse's back button as that press when
  it is set, and to `Root::input` (06 §4.3) only when it is not. Held by the models' constructors
  and the screens check (07 §5.3), which sees a sheet go at Back while the page stays.
- **Built.** `SheetModel`, `MenuModel`, the board's and the guide's sheets carry `close`, a
  `Close`: `Press(p)`, the way out Back presses, or `Held`, a sheet that stays until it is
  answered, which takes Back and Escape and does nothing (the New input sheet, F202; a wipe in
  progress; the published caution). The sheet and menu organisms record it through `Ui::close`
  and the last layer drawn wins, so the top one's is `FrameOut::close`. The runtime sends Back,
  Escape and the mouse's back button as that press, takes them for a held layer, and gives them to
  `Root::input` only when no layer recorded one; a refusal kept goes with them as before (§12.6.2).
  With no layer up, the page's way back that the top app bar drew (`Ui::back`, `FrameOut::back`)
  takes them first, so Back, Escape, the mouse's back button and the chevron are one act.
  A search view (the codes' and a vault's list of items) records its close through the menu page
  template's `search_view`, on a compact window only. The products' own back stays for a page
  with no layer up.

#### 12.6.6 Loss, Left and reveals

- `Loss` is a name and the words its feature gives it (`Loss::new(name, |s| s.<string>)`, 03 §2.3;
  it is not `Worded`), so the fill's asking dialog and the Lock sheet word each flow's own loss and
  nothing matches a sentence; `Holds::asks_first` keeps every loss (`Losses`, each by its name, up
  to eight), not the first. A feature declares a loss a sealing Lock keeps (`kept_by_seal`, a
  vault's changes), and the Lock sheet leaves it out: it names a vault's changes only by its own
  seal and block lines (05 §1.1).
- `StepFlow::discard(&mut self)` is required; the runner calls it at a cancel and a Back that
  leaves, after `owes`, and it empties what was typed; at `Notice::Left` the runner only hides,
  and the flow keeps what it holds until a lock (03 A13).
- A reveal is the kernel's reveal part, `faraday_kernel::reveal::Reveal<K>`: its `press` mints a
  fresh gate for each ask (the part's slot in its low bits, its count of asks above them), its
  `answer` opens only for the ask out, and it hides at a step change, `Notice::Left`,
  `Notice::Hide` and a lock. `Notice::Hide` comes from a frame sheet over the page (Devices, New
  input, Power, Restart, Uninstall, the Lock sheet and its ask), the idle warning, a device that
  can capture the screen arriving, and a QR coming on the screen (F349): the QR sheet sends it
  before it comes up, and a reveal whose secret is drawn as a code (`Reveal::press_code`, a gate
  `Gate::coded` marks) has the device check send it before it answers, so the code is the only
  secret shown; the device check remembers a code it let through, and the next reveal of any
  secret sends the hide first, so a secret shown while a code is up takes the code off. The menu and the guide (sheet, pane or strip) send none, nor does a sheet a
  feature opens from its own secret (the Secret out sheet, a question about it): the secret is
  on show as the person left it once that goes. A hide keeps the ask out, because the Devices sheet the ask brings up
  hides the page under it and its answer must open the key after I understand; a lock and `forget`
  (at `Notice::Left` and wherever the feature resets or replaces what it shows) drop the ask, so a
  late answer opens nothing. It holds no secret value: the feature keeps or makes
  the value and lends it to the drawing only while its key is open. A feature holds one per secret
  it shows, takes the device check's answer as `Own::Reveal(reveal::Answer)`, whose gate it cannot
  read, never matches `Cleared` itself and makes no `Answer` (`Answer::cleared` is the composite's
  and the root's alone). It draws through `faraday_present::reveal::block` as
  the kit's `Block::Reveal` in one of two forms: `Masked`, DESIGN §4.10's Masked secret row (the
  box, the eye at its end), or `Button`, principle 8's Show and Hide button under the rows. Shut,
  each value is eight bullets, whatever its length.

#### 12.6.7 The field typing goes to, and the keyboard

This completes §7.1's reach order. A field declares its keys with its model: `keys: KeyFn<A>`
(`FieldModel`, `PassModel`, the word grid's `Cells`), made from the page's press variant
(`KeyFn::new(typing, Press::Key)`), which takes a `Typed` (the key and `KeyBy`, a hardware key or the
on-screen keyboard's) and becomes a `#[withheld]` message (V6), lifted like every press. Every
`KeyFn`, `KeyFn::root(typing)` included, declares what the field takes (`Typing::Private`, or
`Typing::Public` naming the public thing: a search, a name, a label, an address, a path, a number
or a message), with no constructor and no default without it; the frame lists the secret ones
drawn (`FrameOut::secret_typed`), and with a stick in the runtime gives them no key (06's gate
row). It also
names the field's `KeyKind` (text, words, hex, path, address, a codex32 string with `?` or without, text whose keyboard waits for a press, and the four lists typed on a keyboard of their own: kana, jamo, pinyin, 注音), the keys of its keyboard that lead somewhere (`KeyFn::live`, a key mask: the rest are dimmed and send no press) and whether the field takes Tab in this frame
(`KeyFn::tab`: a words field whose letters can become one word only; the lists typed on a
keyboard of their own, the non-Latin ones, have no Tab key and take a whole word by themselves,
so Tab finishes a word on a Latin list alone). `KeyFn::root(typing)` declares
no route: a page not yet on it, whose keys still reach `Root::input`. A field whose owner keeps
its caret (the text-field part, the passphrase field part) also names the press that places it (`KeyFn::placed`, from a
`Place`): the frame keeps the edges each such field drew its characters at
(`FrameOut::placing`), and a press on the field sends the field's own press and then that one,
with the place between the two characters nearest where it landed, worked out from the last
frame (`FrameOut::place_at`), never while drawing. A second press on the same field within
450 ms of one that placed its caret is a double press (`Place::double`), and a third starts
again. A drag that goes down on such a field places the caret where it began, sends the field's
own press first, and then hands the field each place it is dragged to as `Place::drag`
(`FrameOut::drag_at`), so the selection runs from where the drag began; a drag on any other
control pans. The caret's blink is the runtime's alone (`Ui::caret_on`); a field's owner keeps
none.

The field typing goes to is in the top layer alone: a sheet, a dialog or the idle warning clears
the fields under it with its hits (`Ui::clear_hits`), so a covered field takes no key, and the
focus comes back to it when the sheet is put away. It is the field the focus ring
(`Pointer::focused`) is on while its press is among the frame's Tab-reachable hits; else (the
ring on no field, or on one scrolled out of reach) the field the page draws focused. One function
decides it, `faraday_atoms::typing_field`, for every use: the real keyboard's route (the
runtime, on the last frame), the on-screen keyboard's keys (the screen template, through
`Ui::typing_field`), its kind (the runtime lends the last frame's) and the field a tapped key
goes to. Where that field is not the one the page has focused, the field's own press goes before
the key, typed or tapped on a drawn key (`FrameOut::keyboard`), so the keys follow the ring; a
tap on a drawn key never moves the ring, and a field touched takes the typing from the ring. Where
a key, typed or tapped, takes the page on to another field (Enter in the first of two passphrase
boxes), the ring on the field it was typed in goes on with it, so the ring, the caret and the
typing are on one field. An update moves the focus with `Fx::View(ViewOrder::Focus(anchor))`.

A key goes, in order:

1. Escape: the top layer's `close` (V29); else, while a field typing goes to is focused, the
   focus leaves it; else the page's way back where the top app bar drew one (`FrameOut::back`);
   else `Root::input`'s Back. Built: the field left is the runtime's to name (`Pointer::left`),
   never the page's: the page keeps what it holds and its own focus, the field is drawn
   unfocused (`Ui::live_focus`, `Ui::typed` and `Ui::typing_here` read it, so no caret, no
   focused edge and no on-screen keyboard) and takes no key (`typing_field` skips it), and a
   press, Tab or a `ViewOrder::Focus` reaches it again; the next Escape finds no field and is
   the page's way back. The key goes to no field's route, so a page's own Escape arm in a
   routed field is never called. Back and the mouse's back button are not step 1: they skip
   the field and leave the page.
2. Enter or Space on a focused control that is not a field: its press; Up and Down in an open
   menu: its rows.
3. A character, Backspace, Delete, Left, Right, Home, End, Up and Down in a field of several
   lines, Enter where the field has one action, Tab where the field takes it now (a word
   finished), select all, paste: the `keys` of the field typing goes to. Up and Down, and with
   Shift held each key that moves the caret, are the press that puts the caret there
   (`FrameOut::step_at`, as a press or a drag in the field is `KeyFn::placed`'s): only the frame
   knows where it drew the characters.
4. Tab and Shift+Tab: the focus moves along `reach` (§7.1), on from the ring's control or from
   the field drawn focused (a passphrase's eye, then its repeat box); a control drawn twice with
   one press (the eye of both boxes) is in the walk once.
5. Any other key: `Root::input` (the frame's keys).

- **Rule V30.** No feature, composite or area routes keys by page or step: the root sends a key
  to the focused field, and the field's `keys` names the press, one press per field. Held by
  `lint-layers`' ratchet (`tools/lint-layers-v30.json`, counts only fall): each `KeyFn::root()`
  in an app crate is a field off the route. A passphrase's model takes its route
  (`pass_model_keyed`): there is none without.
  What a page types with no field drawn (Add randomness's coins and cards, a key made on Make a wallet's card, the codex32 worksheet's
  entry, the dice entry's number of rolls) still comes through `Root::input`, by page.
  Scan's read card declares none (`KeyFn::root()`) and needs none: its masked field shows what was
  read and takes no typing.
  **Open:** the word list's search, whose sheet takes every key.
- **Rule K20.** The on-screen keyboard is drawn by the screen template alone. On the one-column
  layouts it rises while the focus is on a field that takes typing, and on a press on a bar that
  takes typing with no field to focus; on the wide layout only from the bar's keyboard button,
  whose state the frame keeps. It is put away by its button or by leaving the page, and a page left
  puts Shift off and the letters back. The one-column layouts carry the button too, as a bar tool
  while typing goes somewhere, a ⋮ row (Show keyboard, Hide keyboard) where the bar has no room:
  hidden there, it stays down until a field is pressed, Show keyboard is, or the page is left. A
  path's keyboard that is never asked for (`KeyKind::PathByHand`, Explore's path box) comes up by
  the button alone, and that of a field on a page with more to press that it would cover
  (`KeyKind::TextOnPress`: Set the time, Core wallet's passphrase, Add a key's passphrase, the codex32 identifier, rolls
  beside the dice faces; `KeyKind::HexOnPress`: a paperkey's first line until a digit is typed) by a press on the field or the button. A letter typed with Shift on turns it off
  (`Keys::press`): the keyboard sends its own press after the field's (`Ui::keyboard_follows`);
  the address keyboard's Shift, which is base58, stays on. Its keys are
  the `keys` of the field typing goes to (the ring's field before the one drawn focused), its
  kind (path, address, passphrase, the words of each list) that field's, dimmed by the field's live keys, and the page has the room that kind leaves
  (the runtime lends the last frame's `KeyKind`). While it is drawn, the field it types into is
  kept in view: when it rises, when that field changes and when the field grows or moves in its
  page, the runtime glides the region the field was drawn in (`FrameOut::focus_at`) only as far
  as brings the field, with its label, within the region's view, `KEYBOARD_CLEAR` clear of its
  top and foot (`FocusAt::follow_by`); on the wide layout, where the keyboard stands over the
  page's foot, the view ends at the keyboard's top (`FrameOut::keyboard_top`) and a region
  whose view runs under it scrolls that much further; a scroll the person makes after is not
  undone until a press puts the caret in the field again (DESIGN §4's keyboard). It is not drawn over a sheet with no field of
  its own; under a dialog with a field of its own (on the small panel too, where it takes the foot)
  the dialog stands in the room above it (`Ui::above_keyboard`), its actions within reach. No key of a field's keyboard shows or hides it; Shift, the symbol layer
  and the small panel's Show and Hide are the product's, each product's app keeping them in the device composite's `Osk`. Built for the device product and Faraday Demo, in the Starter too: the screen
  template adds the bar's keyboard button to the tools while typing goes somewhere (on the small
  panel its press is Show or Hide, and its ⋮ row says which), and on the wide layout draws it again
  in the top row over a
  sheet with a field of its own, left of the window's close, where the scrim covers the bar (Change
  passphrase's dialog); a lock puts the keyboard away too, and the field typing goes to is kept above it as on the small panel.
  Held by `lint-layers` (the keyboard organism drawn outside the screen template) and product tests that
  type on the Pi's panel by drawn keys, after Tab as well, and see the field typed into above
  the keyboard.

#### 12.6.8 Holds

- **Rule V31.** A press that must be held (DESIGN §2 principle 7's acts: signing from a vault,
  deleting, writing a secret without encryption, adding a wallet of several keys, a high fee, the
  Starter's erase) is marked `#[held]` on its variant of the page's press type, as `#[hides]`
  is (V24). The runtime sends a held press only when a hold completes and drops one that came from
  a tap or a key: no key sets off a hold, and a hold is not in the Tab order. Held by
  `#[derive(Pressed)]` (`Pressed::held`), the runtime and a runtime test. A step flow's onward act
  is the container's one `FlowPress::Forward`, so a step declares it held through
  `ShowFlow::onward_held` (§12.6.1) and the container draws it as the hold atom's control, which
  the runtime treats as any hold (`FrameOut::holds`).
- A hold shows no secret; its eye does.

#### 12.6.9 Lists and Your choices with nothing in them

- **Rule K21.** The content organism's list block takes a required `empty`: the line and the ways
  that start the list (DESIGN §4.14), so no list builds without one. Your choices with no step
  finished and no default stays empty, with no line (owner, 2026-12-02: labels, not prose); a
  default's row is there from the start (F351). Held by the type.

#### 12.6.10 A step's pick

A step that asks the person to choose something loaded (a key, a wallet, a held file) is a pick:
Your choices lists the items in the flow (the session pane organism draws the rows), never the
flow, and the list stands under the choices already made (F351). This is `main`'s `Decl` and `Take`
(`screens/session_pane/pick.rs`) and its `lint-components` rule `pick-own-rows`, carried; none of
`main`'s rules of the pick is dropped. The types are in §5; the rows' look is `docs/SESSION-PANE.md`
§4.

- **Rule V32.** A flow declares a step's pick and never builds it: `ShowFlow::pick` gives a
  `PickDecl`, and the fill builds the template's `Pick` from it and `View::session`. Held by the
  types (`PickDecl` and `PickTake` name no row type and have no order field; `Pick::new` and the
  session pane organism's `PickRow` and `PickGroup` constructors are in `disallowed-methods`
  outside the fill, as `FlowModel::new` is, since the kit cannot name the presentation kernel to
  make them private to it) and by `lint-layers` K8 rule d (01 K8), which counts a flow that
  iterates the session's keys, wallets or held files.

The rules of the pick, each with its holder:

- **One order, the pane's.** The groups stand Keys, Wallets, Files, then the ways in, under
  "Other ways in" while anything is listed and "Ways in" when nothing is; an empty group is left
  out, unless the declaration gives words for none (`PickDecl::none`), when it stands under its
  heading with those words in its rows' place (`PickGroup::empty`, drawn by `draw_pick`; Collect's
  "No cosigner's copy in Files") and counts as nothing listed. In a pick of a flow begun from Check the order is Check's: Files, Keys, Wallets, then the
  ways in (inventory `features/session-pane.md`). A flow cannot set or change the order. Held by
  `PickDecl`, which has no order field; the fill learns where the flow was begun from `Nav`'s
  record (06 §4.3), never from the flow (Questions).
- **The flow declares; the pane builds the rows.** A step gives its question, the kinds it takes
  (`keys`, `wallets`, `files`), for each item the fill hands it (its handle and its view) a
  `PickTake` or nothing (nothing:
  the item is not listed), and its ways in. A take says chosen (or ticked), the press, a refusal
  with its reason (the row stays, dimmed, the reason as its line, `Offered::No`, so no press by
  pointer or keyboard), optionally the flow's own second line, `several` (a checkbox; Restore's
  share files, `features/restore-wallet.md`) and `opens` (a chevron, chooses nothing; Spend from a
  backup's wallets, `features/spend-backup.md`); a take both `opens` and `several` is drawn as
  opens. A press the gate refuses is `Refused` and answered with its note (V11). A key with
  several rows is several takes for one item, each with its own head from `PickTake::head`
  naming the row and the key, its line the pane's key line (Lightning's two nodes of one key,
  "LDK node · {key}" and "Core Lightning node · {key}", `features/tools.md`, as `main`'s
  `keys_many`). A key of a kind held outside
  the session's keys (`apart`: the aezeed Convert reads, `features/convert.md`) stands last among
  the keys. Held by the fill doing the iterating: the flow is handed one item at a time and never
  the list, and K8 rule d counts a flow that walks the list itself.
- **The flow names no row type.** A row's icon, its head (a key's fingerprint, or a take's own head where one key has
  several rows; a wallet's name; a file's name), its line (the pane's key line: name, passphrase mark, codex32 mark, the wallet
  that uses it), its radio, checkbox or chevron and its dimming are the session pane organism's
  (`PickRow` taking an `Offered`, `PickGroup`, `draw_pick`). The ways in are the ways-in part's
  model for the opener the step names, drawn by the ways-in organism; no way-in row is built by
  hand. Held by `PickTake`, which has no icon, head or row kind, by the constructors in
  `disallowed-methods` (V32), and by `lint-layers` K9 rule c (a `WaysInModel` filled outside the
  part).
- **Where it stands (F351).** Where the flow's pair stands, the pick is part of Your choices at the
  left: its groups stand below the rows of the choices already made, the pane scrolling within
  itself where the list is long, and the step on the right asks the same question's other answers
  and keeps the step's way on (§12.6.1). Your choices is never replaced by the pick; once the choice
  is made the list goes and the answer is a row like any other. On a window too narrow for the pair, the step-flow
  template draws the same groups in the step's card, before the card's own blocks, from the same
  `Pick`. In neither case does the flow draw them. Held by `with_pick`, the one way a pick reaches
  the template, and by the template alone choosing pane or card (V9).

**One question a step (F351).** A step asks one thing, a choice or an entry; a step's card holds that
question's answers, its Continue where it has one, and nothing already answered, no default's
control and no second question. Each answer is a row of Your choices; a flow inside a flow is more
steps of the same flow, its rows under the slot they fill, a made key's rows folded to one line. A
flow declares them as steps and answers (`StepFlow::steps`, `answer`) and the fill places them: a
card that stacks two questions is a flow that has not yet split its step (`docs/FLOW-CONTAINER.md`
§8.1 lists each flow's). Held by review and by the types as they are built: a step's `Answer` is
`Public` and one value.

**Decision: the flow declares a step's pick and the fill builds its rows from `View::session`;
the template's `Pick` holds the session pane organism's groups, not plain rows.** Reason: with a
`Pick` of ready rows and nothing to declare, the flows that ask for a key, a wallet or a file
(Make a new wallet, Convert, Lightning, Spend from a backup, BIP-85, Vanity, Silent payments,
Sign a message, Decode, Krux) each list the session's items in their own card, each a little
differently; `main`'s `Decl` and `Take` held this, and BIP-85's use of them is
`features/child-keys.md`. Turned down: a `Pick` of `RowModel`s each flow fills, which lets a flow
get the order, the head or the dimming wrong; a list of item handles the flow builds, which makes
the flow iterate the session to build it.

## 13. Drawing stays free of costly work

The rule, from the inventory's settling of `main`'s writes while drawing (inventory
`features/drawing-compute.md`): draw reads a `ScreenModel`; layout measures return as messages
or stay in the motion store (§7); work goes through the compute path, its result kept by its
inputs.

```rust
/// In the kernel (`cx`): a costly value kept on a state by the inputs it came from.
/// Public, so a state field of it is marked `#[lock(public)]`.
#[derive(Public)]
pub struct Derived<K: Public + Eq, V: Public> { key: Option<K>, value: Option<V> }
impl<K: Public + Eq, V: Public> Derived<K, V> {
    pub fn get(&self, key: &K) -> Option<&V>;   // present reads; None when missing or stale
    pub fn put(&mut self, key: K, value: V);    // update: worked out with cx's Compute, or a job's answer
}
```

- **Rule V22.** Costly work (anything that takes `Compute`) runs only in `update` with `Ctx`'s
  token or in a job, and its result is state, kept by the inputs it was worked out from. `present`
  reads the kept value and, where it is missing or stale, shows the step as busy; it never works
  it out. A feature works it out when its inputs change: the press that changes them, the
  `Notice` that says a shared input changed (03 §2.4), or the answer of the job that made it; it
  then `put`s it. A derivation from a key is a `faraday-keys` public derivation over
  `view.session.keys()` in `update`, so the key's handle is the key and no key material is.
  Held by V2 (no `Compute` in `present`) and `costs-lint`.
- **Built:** `Derived` keeps one value under one key (`put` replaces it, `get` answers only the key it was put under); the key carries what the work reads, or the session's `Edits` count where a notice follows every change of it. `Derived::at_lock` empties it, but a field marked `#[lock(public)]` is left alone by the derive (03 §2.3 A11), so in the app what clears it at a lock is the scope's states being dropped and the rebuilt feature starting with none. `faraday-silent` keeps its page's work in it.
- A costly secret on show (Explore's xprv or WIF) is never `Derived`, whose bounds refuse it: it
  lives in a `#[lock(shown)]` wiping field of the feature's state, worked out on the press that
  shows it and wiped by `hide`.
- **Rule V23.** Kit layout arithmetic (measuring, wrapping, fitting text, placing panes) is drawing
  work, not costly work: it takes no token, is bounded by what the model holds, and is held by the
  frame's time on the Pi (16.7 ms) and by the timing of a late-flow frame (08 §3.3). The canvas
  caches a text's line breaks keyed by (a hash of the text, the wrap basis), holding line offsets
  only, and never caches the lines of a `Shown::secret` text; nothing of it is kept in state.

How `main`'s cases land (inventory file in brackets):

- **Explore** (`address-check-explore.md`): the public reading (xpub, script, address at the path)
  and the address list are `Derived` on Explore's state, keyed by the key's handle, path, script,
  network and the session's `Edits`, and by the account and the count derived; worked out on the
  press and on `Notice::Shared`. A private key it shows is the wiping field above.
- **Silent payments** (`silent-payments.md`): what the page shows of its key (two derivations, an
  address and the DNS record made of it) is `Derived`, keyed by the key's handle, label, wallet,
  record, the loaded keys, whether the key waits for its backup, the network and the typed DNS
  name and domain.
- **Restore** (`restore-wallet.md`): the pool of shares and its merge are `Derived` by the chosen
  shares, the session's and the vaults' `Edits`.
- **`public_qr`** (`public-files.md`, `scanner-qr.md`): each public file's codes are `Derived` by
  the file's SHA-256, put when the file is made.
- **Spend from backup** (`spend-backup.md`), which `main` recomputes every frame with no token and
  no cache, and which `next` must not repeat: the session reads each Inbox file once, when it comes
  in (a key file read with its BIP 129 signature checked, a share file parsed), and keeps the
  result with the file, keyed by its SHA-256 (`main`'s `docs/SPEED.md` §10, "what the Inbox gives
  is kept with the Inbox"). The person's text of a file is kept only for a file of a kind that
  holds no secret, and is never in `FileView`. Spend from backup reads the result through
  `session::Read::inbox()`'s `FileView` (03 §7.2), merges the shares in its `update` on
  `Notice::Shared(FileCame)` and `FileGone` into a `Derived` keyed by the session's and the vaults'
  `Edits` and its chosen shares, and counts each wallet's keys toward its quorum in a memo (§6).
- Receive addresses stay kept on the wallet by the session, as on `main`; the shown line is a
  lookup.

## 14. What holds each rule

| Rule | What it says, short | Held by |
|---|---|---|
| V5 | present then draw, once a frame; the model never outlives it | `Root::frame`; the compiler (`'s`) |
| V6 | presses are their own type; typed input is withheld | `Pressed`; the `Message` derive; `lint-secrets` |
| V7 | no re-export of the wording | `lint-layers` |
| V8 | an update forms no text | `Show` and `Worded::words(&Show)`; `disallowed-methods` on `Show::new`; the module rule |
| V9, V10 | no geometry in a model; the size class only by `present`'s choice of content | the kit's model types; `lint-layers` |
| V11 | a control's enabled state from the one gate | `Offered`; update tests |
| V12 | every flow's model filled once | the blanket impls; `lint-layers`; `disallowed-methods` on `FlowModel::new`; K8 |
| V13, V14 | a memo key holds every input; entries and inputs Public, no `Compute` | the refill check inside `Memo::get`; the bounds; `lint-leak-reveals` |
| V15 to V17 | layout facts to the next frame or as messages; no coordinate; settle in one frame; an anchor declared once, one scope to one crate | the signatures; `Laid`; the runtime; a runtime test; `lint-layers` (ANCH) |
| V18 | one-shot and timed changes outside drawing | `Fx::View`; the runtime's clock |
| V19, K12 | no kept copy of a frame that shows a secret but a fade's source, emptied when its fade ends; secret text is marked | `FrameOut::secret`; `Shown`'s constructors; `lint-leak-reveals` |
| V20, V21 | drawn text wiped after paint; the ink record only for tours | the canvas's wiping types; the runtime; `disallowed-methods` on `Runtime::record_ink` |
| V22, V23 | costly work in update or a job, kept by inputs; layout arithmetic is drawing | V2; `costs-lint`; `Derived`'s bounds; timings |
| K9 to K11 | the motion store: numbers only, keyed by anchor, bounded | `Motion`; the kit's signatures; a runtime test |
| V24, K16 | hiding presses marked; kept images the runtime's, flagged | `#[derive(Pressed)]`; `Mark::Hides` in `Seen::marks`; the runtime; the screens check (07 §5.3) |
| K13, K15 | sheets are features' pages; pages draw controls only as models | K3; K6; K7 |
| K14 | Material 3 in Faraday's look | `lint-tokens`; review |
| K19 | every behaviour many screens share has one owner, and a page does not build it | each row's holder in §12.6 |
| V25 | a step says its way on; a card holds no Forward, Back or Cancel | the compiler (`onward` required, `CardPress`); `lint-layers`; product walks |
| V26 | a refused press's reason at the foot of its layer until the next press | `Fx::Refused`; the content organism's types; update tests |
| V27 | busy lines only from the fill and the frame | the type; `disallowed-methods` on `BusyModel` |
| V28 | a press not wired is not drawn | `lint-layers` (`Route::Drop`); `kernel::wired`; product walks |
| V29 | Back and Escape close the top layer first | the models' constructors; the screens check (07 §5.3) |
| V30, K20 | keys go to the focused field of the top layer; the keyboard is the screen template's | `lint-layers` (the V30 ratchet); product tests |
| V31 | a held press only from a completed hold | `#[derive(Pressed)]`; the runtime; a runtime test |
| K21 | every list has its empty state | the type |
| V32 | a flow declares a step's pick; the fill builds its rows in the pane's order | `PickDecl` and `PickTake`; `disallowed-methods` on `Pick::new` and the pick rows' constructors; `lint-layers` K8 rule d |
| K22 | a screen declares; templates place and fill; components draw | the models' types (no closure in a template's model); `Page` with no `draw` (§2); each row's holder in §12.6; `lint-layers`' checks from `main`'s `lint-components` (01 K8) |
| K17 | the ⋮ at the bar's end; tools go into its menu by `goes` where they do not fit | the model's types; kit tests of the top app bar |
| K18 | the open ⋮ menu is the lowest sheet, drawn by the screen template as a sheet | the screen template's tests; the screens check (07 §5.3) |

## Questions for later sections

- Section 07: the tests this section names: the runtime's laid-facts settling (V17), the memo's
  refill check inside `Memo::get` (V13) run by the update tests that present and by the tours,
  and the runtime test that Back lands where the person was (K11).
- Section 07: the tests §12.6 names: a product test per step flow that walks it to its end by
  drawn presses at both sizes (V25, V28), a runtime test that a held press from a tap or a key is
  dropped (V31), the screens check seeing a sheet go at Back while the page stays (V29), and a
  product test that types on the Pi's panel by drawn keys (K20).
- Section 06 (§4.3): how the fill learns that the flow on show was begun from Check, for the
  pick's order (§12.6.10): `Nav`'s record of where a flow was begun reaches the fill through the
  product frame (a read on `Show` the frame sets, or a field of `View`); the flow never carries it.
