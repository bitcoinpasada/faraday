use faraday_add_key::AddKey;
use faraday_bip85::Bip85;
use faraday_codex_shares::{CodexShares, Msg as Sheet, Press as SheetPress};
use faraday_convert::Convert;
use faraday_kernel::{
    Carried, Ctx, Effects, Feature, FlowMsg, Gate, Message, Notice, Public, Route, Tool, View,
    route,
};
use faraday_keygen::KeyGen;
use faraday_krux::Krux;
use faraday_port::event::Key;
use faraday_randomness::Randomness;
use faraday_secure_boot::SecureBoot;
use faraday_text::secret::SecretText;
use faraday_vanity::Vanity;

use crate::state::{Reopens, built};
use crate::{Ask, Asker, Keys, Msg, Out, Page, State};

/// Why a message is refused before `update` sees it: the child's own refusal.
#[derive(Public)]
pub enum Refusal {
    /// A refusal from the key gen page.
    KeyGen(<KeyGen as Feature>::Refusal),
    /// A refusal from the randomness page.
    Randomness(<Randomness as Feature>::Refusal),
    /// A refusal from the codex shares page.
    CodexShares(<CodexShares as Feature>::Refusal),
    /// A refusal from the add key page.
    AddKey(<AddKey as Feature>::Refusal),
    /// A refusal from the krux page.
    Krux(<Krux as Feature>::Refusal),
    /// The file asked for is no Krux code.
    NoKruxCode,
    /// A refusal from the bip85 page.
    Bip85(<Bip85 as Feature>::Refusal),
    /// A refusal from the convert page.
    Convert(<Convert as Feature>::Refusal),
    /// A refusal from the vanity page.
    Vanity(<Vanity as Feature>::Refusal),
    /// A refusal from the secure boot page.
    SecureBoot(<SecureBoot as Feature>::Refusal),
}

/// What a child that is built does; a child that is not built does nothing.
fn when<M: Message, O: Message>(built: bool, fx: impl FnOnce() -> Effects<M, O>) -> Effects<M, O> {
    if built { fx() } else { Effects::none() }
}

