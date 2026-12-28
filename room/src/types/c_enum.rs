//! Macro for enums that replace a C enum counting up from 0.

/// Define an enum with the memory layout of a C enum, whose variants count up
/// from 0.
///
/// `ALL` lists the variants in order. `from_index` converts a number that
/// comes from outside, such as from a savegame.
macro_rules! c_enum {
    ($(#[$meta:meta])* $vis:vis enum $name:ident {
        $($(#[$variant_meta:meta])* $variant:ident,)+
    }) => {
        $(#[$meta])*
        #[repr(i32)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        $vis enum $name {
            $($(#[$variant_meta])* $variant,)+
        }

        impl $name {
            /// All variants, in numeric order.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            /// The variant with this number, if there is one.
            pub fn from_index(index: usize) -> Option<Self> {
                Self::ALL.get(index).copied()
            }
        }
    };
}
pub(crate) use c_enum;
