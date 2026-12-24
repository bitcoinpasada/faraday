//! Review's card: each warning the step stands on is drawn in its words and tone, and the table of
//! inputs and outputs marks the wallet's own change.

use faraday_app_test::TestView;
use faraday_bip::bitcoin;
use faraday_kernel::{Feature, StepFlow, route};
use faraday_organisms::content::Block;
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_present::{FlowPress, ShowFlow};
use faraday_psbt::Level;
use faraday_strings::EN;
use faraday_testkit::{kits, musig_unsigned, registrable, test_seeds, unsigned};

use crate::finish_tests::{P, frame};
use crate::sign_tests::{continue_offered, offered_flow, tap_continue};
use crate::{Own, Spend, State, Step};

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

/// Invariant: Every output on Review says where its amount goes: one whose script has no address form (data, a bare multisig, an empty script) is named by its script, whole in the table and cut short in the line under Transaction, beside a normal output's address.
/// Regression: The table lists "Sends" and an amount with nothing between them for such an output, so money leaves with no destination shown.
/// Owner: app
#[test]
fn an_output_with_no_address_is_named_by_its_script() {
    let key = |byte: u8| [vec![0x21, 0x02], vec![byte; 32]].concat();
    let multisig = [vec![0x51], key(0x11), key(0x22), vec![0x52, 0xae]].concat();
    let data = [vec![0x6a, 0x04], b"note".to_vec()].concat();
    for script in [data, multisig, Vec::new()] {
        let tv = TestView::demo();
        let bytes = tweaked(&musig_unsigned().expect("a spend"), |p| {
            p.unsigned_tx.output[0].script_pubkey = bitcoin::ScriptBuf::from_bytes(script.clone());
            let other = bitcoin::TxOut {
                value: bitcoin::Amount::from_sat(1_000),
                script_pubkey: bitcoin::ScriptBuf::from_bytes(
                    [vec![0x00, 0x14], vec![7; 20]].concat(),
                ),
            };
            p.unsigned_tx.output.push(other);
            p.outputs.push(bitcoin::psbt::Output::default());
        });
        let mut s = at_review(&tv, bytes);
        press_drawn(&mut s, &tv, EN.step_show_the_table);
        let hex = faraday_crypto::hex::encode_string(&script);
        let whole = Text::fill(EN.psbt_nonstandard_script, &[&hex]);
        let squeezed = |t: &str| t.replace(' ', "");
        let lines = drawn_lines(&s, &tv);
        let to: Vec<String> = lines
            .iter()
            .filter(|(k, t)| *k == "row" && t.starts_with(EN.step_sends))
            .map(|(_, t)| squeezed(t.split(" | ").nth(1).unwrap_or("")))
            .collect();
        assert!(to.contains(&squeezed(whole.as_str())), "{to:?}");
        assert!(to.iter().all(|t| !t.is_empty()), "{to:?}");
        // The words themselves are never cut into groups.
        let words = EN.psbt_nonstandard_script.trim_end_matches("{}").trim_end();
        assert!(lines.iter().any(|(_, t)| t.contains(words)), "{lines:?}");
    }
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

/// Invariant: Review states whether the transaction can be replaced: Replaceable where an input's sequence signals it (BIP 125), Not signalled where none does.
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
}

