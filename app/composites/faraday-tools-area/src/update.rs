use faraday_calculators::Calculators;
use faraday_kernel::{
    Carried, Ctx, Effects, Feature, FlowMsg, Gate, Message, Notice, Public, Route, Tool, View,
    route,
};
use faraday_lightning::Lightning;
use faraday_ots_check::OtsCheck;
use faraday_port::event::Key;

use crate::needs::{Need, need};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::state::built;
use crate::{Ask, Asker, Msg, Out, Page, Press, State, Tools};

/// Why a message is refused before `update` sees it: a tile that needs something first, or a
/// child's own refusal.
#[derive(Public)]
pub enum Refusal {
    /// Back up a wallet, with no wallet loaded.
    NoWallet,
    /// Sweep a key, outside key-making mode.
    Practice,
    /// Sign a message, with no single-key wallet whose key is here.
    NoSingleKey,
    /// Sign a message, every wallet it would offer waiting for its key's backup.
    WaitsBackup,
    /// Check a signed message, with none in Files and none to paste.
    CopySigned,
    /// A calculator's own refusal.
    Calculators(<Calculators as Feature>::Refusal),
    /// Lightning's own refusal.
    Lightning(<Lightning as Feature>::Refusal),
    /// The OTS check's own refusal.
    OtsCheck(<OtsCheck as Feature>::Refusal),
}

/// What a child that is built does; a child that is not built does nothing.
fn when<M: Message, O: Message>(built: bool, fx: impl FnOnce() -> Effects<M, O>) -> Effects<M, O> {
    if built { fx() } else { Effects::none() }
}

/// Where a tile of the composite's own children opens: their page. Every other tool is another
/// composite's, which the parent routes.
fn own_page(tool: Tool) -> Option<Page> {
    if [
        Tool::Hashes,
        Tool::Encodings,
        Tool::Descriptor,
        Tool::ConvertXpub,
        Tool::Units,
        Tool::Miniscript,
    ]
    .contains(&tool)
    {
        Some(Page::Tools)
    } else if tool == Tool::LightningNode {
        Some(Page::Lightning)
    } else if tool == Tool::Invoice {
        Some(Page::Invoice)
    } else if tool == Tool::CheckTimestamp {
        Some(Page::OtsCheck)
    } else {
        None
    }
}

/// What the calculators ask of the composite: the scan is remembered and goes up, the sample goes
/// up, and the page is left or Wallets shown.
fn calculators_out(out: faraday_calculators::Out) -> Route<Msg, Out> {
    match out {
        faraday_calculators::Out::Scan(scan) => {
            Route::To(Msg::Asked(Ask::Scan(Asker::Calculators, scan)))
        }
        faraday_calculators::Out::Sample(ask) => Route::Up(Out::Sample(ask)),
        faraday_calculators::Out::Leave(ending) => Route::Up(Out::Leave(ending)),
        faraday_calculators::Out::ShowWallets => Route::Up(Out::ShowWallets),
    }
}

/// What Lightning asks of the composite: the page to show, a scan or a reveal to remember and
/// send up, the node key out as a file for the secrets sheet, and its ending.
fn lightning_out(out: faraday_lightning::Out) -> Route<Msg, Out> {
    match out {
        faraday_lightning::Out::Open(faraday_lightning::Page::Lightning) => {
            Route::Up(Out::Open(Page::Lightning))
        }
        faraday_lightning::Out::Open(faraday_lightning::Page::Invoice) => {
            Route::Up(Out::Open(Page::Invoice))
        }
        faraday_lightning::Out::Scan(scan) => {
            Route::To(Msg::Asked(Ask::Scan(Asker::Invoice, scan)))
        }
        faraday_lightning::Out::Leave(ending) => Route::Up(Out::Leave(ending)),
        faraday_lightning::Out::Reveal(gate) => Route::To(Msg::Asked(Ask::Reveal(gate))),
        faraday_lightning::Out::Secret(secret) => Route::Up(Out::Secret(secret)),
        faraday_lightning::Out::Code(of, text) => Route::Up(Out::Code(of, text)),
        faraday_lightning::Out::Go(tool) => Route::Up(Out::Go(tool)),
    }
}

/// What the OTS check asks of the composite: its ending goes up and its scan is remembered.
fn ots_check_out(out: faraday_ots_check::Out) -> Route<Msg, Out> {
    match out {
        faraday_ots_check::Out::Leave(ending) => Route::Up(Out::Leave(ending)),
        faraday_ots_check::Out::Files => Route::Up(Out::Files),
        faraday_ots_check::Out::Stick => Route::Up(Out::Visit),
        faraday_ots_check::Out::Scan(scan) => {
            Route::To(Msg::Asked(Ask::Scan(Asker::OtsCheck, scan)))
        }
    }
}

/// A key typed on a page goes to the feature whose field that page holds. Lightning's field is the words' on its words card, as `main` routed it; its other
/// cards have none, and the passphrase has no key route here.
fn typed(state: &mut State, page: Page, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    field_key(state, page, key, cx)
}