impl Feature for Keys {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::start(carried, cx), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            // The bar's way back is New key's flow's: over the codex32 worksheet it goes a card
            // back, and from the worksheet's first card back to New key's Start, whose card the
            // worksheet's are the next of (`main`'s New key).
            Msg::KeyGen(faraday_kernel::FlowMsg::Back)
                if built::CODEX_SHARES && state.codex_shares.card_before().is_some() =>
            {
                Self::update(state, Msg::sheet_back(), cx)
            }
            // From the worksheet's first card Back is the person's discard of the worksheet
            // (A13), which a page left otherwise keeps; New key's Start shows again.
            Msg::KeyGen(faraday_kernel::FlowMsg::Back)
                if built::CODEX_SHARES && state.codex_shares.open() =>
            {
                Self::update(state, Msg::SheetDiscard, cx)
            }
            // New key asked first: Discard drops the entries and opens New key as it was asked
            // for; Keep leaves New key as it was.
            Msg::KeyGen(FlowMsg::CancelSure) if built::KEYGEN && state.reopens.is_some() => {
                let out = match state.reopens.take() {
                    Some(Reopens::Shares) => keygen_shares_out,
                    Some(Reopens::Codex32Slot | Reopens::Codex32 | Reopens::Given(..)) | None => {
                        keygen_reopen_out
                    }
                };
                route::<KeyGen>(&mut state.keygen, FlowMsg::CancelSure, cx).lift(Msg::KeyGen, out)
            }
            Msg::KeyGen(m @ FlowMsg::CancelNot) => {
                state.reopens = None;
                when(built::KEYGEN, || {
                    route::<KeyGen>(&mut state.keygen, m, cx).lift(Msg::KeyGen, keygen_out)
                })
            }
            Msg::KeyGen(m) => when(built::KEYGEN, || {
                // Opened for a wallet's codex32 slot, its Make codex32 shares begins the worksheet
                // for the slot again.
                let out = if state.keygen.inner().codex32_slot() {
                    keygen_slot_out
                } else {
                    keygen_out
                };
                route::<KeyGen>(&mut state.keygen, m, cx).lift(Msg::KeyGen, out)
            }),
            Msg::Randomness(m) => when(built::RANDOMNESS, || {
                route::<Randomness>(&mut state.randomness, m, cx)
                    .lift(Msg::Randomness, randomness_out)
            }),
            // The worksheet asked first, for New key asked for another way: Discard drops its
            // entries and opens New key as it was asked for; Keep going, or Back, leaves it.
            Msg::CodexShares(m @ Sheet::Press(SheetPress::Discard))
                if built::CODEX_SHARES
                    && state.codex_shares.asking()
                    && state.reopens.is_some() =>
            {
                let again = match state.reopens.take() {
                    Some(Reopens::Shares) => Msg::NewShares,
                    Some(Reopens::Codex32) => Msg::NewCodex32,
                    // Add a key still holds the strings: they are handed over again.
                    Some(Reopens::Given(kind, n)) => {
                        Msg::AddKey(faraday_add_key::Msg::Making(kind, n))
                    }
                    Some(Reopens::Codex32Slot) | None => Msg::Codex32ForWallet,
                };
                route::<CodexShares>(&mut state.codex_shares, m, cx)
                    .lift(Msg::CodexShares, codex_shares_out)
                    .then(again)
            }
            Msg::CodexShares(m @ (Sheet::Press(SheetPress::Keep) | Sheet::Back | Sheet::Leave))
                if built::CODEX_SHARES && state.codex_shares.asking() =>
            {
                state.reopens = None;
                route::<CodexShares>(&mut state.codex_shares, m, cx)
                    .lift(Msg::CodexShares, codex_shares_out)
            }
            Msg::CodexShares(m) => when(built::CODEX_SHARES, || {
                // Begun for a wallet, what the worksheet ends with goes back to the wallet.
                let out = codex_outs(state);
                route::<CodexShares>(&mut state.codex_shares, m, cx).lift(Msg::CodexShares, out)
            }),
            Msg::AddKey(m) => when(built::ADD_KEY, || {
                // Begun for Restore's slot, the key added goes back to the slot.
                let out = add_key_outs(state);
                route::<AddKey>(&mut state.add_key, m, cx).lift(Msg::AddKey, out)
            }),
            Msg::Krux(m) => when(built::KRUX, || {
                let fx = route::<Krux>(&mut state.krux, m, cx).lift(Msg::Krux, krux_out);
                fx.and(krux_dice_settled(state, cx))
            }),
            Msg::KruxDice(m) => {
                route::<Randomness>(&mut state.krux_dice, m, cx).lift(Msg::KruxDice, krux_dice_out)
            }
            Msg::KruxSheet(m) => {
                let file = matches!(&m, FlowMsg::Own(faraday_krux::Own::Taken { .. }));
                let fx = route::<Krux>(&mut state.krux_sheet, m, cx)
                    .lift(Msg::KruxSheet, krux_sheet_out);
                if file && faraday_krux::no_code(&state.krux_sheet) {
                    return fx.note(Refusal::NoKruxCode);
                }
                fx
            }
            Msg::KruxHeld(seed) => Effects::none().out(match state.krux_for {
                crate::KruxFor::SeedCard => match seed.source {
                    faraday_seeds::Source::Words(words) => Out::CardSeed(words),
                    faraday_seeds::Source::Loaded(_) => return Effects::none(),
                },
                crate::KruxFor::Intake => Out::IntakeSeed(seed),
                crate::KruxFor::Slot(slot) => Out::SlotSeed(slot, seed),
                crate::KruxFor::AddKey => Out::EntryOpened(seed),
                crate::KruxFor::Wallet(wallet) => Out::WalletSeed(wallet, seed),
                crate::KruxFor::SeedSheet => Out::Seed(seed),
            }),
            // The seed the note is the passphrase of is read next, by Add a key's Scan a SeedQR
            // (`main`'s `kef_use_as_passphrase`). What the code was read for is kept: Add a key as
            // it was begun, or a key slot; from any other page Add a key opens for itself.
            Msg::KruxCarried { sheet, note } => {
                let opened = match state.krux_for {
                    crate::KruxFor::AddKey if sheet => Effects::none(),
                    crate::KruxFor::Slot(slot) if sheet => {
                        let begun = faraday_add_key::Begin {
                            back: faraday_add_key::Back::CreateSlot(slot),
                            ..faraday_add_key::Begin::add_a_key()
                        };
                        Self::update(state, Msg::ForSlot(begun, None), cx)
                    }
                    _ => Self::update(state, Msg::AddKeyForTool, cx),
                };
                let scan = Msg::AddKey(faraday_add_key::Msg::Press(faraday_add_key::Press::Scan));
                Effects::none()
                    .out(Out::Carry(note))
                    .and(opened)
                    .and(Self::update(state, scan, cx))
            }
            Msg::KruxContents(code) => {
                Effects::none().out(Out::KruxContents(Some(state.krux_for), code))
            }
            Msg::KruxHanded(sheet, why) => {
                let said = FlowMsg::Own(faraday_krux::Own::Handed(why));
                if sheet {
                    route::<Krux>(&mut state.krux_sheet, said, cx)
                        .lift(Msg::KruxSheet, krux_sheet_out)
                } else {
                    when(built::KRUX, || {
                        route::<Krux>(&mut state.krux, said, cx).lift(Msg::Krux, krux_out)
                    })
                }
            }
            Msg::OpenKrux(page, from) => {
                use faraday_kernel::KruxFrom as F;
                use faraday_krux::{Own, Press};
                state.krux_for = page;
                let own = match from {
                    F::Scan => Own::Press(Press::Scan),
                    F::File(id) => Own::Press(Press::File(id)),
                    F::Code(code) => Own::Code(code),
                };
                Self::update(state, Msg::KruxSheet(FlowMsg::Own(own)), cx)
            }
            Msg::Bip85(m) => when(built::BIP85, || {
                route::<Bip85>(&mut state.bip85, m, cx).lift(Msg::Bip85, bip85_out)
            }),
            Msg::Convert(m) => when(built::CONVERT, || {
                // The identifiers only this composite knows of, for the set a draw makes: ahead of
                // the messages that can make one, and of no other, as a flow's own message ends
                // the way forward again (03 §9), which these two end themselves.
                if matches!(m, FlowMsg::Own(_) | FlowMsg::Forward) {
                    let others = FlowMsg::Own(faraday_convert::Own::Others(
                        form_identifier(state)
                            .into_iter()
                            .chain(state.planned.iter().copied())
                            .collect(),
                    ));
                    // quiet: what is lent asks nothing.
                    let _ = route::<Convert>(&mut state.convert, others, cx);
                }
                route::<Convert>(&mut state.convert, m, cx).lift(Msg::Convert, convert_out)
            }),
            Msg::Vanity(m) => when(built::VANITY, || {
                route::<Vanity>(&mut state.vanity, m, cx).lift(Msg::Vanity, vanity_out)
            }),
            Msg::SecureBoot(m) => route::<SecureBoot>(&mut state.secure_boot, m, cx)
                .lift(Msg::SecureBoot, secure_boot_out),
            // The worksheet holds entries: it asks before they go, over New key's page, and its
            // Discard opens New key as asked for here (`main`'s `keygen_reopen_asks`).
            Msg::Codex32ForWallet | Msg::NewCodex32 | Msg::NewShares
                if built::CODEX_SHARES && state.codex_shares.holds_entries() =>
            {
                state.reopens = Some(match msg {
                    Msg::NewShares => Reopens::Shares,
                    Msg::NewCodex32 => Reopens::Codex32,
                    _ => Reopens::Codex32Slot,
                });
                state.codex_shares.keep();
                route::<CodexShares>(&mut state.codex_shares, Sheet::Leave, cx)
                    .lift(Msg::CodexShares, codex_shares_out)
                    .out(Out::Open(Page::KeyGen))
            }
            Msg::OpenCodex32 => when(built::CODEX_SHARES, || {
                let begin = codex_begin(state, cx);
                route::<CodexShares>(
                    &mut state.codex_shares,
                    faraday_codex_shares::Msg::Begin(begin),
                    cx,
                )
                .lift(Msg::CodexShares, codex_shares_out)
            }),
            // The Make codex32 shares tile: New key's page, with the worksheet over it.
            Msg::NewCodex32 => when(built::KEYGEN && built::CODEX_SHARES, || {
                let begin = codex_begin(state, cx);
                route::<CodexShares>(
                    &mut state.codex_shares,
                    faraday_codex_shares::Msg::Begin(begin),
                    cx,
                )
                .lift(Msg::CodexShares, codex_shares_out)
                .out(Out::Open(Page::KeyGen))
            }),
            // New key holds entries of its own (opened from Tools): its Cancel asks first, over
            // its page, and Discard opens it for the slot (`main`'s `keygen_reopen_asks`).
            Msg::Codex32ForWallet
                if built::KEYGEN
                    && !state.keygen.inner().codex32_slot()
                    && matches!(
                        faraday_kernel::StepFlow::cancel(state.keygen.inner()),
                        faraday_kernel::CancelOffer::Ask(_)
                    ) =>
            {
                state.reopens = Some(Reopens::Codex32Slot);
                route::<KeyGen>(&mut state.keygen, FlowMsg::Cancel, cx)
                    .lift(Msg::KeyGen, keygen_out)
                    .out(Out::Open(Page::KeyGen))
            }
            Msg::Codex32ForWallet => when(built::CODEX_SHARES, || {
                // New key under the cards is opened for the slot: its Start answered Make codex32
                // shares, the one way the Backup card leaves, beside the ways of adding a key
                // already held (`main`'s New key, F240).
                let slot = when(built::KEYGEN, || {
                    let own = FlowMsg::Own(faraday_keygen::Own::Codex32Slot(true));
                    route::<KeyGen>(&mut state.keygen, own, cx).lift(Msg::KeyGen, keygen_slot_out)
                });
                let begin = faraday_codex_shares::Begin {
                    shares_only: true,
                    for_wallet: true,
                    ..codex_begin(state, cx)
                };
                route::<CodexShares>(
                    &mut state.codex_shares,
                    faraday_codex_shares::Msg::Begin(begin),
                    cx,
                )
                .lift(Msg::CodexShares, codex_shares_out)
                .and(slot)
                .out(Out::Open(Page::KeyGen))
            }),
            // The same ask, for the tile that makes SLIP-39 shares.
            Msg::NewShares
                if built::KEYGEN
                    && matches!(
                        faraday_kernel::StepFlow::cancel(state.keygen.inner()),
                        faraday_kernel::CancelOffer::Ask(_)
                    ) =>
            {
                state.reopens = Some(Reopens::Shares);
                route::<KeyGen>(&mut state.keygen, FlowMsg::Cancel, cx)
                    .lift(Msg::KeyGen, keygen_out)
                    .out(Out::Open(Page::KeyGen))
            }
            Msg::NewShares => when(built::KEYGEN, || {
                // A codex32 worksheet with shares on it stands on New key's page until the person
                // is done with it or cancels it: the page opens there, and nothing of it is lost.
                if built::CODEX_SHARES && state.codex_shares.open() {
                    if faraday_kernel::AtLock::holds(&state.codex_shares).typed {
                        return Effects::none().out(Out::Open(Page::KeyGen));
                    }
                    state.codex_shares.discard();
                }
                let own = FlowMsg::Own(faraday_keygen::Own::Shares);
                route::<KeyGen>(&mut state.keygen, own, cx)
                    .lift(Msg::KeyGen, keygen_out)
                    .out(Out::Open(Page::KeyGen))
            }),
            Msg::Press(press) => Self::update(state, Msg::from(press), cx),
            Msg::Key(page, key) => typed(state, page, key, cx),
            Msg::Asked(Ask::Reveal(who, gate)) => {
                state.asked.ask_reveal(who, gate);
                Effects::none().out(Out::Reveal(gate))
            }
            Msg::Asked(Ask::Scan(who, scan)) => {
                state.asked.ask_scan(who);
                Effects::none().out(Out::Scan(scan))
            }
            // The Devices sheet went away without an answer (Cancel, Back, the Lock sheet).
            Msg::Dropped => {
                state.asked.dropped();
                Effects::none()
            }
            // An answer nobody waits for (a lock or a page left came between, or it is another
            // ask's gate) is dropped.
            Msg::Cleared(gate) => match state.asked.cleared(gate) {
                Some(who) => cleared(state, who, gate, cx),
                None => Effects::none(),
            },
            Msg::Scanned(text) => match state.asked.scanned() {
                Some(who) => scanned(state, who, text, cx),
                None => Effects::none(),
            },
            // Convert's Check my copy and a Krux code's scan take a code that is no text; to any
            // other child it is dropped, as the scan's text is where nobody asked.
            Msg::ScannedCode(code) => match state.asked.scanned() {
                Some(Asker::Krux) => {
                    let own = faraday_krux::Own::Code(code);
                    Self::update(state, Msg::Krux(FlowMsg::Own(own)), cx)
                }
                Some(Asker::KruxSheet) => {
                    let own = faraday_krux::Own::Code(code);
                    Self::update(state, Msg::KruxSheet(FlowMsg::Own(own)), cx)
                }
                Some(Asker::Convert) => when(built::CONVERT, || {
                    route::<Convert>(
                        &mut state.convert,
                        FlowMsg::Own(faraday_convert::Own::ScannedCode(code)),
                        cx,
                    )
                    .lift(Msg::Convert, convert_out)
                }),
                _ => Effects::none(),
            },
            Msg::RandomnessCamera(on) => {
                state.camera = on;
                Effects::none().out(Out::Camera(on))
            }
            Msg::CameraFact(fact) if state.camera => match faraday_randomness::Msg::camera(fact) {
                Some(m) => Self::update(state, Msg::Randomness(m), cx),
                None => Effects::none(),
            },
            Msg::CameraFact(_) => Effects::none(),
            // The area no longer holds the camera; Add randomness hears its camera is off.
            Msg::CameraTaken if state.camera => {
                state.camera = false;
                Self::update(state, Msg::Randomness(faraday_randomness::Msg::Taken), cx)
            }
            Msg::CameraTaken => Effects::none(),
            Msg::TypeWords => match state.asked.scanned() {
                Some(Asker::AddKey) => when(built::ADD_KEY, || {
                    // What Add a key was begun for is kept, as a form chosen by its press keeps it.
                    let msg = faraday_add_key::Msg::FormKept(faraday_forms::Form::Words.code());
                    let out = add_key_outs(state);
                    route::<AddKey>(&mut state.add_key, msg, cx).lift(Msg::AddKey, out)
                }),
                _ => Effects::none(),
            },
            // The area or Add a key's page was left: no ask waits, and each built child hears it,
            // and then a hide, the one place what a page left showed comes off the screen; what it
            // holds stays until a lock (03 A13). Another page left keeps Add a key's own asks.
            Msg::Left => {
                Self::notice(state, &Notice::Left, cx).and(Self::notice(state, &Notice::Hide, cx))
            }
            // The worksheet's ask is New key's page's own: it stays, and what it was asked for with
            // it, since Add a key is left for that page by the press that raised it.
            Msg::PageLeft(Page::Entry) => {
                state.asked.left();
                tell(state, &Notice::Left, cx, true).and(Self::notice(state, &Notice::Hide, cx))
            }
            Msg::PageLeft(page) => {
                // The worksheet's ask goes with its page, and what it was asked for with it.
                if page == Page::KeyGen && state.codex_shares.asking() {
                    state.codex_shares.keep();
                    state.reopens = None;
                }
                left_but_entry(state, cx).and(Self::notice(state, &Notice::Hide, cx))
            }
            // Back from the worksheet's first card: the person's discard (A13), asked about
            // where it holds entries.
            Msg::SheetDiscard => Self::update(state, Msg::CodexShares(Sheet::Leave), cx),
            Msg::OpenMakeXor => when(built::CONVERT, || {
                // What an earlier visit shows is hidden, then Seed XOR is chosen as a press on
                // its row would choose it.
                let left = <Convert as Feature>::notice(&mut state.convert, &Notice::Left, cx)
                    .lift(Msg::Convert, convert_out);
                let place = (0..=u8::MAX)
                    .find(|p| {
                        faraday_convert::Target::at(*p) == Some(faraday_convert::Target::SeedXor)
                    })
                    .unwrap_or_default();
                let chose = route::<Convert>(
                    &mut state.convert,
                    FlowMsg::Own(faraday_convert::Own::Press(faraday_convert::Press::To(
                        place,
                    ))),
                    cx,
                )
                .lift(Msg::Convert, convert_out);
                left.and(chose).out(Out::Open(Page::Convert))
            }),
            Msg::OpenConvert(key) => when(built::CONVERT, || {
                // What an earlier visit shows is hidden, then the key is chosen as a press on
                // its row would choose it.
                let left = <Convert as Feature>::notice(&mut state.convert, &Notice::Left, cx)
                    .lift(Msg::Convert, convert_out);
                let chose = route::<Convert>(
                    &mut state.convert,
                    FlowMsg::Own(faraday_convert::Own::Press(faraday_convert::Press::Key(
                        key,
                    ))),
                    cx,
                )
                .lift(Msg::Convert, convert_out);
                left.and(chose).out(Out::Open(Page::Convert))
            }),
            Msg::OpenOn(Tool::Convert, fp) => Self::update(
                state,
                Msg::OpenConvert(faraday_convert::Fingerprint(fp)),
                cx,
            ),
            Msg::OpenOn(Tool::Bip85, fp) => when(built::BIP85, || {
                let left = <Bip85 as Feature>::notice(&mut state.bip85, &Notice::Left, cx)
                    .lift(Msg::Bip85, bip85_out);
                let chose = route::<Bip85>(
                    &mut state.bip85,
                    FlowMsg::Own(faraday_bip85::Press::Pick(fp).into()),
                    cx,
                )
                .lift(Msg::Bip85, bip85_out);
                left.and(chose).out(Out::Open(Page::Bip85))
            }),
            Msg::OpenOn(Tool::Vanity, fp) => when(built::VANITY, || {
                let left = <Vanity as Feature>::notice(&mut state.vanity, &Notice::Left, cx)
                    .lift(Msg::Vanity, vanity_out);
                let chose = route::<Vanity>(
                    &mut state.vanity,
                    FlowMsg::Own(
                        faraday_vanity::Press::Key(faraday_convert::Fingerprint(fp)).into(),
                    ),
                    cx,
                )
                .lift(Msg::Vanity, vanity_out);
                left.and(chose).out(Out::Open(Page::Vanity))
            }),
            // A key's Krux code: the tool opens on Contents with that key the code is made of.
            Msg::OpenOn(Tool::KruxCode, fp) => when(built::KRUX, || {
                let session = cx.view.session;
                let Some(key) = session
                    .key_ids()
                    .into_iter()
                    .find(|id| session.key(*id).is_some_and(|k| k.fingerprint.0 == fp))
                else {
                    return Effects::none();
                };
                let left = <Krux as Feature>::notice(&mut state.krux, &Notice::Left, cx)
                    .lift(Msg::Krux, krux_out);
                let contents =
                    route::<Krux>(&mut state.krux, FlowMsg::Forward, cx).lift(Msg::Krux, krux_out);
                let source = faraday_krux::Source::Key(key, fp);
                let chose = route::<Krux>(
                    &mut state.krux,
                    FlowMsg::Own(faraday_krux::Own::Press(faraday_krux::Press::Source(
                        source,
                    ))),
                    cx,
                )
                .lift(Msg::Krux, krux_out);
                left.and(contents).and(chose).out(Out::Open(Page::KefTool))
            }),
            Msg::OpenOn(..) => Effects::none(),
            Msg::ForSlot(begun, form) => when(built::ADD_KEY, || {
                let _ = route::<AddKey>(&mut state.add_key, faraday_add_key::Msg::Begin(begun), cx);
                // A form chosen by its press keeps the slot's begin (`Msg::Form` would drop it).
                if let Some(code) = form {
                    let choose = faraday_add_key::Msg::FormKept(code);
                    let _ = route::<AddKey>(&mut state.add_key, choose, cx);
                }
                Effects::none().out(Out::Open(Page::Entry))
            }),
            Msg::ForSlotFile(begun, file) => when(built::ADD_KEY, || {
                let fx = Self::update(state, Msg::ForSlot(begun, None), cx);
                let file = Msg::AddKey(faraday_add_key::Msg::File(file));
                fx.and(Self::update(state, file, cx))
            }),
            Msg::AddFile(file) => {
                let begun = faraday_add_key::Begin::add_a_key();
                Self::update(state, Msg::ForSlotFile(begun, file), cx)
            }
            Msg::Brought(Some(added)) => {
                let out = if state.add_key.for_empty_slot() {
                    row_key_stands
                } else if state.add_key.goes_back() {
                    add_key_outs(state)
                } else {
                    key_stands
                };
                let msg = faraday_add_key::Msg::Brought(added);
                let fx = route::<AddKey>(&mut state.add_key, msg, cx).lift(Msg::AddKey, out);
                state.add_key.slot_gone();
                fx
            }
            Msg::Brought(None) | Msg::SlotGone => {
                state.add_key.slot_gone();
                Effects::none()
            }
            // The key stands picked on Child seeds, whose page is shown: over Add a key as it ends,
            // or already, where a stick's pull brought the person back to it.
            Msg::ChildTook(fp) => when(built::BIP85, || {
                let took = FlowMsg::Own(faraday_bip85::Own::Took(fp.0));
                route::<Bip85>(&mut state.bip85, took, cx)
                    .lift(Msg::Bip85, bip85_out)
                    .out(Out::Open(Page::Bip85))
            }),
            Msg::SpendPart(code, part) => when(built::ADD_KEY, || {
                let begun = faraday_add_key::Begin {
                    back: faraday_add_key::Back::SpendBackup,
                    ..faraday_add_key::Begin::add_a_key()
                };
                let fx = Self::update(state, Msg::ForSlot(begun, Some(code)), cx);
                let part = Msg::AddKey(faraday_add_key::Msg::Part(part));
                fx.and(Self::update(state, part, cx))
            }),
            Msg::SlotPart(slot, code, part) => when(built::ADD_KEY, || {
                let begun = faraday_add_key::Begin {
                    back: faraday_add_key::Back::CreateSlot(slot),
                    ..faraday_add_key::Begin::add_a_key()
                };
                let fx = Self::update(state, Msg::ForSlot(begun, Some(code)), cx);
                let part = Msg::AddKey(faraday_add_key::Msg::Part(part));
                fx.and(Self::update(state, part, cx))
            }),
            Msg::PartScanned(code, part) => {
                let part = Msg::AddKey(faraday_add_key::Msg::PartOf(code, part));
                scanned_key(state, part, cx)
            }
            Msg::SeedScanned(code) => {
                let seed = Msg::AddKey(faraday_add_key::Msg::SeedCode(code));
                scanned_key(state, seed, cx)
            }
            Msg::KruxScanned(code) => {
                let from = faraday_kernel::KruxFrom::Code(code);
                scanned_key(state, Msg::OpenKrux(crate::KruxFor::AddKey, from), cx)
            }
            Msg::Codex32ByHand { slot, n } => {
                let code = faraday_forms::Form::Codex32.code();
                let open = if slot {
                    Msg::SlotHeld(Some(code))
                } else {
                    Msg::OpenAddKey(code)
                };
                let fx = Self::update(state, open, cx);
                let rest = faraday_add_key::Msg::Making(faraday_add_key::More::Rest, n);
                // quiet: no string is in yet, so nothing goes on.
                let _ = route::<AddKey>(&mut state.add_key, rest, cx);
                fx
            }
            // The worksheet holds entries: it asks before they go, over New key's page, and its
            // Discard takes the strings from Add a key again.
            Msg::Codex32Given { kind, rest_n, .. }
                if built::CODEX_SHARES && state.codex_shares.holds_entries() =>
            {
                state.reopens = Some(Reopens::Given(kind, rest_n));
                state.codex_shares.keep();
                route::<CodexShares>(&mut state.codex_shares, Sheet::Leave, cx)
                    .lift(Msg::CodexShares, codex_shares_out)
                    .out(Out::Open(Page::KeyGen))
            }
            Msg::Codex32Given {
                kind,
                rest_n,
                strings,
                mark,
            } => when(built::KEYGEN && built::CODEX_SHARES, || {
                // Begun for Make a new wallet, what the worksheet loads goes back to its slot.
                let begin = faraday_codex_shares::Begin {
                    for_wallet: state.add_key.for_codex32_slot(),
                    ..codex_begin(state, cx)
                };
                let kind = match kind {
                    faraday_add_key::More::Rest => faraday_codex_shares::Given::Rest,
                    faraday_add_key::More::Share => faraday_codex_shares::Given::Add,
                };
                let given = Sheet::Given {
                    kind,
                    strings,
                    mark,
                    rest_n,
                    begin,
                };
                route::<CodexShares>(&mut state.codex_shares, given, cx)
                    .lift(Msg::CodexShares, codex_shares_out)
                    .out(Out::Open(Page::KeyGen))
            }),
            Msg::SlotHeld(form) => when(built::ADD_KEY, || {
                // The worksheet begun for the slot is closed: what it held is dropped.
                if built::CODEX_SHARES {
                    state.codex_shares.discard();
                }
                let begun = faraday_add_key::Begin {
                    back: faraday_add_key::Back::Create,
                    ..faraday_add_key::Begin::add_a_key()
                };
                // quiet: a begin asks nothing of the composite.
                let _ = route::<AddKey>(&mut state.add_key, faraday_add_key::Msg::Begin(begun), cx);
                // The form chosen keeps the begin (`Msg::Form` would drop it); Scan asks for the
                // camera as Add a key's own Scan does.
                let msg = match form {
                    Some(code) => faraday_add_key::Msg::FormKept(code),
                    None => faraday_add_key::Msg::Press(faraday_add_key::Press::Scan),
                };
                // Add a key's page opens first, so the camera Scan asks for comes up over it.
                Effects::none().out(Out::Open(Page::Entry)).and(
                    route::<AddKey>(&mut state.add_key, msg, cx).lift(Msg::AddKey, create_key_out),
                )
            }),
            Msg::ForSpend { wallet, form, part } => when(built::ADD_KEY, || {
                // The wallet may have been removed since the spend asked.
                let Some(w) = cx.view.session.wallet(wallet) else {
                    return Effects::none();
                };
                let begun = faraday_add_key::Begin::for_spend(wallet, &w.policy);
                // quiet: a begin asks nothing of the composite.
                let _ = route::<AddKey>(&mut state.add_key, faraday_add_key::Msg::Begin(begun), cx);
                // quiet: a form chosen asks nothing either.
                let _ =
                    route::<AddKey>(&mut state.add_key, faraday_add_key::Msg::FormKept(form), cx);
                let fx = Effects::none().out(Out::Open(Page::Entry));
                match part {
                    Some(text) => fx.and(
                        route::<AddKey>(
                            &mut state.add_key,
                            faraday_add_key::Msg::Scanned(text),
                            cx,
                        )
                        .lift(Msg::AddKey, add_key_out),
                    ),
                    None => fx,
                }
            }),
            // The worksheet that handed its flow over to the codex32 form is closed, and what it
            // held dropped; the form's own tile leaves a worksheet on New key's page as it is.
            Msg::OpenAddKey(code) => when(built::ADD_KEY, || {
                if built::CODEX_SHARES && code == faraday_forms::Form::Codex32.code() {
                    state.codex_shares.discard();
                }
                open_form(state, code, cx)
            }),
            // A Tools tile of a form: the key is for the session, as the SeedQR tile's is.
            Msg::OpenForm(code) => when(built::ADD_KEY, || {
                begin_for_itself(state, cx);
                open_form(state, code, cx)
            }),
            // The Scan a SeedQR tile: the words form, and its scan begun as its press begins it.
            // The key is for the session: what was begun for a slot or a spend and left is dropped.
            Msg::OpenSeedQr => when(built::ADD_KEY, || {
                begin_for_itself(state, cx);
                let _ = route::<AddKey>(
                    &mut state.add_key,
                    faraday_add_key::Msg::Form(faraday_forms::Form::Words.code()),
                    cx,
                );
                route::<AddKey>(
                    &mut state.add_key,
                    faraday_add_key::Msg::Press(faraday_add_key::Press::Scan),
                    cx,
                )
                .lift(Msg::AddKey, add_key_out)
                .out(Out::Open(Page::Entry))
            }),
            Msg::AddKeyOn(code) => when(built::ADD_KEY, || {
                let opened = Self::update(state, Msg::AddKeyForTool, cx);
                let form = Msg::AddKey(faraday_add_key::Msg::Form(code));
                opened.and(Self::update(state, form, cx))
            }),
            Msg::TypeString(string) => when(built::ADD_KEY, || {
                let begun = faraday_add_key::Begin::for_string(string);
                // quiet: a begin and a form chosen ask nothing of the composite.
                let _ = route::<AddKey>(&mut state.add_key, faraday_add_key::Msg::Begin(begun), cx);
                let form = faraday_add_key::Msg::FormKept(faraday_forms::Form::Codex32.code());
                let _ = route::<AddKey>(&mut state.add_key, form, cx);
                Effects::none().out(Out::Open(Page::Entry))
            }),
            Msg::AddKeyForTool => when(built::ADD_KEY, || {
                // What was typed for a slot or a spend stays with it only while it is what the
                // page is open for.
                begin_for_itself(state, cx);
                Effects::none().out(Out::Open(Page::Entry))
            }),
            Msg::AddKeySeed(code) => when(built::ADD_KEY, || {
                let afresh = faraday_add_key::Msg::Begin(faraday_add_key::Begin::add_a_key());
                // quiet: a begin asks nothing of the composite.
                let _ = route::<AddKey>(&mut state.add_key, afresh, cx);
                Effects::none().out(Out::Open(Page::Entry)).and(
                    route::<AddKey>(&mut state.add_key, faraday_add_key::Msg::SeedCode(code), cx)
                        .lift(Msg::AddKey, add_key_out),
                )
            }),
            // Add a key begins for the key Check a signer names, then its page opens: the page
            // the Result stands on is the one the key loaded goes back to.
            Msg::LoadFor { fingerprint, seed } => when(built::ADD_KEY, || {
                route::<AddKey>(
                    &mut state.add_key,
                    faraday_add_key::Msg::Begin(faraday_add_key::Begin::for_signer_check(
                        fingerprint,
                        seed,
                    )),
                    cx,
                )
                .lift(Msg::AddKey, add_key_out)
                .out(Out::Open(Page::Entry))
            }),
        }
    }

    /// Every notice goes to each child that is built, in order (03 A21).
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        if matches!(notice, Notice::Left) {
            state.asked.left();
            state.reopens = None;
            state.codex_shares.keep();
        }
        tell(state, notice, cx, true)
    }

    /// Each child that is built puts what it carries, in the order the composite holds them.
    fn carry(state: &mut State, into: &mut Carried) {
        if built::KEYGEN {
            <KeyGen as Feature>::carry(&mut state.keygen, into);
        }
        if built::RANDOMNESS {
            <Randomness as Feature>::carry(&mut state.randomness, into);
        }
        if built::CODEX_SHARES {
            <CodexShares as Feature>::carry(&mut state.codex_shares, into);
        }
        if built::ADD_KEY {
            <AddKey as Feature>::carry(&mut state.add_key, into);
        }
        if built::KRUX {
            <Krux as Feature>::carry(&mut state.krux, into);
        }
        <Krux as Feature>::carry(&mut state.krux_sheet, into);
        if built::BIP85 {
            <Bip85 as Feature>::carry(&mut state.bip85, into);
        }
        if built::CONVERT {
            <Convert as Feature>::carry(&mut state.convert, into);
        }
        if built::VANITY {
            <Vanity as Feature>::carry(&mut state.vanity, into);
        }
        <SecureBoot as Feature>::carry(&mut state.secure_boot, into);
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::KeyGen(m) if built::KEYGEN => {
                KeyGen::refuses(&state.keygen, m, view).map(Refusal::KeyGen)
            }
            Msg::Randomness(m) if built::RANDOMNESS => {
                Randomness::refuses(&state.randomness, m, view).map(Refusal::Randomness)
            }
            Msg::CodexShares(m) if built::CODEX_SHARES => {
                CodexShares::refuses(&state.codex_shares, m, view).map(Refusal::CodexShares)
            }
            Msg::AddKey(m) if built::ADD_KEY => {
                AddKey::refuses(&state.add_key, m, view).map(Refusal::AddKey)
            }
            Msg::Krux(m) if built::KRUX => Krux::refuses(&state.krux, m, view).map(Refusal::Krux),
            Msg::KruxDice(m) => {
                Randomness::refuses(&state.krux_dice, m, view).map(Refusal::Randomness)
            }
            Msg::KruxSheet(m) => Krux::refuses(&state.krux_sheet, m, view).map(Refusal::Krux),
            Msg::Bip85(m) if built::BIP85 => {
                Bip85::refuses(&state.bip85, m, view).map(Refusal::Bip85)
            }
            Msg::Convert(m) if built::CONVERT => {
                Convert::refuses(&state.convert, m, view).map(Refusal::Convert)
            }
            Msg::Vanity(m) if built::VANITY => {
                Vanity::refuses(&state.vanity, m, view).map(Refusal::Vanity)
            }
            Msg::SecureBoot(m) => {
                SecureBoot::refuses(&state.secure_boot, m, view).map(Refusal::SecureBoot)
            }
            Msg::KeyGen(_)
            | Msg::Randomness(_)
            | Msg::CodexShares(_)
            | Msg::AddKey(_)
            | Msg::Krux(_)
            | Msg::OpenKrux(..)
            | Msg::KruxHeld(_)
            | Msg::KruxCarried { .. }
            | Msg::KruxContents(_)
            | Msg::KruxHanded(..)
            | Msg::Bip85(_)
            | Msg::Convert(_)
            | Msg::Vanity(_)
            | Msg::Press(_)
            | Msg::Key(..)
            | Msg::Asked(_)
            | Msg::Cleared(_)
            | Msg::Scanned(_)
            | Msg::ScannedCode(_)
            | Msg::TypeWords
            | Msg::RandomnessCamera(_)
            | Msg::CameraFact(_)
            | Msg::CameraTaken
            | Msg::OpenAddKey(_)
            | Msg::OpenForm(_)
            | Msg::OpenSeedQr
            | Msg::OpenMakeXor
            | Msg::NewCodex32
            | Msg::AddKeyForTool
            | Msg::AddKeySeed(_)
            | Msg::ForSlot(..)
            | Msg::ForSlotFile(..)
            | Msg::AddFile(_)
            | Msg::Brought(_)
            | Msg::SlotGone
            | Msg::ChildTook(_)
            | Msg::SpendPart(..)
            | Msg::SlotPart(..)
            | Msg::AddKeyOn(_)
            | Msg::TypeString(_)
            | Msg::PartScanned(..)
            | Msg::SeedScanned(_)
            | Msg::KruxScanned(_)
            | Msg::LoadFor { .. }
            | Msg::OpenConvert(_)
            | Msg::OpenOn(..)
            | Msg::OpenCodex32
            | Msg::Codex32ForWallet
            | Msg::NewShares
            | Msg::Codex32ByHand { .. }
            | Msg::Codex32Given { .. }
            | Msg::SlotHeld(_)
            | Msg::ForSpend { .. }
            | Msg::Dropped
            | Msg::PageLeft(_)
            | Msg::Left
            | Msg::SheetDiscard => None,
        }
    }
}