/// Invariant: Before signing, Review states the transaction's id only where signing cannot change it (every input spends a stated native SegWit or Taproot output) and says so; where any input spends a legacy or wrapped output, or one not stated, alone or beside native inputs, it says the id is not known until signed and shows none.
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
    // Review of `bytes` says the id is not known until signed, says nothing of it being
    // unchanged, and shows the unsigned id nowhere.
    let not_known = |bytes: Vec<u8>, case: &str| {
        let unsigned_id = faraday_psbt::Psbt::parse_bytes(faraday_app_test::test_compute(), &bytes)
            .expect("a PSBT")
            .unsigned_tx()
            .compute_txid()
            .to_string();
        let lines = drawn_lines(&at_review(&tv, bytes), &tv);
        assert!(
            has(
                &lines,
                "fact",
                &format!("{}: {}", EN.spend_panel_txid, EN.step_not_known_until)
            ),
            "{case}: {lines:?}"
        );
        assert!(
            !has(&lines, "plain", EN.step_unchanged_by_signing),
            "{case}: {lines:?}"
        );
        assert!(
            !lines.iter().any(|(_, t)| t.contains(&unsigned_id)),
            "{case}: {lines:?}"
        );
    };
    let unstated = tweaked(&base, |p| {
        for i in &mut p.inputs {
            i.witness_utxo = None;
            i.non_witness_utxo = None;
        }
    });
    not_known(unstated, "every spent output unstated");
    // A stated legacy (P2PKH) and a stated wrapped (P2SH-P2WPKH) output: the scriptSig that
    // signing fills is in what the id is taken over (BIP 141).
    let legacy =
        bitcoin::ScriptBuf::from_bytes([&[0x76, 0xa9, 0x14][..], &[7; 20], &[0x88, 0xac]].concat());
    let wrapped = bitcoin::ScriptBuf::from_bytes([&[0xa9, 0x14][..], &[7; 20], &[0x87]].concat());
    assert!(legacy.is_p2pkh() && wrapped.is_p2sh());
    let stated = |p: &mut bitcoin::Psbt, i: usize, script: Option<&bitcoin::ScriptBuf>| {
        let value = p.inputs[i]
            .witness_utxo
            .as_ref()
            .map_or(bitcoin::Amount::from_sat(10_000), |o| o.value);
        p.inputs[i].non_witness_utxo = None;
        p.inputs[i].witness_utxo = script.map(|s| bitcoin::TxOut {
            value,
            script_pubkey: s.clone(),
        });
    };
    // A second input beside the PSBT's own native SegWit ones, spending `script` (or an output
    // it does not state).
    let beside_native = |script: Option<&bitcoin::ScriptBuf>| {
        tweaked(&base, |p| {
            let mut txin = p.unsigned_tx.input[0].clone();
            txin.previous_output.vout += 1000;
            p.unsigned_tx.input.push(txin);
            p.inputs.push(p.inputs[0].clone());
            let last = p.inputs.len() - 1;
            stated(p, last, script);
        })
    };
    for (script, name) in [(&legacy, "legacy"), (&wrapped, "wrapped")] {
        let alone = tweaked(&base, |p| {
            for i in 0..p.inputs.len() {
                stated(p, i, Some(script));
            }
        });
        not_known(alone, &format!("{name} alone"));
        not_known(
            beside_native(Some(script)),
            &format!("{name} beside a native input"),
        );
    }
    not_known(beside_native(None), "an unstated input beside a native one");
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
    let flow = continued_to_check(&tv, unsigned(&kit).expect("a spend"));
    let (labels, addresses, facts) = tv.showing(|view, show| {
        let (mut labels, mut addresses, mut facts) = (Vec::new(), Vec::new(), Vec::new());
        for block in ShowFlow::card(flow.inner(), view, show).0 {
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

/// Invariant: Check says over the wallet's first addresses how many of its keys nothing vouches for, as the wallet's card does, and says nothing once every key is loaded here.
/// Regression: The addresses of a wallet whose keys nobody had compared were shown with no caution, so another's key in the description went unseen.
/// Owner: app
#[test]
fn check_says_how_many_keys_the_addresses_rest_on_unchecked() {
    let (unsigned_bytes, _) = faraday_testkit::spend().expect("the Savings spend");
    let cautions = |tv: &TestView| {
        let flow = continued_to_check(tv, unsigned_bytes.clone());
        tv.showing(|view, show| {
            ShowFlow::card(flow.inner(), view, show)
                .0
                .into_iter()
                .filter_map(|b| match b {
                    Block::Caution(c) => Some(c.text.as_str().to_string()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
    };
    let one = TestView::demo()
        .with_key(test_seeds()[1])
        .with_loaded_wallet(kits()[0].clone());
    assert_eq!(
        cautions(&one),
        [Text::fill(EN.keycheck_receive_many, &["2"]).as_str()]
    );
    let all = TestView::demo()
        .with_key(test_seeds()[0])
        .with_key(test_seeds()[1])
        .with_key(test_seeds()[2])
        .with_loaded_wallet(kits()[0].clone());
    assert!(cautions(&all).is_empty());
}

/// The flow of `bytes` offered and taken to Check by the drawn Continue of each step before it.
fn continued_to_check(tv: &TestView, bytes: Vec<u8>) -> crate::State {
    let mut flow = crate::sign_tests::offered_flow(tv, bytes);
    for _ in 0..8 {
        if flow.inner().at() == Step::Check {
            return flow;
        }
        crate::sign_tests::tap_continue(&mut flow, tv);
    }
    panic!("Continue never reached Check");
}

/// The addresses the card draws, without the spaces that group them.
fn addresses_drawn(s: &Spend, tv: &TestView) -> Vec<String> {
    tv.showing(|view, show| {
        ShowFlow::card(s, view, show)
            .0
            .into_iter()
            .filter_map(|block| match block {
                Block::Address(a, _) => Some(a.address.as_str().replace(' ', "")),
                _ => None,
            })
            .collect()
    })
}

/// Invariant: Check's first addresses are the spend's wallet's as the session holds it now: reached by its drawn Continue with no wallet loaded it says there is no wallet and lists none; once the wallet comes it lists that wallet's receive 0/0 and 0/1 and change 1/0; once the wallet goes it lists none of them again.
/// Regression: Check works its addresses out once and keeps them, so it shows a wallet's addresses after that wallet left the session, or says there is no wallet with one loaded, while the person compares them with the online wallet before signing.
/// Owner: app
#[test]
fn checks_addresses_follow_the_spends_wallet() {
    use faraday_kernel::session::Changed;
    use faraday_kernel::shared::Changed as Shared;
    let kit = kits()[1].clone();
    let mut key_only = TestView::demo().with_key(test_seeds()[0]);
    let mut flow = continued_to_check(&key_only, unsigned(&kit).expect("a spend"));
    let lines = drawn_lines(flow.inner(), &key_only);
    assert!(has(&lines, "plain", EN.step_no_wallet_to_show), "{lines:?}");
    assert!(addresses_drawn(flow.inner(), &key_only).is_empty());
    // The wallet comes: Check lists its first addresses.
    let mut loaded = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kit.clone());
    loaded.edit_session();
    let came = Shared::Session(Changed::WalletCame(faraday_kernel::WalletId::minted(0)));
    let _ = <Spend as faraday_kernel::Feature>::notice(
        &mut flow,
        &faraday_kernel::Notice::Shared(&came),
        &loaded.ctx(),
    );
    assert_eq!(flow.inner().at(), Step::Check);
    let c = faraday_app_test::test_compute();
    let policy =
        faraday_bip::policy::WalletPolicy::from_descriptor(c, &kit.descriptor).expect("a wallet");
    let network = loaded.ctx().view.mode.network;
    let want: Vec<String> = [(false, 0), (false, 1), (true, 0)]
        .into_iter()
        .map(|(change, i)| {
            policy
                .address_at(c, network, change, i)
                .expect("an address")
                .to_string()
        })
        .collect();
    assert_eq!(addresses_drawn(flow.inner(), &loaded), want);
    let lines = drawn_lines(flow.inner(), &loaded);
    assert!(
        !has(&lines, "plain", EN.step_no_wallet_to_show),
        "{lines:?}"
    );
    // The wallet goes: none of its addresses stays.
    key_only.edit_session();
    key_only.edit_session();
    let gone = Shared::Session(Changed::WalletGone(faraday_kernel::WalletId::minted(0)));
    let _ = <Spend as faraday_kernel::Feature>::notice(
        &mut flow,
        &faraday_kernel::Notice::Shared(&gone),
        &key_only.ctx(),
    );
    assert_eq!(flow.inner().at(), Step::Check);
    assert!(addresses_drawn(flow.inner(), &key_only).is_empty());
    let lines = drawn_lines(flow.inner(), &key_only);
    assert!(has(&lines, "plain", EN.step_no_wallet_to_show), "{lines:?}");
}

/// A spend whose fee Review asks to hold, offered with no key here and taken to Review by its drawn
/// Continues; the view it is drawn with; and the view once the key that makes its second output
/// change is here, so the fee is a larger share of what is sent.
fn fee_to_hold() -> (State, TestView, TestView) {
    let bytes = tweaked(&unsigned(&kits()[1]).expect("a spend"), |p| {
        p.unsigned_tx.output[1].value = faraday_bip::bitcoin::Amount::from_sat(1_000_000);
    });
    let before = TestView::demo();
    let mut flow = offered_flow(&before, bytes);
    while flow.inner().at() != Step::Transaction {
        tap_continue(&mut flow, &before);
    }
    let mut after = TestView::demo().with_key(test_seeds()[0]);
    after.edit_session();
    (flow, before, after)
}

/// The hold Review draws, as a press.
fn drawn_hold(flow: &State, tv: &TestView) -> Option<P> {
    let (hits, _) = frame(flow, tv, (1600, 1100));
    hits.into_iter()
        .find(|h| matches!(h, FlowPress::Own(crate::Press::Hold { .. })))
}

/// The key of [`fee_to_hold`]'s later view came.
fn key_came(flow: &mut State, after: &TestView) {
    use faraday_kernel::{KeyId, Notice, session::Changed};
    let came = faraday_kernel::shared::Changed::Session(Changed::KeyCame(KeyId::minted(0)));
    let _ = <Spend as Feature>::notice(flow, &Notice::Shared(&came), &after.ctx());
}

/// Invariant: A fee held on Review is asked to be held again where the session changes what the fee is of what is sent, and the hold that asks is drawn.
/// Regression: The hold was drawn only while nothing was held, so a key loaded after a hold left Review saying to hold the fee with nothing to hold, and the spend could not go on.
/// Owner: app
#[test]
fn a_fee_that_changed_after_its_hold_can_be_held_again() {
    let (mut flow, before, after) = fee_to_hold();
    assert!(!continue_offered(&flow, &before));
    let hold = drawn_hold(&flow, &before).expect("the hold is drawn");
    let _ = route::<Spend>(&mut flow, hold.into(), &before.ctx());
    assert!(continue_offered(&flow, &before));
    assert!(drawn_hold(&flow, &before).is_none(), "held");
    key_came(&mut flow, &after);
    assert!(
        !continue_offered(&flow, &after),
        "another fee than the one held"
    );
    let again = drawn_hold(&flow, &after).expect("the hold is drawn again");
    let _ = route::<Spend>(&mut flow, again.into(), &after.ctx());
    assert!(continue_offered(&flow, &after));
}

/// Invariant: A hold on the fee counts only for the figures it was drawn with: one under way when a key loads and changes the fee's share holds nothing, and the fee is held under its new figures.
/// Regression: The hold's press did not say what it held, so one begun under a small share finished as the hold of a larger one the person had not read.
/// Owner: app
#[test]
fn a_hold_under_way_when_the_fee_changes_holds_nothing() {
    let (mut flow, before, after) = fee_to_hold();
    let begun = drawn_hold(&flow, &before).expect("the hold is drawn");
    key_came(&mut flow, &after);
    let _ = route::<Spend>(&mut flow, begun.into(), &after.ctx());
    assert!(!continue_offered(&flow, &after), "held for other figures");
    let now = drawn_hold(&flow, &after).expect("the hold is still asked");
    let _ = route::<Spend>(&mut flow, now.into(), &after.ctx());
    assert!(continue_offered(&flow, &after));
}

/// Invariant: Review, and the pane beside it, state what the transaction does: the amount that leaves, the fee, and in the pane the recipient and the change that comes back, each the transaction's own; Your choices states the same amount.
/// Regression: The change is counted in what is sent, or the fee is worked out from another output, so the person holds the wrong figures against what they meant to pay.
/// Owner: app
#[test]
fn review_states_what_leaves_the_fee_and_the_change() {
    let tv = TestView::demo()
        .with_key(test_seeds()[0])
        .with_loaded_wallet(kits()[1].clone());
    let bytes = unsigned(&kits()[1]).expect("a spend");
    let psbt = faraday_testkit::read_psbt(&bytes).expect("a PSBT");
    let spent: u64 = psbt
        .inputs
        .iter()
        .map(|i| i.witness_utxo.as_ref().expect("stated").value.to_sat())
        .sum();
    let paid = |n: usize| psbt.unsigned_tx.output[n].value.to_sat();
    let (sends, change) = (paid(0), paid(1));
    let fee = spent - sends - change;
    let btc = |sat: u64| {
        let whole = Text::fill(EN.spend_panel_btc, &[faraday_organisms::btc(sat).as_str()]);
        whole.as_str().to_string()
    };
    let s = at_review(&tv, bytes);
    let under = tv.showing(|view, show| {
        let blocks = ShowFlow::under(&s, view, show).expect("the pane's facts").0;
        let facts = blocks.into_iter().filter_map(|b| match b {
            Block::Fact { label, value, .. } => {
                Some(("fact", format!("{}: {}", label.as_str(), value.as_str())))
            }
            _ => None,
        });
        facts.collect::<Vec<_>>()
    });
    let fact = |lines: &[(&'static str, String)], label: &str| -> String {
        let label = format!("{label}: ");
        let found = lines
            .iter()
            .find_map(|(k, t)| t.strip_prefix(&label).filter(|_| *k == "fact"));
        found.expect("the fact is stated").to_string()
    };
    for lines in [&drawn_lines(&s, &tv), &under] {
        assert_eq!(fact(lines, EN.spend_panel_sends), btc(sends));
        let stated = fact(lines, EN.spend_panel_fee);
        assert!(stated.starts_with(&format!("{fee} sat")), "{stated}");
    }
    assert_eq!(fact(&under, EN.spend_panel_change), btc(change));
    // And the line under Transaction in Your choices, once it is gone through.
    let line = tv.showing(|_, show| {
        match ShowFlow::choice(&s, &crate::Answer(Step::Transaction), show).line {
            faraday_kernel::Line::Fixed(t) => t.to_string(),
            faraday_kernel::Line::Filled(t) => t.as_str().to_string(),
        }
    });
    let sent = faraday_organisms::btc(sends);
    assert!(line.contains(sent.as_str()), "{line}");
    let to = &s.open().expect("opened").work.table.outputs[0].to;
    let to = faraday_organisms::short(to.address().expect("an address"))
        .as_str()
        .to_string();
    assert_eq!(fact(&under, EN.spend_panel_to_label), to);
}
