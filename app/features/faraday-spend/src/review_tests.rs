//! Review's card: each warning the step stands on is drawn in its words and tone, and the table of
//! inputs and outputs marks the wallet's own change.

use faraday_app_test::TestView;
use faraday_bip::bitcoin;
use faraday_kernel::StepFlow;
use faraday_organisms::content::Block;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::ShowFlow;
use faraday_psbt::Level;
use faraday_strings::EN;
use faraday_testkit::{kits, musig_unsigned, registrable, test_seeds, unsigned};

use crate::{Own, Spend, Step};

/// A spend of `bytes` open on its Review step.
pub(crate) fn at_review(tv: &TestView, bytes: Vec<u8>) -> Spend {
    let mut s = Spend::new();
    let _ = s.own(
        Own::Offer {
            name: Text::of("spend.psbt"),
            bytes: Bytes::new(bytes),
        },
        &tv.ctx(),
    );
    assert!(StepFlow::open(&mut s, Step::Transaction));
    s
}

/// The PSBT `bytes` with `f` done to it.
pub(crate) fn tweaked(bytes: &[u8], f: impl FnOnce(&mut bitcoin::Psbt)) -> Vec<u8> {
    let mut psbt =
        faraday_psbt::Psbt::parse_bytes(faraday_app_test::test_compute(), bytes).expect("a PSBT");
    f(psbt.inner_mut());
    psbt.to_bytes()
}

/// What the card says, line by line, with the kind of line it is drawn as: what is lost, a
/// refusal, a caution, a plain line, a hold's label, or a row's headline, supporting line and
/// trailing text.
pub(crate) fn drawn_lines(s: &Spend, tv: &TestView) -> Vec<(&'static str, String)> {
    tv.showing(|view, show| {
        let mut out = Vec::new();
        for block in ShowFlow::card(s, view, show).0 {
            match block {
                Block::Lost(c) => out.push(("lost", c.text.as_str().to_string())),
                Block::Refused(r) => out.push(("refused", r.as_str().to_string())),
                Block::Caution(c) => out.push(("caution", c.text.as_str().to_string())),
                Block::Good(c) => out.push(("good", c.text.as_str().to_string())),
                Block::Heading(h) => out.push(("plain", h.as_str().to_string())),
                Block::Hold(h) => out.push(("hold", h.label.as_str().to_string())),
                Block::Fact { label, value, .. } => {
                    out.push(("fact", format!("{}: {}", label.as_str(), value.as_str())))
                }
                Block::Table(t) => {
                    for r in t.rows {
                        let cells: Vec<&str> = r.cells.iter().map(|c| c.as_str()).collect();
                        out.push(("row", cells.join(" | ")));
                    }
                }
                Block::Rows(rows) => {
                    for r in rows {
                        out.push((
                            "row",
                            format!(
                                "{} | {} | {}",
                                r.headline.as_str(),
                                r.supporting.as_str(),
                                r.trailing.as_ref().map_or("", |t| t.0.as_str())
                            ),
                        ));
                    }
                }
                _ => {}
            }
        }
        out
    })
}

/// Presses the card's drawn button labelled `label`, as a touch on it would.
pub(crate) fn press_drawn(s: &mut Spend, tv: &TestView, label: &str) {
    let press =
        tv.showing(|view, show| {
            ShowFlow::card(s, view, show)
                .0
                .into_iter()
                .find_map(|block| match block {
                    Block::Buttons(buttons) => buttons.into_iter().find_map(|b| {
                        match (b.label.as_str() == label, b.offered) {
                            (true, faraday_organisms::Offered::Yes(p)) => Some(p),
                            _ => None,
                        }
                    }),
                    _ => None,
                })
        });
    match press {
        Some(faraday_present::FlowPress::Own(p)) => {
            let _ = s.own(Own::Press(p), &tv.ctx());
        }
        _ => panic!("no button {label} is drawn and offered"),
    }
}

