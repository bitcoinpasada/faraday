//! A wallet of several keys registered from the spend that needs it (`main`'s `register.rs` and
//! `register_act`). An input spent from a script of several keys is signed only for a registered
//! wallet; where the PSBT carries every cosigner's extended key its inspection holds the wallet it
//! defines, and Review offers to register it: a sheet with the wallet's shape, its cosigners, a
//! name and a hold. The hold checks the descriptor against the spend's scripts
//! (`faraday_psbt::register`) and adds the wallet as a wallet file is added. This part holds the
//! sheet's state and what the hold does; `present` words and draws it.

use faraday_bip::bitcoin::bip32::DerivationPath;
use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{AddRefusal, AddWallet, ConfirmWallet, WalletSource};
use faraday_kernel::{Ctx, FlowFx, FlowMsg, Public, WalletId};
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_psbt::RegisterRefusal;

use crate::held::Held;
use crate::{Out, Own, Spend};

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
        /// The fingerprint of the cosigner.
        fingerprint: Fingerprint,
        /// The path the key was expected at.
        path: DerivationPath,
    },
    /// The session refused the wallet.
    NotAdded(faraday_keys::Refusal),
}

/// The register sheet while it is open: the name, whether typing goes to it, and why the last
/// hold registered nothing.
#[derive(Debug)]
pub struct RegisterAsk {
    /// The wallet's name as typed, the text-field part's field; the PSBT's file name at first.
    pub name: faraday_text_field::State,
    /// The name field has focus.
    pub typing: bool,
    /// Why the last hold registered nothing.
    pub refused: Option<RegisterWhy>,
    /// The reading chosen, by its place in the offer's readings: the first, `sortedmulti`, until
    /// the person picks the other.
    pub reading: usize,
    /// The wallet the reading chosen writes, as the confirmation sheet shows it: each cosigner's
    /// row and the descriptor's checksum, worked out when the sheet opens and the reading changes
    /// (`main`'s `Rows`); `None` where the descriptor does not read as a wallet.
    pub rows: Option<Rows>,
    /// The wallet the last hold asked the session to add, kept until it answers: the ticks go
    /// out against it.
    pub asked: Option<Box<WalletPolicy>>,
}

/// What a cosigner's row says of the keys loaded here and of the person (`main`'s `Mark`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// A loaded key's extended key at the path.
    Yours,
    /// The person ticked it as compared with its own device.
    Checked,
    /// Nothing vouches for it.
    Unchecked,
    /// The fingerprint is a loaded key's, the key at the path is not.
    Wrong,
}

/// One cosigner's row (`main`'s `KeyRow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRow {
    /// The key's place in the wallet, from 1.
    pub number: usize,
    pub fingerprint: Option<Fingerprint>,
    pub path: Option<DerivationPath>,
    /// The extended public key whole.
    pub xpub: String,
    pub mark: Mark,
}

/// The rows of the register sheet, worked out once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rows {
    pub keys: Vec<KeyRow>,
    /// The descriptor's checksum.
    pub checksum: String,
}

/// Costs a key derivation for each key of `policy` under a loaded fingerprint. Each key's row: a
/// loaded key's own at its path is yours, another key at the path of a loaded fingerprint is
/// wrong, and a key no loaded key vouches for is checked only where `checked` says the person
/// went through them all.
pub(crate) fn key_rows(
    cx: &Ctx<'_>,
    held: &Held<'_>,
    policy: &WalletPolicy,
    checked: bool,
) -> Vec<KeyRow> {
    let keys = held.keys();
    let unvouched = if checked {
        Mark::Checked
    } else {
        Mark::Unchecked
    };
    policy
        .keys()
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let (fp, path) = (k.fingerprint(), k.path());
            let mark = match (fp, path) {
                (Some(fp), Some(path)) => match keys.position(fp) {
                    None => unvouched,
                    Some(at) => match keys.xpub_at(cx.compute, at, path) {
                        Some(x)
                            if x.public_key == k.xpub().public_key
                                && x.chain_code == k.xpub().chain_code =>
                        {
                            Mark::Yours
                        }
                        _ => Mark::Wrong,
                    },
                },
                _ => unvouched,
            };
            KeyRow {
                number: i + 1,
                fingerprint: fp,
                path: path.cloned(),
                xpub: k.xpub().to_string(),
                mark,
            }
        })
        .collect()
}

