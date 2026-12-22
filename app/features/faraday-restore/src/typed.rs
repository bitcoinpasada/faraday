//! Keys' typed field and the path every slot's key is taken at: the Custom path row's Change
//! and Its xpub typed, through the text-field part (`faraday-text-field`).

use faraday_bip::bitcoin::bip32::DerivationPath;
use faraday_bip::keys::Network;
use faraday_kernel::{Ctx, FlowFx, FlowMsg};
use faraday_keys::Spec;
use faraday_text::Text;
use faraday_text_field::Last;

use crate::state::{Custom, FIELD_MOST, PATH_MOST, Typing};
use crate::{Own, Refusal, Restore};

impl Restore {
    /// The path every slot's key is taken at, as the Custom path row and Check write it: the
    /// custom path where one is set, the kind's standard path at the account otherwise.
    pub(crate) fn path(&self, network: Network) -> Text {
        match &self.custom {
            Some(c) => c.text.clone(),
            None => self.kind.path(network, self.account),
        }
    }

    /// The path every slot's key is taken at; `None` for a custom path Restore does not take.
    pub(crate) fn derivation(&self, network: Network) -> Option<DerivationPath> {
        match &self.custom {
            Some(c) => c.path.clone(),
            None => self.kind.path(network, self.account).parse().ok(),
        }
    }

    /// Which key text each seed gives: its key at the custom path, or the kind's own.
    ///
    /// # Errors
    /// A custom path that is not one Restore takes, or a kind's path that does not parse.
    pub(crate) fn spec(&self, network: Network) -> Result<Spec, Refusal> {
        match &self.custom {
            Some(Custom { path: Some(p), .. }) => Ok(Spec::Path(p.clone())),
            Some(Custom { path: None, .. }) => Err(Refusal::Path),
            None => self
                .kind
                .spec(network, self.account)
                .map_err(|_| Refusal::Derive),
        }
    }

    /// The account the wallet is at: a custom path's third step (none where it has none), the
    /// account chosen otherwise.
    pub(crate) fn account_shown(&self) -> Option<u32> {
        match &self.custom {
            Some(c) => c.account(),
            None => Some(self.account),
        }
    }

    /// Opens Keys' field for `typing`: a path's opens filled with the path the keys are taken at
    /// now, an xpub's empty. Whatever the field held is wiped first.
    pub(crate) fn open_field(&mut self, typing: Typing, network: Network) {
        self.close_field();
        let rules = faraday_text_field::Rules::public();
        self.field = match typing {
            Typing::Path => {
                faraday_text_field::State::filled(rules.capped(PATH_MOST), &self.path(network))
            }
            Typing::Xpub => faraday_text_field::State::new(rules.capped(FIELD_MOST)),
        };
        self.typing = Some(typing);
    }

    /// Closes Keys' field, wiping what was typed in it.
    pub(crate) fn close_field(&mut self) {
        faraday_kernel::AtLock::at_lock(&mut self.field);
        self.typing = None;
        self.field_note = None;
    }

    /// A key or a press on Keys' field. Enter takes what is typed, as the button under it does;
    /// Escape closes the field and wipes it.
    pub(crate) fn field_msg(
        &mut self,
        msg: faraday_text_field::Msg,
        cx: &Ctx<'_>,
    ) -> FlowFx<Restore> {
        let mut fx = faraday_text_field::update(&mut self.field, msg, cx)
            .lift(|m| FlowMsg::Own(Own::Field(m)), |never| match never {});
        match self.field.last() {
            Last::Enter => fx = fx.and(self.take_typed(cx)),
            Last::Escape => self.close_field(),
            Last::Typed => self.field_note = None,
            Last::Nothing | Last::Moved | Last::Refused(_) | Last::Ignored => {}
        }
        fx
    }

    /// What is typed in Keys' field, taken: a path becomes the custom path whether it reads or
    /// not (Make the wallet says why not); an xpub fills the open slot as a scanned one does, or
    /// stays with why not under the field.
    pub(crate) fn take_typed(&mut self, cx: &Ctx<'_>) -> FlowFx<Restore> {
        match self.typing {
            Some(Typing::Path) => {
                let custom = Custom::read(self.field.secret().as_str());
                self.close_field();
                // The path the keys are at already changes nothing: the cosigners' keys stay.
                let now = self.derivation(cx.view.session.keys().network());
                if custom.path.is_none() || custom.path != now {
                    self.set_custom(Some(custom));
                }
            }
            Some(Typing::Xpub) => match self.cosigner(self.field.secret().as_str(), cx) {
                Ok(key) => {
                    self.close_field();
                    self.xpubs.push(key);
                    self.wallet_changed();
                }
                Err(why) => self.field_note = Some(why),
            },
            None => {}
        }
        FlowFx::<Restore>::none()
    }

    /// Sets the custom path, or clears it back to the kind's standard path and the account: the
    /// cosigners' keys were taken at the path before, and a wallet waiting for its confirmation
    /// was made at it.
    pub(crate) fn set_custom(&mut self, custom: Option<Custom>) {
        self.custom = custom;
        self.account_open = false;
        self.xpubs.clear();
        self.wallet_changed();
    }
}
