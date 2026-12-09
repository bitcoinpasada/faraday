use faraday_bip::keys::Network;
use faraday_bip::keys::ScriptType;
use faraday_bip::vanity::{self, Kind};
use faraday_kernel::{Line, Refused, Show, StepFlow, View, Worded};
use faraday_organisms::content::{Block, Content};
use faraday_organisms::{
    AddressModel, ButtonModel, ChoiceModel, FieldEdit, FieldModel, Offered, OptionRow, RevealForm,
    Shown as Said, Style,
};
use faraday_port::Text;
use faraday_present::{ChoiceLine, FlowPress, PickDecl, PickTake, ShowFlow};
use faraday_strings::Strings;

use crate::{Answer, Dial, Own, Press, Refusal, Step, Vanity};

type Pressing = FlowPress<Step, Press>;

fn session_words(s: &'static Strings, why: &faraday_keys::Refusal) -> Text {
    use faraday_keys::Refusal as R;
    match why {
        R::Words(t) => Text::fill(s.wallet_not_a_valid, &[t]),
        R::Duplicate(fp) => Text::fill(s.wallet_is_already_loaded, &[&Text::of(&fp.to_string())]),
        R::Moving => Text::of(s.wallet_moving),
        R::SelfTest => Text::of(s.vault_load_after_selftest),
        R::Unconfirmed => Text::of(s.wallet_confirm_unconfirmed),
        other => other
            .file_text()
            .unwrap_or_else(|| Text::of(s.wallet_no_such_file)),
    }
}

impl Worded for Refusal {
    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        match self {
            Refusal::NoKey => Line::Fixed(s.vanity_choose_a_key),
            Refusal::NoWords => Line::Fixed(s.vanity_this_key_was),
            Refusal::Practice => Line::Fixed(s.practice_refused),
            Refusal::TypeAtLeast => Line::Fixed(s.vanity_type_at_least),
            Refusal::CannotStand(c) => Line::Filled(Text::fill(
                s.vanity_cannot_stand,
                &[&Text::of(&c.to_string())],
            )),
            Refusal::EveryCounter => Line::Fixed(s.vanity_every_counter),
            Refusal::NoFind => Line::Fixed(s.vanity_nothing_found),
            Refusal::Using => Line::Fixed(s.vanity_waiting_for_session),
            Refusal::Said(t) => Line::Filled(Text::of(t.as_str())),
            Refusal::Policy(e) => Line::Filled(faraday_strings::bip::policy_error(e)),
            Refusal::Key(r) => Line::Filled(session_words(s, r)),
            Refusal::Wallet(r) => Line::Filled(match &**r {
                faraday_kernel::session::AddRefusal::Refused(r) => session_words(s, r),
                faraday_kernel::session::AddRefusal::Unconfirmed(_) => {
                    Text::of(s.wallet_confirm_unconfirmed)
                }
            }),
        }
    }
}

impl Refused for Refusal {}

fn script_name(s: &'static Strings, k: Kind, net: Option<Network>) -> Text {
    let name = match k {
        Kind::Script(ScriptType::Legacy) => s.vanity_legacy,
        Kind::Script(ScriptType::NestedSegwit) => s.vanity_nested_segwit,
        Kind::Script(ScriptType::NativeSegwit) => s.vanity_native_segwit,
        Kind::Script(ScriptType::Taproot) => s.vanity_taproot,
        Kind::Silent => s.vanity_silent_payment_code,
    };
    let Some(net) = net else {
        return Text::of(name);
    };
    match vanity::fixed_prefix(k, net) {
        "" => Text::fill(s.vanity_m_or_n, &[&Text::of(name)]),
        p => Text::of(&format!("{name} · {p}…")),
    }
}

fn dial_name(s: &'static Strings, d: Dial) -> (&'static str, &'static str) {
    match d {
        Dial::Account => (s.vanity_account_number, s.vanity_the_same_words),
        Dial::Passphrase => (s.vanity_passphrase, s.vanity_a_few_characters),
    }
}

