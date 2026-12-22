//! The register sheet: what it draws, what its hold sends to the session, and what is said once
//! the wallet is in.

use faraday_app_test::TestView;
use faraday_kernel::session::{AddRefusal, Confirm, WalletSource};
use faraday_kernel::shared::AnyChange;
use faraday_kernel::shared::session::{Change, Done};
use faraday_kernel::{FlowFx, StepFlow, WalletId, Worded};
use faraday_organisms::Offered;
use faraday_organisms::content::Block;
use faraday_port::bytes::Bytes;
use faraday_present::{FlowPress, ShowFlow};
use faraday_testkit::{kits, registrable, test_seeds};

use crate::register::Mark;
use crate::{Own, Press, Said, Spend};

fn offered(tv: &TestView, name: &str) -> Spend {
    let mut s = Spend::new();
    let _ = s.own(
        Own::Offer {
            name: faraday_port::Text::of(name),
            bytes: Bytes::new(registrable(&kits()[0]).expect("a PSBT with its cosigners' keys")),
        },
        &tv.ctx(),
    );
    // Register is offered on Review, the Transaction step.
    assert!(StepFlow::open(&mut s, crate::Step::Transaction));
    s
}

/// What stands on the screen: the register sheet's body and its foot's buttons while the sheet is
/// open (the template places it as the flow's dialog), else the step's card.
fn standing<'s>(
    s: &'s Spend,
    view: &faraday_kernel::View<'s>,
    show: &faraday_kernel::Show<'s>,
) -> Vec<Block<'s, FlowPress<crate::Step, Press>>> {
    match faraday_present::register_sheet_of(s, view, show) {
        Some(dialog) => {
            let mut blocks = dialog.sheet.body.0;
            blocks.push(Block::Buttons(dialog.sheet.foot.items));
            blocks
        }
        None => ShowFlow::card(s, view, show).0,
    }
}

/// The presses that stand, live or refused.
fn drawn(s: &Spend, tv: &TestView) -> Vec<Press> {
    tv.showing(|view, show| {
        let mut out = Vec::new();
        let mut push = |o: Offered<FlowPress<crate::Step, Press>>| {
            if let Offered::Yes(FlowPress::Own(p)) | Offered::Refused(FlowPress::Own(p), _) = o {
                out.push(p);
            }
        };
        for block in standing(s, view, show) {
            match block {
                Block::Buttons(list) => list.into_iter().for_each(|b| push(b.offered)),
                Block::Rows(rows) => rows.into_iter().for_each(|r| push(r.offered)),
                Block::Hold(h) => push(h.offered),
                Block::Field(f) => push(f.offered),
                _ => {}
            }
        }
        out
    })
}

/// What a press sends the session, as its change.
fn changes(fx: FlowFx<Spend>) -> Vec<(AnyChange, faraday_kernel::ChangeReply<crate::Msg>)> {
    faraday_app_test::seen(fx)
        .changes
        .into_iter()
        .map(faraday_app_test::changed)
        .collect()
}

fn press(s: &mut Spend, tv: &TestView, p: Press) -> FlowFx<Spend> {
    assert!(
        drawn(s, tv).contains(&p),
        "a press the screen does not draw"
    );
    s.own(Own::Press(p), &tv.ctx())
}

