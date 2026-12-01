use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_bip::silent_wallet::{MAX_LABELS, SilentWallet};
use faraday_kernel::session::{AddWallet, PutOutbox, WaitingItem, WalletSource};
use faraday_kernel::vaults::Put;
use faraday_kernel::{
    Back, CancelOffer, Carried, Ctx, Ending, FlowFx, FlowMsg, Notice, Public, StepFlow, Steps,
    View, Width,
};
use faraday_keys::silent::Receiver;
use faraday_keys::{Part, Reveal};
use faraday_port::Text;
use faraday_port::bytes::Bytes;
use faraday_port::values::Medium;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

use crate::check::{RecordCheck, check_record, stepped};
use crate::state::{Shown, ShownOf, fp_text};
use crate::{Out, Own, Press, Silent, Toast};

/// The flow's steps, in order. Check a payment is not built.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Step {
    /// Which loaded key.
    Key,
    /// The address, and a label.
    Address,
    /// The scan key.
    ScanKey,
}

const STEPS: [Step; 3] = [Step::Key, Step::Address, Step::ScanKey];

/// Why a step or a message is refused.
#[derive(Public)]
pub enum Refusal {
    /// Next on Key before a key is chosen.
    NoKey,
    /// The page has no address to work on: its key waits for its backup, its record differs, or
    /// no loaded key gives it.
    NoAddress,
    /// The press would make a secret a person could take away (A32).
    Practice,
    /// The wallet's page is its own wallet already.
    IsWallet,
    /// The session's answer to the wallet added is awaited.
    Adding,
    /// Add as a wallet with no record to add: no loaded key gives it (`main`'s "Load the key
    /// first").
    LoadTheKey,
}

/// The value an answered step shows in Your choices.
#[derive(Public)]
pub enum Answer {
    Key(Fingerprint),
}

/// Whether the key waits for its backup.
pub(crate) fn held(view: &View<'_>, fp: Fingerprint) -> bool {
    view.session.waiting().iter().any(|w| match w {
        WaitingItem::Held(id) => view.session.key(*id).is_some_and(|k| k.fingerprint == fp),
        WaitingItem::Psbt(_) => false,
    })
}

impl Silent {
    /// The record of the wallet the flow is the page of.
    fn record(&self, view: &View<'_>) -> Option<SilentWallet> {
        let w = view.session.wallet(self.wallet?)?;
        w.policy.silent().cloned()
    }

    /// Costs what `check_record` costs on a wallet's page (a derivation per loaded key, four at
    /// an account other than 0), two on a key's page. The page's public values, and the receiver
    /// that gives the address, on a wallet's page only from a key that gives both the record's
    /// points (a fingerprint is four bytes; the wallet is the two points).
    fn work(&self, cx: &Ctx<'_>) -> (Shown, Option<Receiver>) {
        let view = &cx.view;
        let keys = view.session.keys();
        if self.wallet.is_some() {
            let Some(w) = self.record(view) else {
                return (empty(), None);
            };
            let (check, r) = check_record(cx.compute, keys, &w);
            let held = held(view, w.fingerprint);
            let address = if held || check == RecordCheck::Differs {
                None
            } else if let Some(r) = &r {
                r.address(self.label)
            } else {
                // Unchecked: the address without a label.
                Some(Text::of(&w.address()))
            };
            let shown = Shown {
                check: Some(check),
                address,
                keyed: r.is_some(),
                held,
            };
            return (shown, r);
        }
        let Some(fp) = self.key else {
            return (empty(), None);
        };
        let held = held(view, fp);
        let r = keys
            .position(fp)
            .and_then(|place| keys.silent_receiver(cx.compute, place, 0));
        let address = if held {
            None
        } else {
            r.as_ref().and_then(|r| r.address(self.label))
        };
        let shown = Shown {
            check: None,
            address,
            keyed: r.is_some(),
            held,
        };
        (shown, r)
    }

    /// Works the page out again if what it was derived from changed.
    fn refresh(&mut self, cx: &Ctx<'_>) {
        let of = ShownOf {
            key: self.key,
            label: self.label,
            wallet: self.wallet,
            edits: cx.view.session.edits(),
            network: cx.view.session.keys().network(),
        };
        if self.shown.as_ref().is_some_and(|(was, _)| *was == of) {
            return;
        }
        let (shown, _) = self.work(cx);
        self.shown = Some((of, shown));
    }