/// A key typed on a page goes to the feature whose field that page holds.
fn typed(state: &mut State, page: Page, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match page {
        Page::Randomness => Keys::update(
            state,
            Msg::Randomness(faraday_randomness::Msg::Key(key)),
            cx,
        ),
        // Each field has its own route: a key the root hands over is one no field took, one left
        // by Escape, and is not typed in it. On a page just opened the first key starts the words.
        Page::Entry if state.add_key.a_field_has_the_keys() => Effects::none(),
        Page::Entry => Keys::update(state, Msg::AddKey(faraday_add_key::Msg::Key(key)), cx),
        // Each one's field takes its keys by its own route.
        Page::Bip85 | Page::Convert | Page::Vanity => Effects::none(),
        // The worksheet's identifier has its own route; the rest of it is typed by the page.
        Page::KeyGen if state.codex_shares.identifying() => Effects::none(),
        Page::KeyGen if state.codex_shares.open() => Keys::update(
            state,
            Msg::CodexShares(faraday_codex_shares::Msg::Key(key)),
            cx,
        ),
        // Enter is Next, as tapped, but where it ends the number of rolls a click of the computer's
        // die makes; the other keys are the Entries step's.
        Page::KeyGen if key == Key::Enter && !state.keygen.inner().counting() => {
            Keys::update(state, Msg::KeyGen(FlowMsg::Forward), cx)
        }
        Page::KeyGen => Keys::update(
            state,
            Msg::KeyGen(FlowMsg::Own(faraday_keygen::Own::Key(key))),
            cx,
        ),
        // The dice entry's number of rolls takes its keys by its own route while it is drawn; the
        // rest come here. Escape is not its key.
        Page::KefTool if state.krux_rolling() && key != Key::Escape => {
            Keys::update(state, Msg::KruxDice(faraday_randomness::Msg::Key(key)), cx)
        }
        Page::KefTool => Effects::none(),
    }
}