/// A key for the field of a feature's page.
fn field_key(state: &mut State, page: Page, key: Key, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    let msg = match page {
        Page::Tools => Msg::Calculators(FlowMsg::Own(faraday_calculators::Own::Field(
            faraday_text_field::Msg::Key(key),
        ))),
        Page::OtsCheck => Msg::OtsCheck(FlowMsg::Own(faraday_ots_check::Own::Field(
            faraday_text_field::Msg::Key(key),
        ))),
        Page::Invoice => Msg::Lightning(faraday_lightning::Msg::Invoice(FlowMsg::Own(
            faraday_lightning::InvoiceOwn::Field(faraday_text_field::Msg::Key(key)),
        ))),
        Page::Lightning => match state.lightning.lightning_step() {
            faraday_lightning::LightningStep::Words => {
                Msg::Lightning(faraday_lightning::Msg::Lightning(FlowMsg::Own(
                    faraday_lightning::LightningOwn::Words(faraday_text_field::Msg::Key(key)),
                )))
            }
            faraday_lightning::LightningStep::Source | faraday_lightning::LightningStep::Node => {
                return Effects::none();
            }
        },
        Page::Catalog => return Effects::none(),
    };
    Tools::update(state, msg, cx)
}

/// A tile of a child opens that child on its tool or page.
fn opened(state: &mut State, tool: Tool, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    use faraday_calculators::Tool as Calc;
    let calc = match tool {
        Tool::Hashes => Some(Calc::Hashes),
        Tool::Encodings => Some(Calc::Encodings),
        Tool::Descriptor => Some(Calc::Descriptor),
        Tool::ConvertXpub => Some(Calc::ConvertKey),
        Tool::Units => Some(Calc::Units),
        Tool::Miniscript => Some(Calc::Miniscript),
        _ => None,
    };
    let page = match tool {
        Tool::LightningNode => Some(faraday_lightning::Page::Lightning),
        Tool::Invoice => Some(faraday_lightning::Page::Invoice),
        _ => None,
    };
    let mut fx = Effects::none();
    if let Some(t) = calc {
        fx = fx.and(when(built::CALCULATORS, || {
            route::<Calculators>(
                &mut state.calculators,
                FlowMsg::Own(faraday_calculators::Own::Open(t)),
                cx,
            )
            .lift(Msg::Calculators, calculators_out)
        }));
    }
    if let Some(p) = page {
        fx = fx.and(when(built::LIGHTNING, || {
            route::<Lightning>(&mut state.lightning, faraday_lightning::Msg::Show(p), cx)
                .lift(Msg::Lightning, lightning_out)
        }));
    }
    fx
}

/// The scan's text, given to the child that asked.
fn scanned(state: &mut State, who: Asker, text: SecretText, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match who {
        Asker::Calculators => when(built::CALCULATORS, || {
            route::<Calculators>(
                &mut state.calculators,
                FlowMsg::Own(faraday_calculators::Own::Scanned(text)),
                cx,
            )
            .lift(Msg::Calculators, calculators_out)
        }),
        Asker::Invoice => when(built::LIGHTNING, || {
            route::<Lightning>(
                &mut state.lightning,
                faraday_lightning::Msg::Invoice(FlowMsg::Own(
                    faraday_lightning::InvoiceOwn::Brought(Text::of(&text)),
                )),
                cx,
            )
            .lift(Msg::Lightning, lightning_out)
        }),
        Asker::OtsCheck => when(built::OTS_CHECK, || {
            route::<OtsCheck>(
                &mut state.ots_check,
                FlowMsg::Own(faraday_ots_check::Own::Scanned(text)),
                cx,
            )
            .lift(Msg::OtsCheck, ots_check_out)
        }),
    }
}

/// The device check's answer, given to Lightning, which asked under that gate.
fn cleared(state: &mut State, gate: Gate, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    when(built::LIGHTNING, || {
        route::<Lightning>(
            &mut state.lightning,
            faraday_lightning::Msg::Lightning(FlowMsg::Own(
                faraday_lightning::LightningOwn::Reveal(faraday_kernel::reveal::Answer::cleared(
                    gate,
                )),
            )),
            cx,
        )
        .lift(Msg::Lightning, lightning_out)
    })
}