impl Rows {
    /// Costs a key derivation for each key of the wallet `descriptor` writes under a loaded
    /// fingerprint, and its checksum. `None` where it does not read as a wallet.
    pub(crate) fn of_descriptor(cx: &Ctx<'_>, descriptor: &str) -> Option<Rows> {
        let policy = WalletPolicy::from_descriptor(cx.compute, descriptor).ok()?;
        let keys = key_rows(cx, &Held::of(cx), &policy, false);
        Some(Rows {
            keys,
            checksum: policy.checksum().to_string(),
        })
    }

    /// Toggles the person's tick of key `i` where it is theirs to tick.
    pub(crate) fn tick(&mut self, i: usize) {
        if let Some(k) = self.keys.get_mut(i) {
            k.mark = match k.mark {
                Mark::Unchecked => Mark::Checked,
                Mark::Checked => Mark::Unchecked,
                other => other,
            };
        }
    }

    /// The person's ticks, one per key.
    #[must_use]
    pub fn ticks(&self) -> Vec<bool> {
        self.keys.iter().map(|k| k.mark == Mark::Checked).collect()
    }

    /// How many keys nothing vouches for (`main`'s `keys_unchecked`).
    #[must_use]
    pub fn unchecked(&self) -> usize {
        self.keys
            .iter()
            .filter(|k| k.mark == Mark::Unchecked)
            .count()
    }
}

faraday_kernel::plain_at_lock!(RegisterAsk);

impl RegisterAsk {
    /// The sheet as it opens for the PSBT named `file`.
    pub(crate) fn new(file: &str) -> Self {
        Self {
            name: faraday_text_field::State::filled(
                faraday_text_field::Rules::public().capped(NAME_MAX),
                &name_of_file(file),
            ),
            typing: false,
            refused: None,
            reading: 0,
            rows: None,
            asked: None,
        }
    }

    /// A key typed while the name field has focus. Whether it took it: the field's own keys
    /// (characters at the caret, its moves, Backspace, Delete) and Enter, which ends the typing.
    pub(crate) fn key(&mut self, key: Key, cx: &Ctx<'_>) -> bool {
        if !self.typing {
            return false;
        }
        // Enter ends the typing: the hold is what registers.
        if key == Key::Enter {
            self.typing = false;
            return true;
        }
        let _ = faraday_text_field::update(&mut self.name, faraday_text_field::Msg::Key(key), cx);
        match self.name.last() {
            faraday_text_field::Last::Typed => {
                self.refused = None;
                true
            }
            faraday_text_field::Last::Moved | faraday_text_field::Last::Refused(_) => true,
            faraday_text_field::Last::Nothing
            | faraday_text_field::Last::Enter
            | faraday_text_field::Last::Escape
            | faraday_text_field::Last::Ignored => false,
        }
    }

    /// The wallet's name as typed.
    pub fn name_text(&self) -> &str {
        self.name.secret().as_str()
    }

    /// The name the wallet is added under: what is typed, trimmed, or `fallback` when nothing is.
    pub(crate) fn name_or(&self, fallback: &str) -> String {
        let typed = self.name_text().trim();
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
    Registered {
        /// The wallet's name.
        name: Text,
        /// How many of the wallet's keys nothing vouches for.
        unchecked: usize,
    },
    /// A file asked for does not open as a spend.
    NotOpened(crate::NotOpened),
    /// The file asked for is no longer held.
    NoSuchFile,
    /// The PSBT of this name is for another transaction than the spend under way, which stays.
    AnotherUnderWay(Text),
    /// A key was loaded from the open vault of this name.
    LoadedFrom(faraday_bip::keys::Fingerprint, Text),
    /// A key an open vault keeps was not loaded.
    NoVaultKey(crate::vault_keys::NoVaultKey),
}

impl Spend {
    /// Opens the register sheet over the open spend, where the inspection offers one.
    pub(crate) fn register_open(&mut self, cx: &Ctx<'_>) {
        if let Some(o) = self.open.as_mut()
            && o.work.inspection.register.is_some()
        {
            o.work.register = Some(RegisterAsk::new(o.work.spend.source.as_str()));
        }
        self.register_rows(cx, 0);
    }