/// The device check's answer, given to the child that asked. A child with no input for it asks
/// nothing today, so there is none to give it to.
fn cleared(state: &mut State, who: Asker, gate: Gate, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match who {
        Asker::KeyGen => when(built::KEYGEN, || {
            route::<KeyGen>(
                &mut state.keygen,
                FlowMsg::Own(faraday_keygen::Own::Reveal(
                    faraday_kernel::reveal::Answer::cleared(gate),
                )),
                cx,
            )
            .lift(Msg::KeyGen, keygen_out)
        }),
        Asker::Convert => when(built::CONVERT, || {
            route::<Convert>(
                &mut state.convert,
                FlowMsg::Own(faraday_convert::Own::Reveal(
                    faraday_kernel::reveal::Answer::cleared(gate),
                )),
                cx,
            )
            .lift(Msg::Convert, convert_out)
        }),
        Asker::Bip85 => when(built::BIP85, || {
            route::<Bip85>(
                &mut state.bip85,
                FlowMsg::Own(faraday_bip85::Own::Reveal(
                    faraday_kernel::reveal::Answer::cleared(gate),
                )),
                cx,
            )
            .lift(Msg::Bip85, bip85_out)
        }),
        Asker::Vanity => when(built::VANITY, || {
            route::<Vanity>(
                &mut state.vanity,
                FlowMsg::Own(faraday_vanity::Own::Reveal(
                    faraday_kernel::reveal::Answer::cleared(gate),
                )),
                cx,
            )
            .lift(Msg::Vanity, vanity_out)
        }),
        Asker::Krux => when(built::KRUX, || {
            route::<Krux>(
                &mut state.krux,
                FlowMsg::Own(faraday_krux::Own::Reveal(
                    faraday_kernel::reveal::Answer::cleared(gate),
                )),
                cx,
            )
            .lift(Msg::Krux, krux_out)
        }),
        Asker::KruxSheet => {
            let own = faraday_krux::Own::Reveal(faraday_kernel::reveal::Answer::cleared(gate));
            Keys::update(state, Msg::KruxSheet(FlowMsg::Own(own)), cx)
        }
        Asker::CodexShares => when(built::CODEX_SHARES, || {
            let out = codex_outs(state);
            route::<CodexShares>(
                &mut state.codex_shares,
                faraday_codex_shares::Msg::Revealed(faraday_kernel::reveal::Answer::cleared(gate)),
                cx,
            )
            .lift(Msg::CodexShares, out)
        }),
        Asker::AddKey | Asker::SecureBoot => Effects::none(),
    }
}