fn has(lines: &[(&'static str, String)], kind: &str, text: &str) -> bool {
    lines.iter().any(|(k, t)| *k == kind && t == text)
}

/// Invariant: A blocked warning of the transaction is drawn on Review in its own words as what is lost, not only the reason Review stops.
/// Regression: Review shows "does not sign this transaction" and not which input is left unsigned or why, so the person cannot tell what to change in the coordinator.
/// Owner: app
#[test]
fn a_blocked_warning_is_drawn_in_its_words() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let s = at_review(&tv, registrable(&kits()[0]).expect("a spend"));
    let inspection = &s.open().expect("opened").work.inspection;
    let blocked = inspection
        .warnings
        .iter()
        .find(|w| w.level == Level::Blocked)
        .expect("a blocked warning");
    assert_eq!(blocked.kind, faraday_psbt::WarningKind::WalletNotRegistered);
    let said = Text::fill(EN.psbt_warn_wallet_not_registered, &["0"]);
    assert!(has(&drawn_lines(&s, &tv), "lost", said.as_str()));
}

/// Invariant: A danger of the transaction is drawn on Review in its own words as what is lost, with the fee it states.
/// Regression: A fee far above the amount sent shows only "hold to pay this fee", with no figure to hold it against.
/// Owner: app
#[test]
fn a_danger_is_drawn_with_the_fee_it_states() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let bytes = tweaked(&unsigned(&kits()[1]).expect("a spend"), |p| {
        p.unsigned_tx.output[1].value = bitcoin::Amount::from_sat(1_000_000);
    });
    let s = at_review(&tv, bytes);
    let danger = s
        .open()
        .expect("opened")
        .work
        .inspection
        .warnings
        .iter()
        .find(|w| w.level == Level::Danger)
        .cloned()
        .expect("a danger");
    let faraday_psbt::Detail::FeeShare { fee, pct } = danger.detail else {
        panic!("the fee's share expected, got {:?}", danger.detail);
    };
    let said = Text::fill(
        EN.step_review_fee_share,
        &[&fee.to_string(), &pct.to_string()],
    );
    assert!(has(&drawn_lines(&s, &tv), "lost", said.as_str()));
}

/// Invariant: A notice of the transaction is drawn on Review in its own words as a plain line, not as what is lost.
/// Regression: Every warning is drawn alike, so a note about a field this device does not read looks as grave as a danger.
/// Owner: app
#[test]
fn a_notice_is_drawn_as_a_plain_line() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let bytes = tweaked(&unsigned(&kits()[1]).expect("a spend"), |p| {
        p.unknown.insert(
            bitcoin::psbt::raw::Key {
                type_value: 0xf0,
                key: vec![1],
            },
            vec![2],
        );
    });
    let s = at_review(&tv, bytes);
    let lines = drawn_lines(&s, &tv);
    assert!(
        has(&lines, "plain", EN.psbt_warn_unknown_field),
        "{lines:?}"
    );
    assert!(!has(&lines, "lost", EN.psbt_warn_unknown_field));
}

/// Invariant: The table on Review lists the inputs and the outputs with the fee, marks the output that is the wallet's own change, and does not mark one that pays another.
/// Regression: A foreign output is drawn as change, so a payment to someone else is read as money that comes back.
/// Owner: app
#[test]
fn the_table_marks_change_and_not_a_recipient() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let mut s = at_review(&tv, unsigned(&kits()[1]).expect("a spend"));
    press_drawn(&mut s, &tv, EN.step_show_the_table);
    let rows: Vec<String> = drawn_lines(&s, &tv)
        .into_iter()
        .filter(|(k, _)| *k == "row")
        .map(|(_, t)| t)
        .collect();
    let own = format!("{} · {}", EN.step_change, EN.step_verified);
    assert!(
        rows.iter().any(|r| r.starts_with(EN.step_input)),
        "{rows:?}"
    );
    let first = |r: &&String| r.split(" | ").next().unwrap_or("").to_string();
    assert_eq!(
        rows.iter().filter(|r| first(r) == own).count(),
        1,
        "{rows:?}"
    );
    assert_eq!(
        rows.iter().filter(|r| first(r) == EN.step_sends).count(),
        1,
        "{rows:?}"
    );
    assert!(rows.iter().any(|r| r.starts_with(EN.step_fee)), "{rows:?}");
}

