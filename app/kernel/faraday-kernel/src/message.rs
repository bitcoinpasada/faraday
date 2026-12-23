//! `Message`, `Public` and `Never`, and the derives (03 §3).

use core::fmt::Debug;

use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::policy::Error as PolicyError;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::Argon2FileCost;
use faraday_forms::Form as KeyForm;
use faraday_keys::Refusal as KeysRefusal;
use faraday_keys::vault::VaultId;
use faraday_ots::Error as OtsError;
use faraday_plan::age::Interval;
use faraday_plan::{At, Item, Note, Tag, What};
use faraday_port::AskId;
use faraday_port::event::EventKind;
use faraday_port::storage::{Sha256, StickId, StickMake};
use faraday_port::values::{Anchor, Medium, Orientation};
use faraday_text::Text;
use faraday_vault::file::Error as VaultFileError;
use faraday_vault::kdbx::keyfile::KeyFileError;

use crate::__private::Sealed;

pub use faraday_kernel_derive::{Message, Public};

/// Every message type. Derived.
pub trait Message: Send + 'static {
    /// The variant's path, such as "create.Forward"; always logged.
    fn kind(&self) -> &'static str;
    /// The message whole, when its variant is Public; `None` when withheld.
    fn public(&self) -> Option<&dyn Debug>;
}

/// Holds no secret: may be logged, replayed, cloned and kept in a reply's context. Sealed (§3.2).
pub trait Public: Clone + Debug + Send + 'static + Sealed {}

macro_rules! public {
    ($($t:ty),* $(,)?) => {
        $(
            impl Sealed for $t {}
            impl Public for $t {}
        )*
    };
}

/// Whether a type wipes itself as it drops (`ZeroizeOnDrop`): implemented twice for such a type, so
/// naming its one item is ambiguous and does not compile. `public_domain!` asks it of each type.
trait NotWiping<A> {
    fn checked() {}
}
impl<T: ?Sized> NotWiping<()> for T {}
/// The second impl's marker.
struct Wiping;
impl<T: ?Sized + faraday_crypto::ZeroizeOnDrop> NotWiping<Wiping> for T {}

/// The domain's public types: the explicit list a feature's message, refusal or reply may carry
/// from a domain crate without a mirror of its own (A14, A45). Each holds no secret. Adding one is
/// a security-relevant edit: a type that wipes itself as it drops does not compile here, and
/// `lint-layers` (PUB) refuses one that holds a secret type (`tools/secret-names.txt`), or derives
/// or implements a wipe.
macro_rules! public_domain {
    ($($t:ty),* $(,)?) => {
        $(
            const _: fn() = || {
                let _ = <$t as NotWiping<_>>::checked;
            };
            impl Sealed for $t {}
            impl Public for $t {}
        )*
    };
}

public!(
    (),
    bool,
    char,
    u8,
    u16,
    u32,
    u64,
    u128,
    usize,
    i8,
    i16,
    i32,
    i64,
    i128,
    isize,
);

public_domain!(
    Text,
    Fingerprint,
    Network,
    Sha256,
    AskId,
    StickId,
    EventKind,
    Anchor,
    Medium,
    Orientation,
    VaultId,
    What,
    Note,
    Interval,
    Item,
    WalletPolicy,
    KeyForm,
    At,
    Tag,
    KeyFileError,
    Argon2FileCost,
    PolicyError,
    KeysRefusal,
    StickMake,
    VaultFileError,
    OtsError,
);

impl<T: Public> Sealed for Option<T> {}
impl<T: Public> Public for Option<T> {}
impl<T: Public> Sealed for std::collections::VecDeque<T> {}
impl<T: Public> Public for std::collections::VecDeque<T> {}
impl Sealed for &'static str {}
impl Public for &'static str {}
impl<T: Public + Sync> Sealed for &'static [T] {}
impl<T: Public + Sync> Public for &'static [T] {}
impl<T: Public + Sync> Sealed for &'static T {}
impl<T: Public + Sync> Public for &'static T {}
impl<T: Public> Sealed for Box<T> {}
impl<T: Public> Public for Box<T> {}
impl<T: Public> Sealed for Vec<T> {}
impl<T: Public> Public for Vec<T> {}
impl<T: Public, const N: usize> Sealed for [T; N] {}
impl<T: Public, const N: usize> Public for [T; N] {}

macro_rules! public_tuples {
    ($(($($t:ident),+))*) => {
        $(
            impl<$($t: Public),+> Sealed for ($($t,)+) {}
            impl<$($t: Public),+> Public for ($($t,)+) {}
        )*
    };
}

public_tuples!((A)(A, B)(A, B, C)(A, B, C, D)(A, B, C, D, E)(
    A, B, C, D, E, F
));

/// The out of a part: it tells its owner nothing (03 §3.1; 09 §4.3). Also the refusal of a
/// feature that refuses nothing of its own (A45).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Never {}

impl Sealed for Never {}
impl Public for Never {}

impl Message for Never {
    fn kind(&self) -> &'static str {
        match *self {}
    }

    fn public(&self) -> Option<&dyn Debug> {
        match *self {}
    }
}
