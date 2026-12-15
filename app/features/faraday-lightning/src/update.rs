use faraday_kernel::Never;
use faraday_kernel::{Carried, Ctx, Effects, Feature, Notice, Route, View, route};

use crate::{InvoiceFlow, Lightning, LightningFlow, Msg, Out, Page, State};

impl Feature for Lightning {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Never;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        let (lightning, _) = <LightningFlow as Feature>::start(carried, cx);
        let (invoice, _) = <InvoiceFlow as Feature>::start(carried, cx);
        (
            State {
                page: Page::Lightning,
                lightning,
                invoice,
            },
            Effects::none(),
        )
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Lightning(m) => {
                state.page = Page::Lightning;
                route::<LightningFlow>(&mut state.lightning, m, cx).lift(Msg::Lightning, Route::Up)
            }
            Msg::Invoice(m) => {
                state.page = Page::Invoice;
                route::<InvoiceFlow>(&mut state.invoice, m, cx).lift(Msg::Invoice, Route::Up)
            }
            Msg::Show(page) => {
                state.page = page;
                Effects::none()
            }
        }
    }

    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        let lightning = <LightningFlow as Feature>::notice(&mut state.lightning, notice, cx);
        let invoice = <InvoiceFlow as Feature>::notice(&mut state.invoice, notice, cx);
        lightning
            .lift(Msg::Lightning, Route::Up)
            .and(invoice.lift(Msg::Invoice, Route::Up))
    }

    fn refuses(_state: &State, _msg: &Msg, _view: &View<'_>) -> Option<Never> {
        None
    }
}
