use faraday_calculators::Calculators;
use faraday_kernel::{
    Carried, Ctx, Effects, Feature, Message, Notice, Public, Route, Tool, View, route,
};
use faraday_lightning::Lightning;
use faraday_ots_check::OtsCheck;

use crate::needs::{Need, need};
use crate::state::built;
use crate::{Msg, Out, Page, Press, State, Tools};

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

/// What the calculators ask of the composite: their scan and sample go up.
fn calculators_out(out: faraday_calculators::Out) -> Route<Msg, Out> {
    match out {
        faraday_calculators::Out::Scan(scan) => Route::Up(Out::Scan(scan)),
        faraday_calculators::Out::Sample(ask) => Route::Up(Out::Sample(ask)),
    }
}

/// What Lightning asks of the composite: the page to show.
fn lightning_out(out: faraday_lightning::Out) -> Route<Msg, Out> {
    match out {
        faraday_lightning::Out::Open(faraday_lightning::Page::Lightning) => {
            Route::Up(Out::Open(Page::Lightning))
        }
        faraday_lightning::Out::Open(faraday_lightning::Page::Invoice) => {
            Route::Up(Out::Open(Page::Invoice))
        }
    }
}

/// What the OTS check asks of the composite: its ending goes up.
fn ots_check_out(out: faraday_ots_check::Out) -> Route<Msg, Out> {
    match out {
        faraday_ots_check::Out::Leave(ending) => Route::Up(Out::Leave(ending)),
    }
}

/// What Find a tool's field tells the bar.
fn search(state: &State) -> Effects<Msg, Out> {
    Effects::none().out(Out::Search {
        typed: state.find().clone(),
        focused: state.focused(),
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
            // The calculators and Lightning take no message yet.
            Msg::Calculators(m) => match m {},
            Msg::Lightning(m) => match m {},
            Msg::OtsCheck(m) => when(built::OTS_CHECK, || {
                route::<OtsCheck>(&mut state.ots_check, m, cx).lift(Msg::OtsCheck, ots_check_out)
            }),
            Msg::Press(Press::Focus) => {
                state.focus();
                search(state)
            }
            Msg::Press(Press::Clear) => {
                state.clear();
                search(state)
            }
            // A tile that cannot open is refused before it gets here; one that can opens its
            // page or is the parent's to route.
            Msg::Press(Press::Catalog(tool)) => Effects::none().out(match own_page(tool) {
                Some(page) => Out::Open(page),
                None => Out::Go(tool),
            }),
            Msg::Press(
                press @ (Press::Calculators(_) | Press::Lightning(_) | Press::OtsCheck(_)),
            ) => Self::update(state, Msg::from(press), cx),
            Msg::Typed(c) => {
                state.type_char(c);
                search(state)
            }
            Msg::Erase => {
                state.erase();
                search(state)
            }
        }
    }

    /// Every notice goes to each child that is built, in order (03 A21).
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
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

    fn refuses(_state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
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
            | Msg::Typed(_)
            | Msg::Erase => None,
        }
    }
}