    /// Costs what `Rows::of_descriptor` costs: the sheet's rows for reading `k`, worked out at
    /// the press so that drawing only reads.
    fn register_rows(&mut self, cx: &Ctx<'_>, k: usize) {
        let Some(o) = self.open.as_mut() else {
            return;
        };
        let descriptor = o
            .work
            .inspection
            .register
            .as_ref()
            .and_then(|r| r.readings.get(k))
            .map(|r| r.descriptor.clone());
        let rows = descriptor.and_then(|d| Rows::of_descriptor(cx, &d));
        if let Some(ask) = o.work.register.as_mut() {
            ask.rows = rows;
        }
    }

    /// The tick of key `i` of the sheet's rows was pressed.
    pub(crate) fn register_tick(&mut self, i: usize) {
        if let Some(rows) = self
            .open
            .as_mut()
            .and_then(|o| o.work.register.as_mut())
            .and_then(|a| a.rows.as_mut())
        {
            rows.tick(i);
        }
    }

    /// The name field was pressed: typing goes to it.
    pub(crate) fn register_field(&mut self) {
        if let Some(ask) = self.open.as_mut().and_then(|o| o.work.register.as_mut()) {
            ask.typing = true;
        }
    }

    /// A press on the name's words: typing goes to it and the caret goes where the press landed.
    pub(crate) fn register_placed(&mut self, press: faraday_text_field::Press, cx: &Ctx<'_>) {
        if let Some(ask) = self.open.as_mut().and_then(|o| o.work.register.as_mut()) {
            ask.typing = true;
            let _ = faraday_text_field::update(
                &mut ask.name,
                faraday_text_field::Msg::Press(press),
                cx,
            );
        }
    }

    /// The sheet reads the policy as reading `k` of the offer's.
    pub(crate) fn register_reading(&mut self, k: u8, cx: &Ctx<'_>) {
        if let Some(ask) = self.open.as_mut().and_then(|o| o.work.register.as_mut()) {
            ask.reading = usize::from(k);
            ask.refused = None;
        }
        self.register_rows(cx, usize::from(k));
    }

    pub(crate) fn register_cancel(&mut self) {
        if let Some(o) = self.open.as_mut() {
            o.work.register = None;
        }
    }

    /// A key typed on the sheet's name field. Whether the sheet took it.
    pub(crate) fn register_key(&mut self, key: Key, cx: &Ctx<'_>) -> bool {
        self.open
            .as_mut()
            .and_then(|o| o.work.register.as_mut())
            .is_some_and(|ask| ask.key(key, cx))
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
        if let Some(ask) = o.work.register.as_mut() {
            ask.asked = Some(Box::new(policy.clone()));
        }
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
            Ok(id) => self.registered_in(cx, id),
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
            Ok(id) => self.registered_in(cx, id),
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

    /// The wallet is in the session as `id`: the sheet closes, the spend is read again against
    /// it, the name it was registered under is said, and the keys the person ticked go to the
    /// wallets' key checks.
    fn registered_in(&mut self, cx: &Ctx<'_>, id: WalletId) -> FlowFx<Spend> {
        let Some(o) = self.open.as_mut() else {
            return FlowFx::<Spend>::none();
        };
        let fallback = name_of_file(o.work.spend.source.as_str());
        let Some(ask) = o.work.register.take() else {
            return FlowFx::<Spend>::none();
        };
        let name = ask.name_or(&fallback);
        let (unchecked, ticks) = ask
            .rows
            .as_ref()
            .map(|r| (r.unchecked(), r.ticks()))
            .unwrap_or_default();
        self.refresh(cx);
        let said = FlowFx::<Spend>::none().note(Said::Registered {
            name: Text::of(&name),
            unchecked,
        });
        match ask.asked {
            Some(from) if ticks.contains(&true) => said.out(Out::Ticked {
                wallet: id,
                from,
                ticks,
            }),
            _ => said,
        }
    }
}