/// What Add a key's own Scan read, as the message that takes it there (New key's Scan a SeedQR
/// for a slot is Add a key's, begun for the slot). An answer no such scan waits for is dropped.
fn scanned_key(state: &mut State, to: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match state.asked.scanned() {
        Some(Asker::AddKey) => Keys::update(state, to, cx),
        _ => Effects::none(),
    }
}

/// The scan's text, given to the child that asked.
fn scanned(state: &mut State, who: Asker, text: SecretText, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match who {
        Asker::AddKey => when(built::ADD_KEY, || {
            let out = add_key_outs(state);
            route::<AddKey>(&mut state.add_key, faraday_add_key::Msg::Scanned(text), cx)
                .lift(Msg::AddKey, out)
        }),
        Asker::Krux => when(built::KRUX, || {
            route::<Krux>(
                &mut state.krux,
                FlowMsg::Own(faraday_krux::Own::Scanned(text)),
                cx,
            )
            .lift(Msg::Krux, krux_out)
        }),
        Asker::KruxSheet => {
            let own = faraday_krux::Own::Scanned(text);
            Keys::update(state, Msg::KruxSheet(FlowMsg::Own(own)), cx)
        }
        // Convert's Check my copy compares a SeedQR scanned back with the code made.
        Asker::Convert => when(built::CONVERT, || {
            route::<Convert>(
                &mut state.convert,
                FlowMsg::Own(faraday_convert::Own::Scanned(text)),
                cx,
            )
            .lift(Msg::Convert, convert_out)
        }),
        // New key's Scan a SeedQR is offered only for a slot, where Add a key scans for it
        // (`Msg::SlotHeld`); the other flows take no scanned text.
        Asker::KeyGen | Asker::Bip85 | Asker::Vanity | Asker::SecureBoot | Asker::CodexShares => {
            Effects::none()
        }
    }
}

