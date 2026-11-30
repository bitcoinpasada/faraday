//! What Create says of a passphrase's strength (`main`'s `vault/strength.rs`): the weakest, with
//! the unlock cost's bits.

use crate::form::CreateForm;

/// The side panel's line, as data.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Strength {
    /// Every passphrase is Practice's public one: not measured, no line.
    Public,
    /// Every passphrase is empty.
    NoPassphrase,
    /// The weakest passphrase's bits, with the cost's.
    Bits(f32),
    /// Typed passphrases are not measured.
    NotMeasured,
}

/// `public` is Practice's own passphrase offered here.
pub fn weakest(form: &CreateForm, cost_bits: f32, public: bool) -> Strength {
    if public
        && !form.phrases.is_empty()
        && form
            .phrases
            .iter()
            .all(|f| f.secret().as_str() == crate::PUBLIC_PASSPHRASE)
    {
        return Strength::Public;
    }
    if form.phrases.iter().all(faraday_pass_field::State::is_empty) {
        return Strength::NoPassphrase;
    }
    let own: Option<Vec<f32>> = (0..form.phrases.len())
        .map(|i| {
            form.phrase_bits(i, crate::PUBLIC_PASSPHRASE)
                .map(|b| b + cost_bits)
        })
        .collect();
    match own.and_then(|v| v.into_iter().reduce(f32::min)) {
        Some(min) => Strength::Bits(min),
        None => Strength::NotMeasured,
    }
}
