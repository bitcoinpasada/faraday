use faraday_kernel::{Carried, Ctx, Effects, Feature, FlowMsg, Notice, Public, Route, View, route};
use faraday_text::Text;
use faraday_text::secret::SecretText;

use crate::state::Asker;
use crate::{Msg, Out, Page, Signing, State};

/// Why a message is refused before `update` sees it: the child's own refusal. Messages' flows
/// refuse by `route` on each flow, so the feature has none.
#[derive(Public)]
pub enum Refusal {
    /// A refusal from the spend page.
    Spend(<faraday_spend::Spend as Feature>::Refusal),
    /// A refusal from the decode page.
    Decode(<faraday_decode::Decode as Feature>::Refusal),
}

/// What Spend asks of the composite: Collect's scan is remembered as Spend's, the take-away's
/// Write goes up as Sign a message's does, Decode it opens Decode on the finished transaction's
/// file, the review's Compare opens Check a signer on the fee bump's pair, and the register
/// sheet's ticks go up to the wallets.
fn spend_out(out: faraday_spend::Out) -> Route<Msg, Out> {
    use faraday_spend::Out as S;
    match out {
        // A build after a move shows the spend that carried its PSBT (03 §7.4).
        S::Open => Route::Up(Out::Open(Page::Spend)),
        S::Leave(ending) => Route::Up(Out::Leave(ending)),
        S::Scan(scan) => Route::To(Msg::SpendAsked(scan)),
        S::Key { wallet, form } => Route::Up(Out::SpendKey { wallet, form }),
        S::Unlock(file, name) => Route::Up(Out::Unlock(file, name)),
        S::Vaults => Route::Up(Out::Vaults),
        S::Files => Route::Up(Out::Files),
        S::LockAsk => Route::Up(Out::LockAsk),
        S::LockWrite(names, from) => Route::Up(Out::LockWrite(names, from)),
        S::PowerOff => Route::Up(Out::PowerOff),
        S::VaultSeeds(wallet) => Route::Up(Out::VaultSeeds(wallet)),
        S::BackUp(wallet) => Route::Up(Out::BackUp(wallet)),
        S::Write(names) => Route::Up(Out::Write(names)),
        S::Code(of, text) => Route::Up(Out::Code(of, text)),
        S::Decode(id) => Route::To(Msg::DecodeOpen(id)),
        S::Stick => Route::Up(Out::Visit),
        S::Compare(id, bytes, name) => Route::To(Msg::SignerPair(id, bytes, name)),
        S::Ticked {
            wallet,
            from,
            ticks,
        } => Route::Up(Out::Ticked {
            wallet,
            from,
            ticks,
        }),
        S::TickKey { wallet, key } => Route::Up(Out::TickKey { wallet, key }),
    }
}

/// What Decode asks of the composite.
fn decode_out(out: faraday_decode::Out) -> Route<Msg, Out> {
    use faraday_decode::Out as D;
    match out {
        D::Scan(scan) => Route::To(Msg::DecodeAsked(scan)),
        D::Files => Route::Up(Out::Files),
        D::Stick => Route::Up(Out::Visit),
        D::LoadWallet => Route::Up(Out::LoadWallet),
        D::Code(of, text) => Route::Up(Out::Code(of, text)),
        D::Leave(ending) => Route::Up(Out::Leave(ending)),
        D::LoadKey { fingerprint, seed } => Route::Up(Out::LoadKey { fingerprint, seed }),
        D::DecodeFile(id) => Route::To(Msg::DecodeOpen(id)),
    }
}

/// What the messages ask of the composite: a scan is remembered as the asking page's.
fn messages_out(out: faraday_messages::Out) -> Route<Msg, Out> {
    use faraday_messages::Out as M;
    match out {
        M::Open(page) => Route::Up(Out::Open(match page {
            faraday_messages::Page::Message => Page::Message,
            faraday_messages::Page::CheckMessage => Page::CheckMessage,
        })),
        M::Scan(scan) => Route::To(Msg::Asked(scan)),
        M::Leave(ending) => Route::Up(Out::Leave(ending)),
        M::Wallet(id) => Route::Up(Out::Wallet(id)),
        M::Write(name) => Route::Up(Out::Write(vec![name])),
        M::Code(of, text) => Route::Up(Out::Code(of, text)),
        // Check a signed message's Open Files: the Files page, where a signed message comes in.
        M::Files => Route::Up(Out::Files),
        M::Stick => Route::Up(Out::Visit),
        // Practice's Use a sample on Check a signed message: the sample comes into the Inbox.
        M::Sample(ask) => Route::Up(Out::Sample(ask)),
    }
}