/// Add a key begins for itself where it was begun for a slot, a spend or a check and left: what
/// was typed for that stays with it only while it is what the page is open for.
fn begin_for_itself(state: &mut State, cx: &Ctx<'_>) {
    if !state.add_key.for_itself() {
        let afresh = faraday_add_key::Msg::Begin(faraday_add_key::Begin::add_a_key());
        // quiet: a begin asks nothing of the composite.
        let _ = route::<AddKey>(&mut state.add_key, afresh, cx);
    }
}

/// Add a key's page opens on the form of this code.
fn open_form(state: &mut State, code: u8, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    // Add a key's own answer carries nothing to route: the form is chosen, and the page opens.
    // quiet: the form chosen asks nothing of the composite.
    let _ = route::<AddKey>(&mut state.add_key, faraday_add_key::Msg::Form(code), cx);
    Effects::none().out(Out::Open(Page::Entry))
}

/// What New key asks of the composite: its ending, scan and reveal go up.
pub(crate) fn keygen_out(out: faraday_keygen::Out) -> Route<Msg, Out> {
    use faraday_keygen::Out as K;
    match out {
        K::Leave(ending) => Route::Up(Out::Leave(ending)),
        K::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::KeyGen, scan))),
        K::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::KeyGen, gate))),
        // A key already held: Add a key opens on its form.
        K::AddKey(code) => Route::To(Msg::OpenAddKey(code)),
        K::Codex32 => Route::To(Msg::OpenCodex32),
        // The strip's info button: the guide is the device's.
        K::Guide(key) => Route::Up(Out::Guide(key)),
        // The result card's Make a wallet with this key: Make a new wallet opens on it.
        K::MakeWallet(fp) => Route::Up(Out::MakeWallet(fp)),
    }
}

/// What New key opened for a wallet's codex32 slot asks: its Make codex32 shares begins the
/// worksheet for the slot, and a way of adding a key already held opens Add a key for the slot;
/// the rest as New key on its own.
fn keygen_slot_out(out: faraday_keygen::Out) -> Route<Msg, Out> {
    match out {
        faraday_keygen::Out::Codex32 => Route::To(Msg::Codex32ForWallet),
        faraday_keygen::Out::AddKey(code) => Route::To(Msg::SlotHeld(Some(code))),
        faraday_keygen::Out::Scan(_) => Route::To(Msg::SlotHeld(None)),
        other => keygen_out(other),
    }
}

/// What New key's Discard, asked for by Make a new wallet's codex32 slot, asks: New key's ending
/// opens it for the slot instead of leaving its page.
fn keygen_reopen_out(out: faraday_keygen::Out) -> Route<Msg, Out> {
    match out {
        faraday_keygen::Out::Leave(_) => Route::To(Msg::Codex32ForWallet),
        other => keygen_out(other),
    }
}

/// What New key's Discard, asked for by the SLIP-39 shares tile, asks: New key opens on them.
fn keygen_shares_out(out: faraday_keygen::Out) -> Route<Msg, Out> {
    match out {
        faraday_keygen::Out::Leave(_) => Route::To(Msg::NewShares),
        other => keygen_out(other),
    }
}

/// What randomness asks of the composite: the camera is recorded and goes up, and leaving ends
/// the page. The
/// dice entry's words are Create a vault's, which this composite does not hold: nothing here
/// opens the entry, so there are none to route.
fn randomness_out(out: faraday_randomness::Out) -> Route<Msg, Out> {
    use faraday_randomness::Out as R;
    match out {
        R::Camera(on) => Route::To(Msg::RandomnessCamera(on)),
        R::Late => Route::Up(Out::CameraLate),
        R::Left => Route::Up(Out::Leave(faraday_kernel::Ending::Left)),
        // quiet: no press: the randomness feature's report of what it used.
        R::Used { .. } => Route::Drop,
    }
}

/// The identifier of the codex32 strings typed into Add a key's form.
fn form_identifier(state: &State) -> Option<[u8; 4]> {
    if !built::ADD_KEY {
        return None;
    }
    state.add_key.parts().codex32_identifier()
}

/// What the worksheet is told as it begins: the identifiers other sets on this device carry,
/// each with where (`docs/CODEX32.md` §6.4.5, `main`'s `codex32::taken`): the strings typed into
/// Add a key's form, the set of each key held, and the codex32 share records and the sets of the
/// key records of every open vault. The plan in hand is the wallets area's, whose identifiers the
/// parent lends (`State::plan_carries`).
fn codex_begin(state: &State, cx: &Ctx<'_>) -> faraday_codex_shares::Begin {
    let at = |place: fn() -> faraday_codex_shares::Place| {
        move |id| faraday_codex_shares::Taken { id, place: place() }
    };
    let mut taken: Vec<_> = form_identifier(state)
        .into_iter()
        .map(at(|| faraday_codex_shares::Place::AddAKey))
        .collect();
    // The first place that carries an identifier is the one named: a key's set, then the plan's,
    // then a vault's record, as `main` lists them.
    let (vaults, keys): (Vec<_>, Vec<_>) = faraday_codex_shares::taken::on_device(&cx.view)
        .into_iter()
        .partition(|t| matches!(t.place, faraday_codex_shares::Place::Vault(_)));
    let plan = state.planned.iter().copied();
    taken.extend(keys);
    taken.extend(plan.map(at(|| faraday_codex_shares::Place::Plan)));
    taken.extend(vaults);
    faraday_codex_shares::Begin {
        taken,
        practice: cx.view.mode.practice,
        ..Default::default()
    }
}

