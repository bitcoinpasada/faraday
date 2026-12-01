//! Lightning's rules: what Decode a Lightning invoice reads and refuses, and what a lock leaves.

use faraday_app_test::{TestView, with_show};
use faraday_kernel::{AtLock, Carried, Ctx, Feature, FlowMsg, StepFlow, route};
use faraday_organisms::content::Block;
use faraday_port::Text;
use faraday_port::event::Key;

use crate::present::invoice_rows;
use crate::{InvoiceFlow, InvoiceOwn, InvoiceStep, Page, Read, State};

const VECTORS: &str = include_str!("../../../../tools/vectors/lightning-bolt11/invoice-test.json");

/// The published BOLT 11 invoice whose description holds `of`.
fn published(of: &str) -> String {
    let at = VECTORS.find(of).unwrap_or(0);
    let rest = &VECTORS[at..];
    let from = rest.find("\"invoice\": \"").map_or(0, |i| i + 12);
    let rest = &rest[from..];
    rest[..rest.find('"').unwrap_or(0)].to_string()
}

fn with_cx<R>(f: impl FnOnce(&Ctx<'_>) -> R) -> R {
    let tv = TestView::demo();
    let cx = tv.ctx();
    f(&cx)
}

fn type_in(flow: &mut InvoiceFlow, text: &str, cx: &Ctx<'_>) {
    for c in text.chars() {
        let _ = flow.own(
            InvoiceOwn::Field(faraday_text_field::Msg::Key(Key::Char(c))),
            cx,
        );
    }
}

fn brought(flow: &mut InvoiceFlow, text: &str, cx: &Ctx<'_>) {
    let _ = flow.own(InvoiceOwn::Brought(Text::of(text)), cx);
}

/// Invariant: A published BOLT 11 invoice brought in is decoded at once and its amount, in satoshis, and its payee are read as the standard says; the Result card opens on it.
/// Regression: A valid invoice is refused, or read with another amount, or the card stays on the field.
/// Owner: app
#[test]
fn a_published_invoice_is_taken_apart() {
    let coffee = published("cup of coffee");
    with_cx(|cx| {
        let mut flow = InvoiceFlow::new();
        brought(&mut flow, &coffee, cx);
        assert_eq!(flow.at(), InvoiceStep::Result);
        match flow.read() {
            Some(Read::Invoice(i)) => assert_eq!(i.amount_msat, Some(250_000_000)),
            _ => panic!("the published invoice was not read"),
        }
        with_show(|show| {
            let rows = flow.rows(show.strings());
            let shown: Vec<String> = rows
                .iter()
                .filter_map(|b| match b {
                    Block::Fact { value, .. } => Some(value.as_str().to_string()),
                    _ => None,
                })
                .collect();
            assert!(shown.iter().any(|v| v == "250000 sat"));
        });
    });
}

/// Invariant: An invoice whose text was changed is refused with a line saying so and no row of it is shown.
/// Regression: A corrupted invoice reads as valid, or the refusal is not shown.
/// Owner: app
#[test]
fn a_changed_invoice_is_refused_and_shows_its_reason() {
    let mut text = published("cup of coffee");
    let last = text.pop().unwrap_or('q');
    text.push(if last == 'q' { 'p' } else { 'q' });
    with_cx(|cx| {
        let mut flow = InvoiceFlow::new();
        brought(&mut flow, &text, cx);
        assert!(matches!(flow.read(), Some(Read::Refused(_))));
        with_show(|show| {
            let rows = flow.rows(show.strings());
            assert_eq!(rows.len(), 1);
            assert!(matches!(rows[0], Block::Lost(_)));
        });
    });
}

/// Invariant: A text that starts `lno1`, with or after `lightning:`, is read as an offer and refused by the offer reader's reasons, never as an invoice.
/// Regression: An offer is judged as a BOLT 11 invoice and shown a wrong refusal.
/// Owner: app
#[test]
fn an_offer_is_read_as_an_offer() {
    with_cx(|cx| {
        let mut flow = InvoiceFlow::new();
        brought(&mut flow, "lightning:LNO1qqqqqqqq", cx);
        assert!(matches!(flow.read(), Some(Read::OfferRefused(_))));
    });
}

/// Invariant: A description carrying a line break or a control character is shown on one line.
/// Regression: A line break in an invoice's description draws as another row, and so can pose as a field the invoice does not have.
/// Owner: app
#[test]
fn a_description_with_a_line_break_shows_on_one_line() {
    let coffee = published("cup of coffee");
    let Ok(mut invoice) = faraday_codec::bolt11::decode(&coffee) else {
        panic!("the published invoice was refused");
    };
    invoice.description = Some("coffee\nPayee\r\u{7}02ab".to_string());
    with_show(|show| {
        let rows = invoice_rows(&invoice, show.strings());
        let described = rows.iter().find_map(|b| match b {
            Block::Fact { label, value, .. }
                if label.as_str() == show.strings().invoice_description =>
            {
                Some(value.as_str().to_string())
            }
            _ => None,
        });
        assert_eq!(described.as_deref(), Some("coffeePayee02ab"));
    });
}

/// Invariant: White space typed into the field is not taken, and Enter decodes what is there; a change to the text drops what was read.
/// Regression: A space typed into an invoice breaks it, Enter does nothing, or an invoice's old reading stays under changed text.
/// Owner: app
#[test]
fn typing_takes_no_white_space_and_enter_decodes() {
    let coffee = published("cup of coffee");
    with_cx(|cx| {
        let mut flow = InvoiceFlow::new();
        type_in(&mut flow, &format!(" {coffee} \t"), cx);
        assert_eq!(flow.field().secret().as_str(), coffee);
        assert!(flow.read().is_none());
        let _ = flow.own(
            InvoiceOwn::Field(faraday_text_field::Msg::Key(Key::Enter)),
            cx,
        );
        assert!(matches!(flow.read(), Some(Read::Invoice(_))));
        let _ = flow.own(
            InvoiceOwn::Field(faraday_text_field::Msg::Key(Key::Backspace)),
            cx,
        );
        assert!(flow.read().is_none());
    });
}

/// Invariant: Decode with nothing in the field reads nothing and stays on the field.
/// Regression: An empty field is read as a refused invoice.
/// Owner: app
#[test]
fn decode_with_an_empty_field_reads_nothing() {
    with_cx(|cx| {
        let mut flow = InvoiceFlow::new();
        let _ = flow.own(InvoiceOwn::Decode, cx);
        assert!(flow.read().is_none());
        assert_eq!(flow.at(), InvoiceStep::Input);
    });
}

/// Invariant: A lock empties the field and what it read, and nothing is held after it.
/// Regression: An invoice pasted, or a mistyped secret typed into the field, is still there after a lock.
/// Owner: app
#[test]
fn a_lock_empties_the_invoice() {
    let coffee = published("cup of coffee");
    with_cx(|cx| {
        let mut state = State {
            page: Page::Invoice,
            invoice: <InvoiceFlow as Feature>::start(&mut Carried::empty(), cx).0,
        };
        let _ = route::<InvoiceFlow>(
            &mut state.invoice,
            FlowMsg::Own(InvoiceOwn::Brought(Text::of(&coffee))),
            cx,
        );
        assert!(state.invoice.inner().read().is_some());
        state.at_lock();
        assert!(state.invoice.inner().read().is_none());
        assert!(state.invoice.inner().field().is_empty());
        assert_eq!(state.holds(), faraday_kernel::Holds::NONE);
    });
}
