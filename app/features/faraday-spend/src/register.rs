//! A wallet of several keys registered from the spend that needs it (`main`'s `register.rs` and
//! `register_act`). An input spent from a script of several keys is signed only for a registered
//! wallet; where the PSBT carries every cosigner's extended key its inspection holds the wallet it
//! defines, and Review offers to register it: a sheet with the wallet's shape, its cosigners, a
//! name and a hold. The hold checks the descriptor against the spend's scripts
//! (`faraday_psbt::register`) and adds the wallet as a wallet file is added. This part holds the
//! sheet's state and what the hold does; `present` words and draws it.

use faraday_bip::bitcoin::bip32::DerivationPath;
use faraday_bip::keys::Fingerprint;
use faraday_kernel::session::{AddRefusal, AddWallet, ConfirmWallet, WalletSource};
use faraday_kernel::{Ctx, FlowFx, FlowMsg, Public, WalletId};
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_psbt::RegisterRefusal;

use crate::held::Held;
use crate::{Own, Spend};

/// The most bytes a wallet's name takes as it is typed (`main`'s `WALLET_NAME_MAX`).
pub(crate) const NAME_MAX: usize = 40;

/// Why a hold registered nothing, as a fact; `present` words it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterWhy {
    /// The descriptor written from the global xpubs does not read as a wallet.
    Descriptor,
    /// The wallet does not give this input's script where the input states it.
    Input(usize),
    /// This output claims the wallet's chain and index and is not the wallet's script there.
    Output(usize),
    /// No key of the wallet is one of this device's.
    NotYours,
    /// A cosigner under a loaded key's fingerprint is not what that key gives at its path.
    NotYourKey {
        fingerprint: Fingerprint,
        path: DerivationPath,
    },
    /// The session refused the wallet.
    NotAdded(faraday_keys::Refusal),
}

/// The register sheet while it is open: the name, whether typing goes to it, and why the last
/// hold registered nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterAsk {
    /// The wallet's name as typed; the PSBT's file name at first.
    pub name: String,
    /// The name field has focus.
    pub typing: bool,
    /// Why the last hold registered nothing.
    pub refused: Option<RegisterWhy>,
    /// The reading chosen, by its place in the offer's readings: the first, `sortedmulti`, until
    /// the person picks the other.
    pub reading: usize,
}

faraday_kernel::plain_at_lock!(RegisterAsk);

impl RegisterAsk {
    /// The sheet as it opens for the PSBT named `file`.
    pub(crate) fn new(file: &str) -> Self {
        Self {
            name: name_of_file(file),
            typing: false,
            refused: None,
            reading: 0,
        }
    }

    /// A key typed while the name field has focus. Whether it took it.
    pub(crate) fn key(&mut self, key: Key) -> bool {
        if !self.typing {
            return false;
        }
        match key {
            // A character key is the field's, even when the name is full.
            Key::Char(c) if !c.is_control() => {
                if self.name.len() + c.len_utf8() <= NAME_MAX {
                    self.name.push(c);
                }
            }
            Key::Backspace => {
                self.name.pop();
            }
            // Enter ends the typing: the hold is what registers.
            Key::Enter => {
                self.typing = false;
                return true;
            }
            _ => return false,
        }
        self.refused = None;
        true
    }

    /// The name the wallet is added under: what is typed, trimmed, or `fallback` when nothing is.
    pub(crate) fn name_or(&self, fallback: &str) -> String {
        let typed = self.name.trim();
        if typed.is_empty() {
            fallback.to_string()
        } else {
            typed.to_string()
        }
    }
}