    /// The most labels any record or earlier press has handed out.
    fn handed(&self, view: &View<'_>) -> u32 {
        self.labels.max(self.record(view).map_or(0, |r| r.labels))
    }

    /// The record of the key the page gives, as a wallet.
    fn wallet_of(&self, view: &View<'_>, r: &Receiver) -> Option<SilentWallet> {
        let fingerprint = self.key?;
        let account = self.record(view).map_or(0, |w| w.account);
        Some(SilentWallet {
            network: r.network(),
            fingerprint,
            account,
            scan: r.scan_public_key(),
            spend: r.spend_public_key(),
            labels: self.handed(view).max(self.label),
        })
    }

    fn press(&mut self, press: Press, cx: &Ctx<'_>) -> FlowFx<Silent> {
        match press {
            Press::Key(fp) => {
                if cx.view.session.keys().position(fp).is_none() {
                    return FlowFx::<Silent>::none();
                }
                self.key = Some(fp);
                self.wallet = None;
                self.label = 0;
                self.at = Step::Address;
                self.refresh(cx);
                FlowFx::<Silent>::none()
            }
            Press::LabelUp | Press::LabelDown => {
                let delta = if press == Press::LabelUp { 1 } else { -1 };
                self.label = stepped(self.label, self.handed(&cx.view), delta);
                self.labels = self.labels.max(self.label);
                self.refresh(cx);
                FlowFx::<Silent>::none()
            }
            Press::Record => {
                let (_, r) = self.work(cx);
                let Some(w) = r.and_then(|r| self.wallet_of(&cx.view, &r)) else {
                    return FlowFx::<Silent>::none();
                };
                // A file's name is the record's content, formed here as the Outbox's other names
                // are (`sweep-final.txn`), not a screen's text.
                let name = Text::fill("silent-{}.txt", &[&fp_text(w.fingerprint)]);
                FlowFx::<Silent>::none().change(
                    PutOutbox {
                        name: name.clone(),
                        bytes: Bytes::new(w.to_text().into_bytes()),
                        secret: false,
                    },
                    name,
                    |name, done| FlowMsg::Own(Own::Written(name, done.is_ok())),
                )
            }
            Press::ScanVault => {
                let (_, r) = self.work(cx);
                let (Some(r), Some(fp)) = (r, self.key) else {
                    return FlowFx::<Silent>::none();
                };
                let Some(key) = r.scan_key(Reveal::VaultEntry(Part::ScanKey)) else {
                    return FlowFx::<Silent>::none();
                };
                // `main`'s title line above the key. It is the note's content, formed as a file
                // name is (`silent-{}.txt` above), not a screen's text: the toast names the
                // same title through `present`.
                let title = Text::fill("Silent payments scan key \u{b7} {}", &[&fp_text(fp)]);
                let note = Text::fill("{}\n{}", &[&*title, key.as_str()]);
                FlowFx::<Silent>::none().change(
                    Put {
                        vault: None,
                        record: Record::new(kind::NOTE).with(field::NOTE, note.as_bytes()),
                    },
                    fp,
                    |fp, done| FlowMsg::Own(Own::Put(fp, done)),
                )
            }
            Press::AddWallet => {
                if self.adding {
                    return FlowFx::<Silent>::none();
                }
                let (_, r) = self.work(cx);
                let Some(w) = r.and_then(|r| self.wallet_of(&cx.view, &r)) else {
                    return FlowFx::<Silent>::none();
                };
                let name = fp_text(w.fingerprint);
                self.adding = true;
                FlowFx::<Silent>::none().change(
                    AddWallet {
                        policy: WalletPolicy::of_silent(w),
                        name: None,
                        source: WalletSource::Named(name),
                    },
                    (),
                    |(), done| FlowMsg::Own(Own::Added(done.map_err(Box::new))),
                )
            }
        }
    }
}

fn empty() -> Shown {
    Shown {
        check: None,
        address: None,
        keyed: false,
        held: false,
    }
}

impl StepFlow for Silent {
    type Step = Step;
    type Own = Own;
    type Out = Out;
    type Refusal = Refusal;
    type Answer = Answer;

    fn steps(&self) -> Steps<Step> {
        Steps {
            list: STEPS.to_vec(),
            known: true,
        }
    }

    fn at(&self) -> Step {
        self.at
    }

    fn answer(&self, s: Step) -> Option<Answer> {
        match s {
            Step::Key => self.key.map(Answer::Key),
            Step::Address | Step::ScanKey => None,
        }
    }

    fn back_stop(&self) -> Option<Step> {
        None
    }