fn thousands(n: u64) -> Text {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    Text::of(&out)
}

/// A span of seconds as the search card words it.
fn seconds_text(s: &'static Strings, secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs} s"),
        60..=3599 => Text::fill(s.vanity_min, &[&Text::num(secs / 60)])
            .as_str()
            .to_string(),
        3600..=86_399 => format!("{} h", secs / 3600),
        _ => Text::fill(s.vanity_days, &[&Text::num(secs / 86_400)])
            .as_str()
            .to_string(),
    }
}

fn fact<'s>(label: Said<'s>, value: Said<'s>, mono: bool) -> Block<'s, Pressing> {
    Block::Fact { label, value, mono }
}

impl Vanity {
    fn offered(&self, view: &View<'_>, press: Press) -> Offered<Pressing> {
        match StepFlow::refuses(self, &Own::from(press.clone()), view) {
            None => Offered::Yes(FlowPress::Own(press)),
            Some(why) => Offered::Refused(FlowPress::Own(press), faraday_present::refused(&why)),
        }
    }

    fn button<'s>(
        &self,
        view: &View<'_>,
        label: Said<'s>,
        press: Press,
    ) -> ButtonModel<'s, Pressing> {
        ButtonModel {
            label,
            style: Style::Text,
            offered: self.offered(view, press),
            chosen: false,
            icon: None,
        }
    }

    /// The Key step's card: Add a key. The held keys are the step's pick (`ShowFlow::pick`).
    fn key_card<'s>(&self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        vec![Block::Buttons(vec![self.button(
            view,
            Said::plain(s.vanity_add_a_key),
            Press::AddKey,
        )])]
    }

    fn dial_card<'s>(&self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let mut blocks = Vec::new();
        let mut buttons = Vec::new();
        for (i, d) in Dial::ALL.iter().enumerate() {
            let (name, line) = dial_name(s, *d);
            blocks.push(fact(Said::plain(name), Said::plain(line), false));
            let mut b = self.button(view, Said::plain(name), Press::Dial(i as u8));
            b.chosen = self.dial == *d;
            buttons.push(b);
        }
        blocks.push(Block::Buttons(buttons));
        blocks
    }

    fn script_card<'s>(&self, view: &View<'s>, s: &'static Strings) -> Vec<Block<'s, Pressing>> {
        let net = view.session.keys().network();
        let rows = Kind::ALL
            .iter()
            .enumerate()
            .map(|(i, k)| OptionRow {
                name: Said::made(script_name(s, *k, Some(net))),
                line: Said::plain(""),
                on: usize::from(self.script) == i,
                press: FlowPress::Own(Press::Script(i as u8)),
                tip: None,
            })
            .collect();
        vec![Block::Choose(ChoiceModel {
            rows,
            more: None,
            enabled: true,
        })]
    }

    fn prefix_card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Vec<Block<'s, Pressing>> {
        let s = show.strings();
        let net = view.session.keys().network();
        let read = self.field.read(view.clock.now_ms);
        let edit = read.window_edit();
        let mut blocks = vec![Block::Field(FieldModel {
            keys: faraday_organisms::KeyFn::root(faraday_organisms::Typing::Public(
                faraday_organisms::PublicField::Address,
            ))
            .placed(|p| {
                FlowPress::Own(Press::Field(faraday_text_field::Press::placed(
                    p.to, p.double, p.drag,
                )))
            }),
            label: Some(Said::plain(s.vanity_characters)),
            text: Said::made(Text::of(read.window())),
            focused: true,
            error: None,
            // The kit's offered field: the caret, and the end of the text in view.
            offered: Offered::Yes(FlowPress::Own(Press::Field(
                faraday_text_field::Press::Field,
            ))),
            edit: Some(FieldEdit {
                first: read.first(),
                caret: edit.caret,
                anchor: edit.anchor,
            }),
        })];
        if self.has_free(net) {
            let n = vanity::expected_candidates(self.prefix(), self.kind(), net);
            blocks.push(fact(
                Said::made(Text::fill(s.vanity_about_tries, &[&thousands(n)])),
                Said::plain(""),
                false,
            ));
        }
        if let Some(why) = &self.error {
            blocks.push(fact(
                Said::made(match why.words(show) {
                    Line::Fixed(t) => Text::of(t),
                    Line::Filled(t) => t,
                }),
                Said::plain(""),
                false,
            ));
        }
        blocks
    }

    fn search_card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Vec<Block<'s, Pressing>> {
        let s = show.strings();
        let mut blocks = Vec::new();
        if let Some(f) = &self.found {
            blocks.push(fact(Said::plain(s.vanity_found), Said::plain(""), false));
            if crate::state::held(view, self.key) {
                blocks.push(fact(
                    Said::plain(s.glance_back_up_before),
                    Said::plain(""),
                    false,
                ));
            } else {
                // Whole, in groups of four, its row opening its code (`docs/QR.md` §7.1).
                blocks.push(Block::Address(
                    AddressModel {
                        label: Said::plain(""),
                        address: Said::made(Text::of(f.address.as_str())),
                    },
                    self.offered(view, Press::Code),
                ));
            }
            match self.dial {
                Dial::Account => blocks.push(fact(
                    Said::made(Text::fill(
                        s.vanity_found_account,
                        &[
                            &Text::num(u64::from(f.account)),
                            &thousands(f.counter.saturating_sub(self.cursor).saturating_add(1)),
                        ],
                    )),
                    Said::plain(""),
                    false,
                )),
                Dial::Passphrase => {
                    blocks.push(faraday_present::reveal::block(
                        &self.reveal,
                        (),
                        vec![(Said::plain(s.vanity_added_to_passphrase), self.suffix())],
                        true,
                        RevealForm::Button {
                            offered: self.offered(view, Press::Show),
                            show: Said::plain(s.vanity_show),
                            hide: Said::plain(s.vanity_hide),
                        },
                    ));
                    blocks.push(fact(
                        Said::plain(s.vanity_these_characters),
                        Said::plain(""),
                        false,
                    ));
                }
            }
            let mut buttons = Vec::new();
            match (self.kind(), self.dial) {
                (Kind::Silent, Dial::Account) => {}
                (Kind::Silent, Dial::Passphrase) => buttons.push(self.button(
                    view,
                    Said::plain(s.vanity_open_in_silent_payments),
                    Press::Use,
                )),
                _ => buttons.push(self.button(
                    view,
                    Said::plain(s.vanity_open_this_wallet),
                    Press::Use,
                )),
            }
            buttons.push(self.button(view, Said::plain(s.vanity_another), Press::Another));
            blocks.push(Block::Buttons(buttons));
            if let Some(why) = &self.failed {
                blocks.push(fact(
                    Said::made(match why.words(show) {
                        Line::Fixed(t) => Text::of(t),
                        Line::Filled(t) => t,
                    }),
                    Said::plain(""),
                    false,
                ));
            }
        } else if self.running {
            blocks.push(fact(
                Said::made(Text::fill(
                    s.vanity_searching_prefix,
                    &[&Text::of(self.prefix())],
                )),
                Said::plain(""),
                false,
            ));
            let tried = crate::state::tries(view, self.cursor).unwrap_or(self.tried);
            let net = view.session.keys().network();
            let elapsed = view.clock.now_ms.saturating_sub(self.began_ms);
            let rate = (tried > 0 && elapsed > 0).then(|| tried as f64 * 1000.0 / elapsed as f64);
            let rate_text = rate.map_or_else(
                || Text::of(s.vanity_measuring),
                |r| Text::fill(s.vanity_a_second, &[&thousands(r as u64)]),
            );
            let left = rate
                .and_then(|r| {
                    vanity::expected_seconds(
                        vanity::expected_candidates(self.prefix(), self.kind(), net),
                        r,
                    )
                })
                .map(|t| Text::fill(s.vanity_about_expected, &[&Text::of(&seconds_text(s, t))]));
            let left = left.map_or_else(String::new, |t| format!(" {}", t.as_str()));
            blocks.push(fact(
                Said::made(Text::fill(
                    s.vanity_tried,
                    &[&thousands(tried), &rate_text, &Text::of(&left)],
                )),
                Said::plain(""),
                false,
            ));
            blocks.push(Block::Buttons(vec![self.button(
                view,
                Said::plain(s.vanity_stop),
                Press::Stop,
            )]));
        } else {
            if let Some(why) = &self.error {
                blocks.push(fact(
                    Said::made(match why.words(show) {
                        Line::Fixed(t) => Text::of(t),
                        Line::Filled(t) => t,
                    }),
                    Said::plain(""),
                    false,
                ));
            }
        }
        blocks
    }
}

