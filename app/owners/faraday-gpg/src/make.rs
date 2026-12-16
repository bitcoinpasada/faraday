//! **Make a key** (F32, `docs/GPG-PAPERKEY.md` §6): the user ID typed as a name and an email, the
//! term chosen, and **Make the key**, which draws the session's randomness for the two seeds and
//! makes the key with `faraday-keys`' `gpg::create`. The form holds no secret: the user ID is
//! public. The seeds are drawn only at the press and go straight into the key made, which goes
//! straight to the vault owner; nothing of them stays in this state.

use faraday_kernel::{AtLock, Ctx, Public};
use faraday_keys::vault::VaultId;
use faraday_port::Text;
use faraday_port::event::Key;
use faraday_text_field::{Msg as FieldMsg, Rules, State as Field};

use crate::rules;
use faraday_paperkey::Fault;

/// The bytes drawn for one key: the primary key's seed, then the subkey's.
pub(crate) const DRAW_LEN: usize = 64;

/// Which of the form's fields typing goes to.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) enum On {
    /// The name.
    Name,
    /// The email.
    Email,
}

/// The form of **Make a key**: the name and the email typed, the term chosen, the vaults open as
/// it was opened, and why the last press made nothing.
#[derive(AtLock)]
pub(crate) struct Making {
    /// The name typed.
    #[lock(typed)]
    pub(crate) name: Field,
    /// The email typed.
    #[lock(typed)]
    pub(crate) email: Field,
    /// The field typing goes to.
    #[lock(public)]
    pub(crate) on: On,
    /// The term in years, 0 for never; GnuPG's 3 at first (F32).
    #[lock(public)]
    pub(crate) years: u32,
    /// The name each open vault shows, as the form was opened.
    #[lock(public)]
    pub(crate) names: Vec<(VaultId, Text)>,
    /// Why the last **Make the key** made or kept nothing.
    #[lock(public)]
    pub(crate) fault: Option<Fault>,
}

impl Making {
    /// An empty form, the name taking typing and GnuPG's term chosen.
    pub(crate) fn new(names: Vec<(VaultId, Text)>) -> Making {
        Making {
            name: Field::new(Rules::public()),
            email: Field::new(Rules::public()),
            on: On::Name,
            years: rules::DEFAULT_YEARS,
            names,
            fault: None,
        }
    }

    /// The field `on`.
    pub(crate) fn field(&mut self, on: On) -> &mut Field {
        match on {
            On::Name => &mut self.name,
            On::Email => &mut self.email,
        }
    }

    /// A key typed in field `on`, which takes typing from now: every key is the text-field
    /// part's but Enter, which the page reads as **Make the key**. Whether it was Enter.
    pub(crate) fn key(&mut self, on: On, key: Key, cx: &Ctx<'_>) -> bool {
        self.on = on;
        if matches!(key, Key::Enter) {
            return true;
        }
        let _ = faraday_text_field::update(self.field(on), FieldMsg::Key(key), cx);
        self.fault = None;
        false
    }

    /// The user ID the form makes (`user_id`).
    pub(crate) fn user_id(&self) -> Text {
        user_id(
            self.name.read(0).text().trim(),
            self.email.read(0).text().trim(),
        )
    }
}

/// The user ID of a name and an email, each trimmed, as GnuPG's `--generate-key` writes it:
/// `Name <email>`, the name alone, or `<email>` alone; empty when both are, which Make refuses
/// as `gpg --quick-generate-key` refuses an empty one (F32).
pub(crate) fn user_id(name: &str, email: &str) -> Text {
    match (name.is_empty(), email.is_empty()) {
        (_, true) => Text::of(name),
        (true, false) => Text::fill("<{}>", &[email]),
        (false, false) => Text::fill("{} <{}>", &[name, email]),
    }
}

/// The term in seconds after creation for `years`, 0 for never, as a key stores it.
pub(crate) fn expiry(years: u32) -> u32 {
    years.saturating_mul(rules::YEAR)
}