/// What the codex32 worksheet asks of the composite: a sample goes up, the hand-over to Add a
/// key's form opens it, and Done ends New key.
fn codex_shares_out(out: faraday_codex_shares::Out) -> Route<Msg, Out> {
    match out {
        faraday_codex_shares::Out::Sample(sample) => Route::Up(Out::Sample(sample)),
        // Shares made by hand are typed whole on Add a key's codex32 form: the worksheet closes
        // and that form opens (`main`'s New key took the same step).
        faraday_codex_shares::Out::ByHand(n) => Route::To(Msg::Codex32ByHand { slot: false, n }),
        // Done on the loaded key ends New key's flow too.
        faraday_codex_shares::Out::Done => Route::Up(Out::Leave(faraday_kernel::Ending::Finished)),
        // quiet: Cancel leaves New key on its Start card, and the key Lock in loaded is New
        // key's own, already in the session: neither asks anything of the composite here.
        faraday_codex_shares::Out::Cancelled | faraday_codex_shares::Out::Locked(_) => Route::Drop,
        // The Eye asks the device check, as every reveal does.
        faraday_codex_shares::Out::Reveal(gate) => {
            Route::To(Msg::Asked(Ask::Reveal(Asker::CodexShares, gate)))
        }
    }
}

/// Where what the worksheet asks goes: back to Make a new wallet where it was begun for it.
fn codex_outs(state: &State) -> fn(faraday_codex_shares::Out) -> Route<Msg, Out> {
    if state.codex_shares.make().for_wallet() {
        wallet_codex_out
    } else {
        codex_shares_out
    }
}

/// What the worksheet begun for Make a new wallet asks: the key loaded goes to the wallet's
/// slot, and Cancel leaves New key's page for the wallet's, as Done does.
fn wallet_codex_out(out: faraday_codex_shares::Out) -> Route<Msg, Out> {
    match out {
        faraday_codex_shares::Out::Locked(made) => Route::Up(Out::Codex32Made(made)),
        // Shares made by hand are typed on Add a key's codex32 form, begun for the slot.
        faraday_codex_shares::Out::ByHand(n) => Route::To(Msg::Codex32ByHand { slot: true, n }),
        faraday_codex_shares::Out::Cancelled => {
            Route::Up(Out::Leave(faraday_kernel::Ending::Cancelled))
        }
        other => codex_shares_out(other),
    }
}

/// What Add a key asks of the composite: its scan and reveal go up, and a key added ends the page.
pub(crate) fn add_key_out(out: faraday_add_key::Out) -> Route<Msg, Out> {
    use faraday_add_key::Out as A;
    match out {
        A::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::AddKey, scan))),
        A::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::AddKey, gate))),
        A::Checked(key) => Route::Up(Out::Checked(key)),
        A::Stick => Route::Up(Out::Stick),
        A::More {
            kind,
            rest_n,
            strings,
            mark,
        } => Route::To(Msg::Codex32Given {
            kind,
            rest_n,
            strings,
            mark,
        }),
        A::Krux(from) => Route::To(Msg::OpenKrux(crate::KruxFor::AddKey, from)),
        A::Unlock(file, name) => Route::Up(Out::Unlock(file, name)),
        A::Vaults => Route::Up(Out::Vaults),
        A::StringKept => Route::Up(Out::StringKept),
        A::Seed(code) => Route::Up(Out::EntrySeed(code)),
        // A key added, or taken as given where it was loaded already, ends Add a key as `main`
        // left it for Wallets (the parent says where the key stands).
        A::Added(_) | A::AddedFor(..) => Route::Up(Out::Leave(faraday_kernel::Ending::Finished)),
    }
}

/// Where what Add a key asks goes: back to Restore's or Make a new wallet's slot where it was
/// begun for one.
fn add_key_outs(state: &State) -> fn(faraday_add_key::Out) -> Route<Msg, Out> {
    if state.add_key.for_restore() {
        slot_key_out
    } else if state.add_key.for_create() {
        create_key_out
    } else if state.add_key.for_spend_backup() {
        spend_key_out
    } else if state.add_key.for_child_seeds() {
        child_key_out
    } else {
        add_key_out
    }
}

/// What Add a key asks of the composite as a key file of its stick visit comes in, where no flow
/// takes the key: `main` ended it on Wallets.
fn key_stands(out: faraday_add_key::Out) -> Route<Msg, Out> {
    match out {
        faraday_add_key::Out::Added(_) => Route::Up(Out::KeyStands),
        other => add_key_out(other),
    }
}

/// As [`key_stands`], for Add a key begun on a wallet's row: the pull has shown the page the row
/// was pressed on again, and the person stays there.
fn row_key_stands(out: faraday_add_key::Out) -> Route<Msg, Out> {
    match out {
        // quiet: the pull has said the key came, and its page is shown already.
        faraday_add_key::Out::Added(_) => Route::Drop,
        other => add_key_out(other),
    }
}

/// What Add a key, begun for Restore's open slot, asks of the composite: its scan and reveal as
/// for itself, and the key added goes back to the slot.
pub(crate) fn slot_key_out(out: faraday_add_key::Out) -> Route<Msg, Out> {
    match out {
        faraday_add_key::Out::Added(added) => Route::Up(Out::Took(added)),
        other => add_key_out(other),
    }
}

/// What Add a key, begun for Spend from a backup, asks of the composite: its scan and reveal as
/// for itself, and the key added goes back to the tab.
fn spend_key_out(out: faraday_add_key::Out) -> Route<Msg, Out> {
    match out {
        faraday_add_key::Out::Added(added) => Route::Up(Out::SpendTook(added)),
        other => add_key_out(other),
    }
}

/// What Add a key, begun for Make a new wallet's single key, asks of the composite: its scan and
/// reveal as for itself, and the key added goes back to the slot.
fn create_key_out(out: faraday_add_key::Out) -> Route<Msg, Out> {
    match out {
        faraday_add_key::Out::Added(added) => Route::Up(Out::SlotTyped(added)),
        faraday_add_key::Out::AddedFor(slot, added) => Route::Up(Out::SlotKey(slot, added)),
        other => add_key_out(other),
    }
}

/// What Add a key, begun for Child seeds, asks of the composite: its scan and reveal as for
/// itself, and the key added is picked on its Key card.
fn child_key_out(out: faraday_add_key::Out) -> Route<Msg, Out> {
    match out {
        faraday_add_key::Out::Added(added) => Route::To(Msg::ChildTook(added.fingerprint)),
        other => add_key_out(other),
    }
}

/// A page of the area other than Entry was left: every built child but Add a key hears it, as
/// `notice` tells them (03 A13). Add a key heard its own page left when it was, and the Secure Boot
/// keys sheet is over a vault's page, not one of these: it waits for the person to be back from
/// Add randomness, and the root takes it down where they go elsewhere.
fn left_but_entry(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    state.asked.left_but_entry();
    tell(state, &Notice::Left, cx, false)
}