impl ShowFlow for Vanity {
    type Press = Press;

    /// The Key step's pick: each held key, the one chosen ticked.
    fn pick<'s>(
        &'s self,
        at: Step,
        _view: &View<'s>,
        _show: &Show<'s>,
    ) -> Option<PickDecl<'s, Press>> {
        if at != Step::Key {
            return None;
        }
        let chosen = self.key;
        // The step's title asks the question.
        Some(PickDecl::new("").keys(move |_, k| {
            [PickTake::of(
                chosen == Some(k.fingerprint),
                Press::Key(k.fingerprint),
            )]
        }))
    }

    fn onward_label(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> &'static str {
        let s = show.strings();
        match at {
            Step::Prefix => s.vanity_search,
            Step::Search => s.vanity_done,
            Step::Key | Step::Dial | Step::Script => s.flow_continue,
        }
    }

    fn onward_text(&self, at: Step, _view: &View<'_>, show: &Show<'_>) -> Option<Text> {
        (at == Step::Prefix).then(|| {
            Text::fill(
                show.strings().vanity_search_prefix,
                &[&Text::of(self.prefix())],
            )
        })
    }

    fn title(&self, st: Step, show: &Show<'_>) -> Line {
        let s = show.strings();
        Line::Fixed(match st {
            Step::Key => s.vanity_key,
            Step::Dial => s.vanity_what_turns,
            Step::Script => s.vanity_kind_of_address,
            Step::Prefix => s.vanity_characters,
            Step::Search => s.vanity_search,
        })
    }

    fn choice(&self, a: &Answer, show: &Show<'_>) -> ChoiceLine {
        let s = show.strings();
        ChoiceLine::plain(match a {
            Answer::Key(fp) => Line::Filled(Text::of(&fp.to_string())),
            Answer::Dial(d) => Line::Fixed(dial_name(s, *d).0),
            Answer::Script(i) => Line::Filled(script_name(
                s,
                Kind::ALL
                    .get(usize::from(*i))
                    .copied()
                    .unwrap_or(Kind::ALL[2]),
                None,
            )),
            Answer::Prefix(t) => Line::Filled(Text::of(t.as_str())),
            Answer::Address(t) => Line::Filled(Text::of(t.as_str())),
            Answer::BackUp => Line::Fixed(s.glance_back_up_before),
            Answer::Tried(n) => Line::Filled(Text::fill(s.vanity_tried_count, &[&thousands(*n)])),
        })
    }

    fn card<'s>(&'s self, view: &View<'s>, show: &Show<'s>) -> Content<'s, FlowPress<Step, Press>> {
        let s = show.strings();
        Content(match self.at {
            Step::Key => self.key_card(view, s),
            Step::Dial => self.dial_card(view, s),
            Step::Script => self.script_card(view, s),
            Step::Prefix => self.prefix_card(view, show),
            Step::Search => self.search_card(view, show),
        })
    }
}