/// Invariant: A PSBT that carries every cosigner's key draws Register, the sheet it opens draws each cosigner's key with Yours where a loaded key is that cosigner, a tick where nothing vouches for it, the checksum, the hold and Cancel, and a PSBT with no cosigner keys draws no Register.
/// Regression: Register is drawn for a spend with nothing to register, or the sheet lacks the keys the person is to compare, so a wallet is registered without its keys read.
/// Owner: app
#[test]
fn the_register_sheet_draws_each_cosigners_key_and_its_mark() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let mut s = offered(&tv, "savings-unsigned.psbt");
    assert!(drawn(&s, &tv).contains(&Press::RegisterOpen));
    let _ = press(&mut s, &tv, Press::RegisterOpen);
    let rows = s
        .open()
        .expect("opened")
        .work
        .register
        .as_ref()
        .expect("sheet")
        .rows
        .clone()
        .expect("rows");
    let marks: Vec<Mark> = rows.keys.iter().map(|k| k.mark).collect();
    assert_eq!(marks, [Mark::Unchecked, Mark::Unchecked, Mark::Yours]);
    assert!(!rows.checksum.is_empty());
    let on_sheet = drawn(&s, &tv);
    assert!(on_sheet.contains(&Press::RegisterHold));
    assert!(on_sheet.contains(&Press::RegisterCancel));
    assert!(on_sheet.contains(&Press::RegisterField));
    // Only a key nothing vouches for is ticked: the loaded key's row offers no tick.
    assert!(!on_sheet.contains(&Press::RegisterTick(2)));
    assert!(on_sheet.contains(&Press::RegisterTick(0)));
    let _ = press(&mut s, &tv, Press::RegisterCancel);
    assert!(s.open().expect("opened").work.register.is_none());
    // A PSBT that carries no cosigner keys offers no sheet.
    let bare = {
        let mut s = Spend::new();
        let _ = s.own(
            Own::Offer {
                name: faraday_port::Text::of("pay.psbt"),
                bytes: Bytes::new(faraday_testkit::unsigned(&kits()[0]).expect("a spend")),
            },
            &tv.ctx(),
        );
        assert!(StepFlow::open(&mut s, crate::Step::Transaction));
        s
    };
    assert!(!drawn(&bare, &tv).contains(&Press::RegisterOpen));
}

/// Invariant: The hold on the register sheet is the wallet's one confirmation: the session is asked to add the wallet as the sheet's name and the PSBT's file name give it, a refusal that the wallet is unconfirmed is answered by confirming it at once, and the sheet closes and says so once the session has it; with no key of the wallet loaded no sheet is offered.
/// Regression: The hold asks for a second confirmation sheet, or the wallet is added with a key the person never compared, or a hold with none of the person's keys registers a wallet that signs nothing.
/// Owner: app
#[test]
fn the_hold_registers_and_confirms_the_wallet_at_once() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let mut s = offered(&tv, "savings-unsigned.psbt");
    let _ = press(&mut s, &tv, Press::RegisterOpen);
    let _ = press(&mut s, &tv, Press::RegisterTick(0));
    let mut sent = changes(press(&mut s, &tv, Press::RegisterHold));
    assert_eq!(sent.len(), 1, "one wallet to add expected");
    let (any, reply) = sent.remove(0);
    let AnyChange::Session(Change::AddWallet(add)) = any else {
        panic!("a wallet to add expected");
    };
    assert_eq!(
        add.name.as_ref().map(|n| n.as_str()),
        Some("Savings Unsigned")
    );
    assert!(matches!(&add.source, WalletSource::Named(n) if n.as_str() == "savings-unsigned.psbt"));
    // The session wants the wallet confirmed: the hold was that confirmation.
    let confirm = Confirm {
        policy: add.policy,
        name: add.name,
        source: add.source,
    };
    let (msg, _) = reply(faraday_kernel::shared::Done::Session(Done::AddWallet(Err(
        AddRefusal::Unconfirmed(confirm),
    ))));
    let faraday_kernel::FlowMsg::Own(own) = msg else {
        panic!("an own message");
    };
    let next = changes(s.own(own, &tv.ctx()));
    assert!(matches!(
        &next[..],
        [(AnyChange::Session(Change::ConfirmWallet(_)), _)]
    ));
    // Once the session has it, the sheet closes and the keys not checked are said.
    let told = faraday_app_test::seen(s.own(Own::Confirmed(Ok(WalletId::minted(0))), &tv.ctx()));
    assert!(s.open().expect("opened").work.register.is_none());
    assert_eq!(told.notes.len(), 1);
    // The key ticked on the sheet goes to the wallets' key checks, against the wallet asked.
    match &told.outs[..] {
        [crate::Out::Ticked { wallet, ticks, .. }] => {
            assert_eq!(*wallet, WalletId::minted(0));
            assert_eq!(ticks, &[true, false, false]);
        }
        other => panic!("the ticks expected: {}", other.len()),
    }
    // No key of the wallet is loaded: nothing offers the sheet, so no hold can register it.
    let none = TestView::demo();
    let s = offered(&none, "savings-unsigned.psbt");
    assert!(!drawn(&s, &none).contains(&Press::RegisterOpen));
}