/// The notice to each child that is built, in order (03 A21); to Add a key and the Secure Boot keys
/// sheet only where `all`.
fn tell(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>, all: bool) -> Effects<Msg, Out> {
    when(built::KEYGEN, || {
        <KeyGen as Feature>::notice(&mut state.keygen, notice, cx).lift(Msg::KeyGen, keygen_out)
    })
    .and(when(built::RANDOMNESS, || {
        <Randomness as Feature>::notice(&mut state.randomness, notice, cx)
            .lift(Msg::Randomness, randomness_out)
    }))
    .and(when(built::CODEX_SHARES, || {
        <CodexShares as Feature>::notice(&mut state.codex_shares, notice, cx)
            .lift(Msg::CodexShares, codex_shares_out)
    }))
    .and(when(built::ADD_KEY && all, || {
        <AddKey as Feature>::notice(&mut state.add_key, notice, cx).lift(Msg::AddKey, add_key_out)
    }))
    .and(when(built::KRUX, || {
        let fx = <Krux as Feature>::notice(&mut state.krux, notice, cx).lift(Msg::Krux, krux_out);
        // The roller's die lands as time goes on; a stick put in shuts the entry. The page left keeps
        // the rolls with the passphrase they are for (A13), so the entry hears of nothing else.
        let rolled = if matches!(notice, Notice::Facts(faraday_kernel::FactsChanged::Time)) {
            <Randomness as Feature>::notice(&mut state.krux_dice, notice, cx)
                .lift(Msg::KruxDice, krux_dice_out)
        } else {
            Effects::none()
        };
        fx.and(rolled).and(krux_dice_settled(state, cx))
    }))
    .and(
        <Krux as Feature>::notice(&mut state.krux_sheet, notice, cx)
            .lift(Msg::KruxSheet, krux_sheet_out),
    )
    .and(when(built::BIP85, || {
        <Bip85 as Feature>::notice(&mut state.bip85, notice, cx).lift(Msg::Bip85, bip85_out)
    }))
    .and(when(built::CONVERT, || {
        <Convert as Feature>::notice(&mut state.convert, notice, cx).lift(Msg::Convert, convert_out)
    }))
    .and(when(built::VANITY, || {
        <Vanity as Feature>::notice(&mut state.vanity, notice, cx).lift(Msg::Vanity, vanity_out)
    }))
    .and(when(all, || {
        <SecureBoot as Feature>::notice(&mut state.secure_boot, notice, cx)
            .lift(Msg::SecureBoot, secure_boot_out)
    }))
}

/// What the Krux codes flow asks of the composite: its ending, scan and reveal go up.
fn krux_out(out: faraday_krux::Out) -> Route<Msg, Out> {
    use faraday_krux::Out as K;
    match out {
        K::Leave(ending) => Route::Up(Out::Leave(ending)),
        K::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::Krux, scan))),
        K::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::Krux, gate))),
        K::Seed(seed) => Route::Up(Out::Seed(Box::new(seed_opening(seed)))),
        K::Carry(note) => Route::To(Msg::KruxCarried { sheet: false, note }),
        K::Forget => Route::Up(Out::Forget),
        K::Contents(code) => Route::Up(Out::KruxContents(None, code)),
        K::Dice => Route::To(Msg::KruxDice(
            faraday_randomness::Press::DiceOpen(KRUX_DICE).into(),
        )),
        K::Pad(pad) => Route::To(Msg::KruxDice(faraday_randomness::Press::Dice(pad).into())),
        K::Write(names) => Route::Up(Out::Write(names)),
    }
}

/// The tag of the Krux tool's dice entry: the tool has one passphrase to make.
const KRUX_DICE: usize = 0;

/// What the Krux tool's dice entry tells its host: Use's words go into the passphrase. Add
/// randomness's page, which takes the camera, is not shown here.
fn krux_dice_out(out: faraday_randomness::Out) -> Route<Msg, Out> {
    match out {
        faraday_randomness::Out::Used { phrase, .. } => {
            Route::To(Msg::Krux(FlowMsg::Own(faraday_krux::Own::Rolled(phrase))))
        }
        // The area holds no camera for it: one it asked for is told to be off.
        faraday_randomness::Out::Camera(_) => {
            Route::To(Msg::KruxDice(faraday_randomness::Msg::Taken))
        }
        faraday_randomness::Out::Late => Route::Up(Out::CameraLate),
        // quiet: Back of Add randomness's own page, which the tool does not draw.
        faraday_randomness::Out::Left => Route::Drop,
    }
}

/// The dice entry goes with the card it was opened on: once the tool holds it shut (a stick, a
/// Discard, Make another code), its rolls are wiped.
fn krux_dice_settled(state: &mut State, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    if !state.krux_dice.entry().0.is_open() || state.krux.inner().dice_open() {
        return Effects::none();
    }
    let close = faraday_randomness::Press::Dice(faraday_randomness::Pad::Close);
    route::<Randomness>(&mut state.krux_dice, close.into(), cx).lift(Msg::KruxDice, krux_dice_out)
}

/// What the sheet that opens a Krux code asks of the composite: its scan and reveal come back to
/// it, and the seed the code held goes to the page it was opened for. It has no step to leave.
fn krux_sheet_out(out: faraday_krux::Out) -> Route<Msg, Out> {
    use faraday_krux::Out as K;
    match out {
        // quiet: the sheet has no step to leave; its Cancel closes it.
        K::Leave(_) => Route::Drop,
        K::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::KruxSheet, scan))),
        K::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::KruxSheet, gate))),
        K::Seed(seed) => Route::To(Msg::KruxHeld(Box::new(seed_opening(seed)))),
        K::Contents(code) => Route::To(Msg::KruxContents(code)),
        K::Carry(note) => Route::To(Msg::KruxCarried { sheet: true, note }),
        // quiet: the sheet makes no code, so it draws no dice.
        K::Dice | K::Pad(_) => Route::Drop,
        K::Forget | K::Write(_) => krux_out(out),
    }
}

/// A seed a Krux code held, as the seed sheet opens on it: titled for the form it was sealed
/// in, with the code's id (`docs/KEF.md` §6, §7.3).
fn seed_opening(seed: faraday_krux::Seed) -> faraday_seeds::Opening {
    use faraday_krux::Sealed;
    use faraday_seeds::ReadAs;
    faraday_seeds::Opening {
        source: faraday_seeds::Source::Words(seed.words),
        wallet: None,
        spend: None,
        read_as: Some(match seed.sealed {
            Sealed::Words => ReadAs::Words,
            Sealed::Digits => ReadAs::SeedQr,
            Sealed::Entropy => ReadAs::Compact,
        }),
        kef: None,
        code_id: Some(seed.id),
    }
}

/// What the BIP-85 flow asks of the composite: its ending, scan, reveal, secret and the tools it
/// opens go up.
fn bip85_out(out: faraday_bip85::Out) -> Route<Msg, Out> {
    use faraday_bip85::Out as B;
    match out {
        B::Leave(ending) => Route::Up(Out::Leave(ending)),
        B::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::Bip85, scan))),
        B::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::Bip85, gate))),
        B::Secret(secret) => Route::Up(Out::Secret(secret)),
        B::Go(tool) => Route::Up(Out::Go(tool)),
        B::Explore(place) => Route::Up(Out::Explore(place)),
        B::MakeWallet(fp) => Route::Up(Out::MakeWallet(fp)),
        B::AddKey => {
            let begun = faraday_add_key::Begin {
                back: faraday_add_key::Back::ChildSeeds,
                ..faraday_add_key::Begin::add_a_key()
            };
            Route::To(Msg::ForSlot(begun, None))
        }
    }
}

/// What the Convert flow asks of the composite: its ending, scan and reveal go up, and its Add a
/// key opens the area's.
fn convert_out(out: faraday_convert::Out) -> Route<Msg, Out> {
    use faraday_convert::Out as C;
    match out {
        C::Leave(ending) => Route::Up(Out::Leave(ending)),
        C::Scan(scan) => Route::To(Msg::Asked(Ask::Scan(Asker::Convert, scan))),
        C::AddKey => Route::To(Msg::AddKeyForTool),
        C::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::Convert, gate))),
        C::Secret(secret) => Route::Up(Out::Secret(secret)),
    }
}

/// What the Vanity flow asks of the composite: its ending and reveal go up.
fn vanity_out(out: faraday_vanity::Out) -> Route<Msg, Out> {
    use faraday_vanity::Out as V;
    match out {
        V::Leave(ending) => Route::Up(Out::Leave(ending)),
        V::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(Asker::Vanity, gate))),
        V::AddKey => Route::To(Msg::AddKeyForTool),
        V::Code(of, text) => Route::Up(Out::Code(of, text)),
    }
}

/// What the Secure Boot keys feature asks of the composite: Back up first goes up to the backup
/// flow of Secure Boot keys, Set the time up to the settings owner's page, Add randomness to its
/// page here, and the keys the backup flow's Make asked for back to that flow.
fn secure_boot_out(out: faraday_secure_boot::Out) -> Route<Msg, Out> {
    match out {
        faraday_secure_boot::Out::BackUp(owner) => Route::Up(Out::BackUpSecureBoot(owner)),
        faraday_secure_boot::Out::SetTime => Route::Up(Out::SetTime),
        faraday_secure_boot::Out::Randomness => Route::Up(Out::Open(Page::Randomness)),
        // The backup flow's Make asked for the keys: the answer goes back to it.
        faraday_secure_boot::Out::Made(by, made) => Route::Up(Out::SecureBootMade(by, made)),
    }
}