/// Invariant: A recipient's address is drawn whole on the smallest panel, in groups of four wrapped onto the lines it needs, its amount at the end of its row: never cut after two lines or ended in an ellipsis.
/// Regression: A 62-character `bc1p` recipient on the 240 by 320 panel is drawn on two lines and ends in an ellipsis, so the tail the person compares is not shown.
/// Owner: app
#[test]
fn a_taproot_recipient_is_drawn_whole_on_the_smallest_panel() {
    let tv = TestView::demo().with_display(240, 320);
    let bytes = tweaked(&musig_unsigned().expect("a spend"), |p| {
        let mut program = vec![0x51, 0x20];
        program.extend_from_slice(&[7; 32]);
        p.unsigned_tx.output[0].script_pubkey = bitcoin::ScriptBuf::from_bytes(program);
    });
    let mut s = at_review(&tv, bytes);
    press_drawn(&mut s, &tv, EN.step_show_the_table);
    let (texts, wanted) = tv.showing(|view, show| {
        let blocks = ShowFlow::card(&s, view, show).0;
        let wanted: Vec<String> = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Table(t) => Some(t),
                _ => None,
            })
            .flat_map(|t| t.rows.iter().map(|r| r.cells[1].as_str().replace(' ', "")))
            .filter(|a| a.starts_with("bc1p") || a.starts_with("tb1p"))
            .collect();
        let texts = faraday_app_test::texts_of((480, 4000), |ui| {
            faraday_organisms::content::draw(
                &faraday_organisms::content::Content(blocks),
                ui,
                (0.0, 0.0, 240.0),
            );
        });
        (texts, wanted)
    });
    let drawn = texts.join("").replace(' ', "");
    assert_eq!(wanted.len(), 1, "{wanted:?}");
    assert!(
        wanted[0].len() >= 62 && drawn.contains(&wanted[0]),
        "{texts:?}"
    );
    let amount = |t: &&String| t.len() == 10 && t.chars().all(|c| c.is_ascii_digit() || c == '.');
    assert!(texts.iter().filter(amount).count() >= 2, "{texts:?}");
}

const OTHER_KEY: &str = "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798";

/// Invariant: A wallet whose key path is another key's states it on Review as a caution at the head of the warnings, in the wallet's own words (F132).
/// Regression: A spend from a `tr()` wallet whose internal key is no key of the wallet reaches Sign saying "No warnings", though that key can spend everything alone.
/// Owner: app
#[test]
fn a_key_path_that_is_another_keys_is_stated_first() {
    let a = "[9a6a2580/48h/1h/0h/3h]tpubDFZk17LmJpm9L6gT3oK6r3TWNni6fVLrkZLCsH2psqckyuuZ5239eePW97oLgikCUJ5zQX4MVVKDp9Yj9DC9wtYyGXkPwLuGeGN78U3ykR2/<0;1>/*";
    let b = "[5d388376/48h/1h/0h/3h]tpubDFcsPThm5auRE692Mr7j53V9NY9Lt3XKuUP6fgJjCbDmECdXthX6jv7Yfy5qZAAxFKndTSS22t6RrxaDTvKTV9beG354SxmaXrvEQVJeBsB/<0;1>/*";
    let c = "[cf2e083d/48h/1h/0h/3h]tpubDFUzvqxLm1V5NfApU15kxXreU4PnLG5nEvhKxw2dAUmfdh1Vfv2V9mxEkU68vF35cMPLBmFkuqRKxUNsGT66VEukLBGRFAuRnHsZjB9xC5U/<0;1>/*";
    let kit = faraday_testkit::TestWallet {
        id: "other-key",
        name: "Other key",
        descriptor: format!("tr({OTHER_KEY},sortedmulti_a(2,{a},{b},{c}))"),
        cosigner: None,
        fee: 1_000,
    };
    let tv = TestView::demo().with_loaded_wallet(kit);
    let mut s = at_review(&tv, unsigned(&kits()[1]).expect("a spend"));
    if let Some(o) = s.open.as_mut() {
        o.work.wallet = Some(0);
    }
    let lines = drawn_lines(&s, &tv);
    let grouped: String = OTHER_KEY
        .as_bytes()
        .chunks(4)
        .map(|g| std::str::from_utf8(g).expect("hex"))
        .collect::<Vec<_>>()
        .join(" ");
    let danger = Text::fill(EN.wallet_key_path_other, &[grouped.as_str()]).to_string();
    // The first line of the warnings: the id's note above them is no warning.
    assert_eq!(
        lines
            .iter()
            .find(|(k, t)| (*k == "caution" || *k == "plain") && t != EN.step_unchanged_by_signing),
        Some(&("caution", danger)),
        "{lines:?}"
    );
    assert!(!has(&lines, "plain", EN.step_no_warnings), "{lines:?}");
}

