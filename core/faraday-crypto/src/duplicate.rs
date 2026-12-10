//! A second copy of a secret, made by a function of its type (`docs/KEYS.md` §4: a secret type
//! derives no `Clone`). `#[derive(Wipe)]` with `#[wipe(duplicate)]` writes it field by field from
//! this trait, so each field's type says how it is copied.

/// A second copy of the value. For a secret type the copy wipes on drop as the first does.
pub trait Duplicate {
    /// The copy.
    #[must_use]
    fn duplicate(&self) -> Self;
}

macro_rules! by_copy {
    ($($t:ty),*) => {$(
        impl Duplicate for $t {
            #[inline]
            fn duplicate(&self) -> Self {
                *self
            }
        }
    )*};
}

by_copy!(
    u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, bool, char
);

impl<T: Duplicate, const N: usize> Duplicate for [T; N] {
    fn duplicate(&self) -> Self {
        core::array::from_fn(|i| self[i].duplicate())
    }
}

impl<T: Duplicate> Duplicate for Option<T> {
    fn duplicate(&self) -> Self {
        self.as_ref().map(Duplicate::duplicate)
    }
}
