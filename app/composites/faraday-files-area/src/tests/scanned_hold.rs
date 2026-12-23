//! A wallet description a code held, held back for its confirmation sheet, whose hold the session
//! then refuses (`docs/SCANNING.md` §5.4, F356 point 9).

use faraday_app_test::{TestView, changed};
use faraday_kernel::session;
use faraday_kernel::shared::{AnyChange, Done};
use faraday_text::Text;

use super::{FilesPress, Msg, Out, Press, press, pumped, send, sheet_presses, start};
use crate::ReadBy;

/// A 2 of 3 native SegWit multisig of keys no session here holds.
pub(super) const DESCRIPTION: &str = "wsh(sortedmulti(2,[bf459b98/48h/0h/1h/2h]xpub6FQezqvpgNUXX9wRvk37K6g5dwYsmZPxFg5uYGtpz35WdL86WkZCjnm8kmZLAe1vLBPdKMFChtToM8dMJyN6wMJHCBYHbwTnTuL547nv6Me/<0;1>/*,[c0344c97/48h/0h/1h/2h]xpub6E9RC8Vah1XEE7R9rLQMDaVpa2sLeSTKHbbyo1W9Tgy6GMKCJhkkDDX5VQ6ZUyidihv6Ky63PCXxpYbnMidLxfnyCLaFKunMXZrD3hz9Vbu/<0;1>/*,[3596be95/48h/0h/1h/2h]xpub6DoQGQA3oRyQNKXDFQ8PEKta8oQaAb2sx9Pt7m5nQHt5ceT1eFJbX9fRwcgLZqWCih4Yu81pgRnFvc8vmhhZgGZWmt86qGFKQTjYYqk7zUw/<0;1>/*))";

/// Invariant: A wallet the session refuses at its sheet's hold is refused where its description was read (Home's Scan, a Krux code's sheet, the Krux tool), with why, and no note is posted.
/// Regression: The refusal was a passing note with no wallet named, and the scan or the sheet that read the description said nothing (F356 point 9).
/// Owner: app
#[test]
fn a_refused_hold_is_said_where_the_description_was_read() {
    let view = TestView::device().with_selftest_passed();
    for by in [ReadBy::HomeScan, ReadBy::KruxSheet, ReadBy::KruxTool] {
        let mut state = start(&view);
        let mut fx = send(&mut state, &view, Msg::Described(Text::of(DESCRIPTION), by));
        let (asked, reply) = changed(fx.changes.remove(0));
        let AnyChange::Session(session::Change::AddWallet(add)) = asked else {
            panic!("the description is added as a wallet");
        };
        let held_back = session::AddRefusal::Unconfirmed(session::Confirm {
            policy: add.policy,
            name: add.name,
            source: add.source,
        });
        let answer = Done::Session(session::Done::AddWallet(Err(held_back)));
        let _ = pumped(&mut state, &view, reply(answer).0);

        let hold = Press::Files(FilesPress::WalletHold);
        assert!(
            sheet_presses(&state, &view).contains(&hold),
            "its sheet is up"
        );
        let mut fx = press(&mut state, &view, FilesPress::WalletHold);
        let (asked, reply) = changed(fx.changes.remove(0));
        assert!(matches!(
            asked,
            AnyChange::Session(session::Change::ConfirmWallet(_))
        ));
        let answer = Done::Session(session::Done::ConfirmWallet(Err(
            faraday_keys::Refusal::Moving,
        )));
        let fx = pumped(&mut state, &view, reply(answer).0);
        assert!(
            matches!(fx.outs.as_slice(), [Out::ScanRefused(to, why)]
                if *to == by && !why.as_str().is_empty()),
            "the refusal goes back to what read it"
        );
        assert!(fx.notes.is_empty(), "and is no passing note");
    }
}