/// Invariant: A wallet of several keys shows its keys with each one's state on Review while any is not checked, and one line saying every key is checked once none is (F286).
/// Regression: A wallet swapped for one with the same name, shape and fingerprints is signed from with nothing on Review saying two of its keys were never compared.
/// Owner: app
#[test]
fn review_shows_the_keys_while_any_is_not_checked() {
    let (unsigned_bytes, _) = faraday_testkit::spend().expect("the Savings spend");
    let one = TestView::demo()
        .with_key(test_seeds()[1])
        .with_loaded_wallet(kits()[0].clone());
    let s = at_review(&one, unsigned_bytes.clone());
    let lines = drawn_lines(&s, &one);
    let rows = lines
        .iter()
        .filter(|(k, t)| *k == "row" && t.contains(EN.keycheck_unchecked))
        .count();
    assert_eq!(rows, 2, "{lines:?}");
    assert!(
        has(
            &lines,
            "plain",
            Text::fill(EN.keycheck_line_many, &["2"]).as_str()
        ),
        "{lines:?}"
    );
    assert!(!lines.iter().any(|(k, _)| *k == "good"), "{lines:?}");
    // Every key loaded here: none is left to compare.
    let all = TestView::demo()
        .with_key(test_seeds()[0])
        .with_key(test_seeds()[1])
        .with_key(test_seeds()[2])
        .with_loaded_wallet(kits()[0].clone());
    let s = at_review(&all, unsigned_bytes);
    let lines = drawn_lines(&s, &all);
    assert!(has(&lines, "good", EN.keycheck_line_all), "{lines:?}");
    assert!(
        !lines.iter().any(|(_, t)| t.contains(EN.keycheck_unchecked)),
        "{lines:?}"
    );
}

/// Invariant: A wallet that passed its Check step still shows the keys no loaded key vouches for as not checked, with their count: only a key's own tick makes it checked (F286).
/// Regression: The wallet-level flag turns every unheld key green, so Review says "Every key checked" for a wallet whose keys nobody compared.
/// Owner: app
#[test]
fn a_wallet_that_passed_its_check_step_still_shows_its_unchecked_keys() {
    let (unsigned_bytes, _) = faraday_testkit::spend().expect("the Savings spend");
    let tv = TestView::demo()
        .with_key(test_seeds()[1])
        .with_loaded_wallet(kits()[0].clone())
        .with_checked_wallet(kits()[0].id);
    let s = at_review(&tv, unsigned_bytes);
    let lines = drawn_lines(&s, &tv);
    assert!(
        has(
            &lines,
            "plain",
            Text::fill(EN.keycheck_line_many, &["2"]).as_str()
        ),
        "{lines:?}"
    );
    assert!(!lines.iter().any(|(k, _)| *k == "good"), "{lines:?}");
}

/// Invariant: A height lock that holds is a plain line on Review, "Locked until" and the block.
/// Regression: A transaction that cannot be sent before a far block is signed with the lock shown nowhere.
/// Owner: app
#[test]
fn a_height_lock_is_a_line_on_review() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let bytes = tweaked(&unsigned(&kits()[1]).expect("a spend"), |p| {
        p.unsigned_tx.lock_time =
            bitcoin::absolute::LockTime::from_height(900_000).expect("height");
        p.unsigned_tx.input[0].sequence = bitcoin::Sequence::ENABLE_RBF_NO_LOCKTIME;
    });
    let s = at_review(&tv, bytes);
    let lines = drawn_lines(&s, &tv);
    let said = Text::fill(EN.psbt_locktime_block, &["900000"]);
    assert!(
        has(
            &lines,
            "fact",
            &format!("{}: {}", EN.step_locked_until, said.as_str())
        ),
        "{lines:?}"
    );
}