/// The scan's text, given to the child that asked.
fn scanned(state: &mut State, who: Asker, text: SecretText, cx: &Ctx<'_>) -> Effects<Msg, Out> {
    match who {
        Asker::Decode => {
            Signing::update(state, Msg::Decode(faraday_decode::Msg::scanned(text)), cx)
        }
        Asker::Signer => Signing::update(
            state,
            Msg::Decode(faraday_decode::Msg::signer_scanned(text)),
            cx,
        ),
        // The message to sign stays a secret text from the scan on: it may itself be a seed.
        Asker::Message => Signing::update(
            state,
            Msg::Messages(faraday_messages::Msg::scanned_message(text)),
            cx,
        ),
        Asker::CheckMessage => Signing::update(
            state,
            Msg::Messages(faraday_messages::Msg::Check(FlowMsg::Own(
                faraday_messages::CheckOwn::Scanned(Text::of(&text)),
            ))),
            cx,
        ),
        Asker::Spend => Signing::update(
            state,
            Msg::spend_scanned(faraday_port::bytes::Bytes::new(
                text.as_str().as_bytes().to_vec(),
            )),
            cx,
        ),
    }
}

/// A key typed on a page goes to the feature whose field that page holds: Decode's field, Sign a
/// message's message, and the register sheet's name on Spend. No other page has a field.
fn typed(
    state: &mut State,
    page: Page,
    key: faraday_port::event::Key,
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let msg = match page {
        Page::Spend => Msg::Spend(FlowMsg::Own(faraday_spend::Own::Key(key))),
        Page::Decode => Msg::Decode(faraday_decode::Msg::key(key)),
        Page::Message => Msg::Messages(faraday_messages::Msg::Sign(FlowMsg::Own(
            faraday_messages::SignOwn::Field(faraday_text_field::Msg::Key(key)),
        ))),
        Page::NonceCheck | Page::SignerCheck | Page::CheckMessage => return Effects::none(),
    };
    Signing::update(state, msg, cx)
}

impl Feature for Signing {
    type State = State;
    type Msg = Msg;
    type Out = Out;
    type Refusal = Refusal;

    fn start(carried: &mut Carried, cx: &Ctx<'_>) -> (State, Effects<Msg, Out>) {
        let (state, spend_fx) = State::start(carried, cx);
        (state, spend_fx.lift(Msg::Spend, spend_out))
    }

    /// Spend carries the PSBT offered, across a move, and the messages the signed messages'
    /// files, so a file held for its key's backup stays held over a lock.
    fn carry(state: &mut State, into: &mut Carried) {
        <faraday_spend::Spend as Feature>::carry(&mut state.spend, into);
        <faraday_messages::Messages as Feature>::carry(&mut state.messages, into);
    }