/// Invariant: What is said of a registered wallet counts the keys nothing vouches for, as the wallets' keycheck says it.
/// Regression: A wallet registered with two keys not compared is said to be simply registered.
/// Owner: app
#[test]
fn a_registered_wallet_says_how_many_keys_are_not_checked() {
    let said = |unchecked| Said::Registered {
        name: faraday_port::Text::of("Savings"),
        unchecked,
    };
    let words = |s: &Said| {
        faraday_app_test::with_show(|show| match s.words(show) {
            faraday_kernel::Line::Fixed(t) => t.to_string(),
            faraday_kernel::Line::Filled(t) => t.to_string(),
        })
    };
    let line = |line: &str, with: &[&str]| faraday_port::Text::fill(line, with).to_string();
    let en = &faraday_strings::EN;
    assert_eq!(words(&said(0)), line(en.register_added, &["Savings"]));
    assert_eq!(
        words(&said(1)),
        line(en.keycheck_registered_one, &["Savings"])
    );
    assert_eq!(
        words(&said(2)),
        line(en.keycheck_registered_many, &["Savings", "2"])
    );
}

/// What stands of the keys: each row's headline and state, and each whole extended key.
fn keys_drawn(s: &Spend, tv: &TestView) -> (Vec<String>, Vec<String>) {
    tv.showing(|view, show| {
        let (mut rows, mut keys) = (Vec::new(), Vec::new());
        for block in standing(s, view, show) {
            match block {
                Block::Rows(list) => rows.extend(
                    list.iter()
                        .map(|r| format!("{} | {}", r.headline.as_str(), r.supporting.as_str())),
                ),
                Block::Address(a, _) => keys.push(a.address.as_str().replace(' ', "")),
                _ => {}
            }
        }
        (rows, keys)
    })
}

/// Invariant: The register sheet draws every cosigner's extended key whole under its row, and a press on a key nothing vouches for ticks it Checked by you and a second press unticks it; the loaded key's own row stays Yours.
/// Regression: The sheet names the keys by fingerprint alone, or a tick does not show, so the person registers a wallet without comparing the keys themselves.
/// Owner: app
#[test]
fn the_register_sheet_draws_each_key_whole_and_its_tick() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let mut s = offered(&tv, "savings-unsigned.psbt");
    let _ = press(&mut s, &tv, Press::RegisterOpen);
    let xpubs: Vec<String> = s
        .open()
        .expect("opened")
        .work
        .inspection
        .register
        .as_ref()
        .expect("an offer")
        .cosigners
        .iter()
        .map(|k| k.xpub.to_string())
        .collect();
    let (rows, keys) = keys_drawn(&s, &tv);
    assert_eq!(keys.len(), 3, "{keys:?}");
    for x in &xpubs {
        assert!(keys.contains(x), "{x} not drawn whole: {keys:?}");
    }
    let state = |rows: &[String], i: usize| rows[i].rsplit(" | ").next().unwrap_or("").to_string();
    assert_eq!(state(&rows, 0), faraday_strings::EN.keycheck_unchecked);
    assert_eq!(state(&rows, 2), faraday_strings::EN.mscheck_yours);
    let _ = press(&mut s, &tv, Press::RegisterTick(0));
    let (rows, _) = keys_drawn(&s, &tv);
    assert_eq!(state(&rows, 0), faraday_strings::EN.keycheck_checked);
    let _ = press(&mut s, &tv, Press::RegisterTick(0));
    let (rows, _) = keys_drawn(&s, &tv);
    assert_eq!(state(&rows, 0), faraday_strings::EN.keycheck_unchecked);
}