/// Invariant: An output that pays another of the person's wallets says which, under Sends.
/// Regression: A transfer to another wallet reads as a payment to a stranger, so the person cannot tell it from a recipient (main caf3e7142)
/// Owner: app
#[test]
fn a_transfer_names_the_wallet_it_pays() {
    let kits = kits();
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits[0].clone())
        .with_loaded_wallet(kits[1].clone());
    // The Savings spend, its change paid to the Spending wallet's change address instead.
    let donor = tweaked(&unsigned(&kits[1]).expect("a spend"), |_| {});
    let donor = faraday_psbt::Psbt::parse_bytes(faraday_app_test::test_compute(), &donor)
        .expect("a PSBT")
        .inner()
        .clone();
    let bytes = tweaked(&unsigned(&kits[0]).expect("a spend"), |p| {
        p.unsigned_tx.output[1].script_pubkey = donor.unsigned_tx.output[1].script_pubkey.clone();
        p.outputs[1] = donor.outputs[1].clone();
    });
    let mut s = at_review(&tv, bytes);
    press_drawn(&mut s, &tv, EN.step_show_the_table);
    let lines = drawn_lines(&s, &tv);
    let to = format!(
        "{} · {}",
        EN.step_sends,
        Text::fill(EN.step_to_wallet, &["Spending"]).as_str()
    );
    assert!(
        lines
            .iter()
            .any(|(k, t)| *k == "row" && t.starts_with(&format!("{to} | "))),
        "{lines:?}"
    );
}

/// Invariant: Review's table of inputs and outputs is drawn only after its Show the table is pressed, and Hide the table takes it away again.
/// Regression: The table's toggle is gone and every input and output always stands on Review, so the facts and warnings the person must read are pushed below a wall of rows.
/// Owner: app
#[test]
fn the_table_shows_on_show_and_goes_on_hide() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let mut s = at_review(&tv, unsigned(&kits()[1]).expect("a spend"));
    let inputs = |s: &Spend| {
        drawn_lines(s, &tv)
            .iter()
            .filter(|(k, t)| *k == "row" && t.starts_with(EN.step_input))
            .count()
    };
    assert_eq!(inputs(&s), 0, "the table waits for Show");
    press_drawn(&mut s, &tv, EN.step_show_the_table);
    assert!(inputs(&s) > 0, "{:?}", drawn_lines(&s, &tv));
    press_drawn(&mut s, &tv, EN.step_hide_the_table);
    assert_eq!(inputs(&s), 0, "Hide takes the table away");
}

/// Invariant: Review states whether the transaction can be replaced: Replaceable where an input's sequence signals it (BIP 125) or the version is 3 (BIP 431), Not signalled otherwise.
/// Regression: Review says nothing of replacement, so a person cannot tell a payment the coordinator may later replace from a final one.
/// Owner: app
#[test]
fn review_says_whether_the_transaction_is_replaceable() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let base = unsigned(&kits()[1]).expect("a spend");
    let row = |bytes: Vec<u8>| {
        let s = at_review(&tv, bytes);
        let lines = drawn_lines(&s, &tv);
        lines
            .iter()
            .find(|(k, t)| *k == "fact" && t.starts_with(EN.step_replacement))
            .map(|(_, t)| t.clone())
            .unwrap_or_else(|| panic!("no replacement row: {lines:?}"))
    };
    let at = |value: &str| format!("{}: {value}", EN.step_replacement);
    let final_ = tweaked(&base, |p| {
        p.unsigned_tx.version = bitcoin::transaction::Version::TWO;
        for i in &mut p.unsigned_tx.input {
            i.sequence = bitcoin::Sequence::MAX;
        }
    });
    assert_eq!(row(final_.clone()), at(EN.step_not_signalled));
    let signalled = tweaked(&final_, |p| {
        p.unsigned_tx.input[0].sequence = bitcoin::Sequence::ENABLE_RBF_NO_LOCKTIME;
    });
    assert_eq!(row(signalled), at(EN.step_replaceable));
    let v3 = tweaked(&final_, |p| {
        p.unsigned_tx.version = bitcoin::transaction::Version(3);
    });
    assert_eq!(row(v3), at(EN.step_replaceable));
}