    fn running(&self) -> bool {
        false
    }

    fn begun(&self) -> bool {
        self.key.is_some()
    }

    fn cancel(&self) -> CancelOffer {
        CancelOffer::Now
    }

    fn width(&self, _s: Step) -> Width {
        Width::Column
    }

    fn start(_carried: &mut Carried, _cx: &Ctx<'_>) -> (Silent, FlowFx<Silent>) {
        (Silent::new(), FlowFx::<Silent>::none())
    }

    fn forward(&mut self, cx: &Ctx<'_>) -> Result<FlowFx<Silent>, Refusal> {
        match self.at {
            Step::Key => {
                if self.key.is_none() {
                    return Err(Refusal::NoKey);
                }
                self.at = Step::Address;
                self.refresh(cx);
                Ok(FlowFx::<Silent>::none())
            }
            Step::Address => {
                self.at = Step::ScanKey;
                Ok(FlowFx::<Silent>::none())
            }
            Step::ScanKey => Ok(FlowFx::<Silent>::none().out(Out::Leave(Ending::Finished))),
        }
    }

    fn back(&mut self) -> Back {
        match self.at {
            Step::Key => Back::Leave,
            Step::Address => {
                self.at = Step::Key;
                Back::Stepped
            }
            Step::ScanKey => {
                self.at = Step::Address;
                Back::Stepped
            }
        }
    }

    fn open(&mut self, s: Step) -> bool {
        if s != Step::Key && self.key.is_none() {
            return false;
        }
        self.at = s;
        true
    }

    fn own(&mut self, m: Own, cx: &Ctx<'_>) -> FlowFx<Silent> {
        match m {
            Own::Press(p) => {
                if self.refuses(&Own::Press(p.clone()), &cx.view).is_some() {
                    return FlowFx::<Silent>::none();
                }
                self.press(p, cx)
            }
            Own::Wallet(id) => {
                let Some(w) = cx
                    .view
                    .session
                    .wallet(id)
                    .and_then(|w| w.policy.silent().cloned())
                else {
                    return FlowFx::<Silent>::none();
                };
                self.key = Some(w.fingerprint);
                self.wallet = Some(id);
                self.label = 0;
                self.labels = w.labels;
                self.at = Step::Address;
                self.refresh(cx);
                FlowFx::<Silent>::none()
            }
            Own::Written(name, true) => {
                FlowFx::<Silent>::none().note(Toast::Waits(name, cx.view.facts.medium == Medium::SdCard))
            }
            Own::Written(_, false) => FlowFx::<Silent>::none(),
            Own::Put(fp, Ok(())) => FlowFx::<Silent>::none().note(Toast::InVault(fp_text(fp))),
            Own::Put(_, Err(_)) => FlowFx::<Silent>::none().note(Toast::NoVault),
            Own::Added(done) => {
                self.adding = false;
                FlowFx::<Silent>::none().note(match done {
                    Ok(_) => Toast::Added,
                    Err(_) => Toast::NotAdded,
                })
            }
        }
    }

    fn notice(&mut self, n: &Notice<'_>, cx: &Ctx<'_>) -> FlowFx<Silent> {
        match n {
            Notice::Shared(_) => self.refresh(cx),
            Notice::Left | Notice::Hide | Notice::Facts(_) | Notice::LockStopped => {}
        }
        FlowFx::<Silent>::none()
    }

    fn refuses(&self, m: &Own, view: &View<'_>) -> Option<Refusal> {
        let Own::Press(p) = m else {
            return None;
        };
        let shown = self.shown();
        let usable = shown.is_some_and(|s| s.keyed && !s.held);
        match p {
            Press::Key(_) => None,
            Press::LabelUp => (!usable || self.label >= MAX_LABELS).then_some(Refusal::NoAddress),
            Press::LabelDown => (!usable || self.label == 0).then_some(Refusal::NoAddress),
            Press::Record => (!usable).then_some(Refusal::NoAddress),
            Press::ScanVault => {
                if view.mode.practice {
                    Some(Refusal::Practice)
                } else {
                    (!usable).then_some(Refusal::NoAddress)
                }
            }
            Press::AddWallet => {
                if self.wallet.is_some() {
                    Some(Refusal::IsWallet)
                } else if self.adding {
                    Some(Refusal::Adding)
                } else {
                    (!usable).then_some(Refusal::LoadTheKey)
                }
            }
        }
    }

    fn cancelled(&mut self) -> Ending {
        Ending::Cancelled
    }
}