/// Invariant: A press on the extended key of a key nothing vouches for ticks it, as a press on its row does (the whole entry is the press, DESIGN §4 Key block); the loaded key's extended key takes no press.
/// Regression: Only the row above the key takes the tick, so the person who compares the key on the cosigner's device and presses it sees nothing happen.
/// Owner: app
#[test]
fn a_press_on_the_extended_key_ticks_it() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let mut s = offered(&tv, "savings-unsigned.psbt");
    let _ = press(&mut s, &tv, Press::RegisterOpen);
    // Each extended key's live press, in the order the sheet draws them.
    let key_presses = |s: &Spend| -> Vec<Option<Press>> {
        tv.showing(|view, show| {
            standing(s, view, show)
                .into_iter()
                .filter_map(|block| match block {
                    Block::Address(_, Offered::Yes(FlowPress::Own(p))) => Some(Some(p)),
                    Block::Address(..) => Some(None),
                    _ => None,
                })
                .collect()
        })
    };
    let drawn = key_presses(&s);
    assert_eq!(drawn.len(), 3, "one extended key a cosigner");
    assert!(drawn[2].is_none(), "the loaded key's own takes no press");
    let Some(p) = drawn[0].clone() else {
        panic!("the first key's extended key takes no press");
    };
    let _ = s.own(Own::Press(p), &tv.ctx());
    let (rows, _) = keys_drawn(&s, &tv);
    assert!(
        rows[0].ends_with(faraday_strings::EN.keycheck_checked),
        "{rows:?}"
    );
}

/// The name the register sheet's field draws now.
fn field_text(s: &Spend, tv: &TestView) -> String {
    tv.showing(|view, show| {
        standing(s, view, show)
            .into_iter()
            .find_map(|b| match b {
                Block::Field(f) => Some(f.text.as_str().to_owned()),
                _ => None,
            })
            .expect("the sheet draws its name field")
    })
}

fn typed(s: &mut Spend, tv: &TestView, key: faraday_port::event::Key) {
    let typed = faraday_port::event::Typed {
        key,
        by: faraday_port::event::KeyBy::Hardware,
    };
    let _ = s.own(Own::Press(Press::RegisterKey(typed)), &tv.ctx());
}

/// Invariant: The register sheet's wallet name is a plain field of the text-field part: pressed it takes the typing, Left and Delete work at the caret, a press on its words places the caret, and what it draws is what the wallet is named.
/// Regression: The name was a string the sheet pushed characters onto, so a caret key did nothing and a press on the words only focused the field.
/// Owner: app
#[test]
fn the_register_sheets_name_takes_a_caret_a_delete_and_a_press() {
    use faraday_port::event::Key;
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let mut s = offered(&tv, "savings-unsigned.psbt");
    let _ = press(&mut s, &tv, Press::RegisterOpen);
    assert_eq!(field_text(&s, &tv), "Savings Unsigned");
    let _ = press(&mut s, &tv, Press::RegisterField);
    typed(&mut s, &tv, Key::Left);
    typed(&mut s, &tv, Key::Left);
    typed(&mut s, &tv, Key::Delete);
    assert_eq!(field_text(&s, &tv), "Savings Unsignd");
    let at_start = faraday_text_field::Press::placed(0, false, false);
    let _ = s.own(Own::Press(Press::RegisterName(at_start)), &tv.ctx());
    typed(&mut s, &tv, Key::Char('Z'));
    assert_eq!(field_text(&s, &tv), "ZSavings Unsignd");
}

/// Invariant: While the register sheet's name is typed on the small panel its field is the first thing under the sheet's headline, above the keyboard, and Enter brings back what stood over it; a wide window keeps it all while typing.
/// Regression: The wallet's shape and its readings stayed over the field, so the name being typed was under the on-screen keyboard.
/// Owner: app
#[test]
fn the_name_typed_on_the_small_panel_stands_first_on_the_register_sheet() {
    use faraday_port::event::Key;
    // The sheet's name is its headline; what comes under it is the field or the shape.
    let first_is_field = |s: &Spend, tv: &TestView| {
        tv.showing(|view, show| matches!(standing(s, view, show).get(1), Some(Block::Field(_))))
    };
    for (width, height, dpi, small) in [(480, 640, 286, true), (1600, 1100, 160, false)] {
        let tv = TestView::device()
            .with_key(test_seeds()[0])
            .with_display(width, height)
            .with_dpi(dpi);
        let mut s = offered(&tv, "savings-unsigned.psbt");
        let _ = press(&mut s, &tv, Press::RegisterOpen);
        assert!(!first_is_field(&s, &tv), "{width}: the shape stands first");
        let _ = press(&mut s, &tv, Press::RegisterField);
        assert_eq!(first_is_field(&s, &tv), small, "{width}: while typing");
        typed(&mut s, &tv, Key::Enter);
        assert!(!first_is_field(&s, &tv), "{width}: typing ended");
    }
}