/// A wallet's name from a file's: its stem less `-wallet`, its words split at `-` and `_` and
/// each begun in capitals (`savings-unsigned.psbt` is "Savings Unsigned").
pub(crate) fn name_of_file(file: &str) -> String {
    let stem = match file.rfind('.') {
        Some(i) if i > 0 => &file[..i],
        _ => file,
    };
    stem.strip_suffix("-wallet")
        .unwrap_or(stem)
        .split(['-', '_'])
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// What the register sheet tells the person.
#[derive(Public)]
pub enum Said {
    /// The wallet is registered: its name.
    Registered(Text),
}

impl Spend {
    /// Opens the register sheet over the open spend, where the inspection offers one.
    pub(crate) fn register_open(&mut self) {
        if let Some(o) = self.open.as_mut()
            && o.work.inspection.register.is_some()
        {
            o.work.register = Some(RegisterAsk::new(o.work.spend.source.as_str()));
        }
    }

    /// The name field was pressed: typing goes to it.
    pub(crate) fn register_field(&mut self) {
        if let Some(ask) = self.open.as_mut().and_then(|o| o.work.register.as_mut()) {
            ask.typing = true;
        }
    }

    /// The sheet reads the policy as reading `k` of the offer's.
    pub(crate) fn register_reading(&mut self, k: u8) {
        if let Some(ask) = self.open.as_mut().and_then(|o| o.work.register.as_mut()) {
            ask.reading = usize::from(k);
            ask.refused = None;
        }
    }

    pub(crate) fn register_cancel(&mut self) {
        if let Some(o) = self.open.as_mut() {
            o.work.register = None;
        }
    }

    /// A key typed on the sheet's name field. Whether the sheet took it.
    pub(crate) fn register_key(&mut self, key: Key) -> bool {
        self.open
            .as_mut()
            .and_then(|o| o.work.register.as_mut())
            .is_some_and(|ask| ask.key(key))
    }

    /// Costs what `faraday_psbt::register` costs. The hold: registers the wallet the spend's PSBT
    /// defines, as the reading chosen, once its descriptor gives the spend's scripts and one of
    /// its keys is a loaded key's own at its path, and asks the session to add it as a wallet
    /// file is added; a refusal stays on the sheet.
    pub(crate) fn register_hold(&mut self, cx: &Ctx<'_>) -> FlowFx<Spend> {
        let none = FlowFx::<Spend>::none();
        let Some(o) = self.open.as_mut() else {
            return none;
        };
        let (Some(ask), Some(offer)) = (
            o.work.register.as_ref(),
            o.work.inspection.register.as_ref(),
        ) else {
            return none;
        };
        let source = o.work.spend.source.clone();
        let name = ask.name_or(&name_of_file(source.as_str()));
        let held = Held::of(cx);
        let keys = held.keys();
        let c = cx.compute;
        let yours =
            |fp: Fingerprint, path: &DerivationPath| keys.xpub_at(c, keys.position(fp)?, path);
        let policy = match faraday_psbt::register(c, &o.work.spend.psbt, offer, ask.reading, &yours)
        {
            Ok(policy) => policy,
            Err(why) => {
                let why = match why {
                    RegisterRefusal::Descriptor => RegisterWhy::Descriptor,
                    RegisterRefusal::Input(i) => RegisterWhy::Input(i),
                    RegisterRefusal::Output(i) => RegisterWhy::Output(i),
                    RegisterRefusal::NotYours => RegisterWhy::NotYours,
                    RegisterRefusal::NotYourKey(i) => match offer.cosigners.get(i) {
                        Some(k) => RegisterWhy::NotYourKey {
                            fingerprint: k.fingerprint,
                            path: k.path.clone(),
                        },
                        None => RegisterWhy::NotYours,
                    },
                };
                if let Some(ask) = o.work.register.as_mut() {
                    ask.refused = Some(why);
                }
                return none;
            }
        };
        none.change(
            AddWallet {
                policy,
                name: Some(Text::of(&name)),
                source: WalletSource::Named(source),
            },
            false,
            |_, done| FlowMsg::Own(Own::Registered(done.map_err(Box::new))),
        )
    }

    /// The session answered the wallet added: a wallet of several keys comes in through the
    /// sheet that shows its keys, and the hold on this sheet is that confirmation, so it is
    /// confirmed at once.
    pub(crate) fn registered(
        &mut self,
        done: Result<WalletId, Box<AddRefusal>>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Spend> {
        match done.map_err(|boxed| *boxed) {
            Ok(_) => self.registered_in(cx),
            Err(AddRefusal::Unconfirmed(confirm)) => {
                FlowFx::<Spend>::none().change(ConfirmWallet(confirm), false, |_, done| {
                    FlowMsg::Own(Own::Confirmed(done))
                })
            }
            Err(AddRefusal::Refused(why)) => {
                self.register_refused(why);
                FlowFx::<Spend>::none()
            }
        }
    }

    /// The session answered the confirmation.
    pub(crate) fn confirmed(
        &mut self,
        done: Result<WalletId, faraday_keys::Refusal>,
        cx: &Ctx<'_>,
    ) -> FlowFx<Spend> {
        match done {
            Ok(_) => self.registered_in(cx),
            Err(why) => {
                self.register_refused(why);
                FlowFx::<Spend>::none()
            }
        }
    }

    fn register_refused(&mut self, why: faraday_keys::Refusal) {
        if let Some(ask) = self.open.as_mut().and_then(|o| o.work.register.as_mut()) {
            ask.refused = Some(RegisterWhy::NotAdded(why));
        }
    }

    /// The wallet is in the session: the sheet closes, the spend is read again against it, and
    /// the name it was registered under is said.
    fn registered_in(&mut self, cx: &Ctx<'_>) -> FlowFx<Spend> {
        let Some(o) = self.open.as_mut() else {
            return FlowFx::<Spend>::none();
        };
        let fallback = name_of_file(o.work.spend.source.as_str());
        let Some(ask) = o.work.register.take() else {
            return FlowFx::<Spend>::none();
        };
        let name = ask.name_or(&fallback);
        self.refresh(cx);
        FlowFx::<Spend>::none().note(Said::Registered(Text::of(&name)))
    }
}