    fn update(state: &mut State, msg: Msg, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        match msg {
            Msg::Spend(m) => {
                route::<faraday_spend::Spend>(&mut state.spend, m, cx).lift(Msg::Spend, spend_out)
            }
            Msg::Decode(m) => route::<faraday_decode::Decode>(&mut state.decode, m, cx)
                .lift(Msg::Decode, decode_out),
            Msg::Messages(m) => route::<faraday_messages::Messages>(&mut state.messages, m, cx)
                .lift(Msg::Messages, messages_out),
            Msg::DecodeAsked(scan) => {
                state.scan = Some(match scan {
                    faraday_kernel::ScanFor::CheckSent | faraday_kernel::ScanFor::CheckReturned => {
                        Asker::Signer
                    }
                    _ => Asker::Decode,
                });
                Effects::none().out(Out::Scan(scan))
            }
            Msg::SpendAsked(scan) => {
                state.scan = Some(Asker::Spend);
                Effects::none().out(Out::Scan(scan))
            }
            // A message's scan is remembered by the page that asked: Sign's or Check's.
            Msg::Asked(scan) => {
                state.scan = Some(match scan {
                    faraday_kernel::ScanFor::CheckMessage => Asker::CheckMessage,
                    _ => Asker::Message,
                });
                Effects::none().out(Out::Scan(scan))
            }
            // The answer goes to the child that asked, once; with none waiting it is dropped.
            Msg::Scanned(text) => match state.scan.take() {
                Some(who) => scanned(state, who, text, cx),
                None => Effects::none(),
            },
            // A binary code: Decode's and Check a signer's scans take one (a PSBT); a message's
            // scan takes text, so its ask is done with and the code dropped.
            Msg::ScannedCode(code) => match state.scan.take() {
                Some(Asker::Decode) => Self::update(
                    state,
                    Msg::Decode(faraday_decode::Msg::scanned_code(code)),
                    cx,
                ),
                Some(Asker::Signer) => Self::update(
                    state,
                    Msg::Decode(faraday_decode::Msg::signer_scanned_code(code)),
                    cx,
                ),
                Some(Asker::Spend) => Self::update(state, Msg::spend_scanned(code), cx),
                Some(Asker::Message | Asker::CheckMessage) | None => Effects::none(),
            },
            Msg::Press(press) => Self::update(state, Msg::from(press), cx),
            // The Nonce check's Decode it: Decode opens on the file.
            Msg::DecodeOpen(id) => {
                Self::update(state, Msg::decode_file(id), cx).out(Out::Open(Page::Decode))
            }
            // The review's Compare: Check a signer opens on the pair.
            Msg::SignerPair(id, bytes, name) => Self::update(
                state,
                Msg::Decode(faraday_decode::Msg::signer_pair(id, bytes, name)),
                cx,
            )
            .out(Out::Open(Page::SignerCheck)),
            // Sign a message begun at an address a check found, and its page opened.
            Msg::SignOfKey(fp) => Self::update(
                state,
                Msg::Messages(faraday_messages::Msg::Show(faraday_messages::Page::Message)),
                cx,
            )
            .and(Self::update(
                state,
                Msg::Messages(faraday_messages::Msg::Sign(FlowMsg::Own(
                    faraday_messages::SignOwn::Begin {
                        wallet: None,
                        of_key: Some(fp),
                    },
                ))),
                cx,
            ))
            .out(Out::Open(Page::Message)),
            Msg::SignAt(at) => {
                Self::update(state, Msg::Messages(faraday_messages::Msg::sign_at(at)), cx)
                    .out(Out::Open(Page::Message))
            }
            // Sign a message begins afresh where it is opened; the others stand as left.
            Msg::Show(page) => match page {
                Page::Message => Self::update(
                    state,
                    Msg::Messages(faraday_messages::Msg::Show(faraday_messages::Page::Message)),
                    cx,
                )
                .and(Self::update(
                    state,
                    Msg::Messages(faraday_messages::Msg::Sign(FlowMsg::Own(
                        faraday_messages::SignOwn::Begin {
                            wallet: None,
                            of_key: None,
                        },
                    ))),
                    cx,
                )),
                Page::CheckMessage => Self::update(
                    state,
                    Msg::Messages(faraday_messages::Msg::Show(
                        faraday_messages::Page::CheckMessage,
                    )),
                    cx,
                ),
                // Check a signer opens as it was kept, else on the default pair Files holds.
                Page::SignerCheck => {
                    Self::update(state, Msg::Decode(faraday_decode::Msg::signer_open()), cx)
                        .out(Out::Open(Page::SignerCheck))
                }
                // The Nonce check shows a file kept as it was, else the files to check.
                Page::NonceCheck => {
                    Self::update(state, Msg::Decode(faraday_decode::Msg::nonce_open()), cx)
                        .out(Out::Open(Page::NonceCheck))
                }
                Page::Spend | Page::Decode => Effects::none(),
            },
            Msg::Key(page, key) => typed(state, page, key, cx),
            // A page of the area was left: each built child hears it, and then a hide, the one
            // place what a page left showed comes off the screen; what it holds stays (03 A13).
            Msg::Left => {
                Self::notice(state, &Notice::Left, cx).and(Self::notice(state, &Notice::Hide, cx))
            }
        }
    }

    /// Every notice goes to each child, in order (03 A21).
    fn notice(state: &mut State, notice: &Notice<'_>, cx: &Ctx<'_>) -> Effects<Msg, Out> {
        if matches!(notice, Notice::Left) {
            state.scan = None;
        }
        <faraday_spend::Spend as Feature>::notice(&mut state.spend, notice, cx)
            .lift(Msg::Spend, spend_out)
            .and(
                <faraday_decode::Decode as Feature>::notice(&mut state.decode, notice, cx)
                    .lift(Msg::Decode, decode_out),
            )
            .and(
                <faraday_messages::Messages as Feature>::notice(&mut state.messages, notice, cx)
                    .lift(Msg::Messages, messages_out),
            )
    }

    fn refuses(state: &State, msg: &Msg, view: &View<'_>) -> Option<Refusal> {
        match msg {
            Msg::Spend(m) => {
                faraday_spend::Spend::refuses(&state.spend, m, view).map(Refusal::Spend)
            }
            Msg::Decode(m) => {
                faraday_decode::Decode::refuses(&state.decode, m, view).map(Refusal::Decode)
            }
            Msg::Messages(m) => {
                faraday_messages::Messages::refuses(&state.messages, m, view).map(|r| match r {})
            }
            Msg::Press(_)
            | Msg::DecodeAsked(_)
            | Msg::DecodeOpen(_)
            | Msg::SignerPair(..)
            | Msg::SignAt(_)
            | Msg::SignOfKey(_)
            | Msg::Asked(_)
            | Msg::SpendAsked(_)
            | Msg::Scanned(_)
            | Msg::ScannedCode(_)
            | Msg::Show(_)
            | Msg::Key(..)
            | Msg::Left => None,
        }
    }
}