/// Invariant: Before signing, Review states the transaction's id only where signing cannot change it (every input spends a native SegWit or Taproot output) and says so; where an input's spent output is not stated, it says the id is not known until signed and shows none.
/// Regression: Review shows the unsigned transaction's id for a spend whose signatures change it, so the person follows an id the network never sees.
/// Owner: app
#[test]
fn review_states_the_txid_only_where_signing_leaves_it() {
    let tv = TestView::demo().with_key(test_seeds()[0]);
    let base = unsigned(&kits()[1]).expect("a spend");
    let txid = faraday_psbt::Psbt::parse_bytes(faraday_app_test::test_compute(), &base)
        .expect("a PSBT")
        .unsigned_tx()
        .compute_txid()
        .to_string();
    let lines = drawn_lines(&at_review(&tv, base.clone()), &tv);
    assert!(
        has(&lines, "fact", &format!("{}: {txid}", EN.spend_panel_txid)),
        "{lines:?}"
    );
    assert!(
        has(&lines, "plain", EN.step_unchanged_by_signing),
        "{lines:?}"
    );
    let unstated = tweaked(&base, |p| {
        for i in &mut p.inputs {
            i.witness_utxo = None;
            i.non_witness_utxo = None;
        }
    });
    let lines = drawn_lines(&at_review(&tv, unstated), &tv);
    assert!(
        has(
            &lines,
            "fact",
            &format!("{}: {}", EN.spend_panel_txid, EN.step_not_known_until)
        ),
        "{lines:?}"
    );
    assert!(!lines.iter().any(|(_, t)| t.contains(&txid)), "{lines:?}");
}

/// Invariant: Check lists the spend's wallet's first addresses, receive 0/0 and 0/1 and change 1/0 on the mode's network, under their labels in that order, and the wallet fact names the wallet with its shape.
/// Regression: Check shows only a line about addresses and none of them, so the person has nothing to compare with the online wallet before signing.
/// Owner: app
#[test]
fn check_lists_the_wallets_first_addresses() {
    let kit = kits()[1].clone();
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kit.clone());
    let mut s = at_review(&tv, unsigned(&kit).expect("a spend"));
    assert!(StepFlow::open(&mut s, Step::Check));
    let (labels, addresses, facts) = tv.showing(|view, show| {
        let (mut labels, mut addresses, mut facts) = (Vec::new(), Vec::new(), Vec::new());
        for block in ShowFlow::card(&s, view, show).0 {
            match block {
                Block::Address(a, _) => {
                    labels.push(a.label.as_str().to_string());
                    addresses.push(a.address.as_str().replace(' ', ""));
                }
                Block::Fact { label, value, .. } => {
                    facts.push(format!("{}: {}", label.as_str(), value.as_str()));
                }
                _ => {}
            }
        }
        (labels, addresses, facts)
    });
    assert_eq!(
        labels,
        [EN.step_receive_0_0, EN.step_receive_0_1, EN.step_change_1_0]
    );
    // The wallet's own addresses on the mode's network, at receive 0/0 and 0/1 and change 1/0.
    let c = faraday_app_test::test_compute();
    let policy =
        faraday_bip::policy::WalletPolicy::from_descriptor(c, &kit.descriptor).expect("a wallet");
    let network = tv.ctx().view.mode.network;
    let want: Vec<String> = [(false, 0), (false, 1), (true, 0)]
        .into_iter()
        .map(|(change, i)| {
            policy
                .address_at(c, network, change, i)
                .expect("an address")
                .to_string()
        })
        .collect();
    assert_eq!(addresses, want);
    let shape = Text::fill(EN.wallet_single_key, &[EN.wallet_native_segwit]);
    assert!(
        facts.iter().any(|f| f.ends_with(shape.as_str())),
        "{facts:?}"
    );
}