impl Feature for Tools {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        (State::start(carried, cx), Effects::none())
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Calculators(m) => when(built::CALCULATORS, || {
                route::<Calculators>(&mut state.calculators, m, cx)
                    .lift(Msg::Calculators, calculators_out)
            }),
            Msg::Lightning(m) => when(built::LIGHTNING, || {
                route::<Lightning>(&mut state.lightning, m, cx).lift(Msg::Lightning, lightning_out)
            }),
            Msg::OtsCheck(m) => when(built::OTS_CHECK, || {
                route::<OtsCheck>(&mut state.ots_check, m, cx).lift(Msg::OtsCheck, ots_check_out)
            }),
            // The session answers a press on its pane's rows with nothing (04 §12.4).
            Msg::Press(Press::Session(_)) => Effects::none(),
            // A tile that cannot open is refused before it gets here; one that can opens its
            // page or is the parent's to route.
            // A tool that is not wired has no tile, so this press is stale: it does nothing.
            Msg::Press(Press::Catalog(tool)) if !tool.wired() => Effects::none(),
            Msg::Press(Press::Catalog(tool)) => match own_page(tool) {
                Some(page) => Effects::none()
                    .out(Out::Open(page))
                    .and(opened(state, tool, cx)),
                None => Effects::none().out(Out::Go(tool)),
            },
            Msg::Press(
                press @ (Press::Calculators(_) | Press::Lightning(_) | Press::OtsCheck(_)),
            ) => Self::update(state, Msg::from(press), cx),
            Msg::Key(page, key) => typed(state, page, key, cx),
            Msg::Asked(Ask::Reveal(gate)) => {
                state.asked.ask_reveal(gate);
                Effects::none().out(Out::Reveal(gate))
            }
            Msg::Asked(Ask::Scan(who, scan)) => {
                state.asked.ask_scan(who);
                Effects::none().out(Out::Scan(scan))
            }
            Msg::Dropped => {
                state.asked.dropped();
                Effects::none()
            }
            // An answer nobody waits for (a lock or a page left came between, or it is another
            // ask's gate) is dropped.
            Msg::Cleared(gate) => {
                if state.asked.cleared(gate) {
                    cleared(state, gate, cx)
                } else {
                    Effects::none()
                }
            }
            Msg::Scanned(text) => match state.asked.scanned() {
                Some(who) => scanned(state, who, text, cx),
                None => Effects::none(),
            },
            // Only Check a timestamp's header scan takes a code that is no text; any other
            // child's ask is done with and the code dropped.
            Msg::ScannedCode(code) => match state.asked.scanned() {
                Some(Asker::OtsCheck) => when(built::OTS_CHECK, || {
                    route::<OtsCheck>(
                        &mut state.ots_check,
                        FlowMsg::Own(faraday_ots_check::Own::ScannedCode(code)),
                        cx,
                    )
                    .lift(Msg::OtsCheck, ots_check_out)
                }),
                Some(_) | None => Effects::none(),
            },
            // A page of the area was left: each built child hears it, and then a hide, the one
            // place what a page left showed comes off the screen; what it holds stays (03 A13).
            Msg::Left => {
                Self::notice(state, &Notice::Left, cx).and(Self::notice(state, &Notice::Hide, cx))
            }
        }
    }

    /// Every notice goes to each child that is built, in order (03 A21).
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        if matches!(notice, Notice::Left) {
            state.asked.left();
        }
        when(built::CALCULATORS, || {
            <Calculators as Feature>::notice(&mut state.calculators, notice, cx)
                .lift(Msg::Calculators, calculators_out)
        })
        .and(when(built::LIGHTNING, || {
            <Lightning as Feature>::notice(&mut state.lightning, notice, cx)
                .lift(Msg::Lightning, lightning_out)
        }))
        .and(when(built::OTS_CHECK, || {
            <OtsCheck as Feature>::notice(&mut state.ots_check, notice, cx)
                .lift(Msg::OtsCheck, ots_check_out)
        }))
    }

    /// Each child that is built puts what it carries, in the order the composite holds them.
    fn carry(state: &mut State, into: &mut Carried) {
        if built::CALCULATORS {
            <Calculators as Feature>::carry(&mut state.calculators, into);
        }
        if built::LIGHTNING {
            <Lightning as Feature>::carry(&mut state.lightning, into);
        }
        if built::OTS_CHECK {
            <OtsCheck as Feature>::carry(&mut state.ots_check, into);
        }
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Calculators(m) if built::CALCULATORS => {
                Calculators::refuses(&state.calculators, m, view).map(Refusal::Calculators)
            }
            Msg::Lightning(m) if built::LIGHTNING => {
                Lightning::refuses(&state.lightning, m, view).map(Refusal::Lightning)
            }
            Msg::OtsCheck(m) if built::OTS_CHECK => {
                OtsCheck::refuses(&state.ots_check, m, view).map(Refusal::OtsCheck)
            }
            Msg::Press(Press::Catalog(tool)) => match need(*tool, view)? {
                Need::NoWallet => Some(Refusal::NoWallet),
                Need::Practice => Some(Refusal::Practice),
                Need::NoSingleKey => Some(Refusal::NoSingleKey),
                Need::WaitsBackup => Some(Refusal::WaitsBackup),
                Need::CopySigned => Some(Refusal::CopySigned),
                // A vault tile that needs a vault still opens: it leads into making or unlocking.
                Need::MakeVault | Need::UnlockVault => None,
            },
            Msg::Calculators(_)
            | Msg::Lightning(_)
            | Msg::OtsCheck(_)
            | Msg::Press(_)
            | Msg::Key(..)
            | Msg::Asked(_)
            | Msg::Cleared(_)
            | Msg::Scanned(_)
            | Msg::ScannedCode(_)
            | Msg::Dropped
            | Msg::Left => None,
        }
    }
}