/// The errors the fields that stand draw.
fn field_errors(s: &Spend, tv: &TestView) -> Vec<String> {
    tv.showing(|view, show| {
        standing(s, view, show)
            .into_iter()
            .filter_map(|block| match block {
                Block::Field(f) => f.error.map(|e| e.as_str().to_string()),
                _ => None,
            })
            .collect()
    })
}

/// The register sheet opened by its press, the first key nothing vouches for ticked, and the
/// hold pressed: the session's reply to the wallet it asks to add.
fn held(s: &mut Spend, tv: &TestView) -> faraday_kernel::ChangeReply<crate::Msg> {
    let _ = press(s, tv, Press::RegisterOpen);
    let _ = press(s, tv, Press::RegisterTick(0));
    let mut sent = changes(press(s, tv, Press::RegisterHold));
    assert_eq!(sent.len(), 1, "one wallet to add expected");
    sent.remove(0).1
}

/// Invariant: A wallet the session refuses to add leaves the register sheet open with the refusal said on it and the hold offered again; nothing is said as registered and no tick goes to the wallets.
/// Regression: A refused register closed the sheet as if the wallet were in, or said nothing of why.
/// Owner: app
#[test]
fn a_refused_register_stays_on_the_sheet_and_says_why() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let mut s = offered(&tv, "savings-unsigned.psbt");
    let reply = held(&mut s, &tv);
    let taken = faraday_port::Text::of("Savings Unsigned");
    let (msg, _) = reply(faraday_kernel::shared::Done::Session(Done::AddWallet(Err(
        AddRefusal::Refused(faraday_keys::Refusal::NameTaken(taken.clone())),
    ))));
    let faraday_kernel::FlowMsg::Own(own) = msg else {
        panic!("an own message");
    };
    let told = faraday_app_test::seen(s.own(own, &tv.ctx()));
    assert!(told.notes.is_empty());
    assert!(told.outs.is_empty());
    let said = faraday_port::Text::fill(
        faraday_strings::EN.wallet_file_name_taken,
        &[taken.as_str()],
    );
    assert_eq!(field_errors(&s, &tv), [said.as_str().to_string()]);
    assert!(drawn(&s, &tv).contains(&Press::RegisterHold));
}

/// Invariant: A lock while the register sheet is open leaves nothing of it: the session's answer to a hold made before the lock says nothing and sends no tick, and the same PSBT opened again shows Register with the sheet closed.
/// Regression: The sheet, its name or its ticks outlived a lock, or a late answer sent the wallets ticks the person made before it.
/// Owner: app
#[test]
fn a_lock_leaves_nothing_of_the_register_sheet() {
    use faraday_kernel::AtLock as _;
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let mut s = offered(&tv, "savings-unsigned.psbt");
    let reply = held(&mut s, &tv);
    s.at_lock();
    let (msg, _) = reply(faraday_kernel::shared::Done::Session(Done::AddWallet(Ok(
        WalletId::minted(0),
    ))));
    let faraday_kernel::FlowMsg::Own(own) = msg else {
        panic!("an own message");
    };
    let told = faraday_app_test::seen(s.own(own, &tv.ctx()));
    assert!(told.notes.is_empty());
    assert!(told.outs.is_empty());
    let _ = s.own(
        Own::Offer {
            name: faraday_port::Text::of("savings-unsigned.psbt"),
            bytes: Bytes::new(registrable(&kits()[0]).expect("a PSBT with its cosigners' keys")),
        },
        &tv.ctx(),
    );
    assert!(StepFlow::open(&mut s, crate::Step::Transaction));
    let on_card = drawn(&s, &tv);
    assert!(on_card.contains(&Press::RegisterOpen));
    assert!(!on_card.contains(&Press::RegisterHold));
}
